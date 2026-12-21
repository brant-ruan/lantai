//! What a year in review is written from: each project's sections of the year's monthly
//! reports (unassigned work is not a project), the year's numbers, the months with activity,
//! and the facts the program checks the model's draft against.

use std::collections::BTreeSet;

use aj_core::stats::{load_year_stats, YearStats};
use aj_store::Store;
use anyhow::Result;
use chrono::TimeZone;

use super::checks::{ProjectFacts, YearFacts};
use super::material::ProjectInput;
use crate::lang::Language;
use crate::layered::{self, Layer};
use crate::manifest::{project_id_of, CurrentInputs};
use crate::period::{Week, Year};
use crate::prompt_library::{KIND_MONTHLY, KIND_YEARLY};
use crate::warning::Warning;

/// The year's monthly sections by project, read from the monthly reports.
pub(super) struct Sections {
    pub(super) projects: Vec<ProjectInput>,
    pub(super) current: CurrentInputs,
    pub(super) reported: BTreeSet<String>,
}

pub(super) fn read_sections(store: &Store, year: Year) -> Result<Sections> {
    let layer = Layer {
        kind: KIND_YEARLY,
        part_kind: KIND_MONTHLY,
        key: year.key(),
        title: String::new(),
        parts: year.months(),
        missing: |months| Warning::MonthsWithoutReport { months },
    };
    let s = layered::sections(store, &layer, None)?;
    // Unassigned work is not a project: it has no card and no anchor.
    let projects = s
        .by_project
        .into_iter()
        .filter_map(|(key, p)| {
            Some(ProjectInput {
                id: project_id_of(&key)?,
                key,
                name: p.name,
                sections: p.parts,
                numbers: None,
            })
        })
        .collect::<Vec<_>>();
    let current = s
        .current
        .into_iter()
        .filter(|(key, _)| project_id_of(key).is_some())
        .collect();
    Ok(Sections {
        projects,
        current,
        reported: s.reported.iter().map(|m| m.key()).collect(),
    })
}

/// The sections with each project's numbers, and the year's months that can have a monthly
/// report (the months with an active week of their own).
pub(super) struct Inputs {
    pub(super) sections: Sections,
    pub(super) stats: YearStats,
    pub(super) active: BTreeSet<String>,
}

pub(super) fn gather<Tz: TimeZone>(
    store: &Store,
    tz: &Tz,
    year: Year,
    now: chrono::DateTime<chrono::Utc>,
) -> Result<Inputs> {
    let mut sections = read_sections(store, year)?;
    let today = now.with_timezone(tz).date_naive();
    let stats = load_year_stats(store, year.number(), today, tz)?;
    for p in &mut sections.projects {
        p.numbers = stats
            .projects
            .iter()
            .find(|n| n.project_id == p.id)
            .cloned();
    }
    // Largest first, as the material lists them.
    sections
        .projects
        .sort_by_key(|p| std::cmp::Reverse(p.numbers.as_ref().map_or(0, |n| n.active_minutes)));
    // The months the monthly view lists: a week belongs to the month of its Thursday, so a
    // month whose only activity falls in the next month's first week has no report of its own.
    let months = year.months();
    let active = store
        .stats_active_dates(false)?
        .into_iter()
        .filter_map(|date| date.parse().ok())
        .map(|date| Week::containing(date).month())
        .filter(|month| months.contains(month))
        .map(|month| month.key())
        .collect();
    Ok(Inputs {
        sections,
        stats,
        active,
    })
}

pub(super) fn unreported(inputs: &Inputs) -> Vec<String> {
    inputs
        .active
        .iter()
        .filter(|m| !inputs.sections.reported.contains(*m))
        .cloned()
        .collect()
}

/// The facts the program checks step 2's draft against.
pub(super) fn facts(inputs: &Inputs, year: Year, lang: &Language) -> YearFacts {
    let t = lang.yearly();
    let s = &inputs.stats;
    YearFacts {
        year: year.number(),
        title: t.title(year.number()).trim_start_matches("# ").to_string(),
        stats: t
            .stats_line(
                s.active_minutes,
                s.active_days,
                s.projects_active,
                lang.day_unit(),
            )
            .trim_start_matches("> ")
            .to_string(),
        projects: inputs
            .sections
            .projects
            .iter()
            .map(|p| ProjectFacts {
                id: p.id,
                name: p.name.clone(),
                months: p.months(),
                stats: p
                    .numbers
                    .as_ref()
                    .map(|n| {
                        let span = match (n.months.first(), n.months.last()) {
                            (Some(&a), Some(&b)) => t.span(a, b),
                            _ => String::new(),
                        };
                        t.project_stats_line(
                            n.active_minutes,
                            n.active_days,
                            &span,
                            lang.day_unit(),
                        )
                        .trim_start_matches("> ")
                        .to_string()
                    })
                    .unwrap_or_default(),
            })
            .collect(),
    }
}
