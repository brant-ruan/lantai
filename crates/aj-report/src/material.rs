//! The material of a report: which slices take part, and how they are rendered for the model.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt::Write;

use aj_core::dehydrate::{dehydrate_slice, Dehydrated, DehydratedTurn};
use aj_core::task_link::{comparable_files, link_slices, SliceFacts, TaskLink};
use aj_store::{CachedDigest, SessionRow, SliceRow, Store};
use anyhow::Result;
use chrono::{DateTime, Duration, TimeZone, Utc};

use crate::digest::{hash_parts, CandidateProject, Digest, StoredDigest};
use crate::lang::Language;
use crate::summarize::{
    content_hash, digest_hash, prefix_hash, slice_hash, Budgets, PartDigest, PriorDigest,
    SliceInput,
};

/// Group name used in reports for sessions that belong to no project.
pub const UNASSIGNED: &str = "Unassigned";

/// One slice taking part in a report.
pub struct Material {
    /// Report language the digest is (to be) written in.
    pub language: &'static Language,
    pub slice: SliceRow,
    pub session: SessionRow,
    pub project_id: Option<i64>,
    pub project_name: String,
    pub turns: Vec<DehydratedTurn>,
    /// The slice's cached digest in the report language, whether or not it is still valid.
    pub cached: Option<CachedDigest>,
    /// Raw passthrough also records an engine for validation, but has no model writer.
    summary_from_other_model: bool,
    pub previous_digest: Option<String>,
    pub cached_parts: Vec<PartDigest>,
    /// Existing projects passed to stage 1 when the session still needs a suggestion.
    pub candidate_projects: Vec<CandidateProject>,
    /// Hash of everything that determines the slice digest.
    pub hash: String,
    /// Hash of the slice's content alone (see [`content_hash`]), recorded in report manifests.
    pub content_hash: String,
    /// Whether the session may still be growing.
    pub live: bool,
    /// A cached digest covering a prefix of the turns, for an incremental update.
    pub prior: Option<PriorDigest>,
    /// The digest, once known (from the cache or freshly generated).
    pub digest: Option<StoredDigest>,
}

impl Material {
    pub fn input(&self) -> SliceInput<'_> {
        SliceInput {
            language: self.language,
            turns: &self.turns,
            user_note: self.session.user_note.as_deref(),
            previous_digest: self.previous_digest.as_deref(),
            cached_parts: &self.cached_parts,
            candidate_projects: &self.candidate_projects,
            prior: self.prior.as_ref(),
            live: self.live,
        }
    }

    /// The last turn this slice contains.
    pub fn last_turn(&self) -> i64 {
        self.turns.last().map(|t| t.index).unwrap_or(-1)
    }

    pub fn title(&self) -> String {
        self.session
            .title
            .clone()
            .unwrap_or_else(|| "(untitled)".into())
    }
}

/// What a material's digest identity depends on besides the slice itself.
#[derive(Debug, Clone, Copy)]
pub struct MaterialContext<'a> {
    pub engine_name: &'a str,
    /// Report language; cached digests and parts in another language are not reused.
    pub language: &'static Language,
    pub budgets: &'a Budgets,
    /// Current time, which decides whether a slice is still live.
    pub now: DateTime<Utc>,
}

pub struct Collected {
    pub materials: Vec<Material>,
    /// Slices left out because they or their session are ignored.
    pub ignored: usize,
}

/// Projects the model may suggest for a session; archived projects are left out.
pub fn candidate_projects(store: &Store) -> Result<Vec<CandidateProject>> {
    Ok(store
        .projects()?
        .into_iter()
        .filter(|p| !p.archived)
        .map(|p| CandidateProject {
            name: p.name,
            description: p.description,
        })
        .collect())
}

fn previous_digest(store: &Store, slice: &SliceRow, lang: &str) -> Result<Option<String>> {
    Ok(match store.previous_slice(slice)? {
        Some(p) => store.slice_digest_json(p.id, lang)?,
        None => None,
    })
}

fn is_live(slice: &SliceRow, now: DateTime<Utc>, budgets: &Budgets) -> bool {
    now - slice.slice_end_at < Duration::minutes(budgets.quiet_minutes)
}

fn reusable(row: &CachedDigest, hash: &str, live: bool) -> bool {
    // An incremental digest needs a full refresh once the session goes quiet.
    row.input_hash == hash && (row.update_count == 0 || live)
}

/// Build one [`Material`] for `slice`, returning `None` when every turn is empty.
pub fn build_one<Tz: TimeZone>(
    store: &Store,
    tz: &Tz,
    slice: SliceRow,
    session: SessionRow,
    projects: &[CandidateProject],
    ctx: &MaterialContext,
) -> Result<Option<Material>>
where
    Tz::Offset: std::fmt::Display,
{
    let project_id = slice.effective_project(&session);
    let project_name = match project_id {
        Some(id) => store
            .project(id)?
            .map(|p| p.name)
            .unwrap_or_else(|| UNASSIGNED.into()),
        None => UNASSIGNED.into(),
    };
    let dehydrated = dehydrate_slice(store, &session, &slice, tz)?;
    if !dehydrated.has_content() {
        return Ok(None);
    }
    let turns = dehydrated.turns;
    let lang = ctx.language.tag;
    let previous_digest = previous_digest(store, &slice, lang)?;
    let cached = store.slice_digest(slice.id, lang)?;
    let cached_parts = store
        .chunk_digests(slice.id, lang)?
        .into_iter()
        .map(|c| PartDigest {
            engine: c.engine,
            start_turn: c.start_turn_index,
            end_turn: c.end_turn_index,
            input_hash: c.input_hash,
            digest_json: c.digest_json,
        })
        .collect();
    let candidate_projects = if session.needs_llm_suggestion() {
        projects.to_vec()
    } else {
        Vec::new()
    };

    let live = is_live(&slice, ctx.now, ctx.budgets);
    let mut material = Material {
        language: ctx.language,
        slice,
        session,
        project_id,
        project_name,
        turns,
        cached,
        summary_from_other_model: false,
        previous_digest,
        cached_parts,
        candidate_projects,
        hash: String::new(),
        content_hash: String::new(),
        live,
        prior: None,
        digest: None,
    };
    material.hash = slice_hash(&material.input(), ctx.engine_name, ctx.budgets);
    material.content_hash = content_hash(&material.input());

    let Some(row) = material.cached.as_ref() else {
        return Ok(Some(material));
    };
    let cached: Option<StoredDigest> = serde_json::from_str(&row.digest_json).ok();
    material.summary_from_other_model = matches!(cached, Some(StoredDigest::Summary(_)))
        && row.engine.as_deref().is_some_and(|e| e != ctx.engine_name);
    // Keep material.hash tied to the requested engine for any new write.
    let writer = ctx
        .budgets
        .cache_writer(ctx.engine_name, row.engine.as_deref());
    let other_hash =
        (writer != ctx.engine_name).then(|| slice_hash(&material.input(), writer, ctx.budgets));
    if reusable(row, other_hash.as_deref().unwrap_or(&material.hash), live) {
        material.digest = cached;
    } else if let (Some(StoredDigest::Summary(digest)), Some(covered)) = (cached, row.covered_turn)
    {
        // The cached digest is still valid for the turns it covers: the slice only grew.
        let prefix = prefix_hash(&material.input(), covered, ctx.engine_name, ctx.budgets);
        if prefix.as_deref() == Some(row.input_hash.as_str()) {
            material.prior = Some(PriorDigest {
                digest,
                covered_turn: covered,
                update_count: row.update_count,
            });
        }
    }
    Ok(Some(material))
}

/// The same breakdown drives both daily and weekly estimates.
#[derive(Default)]
pub(crate) struct DigestCounts {
    pub cached: usize,
    pub pending: usize,
    pub reused_other: usize,
    pub pending_other: usize,
}

pub(crate) fn digest_counts(materials: &[Material]) -> DigestCounts {
    let mut counts = DigestCounts::default();
    for m in materials {
        if m.digest.is_some() {
            counts.cached += 1;
            counts.reused_other += usize::from(m.summary_from_other_model);
        } else {
            counts.pending += 1;
            counts.pending_other += usize::from(m.summary_from_other_model);
        }
    }
    counts
}

/// Drawer data from the same turns used for the displayed entries.
pub struct DigestInspection {
    pub chars: usize,
    pub digest: Option<StoredDigest>,
    pub engine: Option<String>,
    pub generated_at: Option<DateTime<Utc>>,
    pub outdated: bool,
}

/// Check the engine that wrote the digest. Switching models alone does not make it
/// outdated. The drawer needs neither chunk caches nor project suggestions.
pub fn inspect_digest(
    store: &Store,
    slice: &SliceRow,
    session: &SessionRow,
    dehydrated: &Dehydrated,
    budgets: &Budgets,
    language: &Language,
    now: DateTime<Utc>,
) -> Result<DigestInspection> {
    let text = dehydrated.text();
    let cached = store.slice_digest(slice.id, language.tag)?;
    let digest = cached
        .as_ref()
        .and_then(|row| serde_json::from_str(&row.digest_json).ok());
    let engine = cached.as_ref().and_then(|row| row.engine.as_deref());
    let outdated = match (&cached, engine) {
        (Some(row), Some(engine)) if !text.trim().is_empty() => {
            let previous = previous_digest(store, slice, language.tag)?;
            let hash = digest_hash(
                &text,
                session.user_note.as_deref(),
                previous.as_deref(),
                engine,
                budgets,
            );
            digest.is_none() || !reusable(row, &hash, is_live(slice, now, budgets))
        }
        _ => false,
    };
    let visible = cached.filter(|_| digest.is_some());
    Ok(DigestInspection {
        chars: text.chars().count(),
        digest,
        generated_at: visible.as_ref().and_then(|row| row.generated_at),
        engine: visible.and_then(|row| row.engine),
        outdated,
    })
}

/// Gather the slices of a day that take part in the report, with cached digests attached.
pub fn collect<Tz: TimeZone>(
    store: &Store,
    tz: &Tz,
    date: &str,
    only_project: Option<&str>,
    ctx: &MaterialContext,
) -> Result<Collected>
where
    Tz::Offset: std::fmt::Display,
{
    let mut out = Collected {
        materials: Vec::new(),
        ignored: 0,
    };
    let projects = candidate_projects(store)?;
    for slice in store.slices_for_date(date)? {
        let Some(session) = store.session(slice.session_id)? else {
            continue;
        };
        if slice.is_ignored(&session) {
            out.ignored += 1;
            continue;
        }
        let Some(material) = build_one(store, tz, slice, session, &projects, ctx)? else {
            continue;
        };
        if only_project.is_some_and(|p| !p.eq_ignore_ascii_case(&material.project_name)) {
            continue;
        }
        out.materials.push(material);
    }
    Ok(out)
}

/// The slices of a day that take part in reports and have no digest `ctx`'s engine would reuse:
/// what background pre-digest works through, judged as generating would judge them.
pub fn pending_digests<Tz: TimeZone>(
    store: &Store,
    tz: &Tz,
    date: &str,
    ctx: &MaterialContext,
) -> Result<Vec<Material>>
where
    Tz::Offset: std::fmt::Display,
{
    Ok(collect(store, tz, date, None, ctx)?
        .materials
        .into_iter()
        .filter(|m| m.digest.is_none())
        .collect())
}

/// Slice ID to the turn indexes it contains: the set of anchors a report may use.
pub fn valid_anchors<'a>(
    materials: impl IntoIterator<Item = &'a Material>,
) -> HashMap<i64, BTreeSet<i64>> {
    materials
        .into_iter()
        .map(|m| (m.slice.id, m.turns.iter().map(|t| t.index).collect()))
        .collect()
}

/// One project's share of the material, rendered for the model.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectMaterial {
    pub project: String,
    pub text: String,
    pub slice_count: usize,
    /// Hash of the slices and their digests: changes only when what the model would
    /// summarize changes, not when display details such as active minutes do.
    pub identity: String,
    /// The same material shortened without a model ([`COMPACT_POINTS`] points per digest list,
    /// raw records clipped), for when clustering failed and it does not fit the budget.
    /// `None` when there is no shorter form.
    pub compact: Option<String>,
}

/// Points kept from each digest list in the compact form; lists are ordered by importance.
pub const COMPACT_POINTS: usize = 2;
/// Characters kept from a raw record in the compact form.
pub const COMPACT_RAW_CHARS: usize = 1_500;

/// Render the material grouped by project, sorted by project name.
pub fn render_by_project<Tz: TimeZone>(materials: &[&Material], tz: &Tz) -> Vec<ProjectMaterial>
where
    Tz::Offset: std::fmt::Display,
{
    let mut grouped: BTreeMap<&str, Vec<&Material>> = BTreeMap::new();
    for m in materials {
        grouped.entry(m.project_name.as_str()).or_default().push(m);
    }
    grouped
        .into_iter()
        .map(|(project, items)| {
            let mut text = String::new();
            let mut compact = String::new();
            let mut identity_parts: Vec<String> = Vec::new();
            let links = same_task_links(&items);
            for m in &items {
                render_slice(&mut text, m, tz, None);
                render_slice(&mut compact, m, tz, Some(COMPACT_POINTS));
                identity_parts.push(m.slice.id.to_string());
                identity_parts.push(match &m.digest {
                    Some(d) => serde_json::to_string(d).unwrap_or_default(),
                    None => m.content_hash.clone(),
                });
                identity_parts.push(m.session.user_note.clone().unwrap_or_default());
            }
            let hints = render_links(&links, &items);
            text.push_str(&hints);
            compact.push_str(&hints);
            identity_parts.push(hints);
            let refs: Vec<&str> = identity_parts.iter().map(String::as_str).collect();
            let compact = (compact.len() < text.len()).then_some(compact);
            ProjectMaterial {
                project: project.to_string(),
                text,
                slice_count: items.len(),
                identity: hash_parts(&refs),
                compact,
            }
        })
        .collect()
}

/// Pairs of slices in one project that are probably the same task (see [`aj_core::task_link`]).
fn same_task_links(items: &[&Material]) -> Vec<TaskLink> {
    let files: Vec<BTreeSet<String>> = items
        .iter()
        .map(|m| {
            // The working directory first, so a worktree and the main checkout compare equal.
            let roots: Vec<&str> = [
                m.session.detected_cwd.as_deref(),
                m.session.git_root.as_deref(),
            ]
            .into_iter()
            .flatten()
            .collect();
            comparable_files(&m.slice.files_modified, &roots)
        })
        .collect();
    let facts: Vec<SliceFacts> = items
        .iter()
        .zip(&files)
        .map(|(m, files)| SliceFacts {
            slice_id: m.slice.id,
            git_root: m.session.git_root.as_deref(),
            branch: m.session.git_branch.as_deref(),
            start: m.slice.slice_start_at,
            end: m.slice.slice_end_at,
            files,
        })
        .collect();
    link_slices(&facts)
}

fn render_links(links: &[TaskLink], items: &[&Material]) -> String {
    if links.is_empty() {
        return String::new();
    }
    let agent = |id: i64| {
        items
            .iter()
            .find(|m| m.slice.id == id)
            .map(|m| m.session.agent.product_name())
            .unwrap_or("")
    };
    let mut out = String::from(
        "\nSame-task hints (computed, not inferred: each pair changed the same files on the same branch and is probably one task; merge them into one item when their content agrees):\n",
    );
    for l in links {
        let mut reasons = vec![format!("same branch {}", l.branch)];
        if l.shared_files > 0 {
            reasons.push(format!("{} changed file(s) in common", l.shared_files));
        }
        if l.overlapping() {
            reasons.push("overlapping in time".into());
        } else if l.adjacent() {
            reasons.push(format!("{} min apart", l.gap_minutes));
        }
        let _ = writeln!(
            out,
            "- S{} ({}) and S{} ({}): {}",
            l.a,
            agent(l.a),
            l.b,
            agent(l.b),
            reasons.join(", ")
        );
    }
    out
}

/// Render one slice; with `max_points`, the compact form (each digest list cut to that many
/// points, a raw record clipped to [`COMPACT_RAW_CHARS`]).
fn render_slice<Tz: TimeZone>(p: &mut String, m: &Material, tz: &Tz, max_points: Option<usize>)
where
    Tz::Offset: std::fmt::Display,
{
    let start = m.slice.slice_start_at.with_timezone(tz).format("%H:%M");
    let end = m.slice.slice_end_at.with_timezone(tz).format("%H:%M");
    let _ = write!(
        p,
        "\n### Slice S{} ({} session \"{}\", {start}-{end}, ~{} active min",
        m.slice.id,
        m.session.agent.product_name(),
        m.title(),
        m.slice.active_minutes
    );
    if let Some(branch) = m.session.git_branch.as_deref().filter(|b| !b.is_empty()) {
        let _ = write!(p, ", branch {branch}");
    }
    p.push_str(")\n");
    if let Some(note) = m
        .session
        .user_note
        .as_deref()
        .filter(|n| !n.trim().is_empty())
    {
        let _ = writeln!(p, "User note: {}", note.trim());
    }
    render_slice_digest(p, m, max_points);
}

/// Partial weeks use only the dated digest. A session title can repeat another month's prompt.
pub(crate) fn render_slice_digest(p: &mut String, m: &Material, max_points: Option<usize>) {
    match m.digest.as_ref() {
        Some(StoredDigest::Summary(d)) => render_digest(p, m.slice.id, d, max_points),
        Some(StoredDigest::Raw { text }) => {
            let text = match max_points {
                Some(_) => clip_chars(text, COMPACT_RAW_CHARS),
                None => text.as_str().into(),
            };
            let _ = writeln!(p, "Raw record (T<n> are turn numbers):\n{text}");
        }
        None => {}
    }
}

/// The first `max` characters of `text`, with an ellipsis when cut.
fn clip_chars(text: &str, max: usize) -> std::borrow::Cow<'_, str> {
    match text.char_indices().nth(max) {
        Some((end, _)) => format!("{}…", &text[..end]).into(),
        None => text.into(),
    }
}

fn render_digest(p: &mut String, slice_id: i64, d: &Digest, max_points: Option<usize>) {
    let render_point = |p: &mut String, point: &crate::digest::Point| {
        let _ = write!(p, "- {}", point.text);
        for turn in &point.turns {
            let _ = write!(p, " [#S{slice_id}.T{turn}]");
        }
        p.push('\n');
    };
    if !d.goal.is_empty() {
        let _ = writeln!(p, "Goal: {}", d.goal);
    }
    // Decisions and findings come first: they weigh more in a log than what was produced.
    for (label, points) in [
        ("Decisions", &d.decisions),
        ("Findings", &d.findings),
        ("Changes", &d.changes),
    ] {
        if !points.is_empty() {
            let _ = writeln!(p, "{label}:");
            for point in points.iter().take(max_points.unwrap_or(usize::MAX)) {
                render_point(p, point);
            }
        }
    }
    // `outcome` and `open_items` stay in the digest for incremental merging, but are
    // not shown to the report stage: reports describe what happened, not progress.
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::digest::Point;

    fn point(text: &str, turn: i64) -> Point {
        Point {
            text: text.into(),
            turns: vec![turn],
        }
    }

    #[test]
    fn compact_digest_keeps_the_first_points_of_each_list() {
        let d = Digest {
            goal: "ship it".into(),
            decisions: vec![point("d1", 1), point("d2", 2), point("d3", 3)],
            changes: vec![point("c1", 4)],
            ..Default::default()
        };
        let mut full = String::new();
        render_digest(&mut full, 7, &d, None);
        let mut compact = String::new();
        render_digest(&mut compact, 7, &d, Some(2));
        assert!(full.contains("- d3 [#S7.T3]"));
        assert!(compact.contains("- d2 [#S7.T2]"));
        assert!(!compact.contains("d3"));
        assert!(compact.contains("Goal: ship it") && compact.contains("- c1 [#S7.T4]"));
    }

    #[test]
    fn clipping_counts_characters_not_bytes() {
        assert_eq!(clip_chars("短文本", 5), "短文本");
        assert_eq!(clip_chars("一二三四五六", 3), "一二三…");
    }
}
