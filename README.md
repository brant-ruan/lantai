<div align="center">

<img src="app/src-tauri/icons/128x128@2x.png" width="112" alt="Lantai app icon">

# Lantai <sub><sup>兰台</sup></sub>

**Your agents keep the record. You keep the meaning.**

Lantai reads the sessions your agents leave on your machine and drafts daily, weekly, monthly and quarterly reports,<br>
every point linked to its conversation. Beside them, you write what no session holds.

[![License: MIT or Apache-2.0](https://img.shields.io/badge/license-MIT%20%7C%20Apache--2.0-1f2d45?style=flat-square)](#license)
[![Platform: macOS](https://img.shields.io/badge/platform-macOS-1f2d45?style=flat-square&logo=apple&logoColor=white)](#get-started)
[![Built with Rust and Tauri](https://img.shields.io/badge/built%20with-Rust%20·%20Tauri-1f2d45?style=flat-square&logo=rust&logoColor=white)](#architecture)
[![Status: beta](https://img.shields.io/badge/status-beta-f2bf6c?style=flat-square)](#versioning)

[Website](https://lantai.wohin.me) · [Get started](#get-started) · [Changelog](CHANGELOG.md) · [Design spec](docs/SPEC.md) · [Roadmap](docs/ROADMAP.md) · **English** | [简体中文](README.zh-CN.md)

</div>

> [!NOTE]
> **Lantai is in beta.** Until 1.0, an update may bring breaking changes, such as a new database format. See [Updating](#updating) before you install a new version.

<br>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/demo-dark.png">
    <img src="docs/images/demo-light.png" width="920" alt="The Lantai desktop app showing a daily report grouped by project: the agent's points carry anchors such as [#S45.T3], and notes written by a person sit beside them in purple">
  </picture>
  <br>
  <sub>The daily view, shown with made-up data. Try the <a href="https://lantai.wohin.me">interactive demo</a> on the website.</sub>
</p>

---

## Why

Much of our work now goes to agents. We explain the problem, an agent gets it done, and by evening the day's work lives in a dozen conversations. What changed, why, and where things got stuck are all in there, and almost none of it is in your commits.

But some of the day is in no session at all: the work you did elsewhere, whether things really worked out, what you made of it.

Lantai keeps both in one journal. The agent drafts; you write.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/two-hands-dark.svg">
    <img src="docs/images/two-hands-light.svg" width="520" alt="An abstract journal page: even blue lines with anchor dots written by the agent, and hand-drawn purple strokes from a person, a note at the top, an underline, a circled anchor, comments in the margin and a note at the bottom">
  </picture>
</p>

## Two hands, one journal

| The agent writes | You write |
| :--- | :--- |
| What happened in the sessions: what was built, what changed, where it got stuck | What happened outside them: the meeting, the test on a real phone, the decision made on a walk |
| Every point anchored to the turn it came from, checked by the program | Whether it worked, and what comes next |
| A fresh draft whenever you regenerate or update | Comments on any of the agent's points, and thoughts about the day |

Your writing lives in its own layer. Regenerating or updating a report never touches it; your edits to the agent's text are marked, and the original is a hover away. A switch shows both hands, only the agent's or only yours.

What you can write: a **note on the day**, a **note on a project** at the top or bottom of its section, a **comment** on one of the agent's points, and **project notes** for background and plans. Notes are an outline: nest them, fold them, drag them around.

## How it works

Writing the journal is meant to be a short evening ritual, not a one-click black box.

<table>
<tr>
<td width="33%" valign="top">

**① Gather**

Lantai reads sessions incrementally and splits them by day. Review project suggestions or drag to select rows. Batch assignments set each session’s project. Ignore applies only to selected rows.

</td>
<td width="33%" valign="top">

**② Draft**

Daily and weekly reports share cached session digests. You can write a weekly report without daily reports. Calendar months use weekly reports for full weeks and daily slice digests for partial weeks. Quarters use monthly reports.

</td>
<td width="33%" valign="top">

**③ Write**

Add what only you know beside the draft. You can write before anything is generated, too.

</td>
</tr>
</table>

```mermaid
flowchart LR
  A["Agent session files"] -->|adapters| B["Unified IR<br/>(SQLite)"]
  B --> C["Daily slices<br/>+ projects"]
  C -->|redact · digest| D["Cached digests"]
  D --> E["Daily report"]
  D --> F["Weekly report"]
  F --> G["Monthly report"]
  G --> Q["Quarterly report"]
  G --> Y["Year in review"]
  H["Your notes"] -.- E
  H -.- F
  H -.- G
  H -.- Q
```

## Features

<table>
<tr>
<td width="50%" valign="top">

### You sort, the model drafts
Group projects in collapsible categories and give them emoji. Rules can suggest a project or assign sessions automatically. You decide which model suggestions to accept.

</td>
<td width="50%" valign="top">

### Every point is traceable
Conclusions carry anchors like `[#S12.T5]` that open the exact turn they came from. Every anchor is validated by the program, and any the model made up is dropped.

</td>
</tr>
<tr>
<td valign="top">

### Your notes survive every rewrite
**Update** keeps your notes and copies unchanged sections word for word. When a section changes, the model sees your edits and is asked to preserve those the new material supports.

</td>
<td valign="top">

### Daily to a year in review
Weekly reports cluster each project's week into a few threads of work; monthly reports build on the weekly ones, and quarterly reports on the monthly ones. At the year's end, the year in review sets the year out as one volume: the year in numbers, then its chapters and a portrait of each key project, written from the monthly reports. Compare and restore versions, copy the review as Markdown, or save the current card as a PNG. The project view rolls any project up by day, week, month or quarter, notes included.

</td>
</tr>
<tr>
<td valign="top">

### Search reports and sessions at once
One box finds when and in which project you did something, and the exact command, error or sentence in the sessions. A turn a report cites links back to that report. Search finds follow-ups in the same turn in Claude Code, Codex and DeepSeek Harness. After upgrading, scan with Claude Code enabled to recover follow-ups from available logs. Previously scanned Codex and DeepSeek Harness turns keep their original boundaries. Search runs locally without a model.

</td>
<td valign="top">

### A dashboard of your work
Active hours with parallel sessions counted once, streaks, the kinds of tools your agents reach for, your hourly rhythm, and token usage by model with the cache hit rate.

</td>
</tr>
</table>

## Supported agents

Lantai reads the sessions of these agents:

| | Agent | Reads sessions from |
| :-: | :--- | :--- |
| <img src="website/assets/agents/claudecode.svg" width="20" alt=""> | **Claude Code** | `~/.claude/projects` |
| <img src="website/assets/agents/codex.svg" width="20" alt=""> | **Codex CLI** | `~/.codex/sessions`, `~/.codex/archived_sessions` |
| <img src="website/assets/agents/antigravity.svg" width="20" alt=""> | **Antigravity** | `~/.gemini/antigravity/brain`, `~/.gemini/antigravity-ide/brain` |
| <img src="website/assets/agents/deepseek.svg" width="20" alt=""> | **DeepSeek Harness** | `~/.dsh/sessions` |
| <img src="website/assets/agents/workbuddy.svg" width="20" alt=""> | **WorkBuddy** | `~/.workbuddy/projects` |
| <img src="website/assets/agents/opencode.svg" width="20" alt=""> | **OpenCode** | `~/.local/share/opencode/opencode.db` (1.x storage; 2.x not yet) |

- **Turning agents on.** Claude Code is on by default. Turn the others on in **Settings → Agents**, which shows whether each agent was found on your machine and whether its data is in a version Lantai reads.
- **Sessions somewhere else** (a moved home folder, a synced drive, `CLAUDE_CONFIG_DIR` or `CODEX_HOME`): add the folder in the same place. Lantai checks it with that agent's reader first, asks before adding a folder that doesn't look like the agent's sessions, and refuses folders that keep credentials next to sessions, such as your home folder or `~/.dsh`. Added folders are read along with the defaults unless you turn the defaults off.
- **Sessions kept by other apps.** Some apps keep an agent's sessions in a folder of their own; Orca, for example, keeps Antigravity's. Under **Sessions in other apps** in the same place, **Find folders** looks for the ones Lantai knows, checks each with the agent's reader and adds only the ones you choose.
- **Forked sessions are counted once.** When a new session copies earlier turns from another, Lantai counts that work once, under the original session. The new session's details show where the shared turns came from and open the original turn.
- **Read only.** Lantai never changes these folders. OpenCode keeps its sessions in a database, so Lantai copies it into its own cache and reads the copy.

## Models for writing reports

Lantai includes no model. Reports are written by one you add:

| | Option | What you need | Redacted session text goes to |
| :-: | :--- | :--- | :--- |
| | **OpenAI-compatible API** | A base URL and, for hosted services, a key | That provider, or nowhere if it is a local server such as Ollama or LM Studio |
| <img src="website/assets/agents/claudecode.svg" width="20" alt=""> | **Claude Code** | `claude` installed and signed in | Wherever your Claude Code sends requests |
| <img src="website/assets/agents/codex.svg" width="20" alt=""> | **Codex CLI** | `codex` installed and signed in | OpenAI, under your Codex sign-in |

**Setting one up.** Open **Settings → Models**. **Find tools** looks for `claude` and `codex` on your login shell's `PATH` (it runs only `--version`; **Test** checks the sign-in). **Add provider** takes a base URL and key, and fetches the provider's model list. Give the models you use an alias; the first one you add becomes the default. An alias can set a reasoning effort, and an OpenAI-compatible one a temperature (0 to 2); left blank, the provider's default applies. Claude Code offers its shorthands (`fable`, `opus`, `sonnet`, `haiku`), and Codex the models in its picker. Keys go to the macOS Keychain under the service `lantai`.

**Settings → Models → Reuse digests across models** is off by default. Turn it on to keep valid session digests and task clusters when switching models. The app and `aj` share this setting. Use **Refresh** in the session drawer to redo one slice with the selected model. A successful refresh replaces the digest for that language. If it fails, the previous digest stays available.

<details>
<summary><b>How agent CLIs are kept sealed</b></summary>

Not every CLI can switch all of its tools off, so each runs with the fewest tools it allows. Lantai uses a CLI only when the call leaves no session behind and nothing left can run commands, change files or go online. Checked in December 2026:

| CLI | Version | How Lantai runs it | Tools still declared | Session |
| :--- | :--- | :--- | :--- | :--- |
| Claude Code | 2.1 | `claude -p --tools "" --strict-mcp-config`, no skills, commands or hooks | none | not saved |
| Codex CLI | 0.174 | `codex exec --ephemeral`, 23 features off, read-only sandbox, never approves | Codex's current models: `exec` (fails, its host is off) and the functions nested under it, such as MCP resources (no server is configured), `wait`, and with GPT-6.2 `send_message_to_user_async`. Other models: `apply_patch` (the read-only sandbox stops it). | not saved |
| Antigravity | 1.4 | not used: its tools cannot be turned off | | kept |
| OpenCode | 1.18 | not used: every run is stored | | kept |

With Claude Code, no MCP server is loaded (neither yours nor claude.ai connectors) and your hooks do not run; the rest of `~/.claude/settings.json` is still read, since it can hold sign-in and environment settings. With Codex, the request still carries your global `~/.codex/AGENTS.md` and Codex's list of skills, and `~/.codex/config.toml` is ignored (MCP servers, profiles, custom providers). If a Codex update renames a feature Lantai turns off, generation stops with Codex's error rather than running with that tool back on; update Lantai then. The exact commands are in [docs/SPEC.md](docs/SPEC.md#agent-clis).

</details>

## Privacy

Agent logs hold private code, file paths and sometimes secrets. Lantai treats them that way.

| | |
| :--- | :--- |
| 🔒 **Read-only, always** | Lantai never writes, moves or deletes anything in your agents' data folders, including folders you add yourself. Where those folders also hold credentials, it reads only the session files. |
| 🧹 **Redacted twice** | Keys, tokens, private-key blocks and `.env`-style values are scrubbed before anything reaches the local database, and again before any text is sent to a model. |
| 🔑 **Keys in the Keychain** | API keys live in the macOS Keychain, never in config files, the database or logs. Git remotes are stored as `host/owner/repo`, so tokens embedded in URLs are never kept. |
| 🧪 **Sealed generation** | The model writes reports with every tool that could run commands, change files or go online turned off, and no session is saved. Instructions hidden inside a session are treated as plain text, never as commands. [How agent CLIs are sealed](#models-for-writing-reports). |
| 🖥️ **You choose where text goes** | Redacted session text goes only to the model you add. With a local model, nothing leaves your computer. |
| 🚫 **No account, no telemetry** | No sign-up, no cloud sync, no analytics. Everything lives in a local SQLite database, and the session data in it can be rebuilt from your agents' logs at any time. |
| 🌐 **Online only when asked** | Besides your model, Lantai connects to nothing. Checking for updates is off unless you turn it on (or pick **Check for Updates…**); it then asks GitHub for the release list, sends only its version number, and never downloads anything. |

## Get started

**Requirements:** macOS 11 or later, on Apple silicon or Intel, and one of the [models above](#models-for-writing-reports).

### Install

1. Download the `.dmg` from the [latest release](https://github.com/brant-ruan/lantai/releases/latest), open it and drag **Lantai** into **Applications**.
2. Open Lantai. It is not signed with an Apple Developer ID yet, so macOS blocks it the first time. Go to **System Settings → Privacy & Security**, find the message about Lantai and click **Open Anyway**. (Or run `xattr -dr com.apple.quarantine /Applications/Lantai.app` in a terminal.)

<details>
<summary><b>Build it from source instead</b></summary>

You need [Rust](https://rustup.rs) stable and [Node.js](https://nodejs.org).

```bash
git clone https://github.com/brant-ruan/lantai.git
cd lantai/app
npm install
npm run build:app        # produces build/Lantai.app
```

For development with hot reload, run `npm run tauri dev` instead.

</details>

### Your first report

1. **Choose agents** in **Settings → Agents** ([details](#supported-agents)).
2. **Scan.** Click **Scan** in the sidebar. The first scan reads sessions from the last 90 days.
3. **Add a model** in **Settings → Models** ([details](#models-for-writing-reports)).
4. **Sort the day.** Pick a day in the sidebar. Assign each session to a project from its row (**New project…** creates one), and **Ignore** what doesn't belong in a report. When you assign a session, Lantai offers a rule for its folder, so later sessions there are suggested or filed for you.
5. **Generate.** Click **Generate**, then add what only you know beside the draft.

> [!TIP]
> Lantai opens each session's project folder only to find its Git repository. If your projects live in Documents, Desktop, Downloads or iCloud Drive, macOS asks once for access. Saying no is fine: those sessions just can't be matched by repository rules.

### Command line

The app includes the same engine as a command-line tool, `aj`. Install it in **Settings → System → Command-line tool**: this links `~/.local/bin/aj` to the app, with no administrator password. If `~/.local/bin` is not on your `PATH` yet, add this line to `~/.zshrc` and open a new terminal:

```bash
export PATH="$HOME/.local/bin:$PATH"
```

```bash
aj scan              # ingest new sessions
aj sessions          # today's sessions, grouped by project
aj models --find     # agent CLIs on this Mac; `--add claude` or `--add codex` adds one
aj report daily      # write today's report
```

<details>
<summary><b>All commands</b></summary>

```text
aj scan                          Scan sessions incrementally and ingest them
aj reslice                       Recompute daily slices after changing the day boundary
aj days                          List recent days that have activity
aj year [2026]                   Print the year in numbers
aj sessions [--date 2026-11-16]  List the slices of a day, grouped by project
aj show <session | S12>          Replay a session or slice in the terminal
aj digest S12 [--lang en]        Show what is sent to the model and the cached digest
aj search <terms...> [--layer reports|sessions] [--project ...] [--agent ...]   Search reports and session text
aj note <session> "text"         Attach a one-line note (highest priority in reports)
aj ignore | include <session>    Exclude a session from reports, or bring it back
aj project new <name> [--path dir] [--remote repo] [--regex re] [--auto]
aj project list | candidates | rename | describe | archive | unarchive | delete
aj rule list | add | rm | auto   Manage assignment rules (--auto files without asking)
aj accept [--date ...] [--all]   Accept assignment suggestions
aj assign <project|none> <session...>   Assign by hand; target S12 to change one day only
aj unassign <session...>         Remove a manual assignment
aj report daily   [--date ...]  [--update] [--prompt name] [--model alias] [--dry-run]
aj report weekly  [--week 2026-W47 | --date ...] [--update]
aj report monthly [--month 2026-11 | --date ...] [--update]
aj report quarterly [--quarter 2026-Q4 | --date ...] [--update]
aj report yearly  [--year 2026] [--update] [--motto]   Write the year in review from the monthly reports
aj report history | show         List and print saved report versions (--year for the year in review)
aj prompt list | show | new | edit | rename | delete | default
aj export [--session <prefix>]   Export sessions in the IR exchange format
aj models [--test] [--find]      List model aliases, test them, or find agent CLIs (--add claude|codex)
aj migrate                       Back up and upgrade data left by an older Lantai
aj doctor                        Show the parsing health of each source and its folders
```

Run `aj <command> --help` for every option.

</details>

### Shape the prompts

The prompt decides a report's structure, length and tone. Built-in prompts for daily, weekly, monthly and quarterly reports and the year in review can be edited in **Settings → Prompts**, or kept as several variants on the command line (`aj prompt new mine --from standard`, then `aj prompt default mine`). Anchor rules and the "stick to the material" instructions are appended by the program, so editing a prompt can't break traceability. The program's own prompts (digests, task clusters, the report rules, the year in review's project reviews and rules) are listed read only below them, and `aj prompt show --internal digest` prints one. Each version records its prompt. Changing the writing prompt lets you reuse cached digests. Weekly, monthly and quarterly reports still need a writing request per project.

### Settings file

Agents, models, the day boundary and character budgets are kept in `config.toml` in the [data folder](#your-data). The settings pages write it, and you can edit it by hand.

<details>
<summary><b>An example <code>config.toml</code></b></summary>

```toml
default_model = "local"            # alias used when none is chosen

[providers.ollama]                 # any OpenAI-compatible endpoint
type = "openai_compat"
base_url = "http://localhost:11434/v1"

[models.local]                     # alias = provider + model id + options
provider = "ollama"
model = "qwen3:32b"
# reasoning_effort = "high"        # optional; values depend on the server
# temperature = 0.3                # optional, 0–2; OpenAI-compatible providers only

[providers.claude]                 # the Claude Code CLI (what Find tools adds)
type = "claude_cli"                # "codex_cli" for Codex CLI
binary = "/Users/you/.local/bin/claude"

[models."Claude Code"]             # no model id: the CLI's own default
provider = "claude"
# reasoning_effort = "high"        # optional: low, medium, high, xhigh or max

[agents.codex]                     # which agents to scan (default: Claude Code only)
enabled = true
# roots = ["/Volumes/Work/codex/sessions"]  # optional; more session folders
# include_default = false          # optional; read only `roots`, not ~/.codex

[slicing]
day_boundary_hour = 0              # 0–12; work before this hour counts towards the previous day

[generation]
reuse_across_models = false        # set to true to reuse valid digests and clusters across models

[budgets]                          # character budgets; tune to your model's context window
chunk_chars = 40000                # longest record in one digest request
stage2_chars = 60000               # most material in one report request
```

The full reference is at the top of [`crates/aj-report/src/config/mod.rs`](crates/aj-report/src/config/mod.rs).

</details>

## Your data

Everything lives in `~/Library/Application Support/lantai` (or `--data-dir` / `AJ_DATA_DIR`): the database `journal.sqlite`, the settings `config.toml` and a cache. Sessions in the database can always be rebuilt from your agents' logs; your projects, rules, prompts, reports, edits and notes exist only there.

- **Back up and restore** in **Settings → System**. A backup is one zip file with the database and settings; API keys stay in the Keychain and are not included. Restoring first keeps a copy of what it replaces.
- **Getting the data out:** reports export as Markdown; `aj export` writes the sessions in the exchange format of Lantai's versioned intermediate representation (JSON lines), described in [docs/SPEC.md](docs/SPEC.md).
- **Uninstalling:** delete the app, the folder above and `~/.local/bin/aj` if you installed the command-line tool, and remove the `lantai` items in Keychain Access.

### Updating

Updates are manual for now: download the new `.dmg` and, since it is unsigned, click **Open Anyway** once more. To hear about new versions, turn on update checks in **Settings → System** or use **Check for Updates…** in the app menu.

During the beta, read the release's **Breaking** section in the [changelog](CHANGELOG.md) first. When a new version changes the database format, Lantai asks before upgrading your data and first saves a backup (the same zip as a manual one) to `backups/` in the data folder, or a folder you choose. To go back to the older version, restore that backup there. On the command line, `aj migrate` does the same.

## Architecture

Lantai is a Rust workspace with a thin Tauri + React shell. Each agent's log format is handled by its own adapter and parsed into one versioned intermediate representation (IR), so everything above works the same whichever agent you used. The crates, what each does and how they depend on each other are in [docs/SPEC.md](docs/SPEC.md), "Architecture".

- [docs/SPEC.md](docs/SPEC.md): the design, including the IR, storage, the report pipeline and privacy
- [docs/ADAPTERS.md](docs/ADAPTERS.md): each agent's session format, and how to add an adapter
- [docs/ROADMAP.md](docs/ROADMAP.md): what comes next, and what was set aside and why
- [docs/RELEASING.md](docs/RELEASING.md): versioning and releases

## Versioning

Lantai follows [Semantic Versioning](https://semver.org), and releases are tagged `vX.Y.Z`. Until `1.0.0`, any release may contain breaking changes, a patch release too; the [changelog](CHANGELOG.md) lists them under **Breaking**. See [docs/RELEASING.md](docs/RELEASING.md) for the policy and release steps.

## Why I built it

Agents can produce excellent results for us, but they can't live the day for us. A record of this new way of working may be of little use to the agents, and of little use to the projects. But to us, as people, it matters. Looking back over the days, weeks and months, you see how much you got done working alongside agents, including things you never thought you could do. That meaning is yours.

Lantai is also an experiment in how people and agents work together, and how they keep a record together. If you have thoughts on where the line should be, [start a discussion](https://github.com/brant-ruan/lantai/discussions).

**Why "Lantai"?** Lantai (兰台) was where the Han dynasty court kept its books and archives; the historian Ban Gu worked there, collating texts and compiling the history of his age. *Lan* (兰) is the orchid: quiet and understated, with a fragrance of its own. Gathering each day's scattered work, putting it in order and filing it away is exactly what this app sets out to do.

## Contributing

Issues and pull requests are welcome, with one caveat: for now I'm focused on the existing [roadmap](docs/ROADMAP.md), so I can't promise a timely review or that a pull request will be merged. Before you start:

- **Bugs** go in [issues](https://github.com/brant-ruan/lantai/issues), **ideas and questions** in [Discussions](https://github.com/brant-ruan/lantai/discussions), and **privacy or security problems** go privately through [SECURITY.md](SECURITY.md). Please don't paste session content, reports or keys: issues are public.
- For anything larger than a small fix, start a discussion first, so we can agree it fits before you put in the work.
- [AGENTS.md](AGENTS.md) describes the conventions and hard constraints (read-only sources, privacy rules, layering). It is written for coding agents and works just as well for people. [docs/SPEC.md](docs/SPEC.md) is the single source of truth for the design; change it before changing behavior. To support another agent, start with [docs/ADAPTERS.md](docs/ADAPTERS.md).
- Run `cargo fmt --all`, `cargo clippy --workspace --all-targets` and `cargo test --workspace` before sending a change. Never commit real session content: fixtures must be redacted.

## Sponsor

Lantai is free and open source. If it helps you keep a record of your work, you can support its development through [GitHub Sponsors](https://github.com/sponsors/brant-ruan) or [Afdian](https://afdian.com/a/bonan) (WeChat Pay and Alipay, any amount).

## License

Licensed under either of [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option. Unless you explicitly state otherwise, any contribution you intentionally submit for inclusion in this project, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.

<br>

<div align="center">
<sub>Claude Code, Codex CLI, Antigravity, DeepSeek Harness, WorkBuddy and OpenCode are the property of their respective owners; Lantai is not affiliated with them. Agent icons from <a href="website/assets/agents/LICENSE">Lobe Icons</a> (MIT).</sub>
</div>
