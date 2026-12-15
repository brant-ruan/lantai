//! Translation of DeepSeek Harness session records into IR events.
//!
//! The first line is a `session` header; every other line is `{"type","seq","time","data"}`.
//! Only human input, assistant messages (text and usage), tool calls and results, and titles
//! carry anything for a journal; everything else is skipped by type without deserializing it.
//! `turn/start` … `turn/end` bound one execution: later human inputs in it are follow-ups.

use aj_adapter::json::{line_count, str_of};
use aj_adapter::limits::{MAX_OUTPUT_SUMMARY_CHARS, MAX_PROMPT_CHARS, MAX_TARGET_CHARS};
use aj_adapter::text::{
    is_host_context_title, strip_host_context_prefix, truncate_middle, truncate_tail,
};
use aj_adapter::{peek_type, ParseOutput};
use aj_ir::{DiffStat, IrEvent, ToolKind, Usage};
use chrono::{DateTime, Utc};
use serde::Deserialize;
use serde_json::Value;
use std::collections::HashSet;

/// The only session format this adapter understands.
const FORMAT_VERSION: u64 = 4;

const HEADER: &str = "session";
const END_SEED: &str = "session/end-seed";
const TURN_START: &str = "turn/start";
const TURN_END: &str = "turn/end";

/// Record types that carry nothing for a journal (2026-11, format v4).
const KNOWN_SKIPPED_RECORDS: [&str; 20] = [
    "step/start",
    "step/end",
    "job/registered",
    "job/settled",
    "request/header",
    "request/context",
    "system/message",
    "web/deepseek-search-llm-request",
    "session-log-deepseek/delivery-accepted",
    "session/title-llm-request",
    "sandbox/mode",
    "approval/policy",
    "permission/preset",
    "model/selection",
    "workspace/changes",
    "deliverables/presented",
    "subagent/catalog",
    "subagent/descriptor",
    "team/mode",
    // Queues a human message that is then recorded again as `user/message` with the same ID.
    "agent/inbox/spliced",
];

/// `user/message` source kind of human input; the others are context the harness injects.
const HUMAN_SOURCE: &str = "user";

/// `session/title` sources, lowest priority first.
const TITLE_SOURCES: [&str; 3] = ["fallback", "provider", "user"];

#[derive(Default)]
pub(crate) struct Parser {
    header_seen: bool,
    /// Subagent session, or a format this adapter does not understand: nothing is emitted.
    excluded: bool,
    /// While set, records are history copied from the parent session of a fork.
    inheriting: bool,
    created_at: i64,
    /// Priority of the title emitted so far.
    title_rank: Option<usize>,
    /// The execution in progress (`turn/start` seen, no `turn/end` yet): whether a human
    /// input has already opened a turn in it.
    interval: Option<bool>,
    /// Human message IDs already emitted.
    inputs: HashSet<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Header {
    version: Option<u64>,
    created_at: Option<i64>,
    cwd: Option<String>,
    #[serde(default)]
    is_seeded: bool,
    #[serde(default)]
    delegation_depth: u64,
    parent_session: Option<String>,
    origin: Option<String>,
}

#[derive(Deserialize)]
struct Record {
    #[serde(rename = "type")]
    ty: String,
    seq: Option<u64>,
    time: Option<i64>,
    #[serde(default)]
    data: Value,
}

impl Parser {
    pub(crate) fn line(&mut self, line: &[u8], out: &mut ParseOutput) {
        if self.excluded {
            out.skipped_lines += 1;
            return;
        }
        let ty = peek_type(line);
        if !self.header_seen {
            self.header(line, ty, out);
            return;
        }
        match ty {
            Some(t) if KNOWN_SKIPPED_RECORDS.contains(&t) => {
                out.skipped_lines += 1;
                return;
            }
            Some(t) if !is_handled(t) => {
                out.events.push(IrEvent::Unknown {
                    raw_type: t.to_string(),
                });
                return;
            }
            // A handled type, or an unexpected layout: parse the whole line.
            _ => {}
        }

        let rec: Record = match serde_json::from_slice(line) {
            Ok(r) => r,
            Err(e) => {
                out.error_count += 1;
                out.last_error = Some(e.to_string());
                return;
            }
        };
        if self.inheriting {
            if rec.ty == END_SEED
                && rec.data.get("inherited").and_then(Value::as_bool) == Some(true)
            {
                self.inheriting = false;
                out.skipped_lines += 1;
                return;
            }
            // Copied records predate the fork; the marker may be missing from older files.
            if rec.time.is_some_and(|t| t < self.created_at) {
                out.skipped_lines += 1;
                return;
            }
            self.inheriting = false;
        }
        match rec.ty.as_str() {
            // A new start resets the interval even if its number repeats; one without a number
            // is not trusted. Any end closes the interval, matching or not.
            TURN_START => {
                out.skipped_lines += 1;
                self.interval = rec.data.get("turn").and_then(Value::as_u64).map(|_| false);
                return;
            }
            TURN_END => {
                out.skipped_lines += 1;
                self.interval = None;
                return;
            }
            _ => {}
        }
        let Some(timestamp) = rec.time.and_then(DateTime::<Utc>::from_timestamp_millis) else {
            out.error_count += 1;
            out.last_error = Some(format!("{} record without a valid time", rec.ty));
            return;
        };
        let d = &rec.data;
        match rec.ty.as_str() {
            "user/message" => self.user_message(d, timestamp, out),
            "assistant/message" => assistant_message(d, rec.seq, timestamp, out),
            "tool/call" => tool_call(d, timestamp, out),
            "tool/result" => tool_result(d, out),
            "session/title" => self.title(d, out),
            END_SEED => out.skipped_lines += 1,
            other if KNOWN_SKIPPED_RECORDS.contains(&other) => out.skipped_lines += 1,
            other => out.events.push(IrEvent::Unknown {
                raw_type: other.to_string(),
            }),
        }
    }

    fn header(&mut self, line: &[u8], ty: Option<&str>, out: &mut ParseOutput) {
        self.header_seen = true;
        let header = match ty {
            Some(HEADER) => serde_json::from_slice::<Header>(line).map_err(|e| e.to_string()),
            _ => Err("first line is not a session header".to_string()),
        };
        let header = match header {
            Ok(h) => h,
            Err(e) => {
                self.excluded = true;
                out.error_count += 1;
                out.last_error = Some(e);
                return;
            }
        };
        if header.version != Some(FORMAT_VERSION) {
            self.excluded = true;
            out.error_count += 1;
            out.last_error = Some(format!(
                "unsupported session format version {:?}",
                header.version
            ));
            return;
        }
        // Subagents are represented by the `subagent` call in the parent session.
        if header.origin.as_deref() == Some("subagent") || header.delegation_depth > 0 {
            self.excluded = true;
            out.skipped_lines += 1;
            return;
        }
        self.inheriting = header.is_seeded;
        self.created_at = header.created_at.unwrap_or(i64::MIN);
        out.events.push(IrEvent::SessionMeta {
            cwd: header.cwd,
            git_branch: None,
            agent_version: None,
            parent_session_id: header.parent_session,
        });
    }

    /// The first human input of an interval opens a turn; later ones in it are follow-ups.
    /// Input outside an interval opens a turn.
    fn user_message(&mut self, d: &Value, timestamp: DateTime<Utc>, out: &mut ParseOutput) {
        if d.pointer("/source/kind").and_then(Value::as_str) != Some(HUMAN_SOURCE) {
            out.skipped_lines += 1;
            return;
        }
        let (text, images) = content_text(d.get("content"));
        let mut prompt = truncate_middle(strip_host_context_prefix(&text), MAX_PROMPT_CHARS);
        if images > 0 {
            if !prompt.is_empty() {
                prompt.push('\n');
            }
            prompt.push_str(&format!("[image x{images}]"));
        }
        let Some(id) = str_of(d, "id").filter(|_| !prompt.is_empty()) else {
            out.skipped_lines += 1;
            return;
        };
        if !self.inputs.insert(id.to_string()) {
            out.skipped_lines += 1;
            return;
        }
        let source_event_id = id.to_string();
        match self.interval.as_mut() {
            Some(true) => {
                out.events.push(IrEvent::UserMessage {
                    source_event_id,
                    timestamp,
                    text: prompt,
                });
                return;
            }
            Some(opened) => *opened = true,
            None => {}
        }
        out.events.push(IrEvent::TurnStart {
            source_event_id,
            timestamp,
            user_prompt: prompt,
        });
    }

    fn title(&mut self, d: &Value, out: &mut ParseOutput) {
        let source = d.pointer("/source/kind").and_then(Value::as_str);
        let rank = TITLE_SOURCES
            .iter()
            .position(|s| Some(*s) == source)
            .unwrap_or(0);
        let title = str_of(d, "title").map(str::trim).unwrap_or_default();
        let placeholder_fallback = source == Some("fallback") && is_host_context_title(title);
        if title.is_empty() || placeholder_fallback || self.title_rank.is_some_and(|r| r > rank) {
            out.skipped_lines += 1;
            return;
        }
        self.title_rank = Some(rank);
        out.events.push(IrEvent::SessionTitle {
            title: title.to_string(),
        });
    }
}

fn is_handled(ty: &str) -> bool {
    matches!(
        ty,
        "user/message"
            | "assistant/message"
            | "tool/call"
            | "tool/result"
            | "session/title"
            | END_SEED
            | TURN_START
            | TURN_END
    )
}

/// Text blocks of a content array joined by blank lines, and the number of image blocks.
fn content_text(content: Option<&Value>) -> (String, usize) {
    let mut texts = Vec::new();
    let mut images = 0;
    for block in content.and_then(Value::as_array).into_iter().flatten() {
        match str_of(block, "type") {
            Some("text") => {
                if let Some(t) = str_of(block, "text")
                    .map(str::trim)
                    .filter(|t| !t.is_empty())
                {
                    texts.push(t);
                }
            }
            Some("image") => images += 1,
            _ => {}
        }
    }
    (texts.join("\n\n"), images)
}

fn assistant_message(d: &Value, seq: Option<u64>, timestamp: DateTime<Utc>, out: &mut ParseOutput) {
    let message = d.get("message");
    let model = message
        .and_then(|m| m.pointer("/source/model"))
        .and_then(Value::as_str)
        .map(str::to_string);
    let (text, _) = content_text(message.and_then(|m| m.get("content")));
    let id = message.and_then(|m| str_of(m, "id"));
    match (id, text.is_empty()) {
        (Some(id), false) => out.events.push(IrEvent::AgentMessage {
            source_event_id: id.to_string(),
            timestamp,
            text,
        }),
        (None, false) => {
            out.error_count += 1;
            out.last_error = Some("assistant message without an id".into());
        }
        _ => {}
    }

    // Four non-overlapping counts: `inputTokens` excludes cache reads and writes.
    let Some(u) = d.get("usage") else { return };
    let num = |key: &str| u.get(key).and_then(Value::as_u64).unwrap_or(0);
    let usage = Usage {
        input_tokens: num("inputTokens"),
        output_tokens: num("outputTokens"),
        cache_read_tokens: num("cacheReadTokens"),
        cache_write_tokens: num("cacheWriteTokens"),
    };
    let Some(seq) = seq.filter(|_| !usage.is_zero()) else {
        return;
    };
    out.events.push(IrEvent::TokenUsage {
        source_event_id: format!("usage:{seq}"),
        timestamp,
        model,
        usage,
    });
}

fn tool_call(d: &Value, timestamp: DateTime<Utc>, out: &mut ParseOutput) {
    let (Some(id), Some(name)) = (str_of(d, "callId"), str_of(d, "name")) else {
        out.error_count += 1;
        out.last_error = Some("tool call without an id or name".into());
        return;
    };
    // Arguments are a JSON object encoded as a string.
    let args: Value = str_of(d, "arguments")
        .and_then(|a| serde_json::from_str(a).ok())
        .unwrap_or(Value::Null);
    let s = |key: &str| str_of(&args, key).map(str::to_string);
    let lines = |key: &str| str_of(&args, key).map(line_count);

    let (kind, target, summary, diff_stat) = match name {
        "bash" => (ToolKind::BashCmd, s("command"), s("description"), None),
        "read" | "read_image" => (ToolKind::FileRead, s("file_path"), None, None),
        "write" => (
            ToolKind::FileWrite,
            s("file_path"),
            None,
            lines("content").map(|added| DiffStat { added, removed: 0 }),
        ),
        "edit" => {
            let diff = match (lines("old_string"), lines("new_string")) {
                (Some(removed), Some(added)) => Some(DiffStat { added, removed }),
                _ => None,
            };
            (ToolKind::FileEdit, s("file_path"), None, diff)
        }
        "web_search" => {
            let queries = args.get("queries").and_then(Value::as_array).map(|q| {
                q.iter()
                    .filter_map(Value::as_str)
                    .collect::<Vec<_>>()
                    .join("; ")
            });
            (ToolKind::WebSearch, queries, None, None)
        }
        "web_fetch" => (ToolKind::WebFetch, s("url"), None, None),
        "subagent" => (ToolKind::Subagent, s("name"), s("description"), None),
        "grep" => (ToolKind::Other, s("pattern"), None, None),
        "skill" => (ToolKind::Other, s("name"), None, None),
        _ => (ToolKind::Other, None, None, None),
    };
    out.events.push(IrEvent::ToolAction {
        source_event_id: id.to_string(),
        timestamp,
        kind,
        tool_name: name.to_string(),
        target: target
            .filter(|t| !t.is_empty())
            .map(|t| truncate_middle(&t, MAX_TARGET_CHARS)),
        summary,
        diff_stat,
    });
}

fn tool_result(d: &Value, out: &mut ParseOutput) {
    let Some(message) = d.get("message") else {
        out.skipped_lines += 1;
        return;
    };
    let Some(id) = str_of(message, "toolCallId") else {
        out.error_count += 1;
        out.last_error = Some("tool result without a call id".into());
        return;
    };
    let is_error =
        message.get("isError").and_then(Value::as_bool) == Some(true) || d.get("error").is_some();
    let (text, _) = content_text(message.get("content"));
    let output_summary = (!text.is_empty()).then(|| truncate_tail(&text, MAX_OUTPUT_SUMMARY_CHARS));
    out.events.push(IrEvent::ToolOutcome {
        tool_source_id: id.to_string(),
        is_error,
        diff_stat: None,
        output_summary,
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn user_message_strips_orca_carryover_formats() {
        let mut parser = Parser::default();
        let mut out = ParseOutput::default();
        parser.line(br#"{"type":"session","version":4}"#, &mut out);

        let carried = concat!(
            "[Conversation context carried over from an earlier agent in this chat.]\n\n",
            "[user] earlier request\n\n",
            "[End of prior conversation context. Respond to the user\u{2019}s message below.]\n",
            "configure the provider"
        );
        let line1 = serde_json::json!({
            "type": "user/message",
            "seq": 1,
            "time": 1797313200000i64,
            "data": {
                "id": "u1",
                "source": { "kind": "user" },
                "content": [{ "type": "text", "text": carried }]
            }
        });
        parser.line(line1.to_string().as_bytes(), &mut out);

        let saved = concat!(
            "The saved chat history below provides context for the new user message that follows it.\n",
            "The prior provider session is read-only context; do not resume or modify it.\n",
            "---\n",
            "[system] Switched from Antigravity Chat to DeepSeek Harness Chat\n",
            "Use the current user message for instructions.\n\n",
            "check token counts"
        );
        let line2 = serde_json::json!({
            "type": "user/message",
            "seq": 2,
            "time": 1797313260000i64,
            "data": {
                "id": "u2",
                "source": { "kind": "user" },
                "content": [{ "type": "text", "text": saved }]
            }
        });
        parser.line(line2.to_string().as_bytes(), &mut out);

        let prompts: Vec<&str> = out
            .events
            .iter()
            .filter_map(|e| match e {
                IrEvent::TurnStart { user_prompt, .. } => Some(user_prompt.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(
            prompts,
            vec!["configure the provider", "check token counts"]
        );
    }

    #[test]
    fn fallback_titles_truncated_from_host_context_are_skipped() {
        let mut parser = Parser::default();
        let mut out = ParseOutput::default();
        parser.line(br#"{"type":"session","version":4}"#, &mut out);

        let lines = [
            serde_json::json!({
                "type": "session/title",
                "seq": 1,
                "time": 1797313200000i64,
                "data": { "title": "The saved chat history below", "source": { "kind": "fallback" } }
            }),
            serde_json::json!({
                "type": "session/title",
                "seq": 2,
                "time": 1797313201000i64,
                "data": { "title": "[Conversation context carried over from", "source": { "kind": "fallback" } }
            }),
            serde_json::json!({
                "type": "session/title",
                "seq": 3,
                "time": 1797313202000i64,
                "data": { "title": "Fix scan discovery", "source": { "kind": "fallback" } }
            }),
            serde_json::json!({
                "type": "session/title",
                "seq": 4,
                "time": 1797313203000i64,
                "data": { "title": "Orca Antigravity discovery", "source": { "kind": "provider" } }
            }),
        ];
        for line in lines {
            parser.line(line.to_string().as_bytes(), &mut out);
        }

        let titles: Vec<&str> = out
            .events
            .iter()
            .filter_map(|e| match e {
                IrEvent::SessionTitle { title } => Some(title.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(
            titles,
            vec!["Fix scan discovery", "Orca Antigravity discovery"]
        );
        assert_eq!(out.skipped_lines, 2);
    }
}
