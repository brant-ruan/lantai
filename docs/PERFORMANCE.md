# Runtime performance plan

The goals are responsive navigation and editing, less background CPU work and bounded
memory as a journal grows. Keep each step independently testable. The plan assumes no
changes to the schema, IR, user configuration, CLI or export formats.

## Phase 1 — remove repeated work

Implemented and checked on 2026-12-21. The later phases remain open.

- Reuse weekday formatting across sidebar rows. Rebuild labels when the language, dates
  or today change. Keep selection, keyboard navigation, progress and stale marks live.
- Compile project regexes once per active rule set. Read the first prompt only when a
  rule can use it. Preserve path and remote precedence, regex order, manual assignments,
  paused projects and suggestions.
- Send one command per batch of assignments, returns to automatic assignment or ignore
  changes. Re-evaluate rules once after clearing the manual choices. Keep session and
  slice scopes distinct. Test rollback and avoid holding write locks across Git probes.
- Remove duplicate metadata refreshes on report language changes and redundant updates
  for unchanged job stages. Keep the existing guards against late responses.
  Wake pre-digest on a minute timer only when live candidates are waiting.

## Phase 2 — reduce database reads and allocations

- Derive all four sidebar lists from one pass over daily counts and active intervals.
  Keep the union of parallel intervals, group activity before adding notes and reports,
  and exclude ignored-only days from weekly totals.
- Fetch sessions for cards together. Reuse turn data for drawer entries, digest validity
  and dehydrated size while preserving source order, redaction and anchors.
- Query the current version or just its manifest directly. Preserve restored versions,
  numbering, project order and the history needed for edit marks.

## Phase 3 — limit background work

- Track affected periods for stale checks. Include every date of a changed session and
  propagate changes to dependent periods. Fall back to a full check after reslicing,
  restore or unknown external changes. Recheck inputs before starting a batch.
- Coalesce refreshes during report batches, separate statistics by input dependencies
  and stop obsolete work. Keep language, model, budgets and data changes in cache keys.
- Separate startup settings from adapter diagnostics. Keep folder guards, private
  database copies and both redaction passes. Avoid long-lived transcript caches.

## Phase 4 — verify interaction and scaling

- Profile a release WKWebView during rapid navigation, searching, drawer resizing and
  cross-screen rectangle selection. Measure long frames, input-to-paint p95, CPU time
  and peak memory for both the app and WebContent.
- Coalesce pointer events by animation frame and measure row geometry only when needed.
  Consider virtualization if large lists still miss the frame budget. Preserve scrolling,
  focus, range selection and navigation to citations.
- Compare scaling by changing the number of days, sessions, rules, selected rows and
  versions independently. Prefer simpler algorithms when measurements justify them.

## Baseline and verification

The initial review used revision `aebf7cc`, release Rust builds and synthetic data only.
The fixture had 365 active days, 20 sessions per day, one slice per session, five turns
per slice and two items per turn. Each day had a report with a current input manifest.
Measure cold and warm paths separately. Compare results at equal workload and check
output parity before accepting a speedup.

| Scenario | Initial observation |
| --- | --- |
| Format 365 short weekdays in JavaScriptCore | About 13 ms before rendering |
| Evaluate three nonmatching title regexes over 7,300 eligible sessions | About 1.8 s |
| Clear ten manual choices and re-evaluate after each, same rules | About 18.5 s |
| Check 365 daily reports for staleness | About 1.6 s in the background |
| Load four sidebar lists concurrently | About 23 ms elapsed and 39 MiB peak process RSS |

These are workload examples, not desktop latency guarantees. Recheck correctness with
workspace tests and the front-end type checker and tests. Keep machine-specific setup
and private data out of benchmarks.

## Phase 1 results

Warm medians on the same synthetic workload. The weekday test ran the transpiled
helper in JavaScriptCore and compared the output for all 1,095 dates. It excludes
React, layout and painting. The rule test used three nonmatching title patterns and
no working directories. The new batch measurement includes setting up the ten manual
choices. The baseline batch was one timed run and excluded setup. Neither includes IPC.

| Operation | Before | After |
| --- | ---: | ---: |
| Format 365 weekdays | 13.0 ms | 0.19 ms |
| Format 1,095 weekdays | 39.0 ms | 0.58 ms |
| One pass with no rules | 62 ms | 2.87 ms |
| One pass with three title regexes | 1,816 ms | 3.66 ms |
| Clear ten manual choices and re-evaluate | 18,503 ms | 3.71 ms |

With one shared, previously observed Git directory, the title pass took 5.08 ms.
With first-input regexes and no directories it took 31.34 ms, including one prompt
query per eligible session. New matches that change assignments still require writes.
Full-year stale checks still took about 1.6 s and remain a phase 3 target.

The selected edits roll back together on a write error. The subsequent rule pass runs
after commit so directory reads do not block other writers. If it fails, the cleared
choices remain cleared and the next scan re-evaluates rules. A Git change during a pass
is picked up on the next pass. Only observed roots and normalized remotes are shared.

## Algorithmic costs and next experiments

Count operations separately from time spent reading files, matching text and writing
SQLite pages. Let S be the number of sessions, B the selected sessions, R the number
of active regexes, U the distinct eligible directories and D the displayed days.

| Work | Before | After phase 1 |
| --- | --- | --- |
| Rule passes for a nonempty return-to-rules batch | B | 1 |
| Regex compilations per pass | Up to S × R | R |
| Regex match attempts per pass | O(S × R) | O(S × R) |
| Normalized remote lookup per eligible session | Linear in remote rules | Expected constant time after building the map, plus hashing the remote |
| Git probes per pass | Up to S | Up to U |
| Short weekday formatter constructions | O(D) per render | One per language, seven cached names |
| Daily label construction on unrelated renders | O(D) | Reused while inputs are stable |

The matcher retains compiled rules and up to U directory results for one pass.
The sidebar still walks visible list data to apply selection and status. Reusing labels
does not make the entire render constant time.

For phase 2, compare a range query for first prompts with indexed individual reads when
prompt rules are active. Preserve the first nonempty prompt by turn index. For phase 3,
measure the number of changed periods against the history size before introducing a
cache. For phase 4, sorted row bounds could reduce rectangle hit testing from a full
scan to two binary searches plus the intersecting rows. Include the cost of maintaining
bounds and selection order when measuring that approach.
