# Changelog

All notable changes to Lantai are recorded here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow
[Semantic Versioning](https://semver.org/spec/v2.0.0.html). While Lantai is at `0.x`, any
release may include breaking changes, a patch release too; those are always listed under
**Breaking**, together with what, if anything, you need to do.

Each release also notes the internal format versions it ships with, so you can tell whether
stored data or exported IR is affected:

- **IR**: the intermediate representation of sessions (`aj_ir::IR_VERSION`).
- **Schema**: the local SQLite database (`aj_store::SCHEMA_VERSION`).

## [Unreleased]

## [0.12.3] - 2026-12-27

IR 1.0.0 · Schema 17 (unchanged from 0.12.2, no database or IR upgrade needed).

### Breaking

- Monthly and quarterly reports, CLI date ranges and project roll-ups now follow calendar
  boundaries. Monthly week labels include intersecting weeks. Partial weeks use only the
  month's daily slice digests. Existing versions, edits and final status remain intact.
  Review flagged months and generate missing ones first, then refresh affected quarters
  and years. No migration or rescan is needed.

### Added

- Reuse valid digests and task clusters across models in Settings → Models. The
  drawer can force a fresh digest. Changed digest content flags affected projects
  for Update in newly generated daily and weekly reports. Turn reuse off before
  returning to an older build so it can read the configuration.
- Choose square or rounded corners across themes in Settings → Appearance, or keep each theme’s default.
- Classic 98 in Settings → Appearance brings the bevelled controls and navy selections
  of classic Windows applications to Lantai, with light and dark variants.

## [0.12.2] - 2026-12-21

IR 1.0.0 · Schema 17 (unchanged from 0.12.1, no action needed when upgrading from that version).

### Changed

- Navigating dates and typing in search reuse unchanged rows. Session lists
  share project labels and measure fewer rows during rectangle selection.
  Splitters and report edges combine pointer moves within a frame.
- The sidebar reads daily activity once for all four lists, reuses weekday
  labels and refreshes once when the report language changes. Background
  checks reuse validated slice hashes and report batches group nearby refreshes.
- Large workbenches load sessions in batches. Opening a report skips unrelated
  versions, and the session drawer checks the digest using the turns it displays.
- Changing the ignored filter skips recalculating report coverage. Agent
  compatibility checks run when opening Agents settings.
- Scans reuse compiled project rules and Git lookups. Batch assignment and ignore
  changes are saved together, and returning several sessions to automatic assignment
  runs the rules once for the batch.

### Fixed

- Switching periods or projects while a report loads can no longer pair a previous report
  with the new selection's actions. Late responses also respect the selected project range.
- Sidebar report status checks now pick up newer data even when an earlier check fails.
- Website footer links wrap on narrow screens so the page fits the viewport.

## [0.12.1] - 2026-12-19

IR 1.0.0 · Schema 17 (unchanged from 0.12.0, no action needed when upgrading from that version).

### Fixed

- Closing the main window from full screen on macOS now leaves the full-screen Space before
  hiding the window, avoiding a black screen. Running reports continue in the background.
- Project cards with only human notes now open the project report at the same daily, weekly,
  monthly or quarterly granularity. The link also appears in the people-only view.
- Removed the vertical bar beside note-only card titles so they align with generated report titles.

## [0.12.0] - 2026-12-17

IR 1.0.0 · Schema 17.

### Breaking

- Approve the database upgrade in the app or run `aj migrate`. Lantai writes a backup first.
  Schema 17 records verified shared history separately from active work. The next scan
  checks previous forks where both transcripts are available. Projects, edits and report
  citations are retained. Older builds require the pre-upgrade backup.

### Added

- The day, week, month and quarter lists mark reports that are out of date with a small
  refresh arrow in place of the status dot, checked in the background after the data changes.
- Session details group shared turns and repeated usage snapshots by source. Open the
  original conversation at a highlighted turn and return to the previous reading position.
- On-request discovery of known third-party host session folders in Settings → Agents and
  `aj doctor` (initially Orca's Antigravity sessions folder), adding selected folders without
  changing the agent's enabled switch and protecting their parent app folders in the folder guard.

### Changed

- Antigravity adapter now supports per-session `--app-data-dir` layouts (`<session>/brain/...`),
  applies the artifact guard to the parsed session's own `brain/` directory, skips `update_steps`
  UI calls, and counts line diffs for batch `edit_file` `Edits` calls.
- Adapters strip multi-agent host carryover preambles (such as Orca's saved chat history and
  agent-switch context wrappers) from user prompts before truncation and storage.
- Settings → Agents hides healthy `"N sessions found"` lines on already-added folders, showing
  session counts before adding and status lines only when a warning or compatibility note applies.
- The sidebar's period lists are simpler: weeks, months and quarters no longer show active
  hours (still in the tooltip), and no list shows note counts.

### Fixed

- Replaying a verified fork no longer duplicates activity when its parent file disappears
  or repeatedly expands report citations. Short, ambiguous Antigravity matches stay separate.
- Scans remove verified replays in Codex and Claude Code forks, including repeated Codex
  usage snapshots. Saved report citations follow the original activity across nested forks.
- Scanning now removes verified copies of earlier turns in Antigravity forks, including
  previously imported history. Unique branch activity, project assignments and saved edits
  are retained.
- Pressing Enter (or Escape / Backspace) to confirm or cancel IME composition in human journal
  blocks, pickers, search and dialogs no longer exits editing or triggers shortcuts in WebKit,
  where `compositionend` fires before the confirming `keydown`.

## [0.11.0] - 2026-12-14

IR 1.0.0 · Schema 16.

### Breaking

- Approve the database upgrade in the app or run `aj migrate`. Lantai backs up the database
  first. Existing projects start at the root without icons. Sessions, rules, reports, edits,
  prompts and notes are preserved. Older builds need the pre-upgrade backup.
- Copied Markdown now includes assigned emoji in project headings. Remove the icon for plain
  headings. Stored Markdown, CLI formats and file exports are unchanged.

### Added

- Group projects in collapsible categories, browse each category, drag to reorder or move
  projects and search assignment menus by category. Choose emoji for categories and projects.

### Changed

- Project rows align icons and names under tinted categories, support arrow-key navigation, and
  fold or unfold via the category count or repeat clicks on the category name; a header toggle
  expands or collapses all categories, and a single dialog edits a project’s name and icon.
  Creation dialogs offer a row of common emoji alongside the searchable picker.
- Days, weeks, months and quarters open with their usual title and a place to write, even
  without sessions. The sidebar also lists periods with only notes or a saved report.

### Fixed

- Excluded ignored sessions and ignored daily slices from project pending suggestion counts and
  lists.

## [0.10.0] - 2026-12-13

IR 1.0.0 · Schema 15.

### Breaking

- Upgrade through the app or `aj migrate`. Lantai backs up the database first. Older builds
  cannot open schema 15. Keep the backup for rollback, which excludes subsequent edits.
- Update JSONL readers for IR 1.0.0 and its new `user_message` event before importing new
  `aj export` output. Existing exports are unchanged.
- Codex and DeepSeek Harness now emit one `turn_start` per native execution and
  `user_message` for later inputs in it, so new `aj export` output has fewer turns for the
  same sources. Count both events when counting human inputs. Turns already in the database
  keep their boundaries and numbers; a database built from scratch groups them natively.

### Added

- The batch bar counts stale final reports excluded from updates. The sidebar scan result
  again shows only files parsed, new turns and suggestions.

- Claude Code follow-ups appear inside their original turn in the drawer, copy, search,
  `aj show` and report material. Scan with Claude enabled to recover them from available
  history. Existing reports and edits stay intact. Update affected reports when ready.

- New Codex and DeepSeek Harness inputs sent while the agent is working, including answers
  to its questions, appear inside the running turn instead of starting a new one. Turns
  already scanned stay as they are.

- **Year in review: the narrative.** The year in review can now be written by a model from the
  year's monthly reports: a headline on the cover, the year's achievements as a front page (the
  one that weighed most as its headline), the year in two to four chapters drawn over its months,
  a portrait of each key project (what it became over the year, its months and its milestones), an
  index of the other projects, and a colophon with an orchid drawn in a few ink strokes, the closing paragraph, the motto, written
  as verse (a parallel couplet in Chinese, set vertically; a line in the spirit of English poetry
  in English) and what the review was written from. It weighs rather than summarizes: each project
  is first reviewed on its own (one request per project), then one request writes the year, and
  the program holds it to fixed levels and limits, keeps the chapters in order and checks every
  reference to a monthly report; months without one are marked on the months card. The page says
  how many requests a generation takes before it starts, and a ring in the header fills as each
  step finishes; Update reviews only the projects whose monthly sections changed; "Another motto"
  asks for a new motto alone, one that differs from every earlier motto of the year in image,
  opening and (in Chinese) length. Each achievement and chapter shows the projects it
  belongs to (in copied Markdown too), each item's month opens the monthly report at that project,
  and Copy as Markdown copies the whole review. Every generation, Update and motto is kept as a
  version: Version history (in the menu beside Update) compares two side by side and sets an
  older one as current, as for the other reports. Save as image saves the card on screen as a
  PNG (`lantai-2026-03-….png`), at twice the page's pixel size or more, so it stays sharp from a
  1x display. The yearly prompt can be edited in Settings →
  Prompts. On the command line: `aj report yearly [--year 2026] [--update] [--motto]`, and `aj
  report history --year` / `show --year`.
- **Year in review: the year in numbers.** View → Year in Review (Cmd+7) opens a page that looks
  back on a calendar year, read like the pages of one volume: one card per screen, each with a
  running head. The cover sets the year in large numerals over a print of every day's activity
  (the busiest day is ringed and opens that day); the weight of the year gives its hours as one
  figure, then as eight-hour working days, hours on an average active day, the longest run and
  lines written against lines deleted; the months show each month's time stacked by project and
  mark months without a monthly report; the working day draws a 24-hour ring with the busiest
  hour, the nine hours that hold most of the time, the share after 10 pm and each weekday; then
  the year's tokens as one figure with the agents as one band by active time and the ways of
  working as columns, each project's numbers, and a closing sentence. Only sessions that take part
  in reports count. Move between cards by scrolling, with the dots at the right edge (hover for a
  card's name, click to jump), with View → Next Card / Previous Card (Cmd+] / Cmd+[), or with the
  arrow keys (Left and Up go back, Right and Down go on); the last card has a button back to the
  start. The page can also be opened from the book icon in the sidebar's footer and from the
  statistics page, and from 1 December to 31 January a notice offers it once per year. In Chinese,
  a cinnabar seal with the year's sexagenary name stamps the cover and the last card, in every
  theme. The front page stays a placeholder until a narrative is generated. On the command line:
  `aj year [YEAR]`.
- **Quarterly reports.** A quarter (`2026-Q4`, October to December) is written from its months'
  monthly reports, the way a monthly report is written from weekly ones: one request per project,
  at most five threads with where each ended up, results that changed the project's state first,
  each with a date range and source anchors. Months with activity but no monthly report are
  listed and can be opened from the report; the quarter is written from the months that have
  one. The new Quarterly view reads the year as quarter rows, lists the active quarters and has
  the same Report and Sessions tabs and batch bar as the other periods. Project pages gain a
  quarter granularity (last 4 or 8 quarters), the statistics page's "Lantai itself" panel a
  quarter row, and notes can be written for a quarter. Exports go to `quarterly/2026-Q4.md`.
  On the command line: `aj report quarterly [--quarter 2026-Q4]`, and `--quarter` for
  `aj report history` and `aj report show`. Editing or regenerating a monthly report makes the
  quarter's report out of date, and Update rewrites only the projects whose monthly sections
  changed.

### Changed

- **View shortcuts renumbered.** Quarterly takes Cmd+4, so Projects moves to Cmd+5 and Statistics
  to Cmd+6.

- **Scans only count new rule assignments and suggestions.** The counts used to repeat every
  session already assigned by an automatic rule and every suggestion still waiting for
  confirmation, so a scan that found nothing new could still report over a hundred. They now
  show 0 unless a rule assigned or suggested a project the session did not have before. `aj scan`
  and the rule commands say "newly assigned" and "new suggestions" accordingly.

### Fixed

- Switching years clears the previous cards and version history. Late responses can no longer
  reopen a closed history. If the narrative cannot load, the page shows the error alongside
  the numbers. Scrolling past the first or last card keeps its dot and PNG filename in range.

## [0.9.0] - 2026-12-12

IR 0.3.0 · Schema 14 (unchanged; no action needed when upgrading).

### Added

- **Ten more colour themes, and every family now has a light and a dark theme.** New families:
  Lantai, an original theme after the Han archive the app is named for (Paper by day: xuan
  paper, indigo ink and a cinnabar seal; Ink by night; ink-wash calendar, serif headings),
  Gruvbox, and Rosé Pine (Dawn, Moon). Existing families gain
  their missing half: GitHub Dark, One Light, Tokyo Night Day and Solarized Dark.
- **Auto theme mode.** Settings → Appearance has a Light / Dark / Auto switch; Auto follows the
  system appearance and switches with it. Each family is one tile with miniatures of its light
  and dark themes and a short description.
- **Rendered agent messages in the session drawer.** A Preview / Raw switch above the turns
  shows the agent's replies as rendered Markdown (headings, lists, code blocks, tables) or as
  source; Preview is the default and the choice is remembered. Your own prompts always show as
  written. Raw HTML in a session stays text, links open in your browser, and remote images are
  never loaded: their alt text and address show instead.

### Changed

- **Better contrast in four existing themes.** One Dark Pro and Tokyo Night use dark text on
  their blue buttons and darkest calendar days; Solarized Light and Catppuccin Latte have darker
  warning and success colours and calendar shades. The palettes are otherwise unchanged.
- **Camouflage themes are solid colours.** The digital camouflage texture behind the sidebar is
  gone; their colours, squarer corners and stencil-like labels stay.

## [0.8.0] - 2026-12-07

IR 0.3.0 · Schema 14 (unchanged; no action needed when upgrading).

### Added

- **Four camouflage themes.** Desert Camo in Sand (light) and Coyote (dark), Woodland Camo in
  Khaki (light) and Night (dark): muted military palettes with a faint digital camouflage
  texture behind the sidebar, squarer corners and stencil-like section labels. Other themes look
  the same as before.

- **Arrow keys in the sidebar lists.** After clicking a date, week or month in the sidebar, Up
  and Down open the period above or below, as a click would, and scroll it into view. Typing in
  the report editor or a note is unaffected.

### Changed

- **A more compact theme picker.** Settings → Appearance lists one row per theme family, with its
  light and dark versions side by side, instead of a card per theme.

- **The project page follows the report you came from and counts time in its unit.** Opening a
  project from a daily, weekly or monthly report shows its daily, weekly or monthly roll-up. The
  time range is now the last 7, 14 or 30 days for daily, the last 4, 8 or 12 weeks for weekly and
  the last 3, 6 or 12 months for monthly (defaults 30 days, 8 weeks, 6 months), and each
  granularity keeps its own choice.

### Fixed

- **Session digests no longer fail on small JSON slips.** Models sometimes copy turn labels into
  the digest (`"turns": [T5]`) or leave a trailing comma; these are now read correctly, for task
  clusters too. When a digest reply still cannot be read, Lantai asks the model once more with
  the reason instead of falling back to the raw record.

- **A report written while a session digest failed now shows as updatable.** When a session's
  digest fails (or its parts are combined without the model), the report uses a stand-in and
  Lantai tries the digest again next time. Such a report used to show as up to date anyway, and
  only a later weekly report would retry the digest. It now shows "N to digest again" and Update
  rewrites the affected sections. Reports generated before this change are not marked; update or
  regenerate them if they had a digest warning.
- **Version history no longer opens empty.** After switching to a day, week or month with as many
  versions as the previous one, both compare columns stayed blank until a version was picked by
  hand; they now show the latest version against the one before it.

## [0.7.0] - 2026-12-05

IR 0.3.0 · Schema 14.

### Breaking

- **The database moves to schema 14** (caches are kept per report language). On first start,
  Lantai asks before upgrading and backs your data up first; on the command line, run
  `aj migrate`. Nothing is lost: existing session digests, digest parts and task clusters keep the
  language they were written in. An older Lantai cannot open the upgraded database; to go back,
  restore the backup in it.

### Changed

- Weekly and monthly reports read like daily ones and say less. Each top-level point is one task
  with what came of it; under it are the few points worth knowing (decisions with their reasons,
  conclusions, main results), ordered by importance rather than as a timeline, each ending with
  its date or date range in parentheses. How many points a task gets follows how many sessions
  it took; commits, routine checks, durations and counts are left to the anchors, and "Other"
  needs at least two items. Monthly reports are more general than weekly ones and never cite
  week numbers. Regenerate a week or month to get the new form. If you edited the built-in
  weekly or monthly prompt, your version is kept as is.
- Session digests, digest parts and task clusters are kept once per report language. Writing a
  report in English no longer replaces the Chinese caches, or the other way round, so switching
  the report language back and forth redoes nothing that was already written in that language.
  The slice drawer and `aj digest` show the digest in the report language; `aj digest` takes
  `--lang` to show another.
- **Show all languages** in Settings → Prompts now also lists the other languages' internal
  prompts (digests, task clusters, report rules), each marked with its language. Before, only
  the report language's were shown, as if the others did not exist.
- A model server that answers with an error or drops the connection gets more time before
  Lantai gives up: four attempts with 5, 15 and 30 seconds between them, instead of three
  attempts a few seconds apart. A busy server (a full queue, an overloaded backend) often
  recovers within that time.

### Fixed

- When grouping a busy day into tasks fails, the report no longer sends that day's whole
  material regardless of size: if it does not fit the material budget (`stage2_chars`), the
  sessions' digests are shortened to their most important points first. Before, a failed
  grouping could make the report request itself too large for the model server.
- Reports shown in the app, printed by `aj` and exported no longer glue a project section to the
  next heading when sections are put in your sidebar order.
- Hover hints of disabled icon buttons are no longer faded and drawn under what follows them:
  the calendar's "jump to today / this week / this month" button when you are already on the
  current period, and the report toolbar's preview, edit and source filter buttons before a
  report exists or while editing. The calendar's hint now opens above the arrows, so it never
  covers the dates.

## [0.6.0] - 2026-12-04

IR 0.3.0 · Schema 13.

### Breaking

- **The database moves to schema 13** (session digests record when they were written). On first
  start, Lantai asks before upgrading and backs your data up first; on the command line, run
  `aj migrate`. Nothing is lost: existing digests are kept and show their time as not
  recorded. An older Lantai cannot open the upgraded database; to go back, restore the backup
  in it.
- **The built-in concise daily prompt is removed.** The standard daily prompt now writes a
  two-level outline with a conclusion on every top-level point, so the two differed only in
  length. If concise was your default daily prompt, the standard one takes its place; reports
  you generated with it keep their text. If you had edited the concise prompt, your copy is yours
  and stays.
- **`aj export` redacts secrets and leaves out agents that are turned off.** It used to write
  session files as they are, including tokens and keys that Lantai redacts before storing, and
  to read every supported agent. The format is unchanged. To export an agent's sessions, turn
  that agent on in Settings → Agents (or `[agents.<key>] enabled` in `config.toml`).

### Added

- The app says when a report it just generated had to work around something: sessions whose
  digest failed and were written from their raw records (each one click away), projects that
  could not be grouped into tasks, and a first draft whose outline had to be repaired. Details
  are folded away; the notice stays until you dismiss it or generate that period again.
- Report versions show when they were created, as a local date and time: in the version lists
  for comparing, above each compared column and in the status badge's tooltip.
- The session drawer and `aj digest` show when a session's digest was written.
- Settings → Prompts lists the program's own prompts below the report prompts, read only: the
  system prompt (English), and the digest and task-cluster prompts and the report rules in the
  report language, with the version of their cached results. On the command line,
  `aj prompt list --internal` and `aj prompt show --internal <name>`.

### Changed

- Daily reports give each task one top-level point that states what was decided, found out or
  produced, with the task's decisions, findings and results folded under it, keep the reason
  next to each decision, and leave version-control steps, routine checks and file lists to the
  anchors. The standard daily prompt uses only two levels, with small unrelated items under a
  last "Other" point.
- Session digests list decisions, findings and changes separately, each ordered by importance,
  and the session drawer shows the three lists. Digests and clusters are written again with the
  new structure the next time a report needs them, so the first report of an already digested
  day calls the model once per session. Until then, the drawer shows an older digest's points
  and says it will be redone.
- A digest whose turn numbers are written as text (such as `"T0"`) is read instead of failing.
- Point-type marks such as `[decision]` that a model copies from its material into a report are
  removed before the report is saved.
- Generating with Codex CLI no longer reports usage analytics or sends Codex's environment note,
  so each call ends as soon as the answer is in, about three seconds sooner than before.
- Generating with Claude Code skips telemetry and other background requests, skills and
  commands, so each call ends about a second and a half sooner.
- Codex CLI calls reuse a saved model list instead of refreshing it from Codex's server every
  time, which could wait up to five seconds. A generation saves the list when it is missing or
  lacks the model (fetching it at most once), and runs without it if Codex cannot read it; after
  upgrading Codex, Fetch models in Settings → Models saves a fresh one.
- Regenerating a final report, or updating it, makes it a draft again, so finalized reports
  that changed stand out for review. Saving your own edit or restoring an older version keeps
  the report final. (Before, only Update did this, and a full regenerate stayed final.)

### Fixed

- Background pre-digest now also redoes digests that the next report would not reuse (the
  session grew, the digest format changed, or another model wrote it), and the session drawer
  says when the next report will redo a digest.
- Generating with Claude Code no longer offers the model tools from your MCP servers or
  claude.ai connectors: `--tools ""` only turned off Claude Code's built-in tools, so a tool
  you had allowed in an MCP server could be called while writing a report. No MCP server is
  loaded now, and your Claude Code hooks no longer run on Lantai's calls.
- Running `aj` inside a Claude Code session no longer makes each Claude Code call send an extra
  request to a large model after the answer.
- Generating with Codex CLI no longer leaves copies of your shell environment in
  `~/.codex/shell_snapshots/`: Codex wrote one on every call and did not always remove it.
  Files left there by earlier versions are Codex's and can be deleted.
- Weekly and monthly reports check each project's anchors against that project's sessions, as
  daily reports do, so a link the model wrote into another project's session is dropped instead
  of kept.
- One OpenCode folder that cannot be read (a database that keeps changing while it is copied, a
  file that is not a database) no longer stops the other OpenCode folders from being scanned,
  and Settings → Agents can name the folder that failed.
- Adding a session folder that cannot be read asks for confirmation and says why, instead of
  doing nothing. A suggested subfolder that links somewhere Lantai must not read is no longer
  offered.
- Restoring a backup whose database does not match its manifest (an empty or damaged archive)
  is refused, instead of replacing your data with an empty database.
- The notice about what a generation worked around shows only while the version it describes is
  current, not after you restore an older version or save an edit. A session whose digest was
  put together without the final model call is no longer reported as written from its raw
  record.
- Settings → Agents shows the new session counts after a scan, and changing folders during a
  scan runs one more scan afterwards instead of a second one at the same time.
- A Codex CLI generation no longer retries with the same model list after Codex refuses it, and
  no longer fetches the list before every call when it lacks the model.
- The empty workspace text ("Select a day…") is translated.

## [0.5.0] - 2026-11-29

IR 0.3.0 · Schema 12 (unchanged; no action needed when upgrading).

### Added

- **Session folders per agent.** Settings → Agents lists each agent's folders (default and
  added), lets you add folders with the folder picker, remove them, and choose whether the
  default folders are read too. Each added folder is checked with that agent's reader: how many
  sessions it holds, and a warning when it does not look like that agent's sessions or is in a
  version Lantai cannot read. Changing folders rescans; sessions already stored stay. In
  `config.toml` this is `[agents.<key>] roots = [...]` and `include_default = true|false`
  (absolute paths or `~/…`). `aj` reads the same settings, and `aj doctor` lists every agent's
  folders, where each comes from, and why a folder is not read. An `AJ_*_ROOT` environment
  variable still replaces all of an agent's folders. A `config.toml` that uses the new keys
  cannot be read by an older Lantai; remove them before going back to one.
- A folder is checked before it is added. A folder that contains an agent's own folders (your
  home folder, `~/.dsh`, `~/.workbuddy` and the like, which keep credentials next to the
  sessions), a folder in or around Lantai's data folder, or one already read is refused; files
  that are not that agent's sessions need confirming; and when the folder you picked holds no
  sessions but its `projects` (or similar) subfolder does, Lantai offers that subfolder. Such
  folders written into `config.toml` by hand are listed and not read.
- A session found in two folders (a synced copy, overlapping folders) is read once, from the most
  recently modified copy.

### Changed

- Lantai's copy of OpenCode's database moved from `cache/opencode/` to one subfolder per source
  folder (`cache/opencode/<hash>/`). It is copied again on the next scan, and the old copy is
  removed, as are copies of folders you remove.

### Fixed

- A file in which nothing reads as that agent's records (for example in a folder that does not
  hold that agent's sessions) no longer shows up as an empty session; its unknown records are
  still counted in `aj doctor`.

## [0.4.0] - 2026-11-28

IR 0.3.0 · Schema 12.

### Breaking

- **`aj report show` prints a report as the app shows it:** the program's title and project
  sections in your sidebar order. A report generated with `aj report daily` / `weekly` /
  `monthly` is printed and written with `--out` in the same form; `--dry-run` output is
  unchanged. If a script of yours needs the text as stored (what `aj report show` printed
  before), add `--raw`.

### Fixed

- `aj days` matches the app's date list: days whose sessions are all ignored are left out,
  slice counts and active time leave ignored slices out, and active time counts overlapping
  sessions once instead of adding them up (so it can be lower than before). A new column counts
  the day's ignored slices.
- Creating a project with rules, or adding several rules at once (in the app or with `aj project
  new` / `aj rule add`), no longer leaves a partial result when one rule is invalid or already
  exists: nothing is created.

## [0.3.0] - 2026-11-27

IR 0.3.0 · Schema 12.

### Breaking

- **The database moves to schema 12** (digests, digest parts and project briefs record which model
  wrote them). On first start, Lantai asks before upgrading and backs your data up first; on the
  command line, run `aj migrate`. Nothing is lost: existing digests stay valid and show their model
  as unknown. An older Lantai cannot open the upgraded database; to go back, restore the backup
  in it.

### Added

- **Which model wrote what:** the slice drawer names the model that wrote a digest and says when
  generating with the selected model would digest the slice again; the report panel names the
  model of each version (status tooltip, version lists, compare), and after an Update with
  another model, which model wrote which project's section. The estimate line says how many
  pending digests are pending only because another model wrote them. `aj digest` prints the
  model too.
- Codex CLI can write reports. **Find tools** (or `aj models --add codex`) adds it; it runs
  `codex exec` without saving a session, with every feature that adds a tool turned off, a
  read-only sandbox and nothing approved. The README lists the few declarations Codex still sends.
- Agent CLI providers list their models in **Settings → Models**: Claude Code's shorthands, and
  the models in Codex's picker with the reasoning efforts each accepts.
- Reasoning effort for Claude Code and Codex aliases, and a temperature (0 to 2) for
  OpenAI-compatible aliases. Both are optional; left blank, nothing is sent and caches stay valid.
  For agent CLIs the effort is picked from the levels the chosen model lists, and saving refuses
  any other; for APIs it is typed, with a warning when the model lists levels that do not include
  it.
- When a new version changes how data is stored, Lantai asks before upgrading it and first saves
  a backup (database and settings, the same zip as **Back up data**) to `backups/` in the data
  folder, or a folder you choose. A database from a newer Lantai now shows a message instead of
  the app failing to start. `aj migrate` does the same on the command line.

### Changed

- `aj` no longer upgrades the database on its own: on data from an older Lantai it stops and
  asks you to run `aj migrate` (or open the app).
- Backups before an upgrade are now zip archives in `backups/` instead of
  `journal.sqlite.bak-schema-<n>` files next to the database. Existing `.bak-schema-` files are
  left as they are; delete them when you no longer need them.
- The rule for using an agent CLI is now "the fewest tools it allows, and nothing left that can
  run commands, change files or go online" instead of "every tool off". The README has a table of
  what each CLI still declares.
- `aj models` shows the reasoning effort of agent CLI aliases and the temperature of
  OpenAI-compatible ones.
- Claude Code's model list adds `fable`.

### Fixed

- **Delete** on models and providers in **Settings → Models** did nothing in the app; it now asks
  in the app's own dialog. A provider that models still use names them instead of a greyed-out
  button.

## [0.2.0] - 2026-11-25

IR 0.3.0 · Schema 11 (unchanged; no action needed when upgrading).

### Added

- Batch generation, updating and draft / final actions in the weekly and monthly sidebar lists.
  The monthly batch shows which weekly reports are missing before generation.

### Fixed

- Generated daily report sections reject anchors to sessions from another project.
- The built-in monthly prompts name minor outcomes worth revisiting and group multiple outcomes
  under an expandable point with source links, replacing count-only summaries.

## [0.1.0] - 2026-11-22

The first public release. IR 0.3.0 · Schema 11.

### Added

- **Six agents, one format.** Reads Claude Code, Codex CLI, Antigravity, DeepSeek Harness,
  WorkBuddy and OpenCode (1.x storage) into one versioned intermediate representation (IR).
  Agent folders are only read; OpenCode's database is copied before it is opened. Settings →
  Agents shows which agents were found, which versions wrote their data, and whether that format
  is fully, partly or not yet supported. Turning an agent off stops scanning it and keeps what is
  already stored. Agents are named by open identifiers from a registry, so sessions from agents
  without an adapter can still be stored and counted; `aj export` writes the IR exchange format
  (a header line per session, then its events).
- **The evening review.** Each day's sessions laid out with time, turns and changed files;
  details in a drawer; user-defined projects with folder, remote and regex rules plus model
  suggestions; ignore, include and bulk moves; batch generate or update across days; a
  configurable day boundary. Projects can be archived or deleted (with a summary of what goes
  with them).
- **Reports.** Daily, weekly and monthly reports written as outlines by project, with anchors
  checked against the source turns. Digests are cached, long sessions are summarized in parts,
  and **Update** rewrites only the projects whose sessions changed, keeping your edits elsewhere.
  Reports describe what happened in sessions and do not judge progress. Every version is kept,
  with the prompt it was written with; export to Markdown with anchors kept, as footnotes, or
  removed.
- **Prompts.** Several prompts per report type, built-in ones you can edit, and a default per
  language; the rules that keep anchors valid are always appended.
- **Human journal.** Write day notes, project notes (at the top or bottom of a project's
  section, including projects no agent touched) and annotations on report points, in outlines of
  plain-text blocks with links to turns, days and weeks. Drag, fold, select and delete with undo.
  Regenerating never touches what you wrote; annotations follow their point across versions.
  Lines you changed in the model's text are marked. A source switch shows agents and people
  together, or either alone, and copy as Markdown follows it.
- **Project pages** gather a project's sections from daily, weekly or monthly reports without
  another model call, with its notes for every period and notes of its own.
- **Statistics:** active time (parallel sessions counted once), streaks, changed files across
  agents and worktrees, tool profile, hourly rhythm, token usage by model and agent, and how much
  of your history has reports.
- **Search** across reports, notes and session text (Cmd+F or `aj search`), filtered by project,
  agent and dates, with links from session hits to the reports that cite them.
- **Models:** any OpenAI-compatible endpoint, including local servers, with presets for common
  services, or the signed-in Claude Code CLI, which **Find tools** (or `aj models --find`) picks
  up from your `PATH` when you ask. Nothing is set up behind your back: the first model you add
  becomes the default. Codex CLI, Antigravity and OpenCode are recognised but not used to write
  reports, since they cannot run with every tool off and without leaving a session behind. Common
  failures (no model, command not found, not signed in, quota reached) say what to do next and
  keep the full error under Details. API keys are stored in the macOS keychain.
- **Languages:** English and Simplified Chinese, chosen separately for the interface and for
  reports, each with its own tuned prompts.
- **Data:** everything stays on your Mac; text is redacted before it is stored and again before
  it is sent to a model. Back up and restore all data and settings from Settings → System (API
  keys excepted).
- **The app:** a universal disk image (Apple silicon and Intel) on GitHub Releases, not yet
  signed with an Apple Developer ID (the README explains the first open). The `aj` command ships
  inside the app and can be linked into `~/.local/bin` from Settings → System. Update checks are
  off by default; when on, Lantai only reads GitHub's public release list and never downloads or
  installs anything.

[Unreleased]: https://github.com/brant-ruan/lantai/compare/v0.12.3...HEAD
[0.12.3]: https://github.com/brant-ruan/lantai/compare/v0.12.2...v0.12.3
[0.12.2]: https://github.com/brant-ruan/lantai/compare/v0.12.1...v0.12.2
[0.12.1]: https://github.com/brant-ruan/lantai/compare/v0.12.0...v0.12.1
[0.12.0]: https://github.com/brant-ruan/lantai/compare/v0.11.0...v0.12.0
[0.11.0]: https://github.com/brant-ruan/lantai/compare/v0.10.0...v0.11.0
[0.10.0]: https://github.com/brant-ruan/lantai/compare/v0.9.0...v0.10.0
[0.9.0]: https://github.com/brant-ruan/lantai/compare/v0.8.0...v0.9.0
[0.8.0]: https://github.com/brant-ruan/lantai/compare/v0.7.0...v0.8.0
[0.7.0]: https://github.com/brant-ruan/lantai/compare/v0.6.0...v0.7.0
[0.6.0]: https://github.com/brant-ruan/lantai/compare/v0.5.0...v0.6.0
[0.5.0]: https://github.com/brant-ruan/lantai/compare/v0.4.0...v0.5.0
[0.4.0]: https://github.com/brant-ruan/lantai/compare/v0.3.0...v0.4.0
[0.3.0]: https://github.com/brant-ruan/lantai/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/brant-ruan/lantai/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/brant-ruan/lantai/releases/tag/v0.1.0
