# AGENTS.md

For coding agents (and people) working in this repository. Keep it current: when a new convention
forms, a pitfall is worth recording, or the state of the project changes, update this file.

## Purpose

**Lantai** reads the session records that coding agents leave on the machine, turns them into one
versioned intermediate representation (IR), and writes daily, weekly, monthly and quarterly work
journals, plus a year in review from the monthly reports. Human notes appear alongside reports.
The IR is the core asset. Reports are its first consumer. Each agent's format knowledge lives in its own adapter.

- [docs/SPEC.md](docs/SPEC.md): the design, the single source of truth. Change it before changing
  the design in code.
- [docs/ADAPTERS.md](docs/ADAPTERS.md): agent formats and how to add an adapter.
- [docs/ROADMAP.md](docs/ROADMAP.md): what comes next, what was parked or dropped and why.
- [docs/PERFORMANCE.md](docs/PERFORMANCE.md) records the four optimization phases and benchmark limits.
- [docs/RELEASING.md](docs/RELEASING.md): versioning and releases.

Machine-specific notes (local toolchain, the model used for testing) go in `AGENTS.local.md`,
which is not committed. Read it when present; it wins on conflicts. Personal information and
personal configuration must only go there, never into the repository.

## Session format review

**Last review date:** 2026-12-20

At the start of a work session, check how many days have passed since the date above. If it
has been at least 14 days, remind the owner once in that session to review together whether
any supported agent's session format has changed and whether its adapter still reads it
correctly (see [docs/ADAPTERS.md](docs/ADAPTERS.md)). Wait for the owner to agree before
starting the review. Update the date only after completing the review, even if nothing changed.

## The evening review

Curating a day's journal is an interactive process, not a button: the user first sees the day's
sessions laid out (details in a drawer on demand), creates or picks projects and assigns sessions
to them, ignores what does not matter, and only then generates. A project is a concept the user
creates once and keeps using. The user confirms suggestions from rules or a model and can
choose to have specific rules assign sessions automatically. Users can save and refine report prompts
and choose a default.

## Two top principles

These come from the project owner and take precedence over everything else.

**1. Modular, layered, decoupled.** The goal is a codebase that does not rot.

- Each crate and module does one thing; the top of each file says in a sentence or two what.
- Keep pure logic apart from IO: rule matching, slicing, anchor checks and dehydration are pure
  functions that never touch files or the database.
- Dependencies point one way; lower layers do not know upper layers exist. The core never contains
  an agent's format knowledge; callers pass it in through interfaces or closures.
- Shells (CLI, desktop app) parse arguments, call libraries and display results. A rule appearing
  in a shell means it belongs lower down.
- Extract logic the second time it appears, not the third.
- When a file grows too large to see its structure at a glance, split it by responsibility.

**2. No backward compatibility inside the code; every breaking change that affects users is
decided by the owner.**

- Inside the code (functions, types, modules between crates), once a change is decided, delete the
  old code: no old interfaces, compatibility branches or "deprecated" markers.
- Breaking changes that affect users have no default handling. They include the database schema
  (`SCHEMA_VERSION` in `crates/aj-store/src/schema.rs`), the IR (`IR_VERSION`), the `config.toml`
  format, CLI arguments and output, and export formats. **Stop and tell the owner before making
  one**: what changes, what it does to existing data or usage (projects, rules, prompts, reports
  and edits live only in the database; deleting it loses them), and the options (write a
  migration, read the old format, or accept the break and tell users what to do). The owner
  decides each case.
- Then do it, and describe the impact and what users must do under Breaking in `CHANGELOG.md`.
- Never default to "delete the database and rescan": sessions can be rebuilt from agent files,
  the user's own data cannot.

## Clean-ups after big steps

After substantial progress (a release, a large feature, several features landing; the agent
judges when), ask the owner whether to tidy the code and documentation. Ask; do not start one
unasked. The aim is maintainability and readability:

- **Code:** fix bugs and vulnerabilities, decouple along the two top principles, and remove poor
  practices. Do not nitpick, and do not bring in practices only large projects need: Lantai is a
  desktop client.
- **Documentation:** remove what is outdated or wrong, and bring `docs/`, both READMEs, this
  file and the website in line with the code and its features.

## Hard constraints

1. **Agent data is read only.** Never write, move or delete anything under `~/.claude`,
   `~/.codex`, `~/.gemini`, `~/.dsh`, `~/.workbuddy` or `~/.local/share/opencode`. Read only the
   session files: `~/.dsh` holds credential files (`.credentials.yaml`), so only `sessions/` is
   read; `~/.workbuddy` holds an account key (`keyblob`), a device ID, memories and settings, so
   only `projects/`; OpenCode's folder holds `auth.json` (provider credentials), so only
   `opencode.db` and `opencode.db-wal`. **Never open OpenCode's database directly, not even
   read-only**: SQLite creates or rewrites `-shm` / `-wal` in the source folder. Copy it into
   Lantai's data directory first (see [ADAPTERS.md](docs/ADAPTERS.md#opencode)), and when debugging
   query the copy in `cache/opencode/<folder hash>/`, never the original with `sqlite3`. The same
   holds for any folder a user adds in the settings. When scanning Antigravity sessions from a
   third-party app-data container (such as Orca's `agy-sessions/`), only `<session>/brain/` is
   read — never sibling credential files (`mcp_oauth_tokens.json`, `antigravity-oauth-token*`) or
   databases.
2. **Format knowledge stays in adapters.** No agent-specific field names in `aj-core` or above.
3. **Adapters tolerate everything.** Unknown record types are counted and skipped; a line that
   fails to parse never aborts the file.
4. **IR changes bump `IR_VERSION`** and update the IR section of the spec and the fixtures'
   expected output. Whether to migrate is the owner's call (principle 2).
5. **Timestamps are stored in UTC.** Local dates are computed only when slicing and displaying.
6. **Privacy.** Sessions can contain secrets and private code.
   - Redact before storage and again before sending to a model (`aj-core/src/redact.rs`). The
     second pass is `Engine::complete`, which redacts the whole prompt; engines implement `send`
     and callers always use `complete`. When a new secret shape turns up, add a rule and a test.
   - Remote URLs in `.git/config` can embed access tokens (this is common). The raw URL may appear
     only inside `aj-core/src/project/git.rs`; everything else sees the normalized
     `host/owner/repo`.
   - Never put real session content in commits, docs, fixtures or outgoing requests; fixtures are
     redacted first.
   - Looking at real data while debugging is fine; keep only structure and counts in output, not
     content.
7. **Report generation runs with the fewest tools each engine allows and leaves nothing behind**
   (prompt on stdin, no session saved), so session content cannot act and Lantai's own calls never
   show up in scans. Nothing left may run commands, change files or go online; the bar and each
   CLI's invocation are in `docs/SPEC.md`, "Agent CLIs". For Claude Code, `--allowedTools ""` does
   not disable tools; `--tools ""` does, but only built-in ones: MCP tools (the user's servers,
   claude.ai connectors) stay unless `--strict-mcp-config` is passed. The tool audit checks both
   CLIs with throwaway configuration.

## Layout

The crates, what each does and the direction of dependencies (`aj-ir` ← adapters / `aj-store` ←
`aj-core` ← `aj-report` ← `aj-cli` / `app`) are in [docs/SPEC.md](docs/SPEC.md), "Architecture";
keep that tree current when adding or splitting a crate. Upper layers never read an agent's raw
files.

The desktop app (`app/`, Tauri v2 + React): `App.tsx` only composes views and cross-view actions;
view state lives in `app/src/hooks/` (`useAppMetadata` for the lists every view shares,
`usePeriodView` for day, week, month and quarter, `useProjectView`, `useStatsView`, `useYearView` for the
year in review and its narrative, …). `components/` keeps
shared widgets at the top and groups the rest by area (`sidebar/`, `slices/`, `report/`, `project/`,
`human/`, `stats/`, `year/`, `settings/` with `settings/models/`). `storage.ts` wraps `localStorage`,
`errors.ts` turns errors into text, `dates.ts` holds the pure date helpers every area shares, and
`components/WebLink.tsx` is the only way a link from a note or a session opens; styles are per area in `styles/`, imported in cascade order by
`styles/index.css`. The website (`website/`) is described in [docs/WEBSITE.md](docs/WEBSITE.md).

## Non-obvious notes

What the code does not make obvious. The design behind each is in the spec.

- **Report reads:** use `current_report_version` or `current_report_manifest` for the
  selected version, which may be older than the latest. History supplies numbering and
  the original generated sections for edit marks. The drawer uses `dehydrate_with` and
  `inspect_digest` so it reads each turn once. Keep digest identity and the quiet-period
  refresh rule shared with generation. Validate cross-model hits using the stored writer.
  New outputs always use the requested writer. Count only parsed summaries as model output. Keep manual refresh separate from pre-digest.
  Batch previews must read current digest fingerprints even on a source hash cache hit.
- **Report pipeline:** versions, input manifests, staleness and Update for daily, weekly, monthly
  and quarterly reports are shared in `aj-report/src/report_io.rs`, as are their run options
  (`ReportOptions<P>`, where only the period type differs); `daily/`, `weekly/`, `monthly/` and
  `quarterly/` only orchestrate. Monthly and quarterly reports, written from the level below, share
  one pipeline in `layered.rs` (its `Part` trait is a week or a month), so their estimates and
  results are `LayeredEstimate` / `LayeredResult` with `parts_*` fields, and the app's DTOs say
  `unreportedParts` / `missingParts`. Showing
  versions and saving a user's edit are `aj_report::versions`; `aj` prints reports in the same
  display form (`versions::display_text`). Stage 1's worker pool is `stage1.rs`;
  only the main thread touches the database. Titles come from `structure::report_title` (rewritten
  on validation and on read; the model's title is dropped); weekly, monthly and quarterly stats
  lines (`> `) come from `report_io::stats_line`. Every kind checks each new section's anchors against that
  project's slices only (`report_io::verify_sections`) before splicing in sections kept by Update.
  What a generation worked around is a typed `aj_report::Warning`; the app shows the ones a
  reader needs (`components/report/generationWarnings.ts`, `hooks/useGenerationWarnings.ts`) above
  the version that generation wrote, until dismissed. Kind marks a model copies from its material
  (`[decision]`) are removed by `structure::strip_marks` before validation. Saving a generated
  version sets a final report back to draft in the same transaction
  (`Store::save_report_version`); user edits and restores keep the status, so never reset it in
  a shell.
- **Prompts:** built-in prompts are synced into the database at startup; once a user edits one it
  becomes theirs and is no longer overwritten. Which prompts a language offers (its own plus the
  built-in language's) and which are defaults are `prompt_library::offered` and `default_ids`.
  Changing the digest or cluster prompts or their
  structure bumps `DIGEST_PROMPT_VERSION` or `BRIEF_PROMPT_VERSION`. The read-only list of
  internal prompts (Settings → Prompts, `aj prompt show --internal`) is
  `prompt_library::internal_prompts`; a new internal prompt file goes there too.
- **Edit marks:** `aj_report::edits` finds the model's original text per project section (the
  manifest's `section_hash` carries through edits and through Update for sections not rewritten).
  Never diff against "the latest generated version" as a whole: Update copies edited sections into
  generated versions. Line numbers refer to the displayed Markdown (rewritten title, sections
  reordered).
- **Human journal:** storage, sibling groups, positions, scopes, the project page, dragging and
  undo are designed in `docs/SPEC.md`, "Human journal". Human content is not sent to models, not
  counted in statistics and not exported yet. What the code adds:
  - `cmd_sidebar.rs` calls `aj_report::sidebar::load` for all four lists together or one
    list after a note edit. Group weeks and months independently from included days before
    joining saved reports and nonblank note trees. Ignore days with zero included slices when grouping, even if visible.
    Never feed sidebar rows into the next period's activity counts. The report state supplies
    the canonical heading for display and copy before a version exists.
  - Dragging (`hooks/useNoteDrag.ts`) measures row positions and a 30 px indent step, matching
    `.human-children`; `components/human/noteDrop.ts` turns them into the drop. The drag handle's mousedown must `stopPropagation`, or
    marquee selection takes it. While a drag or a marquee lasts, `hooks/pointerDrag.ts` adds
    `is-pointer-dragging` to the body, so `elementFromPoint` cannot be used.
  - Note rows and report rows both use 2 px margin plus 4 px padding. On the project page margins
    do not collapse in the flex container, so `styles/human.css` zeroes them under
    `.rollup-entry`; measure both places when changing spacing.
  - The marquee (`hooks/useNoteMarquee.tsx`) is one of two exceptions to "shortcuts live only on
    the menu" (the other is under "Native menu"): it handles Backspace / Delete / Esc / Cmd+Z
    only when focus is not in an input. It prevents default on mousedown in report whitespace,
    so focus never leaves the editor and it must blur the editor itself.
  - Surviving a remount: `HumanBlocks.tsx` saves the draft and caret in a layout cleanup and
    resumes in the layout effect. The new copy renders before the old one's cleanup runs, so
    restoring cannot happen in a `useState` initializer.
  - "Annotate" and × float over the line end; do not turn them back into a column, or spacing
    and wrapping differ between source filters. "Expand details" controls both the report
    outline and note folding (`hooks/useDetailsToggle.ts`).
  - IME keys in WebKit: WebKit fires `compositionend` before the confirming `keydown`, leaving
    `isComposing` false while `keyCode` is still `229`. Guard keyboard handlers with `isImeKey`
    (`dom.ts`); `HumanBlocks.tsx` also defers clearing its `compositionend` flag by a tick so
    confirming Enter / Escape / Backspace stays inside the editor.
- **Copy:** the copy buttons build Markdown synchronously on click
  (`components/human/journalMarkdown.ts`; clipboard writes cannot follow an `await`). Where notes
  go is computed in `components/human/layout.ts`, shared by `HumanLayer.tsx`, `ProjectNotes.tsx`
  and copying; change note placement there so display and copy stay in step.
- **Backup:** the archive format is `aj-backup`'s `FORMAT`, a user-facing format. Restore writes
  the whole database into the existing one with SQLite's online backup API
  (`Store::replace_with`); never replace the file instead, which breaks WAL consistency with
  `-wal` / `-shm`. Keychain secrets are not backed up. Configuration files included are
  `aj_core::data_files::CONFIG_FILES`; add new user config files in the data directory there.
- **Upgrading the database:** `Store::open` never migrates; it fails with `aj_store::NotReady`
  for any other schema version. Only `aj_backup::upgrade` migrates (`Store::migrate`), after
  writing a backup archive to `backups/`. The app checks first: `DatabaseGate.tsx` wraps
  everything, including `LanguageProvider`, and calls `database_status` (`cmd_database.rs`), which
  also syncs built-in prompts, so no other command opens the database before that; `AppState::new`
  does not open it. `aj` refuses an outdated database and points to `aj migrate`. A new migration
  needs nothing else: the dialog and the backup come with it.
- **Project categories and icons:** `Store::projects` and `project_summaries` share the
  tree order used by reports. Keep project names plain in storage, prompts, section lookup
  and exports. Decorate structured labels and copied headings through `app/src/projectTree.ts`
  and `components/project/Directory.tsx`. A project move and its sibling order commit together.
- **Archived projects** (`logical_projects.is_archived`): rules pause through
  `ActiveRules` in `aj-core/src/project/assign.rs`; sessions already assigned by a rule stay; `candidate_projects`
  and model suggestion parsing skip archived projects; front-end assignment menus filter through
  `assignableProjects` in `projectOptions.ts`.
- **Creating projects and rules:** shells validate the whole rule set first
  (`aj_core::project::validate_rules`, pure), then write it in one transaction
  (`Store::create_project_with_rules`, `Store::add_rules`), so a bad rule creates nothing.
- **Rule evaluation:** load `ActiveRules` once per pass. Its matcher and directory probes
  expire together. Never cache a session's fallback Git values under a shared path.
  Read first nonempty prompts only for eligible sessions, in bounded batches, and
  close the statement before probing Git or writing assignments.
  Desktop batches commit selected edits together. Clear manual choices before one
  re-evaluation, outside the write transaction so Git probes cannot hold the lock.
- **Renaming a project:** `aj_store::rename_project` rewrites `## <old name>` in every report
  version in one transaction (callers pass `structure::rename_project_heading`), so per-project
  roll-ups keep working.
- **Agents:** an adapter's `probe` judges by the version of the local data; the Agents settings
  page never claims support just because a folder exists. Agents are identified by
  `aj_ir::AgentId`, an open string; registered identifiers and product names are in `aj_ir`'s
  registry, and unknown but well-formed identifiers are stored, counted and shown as is (never an
  error); only registered agents with an adapter are scanned.
  `[agents.<key>]` in `config.toml` decides which agents are scanned and pre-digested (only Claude
  Code by default) and which extra folders are read (`roots`, `include_default`);
  `AppConfig::folders` turns them into `aj_adapter::FolderSettings` for `aj_sources`, which never
  reads the configuration. Re-evaluating
  assignments uses every supported adapter. `aj_core::scan::one_file_per_session` keeps one
  file per session ID before scanning, so a session seen through two folders is not reparsed on
  every scan. Resolving folders (`aj_sources::folders`, pure) guards configured folders:
  never one that contains an agent's default folder (credentials sit next to sessions there) or
  touches Lantai's data directory; do not loosen it. `aj-sources` also embeds `known_hosts.toml`
  (`discover_host_folders`, called on request only from Settings → Agents and `aj doctor`) and feeds
  those paths into `Guard`'s protected set. A folder the user picks goes through
  `aj_sources::vet_folder` first; a known host folder is already checked by
  `discover_host_folders`, and the guard still applies when folders are resolved.
- **Copied history:** `aj-core/src/scan/forks.rs` reconciles stored turns after scanning.
  Compare only discovered transcripts through the adapter. Keep surviving turn indices stable
  for report references and never reset cursors to remove copies. Shells use
  `aj_report::scan` to redirect citations and generated section hashes in the repair transaction.
  Codex can replay a parent's payloads at entirely different timestamps. Schema 17 stores
  verified copies in `shared_history`. Keep their redacted event groups out of active ingestion
  only on an exact replay with a surviving original. Backfill pending parent links through
  discovered sources before ordinary scanning (a parent never stored completes the check;
  backfill and reconcile errors go to `ScanReport::failures`, never abort the scan), without
  changing cursors or old citations.
  Resolve drawer links through `Store::shared_sources` at read time. A turn's current daily
  slice can change after reslicing, and a usage snapshot points to its owning turn.
- **Follow-ups:** a delivered `IrEvent::UserMessage` belongs to its current turn. Keep its
  source order even if its timestamp is earlier than a preceding tool. Historical replay uses
  `source_files.followup_revision` (negative for partial coverage), existing opening IDs and
  `aj-store/src/followups.rs`. Never reset cursors to backfill, as ordinary ingestion appends.
  Codex and DeepSeek Harness emit follow-ups by native boundaries; ingestion lets a
  `UserMessage` whose ID is a stored turn opening continue that turn (`ingest.rs`, `opening`),
  so turns stored before grouping are never split or merged. The Codex adapter replays the
  scanned prefix when resuming plain JSONL to restore the open run; keep that adapter-internal.
- **Day boundary:** changing `[slicing] day_boundary_hour` calls `aj_core::slice::reslice_all`;
  slices moving to another date inherit ignore state and project override. The front end's
  `hooks/useDateRollover.ts` refreshes "today" on the hour (the app lives in the Dock and would
  otherwise stay on an old date).
- **Parallel generation:** `AppState.report_jobs` has one job per period key (day through year),
  each with its own cancel flag; `report-progress` events carry the key. The registry and the job
  thread are `app/src-tauri/src/report_jobs.rs`; what report commands send is `report_dto.rs`.
  `Store::open` sets a 15-second `busy_timeout` so concurrent writers wait.
- **View loading:** `hooks/useViewData.ts` keeps each workbench and report together. Key period
  actions by the loaded workbench date. A project selection also includes its granularity and
  actual range dates, since the same export key can cover different dates after a rollover.
  A background refresh for a different selection must not supersede the active request.
- **Background work:** `background.rs` tracks cancellable previews and coverage reads
  independently of generation. Only previews may use `batch::InputCache`. It rechecks
  ordered turn data before reusing a slice content hash. Keep the stamp in
  `batch/inputs.rs` in step with dehydration inputs. A batch always plans from scratch
  before running and drains `hooks/reportRefresh.ts` before leaving the running state.
  Use `Dehydrated::has_content` in both preview and generation. The parity
  tests in `batch/tests.rs` compare preview inputs against full materials.
  Startup and search use `agent_switches`. Only the Agents settings page needs
  `agent_sources` and its probes.
- **Session selection:** Both session lists keep `data-slice-id` rows in a single
  vertical column in DOM order. `hooks/sliceHits.ts` binary-searches live row bounds.
  Revisit the search if rows ever overlap or wrap into columns. `hooks/dragFrame.ts`
  commits queued movement inside the animation callback. Deferring that React update
  adds one frame of lag in WebKit. Use `trackDrag` for selection and resize so
  release and blur flush pending work while unmount and list changes cancel it.
- **Sidebar report batches:** `useReportBatch` owns each view's selection and queue, and
  `aj_report::batch` plans from the same inputs as single reports. Monthly generation uses weekly
  sections for full weeks and in-month slice digests for partial weeks. In monthly manifests,
  negative slice IDs distinguish those inputs from full weeks keyed by day ordinal.
  Quarterly generation uses monthly sections. Editing a lower-level report can
  invalidate the plan above it. The app refreshes batch previews after report metadata changes.
- **Models and keys:** `config.toml` has providers `[providers.*]`, model aliases `[models.*]` and
  `default_model`. Keys are stored in the macOS keychain by `keystore.rs` (through
  `/usr/bin/security`); keys are never read from environment variables. Nothing is built in: with
  no alias, `build_engine` fails with `diagnose::NO_MODEL`. Agent CLIs are found only on request
  (`aj_report::local_tools`, which runs only `--version`); a CLI becomes an engine only if it
  leaves no session and nothing left can act (`docs/SPEC.md`, "Agent CLIs"), so do not add one
  just because it has a print mode. Engines live in `aj_report::engine` (one module per CLI,
  sharing `aj-report/src/process.rs` with finding local tools). Codex's switches go through
  `--disable` and `--strict-config`, which fail on an unknown name: keep it that way (fail
  closed), and after a CLI update run `cargo test -p aj-report -- --ignored tool_audit` and
  refresh the README table from its output. Codex echoes the prompt on stderr, so its errors (and
  the check for a refused model list) look at error lines only. Codex calls pass a saved model list
  (`codex_cli::catalog_path`, in the runner folder) with `model_catalog_json`; it also fixes each
  model's tool settings until Fetch models saves it again, and the tool audit runs without it. Engine error text is sorted by `aj_report::diagnose`; when changing an
  engine's error messages, keep its markers (`COMMAND_NOT_FOUND`) and its tests.
- **Packaging:** `npm run build:app` (in `app/`) builds only the `.app` and copies it to `build/`
  (ignored). Tauri's `beforeBuildCommand` runs `scripts/bundle-cli.sh`, which builds `aj` and
  places it at `Contents/MacOS/aj` through `bundle.macOS.files`. The whole app is ad-hoc signed
  (`signingIdentity: "-"`); the embedded `aj` must be signed first or the bundle's signature does
  not verify. Pushing a `v*` tag runs `.github/workflows/release.yml` (universal `.dmg`, draft
  release). The CLI installer (`cmd_cli.rs`) only creates a symlink in `~/.local/bin` and never
  replaces a file Lantai did not create. Update checks (`aj-update`, `cmd_update.rs`) are off by
  default and only read the public GitHub Releases API.
- **Running:** `shell_env.rs` imports the login shell's environment so the app finds `claude` when
  launched from Finder. The app is single instance, and `tauri dev` shares the identifier
  (`me.wohin.lantai`) with installed builds, so only one can run at a time. On macOS, hiding a
  full-screen window can leave a black Space. `close_window.rs` waits for AppKit's exit
  notification because Tauri can report windowed before the animation finishes. Route reopen
  requests through `focus_main_window` to cancel a pending hide.
- **Native menu:** `menu.rs` replaces Tauri's default menu entirely, so Edit, Hide, Minimize, Full
  Screen and other standard items must be listed there; without Edit, Cmd+C/V/Z stop working in
  inputs. Custom items send `menu-action` events handled by `hooks/useMenuActions.ts`. Shortcuts
  are defined only on the menu; the front end does not listen for keys. Three exceptions, for
  keys that cannot be accelerators without breaking text editing: the note marquee (see "Human
  journal"), arrow keys in the sidebar period and project lists (`components/sidebar/ReportList.tsx`
  with `listStep.ts`, and `components/sidebar/ProjectsSection.tsx` with `projectTree.ts`), handled
  only on the focused `.days-list`, which a row click focuses because WebKit does not focus clicked
  buttons, and the arrow keys on the year in review's
  focused `.year-scroll` (`cardKeyStep` in `yearLayout.ts`), focused when the page opens and on
  a click. View → Next Card / Previous Card are enabled
  only while the year in review is open (`set_year_card_keys`); the state lives in a static in
  `menu.rs` so rebuilding the menu for new labels keeps it.
- **Year in review:** the numbers are `aj_core::stats::YearStats` (pure `compute_year_stats`,
  sharing the statistics helpers in `stats/mod.rs`); only included slices count, and per-project
  lines come from `Store::stats_project_tool_aggregates`. Build the months chart from the daily
  union and each project's monthly totals. Parallel projects can overlap, so their minutes
  cannot give the overall total. The page (`components/year/`,
  `styles/year.css`) replaces the sidebar and main area; its card colours are `color-mix()` of
  theme variables chosen with `light-dark()`, so a new theme needs nothing for it. Two WebKit
  traps, both invisible in Chrome: IntersectionObserver with the scroll box as root stops firing
  after scrolling (the current card is read from `scrollTop`), and a fading card loses parts of
  its paint when its layer is dropped (hence `will-change`). The seal with the
  year's sexagenary name shows in every theme when the interface locale has stems and branches
  (Chinese does, English leaves them empty); `YearSeal` in `YearFrame.tsx`.
  - The narrative is `aj_report::yearly` (a `yearly` report, no schema change): `inputs` reads
    the months' sections through `layered::sections`, `checks` parses both steps' JSON and holds
    the draft to levels, limits and anchors, `narrative` writes the Markdown and reads it back
    (`yearly::read`; the app gets parts, never Markdown to parse), `motto` asks for another
    motto. Headings, level marks and month names come from `[yearly]` in `locale.toml`; the
    parser relies on them, so keep them distinct. Month anchors `[#M2026-04.P3]` are in
    `anchors.rs`. The manifest is the shared one plus each project's review, written without
    serde `flatten` (it cannot read the integer keys of `slices` back). Opening a cited month
    scrolls the monthly report to the project through `data-section` on each section card
    (`components/report/sectionFocus.ts`).
  - `useYearView` tracks page and history requests independently. Invalidate history on year
    changes, closing history and generation so late responses cannot reopen it.
  - Version history is the reports' `components/report/VersionHistory.tsx`, fed by
    `get_year_versions` (raw Markdown with project names put back, like Copy). Save as image is
    a `WKWebView` snapshot (`app/src-tauri/src/snapshot.rs`) of the `.year-scroll` box, taken
    in CSS pixels; `snapshotWidth` makes WebKit repaint at 2x or more instead of upscaling, so
    keep it when touching the snapshot. The dots are hidden by `is-capturing` during it.
- **Themes:** a theme is a block of variables in `styles/tokens.css` plus an entry in `themes.ts`
  and a subtitle in each locale. Every family has exactly one light and one dark member
  (`themeFamilies` throws otherwise), because "Auto" in settings switches between them with the
  system appearance (`appliedTheme`, pure; `useAppearance` stores the chosen theme and the
  follow-system flag separately). Shape and chrome are tokens too, so a theme can change them
  without touching other styles: block corner radii are `var(--r-N)` / `var(--r-pill)`
  (never a literal), section labels read `--label-*`, report headings `--heading-font`, the
  selected sidebar row `--selected-mark`. Themes are solid colours only: no textures or
  patterns behind any surface. Classic 98 shares its bevel tokens across both modes.
  The `data-corners` override follows all themes in `tokens.css`. Use radius tokens even for
  small blocks so Square can flatten them. Keep circular indicators at 50%.
  Keep Classic 98 control styles scoped in `styles/classic.css` and leave native window chrome alone.
- **App icons:** candidates are in `app/src-tauri/app-icons/`; add a PNG and register it in
  `ICONS` in `app_icon.rs`.
- **Search:** no index; plain `LIKE` scans (the spec says when to switch to FTS5).
  `aj-store/src/search.rs` only produces candidates, term splitting and snippets are in
  `aj_core::search`, the report layer and anchor back-references in `aj_report::search`. Matching
  is case-insensitive for ASCII only, like SQLite `LIKE`, so snippet byte offsets line up.
- **Languages:** interface language and report language are separate settings. Report languages
  are registered in `aj_report::lang`; text the program writes into reports is in
  `prompts/<language>/locale.toml`. Prompt hashes exclude the output language instruction; the
  language is stored separately on report versions, and caches (`slice_digests`, `digest_chunks`,
  `project_briefs`) keep one row per language, so a report in one language never replaces the
  other's. Interface strings are in `app/src/locales/`: `en.ts` is the source of keys, so add a
  string there first and then to the other languages (`zh-Hans.ts` ends with `satisfies
  Messages`, so a missing key fails to compile).
  Components use `useT()`; dates and weekdays use the `Intl`-based helpers in `i18n.tsx`.
- **Names and the About page:** the app is 兰台 / Lantai (`productName` in `tauri.conf.json` and
  `macos/*.lproj/InfoPlist.strings`). The internal crate prefix `aj-`, the `aj` command and `AJ_*`
  variables keep their names for now. The About text is `app/src/content/about.<language>.md` (the
  two languages correspond section by section). It is justified, and every paragraph's last line
  must be at least half the width: `hooks/useFullLastLines.ts` adjusts letter spacing (Chinese) or
  word spacing (English) within limits; paragraphs it cannot fix need different wording. The page
  has a fixed width (584 px); measure in WebKit after changing the text.
- **Active time** summed across sessions always takes the union of intervals
  (`aj_core::slice::union_minutes`), never the sum of slices' `active_minutes`, or parallel
  sessions count twice. The sidebar's date list and `aj days` use
  `aj_core::overview::day_overviews`; the store's `day_counts` has no active time for that reason.
- **Slice conditions in SQL** (included in reports, effective project, unassigned) are written
  once in `aj-store/src/sql.rs` and mirror `SliceRow::is_ignored` and `effective_project`;
  change both together. `Store::project_summaries` counts over every slice; use
  `Store::projects` or `project_names` when only names are needed.
- **Stored states** (turn item type, slice ignore state, assignment and suggestion source, report status and
  origin, note position) are enums made by `stored_enum!` in `aj-store/src/states.rs`; they
  read and write their text through `ToSql` / `FromSql`, and text a build does not know fails
  to read. A new value is therefore a user-facing schema change (older builds cannot read it):
  raise it with the owner first. SQL that compares against a value spells the text out; the test
  in `states.rs` keeps the fragments in `sql.rs` in step. The front end still receives the text.

## Conventions

- **Languages in the repository:**
  - Source code contains no Chinese: identifiers, comments, strings (CLI output, errors, test
    data) are English. Exceptions are product content: interface language files
    (`app/src/locales/*.ts`), the About pages (`app/src/content/about.*.md`) and prompts.
  - Documentation is in English (`docs/`, this file, `CHANGELOG.md`). The README exists in English
    (`README.md`) and Chinese (`README.zh-CN.md`); they correspond section by section, link to each
    other, and match the website. Change both together.
  - Commit messages are in English.
  - `fixtures/` session samples are data and may contain any language.
- **Prompts** are product content, per language in `crates/aj-report/prompts/<language>/*.md`
  (the system prompt `prompts/system.md` is a single English file), included with `include_str!`.
  When changing one language's prompt structure, change the others too (tests check that files and
  placeholders match).
- **README screenshots** `docs/images/demo-{light,dark}.png` come from the website's demo with
  made-up data (headless Chrome rendering only `#lantai-demo`, 2× resolution, transparent
  background), never from real sessions. Retake them when the demo changes noticeably.
- **Website demo:** after any change to the app's interface (layout, labels, controls, flows),
  check whether the website's interactive demo (`website/assets/demo*.js`, `demo*.css`, both
  pages) still matches, and update it by hand if not; it shares no code with `app/` (see
  [docs/WEBSITE.md](docs/WEBSITE.md), "The interactive demo").
- **Website deployment:** keep the Pages upload and publish steps in separate jobs. The publish
  job waits for the upload job to avoid querying artifact metadata before it becomes visible
  (see [docs/WEBSITE.md](docs/WEBSITE.md), "Deployment").
- **Design first:** change [docs/SPEC.md](docs/SPEC.md) before the code. Reference spec sections
  by title (`docs/SPEC.md, "Distribution"`), not by number.
- **Adapters** need fixtures and golden tests for their parsing behaviour.
- **Versioning** (details in [docs/RELEASING.md](docs/RELEASING.md)): semantic versioning, single
  source in `[workspace.package] version` of the root `Cargo.toml` (`tauri.conf.json` and
  `package.json` carry none). Before 1.0 a release bumps the patch number by default, even with
  new features or breaking changes; the minor number moves only when the owner chooses. When the
  owner asks for a release, propose two or three candidate versions with reasons and a
  recommendation, and let the owner pick. Never edit the version by hand; release with
  `scripts/release.sh <version>`. User-visible changes add an entry under `## [Unreleased]` in
  `CHANGELOG.md`; bumping `IR_VERSION` or `SCHEMA_VERSION` updates that section's "IR x · Schema
  y" line and adds what users must do under Breaking.
- **Before committing:** `cargo fmt --all`, `cargo clippy --workspace --all-targets` (no
  warnings), `cargo test --workspace`; for front-end changes also `npx tsc --noEmit` and
  `npm test` in `app/`.
- **Front-end tests** (vitest, `*.test.ts` next to the code) cover pure logic only, no
  components and no end-to-end runs: note placement and copying (`components/human/layout.ts`,
  `journalMarkdown.ts`, shared data in `fixture.ts` and `testing.ts`), where dragged notes land
  (`components/human/noteDrop.ts`, kept apart from the DOM work in `hooks/useNoteDrag.ts` for
  this), assignment menus (`projectOptions.ts`), project page ranges
  (`components/project/projectRange.ts`), stepping through the sidebar lists
  (`components/sidebar/listStep.ts`), which rows to check for and mark as out of date
  (`components/sidebar/staleReports.ts`), theme families and Auto (`themes.ts`) and which generation
  warnings show (`components/report/generationWarnings.ts`), the year in review's layout
  (`components/year/yearLayout.ts`), how far its generation has come
  (`components/year/yearProgress.ts`) and IME key detection (`dom.ts`). Logic worth a test moves into a pure module first.
- **Tauri commands** that touch the database or call a model are `#[tauri::command(async)]` or
  `async fn`: synchronous commands run on the main thread in Tauri v2, and a query or a wait on the
  write lock (`busy_timeout` of 15 seconds) would freeze the UI. Only commands that need the main
  thread (windows, Dock icon) stay synchronous. Commands return `CmdResult<T>`
  (`app/src-tauri/src/error.rs`): `?` works on `anyhow` results and on message strings, and the
  error reaches the front end as a string with its cause chain.

## Commands

```bash
cargo test --workspace                 # all tests
cargo build --release                  # target/release/aj
UPDATE_GOLDEN=1 cargo test -p aj-adapter-claude --test golden   # rewrite expected output (review the diff first)
```

Keep debugging data out of the real database with these variables. An `AJ_*_ROOT` variable
replaces every folder of that agent, including folders added in `config.toml` (`[agents.<key>]
roots`, `include_default`), so debugging never reads the user's configured folders:

- `AJ_DATA_DIR`: data directory (default: `lantai` in the system's application data directory)
- `AJ_CLAUDE_ROOT`: Claude Code sessions (default `~/.claude/projects`)
- `AJ_CODEX_ROOT`: Codex sessions (default: both `~/.codex/sessions` and
  `~/.codex/archived_sessions`; when set, only this folder)
- `AJ_ANTIGRAVITY_ROOT`: Antigravity sessions (default: both `~/.gemini/antigravity/brain` and
  `~/.gemini/antigravity-ide/brain`; when set, only this folder)
- `AJ_DSH_ROOT`: DeepSeek Harness sessions (default `~/.dsh/sessions`)
- `AJ_WORKBUDDY_ROOT`: WorkBuddy sessions (default `~/.workbuddy/projects`)
- `AJ_OPENCODE_ROOT`: the folder containing `opencode.db` (default `$XDG_DATA_HOME/opencode`, else
  `~/.local/share/opencode`, also on macOS)
- `AJ_MODEL`: model alias for generating reports (a `[models.*]` name in `config.toml`)
- `AJ_KEYSTORE=file`: store keys in `secrets.toml` in the data directory (tests and debugging,
  avoids the keychain)

Providers and model aliases are configured in `<data dir>/config.toml` (format at the top of
`crates/aj-report/src/config/mod.rs`); keys are entered in the settings page. `aj models --test`
checks connectivity. `aj report daily --dry-run` prints the material that would be sent without
calling a model, which is handy for debugging dehydration.
