//! Rule matching: given the features of a session and all rules, decide which project it belongs to.
//!
//! Pure logic, so it is easy to test in isolation and can later back a "which sessions would this rule match" preview in the UI.

use aj_store::{NewRule, RuleRow, SessionRow};
use anyhow::{bail, Context, Result};
use regex::{Regex, RegexBuilder};
use std::collections::HashMap;

use super::git::normalize_remote;

pub const RULE_PATH_PREFIX: &str = "path_prefix";
pub const RULE_GIT_REMOTE: &str = "git_remote";
pub const RULE_REGEX: &str = "regex";

pub const REGEX_FIELDS: [&str; 4] = ["title", "first_prompt", "cwd", "any"];

/// Session features used for matching.
#[derive(Debug, Clone, Default)]
pub struct MatchContext<'a> {
    /// Normalized working directory.
    pub cwd: Option<&'a str>,
    pub git_root: Option<&'a str>,
    pub git_remote: Option<&'a str>,
    pub title: Option<&'a str>,
    pub first_prompt: Option<&'a str>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuleMatch {
    pub rule_id: i64,
    pub project_id: i64,
    pub auto_apply: bool,
    /// Reason for the match, shown to the user.
    pub reason: String,
}

fn path_matches(path: &str, prefix: &str) -> bool {
    let prefix = prefix.trim_end_matches('/');
    path == prefix
        || path
            .strip_prefix(prefix)
            .is_some_and(|rest| rest.starts_with('/'))
}

fn compile_regex(pattern: &str) -> Result<Regex> {
    RegexBuilder::new(pattern)
        .case_insensitive(true)
        .build()
        .with_context(|| format!("invalid regular expression: {pattern}"))
}

/// Validate a rule before adding it. Returns the canonical pattern.
pub fn validate_rule(rule_type: &str, target_field: Option<&str>, pattern: &str) -> Result<String> {
    let pattern = pattern.trim();
    if pattern.is_empty() {
        bail!("rule pattern must not be empty");
    }
    match rule_type {
        RULE_PATH_PREFIX => {
            if !pattern.starts_with('/') {
                bail!("a path rule must be an absolute path: {pattern}");
            }
            Ok(pattern.trim_end_matches('/').to_string())
        }
        RULE_GIT_REMOTE => Ok(normalize_remote(pattern)),
        RULE_REGEX => {
            let field = target_field.unwrap_or("any");
            if !REGEX_FIELDS.contains(&field) {
                bail!(
                    "the field of a regex rule must be one of {}, got {field}",
                    REGEX_FIELDS.join(", ")
                );
            }
            compile_regex(pattern)?;
            Ok(pattern.to_string())
        }
        other => bail!("unknown rule type: {other}"),
    }
}

/// Rule patterns as a person gives them, by kind, with the settings they share.
#[derive(Debug, Clone, Copy, Default)]
pub struct RuleInput<'a> {
    pub paths: &'a [String],
    pub remotes: &'a [String],
    pub regexes: &'a [String],
    /// What regex rules match against: one of [`REGEX_FIELDS`].
    pub regex_field: &'a str,
    pub auto_apply: bool,
}

/// A validated rule with its canonical pattern, ready to store.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidRule<'a> {
    pub rule_type: &'static str,
    pub target_field: Option<&'a str>,
    pub pattern: String,
    pub auto_apply: bool,
}

impl ValidRule<'_> {
    pub fn as_new(&self) -> NewRule<'_> {
        NewRule {
            rule_type: self.rule_type,
            target_field: self.target_field,
            pattern: &self.pattern,
            auto_apply: self.auto_apply,
        }
    }
}

/// Validate every rule of `input` (paths, then remotes, then regexes) before any is stored,
/// so that one wrong pattern stores nothing.
pub fn validate_rules<'a>(input: &RuleInput<'a>) -> Result<Vec<ValidRule<'a>>> {
    let groups: [(&'static str, &[String], Option<&'a str>); 3] = [
        (RULE_PATH_PREFIX, input.paths, None),
        (RULE_GIT_REMOTE, input.remotes, None),
        (RULE_REGEX, input.regexes, Some(input.regex_field)),
    ];
    let mut out = Vec::new();
    for (rule_type, patterns, target_field) in groups {
        for raw in patterns {
            out.push(ValidRule {
                rule_type,
                target_field,
                pattern: validate_rule(rule_type, target_field, raw)?,
                auto_apply: input.auto_apply,
            });
        }
    }
    Ok(out)
}

/// Prepared once per pass. Keep creation order for ties and regex matches.
#[derive(Default)]
pub struct RuleMatcher {
    paths: Vec<RuleRow>,
    remotes: HashMap<String, RuleRow>,
    regexes: Vec<(RuleRow, Regex)>,
    needs_prompt: bool,
}

impl RuleMatcher {
    pub fn new(rules: impl IntoIterator<Item = RuleRow>) -> Self {
        let mut matcher = Self::default();
        for rule in rules {
            match rule.rule_type.as_str() {
                RULE_PATH_PREFIX => matcher.paths.push(rule),
                RULE_GIT_REMOTE => {
                    matcher
                        .remotes
                        .entry(normalize_remote(&rule.pattern))
                        .or_insert(rule);
                }
                RULE_REGEX => {
                    // A malformed stored rule must not disable later rules.
                    if let Ok(re) = compile_regex(&rule.pattern) {
                        matcher.needs_prompt |= matches!(
                            rule.target_field.as_deref(),
                            None | Some("any" | "first_prompt")
                        );
                        matcher.regexes.push((rule, re));
                    }
                }
                _ => {}
            }
        }
        matcher
    }

    pub fn needs_prompt(&self) -> bool {
        self.needs_prompt
    }

    /// Longest path first, then repository, then the oldest matching regex.
    pub fn best_match(&self, ctx: &MatchContext) -> Option<RuleMatch> {
        let hit = |rule: &RuleRow, reason: String| RuleMatch {
            rule_id: rule.id,
            project_id: rule.project_id,
            auto_apply: rule.auto_apply,
            reason,
        };

        let path_hit = self
            .paths
            .iter()
            .filter(|r| {
                [ctx.cwd, ctx.git_root]
                    .into_iter()
                    .flatten()
                    .any(|p| path_matches(p, &r.pattern))
            })
            .max_by_key(|r| r.pattern.len());
        if let Some(rule) = path_hit {
            return Some(hit(rule, format!("directory {}", rule.pattern)));
        }

        if let Some(remote) = ctx.git_remote.filter(|_| !self.remotes.is_empty()) {
            if let Some(rule) = self.remotes.get(&normalize_remote(remote)) {
                return Some(hit(rule, format!("repository {}", rule.pattern)));
            }
        }

        for (rule, re) in &self.regexes {
            let field = rule.target_field.as_deref().unwrap_or("any");
            let candidates: [(&str, &str, Option<&str>); 3] = [
                ("title", "title", ctx.title),
                ("first_prompt", "first input", ctx.first_prompt),
                ("cwd", "directory", ctx.cwd),
            ];
            for (name, label, value) in candidates {
                if (field == "any" || field == name) && value.is_some_and(|v| re.is_match(v)) {
                    return Some(hit(rule, format!("{label} matches /{}/", rule.pattern)));
                }
            }
        }
        None
    }
}

/// Return `session`'s repository root (or working directory if not in a repo) when no
/// `path_prefix` rule covers it yet, so the UI or CLI can suggest creating a rule.
pub fn uncovered_path(rules: &[RuleRow], session: &SessionRow) -> Option<String> {
    let root = session
        .git_root
        .as_deref()
        .or(session.detected_cwd.as_deref())?;
    let covered = rules
        .iter()
        .any(|r| r.rule_type == RULE_PATH_PREFIX && path_matches(root, &r.pattern));
    (!covered).then(|| root.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rule_sets_are_validated_whole_and_canonicalized() {
        let paths = ["/work/app/".to_string()];
        let regexes = ["^fix".to_string()];
        let input = RuleInput {
            paths: &paths,
            regexes: &regexes,
            regex_field: "title",
            auto_apply: true,
            ..Default::default()
        };
        let rules = validate_rules(&input).unwrap();
        assert_eq!(
            rules
                .iter()
                .map(|r| (r.rule_type, r.target_field, r.pattern.as_str()))
                .collect::<Vec<_>>(),
            [
                (RULE_PATH_PREFIX, None, "/work/app"),
                (RULE_REGEX, Some("title"), "^fix")
            ]
        );
        assert!(rules.iter().all(|r| r.auto_apply));

        let bad = ["relative/path".to_string()];
        let err = validate_rules(&RuleInput {
            paths: &bad,
            regexes: &regexes,
            regex_field: "any",
            ..Default::default()
        })
        .unwrap_err();
        assert!(err.to_string().contains("absolute path"));
    }

    fn rule(
        id: i64,
        project_id: i64,
        rule_type: &str,
        field: Option<&str>,
        pattern: &str,
    ) -> RuleRow {
        RuleRow {
            id,
            project_id,
            rule_type: rule_type.into(),
            target_field: field.map(str::to_string),
            pattern: pattern.into(),
            auto_apply: false,
        }
    }

    #[test]
    fn longest_path_wins_and_prefix_respects_boundaries() {
        let rules = vec![
            rule(1, 10, RULE_PATH_PREFIX, None, "/work/app"),
            rule(2, 20, RULE_PATH_PREFIX, None, "/work/app/docs"),
        ];
        let matcher = RuleMatcher::new(rules);
        let at = |cwd| {
            matcher
                .best_match(&MatchContext {
                    cwd: Some(cwd),
                    ..Default::default()
                })
                .map(|m| m.project_id)
        };
        assert_eq!(at("/work/app/docs/a"), Some(20));
        assert_eq!(at("/work/app/src"), Some(10));
        assert_eq!(at("/work/application"), None);
        // The working directory is outside the rule, but the root of its repository matches.
        let ctx = MatchContext {
            cwd: Some("/elsewhere/wt"),
            git_root: Some("/work/app"),
            ..Default::default()
        };
        assert_eq!(matcher.best_match(&ctx).unwrap().project_id, 10);
    }

    #[test]
    fn deterministic_evidence_beats_regex() {
        let rules = vec![
            rule(1, 30, RULE_REGEX, Some("title"), "thesis|paper"),
            rule(2, 20, RULE_GIT_REMOTE, None, "github.com/owner/repo"),
            rule(3, 10, RULE_PATH_PREFIX, None, "/work/app"),
        ];
        let matcher = RuleMatcher::new(rules);
        assert!(!matcher.needs_prompt());
        let mut ctx = MatchContext {
            cwd: Some("/work/app"),
            git_remote: Some("git@github.com:owner/repo.git"),
            title: Some("Paper correctness review"),
            ..Default::default()
        };
        assert_eq!(matcher.best_match(&ctx).unwrap().project_id, 10);
        ctx.cwd = Some("/other");
        assert_eq!(matcher.best_match(&ctx).unwrap().project_id, 20);
        ctx.git_remote = None;
        let m = matcher.best_match(&ctx).unwrap();
        assert_eq!(m.project_id, 30);
        assert_eq!(m.reason, "title matches /thesis|paper/");
    }

    #[test]
    fn regex_field_is_respected() {
        let rules = vec![rule(1, 1, RULE_REGEX, Some("first_prompt"), "overleaf")];
        let matcher = RuleMatcher::new(rules);
        assert!(matcher.needs_prompt());
        let by_title = MatchContext {
            title: Some("Overleaf sync"),
            ..Default::default()
        };
        assert_eq!(matcher.best_match(&by_title), None);
        let by_prompt = MatchContext {
            first_prompt: Some("sync the Overleaf version to local"),
            ..Default::default()
        };
        assert!(matcher.best_match(&by_prompt).is_some());
    }

    #[test]
    fn prepared_rules_keep_the_first_remote_and_skip_invalid_regexes() {
        let matcher = RuleMatcher::new([
            rule(1, 1, RULE_REGEX, Some("title"), "("),
            rule(2, 2, RULE_REGEX, None, "alpha"),
            rule(3, 3, RULE_REGEX, Some("title"), "beta"),
            rule(4, 4, RULE_GIT_REMOTE, None, "github.com/A/B.git"),
            rule(5, 5, RULE_GIT_REMOTE, None, "github.com/a/b"),
        ]);
        assert!(matcher.needs_prompt());
        let mut ctx = MatchContext {
            git_remote: Some("github.com/a/b"),
            title: Some("beta"),
            first_prompt: Some("ALPHA"),
            ..Default::default()
        };
        assert_eq!(matcher.best_match(&ctx).unwrap().rule_id, 4);
        ctx.git_remote = None;
        assert_eq!(matcher.best_match(&ctx).unwrap().rule_id, 2);
        ctx.first_prompt = None;
        assert_eq!(matcher.best_match(&ctx).unwrap().rule_id, 3);
    }

    #[test]
    fn validation_normalizes_and_rejects() {
        assert_eq!(
            validate_rule(RULE_PATH_PREFIX, None, "/work/app/").unwrap(),
            "/work/app"
        );
        assert!(validate_rule(RULE_PATH_PREFIX, None, "work/app").is_err());
        assert_eq!(
            validate_rule(RULE_GIT_REMOTE, None, "git@github.com:O/R.git").unwrap(),
            "github.com/o/r"
        );
        assert!(validate_rule(RULE_REGEX, Some("title"), "(unclosed").is_err());
        assert!(validate_rule(RULE_REGEX, Some("body"), "x").is_err());
        assert!(validate_rule("keyword", None, "x").is_err());
    }

    #[test]
    fn uncovered_path_detects_missing_and_covered_roots() {
        let mut session = SessionRow {
            id: 1,
            agent: aj_ir::AgentId::CLAUDE,
            source_session_id: "s1".into(),
            project_id: None,
            assignment_source: aj_store::AssignmentSource::Unassigned,
            suggested_project_id: None,
            suggestion_source: None,
            suggestion_reason: None,
            git_root: Some("/work/app/sub".into()),
            git_remote: None,
            detected_cwd: Some("/work/app/sub/deep".into()),
            git_branch: None,
            title: None,
            user_note: None,
            ignored: false,
            first_active_at: None,
            last_active_at: None,
        };
        let rules = vec![rule(1, 10, RULE_PATH_PREFIX, None, "/work/app")];
        assert_eq!(uncovered_path(&rules, &session), None);

        session.git_root = Some("/work/other".into());
        assert_eq!(
            uncovered_path(&rules, &session).as_deref(),
            Some("/work/other")
        );

        session.git_root = None;
        session.detected_cwd = None;
        assert_eq!(uncovered_path(&rules, &session), None);
    }
}
