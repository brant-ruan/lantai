//! Generates through the local `codex` CLI (`codex exec`), reusing an existing sign-in.
//!
//! Codex has no switch that turns every tool off, so the call turns off each feature that adds
//! one and leaves only declarations that cannot act (`docs/SPEC.md`, "Agent CLIs"):
//!
//! - The prompt goes through stdin; `--ephemeral` keeps the call from leaving a session.
//! - `--disable` and `--strict-config` fail on an unknown name, so an update that renames a
//!   feature stops generation instead of quietly bringing a tool back.
//! - A read-only sandbox and `approval_policy = "never"` stop anything left from writing.
//! - `model_instructions_file` replaces Codex's built-in instructions with Lantai's system prompt.
//! - User configuration and execution-policy rules are ignored; it runs in a dedicated directory
//!   that holds only Lantai's own files.
//! - Shell snapshots, usage analytics and the environment note are off: the first writes a copy
//!   of the user's shell environment under `~/.codex` on every call, the second keeps the process
//!   alive for seconds after the answer, the third is not needed for writing a report.
//! - The model list is saved in the runner directory and passed with `model_catalog_json`, so
//!   Codex does not refresh it from its server on every call; see [`catalog_path`].

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;
use std::time::Duration;

use anyhow::{bail, Context, Result};
use serde_json::Value;

use super::{engine_name, Engine, ModelInfo};
use crate::{process, prompts};

/// Features that add tools (or instructions about them), turned off on every call.
pub const DISABLED_FEATURES: &[&str] = &[
    "shell_tool",
    "unified_exec",
    "view_image",
    "multi_agent",
    "multi_agent_v2",
    "goals",
    "sleep_tool",
    "apps",
    "plugins",
    "remote_plugin",
    "browser_use",
    "browser_use_external",
    "computer_use",
    "in_app_browser",
    "image_generation",
    "tool_suggest",
    "skill_search",
    "skill_mcp_dependency_install",
    "code_mode_host",
    "hooks",
    "workspace_dependencies",
    "memories",
    "shell_snapshot",
];

/// Configuration overrides on every call (`-c key=value`, values in TOML).
pub const CONFIG_OVERRIDES: &[&str] = &[
    "approval_policy=\"never\"",
    "web_search=\"disabled\"",
    "agents.enabled=false",
    "tools.update_plan.enabled=false",
    "tools.experimental_request_user_input.enabled=false",
    "include_permissions_instructions=false",
    "include_collaboration_mode_instructions=false",
    "include_apps_instructions=false",
    "include_environment_context=false",
    "analytics.enabled=false",
];

/// File in the runner directory holding the system prompt Codex reads.
pub(super) const INSTRUCTIONS_FILE: &str = "codex-instructions.md";

/// How long listing models may take.
const LIST_TIMEOUT: Duration = Duration::from_secs(20);

/// Where the model list of the Codex command `binary` is saved: `codex-models-<hash>.json` in the
/// runner directory, one file per command. It holds the output of `codex debug models`, saved
/// by [`CodexCliEngine::models`] (Fetch models in the settings) and by a call that finds it
/// missing, unreadable or without its model.
pub fn catalog_path(runner_dir: &Path, binary: &str) -> PathBuf {
    let hash = crate::digest::hash_parts(&[binary]);
    runner_dir.join(format!("codex-models-{}.json", &hash[..12]))
}

pub struct CodexCliEngine {
    pub binary: String,
    pub model: Option<String>,
    pub effort: Option<String>,
    pub runner_dir: PathBuf,
    /// More `-c` overrides after the fixed ones; the tool audit points Codex at a stand-in server.
    pub(crate) extra_config: Vec<String>,
    /// The list this engine fetched because the saved one lacked its model: fetched at most once,
    /// so a model Codex accepts but does not list costs one `codex debug models`, not one per call.
    fetched: OnceLock<Option<PathBuf>>,
    /// Codex refused a model list during this engine's life: later calls run without one.
    catalog_refused: AtomicBool,
}

impl CodexCliEngine {
    pub fn new(
        binary: String,
        model: Option<String>,
        effort: Option<String>,
        runner_dir: PathBuf,
    ) -> Self {
        Self {
            binary,
            model,
            effort,
            runner_dir,
            extra_config: Vec::new(),
            fetched: OnceLock::new(),
            catalog_refused: AtomicBool::new(false),
        }
    }

    /// The models Codex offers (`codex debug models`, those listed in its picker), each with the
    /// reasoning effort values it accepts. Also saves the list for later calls (see
    /// [`catalog_path`]); a list that cannot be saved is fetched again by the next call.
    pub fn models(binary: &str, runner_dir: &Path) -> Result<Vec<ModelInfo>> {
        let json = fetch_catalog(binary)?;
        let models = parse_models(&json)?;
        let _ = save_catalog(runner_dir, binary, &json);
        Ok(models)
    }

    /// The saved model list to pass to this call: the saved file when it lists the call's model,
    /// else one fetched (once per engine) when that does. `None` runs the call without a list.
    fn catalog(&self) -> Option<PathBuf> {
        if self.catalog_refused.load(Ordering::Relaxed) {
            return None;
        }
        let path = catalog_path(&self.runner_dir, &self.binary);
        let saved = std::fs::read_to_string(&path).unwrap_or_default();
        if lists_model(&saved, self.model.as_deref()) {
            return Some(path);
        }
        self.fetched.get_or_init(|| self.refresh_catalog()).clone()
    }

    /// Fetch and save the model list again; `None` when that fails or it lacks the call's model.
    fn refresh_catalog(&self) -> Option<PathBuf> {
        let json = fetch_catalog(&self.binary).ok()?;
        let path = save_catalog(&self.runner_dir, &self.binary, &json).ok()?;
        lists_model(&json, self.model.as_deref()).then_some(path)
    }

    fn run(
        &self,
        instructions: &Path,
        catalog: Option<&Path>,
        prompt: &str,
    ) -> Result<process::Finished> {
        process::run(
            &mut self.command(instructions, catalog),
            Some(prompt.as_bytes()),
            None,
            "Codex CLI",
        )?
        .context("codex did not finish")
    }

    pub(super) fn command(&self, instructions: &Path, catalog: Option<&Path>) -> Command {
        let mut cmd = Command::new(&self.binary);
        cmd.current_dir(&self.runner_dir).args([
            "exec",
            "--ephemeral",
            "--skip-git-repo-check",
            "--ignore-user-config",
            "--ignore-rules",
            "--strict-config",
            "--color",
            "never",
            "--sandbox",
            "read-only",
        ]);
        cmd.arg("--cd").arg(&self.runner_dir);
        for feature in DISABLED_FEATURES {
            cmd.args(["--disable", feature]);
        }
        for value in CONFIG_OVERRIDES {
            cmd.args(["-c", value]);
        }
        cmd.arg("-c").arg(format!(
            "model_instructions_file={}",
            toml_string(&instructions.to_string_lossy())
        ));
        if let Some(catalog) = catalog {
            cmd.arg("-c").arg(format!(
                "model_catalog_json={}",
                toml_string(&catalog.to_string_lossy())
            ));
        }
        if let Some(effort) = &self.effort {
            cmd.arg("-c")
                .arg(format!("model_reasoning_effort={}", toml_string(effort)));
        }
        for value in &self.extra_config {
            cmd.args(["-c", value]);
        }
        if let Some(model) = &self.model {
            cmd.args(["--model", model]);
        }
        // `-` reads the prompt from stdin.
        cmd.arg("-");
        cmd
    }
}

impl Engine for CodexCliEngine {
    fn name(&self) -> String {
        engine_name(
            "codex-cli",
            self.model.as_deref(),
            std::slice::from_ref(&self.effort),
        )
    }

    fn send(&self, prompt: &str) -> Result<String> {
        std::fs::create_dir_all(&self.runner_dir)
            .with_context(|| format!("failed to create {}", self.runner_dir.display()))?;
        let instructions = self.runner_dir.join(INSTRUCTIONS_FILE);
        write_if_changed(&instructions, prompts::SYSTEM.trim())?;
        let catalog = self.catalog();
        let mut output = self.run(&instructions, catalog.as_deref(), prompt)?;
        if catalog.is_some()
            && !output.status.success()
            && error_only(&output.stderr_text()).contains("model_catalog_json")
        {
            // Codex cannot read the list (an update can change its format). Retry once without
            // it, keep this engine's later calls off it, and drop the file so the next run
            // saves a list the installed Codex wrote.
            self.catalog_refused.store(true, Ordering::Relaxed);
            let _ = std::fs::remove_file(catalog_path(&self.runner_dir, &self.binary));
            output = self.run(&instructions, None, prompt)?;
        }
        if !output.status.success() {
            // stderr echoes the prompt, so only its error lines go into the message.
            bail!(
                "codex exited with code {:?}: {}",
                output.status.code(),
                error_lines(&output.stderr_text())
            );
        }
        let text = output.stdout_text().trim().to_string();
        if text.is_empty() {
            bail!(
                "codex returned empty content: {}",
                error_lines(&output.stderr_text())
            );
        }
        Ok(text)
    }
}

/// Run `codex debug models` and return its output.
fn fetch_catalog(binary: &str) -> Result<String> {
    let mut cmd = Command::new(binary);
    cmd.args(["debug", "models"])
        .current_dir(std::env::temp_dir());
    let output =
        process::run(&mut cmd, None, Some(LIST_TIMEOUT), "Codex CLI")?.with_context(|| {
            format!(
                "`codex debug models` did not answer within {} seconds",
                LIST_TIMEOUT.as_secs()
            )
        })?;
    if !output.status.success() {
        bail!(
            "`codex debug models` exited with code {:?}: {}",
            output.status.code(),
            error_lines(&output.stderr_text())
        );
    }
    Ok(output.stdout_text())
}

/// Save a model list fetched for `binary` when it parses; returns where.
fn save_catalog(runner_dir: &Path, binary: &str, json: &str) -> Result<PathBuf> {
    parse_models(json)?;
    std::fs::create_dir_all(runner_dir)
        .with_context(|| format!("failed to create {}", runner_dir.display()))?;
    let path = catalog_path(runner_dir, binary);
    write_if_changed(&path, json)?;
    Ok(path)
}

/// Whether a saved model list is usable for `model`: it parses and, when a model is named,
/// lists it (hidden models included, which Codex still accepts).
fn lists_model(json: &str, model: Option<&str>) -> bool {
    let Ok(value) = serde_json::from_str::<Value>(json) else {
        return false;
    };
    let Some(models) = value["models"].as_array() else {
        return false;
    };
    model.is_none_or(|model| models.iter().any(|m| m["slug"].as_str() == Some(model)))
}

/// A TOML basic string, for `-c` values.
fn toml_string(s: &str) -> String {
    toml::Value::String(s.to_string()).to_string()
}

/// Write `content` to `path` unless it is already there. Writes go through a temporary file and
/// a rename, so a parallel call never reads a half-written file.
fn write_if_changed(path: &Path, content: &str) -> Result<()> {
    if std::fs::read_to_string(path).is_ok_and(|c| c == content) {
        return Ok(());
    }
    let tmp = path.with_extension(format!(
        "tmp-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    std::fs::write(&tmp, content).with_context(|| format!("failed to write {}", tmp.display()))?;
    std::fs::rename(&tmp, path).with_context(|| format!("failed to write {}", path.display()))
}

/// The lines of Codex's stderr that report errors; the last few lines when none do. Codex
/// echoes the prompt on stderr, which must not end up in error messages.
fn error_lines(stderr: &str) -> String {
    let errors = error_only(stderr);
    if !errors.is_empty() {
        return errors;
    }
    let lines: Vec<&str> = stderr
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    lines[lines.len().saturating_sub(3)..].join("\n")
}

/// Only the lines of Codex's stderr that report errors, joined; empty when none do.
fn error_only(stderr: &str) -> String {
    stderr
        .lines()
        .map(str::trim)
        .filter(|l| {
            let lower = l.to_ascii_lowercase();
            lower.starts_with("error") || lower.starts_with("fatal")
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Parse `codex debug models`: `{"models": [{"slug", "visibility", "supported_reasoning_levels":
/// [{"effort"}], "default_reasoning_level"}]}`. Hidden models are skipped.
fn parse_models(json: &str) -> Result<Vec<ModelInfo>> {
    let value: Value =
        serde_json::from_str(json).context("`codex debug models` did not print JSON")?;
    let models = value["models"]
        .as_array()
        .context("`codex debug models` printed no model list")?;
    Ok(models
        .iter()
        .filter(|m| m["visibility"].as_str().is_none_or(|v| v == "list"))
        .filter_map(|m| {
            let id = m["slug"].as_str()?.to_string();
            let efforts = m["supported_reasoning_levels"]
                .as_array()
                .map(|levels| {
                    levels
                        .iter()
                        .filter_map(|l| l["effort"].as_str().map(str::to_string))
                        .collect()
                })
                .unwrap_or_default();
            let default_effort = m["default_reasoning_level"].as_str().map(str::to_string);
            Some(ModelInfo {
                id,
                efforts,
                default_effort,
            })
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(cmd: &Command) -> Vec<String> {
        cmd.get_args()
            .map(|a| a.to_string_lossy().into_owned())
            .collect()
    }

    #[test]
    fn command_turns_tools_off_and_reads_stdin() {
        let engine = CodexCliEngine::new(
            "codex".into(),
            Some("m1".into()),
            Some("high".into()),
            PathBuf::from("/tmp/runner"),
        );
        let a = args(&engine.command(
            Path::new("/tmp/runner/i \"x\".md"),
            Some(Path::new("/tmp/runner/codex-models-1.json")),
        ));
        for flag in ["--ephemeral", "--ignore-user-config", "--strict-config"] {
            assert!(a.iter().any(|x| x == flag), "{flag} in {a:?}");
        }
        assert!(a.windows(2).any(|w| w == ["--sandbox", "read-only"]));
        assert!(a.windows(2).any(|w| w == ["--disable", "shell_tool"]));
        assert!(a.windows(2).any(|w| w == ["-c", "web_search=\"disabled\""]));
        let file = a
            .iter()
            .find(|x| x.starts_with("model_instructions_file="))
            .unwrap();
        let parsed: toml::Table = toml::from_str(file).unwrap();
        assert_eq!(
            parsed["model_instructions_file"].as_str(),
            Some("/tmp/runner/i \"x\".md")
        );
        assert!(a
            .windows(2)
            .any(|w| w == ["-c", "model_reasoning_effort=\"high\""]));
        assert!(a.windows(2).any(|w| {
            w == [
                "-c",
                "model_catalog_json=\"/tmp/runner/codex-models-1.json\"",
            ]
        }));
        assert!(a.windows(2).any(|w| w == ["--model", "m1"]));
        assert_eq!(a.last().map(String::as_str), Some("-"));
        assert_eq!(engine.name(), "codex-cli:m1:high");

        let plain = CodexCliEngine::new("codex".into(), None, None, PathBuf::from("/r"));
        let a = args(&plain.command(Path::new("/r/i.md"), None));
        assert!(!a.iter().any(|x| {
            x == "--model" || x.starts_with("model_reasoning") || x.starts_with("model_catalog")
        }));
        assert_eq!(plain.name(), "codex-cli:default");
    }

    #[test]
    fn parses_listed_models_with_efforts() {
        let json = r#"{"models": [
            {"slug": "a", "visibility": "list", "default_reasoning_level": "low",
             "supported_reasoning_levels": [{"effort": "low"}, {"effort": "high"}]},
            {"slug": "hidden", "visibility": "hide"},
            {"slug": "b"}
        ]}"#;
        let models = parse_models(json).unwrap();
        assert_eq!(
            models,
            vec![
                ModelInfo {
                    id: "a".into(),
                    efforts: vec!["low".into(), "high".into()],
                    default_effort: Some("low".into()),
                },
                ModelInfo::id_only("b"),
            ]
        );
        assert!(parse_models("not json").is_err());
        assert!(parse_models("{}").is_err());
    }

    #[test]
    fn saved_list_is_used_only_when_it_lists_the_model() {
        let json = r#"{"models": [{"slug": "a"}, {"slug": "hidden", "visibility": "hide"}]}"#;
        assert!(lists_model(json, None));
        assert!(lists_model(json, Some("a")));
        assert!(lists_model(json, Some("hidden")));
        assert!(!lists_model(json, Some("b")));
        assert!(!lists_model("", None));
        assert!(!lists_model("{}", None));
    }

    #[test]
    fn saved_lists_are_kept_per_command_and_only_when_they_parse() {
        let dir = std::env::temp_dir().join(format!("aj-codex-list-{}", std::process::id()));
        let a = catalog_path(&dir, "codex");
        assert_eq!(a.parent(), Some(dir.as_path()));
        assert_ne!(a, catalog_path(&dir, "/opt/codex"));
        assert!(save_catalog(&dir, "codex", "not json").is_err());
        let json = r#"{"models": [{"slug": "a"}]}"#;
        assert_eq!(save_catalog(&dir, "codex", json).unwrap(), a);
        assert_eq!(std::fs::read_to_string(&a).unwrap(), json);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn error_text_leaves_the_echoed_prompt_out() {
        let stderr = "OpenAI Codex v0.1\n--------\nuser\nsecret session text\n\nERROR: You've hit your usage limit\n";
        assert_eq!(error_lines(stderr), "ERROR: You've hit your usage limit");
        assert_eq!(
            error_lines("Error: Unknown feature flag: x\n"),
            "Error: Unknown feature flag: x"
        );
        assert_eq!(error_lines("a\nb\nc\nd\n"), "b\nc\nd");
    }

    #[test]
    fn instructions_file_is_written_once() {
        let dir = std::env::temp_dir().join(format!("aj-codex-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(INSTRUCTIONS_FILE);
        write_if_changed(&path, "one").unwrap();
        write_if_changed(&path, "one").unwrap();
        write_if_changed(&path, "two").unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "two");
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        std::fs::remove_dir_all(&dir).ok();
    }
}
