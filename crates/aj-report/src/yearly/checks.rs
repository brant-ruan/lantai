//! What the two steps of a year in review return, and the program's checks on it (docs/SPEC.md,
//! "Year in review", "Checks"). Pure logic.
//!
//! Step 1 returns one project's review: a suggested level, its milestone and memorable items
//! by month, a summary and foundation candidates. Step 2 returns the year's draft. Neither is
//! trusted: levels come from a fixed set and stay within their limits, anchors are checked
//! against the monthly sections that exist, one achievement is the lead, and chapters keep to
//! the year's months, in order and without overlap.

use std::collections::{BTreeMap, BTreeSet};

use anyhow::Result;
use serde::{Deserialize, Deserializer, Serialize};

use super::narrative::{one_line, Chapter, Foundation, Item, ItemLevel, Narrative, ProjectBlock};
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
/// Chapters at most.
pub const MAX_CHAPTERS: usize = 4;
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
    pub headline: String,
    #[serde(default)]
    pub projects: Vec<DraftProject>,
    #[serde(default)]
    pub achievements: Vec<DraftItem>,
    #[serde(default)]
    pub chapters: Vec<DraftChapter>,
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
    pub essence: String,
    #[serde(default)]
    pub milestones: Vec<DraftItem>,
    #[serde(default)]
    pub line: Option<DraftItem>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct DraftItem {
    #[serde(default)]
    pub level: String,
    /// The year's lead achievement.
    #[serde(default, deserialize_with = "lenient_bool")]
    pub lead: bool,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub anchors: Vec<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct DraftChapter {
    #[serde(default)]
    pub name: String,
    /// First and last month keys (`2026-02`); `to` may be left out for one month.
    #[serde(default)]
    pub from: String,
    #[serde(default)]
    pub to: String,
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

/// `true`, `"true"` or `1`; anything else is false.
fn lenient_bool<'de, D: Deserializer<'de>>(d: D) -> Result<bool, D::Error> {
    let v = serde_json::Value::deserialize(d)?;
    Ok(match v {
        serde_json::Value::Bool(b) => b,
        serde_json::Value::String(s) => s.trim().eq_ignore_ascii_case("true"),
        serde_json::Value::Number(n) => n.as_i64() == Some(1),
        _ => false,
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
    pub year: i32,
    pub title: String,
    pub stats: String,
    pub projects: Vec<ProjectFacts>,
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
                    .filter_map(|m| {
                        let level = item_level(&m.level).unwrap_or(ItemLevel::Milestone);
                        item(m, Some(level), &own, t, &mut check)
                    })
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
                            items: vec![line],
                            ..Default::default()
                        });
                    }
                    continue;
                }
                key.push(ProjectBlock {
                    name: facts.name.clone(),
                    key: true,
                    stats: facts.stats.clone(),
                    essence: one_line(&dp.essence),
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
                        items: vec![line],
                        ..Default::default()
                    });
                }
            }
            ProjectLevel::NotMentioned => {}
        }
    }

    // Achievements: within the limits of each level and in all; the lead first, then date
    // order.
    let (mut milestones, mut memorable) = (0, 0);
    let mut achievements: Vec<Item> = Vec::new();
    let mut leads: Vec<bool> = Vec::new();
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
            leads.push(d.lead);
        }
    }
    let lead = leads
        .iter()
        .position(|&l| l)
        .or_else(|| {
            achievements
                .iter()
                .position(|a| a.level == Some(ItemLevel::Milestone))
        })
        .unwrap_or(0);
    let lead = (lead < achievements.len()).then(|| achievements.remove(lead));
    achievements.sort_by(|a, b| match (a.anchors.first(), b.anchors.first()) {
        (Some(x), Some(y)) => x.0.cmp(&y.0),
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => std::cmp::Ordering::Equal,
    });
    if let Some(lead) = lead {
        achievements.insert(0, lead);
    }

    // Chapters: months of the year, in order and not overlapping; one that breaks the order
    // is dropped. A chapter's anchors fall within its months.
    let year_prefix = format!("{}-", facts.year);
    let mut chapters: Vec<Chapter> = Vec::new();
    let mut last: Option<String> = None;
    for d in &draft.chapters {
        if chapters.len() >= MAX_CHAPTERS {
            break;
        }
        let (name, text) = (one_line(&d.name), d.text.trim());
        let Some(from) = month_key(&d.from) else {
            continue;
        };
        let to = month_key(&d.to).unwrap_or_else(|| from.clone());
        let in_year = from.starts_with(&year_prefix) && to.starts_with(&year_prefix);
        let in_order = from <= to && last.as_ref().is_none_or(|l| &from > l);
        if name.is_empty() || text.is_empty() || !in_year || !in_order {
            continue;
        }
        let within = |a: &MonthAnchor| any_section(a) && a.0 >= from && a.0 <= to;
        chapters.push(Chapter {
            name,
            from: month_number(&from),
            to: month_number(&to),
            text: text.to_string(),
            anchors: checked(&d.anchors, &within, &mut check),
        });
        last = Some(to);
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
        headline: clean_sentence(&draft.headline),
        achievements,
        chapters,
        projects: key,
        foundations,
        closing: draft.closing.trim().to_string(),
        motto: clean_sentence(&draft.motto),
    };
    (narrative, check)
}

/// A motto or headline on one line without the quotation marks models put around it.
pub fn clean_sentence(text: &str) -> String {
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
            year: 2026,
            title: "2026 · Year in review".into(),
            stats: "941 h".into(),
            projects: vec![
                project(3, "Ledger", &["2026-01", "2026-02", "2026-04"]),
                project(5, "Site", &["2026-03"]),
                project(7, "Tools", &["2026-04"]),
            ],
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
    fn the_draft_is_held_to_levels_limits_and_anchors() {
        let draft = parse_draft(
            r#"{
              "headline": " “Ledger became a core.” ",
              "projects": [
                {"id": "P5", "level": "key", "milestones": [], "line": {"text": "moved", "anchors": ["M2026-03.P5"]}},
                {"id": 3, "level": "key", "essence": "From scripts\n to a core.", "milestones": [
                   {"level": "memorable", "text": "core", "anchors": ["M2026-02.P3", "M2026-01.P3", "M2026-03.P5"]},
                   {"text": "switch", "anchors": ["M2026-04.P3"]}]},
                {"id": 3, "level": "other", "line": {"text": "dup"}},
                {"id": 9, "level": "key", "milestones": [{"text": "ghost"}]},
                {"id": 7, "level": "none"}
              ],
              "achievements": [
                {"level": "memorable", "text": "late", "anchors": ["M2026-04.P3"]},
                {"level": "milestone", "text": "early", "anchors": ["M2026-01.P3"]},
                {"level": "nonsense", "text": "plain"}
              ],
              "foundations": [{"name": "core", "text": "kept", "anchors": ["M2026-05.P3"]}],
              "closing": "Done.",
              "motto": "  “Keep the floor level.” "
            }"#,
        )
        .unwrap();
        let (n, check) = check_draft(&draft, &facts(), EN.yearly());
        assert_eq!(n.headline, "Ledger became a core.");

        // A key project without milestones is another project; IDs count once; unknown and
        // unmentioned projects are left out; key projects come first.
        let names: Vec<(&str, bool)> = n
            .projects
            .iter()
            .map(|p| (p.name.as_str(), p.key))
            .collect();
        assert_eq!(names, vec![("Ledger", true), ("Site", false)]);
        assert_eq!(n.projects[0].stats, "300 h");
        assert_eq!(n.projects[0].essence, "From scripts to a core.");
        // A project's own anchors only, in month order, and the time they span; milestones
        // keep their level, a milestone by default.
        let ledger = &n.projects[0].items;
        assert_eq!(
            ledger[0].anchors,
            vec![("2026-01".into(), 3), ("2026-02".into(), 3)]
        );
        assert_eq!(ledger[0].when, "Jan–Feb");
        assert_eq!(ledger[0].level, Some(ItemLevel::Memorable));
        assert_eq!(ledger[1].level, Some(ItemLevel::Milestone));
        assert_eq!(n.projects[1].items[0].level, None);

        // None marked as the lead: the first milestone leads, the rest keep date order; an
        // unknown level counts as a milestone.
        let texts: Vec<&str> = n.achievements.iter().map(|a| a.text.as_str()).collect();
        assert_eq!(texts, vec!["early", "late", "plain"]);
        assert_eq!(n.achievements[1].level, Some(ItemLevel::Memorable));

        // An anchor to a month without a section is removed.
        assert!(n.foundations[0].anchors.is_empty());
        assert_eq!(n.motto, "Keep the floor level.");
        assert_eq!(check.invalid, 2);
    }

    #[test]
    fn the_marked_lead_comes_first() {
        let draft = parse_draft(
            r#"{"achievements": [
                {"level": "milestone", "text": "a", "anchors": ["M2026-01.P3"]},
                {"level": "milestone", "text": "b", "anchors": ["M2026-02.P3"]},
                {"level": "memorable", "lead": "true", "text": "c", "anchors": ["M2026-04.P3"]},
                {"level": "milestone", "lead": true, "text": "d", "anchors": ["M2026-03.P5"]}
            ]}"#,
        )
        .unwrap();
        let (n, _) = check_draft(&draft, &facts(), EN.yearly());
        let texts: Vec<&str> = n.achievements.iter().map(|a| a.text.as_str()).collect();
        assert_eq!(texts, vec!["c", "a", "b", "d"]);
    }

    #[test]
    fn chapters_keep_to_the_year_in_order() {
        let draft = parse_draft(
            r#"{"chapters": [
                {"name": "Tearing down", "from": "2026-01", "to": "2026-02", "text": "t1",
                 "anchors": ["M2026-02.P3", "M2026-04.P3"]},
                {"name": "Overlap", "from": "2026-02", "to": "2026-03", "text": "dropped"},
                {"name": "Last year", "from": "2025-11", "to": "2025-12", "text": "dropped"},
                {"name": "Backwards", "from": "2026-05", "to": "2026-04", "text": "dropped"},
                {"name": "", "from": "2026-03", "text": "no name"},
                {"name": "Settling", "from": "2026-3", "text": "t2", "anchors": ["M2026-03.P5"]},
                {"name": "Rebuilding", "from": "2026-04", "to": "2026-06", "text": "t3"},
                {"name": "Shipping", "from": "2026-07", "to": "2026-08", "text": "t4"},
                {"name": "Too many", "from": "2026-09", "to": "2026-12", "text": "t5"}
            ]}"#,
        )
        .unwrap();
        let (n, check) = check_draft(&draft, &facts(), EN.yearly());
        let spans: Vec<(&str, u32, u32)> = n
            .chapters
            .iter()
            .map(|c| (c.name.as_str(), c.from, c.to))
            .collect();
        assert_eq!(
            spans,
            vec![
                ("Tearing down", 1, 2),
                ("Settling", 3, 3),
                ("Rebuilding", 4, 6),
                ("Shipping", 7, 8)
            ]
        );
        // An anchor outside the chapter's months is removed.
        assert_eq!(n.chapters[0].anchors, vec![("2026-02".into(), 3)]);
        assert_eq!(n.chapters[1].anchors, vec![("2026-03".into(), 5)]);
        assert_eq!(check.invalid, 1);
    }

    #[test]
    fn achievements_stay_within_their_limits() {
        let mut draft = YearDraft::default();
        for i in 0..8 {
            draft.achievements.push(DraftItem {
                level: "milestone".into(),
                text: format!("m{i}"),
                ..Default::default()
            });
        }
        for i in 0..5 {
            draft.achievements.push(DraftItem {
                level: "memorable".into(),
                text: format!("r{i}"),
                ..Default::default()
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
