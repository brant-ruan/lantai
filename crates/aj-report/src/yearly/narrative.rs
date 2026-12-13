//! A year in review as the program holds it: its parts, how they are written as Markdown and
//! how a stored review is read back into parts (docs/SPEC.md, "Year in review"). Pure logic.
//!
//! The layout is fixed: title and stats line (the program's) and the headline, then
//! `## Achievements` (the lead first) and `## Chapters`, one `## <project>` per project
//! mentioned, then `## Foundations` and `## Closing`. Fixed sections are told from project
//! sections by their place; a key project's section starts with the program's stats line and
//! its essence, another project's has a single item.

use crate::anchors::{self, MonthAnchor};
use crate::lang::YearlyText;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemLevel {
    Milestone,
    Memorable,
}

/// One point: an achievement, a project milestone or another project's line.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Item {
    /// Written as a mark in front of achievements only.
    pub level: Option<ItemLevel>,
    pub text: String,
    /// The time written after it (`Apr`, `Jan–Feb`); empty when unknown.
    pub when: String,
    pub anchors: Vec<MonthAnchor>,
}

/// One phase of the year: a span of months with a name and what it achieved.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Chapter {
    pub name: String,
    /// First and last month (1 to 12).
    pub from: u32,
    pub to: u32,
    pub text: String,
    pub anchors: Vec<MonthAnchor>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProjectBlock {
    pub name: String,
    /// A key project (its own card) rather than one line among the other projects.
    pub key: bool,
    /// The program's stats line of a key project, without `> `.
    pub stats: String,
    /// What a key project became over the year, in one sentence.
    pub essence: String,
    pub items: Vec<Item>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Foundation {
    pub name: String,
    pub text: String,
    pub anchors: Vec<MonthAnchor>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Narrative {
    /// The title line without `# `.
    pub title: String,
    /// The stats line under the title, without `> `.
    pub stats: String,
    /// What the year was, in one plain sentence.
    pub headline: String,
    /// The lead first, then date order.
    pub achievements: Vec<Item>,
    pub chapters: Vec<Chapter>,
    /// Key projects first, then the others, each in the order the model gave.
    pub projects: Vec<ProjectBlock>,
    pub foundations: Vec<Foundation>,
    pub closing: String,
    pub motto: String,
}

fn anchor_tail(anchors: &[MonthAnchor]) -> String {
    anchors
        .iter()
        .map(|a| format!(" {}", anchors::month_anchor(a)))
        .collect()
}

fn item_line(item: &Item, t: &YearlyText) -> String {
    let mark = match item.level {
        Some(ItemLevel::Milestone) => format!("{} ", t.milestone),
        Some(ItemLevel::Memorable) => format!("{} ", t.memorable),
        None => String::new(),
    };
    let when = if item.when.is_empty() {
        String::new()
    } else {
        t.when(&item.when)
    };
    format!(
        "- {mark}{}{when}{}",
        one_line(&item.text),
        anchor_tail(&item.anchors)
    )
}

/// Text on one line: models now and then break a sentence.
pub(crate) fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The Markdown of a review, in the layout the program parses.
pub fn render(n: &Narrative, t: &YearlyText) -> String {
    let mut out = format!("# {}\n", n.title);
    if !n.stats.is_empty() {
        out.push_str(&format!("> {}\n", n.stats));
    }
    if !n.headline.trim().is_empty() {
        out.push_str(&one_line(&n.headline));
        out.push('\n');
    }
    let sep = t.label_separator();
    out.push_str(&format!("\n## {}\n", t.achievements));
    for item in &n.achievements {
        out.push_str(&item_line(item, t));
        out.push('\n');
    }
    out.push_str(&format!("\n## {}\n", t.chapters));
    for c in &n.chapters {
        out.push_str(&format!(
            "- **{}**{}{sep}{}{}\n",
            one_line(&c.name),
            t.when(&t.span(c.from, c.to)),
            one_line(&c.text),
            anchor_tail(&c.anchors)
        ));
    }
    for p in &n.projects {
        out.push_str(&format!("\n## {}\n", p.name));
        if p.key && !p.stats.is_empty() {
            out.push_str(&format!("> {}\n", p.stats));
        }
        if p.key && !p.essence.trim().is_empty() {
            out.push_str(&one_line(&p.essence));
            out.push('\n');
        }
        for item in &p.items {
            out.push_str(&item_line(item, t));
            out.push('\n');
        }
    }
    out.push_str(&format!("\n## {}\n", t.foundations));
    for f in &n.foundations {
        out.push_str(&format!(
            "- **{}**{sep}{}{}\n",
            one_line(&f.name),
            one_line(&f.text),
            anchor_tail(&f.anchors)
        ));
    }
    out.push_str(&format!("\n## {}\n", t.closing));
    if !n.closing.trim().is_empty() {
        out.push_str(n.closing.trim());
        out.push('\n');
    }
    if !n.motto.trim().is_empty() {
        out.push_str(&format!("\n> {}\n", one_line(&n.motto)));
    }
    out
}

/// The text of a list item with its trailing anchors and time split off.
fn split_item(text: &str) -> (String, String, Vec<MonthAnchor>) {
    let anchors = anchors::month_references(text);
    let mut rest = anchors::strip_months(text).trim().to_string();
    let mut when = String::new();
    for (open, close) in [('(', ')'), ('\u{ff08}', '\u{ff09}')] {
        if rest.ends_with(close) {
            if let Some(start) = rest.rfind(open) {
                when = rest[start + open.len_utf8()..rest.len() - close.len_utf8()]
                    .trim()
                    .to_string();
                rest = rest[..start].trim_end().to_string();
                break;
            }
        }
    }
    (rest, when, anchors)
}

fn parse_item(line: &str, t: &YearlyText) -> Item {
    let mut text = line.trim();
    let mut level = None;
    if let Some(rest) = text.strip_prefix(t.milestone.as_str()) {
        level = Some(ItemLevel::Milestone);
        text = rest.trim_start();
    } else if let Some(rest) = text.strip_prefix(t.memorable.as_str()) {
        level = Some(ItemLevel::Memorable);
        text = rest.trim_start();
    }
    let (text, when, anchors) = split_item(text);
    Item {
        level,
        text,
        when,
        anchors,
    }
}

/// `**Name** tail` split into the name and the tail; `None` without a bold name.
fn bold_label(text: &str) -> Option<(String, &str)> {
    let (name, tail) = text.strip_prefix("**")?.split_once("**")?;
    Some((name.trim().to_string(), tail.trim_start()))
}

/// The tail with a leading label separator removed: the locale's, then the other script's.
fn after_separator<'a>(tail: &'a str, sep: &str) -> &'a str {
    [sep.trim(), ":", "\u{ff1a}"]
        .into_iter()
        .filter(|s| !s.is_empty())
        .find_map(|s| tail.strip_prefix(s))
        .unwrap_or(tail)
        .trim()
}

/// A leading time in either script's parentheses split off: `(Feb–Apr): text`.
fn leading_when(tail: &str) -> (&str, &str) {
    for (open, close) in [('(', ')'), ('\u{ff08}', '\u{ff09}')] {
        if let Some(rest) = tail.strip_prefix(open) {
            if let Some((when, rest)) = rest.split_once(close) {
                return (when.trim(), rest.trim_start());
            }
        }
    }
    ("", tail)
}

struct Section<'a> {
    heading: &'a str,
    lines: Vec<&'a str>,
}

fn bullets<'a>(lines: &[&'a str]) -> Vec<&'a str> {
    lines
        .iter()
        .filter_map(|l| l.trim_start().strip_prefix("- ").map(str::trim))
        .collect()
}

/// Read a stored review back into its parts. Tolerates missing parts; returns `None` only when
/// the text has fewer sections than the fixed ones.
pub fn parse(markdown: &str, t: &YearlyText) -> Option<Narrative> {
    let mut n = Narrative::default();
    let mut sections: Vec<Section> = Vec::new();
    let mut head: Vec<&str> = Vec::new();
    for line in markdown.lines() {
        if let Some(h) = line.strip_prefix("## ") {
            sections.push(Section {
                heading: h.trim(),
                lines: Vec::new(),
            });
        } else if let Some(s) = sections.last_mut() {
            s.lines.push(line);
        } else {
            head.push(line);
        }
    }
    let mut headline = Vec::new();
    for line in head {
        if let Some(title) = line.strip_prefix("# ") {
            n.title = title.trim().to_string();
        } else if let Some(stats) = line.trim().strip_prefix("> ") {
            n.stats = stats.trim().to_string();
        } else if !line.trim().is_empty() {
            headline.push(line.trim());
        }
    }
    n.headline = headline.join(" ");
    if sections.len() < 4 {
        return None;
    }
    let closing = sections.pop()?;
    let foundations = sections.pop()?;
    let mut rest = sections.into_iter();
    let achievements = rest.next()?;
    let chapters = rest.next()?;

    n.achievements = bullets(&achievements.lines)
        .into_iter()
        .map(|l| parse_item(l, t))
        .collect();
    let sep = t.label_separator();
    n.chapters = bullets(&chapters.lines)
        .into_iter()
        .filter_map(|l| {
            let anchors = anchors::month_references(l);
            let l = anchors::strip_months(l);
            let (name, tail) = bold_label(&l)?;
            let (when, tail) = leading_when(tail);
            let (from, to) = t.parse_span(when).unwrap_or((1, 1));
            Some(Chapter {
                name,
                from,
                to,
                text: after_separator(tail, sep).to_string(),
                anchors,
            })
        })
        .collect();
    for s in rest {
        let stats = s
            .lines
            .iter()
            .find_map(|l| l.trim().strip_prefix("> "))
            .map(|l| l.trim().to_string());
        let essence = s
            .lines
            .iter()
            .map(|l| l.trim())
            .filter(|l| !l.is_empty() && !l.starts_with("> ") && !l.starts_with("- "))
            .collect::<Vec<_>>()
            .join(" ");
        n.projects.push(ProjectBlock {
            name: s.heading.to_string(),
            key: stats.is_some(),
            stats: stats.unwrap_or_default(),
            essence,
            items: bullets(&s.lines)
                .into_iter()
                .map(|l| parse_item(l, t))
                .collect(),
        });
    }
    n.foundations = bullets(&foundations.lines)
        .into_iter()
        .map(|l| {
            let anchors = anchors::month_references(l);
            let l = anchors::strip_months(l);
            let (name, text) = match bold_label(&l) {
                Some((name, tail)) => (name, after_separator(tail, sep).to_string()),
                None => (String::new(), l.trim().to_string()),
            };
            Foundation {
                name,
                text,
                anchors,
            }
        })
        .collect();
    let mut paragraph = Vec::new();
    for line in &closing.lines {
        match line.trim().strip_prefix("> ") {
            Some(m) => n.motto = m.trim().to_string(),
            None => paragraph.push(*line),
        }
    }
    n.closing = paragraph.join("\n").trim().to_string();
    Some(n)
}

/// The review without its motto, for asking for another one.
pub fn without_motto(n: &Narrative) -> Narrative {
    Narrative {
        motto: String::new(),
        ..n.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lang::{EN, ZH_HANS};

    pub(crate) fn sample() -> Narrative {
        Narrative {
            title: "2026 · Year in review".into(),
            stats: "941 h · 231 active days · 4 projects".into(),
            headline: "From settlement scripts to a core anyone can use.".into(),
            achievements: vec![Item {
                level: Some(ItemLevel::Milestone),
                text: "Settlement switched over".into(),
                when: "Apr".into(),
                anchors: vec![("2026-04".into(), 3)],
            }],
            chapters: vec![
                Chapter {
                    name: "Tearing down".into(),
                    from: 1,
                    to: 2,
                    text: "The old scripts were taken apart.".into(),
                    anchors: vec![("2026-01".into(), 3)],
                },
                Chapter {
                    name: "Settling".into(),
                    from: 3,
                    to: 3,
                    text: "The site moved.".into(),
                    anchors: vec![],
                },
            ],
            projects: vec![
                ProjectBlock {
                    name: "Ledger".into(),
                    key: true,
                    stats: "412 h · 120 active days · Jan–Oct".into(),
                    essence: "From scripts to a settlement core.".into(),
                    items: vec![Item {
                        level: Some(ItemLevel::Memorable),
                        text: "Core rewritten".into(),
                        when: "Jan–Feb".into(),
                        anchors: vec![("2026-01".into(), 3), ("2026-02".into(), 3)],
                    }],
                },
                ProjectBlock {
                    name: "Site".into(),
                    key: false,
                    stats: String::new(),
                    essence: String::new(),
                    items: vec![Item {
                        level: None,
                        text: "Moved to static pages".into(),
                        when: "Mar".into(),
                        anchors: vec![("2026-03".into(), 5)],
                    }],
                },
            ],
            foundations: vec![Foundation {
                name: "Settlement core".into(),
                text: "a new currency is configuration".into(),
                anchors: vec![("2026-04".into(), 3)],
            }],
            closing: "A year of laying ground.".into(),
            motto: "Build the floor before the rooms.".into(),
        }
    }

    #[test]
    fn renders_the_fixed_layout_and_reads_it_back() {
        let n = sample();
        let md = render(&n, EN.yearly());
        assert!(md.starts_with(
            "# 2026 · Year in review\n> 941 h · 231 active days · 4 projects\nFrom settlement"
        ));
        assert!(md.contains(
            "## Achievements\n- [milestone] Settlement switched over (Apr) [#M2026-04.P3]\n"
        ));
        assert!(md.contains(
            "## Chapters\n- **Tearing down** (Jan–Feb): The old scripts were taken apart. [#M2026-01.P3]\n- **Settling** (Mar): The site moved.\n"
        ));
        assert!(md.contains(
            "## Ledger\n> 412 h · 120 active days · Jan–Oct\nFrom scripts to a settlement core.\n- [memorable] Core rewritten (Jan–Feb)"
        ));
        assert!(
            md.contains("- **Settlement core**: a new currency is configuration [#M2026-04.P3]")
        );
        assert!(md.ends_with("A year of laying ground.\n\n> Build the floor before the rooms.\n"));
        assert_eq!(parse(&md, EN.yearly()), Some(n));
    }

    #[test]
    fn chinese_layout_round_trips() {
        let mut n = sample();
        n.achievements[0].level = Some(ItemLevel::Memorable);
        let md = render(&n, ZH_HANS.yearly());
        assert!(md.contains("- [难忘] Settlement switched over（Apr） [#M2026-04.P3]"));
        assert!(md.contains("- **Tearing down**（1月–2月）：The old scripts were taken apart."));
        assert_eq!(parse(&md, ZH_HANS.yearly()), Some(n));
    }

    #[test]
    fn too_few_sections_is_not_a_review() {
        assert_eq!(parse("# 2026\n## A\n- x\n", EN.yearly()), None);
    }
}
