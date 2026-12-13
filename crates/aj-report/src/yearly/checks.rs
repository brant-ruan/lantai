//! What the two steps of a year in review return, and the program's checks on it (docs/SPEC.md,
//! "Year in review", "Checks"). Pure logic.
//!
//! Step 1 returns one project's review: a suggested level, its milestone and memorable items
//! by month, a summary and foundation candidates. Step 2 returns the year's draft. Neither is
//! trusted: levels come from a fixed set and stay within their limits, anchors are checked
//! against the monthly sections that exist, and the chronicle's months without a monthly
//! report get the program's line.

use std::collections::{BTreeMap, BTreeSet};

use anyhow::Result;
use serde::{Deserialize, Deserializer, Serialize};

use super::narrative::{ChronicleLine, Foundation, Item, ItemLevel, Narrative, ProjectBlock};
use crate::anchors::{parse_month_anchor, AnchorCheck, MonthAnchor};
use crate::lang::YearlyText;
use crate::model_json::parse_json_object;
use crate::period::Month;

/// Key projects at most.
pub const MAX_KEY_PROJECTS: usize = 4;
/// Milestones under a key project at most.
pub const MAX_PROJECT_MILESTONES: usize = 5;
/// Milestones among the year's achievements at most.
pub const MAX_ACHIEVEMENT_MILESTONES: usize = 6;
/// Memorable items among the year's achievements at most.
pub const MAX_MEMORABLE: usize = 3;
/// Achievements at most.
pub const MAX_ACHIEVEMENTS: usize = 8;
/// Foundations at most.
pub const MAX_FOUNDATIONS: usize = 5;
/// Items a project's review keeps at most.
const MAX_REVIEW_ITEMS: usize = 8;

/// A project's level in the year.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectLevel {
    Key,
    Other,
    NotMentioned,
}

impl ProjectLevel {
    fn parse(text: &str) -> Self {
        match text.trim().to_ascii_lowercase().as_str() {
            "key" => Self::Key,
            "other" => Self::Other,
            _ => Self::NotMentioned,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Key => "key",
            Self::Other => "other",
            Self::NotMentioned => "none",
        }
    }
}

fn item_level(text: &str) -> Option<ItemLevel> {
    match text.trim().to_ascii_lowercase().as_str() {
        "milestone" => Some(ItemLevel::Milestone),
        "memorable" => Some(ItemLevel::Memorable),
        _ => None,
    }
}

/// A month key as a model writes it (`2026-4`), normalized; `None` when it is not one.
fn month_key(text: &str) -> Option<String> {
    Month::parse(text.trim()).ok().map(|m| m.key())
}

fn month_number(key: &str) -> u32 {
    key.get(5..7).and_then(|m| m.parse().ok()).unwrap_or(1)
}

// ---- Step 1 -------------------------------------------------------------------

/// One project's review (step 1), as stored in the manifest and handed to step 2.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectReview {
    #[serde(default)]
    pub level: String,
    #[serde(default)]
    pub reason: String,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub items: Vec<ReviewItem>,
    #[serde(default)]
    pub foundations: Vec<ReviewFoundation>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReviewItem {
    #[serde(default)]
    pub level: String,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub months: Vec<String>,
    #[serde(default)]
    pub reason: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReviewFoundation {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub months: Vec<String>,
}

/// Parse a project's review and keep what step 2 may use: a level from the fixed set,
/// milestone and memorable items (ordinary ones stay in the monthly reports) and only the
/// months the project has a monthly section for.
pub fn parse_review(output: &str, months: &BTreeSet<String>) -> Result<ProjectReview> {
    let mut r: ProjectReview = parse_json_object(output)?;
    let keep = |list: &[String]| -> Vec<String> {
        let set: BTreeSet<String> = list
            .iter()
            .filter_map(|m| month_key(m))
            .filter(|m| months.contains(m))
            .collect();
        set.into_iter().collect()
    };
    r.level = ProjectLevel::parse(&r.level).as_str().to_string();
    r.items = r
        .items
        .into_iter()
        .filter(|i| item_level(&i.level).is_some() && !i.text.trim().is_empty())
        .map(|i| ReviewItem {
            level: i.level.trim().to_ascii_lowercase(),
            months: keep(&i.months),
            ..i
        })
        .take(MAX_REVIEW_ITEMS)
        .collect();
    r.foundations = r
        .foundations
        .into_iter()
        .filter(|f| !f.name.trim().is_empty())
        .map(|f| ReviewFoundation {
            months: keep(&f.months),
            ..f
        })
        .collect();
    Ok(r)
}

// ---- Step 2 -------------------------------------------------------------------

/// The year's draft (step 2), as the model returns it.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct YearDraft {
    #[serde(default)]
    pub projects: Vec<DraftProject>,
    #[serde(default)]
    pub achievements: Vec<DraftItem>,
    #[serde(default)]
    pub chronicle: Vec<DraftMonth>,
    #[serde(default)]
    pub foundations: Vec<DraftFoundation>,
    #[serde(default)]
    pub closing: String,
    #[serde(default)]
    pub motto: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct DraftProject {
    #[serde(default, deserialize_with = "lenient_id")]
    pub id: Option<i64>,
    #[serde(default)]
    pub level: String,
    #[serde(default)]
    pub milestones: Vec<DraftItem>,
    #[serde(default)]
    pub line: Option<DraftItem>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct DraftItem {
    #[serde(default)]
    pub level: String,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub anchors: Vec<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct DraftMonth {
    #[serde(default)]
    pub month: String,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub anchors: Vec<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct DraftFoundation {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub anchors: Vec<String>,
}

/// A project ID as a number, `"3"` or `"P3"`.
fn lenient_id<'de, D: Deserializer<'de>>(d: D) -> Result<Option<i64>, D::Error> {
    let v = serde_json::Value::deserialize(d)?;
    Ok(match v {
        serde_json::Value::Number(n) => n.as_i64(),
        serde_json::Value::String(s) => s.trim().trim_start_matches(['P', 'p']).parse().ok(),
        _ => None,
    })
}

pub fn parse_draft(output: &str) -> Result<YearDraft> {
    parse_json_object(output)
}

/// What the program knows about one project when it checks the draft.
#[derive(Debug, Clone, Default)]
pub struct ProjectFacts {
    pub id: i64,
    pub name: String,
    /// Months with a monthly section for the project.
    pub months: BTreeSet<String>,
    /// The program's stats line, used if the project is key (without `> `).
    pub stats: String,
}

/// What the program knows about the year when it checks the draft.
#[derive(Debug, Clone, Default)]
pub struct YearFacts {
    pub title: String,
    pub stats: String,
    pub projects: Vec<ProjectFacts>,
    /// Months with a monthly report.
    pub reported: BTreeSet<String>,
    /// Months with activity.
    pub active: BTreeSet<String>,
}

/// Anchors checked against `valid`; counts go to `check`.
fn checked(
    raw: &[String],
    valid: &dyn Fn(&MonthAnchor) -> bool,
    check: &mut AnchorCheck,
) -> Vec<MonthAnchor> {
    let mut out: Vec<MonthAnchor> = Vec::new();
    for a in raw {
        check.total += 1;
        match parse_month_anchor(a) {
            Some(a) if valid(&a) => {
                if !out.contains(&a) {
                    out.push(a);
                }
            }
            _ => check.invalid += 1,
        }
    }
    out.sort();
    out
}

fn when(anchors: &[MonthAnchor], t: &YearlyText) -> String {
    match (anchors.first(), anchors.last()) {
        (Some((first, _)), Some((last, _))) => t.span(month_number(first), month_number(last)),
        _ => String::new(),
    }
}

fn item(
    d: &DraftItem,
    level: Option<ItemLevel>,
    valid: &dyn Fn(&MonthAnchor) -> bool,
    t: &YearlyText,
    check: &mut AnchorCheck,
) -> Option<Item> {
    let text = d.text.trim();
    if text.is_empty() {
        return None;
    }
    let anchors = checked(&d.anchors, valid, check);
    Some(Item {
        level,
        text: text.to_string(),
        when: when(&anchors, t),
        anchors,
    })
}

/// The checked narrative from the year's draft.
pub fn check_draft(
    draft: &YearDraft,
    facts: &YearFacts,
    t: &YearlyText,
) -> (Narrative, AnchorCheck) {
    let mut check = AnchorCheck::default();
    let by_id: BTreeMap<i64, &ProjectFacts> = facts.projects.iter().map(|p| (p.id, p)).collect();
    let any_section = |a: &MonthAnchor| by_id.get(&a.1).is_some_and(|p| p.months.contains(&a.0));

    // Projects: known IDs once each, key projects within their limit, then the others.
    let mut seen = BTreeSet::new();
    let mut key = Vec::new();
    let mut other = Vec::new();
    for dp in &draft.projects {
        let Some(facts) = dp.id.and_then(|id| by_id.get(&id).copied()) else {
            continue;
        };
        if !seen.insert(facts.id) {
            continue;
        }
        let own = |a: &MonthAnchor| a.1 == facts.id && facts.months.contains(&a.0);
        let mut level = ProjectLevel::parse(&dp.level);
        if level == ProjectLevel::Key && key.len() >= MAX_KEY_PROJECTS {
            level = ProjectLevel::Other;
        }
        match level {
            ProjectLevel::Key => {
                let items: Vec<Item> = dp
                    .milestones
                    .iter()
                    .filter_map(|m| item(m, None, &own, t, &mut check))
                    .take(MAX_PROJECT_MILESTONES)
                    .collect();
                if items.is_empty() {
                    if let Some(line) = dp
                        .line
                        .as_ref()
                        .and_then(|l| item(l, None, &own, t, &mut check))
                    {
                        other.push(ProjectBlock {
                            name: facts.name.clone(),
                            key: false,
                            stats: String::new(),
                            items: vec![line],
                        });
                    }
                    continue;
                }
                key.push(ProjectBlock {
                    name: facts.name.clone(),
                    key: true,
                    stats: facts.stats.clone(),
                    items,
                });
            }
            ProjectLevel::Other => {
                let line = dp
                    .line
                    .iter()
                    .chain(dp.milestones.iter())
                    .find_map(|l| item(l, None, &own, t, &mut check));
                if let Some(line) = line {
                    other.push(ProjectBlock {
                        name: facts.name.clone(),
                        key: false,
                        stats: String::new(),
                        items: vec![line],
                    });
                }
            }
            ProjectLevel::NotMentioned => {}
        }
    }

    // Achievements: within the limits of each level and in all, in date order.
    let (mut milestones, mut memorable) = (0, 0);
    let mut achievements: Vec<Item> = Vec::new();
    for d in &draft.achievements {
        let level = item_level(&d.level).unwrap_or(ItemLevel::Milestone);
        let room = match level {
            ItemLevel::Milestone => milestones < MAX_ACHIEVEMENT_MILESTONES,
            ItemLevel::Memorable => memorable < MAX_MEMORABLE,
        };
        if !room || achievements.len() >= MAX_ACHIEVEMENTS {
            continue;
        }
        if let Some(i) = item(d, Some(level), &any_section, t, &mut check) {
            match level {
                ItemLevel::Milestone => milestones += 1,
                ItemLevel::Memorable => memorable += 1,
            }
            achievements.push(i);
        }
    }
    achievements.sort_by(|a, b| match (a.anchors.first(), b.anchors.first()) {
        (Some(x), Some(y)) => x.0.cmp(&y.0),
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => std::cmp::Ordering::Equal,
    });

    // Chronicle: every month with a report or activity, in order; the program's line for
    // active months without a report, the model's for the others.
    let drafted: BTreeMap<String, &DraftMonth> = draft
        .chronicle
        .iter()
        .filter_map(|m| Some((month_key(&m.month)?, m)))
        .collect();
    let months: BTreeSet<&String> = facts.reported.iter().chain(&facts.active).collect();
    let mut chronicle = Vec::new();
    for month in months {
        let name = t.month(month_number(month)).to_string();
        if !facts.reported.contains(month) {
            chronicle.push(ChronicleLine {
                month: name,
                text: None,
                anchors: Vec::new(),
            });
            continue;
        }
        let Some(d) = drafted.get(month).filter(|d| !d.text.trim().is_empty()) else {
            continue;
        };
        chronicle.push(ChronicleLine {
            month: name,
            text: Some(d.text.trim().to_string()),
            anchors: checked(&d.anchors, &any_section, &mut check),
        });
    }

    let foundations = draft
        .foundations
        .iter()
        .filter(|f| !f.name.trim().is_empty() && !f.text.trim().is_empty())
        .take(MAX_FOUNDATIONS)
        .map(|f| Foundation {
            name: f.name.trim().to_string(),
            text: f.text.trim().to_string(),
            anchors: checked(&f.anchors, &any_section, &mut check),
        })
        .collect();

    key.extend(other);
    let narrative = Narrative {
        title: facts.title.clone(),
        stats: facts.stats.clone(),
        achievements,
        chronicle,
        projects: key,
        foundations,
        closing: draft.closing.trim().to_string(),
        motto: clean_motto(&draft.motto),
    };
    (narrative, check)
}

/// A motto on one line without the quotation marks models put around it.
pub fn clean_motto(text: &str) -> String {
    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    line.trim_matches(|c: char| {
        matches!(
            c,
            '"' | '\'' | '\u{201c}' | '\u{201d}' | '\u{300c}' | '\u{300d}'
        )
    })
    .trim()
    .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lang::EN;

    fn facts() -> YearFacts {
        let project = |id: i64, name: &str, months: &[&str]| ProjectFacts {
            id,
            name: name.into(),
            months: months.iter().map(|m| m.to_string()).collect(),
            stats: format!("{id}00 h"),
        };
        YearFacts {
            title: "2026 · Year in review".into(),
            stats: "941 h".into(),
            projects: vec![
                project(3, "Ledger", &["2026-01", "2026-02", "2026-04"]),
                project(5, "Site", &["2026-03"]),
                project(7, "Tools", &["2026-04"]),
            ],
            reported: ["2026-01", "2026-03", "2026-04"].map(String::from).into(),
            active: ["2026-01", "2026-02", "2026-03", "2026-04"]
                .map(String::from)
                .into(),
        }
    }

    #[test]
    fn reviews_keep_levels_items_and_months_that_exist() {
        let months: BTreeSet<String> = ["2026-01", "2026-04"].map(String::from).into();
        let r = parse_review(
            r#"```json
            {"level": "Key", "reason": "r", "summary": "s",
             "items": [{"level": "milestone", "text": "a", "months": ["2026-4", "2026-09"]},
                       {"level": "ordinary", "text": "b", "months": ["2026-01"]}],
             "foundations": [{"name": "core", "text": "t", "months": ["2026-01"]}]}
            ```"#,
            &months,
        )
        .unwrap();
        assert_eq!(r.level, "key");
        assert_eq!(r.items.len(), 1);
        assert_eq!(r.items[0].months, vec!["2026-04".to_string()]);
        assert_eq!(r.foundations[0].months, vec!["2026-01".to_string()]);
    }

    #[test]
    fn the_draft_is_held_to_levels_limits_anchors_and_reported_months() {
        let draft = parse_draft(
            r#"{
              "projects": [
                {"id": "P5", "level": "key", "milestones": [], "line": {"text": "moved", "anchors": ["M2026-03.P5"]}},
                {"id": 3, "level": "key", "milestones": [
                   {"text": "core", "anchors": ["M2026-02.P3", "M2026-01.P3", "M2026-03.P5"]}]},
                {"id": 3, "level": "other", "line": {"text": "dup"}},
                {"id": 9, "level": "key", "milestones": [{"text": "ghost"}]},
                {"id": 7, "level": "none"}
              ],
              "achievements": [
                {"level": "memorable", "text": "late", "anchors": ["M2026-04.P3"]},
                {"level": "milestone", "text": "early", "anchors": ["M2026-01.P3"]},
                {"level": "nonsense", "text": "plain"}
              ],
              "chronicle": [
                {"month": "2026-01", "text": "Jan line"},
                {"month": "2026-02", "text": "invented"},
                {"month": "2026-4", "text": "Apr line", "anchors": ["M2026-04.P7"]}
              ],
              "foundations": [{"name": "core", "text": "kept", "anchors": ["M2026-05.P3"]}],
              "closing": "Done.",
              "motto": "  “Keep the floor level.” "
            }"#,
        )
        .unwrap();
        let (n, check) = check_draft(&draft, &facts(), EN.yearly());

        // A key project without milestones is another project; IDs count once; unknown and
        // unmentioned projects are left out; key projects come first.
        let names: Vec<(&str, bool)> = n
            .projects
            .iter()
            .map(|p| (p.name.as_str(), p.key))
            .collect();
        assert_eq!(names, vec![("Ledger", true), ("Site", false)]);
        assert_eq!(n.projects[0].stats, "300 h");
        // A project's own anchors only, in month order, and the time they span.
        assert_eq!(
            n.projects[0].items[0].anchors,
            vec![("2026-01".into(), 3), ("2026-02".into(), 3)]
        );
        assert_eq!(n.projects[0].items[0].when, "Jan–Feb");

        // Achievements in date order; an unknown level counts as a milestone.
        let texts: Vec<&str> = n.achievements.iter().map(|a| a.text.as_str()).collect();
        assert_eq!(texts, vec!["early", "late", "plain"]);
        assert_eq!(n.achievements[1].level, Some(ItemLevel::Memorable));

        // February is active without a report: the program's line, not the model's. March
        // has a report but no line from the model, so it is left out.
        let months: Vec<(&str, Option<&str>)> = n
            .chronicle
            .iter()
            .map(|c| (c.month.as_str(), c.text.as_deref()))
            .collect();
        assert_eq!(
            months,
            vec![
                ("Jan", Some("Jan line")),
                ("Feb", None),
                ("Apr", Some("Apr line"))
            ]
        );
        assert_eq!(n.chronicle[2].anchors, vec![("2026-04".into(), 7)]);

        // An anchor to a month without a section is removed.
        assert!(n.foundations[0].anchors.is_empty());
        assert_eq!(n.motto, "Keep the floor level.");
        assert_eq!(check.invalid, 2);
    }

    #[test]
    fn achievements_stay_within_their_limits() {
        let mut draft = YearDraft::default();
        for i in 0..8 {
            draft.achievements.push(DraftItem {
                level: "milestone".into(),
                text: format!("m{i}"),
                anchors: vec![],
            });
        }
        for i in 0..5 {
            draft.achievements.push(DraftItem {
                level: "memorable".into(),
                text: format!("r{i}"),
                anchors: vec![],
            });
        }
        let (n, _) = check_draft(&draft, &facts(), EN.yearly());
        let milestones = n
            .achievements
            .iter()
            .filter(|a| a.level == Some(ItemLevel::Milestone))
            .count();
        assert_eq!(milestones, MAX_ACHIEVEMENT_MILESTONES);
        assert_eq!(n.achievements.len(), MAX_ACHIEVEMENTS);
    }
}
