# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

This changelog tracks the **Rust crate `ac`** (git tags `v0.1.0`+). The
pre-cutover Python package's history is preserved verbatim under
[Pre-Rust (Python) history](#pre-rust-python-history) for provenance; its
version numbers are a separate line and do not continue into the Rust crate
(issue 0055).

## [0.12.14] - 2026-12-17

### Fixed

- `install.sh` interrupted by `HUP`, `INT` or `TERM` exits 129, 130 or 143,
  so a caller can tell an interrupted install from a failed one.
- The README no longer says `ac get --json` bypasses the cache: it reads the
  cache like the text output, and `--refresh` re-fetches.

### Removed

- The pt_BR catalog no longer carries translations of `--help` texts, which
  were never shown: `--help` is English in every language.

## [0.12.13] - 2026-12-17

### Fixed

- `ac get --help` and `ac current --help` describe `--json` as the curated
  minified JSON for agents, in the words of `ac mine --help`, instead of "raw
  task JSON".
- `install.sh` removes its partial download when the download fails or is
  interrupted, instead of leaving it in the temp directory.

## [0.12.12] - 2026-12-17

### Added

- `ac schema` prints the command contract as JSON: every command with its flags,
  examples, `mutating`, `requires`, the exit codes and the JSON Schema of the
  `--json` output of every command that has one (bucket and phase keys listed as
  their allowed values; a write command's output is its success object or the
  `{"ok":false,"error":...}` failure object). Each command's `--help` now ends with
  examples, and the root help lists the exit codes. The contract and the MCP
  tool list are committed under `contract/`, and a pull request that breaks the
  contract without a version bump fails CI.
- The `active-collab` agent skill's command reference (every command with its
  arguments, flags, defaults, first example, and the exit codes) is generated
  from the command contract, so it lists every command and flag `ac` has, and
  CI fails when the committed skill falls out of date.
- `ac task create --project <id> --name <name>` creates a task, with an optional
  `--body` (plain text, raw with `--html`, stdin with `-`), `--list`, `--assignee`
  and `--estimate`. `--json` prints the new task's `ref`, ids and `url`.
- The MCP `ac_write` gains the matching `create_task` operation.
- `ac self-update` replaces the running binary with the latest GitHub Release
  for its platform after checking the download's SHA-256 against the digest
  GitHub reports; a missing or mismatched digest replaces nothing. `--check`
  only reports whether a newer release exists, and `--json` prints
  `current`, `latest` and `updated`.
- At a terminal, `ac` tells you once a day, on stderr after the command,
  that a newer release exists. The GitHub lookup runs at most once a day
  alongside the command and never holds its exit more than about half a
  second. `--json`, `ac mcp`, `schema`, `skill`, `self-update`, a
  non-terminal stderr and `AC_NO_UPDATE_CHECK` (any value but `0`) skip
  both the lookup and the notice.

### Fixed

- `install.sh` installs on Linux arm64 (`active-collab-linux-arm64`), which
  the release already published, instead of refusing the architecture.
- `ac time log --hours`, `ac task set --estimate`, their MCP operations and
  the TUI's log-time and estimate inputs reject `NaN` and infinite values
  with the existing error instead of sending them to ActiveCollab.

## [0.12.11] - 2026-12-16

### Fixed

- The `ac mine` TUI, left open past midnight, refreshes its date on reload:
  a task due the day before moves from "due today" to "overdue 1 day"
  instead of keeping the date the screen opened with.

## [0.12.10] - 2026-11-29

### Fixed

- The `active-collab-agent` npm package loads in OpenCode 2.x, which refused it
  for lacking a default plugin definition; it registers the `ac mcp` server and
  the `active-collab` skill there, and OpenCode 1.x keeps loading it as before.
- The `ac mine` TUI cards count due dates from the day the screen opened, the
  same day its due-date groups use, instead of the wall clock.

## [0.12.9] - 2026-11-26

### Added

- `ac comment --attach <path>` (repeatable) uploads local files and attaches
  them to the comment; the body may be empty when a file is given.
- `ac task attach <ref> --attach <path>…` attaches files directly to a task.
- The MCP `ac_write` `comment` takes `attachments`, and a new `attach_task`
  operation attaches files to a task. Both run as MCP tasks, report each file as
  progress, and a cancel posts nothing.
- In the TUI compose of a new comment, Ctrl+O adds a file by path.
- Uploads are all or nothing: every path is checked first, and the first failed
  upload stops the write. Files stream from disk, and a leading `~/` expands to
  the home directory.

### Fixed

- The TUI comment compose no longer strands its text after a failed send:
  typing, editing the files or sending again resumes it.

## [0.12.8] - 2026-11-26

### Added

- `ac mine --json` and the MCP `ac_read mine` carry each task's board `phase`
  (`to_do`, `in_progress`, `in_review`, `ready_for_release`) and `flagged`,
  plus a `phases` count summary. The phase comes from the task's `STATUS:`
  labels, then its task list name, else `to_do`.
- `ac mine --phase <key>` and the `ac_read mine` `phase` argument keep one phase.
- `ac setup board` shows, sets and resets the keywords that place tasks in
  phases; only your overrides are stored.
- In the `ac mine` TUI, `v` opens a view modal: due-date list, horizontal
  kanban (phase columns, tabs below 100 columns) or vertical kanban (bordered
  phase boxes). `l` on a task opens it with the task list picker, and the mine
  screen reloads when you come back after an edit.

### Fixed

- `r` on the `ac mine` TUI screen no longer stays on "Loading…".
- The TUI due-date text reads plain English instead of catalog keys.

## [0.12.7] - 2026-11-25

### Added

- `ac get --json` and `ac mine --json` carry each task's `task_list_id`,
  `task_list` (name) and `labels` (`[{id, name}]`).
- `ac get` and `ac current --json` carry `parents` and `children` from the
  ActiveCollab task dependencies, each with its ref, name, status, task list
  and labels; `[]` means none, `null` means skipped or failed.
  `--no-dependencies` skips the lookup.
- `ac mine --label <name>` (repeatable) and `ac mine --task-list <name|id>`
  filter the table and the JSON.
- The MCP `ac_read` tool takes `labels` and `task_list` on `mine` and
  `no_dependencies` on `get`.

### Changed

- The task cache format moves to version 2; entries written by earlier
  versions are refetched once.

## [0.12.6] - 2026-11-25

### Added

- `ac mcp` serves the `active-collab` skill as the MCP resource
  `skill://active-collab/SKILL.md` through the skills extension, and names it
  in its server instructions.
- With the MCP tasks extension, `ac_download_attachments` and `ac_write`
  `time_report` run as cancellable tasks; a call with a progress token gets
  progress notifications.

### Changed

- `ac mcp` tool and parameter descriptions are shorter: `tools/list` drops
  from 4615 to 3573 bytes with the same arguments.

## [0.12.5] - 2026-11-25

### Changed

- Each release tag publishes the `active-collab-agent` npm package from the
  release workflow through npm trusted publishing, so npm no longer lags the
  GitHub release.

## [0.12.4] - 2026-11-25

### Changed

- The skill `ac skill active-collab` prints tells an agent to call the `ac mcp`
  tools (`ac_read`, `ac_write`, `ac_download_attachments`) when that MCP server
  is connected, and to run the `ac` CLI otherwise; `ac browse` always runs in
  the CLI.

## [0.12.3] - 2026-11-17

### Fixed

- `--download-attachments` and the MCP tool `ac_download_attachments` save the
  images embedded in a task or comment body, not only the attachments: each one
  downloads as the full-size original from its attachment link, under its real
  file name, instead of failing with `builder error`.

## [0.12.2] - 2026-11-14

### Changed

- The `active-collab-agent` npm package ships its own README with the OpenCode
  and Pi install steps, and the crate, npm package and Claude Code plugin
  manifests carry a description, keywords, license and repository link.
- The project README leads with the features and a table of the three ways to
  connect an AI agent, and lists the Linux arm64 download.

## [0.12.1] - 2026-11-13

### Changed

- One npm package, `active-collab-agent`, replaces `opencode-active-collab` and
  `pi-active-collab`: OpenCode gets the `ac` MCP server and the skill, Pi gets
  the skill only. Install with `pi install npm:active-collab-agent` or list
  `active-collab-agent` in OpenCode's `plugin`.

## [0.12.0] - 2026-11-13

### Added

- `ac mcp` serves the CLI as MCP tools over stdio: `ac_read`, `ac_write` and
  `ac_download_attachments`, each operation returning what the matching
  `--json` command prints. Every agent session starts its own server; all of
  them share the local cache (issues 0073, 0080, 0091).
- Plugins install the skill and the `ac mcp` server in one step: Claude Code
  and Codex from this repository's marketplace, OpenCode with the
  `opencode-active-collab` npm package; Pi installs the skill with
  `pi-active-collab` (issue 0090).
- `ac mine` shows each task's estimate and the hours logged this week and in
  total, and groups the tasks by due date (overdue, today, this week, later,
  no due date) in the table, the JSON and the TUI list. The TUI shows the rows
  before the hours arrive (issues 0074, 0075, 0079).
- Comment attachments count as task assets; `D` in the TUI task detail
  downloads them to `~/Downloads` (issue 0076).
- `ac task set --list` and `l` in the TUI task detail move a task to another
  task list (issue 0077).

### Fixed

- Open-task entries without an id or project id are skipped instead of
  failing the whole list (issue 0078).
- Concurrent store opens no longer fail with `database is locked` while the
  cache switches to WAL (issue 0081).
- Messages are translated before their values are filled in (issue 0082).
- A `--no-comments` read no longer hides the comments from later reads of the
  same task (issue 0085).

## [0.11.0] - 2026-10-30

### Added

- `ac time report` exports your hours for a period to
  `hours-report-<start>-<end>.xlsx` (default) or `.csv` in the current
  directory. The period is `--start`/`--end` (`DD-MM-YYYY`) or `--period
  month|fortnight|week` for the current one; `--format xlsx|csv` picks the
  file type. The CSV keeps the web `me-report.php` layout (`;` separator,
  decimal comma, `dd/mm/yy` dates, total on the first line) (issue 0072).
- In `ac browse`, `H` opens a modal to export the same report with the
  Monthly, Biweekly, Weekly or Custom period and the format of your choice
  (issue 0072).

## [0.10.0] - 2026-09-25

### Added

- `ac comment --html` posts the body unchanged, skipping the default
  plain-text encoding, so a comment can carry bold headings and visible
  section gaps (`<p>&nbsp;</p>`). Without the flag the body is encoded as
  before (issue 0071).

### Fixed

- The embedded `active-collab` skill no longer tells agents to pass HTML to
  `ac comment` without a flag, which since 0.8.0 posted the tags as literal
  text. It now documents the plain-text default and the `--html` mode
  (issue 0071).

## [0.9.0] - 2026-09-14

### Added

- The TUI assignee-picker modal has a live search/filter field. Typing narrows
  the candidate list by name (case-insensitive substring); arrow keys navigate
  the filtered list; Enter/Ctrl+S assigns the highlighted candidate; Esc
  cancels. Because the field takes text input, `j`/`k` now type into the filter
  instead of moving the selection (issue 0070).

### Fixed

- Modal boxes size their width to fit the hint line, so a long in-modal hint is
  no longer clipped (issue 0070).

## [0.8.0] - 2026-09-14

### Added

- `ac time log` records time on a task from the CLI or the TUI's log-time
  affordance: hours, an optional date and summary, and a job type resolved
  from the instance's default (issue 0067).
- `ac task set` edits a task's status, assignee, and estimate from the CLI;
  the TUI gains matching status-toggle, assignee-picker, and estimate-edit
  affordances on the task detail view (issue 0068).

### Changed

- `ac comment` and the TUI's comment compose now encode the body before
  posting: a blank line becomes a new paragraph, a single newline becomes a
  line break, and `<`, `>`, and `&` are escaped. Plain text previously
  arrived at the server unescaped and glued into one run-on paragraph
  (issue 0066).

## [0.7.2] - 2026-07-31

### Changed

- Help, usage, errors, and `--version` render under the name the binary was
  invoked as: `ac --help` now prints `Usage: ac [COMMAND]` instead of
  contradicting the docs and the agent skill with the long name. `argv[0]` is
  reduced to its basename (the `.exe` suffix stripped), falling back to
  `active-collab` (issue 0065).

### Fixed

- `make install` refuses to run on a non-Linux host instead of copying the
  Docker (Linux) build to `$(BINDIR)/ac`, where it dies with `exec format
  error`. It fails before the release build and points at `make install-native`
  or the release installer (issue 0065).
- `install.sh` replaces an existing plain `ac` when that file reports itself as
  this CLI, so an upgrade from an older install actually lands. A foreign `ac`
  is still left alone, now with an explicit note when the file cannot execute on
  this machine. After linking, both installers warn when `ac` still resolves
  elsewhere on PATH — macOS ships its own `/usr/sbin/ac` (issue 0065).

## [0.7.1] - 2026-07-31

### Fixed

- The installers restore the short `ac` command. `install.sh` names the release
  binary `active-collab`, which left users who follow the README (and agents
  following the embedded skill, which invokes `ac get` / `ac mine`) with
  `command not found: ac`. `install.sh` now creates an `ac` symlink beside the
  binary — refusing to overwrite a pre-existing regular file with that name —
  and `install.ps1` writes an `ac.cmd` forwarder next to `active-collab.exe`.
  `make install` / `make install-native` expose the same two names, and
  `make uninstall` removes both (issue 0064).

## [0.7.0] - 2026-07-30

### Security

- The API token header is gated on the request URL's full **origin** — scheme,
  host, and port — instead of the host alone. Asset URLs come verbatim from task
  and comment payload, so a same-host `http://` asset made the CLI send
  `x-angie-authapitoken` over cleartext HTTP to an on-path attacker.
  `host_gated_token_header` is renamed `origin_gated_token_header`; an instance
  configured with an `http://` base URL still receives the token for its
  own-origin assets (issue 0062 C2, ADR 0067).
- Control characters are stripped from untrusted text before it reaches a
  terminal. A task or comment body containing `&#27;` (or a raw ESC byte) could
  inject ANSI/OSC escape sequences into the terminal of anyone running
  `ac get`/`ac current`/`ac mine` — output spoofing, and clipboard or
  window-title sequences in emulators that honor them. `sanitize::strip_control_chars`
  (keeps newline and tab) now runs at the CLI write seams and at the richtext
  parser's single entity-decode helper. `--json` output is unchanged (issue 0062
  C1, ADR 0068).

### Fixed

- `ac get <ref>` no longer panics on a task URL whose id is a digit run wider
  than `i64`; it returns the existing parse error (issue 0062).

## [0.6.0] - 2026-07-22

### Added

- `ac get` and `ac current` gain an opt-in `--download-attachments` flag (with
  an optional `--attachments-dir <DIR>`) that fetches a task's attachments and
  inline images to a local temp dir for an agent/LLM to analyze. The set is
  attachments + inline `<img>` only (never anchor hyperlinks), deduped by URL;
  downloads are per-asset-resilient with filename sanitization, write-containment
  against path traversal and symlink escape, a 25 MiB size cap, and on-disk
  collision suffixing. The default destination is
  `$TMPDIR/ac-attachments/{project_id}-{task_id}`. `--json` output gains an
  additive `downloaded_attachments` field only when the flag is passed; behavior
  is byte-for-byte unchanged when the flag is absent (issue 0061, ADR 0066).

## [0.5.0] - 2026-07-17

### Added

- Comment compose editor adopts `tui-textarea`: caret movement, selection, word
  delete, and undo/redo while composing. The shell keeps key authority
  (`Ctrl+S` submit / `Esc` cancel) and `update()` stays pure (ADR 0064).
- Image attachment viewer overlay (slice 1): raster image assets
  (`png/jpg/jpeg/gif/webp/bmp`) open in an in-TUI viewer with a pure
  Loading/Ready/Error lifecycle and a placeholder render. The byte fetch,
  decode, and `ratatui-image` render land in a follow-up slice (ADR 0065).

### Fixed

- Docker cold builds: `.claude/skills` is copied into the builder stage so the
  embedded agent skill compiles from a clean context.

### Documentation

- The `active-collab` agent skill documents the `ac comment` write path and its
  HTML body formatting rule (one `<p>` per line, `<p>&nbsp;</p>` between
  sections); plain newlines collapse and render glued.

## [0.4.0] - 2026-07-09

### Added

- Semantic design-system tokens: a role-named 13-token palette with three
  palettes (Angie default, Slate & Amber, Nord Frost) in dark and light,
  swappable at runtime (ADR 0060).
- Theme selection persisted in the settings table under `theme`, with an
  `ACTIVE_COLLAB_THEME` env override (env wins) applied at startup, and a new
  `ac setup theme [angie|slate|nord]` command (ADR 0062).
- Accent + bold panel titles rendered structurally over the Details /
  Description / Comments top borders (ADR 0063).
- Detail footer now advertises the up/down arrows alongside `j`/`k` for comment
  navigation (the arrows already worked; only the hint was hidden).

### Changed

- Squared legend/panel corners crate-wide via the single-homed box-drawing
  corner glyphs (ADR 0061).
- No breaking changes; the on-disk SQLite schema is unchanged.

## [0.3.0] - 2026-07-03

### Changed

- **Breaking:** the agent skill is renamed from `ac-json` to `active-collab`;
  update any harness references and re-run `install-skill.sh`.

### Added

- `install-skill.sh` gains `--scope project|global` to control where the skill
  stub is written.

## [0.2.0] - 2026-07-03

### Added

- `ac skill` command serves the embedded agent skill as machine-readable output
  (ADR 0057, BDR 0031).
- `install-skill.sh` distributes the agent skill to six agent harnesses.

### Documentation

- English-only demo screenshot, a Quickstart section, and an
  unofficial / not-affiliated disclaimer in the README.

## [0.1.0] - 2026-07-03

### Added

- First release of `ac` — the ActiveCollab task CLI + TUI as a single
  self-contained Rust binary (ratatui + crossterm); no runtime, interpreter, or
  host dependencies required.
- Interactive TUI: browse projects and tasks, open a task detail with rich-text
  description, comments, and inline attachments; keyboard-driven navigation and
  text selection.
- CLI parity: `ac get`, `ac current`, `ac mine`, `ac browse`, and a
  non-interactive `ac comment`, each with a curated `--json` output for
  agent/LLM consumption.
- Multi-instance with per-instance token host-isolation; a token only ever
  reaches its own host.
- Comment authoring: create, edit, and delete your own comments, with a
  server-truth refresh after each mutation.
- Stale-while-revalidate caching for the task list and the project-name
  directory; a warm refresh only re-fetches what changed.
- Actionable re-auth: a revoked token (HTTP 401) surfaces clear guidance to run
  `ac setup add`.
- Prebuilt binaries for Linux (x86_64), macOS (x86_64 + arm64), and Windows
  (x86_64); `install.sh` (POSIX sh) and `install.ps1` (PowerShell) one-liner
  installers.

## Pre-Rust (Python) history

The entries below are the pre-cutover **Python** package's changelog (the
`__version__` line, curses TUI). Their version numbers are a separate line from
the Rust crate above — the same numbers mean different things — and are kept
verbatim for provenance (issue 0055). The Python package was removed entirely in
the Rust cutover (Rust `[0.1.0]`).

### [1.0.0] (Python) - 2026-06-25

#### Changed

- The Rust (ratatui + crossterm) single binary `ac` is now the shipped
  application. The Python package (`src/active_collab`, `pyproject.toml`,
  `legacy/`) has been removed entirely.
- The Cargo crate has been promoted to the repo root. `Cargo.toml`, `src/`,
  `tests/`, `locales/`, `Dockerfile`, and `docker-compose.yml` now live at the
  top level (previously under `rust/`). Build commands are unchanged:
  `docker compose run --rm dev cargo build|test|clippy|fmt`.
- The on-disk SQLite schema (`~/.config/active-collab/active-collab.db`) is
  preserved unchanged, so existing users' instance configuration and task cache
  continue to work without migration.

### [0.5.0] (Python) - 2026-06-24

#### Added

- Task detail redesign: structured meta fields rendered as a full-grid rounded
  bordered table (`├──┼──┤` separators, label | value columns, `Details` title
  embedded in the top border). Task name stays in the frame title, not the grid.
- Assignee field in the meta grid now renders as `Name (id)` when the user name
  is known, or `(id)` alone when only the ID is available.
- Artifacts panel: a rounded `Artifacts` box in the detail view lists each image,
  attachment, and link as `[n] name` with its real URL on an indented line.
  Terminal emulators that auto-link URLs make them clickable without any escape
  codes.
- Clickable links: mouse-clicking any `http`/`https` URL in the detail view opens
  it in the browser via `curses.BUTTON1_CLICKED` hit-testing. Only `http`/`https`
  schemes are accepted; all other schemes are ignored.
- Digit hotkeys `1`–`9` in the detail view open the matching artifact in the
  browser via `controller.open_asset`; out-of-range digits are safe no-ops.
- Detail footer now includes a `[1-9] open` cap when artifacts are present.
- Footer redesign: hint bar uses key-cap style (`[key] action`) rendered on the
  default terminal background — no colored bar.
- i18n (en + pt_BR): lightweight in-code dict catalog via `__()` helper; locale
  resolved at startup with precedence `ACTIVE_COLLAB_LANG` env → SQLite
  `language` setting → `en`. All user-facing strings in `render.py`, `cli.py`,
  and `tui.py` are now wrapped, including help text in argparse. Works inside
  a PyInstaller `--onefile` binary with zero bundling overhead.
- `active-collab setup language [code]`: show or set the display language. With
  no argument it prints the current language code; with `en` or `pt_BR` it
  validates the code and persists it to the SQLite settings table so the choice
  survives across invocations.
- Interactive Settings screen in `browse`: press `[s]` from any list screen to
  open the Settings panel. Arrow-key picker for **Language** (`en` / `pt_BR`)
  and **Active instance** (when multiple instances are configured). Both choices
  persist to SQLite; language changes take effect immediately without restarting.
- The `browse` TTY-guard error (`"Error: 'browse' requires an interactive terminal
  (TTY)."`) is now routed through `__()` with a `pt_BR` catalog entry.
- `__version__` bumped to `0.5.0`.

### [0.4.0] (Python) - 2026-06-24

#### Added

- Task detail view now renders in a rounded frame with `#{num} — {name}` embedded
  in the top border and a bottom hint bar inside the frame.
- Each comment is rendered in its own rounded sub-box with the author and date in
  the box's top border and the body wrapped inside.
- Vertical scrolling in the task detail view: `↑`/`↓` (or `k`/`j`) scroll one
  line; `PgUp`/`PgDn` scroll one viewport. Offset is clamped so scrolling never
  goes past the end.
- Responsive layout: the detail view recomputes its layout on `KEY_RESIZE` and
  guards against too-small terminals without crashing.
- `__version__` bumped to `0.4.0`.

### [0.3.0] (Python) - 2026-06-24

#### Added

- `mine` is now interactive in a terminal (TTY): opens an arrow-key list of your
  open tasks aggregated across all configured instances; select a task to view
  detail, create a git branch, or open/download assets. Falls back to the plain
  table when output is piped or redirected.
- Colorized TUI across all screens (`browse` and `mine`): cyan bold header,
  box-drawing `─` separator, `▸` selection marker with cyan/reverse highlight,
  and a styled status bar. Degrades gracefully to `A_BOLD`/`A_REVERSE` on
  terminals without color support (`curses.has_colors()` guard).

#### Changed

- `BrowseController.fetch_open_tasks()` is now a public method; `MineController`
  uses it instead of reaching into the private `_client`, removing the
  `SLF001` suppression.
- Extracted `_resolve_browse_instance()` from `browse run()` to reduce its
  cyclomatic complexity (now ≤ 8).
- `__version__` bumped to `0.3.0`.

### [0.2.0] (Python) - 2026-06-24

#### Added

- `browse` — interactive curses TUI: arrow-key navigation through your open
  tasks grouped by project, task detail view, git-branch creation, and asset
  open/download.
- Branch creation from task detail: names the branch
  `<type>/<project_id>-<task_id>` (type `feature`/`fix`/`hotfix`, default
  `feature`) off `master`; never overwrites an existing branch.
- Asset extraction (`assets` module): image, attachment, and link URLs from the
  task body, comments, and `attachments[]`, deduped and order-preserved.
- Asset open-in-browser and download actions. The `X-Angie-AuthApiToken` header
  is attached on download **only** when the asset URL's scheme and host match
  the configured instance; foreign hosts are fetched without credentials.
- `render_task_to_str` — string-returning task formatter reused by the TUI with
  no change to existing CLI output.
- `windows-curses` as a Windows-only (`sys_platform == "win32"`) dependency so
  the TUI works on Windows; runtime stays stdlib-only on macOS and Linux.

#### Changed

- `--instance` now also applies to the `browse` command.

### [0.1.0] (Python) - 2026-06-24

#### Added

- Initial release extracted from ai-configs as a standalone package.
- Layered package architecture: `http`, `config`, `models`, `store`, `client`, `render`, `cli`.
- Multi-instance SQLite-backed configuration (`~/.config/active-collab/active-collab.db`).
- `setup add/list/remove/test` subcommands for instance management.
- `get` — fetch a task by URL or `PROJECT_ID/TASK_ID` short form.
- `current` — fetch the task from the current git branch (pattern: `(feature|hotfix|fix)/PROJECT_ID-TASK_ID`).
- `mine` / `list` — list open tasks assigned to the authenticated user.
- Bare-invocation shortcuts: bare `PROJECT/TASK` arg maps to `get`; empty invocation on a matching branch maps to `current`.
- Flags: `--instance`, `--short`, `--json`, `--no-comments`, `--refresh`.
- Entry points: `active-collab`, `ac`, and `python -m active_collab`.
- Security: token stored at `0600`, DB dir at `0700`; transmitted only via `X-Angie-AuthApiToken` header; password never persisted.
- Cross-platform binary distribution via GitHub Actions PyInstaller matrix (Linux x86\_64, macOS x86\_64, macOS arm64, Windows x86\_64).
- `install.sh` (POSIX sh) and `install.ps1` (PowerShell) one-liner installers.
- 216 unit tests covering all modules.
