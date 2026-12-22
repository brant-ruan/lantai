# ChatGPT, Claude and Gemini conversations

**Proposal, 2026-12-22.** The [roadmap](ROADMAP.md#next) gives this work high priority.
The collection methods, defaults and delivery order below are proposals. No chat importer
ships today. Record agreed design changes in [SPEC.md](SPEC.md) before implementation
and verified formats in [ADAPTERS.md](ADAPTERS.md). Any breaking change, including a new
schema or IR version, needs a separate owner decision on existing data and migration.

## What a user should be able to do

Reconstruct a project's history from the first discussion through delivery. For example,
a researcher might compare experiment designs in ChatGPT, review literature in Gemini,
revise a paper in Claude and implement the experiment in Codex. All four belong to one
Lantai project. The journal should show which options came up, which one the researcher
chose and what the implementation actually achieved, with citations to the relevant turns.

Support both historical imports and the evening review. In Settings, group local coding
agents and AI chats under **Sources**. Let users preview an archive locally, filter by
date and select conversations. Show new chats in the existing daily workbench, with the
same drawer, batch actions, project assignment and ignore controls. Included chats should
participate in search, project pages, statistics and reports through the year in review.

## How to collect conversations

Start with official exports for historical coverage across devices. These links document
the export routes. The message formats and completeness still need local verification.

| Product | Official route | What to check |
| --- | --- | --- |
| [ChatGPT](https://help.openai.com/en/articles/7260999-exporting-your-chatgpt-history-and-data) | Settings → Data Controls → Export | Locate conversation JSON in the ZIP and verify branch selection. Delivery can take up to seven days. |
| [Claude](https://support.claude.com/en/articles/9450526-export-your-claude-data) | Settings → Privacy → Export data on web or desktop | Distinguish chats from other account data. Original uploads are unavailable. |
| [Gemini](https://support.google.com/gemini/answer/16920332?hl=en) | Google Takeout → My Activity → Gemini Apps | Check whether activity records preserve conversation boundaries, replies and timestamps. The separate Gemini selection covers Gems. |

For same-day coverage, consider an opt-in browser extension that reads conversations
displayed on authorized sites. It would collect changes only as the user opens or continues
a chat. Allow per-chat exclusion and skip temporary chats by default. Avoid credentials,
private APIs and background traversal of account history. Compare Native Messaging with
a local file handoff. A local queue should survive desktop app downtime and clear delivered
records after acknowledgement. Review redaction and retention before persisting any queue.

A browser extension misses conversations opened only in mobile or native clients and
needs maintenance when page layouts change. Keep archive import available. Pasted text
or Markdown could cover other products later. Defer desktop cache readers and private
web APIs given their uncertain coverage, stability and account access requirements.

## Review and privacy

- Read only conversation entries from the selected archive. Leave the original untouched,
  retain no copy of the archive and skip unrelated account data, media and attachments.
  Apply the existing redaction passes before storage and before model calls.
- Start chats **pending review**. Keep them out of reports, statistics and every model
  request, including assignment suggestions and background pre-digests. Unassigned work
  can enter reports today, so project assignment alone cannot represent consent.
- Allow explicit inclusion, ignoring or a user-authorized automatic rule. Offer local
  matches on source, native project where available, title and first prompt. Let users
  map native projects to Lantai projects. Model suggestions require permission to send
  the content. Keep ignoring distinct from removing local data.
- Decide how pending records appear in search, backups and exports, what removal does
  to existing citations and whether consent covers later additions to a conversation.

## Reuse the session pipeline

Keep product identity separate from collection method and model. Claude chat and Claude
Code are distinct sources. An archive and a browser capture of the same ChatGPT thread
should converge on one session. Keep format details in adapters. Test the existing open
`AgentId`, per-session revision and IR turn events before proposing new fields. A chat
can have user and assistant messages without a working directory, Git remote or tools.

Prefer stable conversation and message IDs, checking their scope across accounts. Start
with the visible branch where identifiable. Test edits, regenerated answers, partial
captures and older archives arriving late. Flag ambiguous matches for review. A missing
thread in a later archive must never trigger deletion. Preserve turn references, project
choices, notes and ignores as sessions grow. Refresh affected digests and report status
through the existing pipeline.

Use UTC timestamps and the configured local day boundary. Count active time through the
existing interval union across all sources. Leave unknown time and token usage unknown.
Offer source filters and session and turn counts. Decide how to handle undated messages
before assigning them to a day.

The current digest input keeps up to 1,500 characters of the last reply per turn.
A later request to use "option two" may depend on material outside that limit. Test
preserving longer replies and chunking them within budget. Summaries should distinguish
a suggestion, an explicit user decision, a draft and verified execution. A generated
code sample alone supports a claim that code was drafted, not that it ran successfully.

## Proposed delivery and checks

1. **Validate all three formats.** Inspect owner-provided exports locally. Record only
   structure and counts. Use synthetic fixtures for IDs, roles, timestamps, projects,
   branches, missing data and repeated exports. Document what each source can recover.
2. **Try ChatGPT end to end.** Preview and select chats, review locally, assign a project
   and generate a cited report alongside a coding session. Verify zero model requests
   for pending chats. Import twice, then append a turn and reimport. Check that only the
   new turn appears once and earlier citations and manual choices still work.
3. **Add Claude and Gemini** where the samples support reliable reconstruction. Test
   a long comparison followed by a short decision and check the resulting report.
4. **Pilot browser capture** if device usage warrants it. Test offline delivery, exclusions
   and overlap with archives in both arrival orders. Verify one session and no duplicate
   turns or activity.

## Product decisions still open

- Should the journal focus on coding, broader knowledge work, or personal chats as well?
- Which matters first, a multi-year backfill or reliable capture before each evening review?
- How much work happens in browsers, native desktop clients and mobile apps? Would a
  browser extension cover enough of it to justify ongoing maintenance?
