//! Adapter interface and shared helpers.
//!
//! Each agent implements one [`SourceAdapter`], which discovers source files and translates raw records into IR events.
//! Adapters are stateless; cursors are persisted by the caller (the core layer).

pub mod json;
pub mod text;

/// Limits every adapter applies when writing IR, in characters.
pub mod limits {
    /// User input longer than this is truncated (large pasted content has no value for a journal).
    pub const MAX_PROMPT_CHARS: usize = 20_000;
    /// A tool action's target (a path, a command, a URL).
    pub const MAX_TARGET_CHARS: usize = 2_000;
    /// A one-line summary of a tool's output.
    pub const MAX_OUTPUT_SUMMARY_CHARS: usize = 300;
}

use std::fs::File;
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use aj_ir::{AgentId, IrEvent};
use anyhow::{Context, Result};

/// Session folders the user configured for one agent. The shells read them from the
/// configuration; `aj-sources` turns them into the folders an adapter reads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderSettings {
    /// Extra session folders, absolute or starting with `~/`.
    pub roots: Vec<PathBuf>,
    /// Whether the agent's default folders are read as well.
    pub include_default: bool,
}

impl Default for FolderSettings {
    fn default() -> Self {
        Self {
            roots: Vec::new(),
            include_default: true,
        }
    }
}

/// A source file, corresponding to one session.
#[derive(Debug, Clone)]
pub struct SourceFile {
    pub path: PathBuf,
    /// Session ID from the source. Cursors are keyed by `(agent, source_session_id)`; the path is just an attribute.
    pub source_session_id: String,
    pub size: u64,
    /// Modification time (Unix seconds).
    pub mtime: i64,
    /// Content version given by sources that keep many sessions in one database file, where
    /// size, mtime and the file head say nothing about a single session. When set, the core layer
    /// compares only this value and reparses the whole session from offset 0 whenever it changes.
    /// File-based adapters leave it `None`.
    pub revision: Option<String>,
}

#[derive(Debug, Default)]
pub struct ParseOutput {
    pub events: Vec<IrEvent>,
    /// New byte offset: advanced only to the end of the last complete line.
    pub new_offset: u64,
    /// Number of lines that failed to parse.
    pub error_count: u64,
    /// Description of the most recent parse error.
    pub last_error: Option<String>,
    /// Number of lines skipped by the allowlist.
    pub skipped_lines: u64,
}

/// For formats with no explicit fork direction, decline ties and missing birth times.
pub fn older_first<'a>(
    a: &'a SourceFile,
    b: &'a SourceFile,
) -> Option<(&'a SourceFile, &'a SourceFile)> {
    let birth = |file: &SourceFile| file.path.metadata().ok()?.created().ok();
    match birth(a)?.cmp(&birth(b)?) {
        std::cmp::Ordering::Less => Some((a, b)),
        std::cmp::Ordering::Greater => Some((b, a)),
        std::cmp::Ordering::Equal => None,
    }
}

/// Verify candidate files, returning which one is the child and its copied turn openings.
#[derive(Default, Debug)]
pub struct CopiedHistory {
    pub child: String,
    pub openings: Vec<String>,
    pub repeated_usage: Option<String>,
    pub rewritten_times: bool,
}

type VerifyHistory = fn(&SourceFile, &SourceFile) -> Option<CopiedHistory>;

pub enum HistoryCheck {
    MatchingOpening(VerifyHistory),
    /// Arguments are the declared parent followed by the child.
    DeclaredParent(VerifyHistory),
}

pub trait SourceAdapter {
    /// Only adapters that recognize forked transcripts need candidate matching.
    fn history_check(&self) -> Option<HistoryCheck> {
        None
    }

    fn agent(&self) -> AgentId;

    /// Discover all source files.
    fn discover(&self) -> Result<Vec<SourceFile>>;

    /// Parse from `from_offset` to the end of the file. Must be fault tolerant: a bad line is counted, never fatal.
    fn parse(&self, file: &SourceFile, from_offset: u64) -> Result<ParseOutput>;

    /// Nonzero for sources that replay a previously scanned prefix to recover follow-ups.
    fn followup_revision(&self) -> u32 {
        0
    }

    fn parse_prefix(&self, _file: &SourceFile, _end: u64) -> Result<ParseOutput> {
        anyhow::bail!("source does not support prefix replay")
    }

    /// Normalize a working directory to the project directory it belongs to (e.g. map an agent-created worktree back to its main repository).
    fn normalize_cwd(&self, cwd: &str) -> String {
        cwd.to_string()
    }

    /// Check which versions of the agent wrote the local data and whether this adapter can read
    /// them, so the settings page does not claim support for a format it has never seen.
    /// Adapters that do not check return [`Compatibility::Unchecked`].
    fn probe(&self) -> Result<SourceProbe> {
        Ok(SourceProbe::default())
    }
}

/// How well an adapter can read the data found on this machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Compatibility {
    /// The adapter does not inspect versions.
    #[default]
    Unchecked,
    /// Every session found is in a format the adapter reads.
    Supported,
    /// Some sessions are in a format the adapter does not read yet.
    Partial,
    /// The local data is in a format the adapter does not read at all.
    Unsupported,
}

#[derive(Debug, Clone, Default)]
pub struct SourceProbe {
    pub compatibility: Compatibility,
    /// Agent versions seen in the local data, oldest first where the source tells.
    pub versions: Vec<String>,
    /// Why the data is not (fully) read, for `Partial` and `Unsupported`, or why probing failed.
    pub reason: Option<CompatReason>,
}

/// Structured so the shells can word it in the interface language.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CompatReason {
    /// The data is in a newer storage format the adapter does not read yet (e.g. OpenCode 2.x).
    NewerFormat,
    /// Some sessions are only in the newer storage format.
    SessionsInNewerFormat(u64),
    /// Sessions were written by versions the adapter was not verified against.
    UntestedVersions(Vec<String>),
    /// The data does not have the expected structure.
    UnrecognizedLayout,
    /// Probing itself failed.
    ProbeFailed(String),
}

/// Fingerprint of the first bytes of a file, used to detect that the file was rewritten.
/// Compare the original head even when a short file has since grown.
pub fn prefix_hash(path: &Path, size: u64) -> Result<String> {
    let mut buf = [0u8; 512];
    let mut f = File::open(path).with_context(|| format!("failed to open {}", path.display()))?;
    let n = f.read(&mut buf[..size.min(512) as usize])?;
    // FNV-1a: only needs to be stable and dependency-free, not collision resistant.
    let mut h: u64 = 0xcbf29ce484222325;
    for b in &buf[..n] {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    Ok(format!("{h:016x}:{n}"))
}

/// Read lines starting at `from_offset`, calling `on_line` for every **complete** line.
///
/// A trailing partial line without a newline is not processed. The return value is the offset
/// just past the last complete line, so a file still being written resumes at the partial line next time.
pub fn read_complete_lines(
    path: &Path,
    from_offset: u64,
    on_line: impl FnMut(&[u8]),
) -> Result<u64> {
    read_line_range(path, from_offset, u64::MAX, on_line)
}

/// Read complete lines in a half-open byte range, stopping before any newly appended tail.
pub fn read_line_range(
    path: &Path,
    from_offset: u64,
    end: u64,
    mut on_line: impl FnMut(&[u8]),
) -> Result<u64> {
    let mut f = File::open(path).with_context(|| format!("failed to open {}", path.display()))?;
    f.seek(SeekFrom::Start(from_offset))?;
    let mut reader = BufReader::with_capacity(1 << 20, f.take(end.saturating_sub(from_offset)));
    let mut offset = from_offset;
    let mut line = Vec::new();
    loop {
        line.clear();
        let n = reader.read_until(b'\n', &mut line)?;
        if n == 0 || line.last() != Some(&b'\n') {
            break;
        }
        offset += n as u64;
        let trimmed = line.strip_suffix(b"\n").unwrap_or(&line);
        let trimmed = trimmed.strip_suffix(b"\r").unwrap_or(trimmed);
        if !trimmed.is_empty() {
            on_line(trimmed);
        }
    }
    Ok(offset)
}

/// Read every line of a zstd-compressed file, which may hold several concatenated frames.
///
/// A compressed stream cannot be resumed at a byte offset, so the whole file is read each time.
/// A file still being written can end inside a frame: decoding stops quietly there, the partial
/// line is dropped, and the return value is `true`. A complete stream returns `false`, and its last
/// line is processed even without a trailing newline.
pub fn read_zstd_lines(path: &Path, mut on_line: impl FnMut(&[u8])) -> Result<bool> {
    let f = File::open(path).with_context(|| format!("failed to open {}", path.display()))?;
    let decoder = zstd::stream::read::Decoder::new(f)
        .with_context(|| format!("failed to decompress {}", path.display()))?;
    let mut reader = BufReader::with_capacity(1 << 20, decoder);
    let mut line = Vec::new();
    loop {
        line.clear();
        match reader.read_until(b'\n', &mut line) {
            Ok(0) => return Ok(false),
            Ok(_) => {
                let trimmed = line.trim_ascii_end();
                if !trimmed.is_empty() {
                    on_line(trimmed);
                }
            }
            Err(_) => return Ok(true),
        }
    }
}

/// Extract the top-level `"type"` field without deserializing the line, for allowlist pre-filtering.
///
/// Only a leading `{"type":"..."` is trusted, so multi-megabyte objects are never scanned.
/// Returns `None` otherwise, in which case the caller should fall back to a full parse.
pub fn peek_type(line: &[u8]) -> Option<&str> {
    const WINDOW: usize = 4096;
    let find = |hay: &[u8]| -> Option<(usize, usize)> {
        let needle = b"\"type\":\"";
        let pos = hay.windows(needle.len()).position(|w| w == needle)?;
        let start = pos + needle.len();
        let len = hay[start..].iter().position(|b| *b == b'"')?;
        Some((start, start + len))
    };
    let head = &line[..line.len().min(WINDOW)];
    // A leading {"type":"..." is always a top-level field.
    if head.starts_with(b"{\"type\":\"") {
        let (s, e) = find(head)?;
        return std::str::from_utf8(&head[s..e]).ok();
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn partial_last_line_is_left_for_next_time() {
        let dir = std::env::temp_dir().join(format!("aj-adapter-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("a.jsonl");
        let mut f = File::create(&p).unwrap();
        f.write_all(b"{\"a\":1}\n{\"b\":2}\n{\"c\":").unwrap();
        drop(f);

        let mut seen = vec![];
        let off = read_complete_lines(&p, 0, |l| seen.push(l.to_vec())).unwrap();
        assert_eq!(seen.len(), 2);
        assert_eq!(off, 16);

        let mut f = std::fs::OpenOptions::new().append(true).open(&p).unwrap();
        f.write_all(b"3}\n").unwrap();
        drop(f);
        let mut seen = vec![];
        let off2 = read_complete_lines(&p, off, |l| seen.push(l.to_vec())).unwrap();
        assert_eq!(seen, vec![b"{\"c\":3}".to_vec()]);
        assert_eq!(off2, 24);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn zstd_lines_span_frames_and_stop_at_a_partial_frame() {
        let dir = std::env::temp_dir().join(format!("aj-adapter-zstd-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("a.jsonl.zstd");
        let mut bytes = zstd::encode_all(&b"{\"a\":1}\n"[..], 3).unwrap();
        bytes.extend(zstd::encode_all(&b"{\"b\":2}\n{\"c\":3}"[..], 3).unwrap());
        std::fs::write(&p, &bytes).unwrap();

        let mut seen = vec![];
        let truncated = read_zstd_lines(&p, |l| seen.push(l.to_vec())).unwrap();
        assert!(!truncated);
        assert_eq!(seen.len(), 3, "the last line counts without a newline");

        // A third frame that is still being written: its partial line is dropped.
        let third = zstd::encode_all(&b"{\"d\":4}\n{\"e\":"[..], 3).unwrap();
        bytes.extend(&third[..third.len() - 4]);
        std::fs::write(&p, &bytes).unwrap();
        let mut seen = vec![];
        let truncated = read_zstd_lines(&p, |l| seen.push(l.to_vec())).unwrap();
        assert!(truncated);
        assert!(seen.len() >= 3 && seen.iter().all(|l| l.ends_with(b"}")));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn peek_type_only_trusts_leading_field() {
        assert_eq!(
            peek_type(br#"{"type":"api-request","x":1}"#),
            Some("api-request")
        );
        assert_eq!(peek_type(br#"{"parentUuid":null,"type":"user"}"#), None);
    }
}
