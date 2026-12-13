//! The year's narrative: a year in review written from the year's monthly reports in two steps
//! (docs/SPEC.md, "Year in review", "The narrative").
//!
//! Step 1 reviews each project on its own from its monthly sections and its numbers, in
//! parallel, and returns JSON. Step 2 writes the year from every project's review in one
//! request, also as JSON; the program checks it (`checks`) and writes the Markdown
//! (`narrative`). The version's manifest keeps each project's review, so Update reviews only
//! the projects whose monthly sections changed and always writes the year again. Another motto
//! asks for the motto alone and saves a version that differs only in it.

mod checks;
mod inputs;
mod material;
mod motto;
pub mod narrative;

pub use checks::{ProjectLevel, ProjectReview};
pub use motto::{another_motto, MottoResult};
pub use narrative::{ChronicleLine, Foundation, Item, ItemLevel, Narrative, ProjectBlock};

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use aj_store::{NewReportVersion, ReportOrigin, Store};
use anyhow::{bail, Context, Result};
use chrono::TimeZone;
use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};

use self::checks::{check_draft, parse_draft, parse_review};
use self::inputs::{facts, gather, read_sections, unreported};
use self::material::ProjectInput;
use crate::anchors::{self, AnchorCheck};
use crate::digest;
use crate::engine::Engine;
use crate::lang::Language;
use crate::manifest::{self, CurrentInputs, Manifest};
use crate::period::Year;
use crate::progress::Progress;
use crate::prompt_library::{self, PromptVars, KIND_YEARLY};
use crate::report_io::{self, ReportMode, ReportOptions, Staleness};
use crate::stage1::is_cancelled;
use crate::warning::Warning;

/// Options of a year in review.
pub type YearlyOptions = ReportOptions<Year>;

/// What generating a year in review would take, without calling a model.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct YearlyEstimate {
    /// Months with a monthly report, oldest first.
    pub months_reported: Vec<String>,
    /// Active months without a monthly report.
    pub unreported_months: Vec<String>,
    /// Projects with monthly sections: a full generation makes one request for each, plus one.
    pub projects: usize,
    /// `None` when the review is up to date or has no version to compare with.
    pub staleness: Option<Staleness>,
    /// Requests an Update would make; `None` when it would not update a version.
    pub update_requests: Option<usize>,
}

#[derive(Debug, Clone, Default)]
pub struct YearlyResult {
    pub markdown: String,
    /// Monthly reports read.
    pub months_used: usize,
    pub unreported_months: Vec<String>,
    pub updated: bool,
    /// Projects reviewed again (step 1).
    pub projects_reviewed: Vec<String>,
    /// Projects whose review was kept from the previous version.
    pub reviews_kept: usize,
    pub warnings: Vec<Warning>,
    pub anchors: AnchorCheck,
    /// Characters of every request together.
    pub prompt_chars: usize,
    pub version_id: Option<i64>,
    pub prompt_name: String,
}

/// The manifest of a year in review: the shared one (each project's monthly section hashes,
/// keyed by month, and who reviewed it) plus each project's review and final level. Its JSON
/// is a superset of [`Manifest`]'s, so shared readers (who wrote a version) read it as one.
#[derive(Debug, Clone, Default)]
struct YearlyManifest {
    base: Manifest,
    reviews: BTreeMap<String, StoredReview>,
}

#[derive(Serialize, Deserialize)]
struct YearlyManifestJson {
    prompt_hash: String,
    projects: BTreeMap<String, manifest::ProjectEntry>,
    #[serde(default)]
    reviews: BTreeMap<String, StoredReview>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct StoredReview {
    /// The level step 2 gave (`key`, `other`, `none`).
    #[serde(default)]
    level: String,
    review: ProjectReview,
}

impl YearlyManifest {
    fn parse(json: &str) -> Option<Self> {
        let j: YearlyManifestJson = serde_json::from_str(json).ok()?;
        Some(Self {
            base: Manifest {
                prompt_hash: j.prompt_hash,
                projects: j.projects,
            },
            reviews: j.reviews,
        })
    }

    fn to_json(&self) -> Result<String> {
        Ok(serde_json::to_string(&YearlyManifestJson {
            prompt_hash: self.base.prompt_hash.clone(),
            projects: self.base.projects.clone(),
            reviews: self.reviews.clone(),
        })?)
    }
}

/// The yearly prompt with its fixed rules, and the hash a version records: it covers the
/// internal step-1 prompt too, so changing either makes the review stale.
fn instructions(body: &str, year: Year, lang: &Language) -> (String, String) {
    let set = lang.prompts();
    let key = year.key();
    let text = prompt_library::assemble_with_rules(
        body,
        &PromptVars {
            period: Some(&key),
            ..Default::default()
        },
        set.yearly_rules,
    );
    let hash = digest::hash_parts(&[&text, set.yearly_project]);
    (text, hash)
}

fn stale(
    store: &Store,
    m: &YearlyManifest,
    current: &CurrentInputs,
    prompt_hash: &str,
) -> Result<Option<Staleness>> {
    let d = manifest::diff(&m.base, current);
    let prompt_changed = m.base.prompt_hash != prompt_hash;
    if !d.is_stale() && !prompt_changed {
        return Ok(None);
    }
    let mut projects = Vec::new();
    if prompt_changed {
        projects.extend(current.values().map(|e| e.name.clone()));
    } else {
        projects.extend(d.to_write().iter().map(|k| current[k].name.clone()));
    }
    for key in &d.removed {
        projects.push(report_io::project_name(store, key, &m.base.projects[key])?);
    }
    Ok(Some(Staleness {
        new_slices: d.new_slices,
        changed_slices: d.changed_slices,
        removed_slices: d.removed_slices,
        retry_slices: 0,
        projects,
    }))
}

/// The current version's manifest and language, if it has one.
fn current_manifest(
    store: &Store,
    year: Year,
) -> Result<Option<(YearlyManifest, &'static Language)>> {
    let Some(v) = store.current_report_version(KIND_YEARLY, &year.key(), None)? else {
        return Ok(None);
    };
    let Some(m) = v.input_manifest.as_deref().and_then(YearlyManifest::parse) else {
        return Ok(None);
    };
    Ok(Some((m, report_io::version_language(&v.language))))
}

/// Whether the current review is out of date: a monthly section added or changed, a project
/// gone, or the default yearly prompt changed. Cheap: reads only monthly reports.
pub fn staleness(store: &Store, year: Year) -> Result<Option<Staleness>> {
    let Some((m, lang)) = current_manifest(store, year)? else {
        return Ok(None);
    };
    let sections = read_sections(store, year)?;
    let prompt = prompt_library::default_prompt(store, KIND_YEARLY, lang)?;
    let (_, hash) = instructions(&prompt.body, year, lang);
    stale(store, &m, &sections.current, &hash)
}

/// Monthly report coverage, request counts and staleness, without calling a model.
pub fn estimate_yearly<Tz: TimeZone>(
    store: &Store,
    tz: &Tz,
    year: Year,
    now: chrono::DateTime<chrono::Utc>,
) -> Result<YearlyEstimate> {
    let inputs = gather(store, tz, year, now)?;
    let staleness = staleness(store, year)?;
    let update_requests = match (&staleness, current_manifest(store, year)?) {
        (Some(s), Some(_)) => {
            let written = s
                .projects
                .iter()
                .filter(|name| inputs.sections.projects.iter().any(|p| &p.name == *name))
                .count();
            Some(written + 1)
        }
        _ => None,
    };
    Ok(YearlyEstimate {
        months_reported: inputs.sections.reported.iter().cloned().collect(),
        unreported_months: unreported(&inputs),
        projects: inputs.sections.projects.len(),
        staleness,
        update_requests,
    })
}

/// Ask for JSON and parse it, asking once more when it cannot be read.
pub(super) fn ask_json<T>(
    engine: &dyn Engine,
    prompt: &str,
    parse: impl Fn(&str) -> Result<T>,
    cancel: Option<&Arc<AtomicBool>>,
) -> Result<(T, usize)> {
    let output = engine.complete(prompt)?;
    match parse(&output) {
        Ok(v) => Ok((v, prompt.chars().count())),
        Err(first) => {
            if is_cancelled(cancel) {
                bail!("report generation was cancelled");
            }
            let retry = format!(
                "{prompt}\n\n---\n\nThe previous answer could not be read as the required JSON object ({first:#}). Return only the JSON object, with nothing before or after it."
            );
            let v = parse(&engine.complete(&retry)?)
                .context("the model's answer could not be read as JSON")?;
            Ok((v, prompt.chars().count() + retry.chars().count()))
        }
    }
}

/// What one project's step-1 worker produced.
struct Reviewed {
    key: String,
    name: String,
    chars: usize,
    review: Result<ProjectReview>,
}

fn review_project(
    engine: &dyn Engine,
    instructions: &str,
    year: Year,
    p: &ProjectInput,
    cancel: Option<&Arc<AtomicBool>>,
) -> Reviewed {
    let prompt = material::review_prompt(instructions, year.number(), p);
    let months = p.months();
    let result = if is_cancelled(cancel) {
        Err(anyhow::anyhow!("report generation was cancelled"))
    } else {
        ask_json(engine, &prompt, |out| parse_review(out, &months), cancel)
    };
    let (review, chars) = match result {
        Ok((r, chars)) => (Ok(r), chars),
        Err(e) => (Err(e), prompt.chars().count()),
    };
    Reviewed {
        key: p.key.clone(),
        name: p.name.clone(),
        chars,
        review,
    }
}

/// Write (or update) the year in review of `opts.period`.
pub fn generate_yearly<Tz: TimeZone>(
    store: &mut Store,
    engine: &dyn Engine,
    tz: &Tz,
    opts: &YearlyOptions,
    progress: &mut dyn FnMut(&Progress),
) -> Result<YearlyResult> {
    let year = opts.period;
    let key = year.key();
    let lang = opts.language;
    let mut result = YearlyResult::default();
    let engine_name = engine.name();
    let prompt_row = prompt_library::resolve(store, KIND_YEARLY, lang, opts.prompt.as_deref())?;
    result.prompt_name = prompt_row.name.clone();

    let inputs = gather(store, tz, year, opts.now)?;
    result.months_used = inputs.sections.reported.len();
    result.unreported_months = unreported(&inputs);
    if inputs.sections.projects.is_empty() {
        if !result.unreported_months.is_empty() {
            bail!(
                "{key} has no monthly reports yet (active months without one: {}); generate the monthly reports first",
                result.unreported_months.join(", ")
            );
        }
        bail!("{key} has no monthly reports with usable project sections");
    }
    if !result.unreported_months.is_empty() {
        result.warnings.push(Warning::MonthsWithoutReport {
            months: result.unreported_months.clone(),
        });
    }

    let (text, prompt_hash) = instructions(&prompt_row.body, year, lang);
    let year_instructions = prompt_library::with_language(&text, lang);
    let review_instructions = format!(
        "{}\n{}",
        lang.prompts().yearly_project.trim(),
        lang.json_instruction()
    );
    let current = inputs.sections.current.clone();

    // ---- Decide which projects to review again -------------------------------
    let base = match opts.mode {
        ReportMode::Update if !opts.dry_run => {
            let base = current_manifest(store, year)?;
            if base.is_none() {
                result.warnings.push(Warning::NoPreviousVersion);
            }
            base
        }
        _ => None,
    };
    let to_review: BTreeSet<String> = match &base {
        Some((m, base_lang))
            if m.base.prompt_hash == prompt_hash && std::ptr::eq(*base_lang, lang) =>
        {
            if stale(store, m, &current, &prompt_hash)?.is_none() {
                bail!("the year in review for {key} is already up to date");
            }
            let d = manifest::diff(&m.base, &current);
            current
                .keys()
                .filter(|k| d.to_write().contains(k) || !m.reviews.contains_key(*k))
                .cloned()
                .collect()
        }
        _ => current.keys().cloned().collect(),
    };
    let kept: BTreeMap<String, ProjectReview> = match &base {
        Some((m, _)) => m
            .reviews
            .iter()
            .filter(|(k, _)| current.contains_key(*k) && !to_review.contains(*k))
            .map(|(k, r)| (k.clone(), r.review.clone()))
            .collect(),
        None => BTreeMap::new(),
    };
    let reviewing: Vec<&ProjectInput> = inputs
        .sections
        .projects
        .iter()
        .filter(|p| to_review.contains(&p.key))
        .collect();

    if opts.dry_run {
        let mut out = String::new();
        for p in &reviewing {
            out.push_str(&material::review_prompt(
                &review_instructions,
                year.number(),
                p,
            ));
            out.push_str("\n\n");
        }
        out.push_str("=== Step 2: the year, from each project's review above ===\n");
        out.push_str(&material::year_prompt(
            &year_instructions,
            &inputs.stats,
            &inputs.sections.reported,
            &inputs.active,
            &[],
        ));
        result.prompt_chars = out.chars().count();
        result.markdown = out;
        return Ok(result);
    }

    // ---- Step 1: review each project, in parallel ----------------------------
    let concurrency = opts.concurrency.max(1);
    if !reviewing.is_empty() {
        progress(&Progress::ReviewingProjects {
            count: reviewing.len(),
            concurrency,
        });
    }
    let mut reviews: BTreeMap<String, ProjectReview> = kept;
    result.reviews_kept = reviews.len();
    let mut failures = Vec::new();
    for batch in reviewing.chunks(concurrency) {
        if is_cancelled(opts.cancel.as_ref()) {
            bail!("report generation was cancelled");
        }
        let done: Vec<Reviewed> = std::thread::scope(|scope| {
            let handles: Vec<_> = batch
                .iter()
                .map(|p| {
                    let instructions = &review_instructions;
                    let cancel = opts.cancel.as_ref();
                    scope.spawn(move || review_project(engine, instructions, year, p, cancel))
                })
                .collect();
            handles
                .into_iter()
                .map(|h| h.join().expect("project review thread panicked"))
                .collect()
        });
        for r in done {
            progress(&Progress::ProjectReviewed {
                project: r.name.clone(),
                ok: r.review.is_ok(),
            });
            result.prompt_chars += r.chars;
            match r.review {
                Ok(review) => {
                    result.projects_reviewed.push(r.name);
                    reviews.insert(r.key, review);
                }
                Err(e) => failures.push(format!("{}: {e:#}", r.name)),
            }
        }
    }
    if !failures.is_empty() {
        bail!(
            "some projects could not be reviewed: {}",
            failures.join("; ")
        );
    }

    // ---- Step 2: the year ----------------------------------------------------
    if is_cancelled(opts.cancel.as_ref()) {
        bail!("report generation was cancelled");
    }
    progress(&Progress::WritingYear {
        projects: reviews.len(),
    });
    let pairs: Vec<(&ProjectInput, &ProjectReview)> = inputs
        .sections
        .projects
        .iter()
        .filter_map(|p| Some((p, reviews.get(&p.key)?)))
        .collect();
    let prompt = material::year_prompt(
        &year_instructions,
        &inputs.stats,
        &inputs.sections.reported,
        &inputs.active,
        &pairs,
    );
    let (draft, chars) = ask_json(engine, &prompt, parse_draft, opts.cancel.as_ref())?;
    result.prompt_chars += chars;
    let facts = facts(&inputs, year, lang);
    let (narrative, check) = check_draft(&draft, &facts, lang.yearly());
    result.anchors = check;
    if narrative.achievements.is_empty() && narrative.projects.is_empty() {
        bail!("the model wrote no achievements and no projects for {key}");
    }
    result.markdown = narrative::render(&narrative, lang.yearly());
    result.updated = base.is_some();

    // ---- Save ----------------------------------------------------------------
    let level_of = |name: &str| -> &'static str {
        match narrative.projects.iter().find(|p| p.name == name) {
            Some(p) if p.key => ProjectLevel::Key.as_str(),
            Some(_) => ProjectLevel::Other.as_str(),
            None => ProjectLevel::NotMentioned.as_str(),
        }
    };
    let mut new_manifest = YearlyManifest {
        base: Manifest {
            prompt_hash,
            projects: BTreeMap::new(),
        },
        reviews: BTreeMap::new(),
    };
    for (k, mut entry) in current {
        let reviewed_now = to_review.contains(&k);
        entry.engine = match (&base, reviewed_now) {
            (Some((m, _)), false) => m.base.projects.get(&k).and_then(|e| e.engine.clone()),
            _ => Some(engine_name.clone()),
        };
        if let Some(review) = reviews.remove(&k) {
            new_manifest.reviews.insert(
                k.clone(),
                StoredReview {
                    level: level_of(&entry.name).to_string(),
                    review,
                },
            );
        }
        new_manifest.base.projects.insert(k, entry);
    }
    if is_cancelled(opts.cancel.as_ref()) {
        bail!("report generation was cancelled");
    }
    let input_hash = digest::hex(&Sha256::digest(result.markdown.as_bytes()));
    let manifest_json = new_manifest.to_json()?;
    result.version_id = Some(store.save_report_version(&NewReportVersion {
        report_type: KIND_YEARLY,
        period_key: &key,
        project_id: None,
        origin: ReportOrigin::Generated,
        markdown: &result.markdown,
        engine: Some(&engine_name),
        input_hash: Some(&input_hash),
        prompt_id: Some(prompt_row.id),
        prompt_name: Some(&prompt_row.name),
        prompt_snapshot: Some(&prompt_row.body),
        input_manifest: Some(&manifest_json),
        language: lang.tag,
    })?);
    Ok(result)
}

/// Whether a year has a review, and whether it is current.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ReviewStatus {
    NotGenerated,
    Current,
    Stale,
}

/// The status of the year's review: not generated, current, or stale.
pub fn status(store: &Store, year: Year) -> Result<ReviewStatus> {
    if store
        .current_report_version(KIND_YEARLY, &year.key(), None)?
        .is_none()
    {
        return Ok(ReviewStatus::NotGenerated);
    }
    Ok(match staleness(store, year)? {
        Some(_) => ReviewStatus::Stale,
        None => ReviewStatus::Current,
    })
}

/// How many monthly reports a version was written from, from its manifest.
pub fn months_read(input_manifest: &str) -> usize {
    YearlyManifest::parse(input_manifest)
        .map(|m| {
            m.base
                .projects
                .values()
                .flat_map(|e| e.slices.keys())
                .collect::<BTreeSet<_>>()
                .len()
        })
        .unwrap_or(0)
}

/// A stored review read back into its parts, in the language it was written in.
pub fn read(markdown: &str, language: &str) -> Option<Narrative> {
    narrative::parse(markdown, report_io::version_language(language).yearly())
}

/// The review as Markdown for reading outside Lantai: month anchors become month references
/// that name their project (`[2026-04 · app]`), except inside that project's own section,
/// whose heading already does (`[2026-04]`). `names` maps project IDs to names.
pub fn copy_text(markdown: &str, names: &HashMap<i64, String>) -> String {
    let mut heading: Option<&str> = None;
    let mut lines = Vec::new();
    for line in markdown.split('\n') {
        if let Some(h) = line.strip_prefix("## ") {
            heading = Some(h.trim());
        }
        lines.push(anchors::months_as_references(
            line,
            |month, project| match names.get(&project) {
                Some(name) if heading != Some(name.as_str()) => format!("{month} · {name}"),
                _ => month.to_string(),
            },
        ));
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests;
