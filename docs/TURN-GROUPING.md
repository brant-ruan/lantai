# Native turn grouping for Codex and DeepSeek Harness

Two parts. Grouping new inputs by native boundaries is implemented. Merging turns stored
before it is a deferred proposal that needs owner approval of a schema change.

## Implemented: new inputs follow native boundaries

- The adapters emit IR 1.0.0 `TurnStart` and `UserMessage` by native execution boundaries
  ([ADAPTERS.md](ADAPTERS.md#codex-cli), [DeepSeek Harness](ADAPTERS.md#deepseek-harness)).
  No new event, field, IR version or schema version. Event sequences change: consumers that
  count human inputs count both events.
- Stored openings win ([SPEC.md](SPEC.md#turns)). A `UserMessage` whose source ID is already
  a stored turn opening continues that turn, and items after it follow as before. Stored turns
  are never split or merged, so T numbers, slices, citations and manual choices stay.
- Plain Codex JSONL resumes by replaying the scanned prefix inside the adapter, which
  restores the open run without a stored checkpoint. Compressed files are always read whole.
- A fresh database or `aj export` groups all inputs natively, so it can have fewer turns than
  an upgraded database for the same sources.

Adapter rules: apply existing session exclusions and human input filters first, so a skipped
input never claims the opening slot. Deduplicate by source event ID, never by text. A missing
key, an unmatched boundary or a boundary record without its key breaks continuity; the next
input opens a turn. Never infer a link from proximity, content or a question wrapper. An
execution without human input adds its output to the current turn.

Measured on local data (2026-12): Codex records `turn_id` on every lifecycle record and user
item; `thread_id` always equals the session. 223 native runs held more than one input (324
later inputs). A `task_started` before the previous run closed happened 413 times, almost
always in runs without input. Harness intervals always matched; 6 held more than one input.

## Deferred: merging stored turns

The rest of this document is the proposal for converting turns stored before native
grouping into follow-ups. It needs a schema change and is not approved.

### Decisions for review

1. Upgrade to a future schema with a backup. Merge verified historical turns in place.
   Retain all surviving T numbers and reserve retired numbers as aliases. Renumbering
   would allow an old citation to silently open an unrelated request. Keeping two
   permanent sets of physical turns would require every reader to choose between them.
2. Preserve existing day boundaries for historical groups spanning slices. This
   deliberate exception protects existing project assignments, ignore decisions and
   slice citations.

### Storage and references

- Add a grouping revision to `source_files`, independent of Claude's follow-up revision.
  Existing rows start pending. Keep the cursor, source IDs and all user data.
- Add `turn_aliases(session_id, retired_index, canonical_turn_id, followup_item_id)`.
  Primary key is the session and retired number. A unique item points directly at the
  converted user message. Enforce same-session ownership, target membership and
  disjoint live and retired indices on write. No chains. Allocate new indices above
  the maximum of both sets, including when the last old turn was merged.
- Record protected cross-slice openings by session and source event ID. Honor them on
  subsequent full replays, including compressed sources. These are local history
  decisions. Raw `aj export` and a fresh database use the native boundaries.
- Example with one slice S7 and two requests. T4 opens, T5 adds detail and T6 starts
  the next request. Keep T4 and T6. Resolve [#S7.T5] to T4 and focus the T5 message.
  New citations use T4. Fresh databases can assign dense numbers. Compare histories
  by opening IDs and event order, since T numbers are local to the database.
- One store resolver checks slice ownership, then resolves a live number or alias.
  Use it for report links, CLI lookups, copied links, and validation of existing edited
  sections. Reverse search includes all retired numbers for the target and deduplicates
  results. New model output must cite actual live turns in the permitted slices.
  Preserve Markdown, version IDs, manifests, notes, edits and final status verbatim.
- Count live rows for CLI, app, statistics and report inputs. Audit range arithmetic
  in `cmd_browse`, slice overlap inheritance, digest coverage, chunking and anchor
  membership. A range is a bound, never evidence that every number exists.

### Upgrade and scan

1. Use the existing database gate or `aj migrate`. Back up before the schema change.
   No source reads in DDL. Older builds cannot open the upgraded schema. Rolling back to the
   backup loses edits made after that backup.
2. On the next scan include pending enabled histories even outside the initial date
   range. Missing or disabled sources retain their data and remain pending. Keep the
   three-count sidebar. Provide aggregate diagnostics through existing scan logging.
3. Parse the complete source once for an initial conversion. Redact before persistence.
   Adapters produce normal IR and private resume state. Core builds a pure plan from
   ordered IDs, existing ownership and slice membership. Separate the matched prefix
   from genuinely new events, including a tail starting with a follow-up. Compare
   stored openings, items and usage with source order and identities. Allow only
   adjacent starts becoming follow-ups. Reject conflicting IDs, reordered or missing
   records, changed payloads, ambiguous membership or incomplete historical input.
   A normal incomplete final line waits for completion. For a conflict leave that
   session and its cursor intact and retry on source change or explicit retry.
4. If the old openings of a group span slices, retain each old opening for that group
   and record the protected boundaries. Other verified groups can still migrate.
   Validate that recalculated slice identities and manual choices survive. Abort the
   session transaction if any would be lost.
5. Recheck source fingerprint and cursor under the write lock. On a race discard the
   plan and re-read. In one transaction per session keep the first turn, convert
   each later opening into a user item, move its items and token usage before
   deleting the old turn (cascading foreign keys), and resequence in delivery order.
   Preserve item and usage IDs. Write aliases, ingest the new tail once, recompute
   times, activity and slices, and commit revision and cursor together.
   Never count migrated rows as new turns. No automatic generation or model calls.
6. Invalidate affected digests and chunks in every language, including incremental
   coverage. Recompute project brief keys and report staleness through existing input
   hashes. Refresh higher levels only when their inputs change. Unchanged sessions
   should retain caches. A user can review stale dates and explicitly include finals.

### Verification

Compressed Codex and Harness always replay from zero. Apply protected boundaries before
matching. Never pass a rewritten prefix through ordinary insertion before reconciling
identities. Repeated scans must be no-ops.

Before rollout, run a read-only planning pass and count merges, protected groups,
conflicts, referenced aliases and affected slices. Require owner approval of the
decisions above before modifying the schema or changing exports.

- Adapter goldens cover question replies, synthetic input, images, duplicate delivery,
  queue notices, reused keys, interruption, missing boundaries and truncated tails.
- Compare full parse with every complete-line split, archive conversion and compressed
  replay. Verify the first appended follow-up after an upgrade and after restart.
- Exercise upgrades on synthetic pre-upgrade databases with citations to the opening,
  retired middle and retired last numbers. Check forward navigation, reverse search,
  next index allocation, sparse counts, usage totals and unchanged user-authored data.
- Test cross-day protection with a custom day boundary, an ignored slice and project
  overrides. Verify cache invalidation in both languages, rollback on injected failure,
  concurrent scan retry, missing sources returning and a second scan with zero changes.
