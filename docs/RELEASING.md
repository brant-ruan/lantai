# Versioning and releases

## Semantic versioning

Lantai uses [Semantic Versioning 2.0](https://semver.org/) (`MAJOR.MINOR.PATCH`), not date-based
versions:

1. **Tooling expects it:** Cargo crate versions, Tauri's `version` and, later, the updater plugin
   all compare SemVer.
2. **Lantai has contracts:** the IR, the database, `config.toml` and the `aj` CLI are interfaces.
   From `1.0.0` on, the version number tells users whether an upgrade can break their data or
   scripts; before it, the changelog does (see below). A date would only say when it shipped.
3. **Releases follow features, not a calendar.** Dates are in the changelog and on Git tags.

## Rules before 1.0

Nothing is promised stable before `1.0.0`, and `1.0.0` needs thorough preparation, so from
`0.9` on the minor number moves slowly:

- **Patch by default.** A release normally bumps only the patch number (`0.9.0` → `0.9.1`),
  whether it brings fixes, new features or breaking changes. Patch numbers go past 9 (`0.9.10`).
- **Minor only when the owner chooses it,** for example to mark a milestone.
- **The owner picks the number.** When the owner asks for a release, the agent proposes two or
  three candidate versions, each with a short reason (what the release contains, whether it has
  breaking changes), says which it recommends, and waits for the owner's choice before running
  `scripts/release.sh`. The agent never picks the number alone.

The version number therefore does not signal breaking changes before `1.0.0`; the changelog does.
Breaking changes (a new `SCHEMA_VERSION`, a new IR version, a `config.toml` format change, a
renamed or removed CLI argument) are listed under **Breaking** with what users must do, and the
app's update check asks users to read the notes and back up first when a newer release has that
section (`docs/SPEC.md`, "Distribution"). They are decided case by case by the project owner,
never by default (no "delete the database and rescan"); see the second principle in `AGENTS.md`.

`1.0.0` comes when the IR, database and configuration formats have migrations and a compatibility
promise.

## Where the version lives

The single source is `[workspace.package] version` in the root `Cargo.toml`.

- Every crate uses `version.workspace = true`.
- `app/src-tauri/tauri.conf.json` has no `version`; Tauri falls back to Cargo's (the bundled
  `Info.plist` is correct).
- `app/package.json` is private and has no `version`.
- Shown by `aj --version` and in Settings → About.

Internal formats have their own versions, independent of the app version; each changelog section
states the values at the time:

| Name | Where | Form |
| :--- | :--- | :--- |
| IR | `IR_VERSION` in `crates/aj-ir/src/lib.rs` | SemVer |
| Database schema | `SCHEMA_VERSION` in `crates/aj-store/src/schema.rs` | integer |
| Digest and cluster prompts | `DIGEST_PROMPT_VERSION`, `BRIEF_PROMPT_VERSION` | string, cache invalidation only |

## Changelog

`CHANGELOG.md` is in English and follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

- When a user-visible change lands on `main`, add an entry under `## [Unreleased]` (Added /
  Changed / Fixed / Removed / Breaking). Internal refactoring, tests and docs need none.
- When `IR_VERSION` or `SCHEMA_VERSION` changes, update the "IR x · Schema y" line at the top of
  Unreleased and explain under Breaking.

## Releasing

First agree on the version with the owner (see "Rules before 1.0"). Then bring the docs in line
with what ships: the version and the list in `docs/ROADMAP.md`, "Where it stands", and anything
there still marked unreleased; commit that. Then, on a clean `main`:

```bash
scripts/release.sh 0.2.0
```

The script checks that the version is well formed and greater than the current one, that the tree
is clean and Unreleased is not empty; then it updates `Cargo.toml` and `Cargo.lock`, turns
Unreleased into a dated section and updates the links at the bottom. While reviewing the diff,
make sure the new section starts with its "IR x · Schema y" line (add "unchanged; no action needed
when upgrading" when neither changed). It **does not commit, tag or push**; it prints the commands
to run after reviewing the diff:

```bash
git commit -am "chore: release v0.2.0"
git tag -a v0.2.0 -m "Lantai v0.2.0"
git push origin main v0.2.0
```

Tags are always `v` + version. Pushing the tag runs `.github/workflows/release.yml`, which:

1. checks that the tag matches the workspace version;
2. builds a universal (Apple silicon and Intel) `Lantai.app` and `.dmg`, with `aj` built, merged
   and embedded by `scripts/bundle-cli.sh`;
3. ad-hoc signs and verifies it (no Apple Developer ID yet, so no notarization);
4. creates a draft release whose notes are the changelog section plus instructions for opening an
   unsigned app, with the `.dmg` attached.

Check the draft (install the `.dmg` on a Mac), then publish it by hand. Only published releases
are seen by the app's update check; drafts and prereleases are ignored.

Running the workflow by hand on a branch only builds the `.dmg` and uploads it as a build artifact,
without a release; use it to test packaging before a release.
