//! What the year in review sends to the model: one project's monthly sections with its signals
//! (step 1), the projects' reviews with the year's numbers (step 2), and the request for
//! another motto. Pure logic; the material labels are English, like every report's.

use std::collections::BTreeSet;
use std::fmt::Write;

use aj_core::stats::{YearProject, YearStats};
use aj_core::INTERNAL_TASK_FINGERPRINT;

use super::checks::ProjectReview;
use crate::anchors::month_anchor;
use crate::period::Month;

/// One project's year as material: its monthly sections and its numbers.
#[derive(Debug, Clone)]
pub(crate) struct ProjectInput {
    /// Manifest key.
    pub key: String,
    pub id: i64,
    pub name: String,
    /// Its section of each monthly report, oldest first, without the stats line.
    pub sections: Vec<(Month, String)>,
    /// Its numbers for the year, when it had activity in the year.
    pub numbers: Option<YearProject>,
}

impl ProjectInput {
    pub fn months(&self) -> BTreeSet<String> {
        self.sections.iter().map(|(m, _)| m.key()).collect()
    }
}

fn hours(minutes: i64) -> String {
    format!("{:.0}", minutes as f64 / 60.0)
}

/// The signals the program computes for a project.
pub(crate) fn signals(p: &ProjectInput) -> String {
    let mut out = String::new();
    let months: Vec<String> = p.sections.iter().map(|(m, _)| m.key()).collect();
    match &p.numbers {
        Some(n) => {
            let _ = writeln!(
                out,
                "- Active time: about {} h, {:.0}% of the year's project time",
                hours(n.active_minutes),
                n.share_pct
            );
            let _ = writeln!(
                out,
                "- Active days: {}; sessions: {}; lines changed: +{} / -{}",
                n.active_days, n.sessions, n.lines_added, n.lines_removed
            );
            let _ = writeln!(
                out,
                "- Active from {} to {}, in {} month(s)",
                n.first_date,
                n.last_date,
                n.months.len()
            );
        }
        None => {
            let _ = writeln!(out, "- No recorded activity within the year itself");
        }
    }
    let _ = writeln!(
        out,
        "- Monthly sections in {} month(s): {}",
        months.len(),
        months.join(", ")
    );
    out
}

/// Step 1: one project's year. `instructions` is the internal `yearly_project` prompt with
/// the JSON language instruction.
pub(crate) fn review_prompt(instructions: &str, year: i32, p: &ProjectInput) -> String {
    let mut out = format!("{INTERNAL_TASK_FINGERPRINT}\n{}\n\n", instructions.trim());
    let _ = writeln!(out, "Year: {year}");
    let _ = writeln!(out, "Project: {} (P{})\n", p.name, p.id);
    let _ = writeln!(out, "Signals (computed by the program):\n{}", signals(p));
    out.push_str(
        "Monthly sections (within a section, points are listed by their importance that month):\n",
    );
    for (month, body) in &p.sections {
        let _ = write!(out, "\n=== {} ===\n{}\n", month.key(), body.trim_end());
    }
    out
}

fn review_text(p: &ProjectInput, r: &ProjectReview) -> String {
    let anchors = |months: &[String]| -> String {
        months
            .iter()
            .map(|m| format!(" {}", month_anchor(&(m.clone(), p.id))))
            .collect()
    };
    let span = |months: &[String]| -> String {
        match (months.first(), months.last()) {
            (Some(a), Some(b)) if a != b => format!(" ({a} to {b})"),
            (Some(a), _) => format!(" ({a})"),
            _ => String::new(),
        }
    };
    let mut out = format!("\n## P{} {}\n", p.id, p.name);
    let _ = write!(out, "Signals:\n{}", signals(p));
    let _ = writeln!(
        out,
        "Suggested level: {}{}",
        r.level,
        if r.reason.trim().is_empty() {
            String::new()
        } else {
            format!(" ({})", r.reason.trim())
        }
    );
    if !r.summary.trim().is_empty() {
        let _ = writeln!(out, "Summary: {}", r.summary.trim());
    }
    if !r.items.is_empty() {
        out.push_str("Items:\n");
        for i in &r.items {
            let reason = if i.reason.trim().is_empty() {
                String::new()
            } else {
                format!(" (why: {})", i.reason.trim())
            };
            let _ = writeln!(
                out,
                "- [{}] {}{}{}{reason}",
                i.level,
                i.text.trim(),
                span(&i.months),
                anchors(&i.months)
            );
        }
    }
    if !r.foundations.is_empty() {
        out.push_str("Foundation candidates:\n");
        for f in &r.foundations {
            let _ = writeln!(
                out,
                "- {}: {}{}",
                f.name.trim(),
                f.text.trim(),
                anchors(&f.months)
            );
        }
    }
    out
}

/// The months of the year, with whether each has a monthly report.
fn months_text(reported: &BTreeSet<String>, active: &BTreeSet<String>) -> String {
    let all: BTreeSet<&String> = reported.iter().chain(active).collect();
    let mut out = String::new();
    for m in all {
        let line = if reported.contains(m) {
            "monthly report"
        } else {
            "active, no monthly report (no material for this month)"
        };
        let _ = writeln!(out, "- {m}: {line}");
    }
    out
}

/// The year's numbers, as the program computed them.
fn numbers_text(s: &YearStats) -> String {
    let mut out = String::new();
    let _ = writeln!(
        out,
        "- Active time: about {} h over {} active days; {} sessions; {} projects with activity",
        hours(s.active_minutes),
        s.active_days,
        s.sessions,
        s.projects_active
    );
    if let Some(since) = s.data_since {
        let _ = write!(out, "- Data since {since}");
        if let Some(as_of) = s.as_of {
            let _ = write!(out, ", as of {as_of} (the year is not over)");
        }
        out.push('\n');
    }
    if let Some(run) = &s.longest_run {
        let _ = writeln!(out, "- Longest run of active days: {}", run.days);
    }
    out
}

/// Step 2: the year from every project's review. `instructions` is the yearly prompt with its
/// fixed rules and the language instruction.
pub(crate) fn year_prompt(
    instructions: &str,
    stats: &YearStats,
    reported: &BTreeSet<String>,
    active: &BTreeSet<String>,
    reviews: &[(&ProjectInput, &ProjectReview)],
) -> String {
    let mut out = format!(
        "{INTERNAL_TASK_FINGERPRINT}\n{}\n\nMaterial:\n",
        instructions.trim()
    );
    let _ = writeln!(
        out,
        "\nThe year {} in numbers (computed by the program):\n{}",
        stats.year,
        numbers_text(stats)
    );
    let _ = writeln!(out, "Months:\n{}", months_text(reported, active));
    out.push_str("Projects, each reviewed on its own from its monthly sections:\n");
    for (p, r) in reviews {
        out.push_str(&review_text(p, r));
    }
    out
}

/// Another motto for a finished review. `rules` is the fixed yearly rules; `review` the
/// current review without its motto and anchors; `earlier` the year's earlier mottos, oldest
/// first, so the new one can move away from all of them rather than only the last.
pub(crate) fn motto_prompt(
    rules: &str,
    json_language: &str,
    review: &str,
    earlier: &[String],
) -> String {
    let list: String = earlier
        .iter()
        .map(|m| format!("- {}\n", m.trim()))
        .collect();
    format!(
        "{INTERNAL_TASK_FINGERPRINT}\n{}\n\nThis request asks only for a new motto for the finished year in review below, following the rules for the motto above. The reader asked for another one, so it must be a real change, not a variation. Earlier mottos for this year, oldest first:\n{list}\nThe new motto must differ from every one of them: take another image (another of the image families in the motto rules), open with another word or character, use other key words, and in Chinese use another clause length than the latest one. Return only a JSON object: {{\"motto\": \"...\"}}\n{json_language}\n\nYear in review:\n\n{}\n",
        rules.trim(),
        review.trim()
    )
}
