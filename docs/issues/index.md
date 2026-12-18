# Issues

Slices of the Rust rewrite (plan `rust-rewrite`, R0–R8) and the post-parity
TUI/UX work (V/R/ARCH slices), tracing to
[PRD 0001](/prd/0001-rust-tui-cli-parity.md) and the ADRs/BDRs each row links.

## Open

* [0037 — Reusable modal primitive + migrate the comment compose to it (centered overlay, dimmed backdrop)](0037-modal-primitive-and-compose.md) - open
* [0038 — Migrate the delete-confirm to the reusable modal (buttons + Enter/Esc), out of the comment card](0038-confirm-delete-modal.md) - open
* [0059 — Image viewer slice 2 — ratatui-image shell protocol: fetch + decode + render, tmux half-block fallback, teardown redraw](0059-image-viewer-shell-render.md) - open
* [0060 — Dockerfile builder stage omits .claude/ from the build context — cold `docker compose run dev` fails on skill.rs include_str!](0060-dockerfile-copy-claude-skill-build-context.md) - open
* [0063 — Triage the remaining security leads and the pre-existing IaC misconfiguration from issue 0062](0063-triage-remaining-security-leads-and-the-pre-existing-iac-misconfiguration-from-issue-0062.md) - Proposed
* [0096 — ac mcp keeps every finished task result for the life of the process](0096-ac-mcp-keeps-every-finished-task-result-for-the-life-of-the-process.md) - open
* [0097 — ac mcp cuts off a running call five seconds after the client disconnects](0097-ac-mcp-cuts-off-a-running-call-five-seconds-after-the-client-disconnects.md) - open
* [0099 — ac get serves a stale task list from the cache after ac task set moves the task](0099-ac-get-serves-a-stale-task-list-from-the-cache-after-ac-task-set-moves-the-task.md) - open
* [0102 — A failed mine reload empties the ac mine TUI and its cache instead of reporting the error](0102-a-failed-mine-reload-empties-the-ac-mine-tui-and-its-cache-instead-of-reporting-the-error.md) - open
* [0103 — r on a browse task list in the TUI stays on Loading forever](0103-r-on-a-browse-task-list-in-the-tui-stays-on-loading-forever.md) - open
* [0105 — The vertical kanban edge-cut test never cuts a box at the top](0105-the-vertical-kanban-edge-cut-test-never-cuts-a-box-at-the-top.md) - open
* [0106 — An edit reply that lands after Back never reloads the ac mine screen](0106-an-edit-reply-that-lands-after-back-never-reloads-the-ac-mine-screen.md) - open
* [0110 — Create a task from the CLI and MCP](0110-create-a-task-from-the-cli-and-mcp.md) - open
* [0113 — A mistyped subcommand is read as a task reference and never gets a suggestion](0113-a-mistyped-subcommand-is-read-as-a-task-reference-and-never-gets-a-suggestion.md) - open

## Closed

* [0001 — R0 — Rust scaffold + Docker (dev/build) + ratatui mouse spike](0001-r0-spike-scaffold-docker-tui.md) - closed
* [0002 — R1 — Config + SQLite store parity](0002-r1-config-sqlite-store.md) - closed
* [0003 — R2 — HTTP + ActiveCollab API client parity](0003-r2-http-api-client.md) - closed
* [0004 — R3 — CLI scaffold + setup commands + bare-invocation](0004-r3-cli-setup-commands.md) - closed
* [0005 — R4 — get + current commands (fetch + render)](0005-r4-get-current-commands.md) - closed
* [0006 — R5 — mine/list command (table + TUI entry)](0006-r5-mine-command.md) - closed
* [0007 — R6 — browse TUI to parity (screens + loader + non-stacking refresh)](0007-r6-browse-tui-parity.md) - closed
* [0008 — R7 — i18n (en + pt-BR) + asset open/download](0008-r7-i18n-assets.md) - closed
* [0009 — R8 — cutover: promote Rust, remove Python](0009-r8-cutover.md) - closed
* [0010 — V3 — selection mode: toggle mouse capture for native text selection](0010-v3-text-selection-mode.md) - closed
* [0011 — C1 — bare `ac` in a TTY defaults to mine](0011-c1-bare-ac-tty-default-mine.md) - closed
* [0012 — R2 — cache the per-instance project directory so list refresh stops re-fetching it](0012-r2-browse-list-project-name-cache.md) - closed
* [0013 — R3 — preserve comment/description rich-text via an HTML-subset styled mapper](0013-r3-richtext-formatting.md) - closed
* [0014 — ARCH — refactor render.rs: decompose meta-table, drop dead seams, relocate extract_assets](0014-arch-refactor-render-decompose-relocate.md) - closed
* [0015 — U21 — curated minified --json contract for get/current/mine/browse + agent skill](0015-u21-agent-json-output.md) - closed
* [0016 — S8 — task-list first-paint-from-cache SWR on browse/mine entry](0016-s8-task-list-first-paint-swr.md) - closed
* [0017 — Detail chrome responsiveness — wrap header, task title, footer, and artifacts on narrow widths](0017-detail-chrome-responsive-wrap.md) - closed
* [0018 — B1 — multi-instance project-name isolation: key the in-memory name map by (instance, project_id)](0018-b1-multi-instance-project-name-isolation.md) - closed
* [0019 — R4 — rich-text completeness: tables, strikethrough, underline, preformatted blocks](0019-r4-richtext-full-tag-coverage.md) - closed
* [0020 — V5 — body links render inline as text + visible URL, clickable from the visible region](0020-v5-body-links-inline-url.md) - closed
* [0021 — V6 — app-managed text selection: drag to highlight, copy to clipboard with feedback](0021-v6-app-managed-selection.md) - closed
* [0022 — D1 — detail polish: wrapped-link click, Anexos label, empty project, title placement](0022-detail-link-wrap-artifacts-project-title.md) - closed
* [0023 — D1d — Anexos/Artefatos card breathing room: blank line between links + interior padding](0023-d1d-asset-card-spacing.md) - closed
* [0024 — D1e — open assets via Ctrl/Cmd+click; remove the numeric 1-9 open and d+1-9 download shortcuts](0024-d1e-asset-activation-ctrl-cmd-click.md) - closed
* [0025 — D2 — task list as per-task cards with a relative, colored due date (D2a card shell, D2b project + due)](0025-d2-task-list-cards.md) - closed
* [0026 — D1f — move the asset-open hint into the Anexos card (italic), out of the footer](0026-d1f-asset-hint-in-card.md) - closed
* [0027 — ARCH — one layout source of truth for the Anexos/Artefatos panel (asset_panel module)](0027-arch-asset-panel-single-layout.md) - closed
* [0028 — Assets render inline in the globally-scrollable detail content (retire the fixed asset panel + cap)](0028-assets-inline-scrollable-content.md) - closed
* [0029 — Rich-line wrap threads style positionally — fix repeated/substring word emphasis, delete style_of_word_in_rich_line](0029-richtext-wrap-positional-style.md) - closed
* [0030 — Memoize the Tasks-screen card layout — cache heights + prefix-sum offsets, binary-search first-visible, widen offsets to u32](0030-tasks-card-layout-cache.md) - closed
* [0031 — Fix inline Anexos/Artefatos rows rendering as plain text (no link style) and reading as not clickable](0031-fix-inline-asset-link-style-click.md) - closed
* [0032 — Create a comment on the open task — multi-line compose, authenticated POST, server-truth refresh](0032-create-comment.md) - closed
* [0033 — Edit your own comment — permission-aware [editar] affordance, pre-filled compose, authenticated PUT](0033-edit-comment.md) - closed
* [0034 — Delete your own comment — permission-aware [excluir] affordance, inline confirm, authenticated DELETE](0034-delete-comment.md) - closed
* [0035 — Comment-card keyboard focus — j/k focuses a comment card, highlight + scroll-into-view, actions stay on click](0035-comment-card-keyboard-focus.md) - closed
* [0036 — Detail contextual footer + status line — mode-aware instruction line, a thin transient status row, compose status moved out of the inline block](0036-detail-contextual-footer-status-line.md) - closed
* [0039 — Non-TTY `comment` command — post a comment to a task as the logged-in user (-m or stdin, --json result)](0039-non-tty-comment-command.md) - closed
* [0040 — Comment edit/delete affordances render as colored underlined links — [editar] cyan, [excluir] destructive red, emitted structurally](0040-comment-affordance-colored-links.md) - closed
* [0041 — Delete-confirm modal presents Sim/Não buttons — relabel [confirmar]/[cancelar] to a yes/no choice](0041-yes-no-confirm-modal.md) - closed
* [0042 — CLI detail + comment detect HTTP 401 → actionable re-auth message + non-zero exit (slice 1)](0042-cli-401-detail-and-comment.md) - closed
* [0043 — CLI mine detects HTTP 401 via a typed Unauthorized error → re-auth message + non-zero exit (slice 2)](0043-cli-401-mine.md) - closed
* [0044 — TUI surfaces HTTP 401 in the thin status line → guide the user to `ac setup add` (slice 3)](0044-tui-401-status-line.md) - closed
* [0045 — Asset hit-target is emitted structurally into the affordance registry; asset_panel_cmd_at becomes a lookup (slice 1)](0045-asset-hit-target-structural.md) - closed
* [0046 — Body-link hit-target is emitted structurally; resolve_wrapped_url + inverse-wrap helpers are deleted (slice 2)](0046-body-link-hit-target-structural.md) - closed
* [0047 — Detail click resolution becomes one deep tui/hit_test module (resolve_detail_click → DetailClickTarget); the five scattered click functions are deleted](0047-hit-test-module-extraction.md) - closed
* [0048 — Detail viewport↔content geometry becomes one pure src/tui/detail_geometry.rs; the row→line_idx mapping and text_top=2 stop being copied across hit_test, is_in_body_area, and extract_selected_text](0048-detail-viewport-geometry-module.md) - closed
* [0049 — Retire the vestigial LinkCollector — delete the write-only struct and the nine collector parameters threaded through the render/richtext rich-text pipeline](0049-retire-vestigial-link-collector.md) - closed
* [0050 — Close the plain/rich wrap test asymmetry — add direct wrap_rich geometry characterization specs (hard-split, exact-width boundary, zero-width, all-whitespace, embedded newline, empty fallback)](0050-wrap-rich-geometry-specs.md) - closed
* [0051 — Replace Screen::Detail's two independent overlay Options (compose, confirm_delete) with one typed DetailOverlay enum so the composing-and-confirming-delete state is unrepresentable](0051-detail-overlay-typed-state.md) - closed
* [0052 — Single-home the detail offset-clamp height in detail_geometry::content_height_clamped — the ADR 0045 deferred fold](0052-fold-offset-clamp-height.md) - closed
* [0053 — Unify the parallel plain/rich word-wrap engines into one greedy_wrap core over a cell abstraction — and fix the rich blank-line drop (ADR 0048)](0053-unify-wrap-engines.md) - closed
* [0054 — Bring the comment-policy harness find_line_comment within the complexity budget — extract the duplicated quoted-literal skip (obs 34)](0054-simplify-find-line-comment.md) - closed
* [0055 — Reconcile CHANGELOG.md with the Rust crate tag line — retire/segregate the legacy Python history](0055-reconcile-changelog-with-rust-tag-line.md) - closed
* [0056 — Pin the Docker dev image's Rust toolchain to match CI stable so local clippy stops emitting false-negatives](0056-pin-docker-rust-toolchain-to-ci.md) - closed
* [0057 — Comment compose adopts tui-textarea — caret/selection/undo editor behind Msg::ComposeInput(Input)](0057-comment-compose-tui-textarea.md) - closed
* [0058 — Image viewer slice 1 — image-asset classification, ViewImage affordance, DetailOverlay::ImageViewer, pure load lifecycle](0058-image-viewer-overlay-lifecycle.md) - closed
* [0061 — ac get/current --download-attachments — fetch task assets to a local temp dir for agent analysis](0061-download-attachments-flag.md) - closed
* [0062 — Security audit findings (pending independent validation) — terminal-escape injection + token cleartext scheme-downgrade](0062-security-audit-findings-pending-validation.md) - closed
* [0064 — Installers drop the short ac command — restore it as an alias next to active-collab](0064-installers-drop-the-short-ac-command-restore-it-as-an-alias-next-to-active-collab.md) - closed
* [0065 — The ac alias only half works: help says active-collab, make install ships a Linux binary, and a stale ac wins the PATH](0065-the-ac-alias-only-half-works-help-says-active-collab-make-install-ships-a-linux-binary-and-a-stale-ac-wins-the-path.md) - closed
* [0066 — Comment writes preserve paragraph breaks — encode newlines as HTML before POST/PUT](0066-comment-writes-preserve-paragraph-breaks-encode-newlines-as-html-before-post-put.md) - closed
* [0067 — Log time on a task — add a time entry from CLI and TUI](0067-log-time-on-a-task-add-a-time-entry-from-cli-and-tui.md) - closed
* [0068 — Edit task fields — status, assignee, time estimate from CLI and TUI](0068-edit-task-fields-status-assignee-time-estimate-from-cli-and-tui.md) - closed
* [0070 — TUI assignee-picker gains a live search/filter field](0070-assignee-picker-search-filter.md) - closed
* [0071 — Comment writes can send formatted bodies — add a raw HTML option and fix the stale skill text](0071-comment-writes-can-send-formatted-bodies-add-a-raw-html-option-and-fix-the-stale-skill-text.md) - closed
* [0072 — Export the hours report for a period as XLSX or CSV (ac time report and TUI modal)](0072-export-the-hours-report-for-a-period-as-xlsx-or-csv-ac-time-report-and-tui-modal.md) - closed
* [0073 — ac mcp: serve the CLI as MCP tools over stdio for parallel agent sessions](0073-ac-mcp-serve-the-cli-as-mcp-tools-over-stdio-for-parallel-agent-sessions.md) - closed
* [0074 — Show estimate and logged hours (this week and total) per task in ac mine](0074-show-estimate-and-logged-hours-this-week-and-total-per-task-in-ac-mine.md) - closed
* [0075 — Group ac mine by due date: overdue, today, this week, later, no due date](0075-group-ac-mine-by-due-date-overdue-today-this-week-later-no-due-date.md) - closed
* [0076 — Download comment attachments in the CLI and from a TUI key](0076-download-comment-attachments-in-the-cli-and-from-a-tui-key.md) - closed
* [0077 — Move a task between task lists from CLI, TUI and MCP](0077-move-a-task-between-task-lists-from-cli-tui-and-mcp.md) - closed
* [0078 — Skip open-task entries without an id or project id at the parse boundary](0078-skip-open-task-entries-without-an-id-or-project-id-at-the-parse-boundary.md) - closed
* [0079 — Paint the ac mine TUI rows before the hours requests finish](0079-paint-the-ac-mine-tui-rows-before-the-hours-requests-finish.md) - closed
* [0080 — Move the MCP attachment download to its own ac_download_attachments tool](0080-move-the-mcp-attachment-download-to-its-own-ac-download-attachments-tool.md) - closed
* [0081 — Concurrent cache writes fail with database is locked under WAL](0081-concurrent-cache-writes-fail-with-database-is-locked-under-wal.md) - closed
* [0082 — Messages filled with format! before t() are never translated](0082-messages-filled-with-format-before-t-are-never-translated.md) - closed
* [0083 — Follow-ups from the 0075-0077 reviews: README keys, fixture tokens, untested TUI routes, record citations](0083-follow-ups-from-the-0075-0077-reviews-readme-keys-fixture-tokens-untested-tui-routes-record-citations.md) - closed
* [0084 — Replay the live acceptance criteria as terminal walkthroughs against a mock ActiveCollab](0084-replay-the-live-acceptance-criteria-as-terminal-walkthroughs-against-a-mock-activecollab.md) - closed
* [0085 — A --no-comments read leaves a cache entry that hides comments from later reads](0085-a-no-comments-read-leaves-a-cache-entry-that-hides-comments-from-later-reads.md) - closed
* [0086 — The comment gate applies every rule to tests and rejects every artifact citation](0086-the-comment-gate-applies-every-rule-to-tests-and-rejects-every-artifact-citation.md) - closed
* [0087 — Remove the TUI leftovers: redundant overlay-close reset, stale dead-code allows, unreachable footer hint branches](0087-remove-the-tui-leftovers-redundant-overlay-close-reset-stale-dead-code-allows-unreachable-footer-hint-branches.md) - closed
* [0088 — The mock ActiveCollab fixtures are the single source of the automated end-to-end tests](0088-the-mock-activecollab-fixtures-are-the-single-source-of-the-automated-end-to-end-tests.md) - closed
* [0089 — Pin the Rust toolchain and raise it deliberately](0089-pin-the-rust-toolchain-and-raise-it-deliberately.md) - closed
* [0090 — Install ac in Claude Code, Codex, OpenCode and Pi as a plugin](0090-install-ac-in-claude-code-codex-opencode-and-pi-as-a-plugin.md) - closed
* [0091 — Claude Code drops ac_read and ac_write because their schema is a top-level oneOf](0091-claude-code-drops-ac-read-and-ac-write-because-their-schema-is-a-top-level-oneof.md) - closed
* [0092 — One npm package installs ac in both OpenCode and Pi](0092-one-npm-package-installs-ac-in-both-opencode-and-pi.md) - closed
* [0093 — Embedded body images fail to download and resolve to thumbnails](0093-embedded-body-images-fail-to-download-and-resolve-to-thumbnails.md) - closed
* [0094 — The served skill tells the agent to prefer the MCP tools](0094-the-served-skill-tells-the-agent-to-prefer-the-mcp-tools.md) - closed
* [0095 — ac mcp serves the skill, runs long calls as tasks and trims its context cost](0095-ac-mcp-serves-the-skill-runs-long-calls-as-tasks-and-trims-its-context-cost.md) - closed
* [0098 — JSON reads expose task list, labels and parent/child tasks, with filters](0098-json-reads-expose-task-list-labels-and-parent-child-tasks-with-filters.md) - closed
* [0100 — Open work by phase: kanban in the ac mine TUI and phase in ac mine --json](0100-open-work-by-phase-kanban-in-the-ac-mine-tui-and-phase-in-ac-mine-json.md) - closed
* [0101 — r on the ac mine TUI screen stays on Loading forever](0101-r-on-the-ac-mine-tui-screen-stays-on-loading-forever.md) - closed
* [0104 — The TUI due-date text shows raw catalog keys in English](0104-the-tui-due-date-text-shows-raw-catalog-keys-in-english.md) - closed
* [0107 — Attach local files to comments and tasks from the CLI, MCP and TUI](0107-attach-local-files-to-comments-and-tasks-from-the-cli-mcp-and-tui.md) - closed
* [0108 — Load active-collab-agent as an OpenCode 2 plugin](0108-load-active-collab-agent-as-an-opencode-2-plugin.md) - closed
* [0109 — Refresh the mine screen's date on reload](0109-refresh-the-mine-screen-s-date-on-reload.md) - closed
* [0111 — The --json help of ac get and ac current says raw task JSON](0111-the-json-help-of-ac-get-and-ac-current-says-raw-task-json.md) - closed
* [0112 — Export the ac contract with ac schema and fail CI on breaking drift](0112-export-the-ac-contract-with-ac-schema-and-fail-ci-on-breaking-drift.md) - closed
* [0114 — ac updates itself from the latest release and tells you when one is available](0114-ac-updates-itself-from-the-latest-release-and-tells-you-when-one-is-available.md) - closed
* [0115 — install.sh refuses Linux arm64 although the release publishes it](0115-install-sh-refuses-linux-arm64-although-the-release-publishes-it.md) - closed
* [0116 — Files the dev container creates in the repository are owned by root](0116-files-the-dev-container-creates-in-the-repository-are-owned-by-root.md) - closed
* [0117 — time log and task set accept NaN and infinite hours](0117-time-log-and-task-set-accept-nan-and-infinite-hours.md) - closed
* [0118 — ac mcp never answers a tools/call whose number overflows f64](0118-ac-mcp-never-answers-a-tools-call-whose-number-overflows-f64.md) - closed
* [0119 — install.sh leaves its temp file behind when the download fails](0119-install-sh-leaves-its-temp-file-behind-when-the-download-fails.md) - closed
* [0120 — ac --help is never translated, yet the pt_BR catalog carries 21 help texts](0120-ac-help-is-never-translated-yet-the-pt-br-catalog-carries-21-help-texts.md) - closed
* [0121 — The README says get --json bypasses the cache, but it reads the cache](0121-the-readme-says-get-json-bypasses-the-cache-but-it-reads-the-cache.md) - closed
* [0122 — install.sh exits 1 on an interrupt instead of 128 plus the signal](0122-install-sh-exits-1-on-an-interrupt-instead-of-128-plus-the-signal.md) - closed
* [0123 — Locale-dependent unit tests race on the global display language](0123-locale-dependent-unit-tests-race-on-the-global-display-language.md) - closed
* [0124 — Self-update e2e tests fail with Text file busy when run in parallel](0124-self-update-e2e-tests-fail-with-text-file-busy-when-run-in-parallel.md) - closed
* [0125 — The config tests race on the ACTIVE_COLLAB_DB environment variable](0125-the-config-tests-race-on-the-active-collab-db-environment-variable.md) - closed
