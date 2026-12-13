# Recovering user messages within a turn

[The IR contract](SPEC.md#turns) defines `UserMessage`. The [Claude Code mapping](ADAPTERS.md#claude-code)
identifies delivered human prompts. This recovery process applies to Claude Code. Codex and
DeepSeek Harness [group new inputs by native turns](TURN-GROUPING.md) and preserve the
boundaries of turns already stored.

## Upgrading

1. Use **Back up and upgrade** in the app or run `aj migrate`. The
   [upgrade](SPEC.md#upgrading-the-database) saves the original database in a backup archive
   before moving from schema 14 to 15. It leaves scan offsets in place.
2. Enable Claude Code and scan. Existing sources qualify even outside the first-scan date
   range. A missing or disabled source keeps its stored history. To recover its follow-ups,
   make its logs available in an enabled session folder and scan again.
3. Search for a follow-up and open its turn. The original turn number stays the same.
   Affected reports can be updated on demand. Scanning leaves saved reports, edits and
   final status intact.

Older builds cannot read schema 15. A rollback needs the pre-upgrade backup and loses changes
made after that backup. Update external JSONL readers for IR 1.0.0 before reading new exports.
The export command parses sources directly, so it can include a follow-up before the next scan.

## Scan invariants

The scan cursor stores the adapter's follow-up revision. Claude Code uses revision 1.
Adapters without backfill use 0. Existing cursors start at 0 after migration.

- **Ordinary append.** Resume at the last complete record. Items before the next opening
  prompt continue the last turn. An incomplete line waits for a later scan.
- **Historical prefix.** Read through the old cursor, then parse new bytes separately.
  Redact both batches before storage. Match each old turn by session and opening event ID.
  The stored sequence must match the source sequence after removing missing follow-ups.
  Insert those inputs and adjust sequence numbers only in affected turns. Preserve item IDs.
  Delivery order controls placement even when send timestamps run backwards.
- **Rewritten file.** A changed head or a file shorter than the cursor invalidates the split.
  Read from the beginning, ingest ordinary events idempotently, then reconcile follow-ups.
  The first historical item cannot inherit the last stored turn.
- **Commit.** Check the cursor under the write lock. A competing scan triggers one retry.
  Commit the items, activity, slices and cursor together per session. A failure rolls back
  that session and leaves it eligible for the next scan.

A negative revision records partial coverage. Examples include missing turn parents, a
conflicting sequence, a follow-up ID already stored under another turn and malformed
historical records. Valid turns can still be recovered.
The same adapter retries a partial source when its size, modification time or path changes.
Replaying replaces the source's error counts so a persistent bad line counts once.

## Regression checks

- [Claude fixtures](../fixtures/claude/) cover strings, content blocks and repeated delivery.
- [Store tests](../crates/aj-store/src/followups.rs) exercise missing parents, conflicts and
  idempotent recovery.
- [CLI integration test](../crates/aj-cli/tests/followups.rs) compares a fresh scan with an
  upgraded database, including rollback, retry, edits, anchors, both digest languages and
  subsequent appends.
- [Drawer tests](../app/src/components/slices/turnSummary.test.ts) check copy order and the
  final reply. [Dehydration tests](../crates/aj-core/src/dehydrate.rs) cover unanswered
  follow-ups and the per-turn command budget.

Codex and DeepSeek Harness group new inputs by native boundaries without changing stored
turns ([Native turn grouping](TURN-GROUPING.md)). Merging their stored turns needs a separate
decision on historical report anchors.
