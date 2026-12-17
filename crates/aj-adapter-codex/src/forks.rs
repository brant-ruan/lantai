//! Declared forks can replay a whole prefix with new timestamps or just the last usage snapshot.

use super::{is_compressed, peek_types, str_of};
use aj_adapter::{read_complete_lines, read_zstd_lines, CopiedHistory, SourceFile};
use serde_json::Value;

#[derive(PartialEq)]
enum Record {
    Item(Value),
    Usage(Option<u64>, Value),
}

#[derive(Default)]
struct History {
    meta: Value,
    records: Vec<Record>,
}

impl History {
    fn push(&mut self, line: &[u8]) -> Option<()> {
        if let Some((ty, payload)) = peek_types(line) {
            if ty != "session_meta"
                && !(ty == "event_msg" && matches!(payload, Some("token_count" | "item_completed")))
            {
                return Some(());
            }
        }
        let mut row: Value = serde_json::from_slice(line).ok()?;
        let ordinal = row["ordinal"].as_u64();
        let ty = row["type"].as_str()?;
        if ty == "session_meta" && self.meta.is_null() {
            self.meta = row["payload"].take();
        } else if ty == "event_msg" {
            let payload = &mut row["payload"];
            match payload["type"].as_str()? {
                "item_completed" => self
                    .records
                    .push(Record::Item(payload.get_mut("item")?.take())),
                "token_count" if payload["info"].is_object() => self
                    .records
                    .push(Record::Usage(ordinal, payload["info"].take())),
                _ => {}
            }
        }
        Some(())
    }

    fn read(file: &SourceFile) -> Option<Self> {
        let mut history = Self::default();
        let mut valid = true;
        let mut line = |bytes: &[u8]| valid &= history.push(bytes).is_some();
        if is_compressed(&file.path) {
            if read_zstd_lines(&file.path, &mut line).ok()? {
                return None;
            }
        } else if read_complete_lines(&file.path, 0, &mut line).ok()? != file.size {
            return None;
        }
        valid.then_some(history)
    }
}

fn opening(r: &Record) -> Option<&str> {
    let Record::Item(item) = r else { return None };
    if item["type"] != "UserMessage" {
        return None;
    }
    str_of(item, "id")
}

fn shared(parent: &[Record], child: &[Record]) -> Option<Vec<String>> {
    let mut openings = Vec::new();
    let mut answered = false;
    let end = parent
        .iter()
        .zip(child)
        .take_while(|(a, b)| match (a, b) {
            (Record::Usage(_, x), Record::Usage(_, y)) => x == y,
            _ => a == b,
        })
        .count();
    for next in [parent.get(end), child.get(end)].into_iter().flatten() {
        opening(next)?;
    }
    for record in &parent[..end] {
        if let Some(id) = opening(record) {
            openings.push(id.to_owned());
            answered = false;
        } else if matches!(record, Record::Usage(..)) {
            answered = true;
        }
    }
    (answered && !openings.is_empty()).then_some(openings)
}

fn snapshot(parent: &History, child: &History, base: &Value) -> Option<String> {
    if base["thread_id"] != parent.meta["id"] {
        return None;
    }
    let end = base["end_ordinal_exclusive"].as_u64()?;
    let last = parent.records.iter().rev().find_map(|r| match r {
        Record::Usage(Some(n), info) if *n < end => Some(info),
        _ => None,
    })?;
    let first = child.records.iter().find_map(|r| match r {
        Record::Usage(_, info) => Some(info),
        _ => None,
    })?;
    if last != first {
        return None;
    }
    super::usage_id(first)
}

pub(super) fn check(parent: &SourceFile, child: &SourceFile) -> Option<CopiedHistory> {
    let c = History::read(child)?;
    if c.meta["forked_from_id"] != parent.source_session_id
        || c.meta["id"] != child.source_session_id
    {
        return None;
    }
    let p = History::read(parent)?;
    if p.meta["id"] != parent.source_session_id {
        return None;
    }
    let mut copy = CopiedHistory {
        child: child.source_session_id.clone(),
        rewritten_times: true,
        ..Default::default()
    };
    if let Some(base) = c.meta.get("history_base").filter(|b| !b.is_null()) {
        copy.repeated_usage = Some(snapshot(&p, &c, base)?);
    } else {
        copy.openings = shared(&p.records, &c.records)?;
    }
    Some(copy)
}
