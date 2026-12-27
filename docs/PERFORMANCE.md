# Runtime performance plan and results

All four phases landed on 2026-12-21. They preserve the schema, IR, configuration,
CLI and export formats. The benchmarks use synthetic workloads. Component timings
exclude app startup, IPC and physical display latency.

| Phase | Commit | Results |
| --- | --- | --- |
| 1. Repeated work | `f6f39c0` | [Rule matching, bulk edits and date labels](#phase-1-results) |
| 2. Database reads | `252fe00` | [Sidebar, workbench, drawer and versions](#phase-2-results) |
| 3. Background work | `6bf7fdf` | [Preview validation and refreshes](#phase-3-results) |
| 4. Interaction | `6903f92` | [WebKit timings](#interaction) and [scaling](#scaling) |

The main remaining costs are mounting checkboxes on the first large selection,
reading every candidate turn to validate a preview, and checking every regex
on a miss. Measure full-app startup and input-to-paint on a packaged build
before deciding on virtualization or a longer-lived cache.

## Phase 1 — remove repeated work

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
- Read the first nonempty input in turn order in small batches, only for sessions
  eligible for a rule pass and only when active rules use the input.

## Phase 3 — limit background work

- Revalidate every requested period and reuse content hashes for unchanged slices.
  This catches changes across session dates, reslicing, restored IDs and external
  edits without requiring an exhaustive list of writers. Final planning bypasses
  the cache. Monthly and quarterly checks read their lower-level reports afresh.
- Coalesce nearby report completions and cancel obsolete sidebar, preview and
  coverage reads. Changing the ignored filter alone updates activity statistics.
- Load configured agent switches at startup. Defer adapter probes and parse health
  to their settings pages. Preserve all folder guards and both redaction passes.

## Phase 4 — verify interaction and scaling

- Reuse stable sidebar and search rows. Share the assignment label index
  across a session list and filter choices when a picker opens.
- Coalesce drag updates, measure live bounds near the selection and retain
  all rows for scrolling, focus, keyboard ranges and navigation to citations.
- Compare changes to the number of days, sessions, rules, selected rows and
  versions independently. Track CPU, memory and frame timing in WKWebView.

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

## Phase 2 results

Release builds of `f6f39c0` and phase 2 read the same synthetic SQLite file in
alternating order. The phase 1 fixture gained four more versions per report
(4 KiB of Markdown and 2 KiB of prompt each). The first version remained selected.
One additional 500-turn session with an outdated cached digest changed the last
day's inputs. Both builds flagged exactly one stale report.

Times are the median of three process medians after one warm-up. Each process
measured 11 sidebar, card or drawer samples, seven report or prompt samples, or
three full-year plans. The first-load row uses three fresh processes with the OS
file cache left intact. The sidebar comparison includes opening four connections
on concurrent threads before, one connection after. The number of days and the
output fields are unchanged. These timings exclude Tauri serialization, React,
WebKit layout and painting.

| Operation | Phase 1 | Phase 2 |
| --- | ---: | ---: |
| Four sidebar lists, first load | 22.33 ms | 10.44 ms |
| Four sidebar lists, warm | 21.24 ms | 9.76 ms |
| Sidebar process CPU time, warm-up plus 11 loads | 1,002 ms | 122 ms |
| Sidebar process peak RSS, same run | 42.48 MiB | 11.59 MiB |
| Read slices and look up session titles, 20 cards | 0.17 ms | 0.05 ms |
| Same, 1,800 cards | 13.80 ms | 2.88 ms |
| Drawer turns, entries, length and cached digest check | 33.55 ms | 17.98 ms |
| Read 365 selected versions | 156.47 ms | 5.97 ms |
| Read just their manifests | 155.56 ms | 3.82 ms |
| First nonempty prompt lookup for 7,301 sessions | 29.27 ms | 4.71 ms |
| Plan 365 daily reports including input checks | 1,918.73 ms | 1,805.72 ms |

Compare sidebar memory separately. The combined card, drawer, prompt and version
benchmark peaked at 34.47 and 35.05 MiB respectively. The full-year plan peaked at
29.22 and 29.44 MiB. Neither shows a memory saving. Gathering current material for
every date still dominates the full-year check, which phase 3 addressed.

For parity, compare every period row and note count, the selected versions and
manifests, the ordered card titles, drawer turns and items, digest state, character
count and first inputs. The two builds produced identical results. A second fixture
used one version per report, mixed session and slice ignore settings, some blank
first prompts and no cached drawer digest. Results again matched. In one warm run,
365 selected versions took 14.71 vs 5.95 ms. The uncached drawer took 18.30 vs
17.93 ms, since the old code already skipped a digest rebuild in that case.

The workspace suite passed 445 tests, including six new cases for mixed activity
and scoped refreshes, version restore, session batching, first-input order, drawer
follow-ups and digest reuse. The two opt-in CLI tool audits were skipped. Clippy
with warnings denied, TypeScript and all 100 front-end tests passed. Desktop
input-to-paint timing remains unmeasured.

### Work and trade-offs

- Four activity traversals become one count query and one ordered interval query.
  Interval merging still sorts each day's intervals. Only one day's decoded
  intervals are held at once. Status reads scale with the number of period types.
- For N cards, session queries drop from N to ceil(N / 256). Preserve slice order
  and repeated sessions. The drawer still queries items once per turn, down from
  three reads with a cached engine or two without one.
- Current reads follow the selected primary key and decode one version. History
  still reads all versions for numbering and edit marks. No new index is required.
- A single correlated query over all sessions took about 3.4 ms for first inputs.
  Batches of 64 retain the existing eligibility filter, bound the number of prompts
  in memory and release the statement before probing Git or writing. Very long
  prompts can still raise peak memory. A concurrent edit after a batch read is
  visible on the next pass. The indexed search per eligible session remains.

## Phase 3 results

Compare `252fe00` with phase 3 on the phase 2 synthetic SQLite file. Medians of
three release processes per build, reversing their order in the second pair. Each
process ran the following five operations in order. Restore the session note before
the final plan. The first request has an empty application cache. The OS file
cache was left intact. All five complete plans matched across the two builds,
including one stale date initially and two after the note edit.

| Operation | Phase 2 | Phase 3 |
| --- | ---: | ---: |
| First check of 365 daily reports | 1,935 ms | 1,663 ms |
| Repeat with unchanged inputs | 1,931 ms | 533 ms |
| Check after editing one session note | 1,776 ms | 518 ms |
| Plan active weeks after the daily checks | 1,765 ms | 519 ms |
| Fresh daily plan before a run | 1,817 ms | 1,583 ms |
| Process CPU time across the five operations | 9.13 s | 4.84 s |
| Process peak RSS | 29.70 MiB | 30.55 MiB |

The preview cache holds up to 32,768 entries keyed by slice ID. Each stores
an input stamp and an optional content hash for nonblank material. At capacity
it continues to validate and update existing entries and processes additional
IDs without retaining them. It stores no transcript text.
The input stamp covers the ordered turn and item data, local times, working
directory and user note. An input mismatch triggers a fresh read and dehydration
inside the same period's SQLite read snapshot. New inputs are stamped during
dehydration. Inclusion, project ownership, manifest and report status are read
again. Digest caches, language, model and budget settings never enter a slice
content hash. No model-dependent plan or digest state is cached.

Since these measurements, daily and weekly previews also read the current digest
body for each included slice and compare its fingerprint with the saved manifest.
A manual refresh can change that body while the turn stamp stays the same. The
timings above predate this extra read.

Validation still reads all candidate turns. For T turns,
the repeated check visits O(T) turns and only dehydrates slices that changed
or missed the cache. A change to one turn may require its whole slice. This
trades extra memory and validation work for fewer redaction and formatting passes.
A large history with many new slices can see less benefit.

The coverage calculation itself still takes roughly 1.9 s for the fixture.
Toggling the ignored filter now skips that calculation entirely. A timer test
merged 20 completions in a 150 ms window into one metadata refresh and checked
the final flush, including recovery from a failed refresh. Cancellation takes
effect between work units. The UI also rejects late replies. For component timings in WebKit, see [Interaction](#interaction).

## Algorithmic costs of phase 1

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

## Phase 4 measurements

The baseline was `6bf7fdf`. An isolated 1040 × 720 WKWebView loaded production
React components, app CSS and synthetic data. Each run used a fresh, nonpersistent
view. The host was a small native test window. These measurements exclude Tauri
IPC, database searches, real journal data and full application startup.

### Interaction

The table gives the median of three runs per build. A timer dispatched input
between animation callbacks. Navigation and search forced a synchronous React
render and layout. Drag times include event dispatch and a layout read, with
queued work reflected in the next-frame measurement. Each run changed the
selected date and query 36 times, sent eight moves per resize step for 36
steps, then scrolled 60 px per step with six moves for 32 steps. Timing
resolution was 1 ms. The last column measures time to the next animation
callback including a layout read, an approximation of responsiveness.
It cannot establish when pixels reached the display.

| Interaction | Mean synchronous time before → after | Synchronous p95 | Next frame with layout p95 |
| --- | --- | --- | --- |
| Navigate 1,095 days | 3.81 → 2.33 ms | 5 → 3 ms | 33 → 33 ms |
| Type with 200 previous report hits | 1.31 → 0.36 ms | 2 → 1 ms | 36 → 33 ms |
| Resize via the drawer splitter hook | <1 → <1 ms | 1 → <1 ms | 34 → 34 ms |
| Select across 800 rows with 75 projects | 3.84 → 1.16 ms | 4 → 1 ms | 30 → 31 ms |

Only runs with one identifiable new WebContent process were used. Sampling
CPU time and resident memory every ~120 ms across the whole sequence gave
these medians. Samples can miss brief peaks. Scheduling varied, including one
baseline run with a 67 ms selection p95. The window usually ran at ~30 Hz.

| Process | CPU time before → after | Sampled peak RSS before → after |
| --- | --- | --- |
| Native test host | 0.31 → 0.30 s | 100.6 → 100.6 MiB |
| WebContent | 2.03 → 1.21 s | 266.7 → 165.1 MiB |

All runs ended at width 587 px and selected IDs 1 through 38 in order. Row
bounds reads fell from 153,600 to 1,042. The median count of intervals over
50 ms while selecting stayed at one per 32 steps. The median worst selection
step including layout was 58 ms before and 62 ms after. Entering batch mode
still mounts 800 checkboxes. Reduced CPU cost did not eliminate that pause.
A separate stress test dispatching directly inside animation callbacks could
charge the previous frame's pending layout to the next input. Keep the timer
boundary when comparing dispatch times.

During development, queueing React updates inside an animation callback
added a frame of resize lag. Committing within the callback restored the
new width by the next frame for all 18 single-move probes. Starting selection
immediately lets React begin mounting controls before processing later moves
together. WebKit checks also exercised focus, arrow keys, Shift ranges, fresh
click callbacks, archived menu choices, release before a frame, blur,
switching lists mid-drag and scrolling at an edge.

### Scaling

- For N session rows in document order, a binary search skips the rows above
  the box. Measuring the K vertically overlapping rows costs O(log N + K)
  live bounds reads per frame. DOM enumeration and ordering selected IDs
  still cost O(N). A drag across every row still takes linear work.
- With six moves followed by an immediate release, the old code read 600,
  2,400 and 4,800 bounds at N = 100, 400 and 800. For ten selected rows the
  new counts were 36, 40 and 42. At N = 800, selecting one, ten or fifty
  rows took 24, 42 or 122 reads. The order and strict edge tests are covered
  against the previous exhaustive predicate.
- With P projects, filtering choices and finding labels for N assignment
  buttons previously cost O(N × P). The shared index uses O(P) space and
  takes expected O(P + N) work including label lookups. Filtering the menu
  costs O(P) when opened. An archived choice stays in its original position.
- Over 21 synchronous date changes at 90, 365 and 1,095 days the median
  times were 1, 2 and 3 ms before, below timer resolution, 1 and 1 ms after.
  The sidebar still traverses all rows. Keeping them mounted preserves
  focus, range selection and scroll targets. No virtualization was added.
- Release Rust microbenchmarks used 11 warm runs, changing one input at a
  time. For 10,000 misses with 1, 10 and 100 compiled rules, remote matching
  took 2.14, 1.70 and 2.17 ms and title regex matching took 0.20, 1.17 and
  8.20 ms (medians). Regex misses still check every pattern. With 1, 10,
  100 and 1,000 stored versions, 1,000 current-version reads took 20.68,
  17.23, 17.17 and 15.81 ms. Neither lookup by remote nor reading the
  current version showed growth that warranted a new index.
