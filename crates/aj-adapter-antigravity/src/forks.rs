//! Verify a copied prefix using the original step stream, including steps absent from IR.

use std::fs::File;
use std::io::{BufRead, BufReader};

use aj_adapter::{CopiedHistory, ParseOutput, SourceFile};
use aj_ir::IrEvent;
use serde_json::Value;

use crate::parse::Parser;

pub(super) fn check(a: &SourceFile, b: &SourceFile) -> Option<CopiedHistory> {
    let (parent, child) = aj_adapter::older_first(a, b)?;
    if parent.path.parent()?.ancestors().nth(3) != child.path.parent()?.ancestors().nth(3) {
        return None;
    }
    let mut left = BufReader::new(File::open(&parent.path).ok()?);
    let mut right = BufReader::new(File::open(&child.path).ok()?);
    let openings = shared(
        &mut left,
        &mut right,
        &parent.source_session_id,
        &child.source_session_id,
    )?;
    Some(CopiedHistory {
        child: child.source_session_id.clone(),
        openings,
        ..Default::default()
    })
}

// Reuse parsing rules: a settings notification or an empty input is not a boundary.
fn opening(line: &str) -> Option<String> {
    let mut out = ParseOutput::default();
    Parser::new(false, None).line(line.as_bytes(), &mut out);
    match out.events.pop()? {
        IrEvent::TurnStart {
            source_event_id, ..
        } => Some(source_event_id),
        _ => None,
    }
}

fn shared(
    mut parent: impl BufRead,
    mut child: impl BufRead,
    old: &str,
    new: &str,
) -> Option<Vec<String>> {
    let mut openings = Vec::new();
    let mut answered = false;
    let mut rewritten = false;
    let mut responses = 0;
    let mut results = 0;
    let mut previous = None;
    let (mut a, mut b) = (String::new(), String::new());
    loop {
        a.clear();
        b.clear();
        parent.read_line(&mut a).ok()?;
        child.read_line(&mut b).ok()?;
        if [&a, &b]
            .iter()
            .any(|line| !line.is_empty() && !line.ends_with('\n'))
        {
            return None;
        }
        // Only the conversation's own UUID can change. Preserve all other IDs and content.
        let same = a == b || (is_uuid(old) && is_uuid(new) && a.split(old).eq(b.split(new)));
        if !same || b.is_empty() {
            // A simultaneous short greeting can be identical down to the second.
            // Require fork-specific evidence or a long, matching tool trace.
            if !(rewritten || (responses >= 3 && results >= 3))
                || !answered
                || openings.is_empty()
                || (!a.is_empty() && opening(&a).is_none())
                || (!b.is_empty() && opening(&b).is_none())
            {
                return None;
            }
            return Some(openings);
        }
        rewritten |= a != b;
        let record: Value = serde_json::from_str(&a).ok()?;
        let index = record["step_index"].as_u64()?;
        if previous.is_some_and(|last| last >= index) {
            return None;
        }
        previous = Some(index);
        match record["type"].as_str()? {
            "USER_INPUT" if record["source"] == "USER_EXPLICIT" => {
                openings.push(opening(&a)?);
                answered = false;
            }
            "PLANNER_RESPONSE" if record["status"] == "DONE" => {
                answered = true;
                responses += 1;
            }
            ty if super::TOOL_RESULT_STEP_TYPES.contains(&ty) => results += 1,
            _ => {}
        }
    }
}

fn is_uuid(id: &str) -> bool {
    id.len() == 36
        && id.bytes().enumerate().all(|(i, c)| match i {
            8 | 13 | 18 | 23 => c == b'-',
            _ => c.is_ascii_hexdigit(),
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    const SOURCE: &str = include_str!("../../../fixtures/antigravity/fork.jsonl");
    const OLD: &str = "11111111-1111-1111-1111-111111111111";
    const NEW: &str = "22222222-2222-2222-2222-222222222222";

    #[test]
    fn only_complete_copied_turns_match() {
        let check = |s: &str| shared(SOURCE.as_bytes(), s.as_bytes(), OLD, NEW);
        assert_eq!(check(SOURCE), None);
        let fork = SOURCE
            .replace(OLD, NEW)
            .replace("Revise the plan", "Another direction");
        assert_eq!(check(&fork), Some(vec!["step:0".to_string()]));
        let prefix = &fork[..fork.find("{\"step_index\":2").unwrap()];
        assert_eq!(check(prefix), Some(vec!["step:0".to_string()]));
        assert_eq!(check(&prefix[..prefix.len() - 1]), None);
        assert_eq!(check(&fork.replace("Saved", "Other")), None);
        assert_eq!(
            check(&fork.replace(NEW, "33333333-3333-3333-3333-333333333333")),
            None
        );
        assert_eq!(check(&fork.replace("00:01:00Z", "bad")), None);
        assert_eq!(check(&fork.replace("Another direction", "")), None);
        assert_eq!(check(&fork.replace("Draft", "Change")), None);
    }
}
