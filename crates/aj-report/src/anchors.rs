//! Source anchors: `[#S12]` (a slice) and `[#S12.T5]` (a turn inside a slice), and in a year in
//! review `[#M2026-04.P3]` (project 3's section of the April 2026 monthly report).
//!
//! Anchors written by the model are not trusted; they are verified against the set of IDs in this request's input.

use std::collections::{BTreeSet, HashMap};
use std::sync::OnceLock;

use regex::Regex;

/// Anything that looks like an anchor: `[#S<digits>` or `[S<digits>` followed by an arbitrary short tail.
fn anchor_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r" ?\[#?S(\d+)([^\]\n]{0,60})\]").expect("anchor regex"))
}

/// The tail of a well-formed anchor: empty, `.T5`, `.T5,T7`, or `.T5, S12.T7`.
fn turns_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"^\.T\d+(?:\s*,\s*(?:#?S\d+\.)?\.?T?\d+)*$").expect("turn list regex")
    })
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct AnchorCheck {
    /// Number of slice or turn references found.
    pub total: usize,
    /// How many of them pointed at something that does not exist, or were malformed.
    pub invalid: usize,
}

/// Remove anchors that point to a slice or turn that does not exist, and rewrite merged
/// anchors into the canonical one-turn-per-anchor form. `valid` maps a slice ID to the
/// turn indexes it contains.
pub fn verify(markdown: &str, valid: &HashMap<i64, BTreeSet<i64>>) -> (String, AnchorCheck) {
    let mut check = AnchorCheck::default();
    let cleaned = anchor_re().replace_all(markdown, |caps: &regex::Captures| {
        let lead = if caps[0].starts_with(' ') { " " } else { "" };
        let tail = &caps[2];
        let Some(turns) = caps[1].parse::<i64>().ok().and_then(|id| valid.get(&id)) else {
            check.total += 1;
            check.invalid += 1;
            return String::new();
        };
        let slice = &caps[1];

        if tail.is_empty() {
            check.total += 1;
            return format!("{lead}[#S{slice}]");
        }
        if !turns_re().is_match(tail) {
            check.total += 1;
            check.invalid += 1;
            return String::new();
        }
        let mut kept = Vec::new();
        for part in tail[1..].split(',') {
            check.total += 1;
            let token = part.trim();
            let parsed_turn =
                if let Some(rest) = token.strip_prefix("#S").or_else(|| token.strip_prefix('S')) {
                    match rest.split_once('.') {
                        Some((part_slice, turn_part)) if part_slice == slice => {
                            turn_part.trim_start_matches('T').parse::<i64>().ok()
                        }
                        _ => None,
                    }
                } else {
                    token
                        .trim_start_matches('.')
                        .trim_start_matches('T')
                        .parse::<i64>()
                        .ok()
                };
            match parsed_turn {
                Some(t) if turns.contains(&t) => kept.push(format!("[#S{slice}.T{t}]")),
                _ => check.invalid += 1,
            }
        }
        if kept.is_empty() {
            String::new()
        } else {
            format!("{lead}{}", kept.join(" "))
        }
    });
    (cleaned.into_owned(), check)
}

/// A canonical anchor as stored after [`verify`]: `[#S12]` or `[#S12.T5]`, with its leading space.
fn canonical_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r" ?\[#S(\d+)(?:\.T(\d+))?\]").expect("canonical anchor regex"))
}

/// The slices and turns a stored report cites, in order of appearance.
pub fn references(markdown: &str) -> Vec<(i64, Option<i64>)> {
    canonical_re()
        .captures_iter(markdown)
        .filter_map(|c| {
            let slice = c[1].parse().ok()?;
            Some((slice, c.get(2).and_then(|t| t.as_str().parse().ok())))
        })
        .collect()
}

/// The text with every canonical anchor removed.
pub fn strip(markdown: &str) -> String {
    canonical_re().replace_all(markdown, "").into_owned()
}

/// A project's section in a monthly report: month key (`2026-04`) and project ID.
pub type MonthAnchor = (String, i64);

/// A canonical month anchor as stored: `[#M2026-04.P3]`, with its leading space.
fn month_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r" ?\[#M(\d{4}-\d{2})\.P(\d+)\]").expect("month anchor regex"))
}

/// The canonical form of a month anchor: `[#M2026-04.P3]`.
pub fn month_anchor((month, project): &MonthAnchor) -> String {
    format!("[#M{month}.P{project}]")
}

/// A month anchor as a model writes it: `M2026-04.P3`, with or without `[#` and `]`, and
/// with a single-digit month. `None` when it is not one.
pub fn parse_month_anchor(text: &str) -> Option<MonthAnchor> {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| {
        Regex::new(r"^\[?#?M(\d{4})-(\d{1,2})\.P(\d+)\]?$").expect("month anchor regex")
    });
    let c = re.captures(text.trim())?;
    let month: u32 = c[2].parse().ok()?;
    if !(1..=12).contains(&month) {
        return None;
    }
    Some((format!("{}-{month:02}", &c[1]), c[3].parse().ok()?))
}

/// The month anchors a stored text cites, in order of appearance.
pub fn month_references(text: &str) -> Vec<MonthAnchor> {
    month_re()
        .captures_iter(text)
        .filter_map(|c| Some((c[1].to_string(), c[2].parse().ok()?)))
        .collect()
}

/// The text with every month anchor removed.
pub fn strip_months(text: &str) -> String {
    month_re().replace_all(text, "").into_owned()
}

/// The text with month anchors turned into plain references for reading outside Lantai, each
/// written by `label` from its month and project: with the month alone,
/// `[#M2026-04.P3] [#M2026-04.P5]` becomes `[2026-04]` (a reference right after one with the
/// same label is dropped).
pub fn months_as_references(text: &str, label: impl Fn(&str, i64) -> String) -> String {
    let mut out = String::with_capacity(text.len());
    let mut last = 0;
    let mut previous: Option<(usize, String)> = None;
    for c in month_re().captures_iter(text) {
        let m = c.get(0).expect("whole match");
        let between = &text[last..m.start()];
        let month = label(&c[1], c[2].parse().unwrap_or_default());
        let repeat = between.trim().is_empty()
            && previous
                .as_ref()
                .is_some_and(|(end, p)| *end == last && *p == month);
        if repeat {
            // Same month right after the previous reference: drop it with the space between.
        } else {
            out.push_str(between);
            let lead = if m.as_str().starts_with(' ') { " " } else { "" };
            out.push_str(&format!("{lead}[{month}]"));
        }
        last = m.end();
        previous = Some((last, month));
    }
    out.push_str(&text[last..]);
    out
}

/// Retarget canonical citations without normalizing any surrounding user text.
pub(crate) fn redirect(
    markdown: &str,
    turns: &aj_core::scan::Redirects,
    slices: &std::collections::BTreeMap<i64, Vec<i64>>,
) -> String {
    // Expand adjacent slice references as one set. A surviving partial slice
    // can itself be a target, so replacing it independently grows the list on replay.
    static GROUP: OnceLock<Regex> = OnceLock::new();
    let re = GROUP.get_or_init(|| Regex::new(r"(?:\[#S[0-9]+\])+|\[#S[0-9]+\.T[0-9]+\]").unwrap());
    re.replace_all(markdown, |caps: &regex::Captures| {
        let raw = &caps[0];
        let refs = references(raw);
        if let [(s, Some(t))] = refs.as_slice() {
            return turns
                .get(&(*s, *t))
                .map(|(a, b)| format!("[#S{a}.T{b}]"))
                .unwrap_or_else(|| raw.to_string());
        }
        if !refs.iter().any(|(id, _)| slices.contains_key(id))
            || refs.len() != raw.matches("[#S").count()
        {
            return raw.to_string();
        }
        let mut expanded = BTreeSet::new();
        let mut emitted = BTreeSet::new();
        let mut out = String::new();
        let mut stack: Vec<_> = refs.into_iter().rev().map(|(id, _)| (id, false)).collect();
        while let Some((id, terminal)) = stack.pop() {
            if let Some(ids) = slices.get(&id).filter(|_| !terminal) {
                if expanded.insert(id) {
                    stack.extend(ids.iter().rev().map(|&dst| (dst, dst == id)));
                }
            } else if emitted.insert(id) {
                out.push_str(&format!("[#S{id}]"));
            }
        }
        if out.is_empty() {
            raw.to_string()
        } else {
            out
        }
    })
    .into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeated_expansion_of_partial_and_nested_slices_is_stable() {
        let turns = [((4, 0), (1, 0))].into();
        let slices = [(4, vec![3, 4]), (3, vec![1, 2, 3])].into();
        let text = "Intro [#S4][#S3] and [#S4.T0] [#S4.T8] [#S9][#S9]";
        let once = redirect(text, &turns, &slices);
        assert_eq!(
            once,
            "Intro [#S1][#S2][#S3][#S4] and [#S1.T0] [#S4.T8] [#S9][#S9]"
        );
        assert_eq!(redirect(&once, &turns, &slices), once);
    }

    #[test]
    fn month_anchors_parse_leniently_and_render_canonically() {
        assert_eq!(
            parse_month_anchor("M2026-4.P3"),
            Some(("2026-04".into(), 3))
        );
        assert_eq!(
            parse_month_anchor("[#M2026-04.P12]"),
            Some(("2026-04".into(), 12))
        );
        assert_eq!(parse_month_anchor("M2026-13.P3"), None);
        assert_eq!(parse_month_anchor("S12.T5"), None);
        assert_eq!(month_anchor(&("2026-04".into(), 3)), "[#M2026-04.P3]");
        let md = "- a (Apr) [#M2026-04.P3] [#M2026-04.P5]\n- b [#M2026-05.P3] [#S12]";
        assert_eq!(
            month_references(md),
            vec![
                ("2026-04".into(), 3),
                ("2026-04".into(), 5),
                ("2026-05".into(), 3)
            ]
        );
        assert_eq!(strip_months(md), "- a (Apr)\n- b [#S12]");
        assert_eq!(
            months_as_references(md, |month, _| month.to_string()),
            "- a (Apr) [2026-04]\n- b [2026-05] [#S12]"
        );
        assert_eq!(
            months_as_references(md, |month, p| format!("{month} · P{p}")),
            "- a (Apr) [2026-04 · P3] [2026-04 · P5]\n- b [2026-05 · P3] [#S12]"
        );
        // Slice anchors never take month anchors for theirs.
        assert!(references(md).iter().all(|(s, _)| *s == 12));
    }

    fn valid() -> HashMap<i64, BTreeSet<i64>> {
        HashMap::from([(12, BTreeSet::from([3, 5, 7]))])
    }

    #[test]
    fn references_and_strip_read_canonical_anchors() {
        let md = "- Did X [#S12.T5] [#S12.T7]\n- Did Y [#S3]";
        assert_eq!(
            references(md),
            vec![(12, Some(5)), (12, Some(7)), (3, None)]
        );
        assert_eq!(strip(md), "- Did X\n- Did Y");
    }

    #[test]
    fn strips_hallucinated_anchors_only() {
        let md = "- fix login [#S12.T5]\n- refactor cache [#S99]\n- add tests [#S12] [#S12.T8]";
        let (out, check) = verify(md, &valid());
        assert_eq!(
            out,
            "- fix login [#S12.T5]\n- refactor cache\n- add tests [#S12]"
        );
        assert_eq!(
            check,
            AnchorCheck {
                total: 4,
                invalid: 2
            }
        );
    }

    #[test]
    fn merged_anchors_are_checked_per_turn_and_rewritten() {
        let md = "- a [#S12.T3,T5]\n- b [#S12.T5, 9]\n- c [#S12.T8,T9]";
        let (out, check) = verify(md, &valid());
        assert_eq!(out, "- a [#S12.T3] [#S12.T5]\n- b [#S12.T5]\n- c");
        assert_eq!(
            check,
            AnchorCheck {
                total: 6,
                invalid: 3
            }
        );
    }

    #[test]
    fn malformed_anchors_are_removed_and_other_brackets_untouched() {
        let md = "- a [#S12-T5]\n- b [#S12.turn5]\n- see [#123] and [link](#S12)";
        let (out, check) = verify(md, &valid());
        assert_eq!(out, "- a\n- b\n- see [#123] and [link](#S12)");
        assert_eq!(
            check,
            AnchorCheck {
                total: 2,
                invalid: 2
            }
        );
    }

    #[test]
    fn anchors_without_hash_and_slice_repeated_merges_are_normalized() {
        let md = "- a [S12.T5] [S12] [S99.T1]\n- b [#S12.T3, S12.T5] [S12.T5, #S12.T7]";
        let (out, check) = verify(md, &valid());
        assert_eq!(
            out,
            "- a [#S12.T5] [#S12]\n- b [#S12.T3] [#S12.T5] [#S12.T5] [#S12.T7]"
        );
        assert_eq!(
            check,
            AnchorCheck {
                total: 7,
                invalid: 1
            }
        );
    }
}
