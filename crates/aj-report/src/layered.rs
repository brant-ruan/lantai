//! Shared report generation from lower-level project sections. Partial weeks use
//! in-month slice digests instead, with the same versioning and anchor verification.

pub(crate) mod partial;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

use aj_store::{NewReportVersion, ReportOrigin, Store};
use anyhow::{bail, Result};
use chrono::{Datelike, NaiveDate, TimeZone};
use sha2::{Digest as _, Sha256};

use crate::anchors::AnchorCheck;
use crate::digest;
use crate::engine::Engine;
use crate::manifest::{self, project_key, CurrentInputs, ProjectEntry};
use crate::material::{self, Material, MaterialContext, ProjectMaterial, UNASSIGNED};
use crate::period::Month;
use crate::progress::Progress;
use crate::prompt_library::{self, PromptVars};
use crate::report_io::{self, Base, ReportMode, ReportOptions, Staleness};
use crate::stage1::is_cancelled;
use crate::structure::{self, ProjectSection};
use crate::warning::Warning;

/// A period whose reports are material for the level above: a week for a month, a month for a
/// quarter.
pub trait Part: Copy + Ord + Send + Sync {
    fn key(&self) -> String;
    /// The canonical title of its report, used to read the report's sections.
    fn title(&self) -> String;
    /// The days its report covers.
    fn dates(&self) -> Vec<NaiveDate>;
    fn first_day(&self) -> NaiveDate;
    /// What opens its block in the material.
    fn heading(&self) -> String;
    fn uses_slices(&self) -> bool {
        false
    }
}

impl Part for Month {
    fn key(&self) -> String {
        Month::key(self)
    }
    fn title(&self) -> String {
        Month::title(self)
    }
    fn dates(&self) -> Vec<NaiveDate> {
        Month::dates(self)
    }
    fn first_day(&self) -> NaiveDate {
        Month::first_day(self)
    }
    fn heading(&self) -> String {
        self.key()
    }
}

/// A period written from its parts' reports.
pub(crate) struct Layer<P> {
    /// Report kind of the period (`KIND_*`).
    pub kind: &'static str,
    /// Report kind of its parts.
    pub part_kind: &'static str,
    pub key: String,
    pub title: String,
    /// Its parts, oldest first.
    pub parts: Vec<P>,
    /// The warning for active parts that have no report yet.
    pub missing: fn(Vec<String>) -> Warning,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LayeredEstimate {
    pub slices_used: usize,
    pub slices_ignored: usize,
    /// Parts with usable sections or partial-week material.
    pub parts_reported: usize,
    /// Active parts that still have no report (in the requested scope).
    pub unreported_parts: Vec<String>,
    pub estimated_chars: usize,
    /// `None` when the report is up to date or has no version to compare with.
    pub staleness: Option<Staleness>,
}

#[derive(Debug, Clone, Default)]
pub struct LayeredResult {
    pub markdown: String,
    pub slices_used: usize,
    pub slices_ignored: usize,
    pub parts_used: usize,
    pub unreported_parts: Vec<String>,
    pub updated: bool,
    pub projects_written: Vec<String>,
    pub sections_kept: usize,
    pub warnings: Vec<Warning>,
    pub anchors: AnchorCheck,
    /// Characters of all project requests together.
    pub stage2_prompt_chars: usize,
    pub version_id: Option<i64>,
    pub prompt_name: String,
}

/// One project's sections across the parts.
pub(crate) struct ProjectParts<P> {
    pub name: String,
    pub parts: Vec<(P, String)>,
}

/// The parts' report sections by project, and the inputs the report is built from. Reads only
/// complete parts here. Partial inputs are appended separately.
pub(crate) struct Sections<P> {
    pub by_project: BTreeMap<String, ProjectParts<P>>,
    pub current: CurrentInputs,
    /// Parts with at least one usable section or included partial-week slice.
    pub reported: BTreeSet<P>,
    pub estimated_chars: usize,
}

struct Collected<P> {
    partial: partial::Partial<P>,
    materials: Vec<Material>,
    ignored: usize,
    sections: Sections<P>,
    unreported: Vec<String>,
}

fn parse_sections(markdown: &str, title: &str, known_projects: &[String]) -> Vec<ProjectSection> {
    if let Ok(parsed) = structure::validate_user_edit(markdown, title, known_projects) {
        return parsed.sections;
    }
    known_projects
        .iter()
        .chain(std::iter::once(&UNASSIGNED.to_string()))
        .filter_map(|name| {
            structure::extract_project_section(markdown, name).map(|body| ProjectSection {
                project: name.clone(),
                body,
            })
        })
        .collect()
}

pub(crate) fn sections<P: Part>(
    store: &Store,
    layer: &Layer<P>,
    project: Option<&str>,
) -> Result<Sections<P>> {
    let project_rows = store.projects()?;
    let known_projects: Vec<String> = project_rows.iter().map(|p| p.name.clone()).collect();
    let project_ids: BTreeMap<String, i64> = project_rows
        .iter()
        .map(|p| (p.name.to_lowercase(), p.id))
        .collect();

    let mut by_project: BTreeMap<String, ProjectParts<P>> = BTreeMap::new();
    let mut reported = BTreeSet::new();
    let mut estimated_chars = 0usize;
    for &part in layer.parts.iter().filter(|p| !p.uses_slices()) {
        let Some(version) = store.current_report_version(layer.part_kind, &part.key(), None)?
        else {
            continue;
        };
        for sec in parse_sections(&version.markdown, &part.title(), &known_projects) {
            if project.is_some_and(|p| !p.eq_ignore_ascii_case(&sec.project)) {
                continue;
            }
            let clean_body = report_io::strip_stats(&sec.body);
            if clean_body.is_empty() {
                continue;
            }
            let pid = if sec.project.eq_ignore_ascii_case(UNASSIGNED) {
                None
            } else {
                project_ids.get(&sec.project.to_lowercase()).copied()
            };
            estimated_chars += clean_body.chars().count();
            by_project
                .entry(project_key(pid))
                .or_insert_with(|| ProjectParts {
                    name: sec.project.clone(),
                    parts: Vec::new(),
                })
                .parts
                .push((part, clean_body));
            reported.insert(part);
        }
    }

    // The manifest keys each part's section by the part's first day.
    let mut current = CurrentInputs::new();
    for (key, proj) in &by_project {
        let slices: BTreeMap<i64, String> = proj
            .parts
            .iter()
            .map(|(p, body)| {
                (
                    i64::from(p.first_day().num_days_from_ce()),
                    manifest::section_hash(body),
                )
            })
            .collect();
        current.insert(
            key.clone(),
            ProjectEntry {
                name: proj.name.clone(),
                slices,
                ..Default::default()
            },
        );
    }
    Ok(Sections {
        by_project,
        current,
        reported,
        estimated_chars,
    })
}

fn collect<P: Part, Tz: TimeZone>(
    store: &Store,
    tz: &Tz,
    layer: &Layer<P>,
    project: Option<&str>,
    ctx: &MaterialContext,
) -> Result<Collected<P>>
where
    Tz::Offset: std::fmt::Display,
{
    let mut sections = sections(store, layer, project)?;
    let partial = partial::collect(store, tz, layer, project, ctx, &mut sections)?;
    let mut materials = Vec::new();
    let mut ignored = partial.ignored;
    let mut unreported = Vec::new();
    for &part in layer.parts.iter().filter(|p| !p.uses_slices()) {
        let mut active = false;
        for date in part.dates() {
            let day = material::collect(store, tz, &date.to_string(), project, ctx)?;
            active |= !day.materials.is_empty();
            materials.extend(day.materials);
            ignored += day.ignored;
        }
        if active && !sections.reported.contains(&part) {
            unreported.push(part.key());
        }
    }
    Ok(Collected {
        partial,
        materials,
        ignored,
        sections,
        unreported,
    })
}

/// Whether the current report is out of date. Cheap: reads only the parts' reports.
pub(crate) fn staleness<P: Part>(
    store: &Store,
    layer: &Layer<P>,
    project: Option<&str>,
) -> Result<Option<Staleness>> {
    let sections = sections(store, layer, project)?;
    report_io::staleness_for_inputs(store, layer.kind, &layer.key, project, &sections.current)
}

/// The parts' report coverage, slice counts and whether the current report is out of date,
/// without calling any model.
pub(crate) fn estimate<P: Part, Tz: TimeZone>(
    store: &Store,
    tz: &Tz,
    layer: &Layer<P>,
    project: Option<&str>,
    ctx: &MaterialContext,
) -> Result<LayeredEstimate>
where
    Tz::Offset: std::fmt::Display,
{
    let c = collect(store, tz, layer, project, ctx)?;
    Ok(LayeredEstimate {
        slices_used: c.materials.len() + c.partial.len(),
        slices_ignored: c.ignored,
        parts_reported: c.sections.reported.len(),
        unreported_parts: c.unreported,
        estimated_chars: c.sections.estimated_chars,
        staleness: report_io::staleness_for_inputs(
            store,
            layer.kind,
            &layer.key,
            project,
            &c.sections.current,
        )?,
    })
}

/// One project's period, ready to write.
struct ProjectPeriod<P> {
    name: String,
    parts: Vec<(P, String)>,
    stats: String,
    update: String,
}

/// What a project's worker produced.
struct Written {
    name: String,
    prompt_chars: usize,
    section: Result<ProjectSection>,
    warnings: Vec<Warning>,
}

fn render<P: Part>(name: &str, parts: &[(P, String)]) -> ProjectMaterial {
    let mut text = String::new();
    for (p, body) in parts {
        let _ = write!(text, "\n=== {} ===\n{}\n", p.heading(), body.trim_end());
    }
    ProjectMaterial {
        project: name.to_string(),
        text,
        slice_count: parts.len(),
        identity: String::new(),
        compact: None,
    }
}

fn write_project<P: Part, Q>(
    engine: &dyn Engine,
    instructions: &str,
    title: &str,
    pp: ProjectPeriod<P>,
    opts: &ReportOptions<Q>,
) -> Written {
    let mut warnings = Vec::new();
    let material = render(&pp.name, &pp.parts);
    let mut prompt = report_io::build_prompt(instructions, &[material], "Project");
    prompt.push_str(&pp.update);
    let section = if is_cancelled(opts.cancel.as_ref()) {
        Err(anyhow::anyhow!("report generation was cancelled"))
    } else {
        report_io::write_sections(
            engine,
            &prompt,
            title,
            std::slice::from_ref(&pp.name),
            opts.cancel.as_ref(),
            &mut warnings,
            &mut |_| {},
        )
        .and_then(|mut v| {
            v.pop()
                .ok_or_else(|| anyhow::anyhow!("the model wrote no section"))
        })
        .map(|s| report_io::with_stats(s, &pp.stats))
    };
    Written {
        name: pp.name,
        prompt_chars: prompt.chars().count(),
        section,
        warnings,
    }
}

/// Write (or update) the report of `layer`; `opts.period` is the same period.
pub(crate) fn generate<P: Part, Q: Sync, Tz: TimeZone>(
    store: &mut Store,
    engine: &dyn Engine,
    tz: &Tz,
    layer: &Layer<P>,
    opts: &ReportOptions<Q>,
    progress: &mut dyn FnMut(&Progress),
) -> Result<LayeredResult>
where
    Tz::Offset: std::fmt::Display,
{
    let mut result = LayeredResult::default();
    let engine_name = engine.name();
    let period = &layer.key;
    let title = &layer.title;
    let lang = opts.language;
    let prompt_row = prompt_library::resolve(store, layer.kind, lang, opts.prompt.as_deref())?;
    result.prompt_name = prompt_row.name.clone();

    // ---- Collect the parts' sections & slices --------------------------------
    let ctx = MaterialContext {
        engine_name: &engine_name,
        budgets: &opts.budgets,
        now: opts.now,
        language: lang,
    };
    let mut collected = collect(store, tz, layer, opts.project.as_deref(), &ctx)?;
    result.slices_used = collected.materials.len() + collected.partial.len();
    result.slices_ignored = collected.ignored;
    result.parts_used = collected.sections.reported.len();
    result.unreported_parts = collected.unreported;

    let part_kind = layer.part_kind;
    if collected.sections.current.is_empty() {
        if !result.unreported_parts.is_empty() {
            bail!(
                "{period} has no {part_kind} reports yet (active periods without one: {}); generate the {part_kind} reports first",
                result.unreported_parts.join(", ")
            );
        }
        bail!("{period} has no {part_kind} reports with usable project sections");
    }
    if !result.unreported_parts.is_empty() {
        result
            .warnings
            .push((layer.missing)(result.unreported_parts.clone()));
    }

    let instructions = prompt_library::assemble(
        &prompt_row.body,
        &PromptVars {
            date: None,
            period: Some(period),
            project: opts.project.as_deref(),
        },
        lang,
    );
    let prompt_hash = digest::hash_parts(&[&instructions]);
    let instructions = prompt_library::with_language(&instructions, lang);
    let report_pid = report_io::report_project_id(store, opts.project.as_deref())?;

    // ---- Decide what to write ------------------------------------------------
    let base: Option<Base> = match opts.mode {
        ReportMode::Update if !opts.dry_run => {
            let base = report_io::load_base(store, layer.kind, period, report_pid)?;
            if base.is_none() {
                result.warnings.push(Warning::NoPreviousVersion);
            }
            base
        }
        _ => None,
    };
    let Some((write_keys, removed_keys)) = report_io::plan_writes(
        base.as_ref(),
        &collected.sections.current,
        &prompt_hash,
        lang,
    ) else {
        bail!("the report for {period} is already up to date");
    };

    let mut stage = crate::stage1::Stage1Stats::default();
    for (part, mut items) in collected.partial.parts {
        items.retain(|m| write_keys.contains(&project_key(m.project_id)));
        if items.is_empty() {
            continue;
        }
        crate::stage1::run(
            store,
            engine,
            &engine_name,
            &mut items,
            &crate::stage1::Stage1Options {
                concurrency: opts.concurrency,
                dry_run: opts.dry_run,
                budgets: &opts.budgets,
                cancel: opts.cancel.as_ref(),
            },
            &mut stage,
            progress,
        )?;
        partial::append(part, &items, &mut collected.sections)?;
        collected.materials.extend(items);
    }
    result.warnings.append(&mut stage.warnings);
    let uncached = stage.uncached.into_iter().map(|id| -id).collect();
    let by_project = collected.sections.by_project;
    let current = collected.sections.current;
    let mut materials_by_project: BTreeMap<String, Vec<&Material>> = BTreeMap::new();
    for m in &collected.materials {
        materials_by_project
            .entry(project_key(m.project_id))
            .or_default()
            .push(m);
    }

    let mut projects: Vec<ProjectPeriod<P>> = Vec::new();
    for key in &write_keys {
        let Some(proj) = by_project.get(key) else {
            continue;
        };
        let items = materials_by_project
            .get(key)
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        let stats = if items.is_empty() {
            String::new()
        } else {
            report_io::stats_line(items, lang)
        };
        let update = match &base {
            Some(b) => {
                report_io::update_instructions(store, b, &BTreeSet::from([key.clone()]), &current)?
            }
            None => String::new(),
        };
        projects.push(ProjectPeriod {
            name: proj.name.clone(),
            parts: proj.parts.clone(),
            stats,
            update,
        });
    }
    let expected: Vec<String> = projects.iter().map(|p| p.name.clone()).collect();

    if opts.dry_run {
        let mut out = String::new();
        for pp in &projects {
            let material = render(&pp.name, &pp.parts);
            out.push_str(&report_io::build_prompt(
                &instructions,
                &[material],
                "Project",
            ));
            if !pp.stats.is_empty() {
                let _ = writeln!(out, "\n[statistics written by the program] {}\n", pp.stats);
            }
        }
        result.stage2_prompt_chars = out.chars().count();
        result.markdown = out;
        return Ok(result);
    }

    // ---- Write each project, in parallel -------------------------------------
    progress(&Progress::WritingProjects {
        count: projects.len(),
        concurrency: opts.concurrency.max(1),
    });
    let mut written: Vec<Written> = Vec::new();
    let mut queue = projects.into_iter();
    loop {
        if is_cancelled(opts.cancel.as_ref()) {
            bail!("report generation was cancelled");
        }
        let batch: Vec<ProjectPeriod<P>> = queue.by_ref().take(opts.concurrency.max(1)).collect();
        if batch.is_empty() {
            break;
        }
        let done: Vec<Written> = std::thread::scope(|scope| {
            let handles: Vec<_> = batch
                .into_iter()
                .map(|pp| {
                    let instructions = &instructions;
                    scope.spawn(move || write_project(engine, instructions, title, pp, opts))
                })
                .collect();
            handles
                .into_iter()
                .map(|h| h.join().expect("report writer thread panicked"))
                .collect()
        });
        for w in &done {
            progress(&Progress::ProjectWritten {
                project: w.name.clone(),
                ok: w.section.is_ok(),
            });
        }
        written.extend(done);
    }

    // ---- Assemble, verify and save -------------------------------------------
    let mut sections = Vec::new();
    let mut failures = Vec::new();
    for w in written {
        result.stage2_prompt_chars += w.prompt_chars;
        result.warnings.extend(w.warnings);
        match w.section {
            Ok(s) => sections.push(s),
            Err(e) => failures.push(format!("{}: {e:#}", w.name)),
        }
    }
    if !failures.is_empty() {
        bail!(
            "some project sections could not be written: {}",
            failures.join("; ")
        );
    }
    report_io::verify_sections(&mut sections, &collected.materials, &mut result.anchors);

    let all_sections = match &base {
        None => sections,
        Some(b) => {
            let mut removed_names = Vec::new();
            for key in &removed_keys {
                removed_names.push(report_io::project_name(
                    store,
                    key,
                    &b.manifest.projects[key],
                )?);
            }
            result.updated = true;
            result.sections_kept = b
                .sections
                .iter()
                .filter(|s| {
                    let same = |n: &String| n.to_lowercase() == s.project.to_lowercase();
                    !expected.iter().any(same) && !removed_names.iter().any(same)
                })
                .count();
            structure::splice_sections(&b.sections, &sections, &removed_names)
        }
    };
    result.markdown = structure::compose_report(title, &all_sections);
    result.projects_written = expected;

    let new_manifest = report_io::new_manifest(
        prompt_hash,
        current,
        base.as_ref(),
        &write_keys,
        &result.markdown,
        &engine_name,
        &uncached,
    );
    if is_cancelled(opts.cancel.as_ref()) {
        bail!("report generation was cancelled");
    }
    let input_hash = digest::hex(&Sha256::digest(result.markdown.as_bytes()));
    result.version_id = Some(store.save_report_version(&NewReportVersion {
        report_type: layer.kind,
        period_key: period,
        project_id: report_pid,
        origin: ReportOrigin::Generated,
        markdown: &result.markdown,
        engine: Some(&engine_name),
        input_hash: Some(&input_hash),
        prompt_id: Some(prompt_row.id),
        prompt_name: Some(&prompt_row.name),
        prompt_snapshot: Some(&prompt_row.body),
        input_manifest: Some(&new_manifest.to_json()),
        language: lang.tag,
    })?);
    Ok(result)
}
