---
type: Architecture View
title: Architecture — Rust app structure and data flow
description: Living Mermaid views of the Rust module structure and the read/browse data flow.
tags: [architecture, rust]
timestamp: 2026-06-25T00:00:00Z
---

# Architecture — Rust app structure and data flow

Living diagrams of the Rust app ([ADR 0002](/adr/0002-rewrite-in-rust-with-ratatui.md),
[ADR 0006](/adr/0006-promote-crate-to-repo-root.md),
[ADR 0007](/adr/0007-tui-module-structure.md)).
Node names use [context-index](/context/index.md) vocabulary. All slices R0–R8 are
complete; the crate is at the repo root (`src/`). This view is updated as each
structural change lands (maintenance invariant: structural change updates this diagram).

## Module structure

```mermaid
flowchart TD
    main["shell (main.rs)\ntokio + crossterm lifecycle"] --> tui["tui/mod.rs\nrun_app (async select!)\nbrowse · run_mine"]
    tui --> model["tui/model.rs\nModel · Msg · Cmd · Screen · update\nmine_model · init_browse · TaskRow (project_id)"]
    tui --> events["tui/events.rs\ncrossterm Event → Msg mapping"]
    tui --> view["tui/view.rs\nview()\nframe Layout split: header + content + footer"]
    view --> screens["tui/screens/\nprojects.rs · tasks.rs · detail.rs\nkanban.rs (horizontal: phase columns, tabs below 100 cols)\nkanban_vertical.rs (one list of bordered phase boxes)\neach owns its draw_* fn\n(responsive Table · detail wraps text + assets panel)"]
    screens --> task_layout["tui/task_layout.rs\npure Tasks card layout: card heights · first_visible\nbucket header rows (bucket_starts · slot_heights · bucket_header)"]
    task_layout --> buckets
    model --> task_layout
    model --> buckets
    view --> drawer["tui/drawer.rs\nshared widget builders (render_table)"]
    view --> theme["tui/theme.rs\ncentralized Style / Color constants"]
    view --> widgets["tui/widgets/modal.rs\nreusable centered modal overlay\n(DIM backdrop + Clear + bordered box)\ncompose · delete-confirm · image-viewer · hours-report"]
    widgets --> theme
    screens --> asset_panel["tui/screens/asset_panel.rs\nAnexos/Artefatos composition source\nlayout → Vec&lt;PanelRow&gt; → inline content lines\n+ pure line→asset-index map"]
    detail_render --> asset_panel
    model --> asset_panel
    screens --> drawer
    screens --> theme
    main --> cli["cli (clap)"]
    main --> contract["contract.rs\nac schema · COMMANDS metadata (examples · mutating · requires · output)\nschema() walks the clap tree · check_metadata guard\nsnapshots contract/schema.json · contract/mcp-tools.json"]
    contract -->|help examples| cli
    contract -->|output schemas| agent_json["agent_json.rs\ntyped --json outputs (Serialize + JsonSchema)\nTaskOutput · MineOutput · BrowseOutput\nWriteOutput (write success or failure)"]
    cmd_task --> agent_json
    cmd_mine --> agent_json
    main --> self_update["self_update.rs\nac self-update · --check\nlatest_release (GitHub releases/latest) · asset by OS and arch\nSHA-256 against the asset digest · atomic rename over the canonical path (self-replace on Windows only)\nown token-free client that follows redirects\nwith_update_notice · daily lookup alongside the command (wait ≤ 500 ms)\nnotice on a terminal stderr after the command · keys update_check_at · update_latest · update_notice_at"]
    self_update -->|update keys| store
    contract -->|output schema| self_update
    cli --> commands
    main --> mcp["mcp/mod.rs\nac mcp · rmcp stdio server\nac_read · ac_write (flat schema, operation enum) · ac_download_attachments\nskills.rs · the active-collab skill as a resource and over the skills extension\ntasks · ac_download_attachments, the time report and uploads run as cancellable tasks with progress"]
    mcp --> commands
    subgraph commands["commands/ — three masters (ADR 0055)"]
        direction TB
        cmd_context["context.rs\nsetup_instance_client · open_store_and_http\ncurrent_git_branch (shared by main and mcp)"]
        cmd_setup["setup.rs\nsetup list·remove·language·test·add·board"]
        cmd_task["task.rs\nget · current"]
        cmd_task_create["task_create.rs\ntask_create_core"]
        cmd_comment["comment.rs\ncomment_core"]
        cmd_attach["attach.rs\nupload_files · task_attach_core\nUploadReporter (progress steps + cancel flag)"]
        cmd_hours["hours_report.rs\nexport_hours_report · time_report_core · resolve_period · render_hours_report_csv · render_hours_report_xlsx"]
        cmd_mine["mine.rs\nmine_core · collect_mine_task_lists · mine_rows_of · collect_mine_hours"]
        cmd_skill["skill.rs\nskill_output · SKILL registry\n(body = include_str! canonical SKILL.md)"]
        cmd_resolve["resolve.rs (master 1)\ninput resolution\nparse_task_ref · branch · pick_instance"]
        cmd_presenter["presenter.rs (master 3)\nuser-facing strings\nreauth_message · write_comment_*"]
        cmd_task --> cmd_resolve
        cmd_task --> cmd_presenter
        cmd_task_create -->|task list and assignee lookup| cmd_task
        cmd_task_create --> cmd_presenter
        cmd_comment --> cmd_resolve
        cmd_comment --> cmd_presenter
        cmd_comment --> cmd_attach
        cmd_attach --> cmd_resolve
        cmd_attach --> cmd_presenter
        cmd_mine --> cmd_presenter
        cmd_hours --> cmd_presenter
    end
    cmd_context --> store
    cmd_context --> client
    commands --> controller["controller\n(async orchestration)"]
    model --> controller
    controller --> client["client\n(ActiveCollab API)"]
    client --> http["http\n(reqwest + rustls)"]
    controller --> store["store\n(rusqlite: instances · settings ·\ncache: TaskCache · UserMapCache · ProjectNamesCache · TaskListCache)"]
    commands --> cli_render["render/cli_render\nnon-TTY CLI strings\n(get·current·mine parity)"]
    view --> detail_render["render/detail_render\nTUI DetailContent builders\n(panels · style runs · affordances)"]
    screens --> detail_render
    cli_render --> wrap["render/wrap\ngreedy word-wrap engine\n(wrap_text · wrap_rich)"]
    detail_render --> wrap
    cli_render --> text_measure["render/text_measure\npure width·slice·box·chrome core\n(richtext-free)"]
    detail_render --> text_measure
    wrap --> text_measure
    cli_render --> richtext["richtext\nHTML → structured rich text\n(TUI detail: lists · headings · emphasis · links)"]
    detail_render --> richtext
    render_root["render/mod\nCLI stdout write seams"] --> sanitize["sanitize\nstrip_control_chars\n(untrusted text → terminal)"]
    render_root --> buckets["render/buckets\npure due-date bucket core\n(due_bucket · bucket_sums · group_by_bucket)"]
    richtext --> sanitize
    cmd_task --> sanitize
    commands --> i18n["i18n (en · pt-BR)"]
    cmd_mine --> board["board.rs\nPhase · BoardMapping · place\nSTATUS: label, then list keyword, else to_do\nsettings key board_mapping holds overrides only"]
    cmd_setup --> board
    model --> board
    board --> store
    client --> models["models (serde)"]
```

**Boundaries / fitness:**

- **render is a layered stack, not a god-module** ([ADR 0049](/adr/0049-split-render-into-text-measure-wrap-and-render-adapters.md)):
  a pure, `richtext`-free `render/text_measure` core (display-width / slice / box-unwrap
  primitives + chrome constants + box-drawing chars) sits at the bottom; `render/wrap` (the
  ADR 0048 greedy word-wrap engine) depends on it; and two output adapters sit on top —
  `render/cli_render` (the non-TTY `get`/`current`/`mine` parity strings) and
  `render/detail_render` (the TUI `DetailContent` builders + affordance registry). The two
  adapters never depend on each other; `render/mod.rs` is a thin root holding only the shared
  low-level helpers/types both use, plus the re-export surface. Fitness: `text_measure` imports
  no `richtext`; `cli_render`/`detail_render` do not reference each other; the split is
  behavior-preserving (the whole `cargo test` suite is green on the combined tree).
- **one phase rule for every reader** ([issue 0100](issues/0100-open-work-by-phase-kanban-in-the-ac-mine-tui-and-phase-in-ac-mine-json.md)):
  `board::place` is the only code that turns a task's `STATUS:` labels and task list name into a
  board phase and flag. `ac mine --json`, `ac_read mine`, `ac mine --phase` and both TUI kanbans
  call it with the mapping `board::load` reads from the settings (built-in keywords laid over by
  the user's overrides from `ac setup board`), so an agent and the screen never disagree.
- **untrusted text is stripped of control characters at the write seam**
  ([ADR 0068](/adr/0068-control-characters-stripped-at-the-untrusted-text-render-boundary.md)):
  `sanitize::strip_control_chars` (keeps newline and tab, drops every Unicode Cc character)
  is called on the assembled string at each terminal-bound seam — `render::render_task`,
  `render::render_mine_table`, the `--short` line in `commands/task.rs`, and the single
  `decode_text` helper through which `richtext` decodes every HTML entity. The `--json`
  path is deliberately excluded: `serde_json` already escapes control characters and the
  agent contract is byte-stable. Fitness: negative tests assert no `0x1B` byte in the
  output of the real render functions and the real parser.
- **commands is a directory of deep modules, not a flat god-file** ([ADR 0055](/adr/0055-commands-split-three-masters.md)):
  the 1035-line `commands.rs` splits into `src/commands/` where each command core served three
  masters at once — input resolution, orchestration, presentation. Now `resolve.rs` (master 1)
  owns input resolution (`parse_task_ref`/`parse_branch_ref`/`pick_instance`/`resolve_task_ref_for_comment`),
  `presenter.rs` (master 3) owns the user-facing strings and single-homes the [ADR 0042](/adr/0042-detect-401-and-guide-reauthentication.md)
  re-auth message in one `reauth_message()`, and one orchestration module per family
  (`setup.rs`/`task.rs`/`comment.rs`/`mine.rs`/`hours_report.rs`) wires the two. `hours_report.rs`
  (`ac time report`) pairs pure CSV and XLSX renderers (XLSX via `rust_xlsxwriter`) of the typed
  `fetch_time_records_by_date` response and a pure period resolver (`resolve_period`, over an injected
  today) with `export_hours_report`, which resolves the period, fetches, renders in memory, and writes the
  file once through a temporary sibling renamed over the target, returning the path and total or a
  typed `ExportError`; `time_report_core` (CLI messages and exit codes) and the TUI's `H` modal effect
  both sit on that one function. `mod.rs` is a thin root: only
  `mod` declarations, the `pub(crate) use` re-export surface, and the `#[path]` test include.
  Fitness: `resolve.rs` imports no client/cache; `presenter.rs` imports only `i18n`/`agent_json`/`Write`;
  the family modules may depend on the masters (`task`/`comment` on both, `mine` on `presenter`;
  `setup` presents inline and depends on neither), never the reverse; the re-auth literal appears once
  within `src/commands/`; `main.rs` and `tui/mod.rs` are untouched (the seam holds via re-exports);
  behavior-preserving (full `cargo test` green under `--test-threads=1`).
- **the agent skill is served by the binary, integrations are thin pointers**
  ([ADR 0057](/adr/0057-agent-skill-served-by-ac-skill-command.md),
  [BDR 0031](/bdr/0031-ac-skill-command.md)): the `ac skill` command reads a pure,
  network-free `src/commands/skill.rs` registry whose `active-collab` body is
  `include_str!`-embedded from the **one** canonical `.claude/skills/active-collab/SKILL.md`
  (the same file Claude Code, OpenCode, and pi read natively). That file is generated:
  `tools/cli-contract/gen_skill.py` writes the hand-written `header.md` followed by a
  command index built from `contract/schema.json`, and the `check` CI job runs it with
  `--check` — so the `--json` contract
  ([ADR 0011](/adr/0011-agent-json-output-contract.md)) has a single home. Every other
  harness (Codex, Copilot, Cursor) integrates via a thin stub that defers to
  `ac skill active-collab` rather than copying the contract, written at each harness's path by
  `install-skill.sh`. `skill` is in `KNOWN_COMMANDS` so a bare `ac skill …` is not
  rewritten to `get`. Fitness: the registry body equals the embedded `SKILL.md` bytes
  (a unit test pins it), and `skill_output` takes no store/HTTP dependency.
- **the command contract has one source per fact**
  ([ADR 0079](adr/0079-each-json-output-is-a-typed-struct-whose-json-schema-is-derived-with-schemars.md),
  [issue 0112](issues/0112-export-the-ac-contract-with-ac-schema-and-fail-ci-on-breaking-drift.md)):
  `ac schema` builds the contract in `src/contract.rs` from the clap tree (commands, flags) plus
  one `COMMANDS` metadata table (examples, `mutating`, `requires`, `output`); the same table
  appends the examples to each `--help`. A command's `output` is the `schemars` schema of the
  struct its `--json` line serializes (`agent_json::TaskOutput` for `get`/`current`, `MineOutput` for `mine`, `BrowseOutput` for `browse`, `WriteOutput<T>` for each write command: its success struct or the shared failure object), so the
  printed line and the schema cannot name different fields. Fitness: `every_command_has_metadata`
  fails on a command without an entry; `committed_contract_matches_the_current_contract` and the MCP
  tool-list snapshot test fail on any drift of `contract/schema.json` or `contract/mcp-tools.json`
  (regenerated with `make contract`, which sets `AC_UPDATE_CONTRACT=1`); an e2e test checks the printed `get --json` line against
  `ac schema`; on a pull request CI runs `tools/cli-contract/contract_diff.py` against the base
  branch's snapshot and fails on a breaking change without a version bump.
- **`ac mcp` is a driving adapter over the command cores**
  ([ADR 0070](/adr/0070-ac-mcp-serves-mcp-over-stdio-as-an-adapter-over-the-command-cores.md)):
  `src/mcp/mod.rs` serves MCP over stdio with `rmcp` and exposes three tools, `ac_read`
  (`readOnlyHint`: `get` · `current` · `mine`), `ac_write` (`destructiveHint`: `comment` ·
  `log_time` · `set_task` · `create_task` · `time_report` · `attach_task`), each selecting a core by an `operation` field, and
  `ac_download_attachments` (writes files; neither read-only nor destructive, idempotent; `get`
  never downloads, see [ADR 0072](/adr/0072-ac-mcp-exposes-downloads-as-a-third-tool-with-honest-annotations.md)). An
  operation calls the existing `*_core` with `json = true` and in-memory writers, returns `out`
  on exit 0 and `err` as an `isError` result otherwise; no tool builds JSON or an HTTP request,
  so the `--json` contract and the host-gated write seam have one home. The instance, store and
  client setup that `main.rs` and `mcp` both need lives once in `commands/context.rs`. While the
  server runs, stdout belongs to JSON-RPC: cores write only to their injected writers. Each
  session is its own process; the SQLite cache (`journal_mode=WAL`) is the shared state. The
  server also serves the embedded `active-collab` skill (the `SKILLS` body `ac skill` prints)
  as the resource `skill://active-collab/SKILL.md` and as the one entry of the skills
  extension's `skills/list` and `skills/get`, and its instructions name that resource
  ([ADR 0076](/adr/0076-ac-mcp-serves-its-skill-over-the-skills-extension-and-runs-long-calls-as-tasks.md));
  any other URI is `invalid_params`. When the client declares the tasks extension, `ac_download_attachments`
  and the `time_report` write run as tasks (rmcp `TaskManager`; `tasks/get`, `tasks/cancel`) and report
  progress every 5 s, rising and always below the total. Uploads (`comment` with `attachments`,
  `attach_task`) also run as tasks, report each file as a progress step, and honor a cancel
  before each file and before the write, so a cancelled upload posts nothing
  ([ADR 0077](/adr/0077-ac-mcp-runs-uploads-as-tasks-with-per-file-progress-and-a-cancel-the-core-honors.md)).
  Fitness: `tests/mcp_stdio.rs` drives the built binary over stdio and asserts the tool list,
  byte-identical output against the `--json` commands, error mapping, the skill resource and
  catalog, the task lifecycle and progress, and that every stdout line is a JSON-RPC frame.
- **tui/model.update** is pure — no terminal, no async, no I/O. Gate-checked by unit
  tests (BDR 0001) and `cargo test` running headless.
- **client/http** is the only outbound-network boundary to an ActiveCollab instance; **token
  host isolation** is enforced here and gate-checked by a negative test (PRD NFR). The one
  other outbound client is `self_update`'s, which talks only to the GitHub releases API and
  its download redirect and carries no token; `ac self-update` never opens the store, and the daily notice only reads and writes its three `update_*` settings keys
  ([issue 0114](issues/0114-ac-updates-itself-from-the-latest-release-and-tells-you-when-one-is-available.md)).
- **store** owns all persistence; no other module opens the SQLite file.
- **mine and browse share one TEA core**: `run_app` (async) seeds from `mine_model`
  (rows already fetched, no init_cmds) or `init_browse` (LoadTasksByProject on start).
  Enter/click on the mine Tasks screen opens Detail through the same `update` path.
- **the mine Tasks screen groups its cards under due-date bucket headers**: with
  `Screen::Tasks.due_today` set (mine; browse leaves it `None`), `update` keeps the task
  vector in `render/buckets::group_by_bucket` order, and one header row per non-empty bucket
  (label, count, estimate, week and total sums) is counted inside the height of the bucket's
  first task, so card offsets, `first_visible`, selection and clicks stay on task indices.
  The cards' due text and colour, in the list and both kanban layouts, count days from the
  same `due_today`; only a screen without it (browse) reads the wall clock in `view`.
- **the view layer is responsive and theme-centralized**: `view()` splits the frame
  vertically into three regions — a one-line identity header (`app_header_style`:
  white on cyan, bold), a variable-height content area, and a footer.  The footer
  itself is **two stacked regions** ([ADR 0038](/adr/0038-detail-footer-contextual-hint-and-status-line.md)):
  a **contextual instruction line** whose Detail-screen text is the browsing or
  own-comment-focused hint (each overlay shows its own hint inside the modal),
  and a **thin status line** that surfaces one derived transient
  string (`Enviando…`, a write error, `Copiado ✓`) and is blank — collapsing the row —
  when idle.  The whole footer decision — hint selection (with the modal one-home
  suppression), the transient status, and the `FooterPlan` layout — is single-homed in a
  pure `src/tui/footer.rs` behind one `footer::plan(screen, …)`
  ([ADR 0053](/adr/0053-footer-decision-as-pure-module.md)); `view()` is a draw-only
  adapter over it (mirroring the pure `detail_geometry`/`task_layout` split).
  The too-small guard (width < 24 or height < 6) bypasses all three and
  renders only a centered `"Terminal too small"` message.  List screens render a
  ratatui `Table` driven by width `Constraint`s (no fixed-width truncation) with a
  `TableState`-driven selection highlight; the detail screen wraps long lines and
  renders the assets inline at the end of the single globally-scrollable content
  (ADR 0029 — no fixed panel). All colors live in `theme.rs` — no inline
  `Color`/`Style` literals in the screen or drawer modules.
- **the detail thread has a keyboard focus cursor over the comment cards**
  ([ADR 0037](/adr/0037-comment-card-keyboard-focus.md)): `Screen::Detail` carries a
  `focused_comment: Option<usize>` and a memoized `comment_spans` line-range cache
  (built by `reflow_detail` alongside the line cache, mirroring the Tasks card-layout
  cache of [ADR 0031](/adr/0031-tasks-card-layout-cache.md)).  `j`/`k` (and `Up`/`Down`)
  move the focus, which highlights the focused card and derives a scroll `offset` that
  brings it fully into view (reusing the `first_visible_card` discipline); `PageUp`/
  `PageDown` and the wheel keep scrolling raw lines without moving focus.  Edit/delete
  stay on the existing Ctrl/Cmd+click affordances ([ADR 0036](/adr/0036-permission-aware-comment-targeting.md)).
- **transient comment interactions render as a centered modal overlay, not inline in the
  scroll** ([ADR 0039](/adr/0039-reusable-modal-overlay-for-compose-and-confirm.md)):
  `tui/widgets/modal.rs` owns a reusable primitive — a pure `modal_area(frame, w, h)`
  (centered + clamped `Rect`) plus a `render_modal` helper that dims the backdrop
  (`Modifier::DIM` over the content cells), `Clear`s the modal `Rect`, and draws a
  bordered box with title + body + an in-box hint/status.  Both the **comment compose**
  (`overlay.is_compose()`, title `Novo`/`Editar comentário`, the buffer + `Ctrl+S`/`Esc`
  hint + `Enviando…`/error status) and the **delete-confirm** (`overlay.is_confirm()`,
  `[confirmar]`/`[cancelar]` buttons, also Enter/Esc) draw through it — so `reflow_detail`
  no longer appends the compose lines and `build_detail_content` no longer renders the
  inline confirm tokens.  While a modal is open it owns the hint/status; the footer does
  not duplicate them (amends [ADR 0038](/adr/0038-detail-footer-contextual-hint-and-status-line.md)).
- **the Anexos/Artefatos assets are part of the global scroll, from one composition
  source** ([ADR 0029](/adr/0029-assets-inline-in-scrollable-detail-content.md),
  amending [ADR 0028](/adr/0028-asset-panel-single-layout-source.md)):
  `screens/asset_panel.rs` owns a pure `layout(assets, width) -> Vec<PanelRow>`;
  `build_detail_content` (`render.rs`) splices that vector into the scrollable
  `lines`/`line_styles` (so every attachment is reachable by scrolling — no fixed
  panel, no height cap). The asset click is **scroll-aware**, sharing
  the body-link `offset + (row − text_top)` translation
  ([ADR 0020](/adr/0020-body-links-inline-url-native-click.md)). Fitness: the
  rendered asset lines and the click hit-target both derive from the one `layout`
  vector (they cannot drift), gate-checked by a unit test on the `Vec<PanelRow>` and
  a TestBackend render derived from the real buffer
  ([BDR 0022](/bdr/0022-assets-inline-scrollable-detail-content.md)).
- **every detail click hit-target is emitted structurally into one affordance
  registry** ([ADR 0043](/adr/0043-detail-hit-targets-emitted-structurally.md),
  extending [ADR 0028](/adr/0028-asset-panel-single-layout-source.md)/[0032](/adr/0032-asset-row-link-style-structural.md)
  from style to hit-target): `build_detail_content` emits `DetailContent.affordances`
  — typed `LocalAffordance { line_idx, col_start, col_end, kind }` spans for comment
  `Edit`/`Delete`, body-link `OpenUrl(url)`, and asset `OpenAsset(url)` (one span per
  wrapped fragment, the openable target resolved once at emit time). Click resolution is
  one deep, pure `src/tui/hit_test.rs` module ([ADR 0044](/adr/0044-detail-click-resolution-as-hit-test-module.md)):
  `resolve_detail_click` maps a click to a typed `DetailClickTarget` via a single
  viewport→`line_idx` translation and one positional lookup over that list; the model maps
  the target to the TEA effect. Every affordance activates on **Ctrl/Cmd+click** (comment
  Edit/Delete, body `OpenUrl`, asset `OpenAsset`); a **plain** click is reserved for text
  selection ([BDR 0014](/bdr/0014-body-link-inline-url-activation.md) Sc.8). The old
  click-time re-derivation — `resolve_wrapped_url` + the inverse-wrap helpers, and the asset
  `section_lines` re-call — is **deleted** (retiring the obs-35 latent over-join bug), and
  the five scattered click functions collapse into the one `hit_test` module. Style and
  hit-target now share one single-source discipline. The viewport↔content row mapping that
  `hit_test` (and the V6 selection/copy paths `is_in_body_area` / `extract_selected_text`)
  rely on lives once in a pure `src/tui/detail_geometry.rs`
  ([ADR 0045](/adr/0045-detail-viewport-geometry-module.md)): `DETAIL_TEXT_TOP`,
  `content_height`, `is_in_content`, and `row_to_line_idx` — so hit-test, selection, and copy
  cannot drift on which content line a terminal row maps to.

## Read / browse data flow

```mermaid
sequenceDiagram
    actor User
    participant Shell as shell (event loop)
    participant App as app (update)
    participant Ctl as controller (tokio task)
    participant Cache as store (cache)
    participant API as client/http

    User->>Shell: key / mouse / scroll
    Shell->>App: Msg
    App-->>Shell: new Model (pure)
    Shell->>Ctl: request load (async)
    Ctl->>Cache: read cached?
    alt cache hit and not refresh
        Cache-->>Ctl: cached task
    else miss or refresh
        Ctl->>API: fetch (token only to instance host)
        alt 200
            API-->>Ctl: payload
            Ctl->>Cache: write
        else 401 (token revoked)
            API-->>Ctl: 401
            Note over Ctl,Shell: distinct unauthorized signal,<br/>never collapsed to empty (ADR 0042)
        end
    end
    Ctl-->>Shell: Msg::Loaded(data | unauthorized)
    Shell->>App: Msg::Loaded
    App-->>Shell: Model with data (or auth_error → re-auth status line)
    Shell-->>User: re-render (loader hidden)
```

The refresh path is **single-flight**: a refresh requested while a load is in
flight is dropped, not queued.

The **browse/mine list load** is **stale-while-revalidate** for the project
directory ([ADR 0014](/adr/0014-browse-list-project-name-cache-swr.md),
[BDR 0008](/bdr/0008-browse-list-refresh-cached-directory.md)): per instance,
`controller::tasks_by_project` **always** fetches the open tasks but serves
project **names** from the per-instance `ProjectNamesCache` (TTL), issuing
`list_projects` only on a cache miss or a stale entry. A warm refresh therefore
hits the network for open tasks alone — the directory fetch is the cached, slow
call. Fitness: a warm refresh issues **zero** `list_projects` requests
(gate-checked against the mocked server).

The **detail load** enriches the task with its **project name** before rendering
([ADR 0022](/adr/0022-detail-title-as-meta-row.md),
[BDR 0016](/bdr/0016-detail-title-row-project-name.md); miss behavior amended by
[ADR 0056](/adr/0056-detail-project-name-network-fallback.md) /
[BDR 0030](/bdr/0030-detail-project-name-resolved-on-miss.md)): the task JSON carries
only `project_id`, so the load path first resolves the name from the **same**
per-instance `ProjectNamesCache` the browse/mine list uses and injects `project_name`,
which the `Detalhes` panel renders in the `Projeto` row. On a **cache miss** (cold,
stale, or the id was never listed) it issues **one** `GET /api/v1/projects/{id}`
(`client.fetch_project_name`), renders the resolved name, and **writes it back** into
`ProjectNamesCache` (merged into the instance map, so a later load serves it from
cache) — extending the browse SWR to the single-project detail case. The
`(unknown)` fallback is shown only when that single fetch also yields no name; a warm
cache hit still issues **zero** `projects/{id}` requests.

Background results (e.g. `Msg::LoadedTasksByProject`) are delivered over a
`tokio::sync::mpsc` channel that is a first-class arm of the `tokio::select!`
loop. The model is updated and the screen repainted as soon as the result
arrives — no input event is required.

## Attachment upload flow

`ac comment --attach`, `ac task attach`, the MCP `comment`/`attach_task` operations and the TUI
compose (Ctrl+O) share `commands/attach.rs` `upload_files`: a leading `~/` expands to the home
directory, every path is checked before the first upload, each file streams from disk as one
`POST /api/v1/upload-files`, and the codes ride on the comment or task write as
`attach_uploaded_files`. The first failure stops the batch and nothing is posted. The cancel flag
is raised by an MCP `tasks/cancel` or, for a call made without the tasks extension, by its
`notifications/cancelled`; the TUI and CLI never raise it.

```mermaid
sequenceDiagram
    participant Caller as CLI | MCP call or task | TUI shell
    participant Core as attach.rs upload_files
    participant API as ActiveCollab

    Caller->>Core: paths + UploadReporter
    Core->>Core: expand ~/, check every path is a readable regular file
    alt a path fails
        Core-->>Caller: Unreadable (exit 2), no request sent
    else all readable
        loop each file
            Core->>Core: cancel flag set? stop, nothing posted
            Core-->>Caller: step "uploading i/n name"
            Core->>API: POST /api/v1/upload-files (multipart)
            API-->>Core: [{code}] | 401 | error
        end
        Core->>Core: cancel flag set? stop, nothing posted
        Core-->>Caller: codes
        Caller->>API: POST comment or PUT task with attach_uploaded_files
    end
```

## MCP tool-call data flow

```mermaid
sequenceDiagram
    participant Agent as agent harness
    participant Mcp as ac mcp (rmcp stdio)
    participant Core as commands/*_core
    participant Cache as store (WAL)
    participant API as client/http

    Agent->>Mcp: tools/call ac_read | ac_write {operation, ...} | ac_download_attachments {ref, ...}
    alt unknown operation, missing field or unknown parameter
        Mcp-->>Agent: JSON-RPC invalid_params
    else valid
        Mcp->>Core: setup_instance_client (mine: open_store_and_http), then *_core(json = true, Vec writers)
        Core->>Cache: read/write task cache
        Core->>API: request (token only to instance host)
        API-->>Core: payload | 401 | error
        Core-->>Mcp: exit code + out + err buffers
        alt exit 0
            Mcp-->>Agent: result text = out (the --json line)
        else non-zero
            Mcp-->>Agent: isError result text = err
        end
    end
```

## Write / comment-mutation data flow

The app's first **write** path ([PRD 0002](/prd/0002-task-comment-authoring.md))
creates/edits/deletes a comment on the open task. It reuses the same TEA effect
machinery as reads: a pure `update()` emits a write `Cmd`, the shell spawns it as a
background task, and the 2xx result feeds a **server-truth refresh**
([ADR 0035](/adr/0035-server-truth-refresh-after-comment-mutation.md)) rather than an
optimistic local edit.

```mermaid
sequenceDiagram
    actor User
    participant Shell as shell (event loop)
    participant App as app (update, pure)
    participant Spawn as spawn_submit/delete (tokio task)
    participant API as client/http (authed write)
    participant Server as ActiveCollab

    User->>Shell: c / type / Ctrl+S (or [editar]/[excluir] click)
    Note over Shell: compose active → map_compose_key_event<br/>(else map_browse_key_event)
    Shell->>App: Msg (ComposeInput · ComposeSubmit · DeleteCommentRequest · confirm)
    App-->>Shell: Model + Cmd::SubmitComment / Cmd::DeleteComment
    Shell->>Spawn: dispatch_cmds → spawn write
    Spawn->>API: create/update/delete_comment (token only to instance host)
    API->>Server: POST/PUT/DELETE /api/v1/comments/...
    Server-->>API: 2xx | 4xx/5xx
    alt 2xx
        Spawn-->>Shell: Msg::CommentMutationOk
        Shell->>App: CommentMutationOk
        App-->>Shell: clear compose + Cmd::LoadDetail { refresh: true }
        Note over Shell,Server: thread re-derived from a fresh fetch (read flow above)
    else failure
        Spawn-->>Shell: Msg::CommentMutationErr(reason)
        Shell->>App: CommentMutationErr
        App-->>Shell: keep buffer + compose status = Error (no refresh)
    end
```

**Write boundaries / fitness:**

- **`client/http` stays the only outbound-network boundary**, and **token
  origin-isolation extends to writes**: `authed_post`/`authed_put`/`authed_delete` attach
  `X-Angie-AuthApiToken` only via the same `origin_gated_token_header` gate as
  `authed_get` ([ADR 0033](/adr/0033-authenticated-write-seam-comment-client.md)). The
  gate compares the request URL's full origin — scheme, host, and port — against the
  instance base URL, so a same-host `http://` asset URL gets no token
  ([ADR 0067](/adr/0067-origin-gated-api-token-header-scheme-host-port.md); the
  host-only predecessor was named `host_gated_token_header`). Gate-checked by negative
  tests (no token off-host, no token on a scheme downgrade).
- **`tui/model.update` stays pure** through the write path: it owns the Detail overlay state
  as one typed `Screen::Detail.overlay: DetailOverlay { None, Compose(Compose),
  LogTime(LogTimeForm), EstimateEdit(EstimateForm), StatusConfirm { completed_target, status },
  AssigneePicker { candidates, selected, status }, ConfirmDelete, ImageViewer { asset, status } }`
  — compose, the log-time form, the estimate-edit form, the status-confirm prompt, the
  assignee-picker list, delete-confirm, and the image viewer are mutually exclusive by construction
  ([ADR 0047](/adr/0047-detail-overlay-as-one-typed-state.md))
  — and emits write `Cmd`s, but never performs I/O. The shell owns the mode-aware key mapping
  (which keys are *text*) and the spawned write
  ([ADR 0034](/adr/0034-comment-compose-mode-multiline.md)).
- **Logging time (issue 0067) reuses the comment write's server-truth refresh**: the `t` key
  opens `LogTime(LogTimeForm)` with an Hours and an optional Summary field; `LogTimeSubmit`
  parses hours (must be `> 0`) and emits `Cmd::SubmitTimeLog`, never touching the clock or the
  network from the pure core. The shell (`spawn_time_write`) resolves the instance's default job
  type (`pick_default_job_type`) and today's date (`commands::time::resolve_record_date`), then
  calls the slice-1 `client.create_time_record` seam; `TimeMutationOk` clears the overlay and
  emits the same `Cmd::LoadDetail { refresh: true }` as `CommentMutationOk` (both call the
  shared `refresh_detail_after_write` helper). When no job type can be resolved the shell sends
  `TimeMutationErr` without posting.
- **Editing task fields (issue 0068) shares one write effect across every field**: the `e` key
  opens `EstimateEdit(EstimateForm)` prefilled from the task's current `estimate`; `EstimateSubmit`
  parses the value (must be `>= 0`) and emits the shared `Cmd::SubmitTaskEdit { completion,
  assignee_id, estimate }`, with only `estimate` set for this affordance. The `s` key opens
  `StatusConfirm { completed_target, status }` with `completed_target` set to the opposite of the
  task's current `is_completed`; `StatusToggleConfirm` emits the same `Cmd::SubmitTaskEdit` with
  only `completion: Some(completed_target)` set. The `a` key opens `AssigneePicker { candidates,
  selected, status }`, built purely from `Screen::Detail.user_map` (no new fetch) and pre-selecting
  the task's current `assignee_id`; `AssigneePickerSubmit` emits the same `Cmd::SubmitTaskEdit`
  with only `assignee_id: Some(selected)` set, reusing the overlay/effect pair unchanged. The
  shell (`spawn_task_edit`) calls
  `client.set_task_completion` when `completion` is given, then `client.update_task` when
  `assignee_id`, `estimate` and/or `task_list_id` are given, stopping at the first non-Ok
  outcome; `TaskEditOk` clears the overlay and emits the same `Cmd::LoadDetail { refresh: true }`
  via `refresh_detail_after_write`.
- **Moving a task between lists (issue 0077) adds a read effect to the same overlay family**: the
  `l` key opens `TaskListPicker { candidates, current_id, filter, selected, status, load, error }`
  in a loading state and emits `Cmd::LoadTaskLists { instance, project_id, task_id }`. The shell
  (`spawn_task_lists_read`) calls `client.fetch_task_lists` and answers `Msg::TaskListsLoaded`
  carrying the same instance, project id and task id (a 401 answers `AuthExpired`, any other
  failure a failed result); the pure core applies it only while the open Detail is that task and
  the picker still waits, then marks and pre-selects the current list. The picker shares its
  filtering and navigation with the assignee picker through `PickerKind` accessors, which expose a
  view only once the lists are loaded. Confirming another list emits `Cmd::SubmitTaskEdit` with only
  `task_list_id` set; the current list closes the picker without a write; `TaskEditErr` keeps the
  picker open with its `error` for a retry.
- **the hours-report modal is a model-level overlay**, not a `DetailOverlay` variant, because it
  opens from Projects, Tasks and Detail: `Model.report: Option<ReportForm>`. `H` emits
  `Msg::ReportOpen`; while the form is open the shell's `route_key_event` sends every key to
  `map_report_key_event` before any per-screen check. `update` stays pure: submit validates a
  Custom range with `validate_range` and emits `Cmd::ExportHoursReport { instance, period:
  OwnedReportPeriod, format }`; the shell spawns `export_hours_report` with today's local date and
  the current directory and answers `Msg::ReportOk` / `Msg::ReportErr` / `Msg::AuthExpired`. Only
  the view reads today, to show a preset's resolved range.
- **image attachments open in an in-TUI viewer overlay** ([ADR 0065](/adr/0065-image-attachment-viewer-modal-overlay.md)):
  an asset whose derived filename ([ADR 0023](/adr/0023-asset-label-derivation.md)) is a raster
  image (`png/jpg/jpeg/gif/webp/bmp`, case-insensitive) emits a structural
  `AffordanceKind::ViewImage` span instead of the external-open `OpenAsset`; activating it sets
  `overlay = ImageViewer { status: Loading }` and emits `Cmd::LoadImage`, with `Msg::ImageLoaded`
  → `Ready`, `Msg::ImageLoadErr` → `Error`, and `Esc`/`q` → `None`. The pure Model tracks only
  this lifecycle metadata; the byte fetch, decode, and `ratatui-image` render are the shell's
  (slice 0059), so the viewer currently draws a centered placeholder over the dimmed backdrop.
- **`D` on a task detail downloads its attachments:** the pure `update()` builds the asset set with
  `controller::downloadable_assets` (task and comment attachments, inline images) and emits one
  `Cmd::DownloadAttachments`, setting `Screen::Detail.download` to `Running`; a task with no
  downloadable asset sets `NoAttachments` and emits nothing, and `D` while a download runs does nothing.
  The shell resolves the home directory, runs `controller::download_task_attachments` into
  `~/Downloads/ac-attachments/<project_id>-<task_id>/` and answers `Msg::AttachmentsDownloaded`, which
  the same asset-effects handler as the image viewer applies to the Detail of the same task only. The
  footer status row shows the outcome below an auth error and above the copied note.
- **No optimistic mutation:** the mutation arms construct no synthetic comment; the
  thread is always re-derived from the server after a 2xx
  ([ADR 0035](/adr/0035-server-truth-refresh-after-comment-mutation.md)). Gate-checked by
  a unit test asserting `CommentMutationOk` emits exactly one `LoadDetail { refresh:true }`.
- **Edit/delete target a comment** via permission-aware `[editar]`/`[excluir]` click
  targets rendered only on the user's own comments (`created_by_id == instance.user_id`),
  reusing the scroll-aware asset click-map
  ([ADR 0036](/adr/0036-permission-aware-comment-targeting.md)). The local own-check is an
  affordance filter; the **server** (`canEdit`/`canDelete`) is the authorization boundary.
- **A non-interactive `comment` command writes through the same seam, no TEA loop**
  ([ADR 0040](/adr/0040-non-interactive-comment-write-command.md)): `dispatch_comment`
  (`main.rs`) → `comment_core` (`commands.rs`) resolves the task (`parse_task_ref` or the
  current git branch, as `current` does), reads the body from `-m/--message` or **stdin**,
  and calls the **same** `client.create_comment` the TUI uses — attributed to the logged-in
  user (the host-gated instance token owner; a configured instance is required). It is a
  one-shot synchronous write (not `update()`/`Cmd`): success prints a human line or, with
  `--json`, a curated minified `{"ok":true,"comment_id":N,"task_id":N,"project_id":N}`
  (`agent_json::comment_result`, extending the read `--json` contract of
  [ADR 0011](/adr/0011-agent-json-output-contract.md) to a write); an empty body exits `2`,
  and no task / no instance / an HTTP error exits non-zero with no false success. Deleting
  the command leaves the TUI write intact — it is a non-interactive adapter over the one
  write seam, not a second implementation.

## Auth-failure (401) handling

ActiveCollab's API token is **durable** — there is no refresh-token endpoint; it is
valid until revoked (logout, password change, admin removal)
([ADR 0042](/adr/0042-detect-401-and-guide-reauthentication.md)). A revoked token makes
every authenticated request return **HTTP 401**, which is detected as a **distinct
condition and never collapsed into empty data**:

- **Status-returning methods** (`fetch_task`, `create/update/delete_comment`) expose the
  status; callers branch on `HTTP_UNAUTHORIZED` (a shared `401` constant).
- **Collapsing methods** (`fetch_open_tasks`) raise a typed **`Unauthorized`** error on
  401 (other non-200 stays the empty default); existing `.unwrap_or_default()` callers
  swallow it unchanged, so the change is non-breaking.

Each surface translates the 401 into one shared, actionable re-auth message
(`i18n::t(...)`, pt-BR in `locales/pt_BR.json`): the **CLI** (`get`/`current`/`mine`/
`comment`) prints it and **exits non-zero**; the **TUI** sets a `Screen::Detail.auth_error`
flag rendered in the **thin status line** ([ADR 0038](/adr/0038-detail-footer-contextual-hint-and-status-line.md)),
pointing the user to `ac setup add`. Recovery is **re-authentication** (re-running the
idempotent `setup add`), not a token refresh; there is no in-app re-auth modal.

## Quality gates

The Rust crate enforces a comment policy via the `comment_policy` integration test (`tests/comment_policy.rs`), run as part of `cargo test`. It scans every `.rs` file under three roots, `src/`, `tests/` and `examples/`, and applies three rules to `//`, `///` and `//!` comments:

- **Banners:** a divider run (`// ----`, `// === Section ===`), a run of three or more box-drawing glyphs (`// ── Section ──`), or a comment made mostly of them. Prose that names one glyph (`the │ border`) and a bare `//` between two comment lines are allowed.
- **Commented-out code:** a comment that reads as Rust code (`// let x = 1;`, `// return x;`).
- **Artifact citations:** a record and number (`ADR 0012`, `issue #45`), a numberless `the ADR/BDR/PRD`, a criterion id `AC4`, a scenario id `Sc.8`, `slice 3`, or a task id such as `ek-0061`.

`/* */` block comments get the citation rule only. Doc comments and ordinary prose why-comments that explain non-obvious intent are allowed. The gate and the translation policy (`tests/i18n_policy.rs`, which forbids `t(&format!(...))`) read source through one lexer in `tests/common/mod.rs`, so comment markers inside strings, raw strings and char literals and after lifetime ticks are read correctly.
