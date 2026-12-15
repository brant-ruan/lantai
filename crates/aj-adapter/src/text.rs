//! Text helpers shared by adapters: tag stripping and truncation that keep char boundaries.

/// Remove every `<tag>…</tag>` block.
pub fn strip_tag_blocks(text: &str, tag: &str) -> String {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find(&open) {
        out.push_str(&rest[..start]);
        match rest[start..].find(&close) {
            Some(end) => rest = &rest[start + end + close.len()..],
            None => {
                rest = "";
                break;
            }
        }
    }
    out.push_str(rest);
    out
}

/// Remove the `<tag>` and `</tag>` markers but keep what is between them.
pub fn unwrap_tag(text: &str, tag: &str) -> String {
    text.replace(&format!("<{tag}>"), "")
        .replace(&format!("</{tag}>"), "")
}

pub fn tag_content(text: &str, tag: &str) -> Option<String> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let start = text.find(&open)? + open.len();
    let end = text[start..].find(&close)? + start;
    Some(text[start..end].to_string())
}

const SAVED_HISTORY_HEAD: &str =
    "The saved chat history below provides context for the new user message that follows it.";
const CARRIED_OVER_HEAD: &str = "[Conversation context carried over from ";

/// Strip a leading multi-agent host context-carryover preamble (such as Orca's saved chat
/// history or agent-switch context wrapper), returning only the current user message after the
/// last matching footer line. Returns `text` unchanged when no known wrapper is complete.
pub fn strip_host_context_prefix(text: &str) -> &str {
    const SAVED_HISTORY_FOOT: &str = "Use the current user message for instructions.";
    const CARRIED_OVER_FOOTS: [&str; 2] = [
        "[End of prior conversation context. Respond to the user\u{2019}s message below.]",
        "[End of prior conversation context. Respond to the user's message below.]",
    ];

    let trimmed = text.trim_start();
    let footers: &[&str] = if trimmed.starts_with(SAVED_HISTORY_HEAD) {
        &[SAVED_HISTORY_FOOT]
    } else if trimmed.starts_with(CARRIED_OVER_HEAD) {
        &CARRIED_OVER_FOOTS
    } else {
        return text;
    };

    let mut offset = 0usize;
    let mut after_last_footer: Option<&str> = None;
    for segment in trimmed.split_inclusive('\n') {
        offset += segment.len();
        let line = segment.trim();
        if footers.contains(&line) {
            after_last_footer = Some(&trimmed[offset..]);
        }
    }

    match after_last_footer {
        Some(rest) => rest.trim(),
        None => text,
    }
}

/// True when an auto-generated title (such as DeepSeek Harness's `fallback` title) is a
/// truncated prefix of a known multi-agent host context-carryover header.
pub fn is_host_context_title(title: &str) -> bool {
    const MIN_PREFIX_LEN: usize = 20;
    let trimmed = title
        .trim()
        .trim_end_matches("...")
        .trim_end_matches('…')
        .trim();
    if trimmed.len() < MIN_PREFIX_LEN {
        return false;
    }
    [SAVED_HISTORY_HEAD, CARRIED_OVER_HEAD]
        .iter()
        .any(|head| head.starts_with(trimmed) || trimmed.starts_with(head))
}

/// When too long, keep the head and tail and omit the middle.
pub fn truncate_middle(text: &str, max_chars: usize) -> String {
    let count = text.chars().count();
    if count <= max_chars {
        return text.to_string();
    }
    let head: String = text.chars().take(max_chars * 2 / 3).collect();
    let tail: String = text.chars().skip(count - max_chars / 3).collect();
    format!("{head}\n…[{} chars omitted]…\n{tail}", count - max_chars)
}

/// When too long, keep only the tail (the conclusion of command output is usually at the end).
pub fn truncate_tail(text: &str, max_chars: usize) -> String {
    let count = text.chars().count();
    if count <= max_chars {
        return text.to_string();
    }
    let tail: String = text.chars().skip(count - max_chars).collect();
    format!("…{tail}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn truncation_keeps_char_boundaries() {
        let s = "\u{4e2d}".repeat(100);
        let t = truncate_middle(&s, 30);
        assert!(t.contains("[70 chars omitted]"));
        assert!(truncate_tail(&s, 10).chars().count() == 11);
    }

    #[test]
    fn strips_blocks_and_reads_tags() {
        assert_eq!(strip_tag_blocks("a<x>1</x>b<x>2", "x"), "ab");
        assert_eq!(tag_content("<n>/r</n>", "n").as_deref(), Some("/r"));
        assert_eq!(tag_content("<n>/r", "n"), None);
        assert_eq!(unwrap_tag("<q>yes</q> ok", "q"), "yes ok");
    }

    #[test]
    fn strips_host_context_carryover_prefixes() {
        assert_eq!(strip_host_context_prefix("fix the bug"), "fix the bug");

        let saved_history = concat!(
            "\n  The saved chat history below provides context for the new user message that follows it.\r\n",
            "The prior provider session is read-only context; do not resume or modify it.\r\n",
            "...\r\n",
            "Use the current user message for instructions.\r\n\r\n",
            "  implement host discovery  \r\n"
        );
        assert_eq!(
            strip_host_context_prefix(saved_history),
            "implement host discovery"
        );

        let carried_curly = concat!(
            "[Conversation context carried over from an earlier agent in this chat.]\n",
            "[user] earlier question\n",
            "[End of prior conversation context. Respond to the user\u{2019}s message below.]\n\n",
            "continue with step 2"
        );
        assert_eq!(
            strip_host_context_prefix(carried_curly),
            "continue with step 2"
        );

        let carried_ascii = concat!(
            "[Conversation context carried over from Claude]\n",
            "history\n",
            "[End of prior conversation context. Respond to the user's message below.]\n",
            "actual prompt"
        );
        assert_eq!(strip_host_context_prefix(carried_ascii), "actual prompt");

        let nested = concat!(
            "The saved chat history below provides context for the new user message that follows it.\n",
            "Use the current user message for instructions.\n",
            "old turn copied inside excerpt\n",
            "Use the current user message for instructions.\n\n",
            "newest user prompt"
        );
        assert_eq!(strip_host_context_prefix(nested), "newest user prompt");

        let truncated = "The saved chat history below provides context for the new user message that follows it.\npartial excerpt without footer";
        assert_eq!(strip_host_context_prefix(truncated), truncated);

        let empty_after_footer = concat!(
            "[Conversation context carried over from an earlier agent]\n",
            "[End of prior conversation context. Respond to the user\u{2019}s message below.]\n   "
        );
        assert_eq!(strip_host_context_prefix(empty_after_footer), "");
    }

    #[test]
    fn recognizes_truncated_host_context_titles() {
        assert!(is_host_context_title("The saved chat history below"));
        assert!(is_host_context_title("The saved chat history below…"));
        assert!(is_host_context_title("The saved chat history below..."));
        assert!(is_host_context_title(
            "[Conversation context carried over from"
        ));
        assert!(is_host_context_title(
            "[Conversation context carried over from an earlier agent"
        ));

        assert!(!is_host_context_title("Fix the login bug"));
        assert!(!is_host_context_title("The saved chat"));
    }
}
