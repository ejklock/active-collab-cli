---
type: Issue
title: Export the ac contract with ac schema and fail CI on breaking drift
description: Add ac schema, commit its output and classify every change to it in CI, so a renamed JSON key, flag or schema can no longer break the skill, the MCP server or the agent package silently.
status: open
timestamp: 2026-12-16T19:03:23Z
---

## 0112. Export the ac contract with ac schema and fail CI on breaking drift

### Problem

A change to a `--json` key, a flag or an MCP tool schema can break the consumers of `ac` without any check failing. The consumers are the embedded agent skill ([ADR 0057](../adr/0057-agent-skill-served-by-ac-skill-command.md)), `ac mcp` ([ADR 0072](../adr/0072-ac-mcp-exposes-downloads-as-a-third-tool-with-honest-annotations.md)) and the `active-collab-agent` package. It already happened: Claude Code dropped `ac_read` and `ac_write` because their schema was a top-level `oneOf` ([issue 0091](0091-claude-code-drops-ac-read-and-ac-write-because-their-schema-is-a-top-level-oneof.md)), and the served skill carried stale comment text ([issue 0071](0071-comment-writes-can-send-formatted-bodies-add-a-raw-html-option-and-fix-the-stale-skill-text.md)). A `cli-design` review of 0.12.11 found no exported contract: `ac schema` does not exist, so `python3 -I scripts/conformance.py -- ac` stops at its `schema` probe.

### Scope

Included: an exported, committed contract of the `ac` command surface, and a CI check that classifies each change to it as additive, warning or breaking; examples in each command's help; the skill's reference generated from the contract.

Excluded (options not taken in the problem framing, each its own decision if raised again): differentiated exit codes and the error envelope on stderr, which are breaking and amend [BDR 0003](../bdr/0003-cli-command-output-parity.md); `--dry-run` and the exit-7 confirmation on mutating commands.

Not yet specified (asked before the slice that needs it): how the generated reference and the hand-written header of the skill split the canonical skill file.

### Decision


- The problem this work solves is contract drift: a change to the JSON, a flag or a schema that breaks a consumer silently. Not taken: agents calling `ac` from the shell mishandling undifferentiated exit codes (breaking, 1.0.0); mutating commands without a preview; dropping the work because `ac mcp` already serves agents. The fix stays additive.
- The CLI contract is `ac schema` (the `cli-design` schema v1: commands, flags, exit codes, per-command output schemas); the MCP tool input schemas are pinned by a separate committed snapshot that `cargo test` compares. Not taken: CLI only, which misses the one real breakage (the top-level `oneOf`); an `mcp_tools` key inside `ac schema`, which `contract_diff.py` would ignore.
- The output JSON Schemas are derived from typed structs with `#[derive(Serialize, JsonSchema)]` (`schemars` 1 is already a dependency), replacing the `json!`/`format!` building in `src/agent_json.rs`; the emitted bytes stay identical (fields declared in today's emitted order), so the existing string-pinned tests in `tests/unit/agent_json.rs` stay unchanged as the characterization net. Not taken: hand-written schemas in a metadata table checked by a test (the session's recommendation, two places per field); no output schemas (misses JSON key renames). Recorded in [ADR 0079](../adr/0079-each-json-output-is-a-typed-struct-whose-json-schema-is-derived-with-schemars.md), which amends item 4 of [ADR 0011](../adr/0011-agent-json-output-contract.md).
- A breaking contract change ships in the next minor while the version is 0.x, as `contract_diff.py` enforces. Not taken: releasing 1.0.0 with the contract.
- CI: `cargo test` compares the committed `contract/schema.json` with `ac schema`, and a stdlib Python step in the existing `check` job runs `contract_diff.py` between the base branch's committed file and the pull request's, with no build. Not taken: the snapshot alone, which cannot tell a breaking change from an additive one.
- Slice order: a walking skeleton first (`ac schema`, the metadata table with its every-command guard test, `contract/schema.json`, the CI step and the MCP snapshot, with `get`/`current` output already typed), then one command family per slice (`mine` and `browse`; then the write results of `comment`, `time log`, `task set`, `task attach`), then the generated skill. Not taken: typing all of `agent_json.rs` before the schema (no demo, drift undetected meanwhile); one pull request.
- Each command's `--help` ends with the 2–4 examples of its metadata entry, one with `--json`, so help and `ac schema` share one source. Not taken: examples in the schema only.
- The agent skill's reference part is generated from `ac schema` and checked in the `check` job with `--check`, as the last slice; it amends [ADR 0057](../adr/0057-agent-skill-served-by-ac-skill-command.md). The canonical `.claude/skills/active-collab/SKILL.md` becomes a hand-written header file (frontmatter plus the prose on MCP, the `ref`, the schemas, comments and task creation) followed by a generated index of commands, flags, examples and exit codes; the hand-written flag table goes, since the index replaces it. The generator is `cli-design`'s `gen_skill.py` vendored under `tools/cli-contract/` and adapted: it accepts a skill name other than the CLI name (`active-collab` for `ac`) and describes a mutating command as changing ActiveCollab or local files instead of pointing at a `--dry-run` that `ac` does not have. Not taken: a separate generated `references/commands.md` beside a hand-written SKILL.md (`ac skill` and the MCP resource serve only SKILL.md, and the hand flag table could still drift); a reverse test that fails when the skill names a missing command or flag, with nothing generated (misses new commands left out); dropping the generated skill (drift in the skill goes unnoticed); leaving the hand-written skill out of this issue.
- The contract's `name` is `ac` whatever name the binary was invoked under, and `exit_codes` lists only 0, 1 and 2, the codes `ac` returns today; the root `--help` documents the same table. Not taken: the invoked name, which would make the snapshot depend on the installer.
- `ac schema` prints pretty JSON so the committed snapshot diffs line by line, and the snapshot carries the crate version, so a release bump regenerates `contract/schema.json` (`contract_diff.py` reads the version to allow a break).
- The snapshots `contract/schema.json` and `contract/mcp-tools.json` (the full MCP tool list: name, description, input schema, annotations) are compared by unit tests and rewritten by the same tests when `AC_UPDATE_CONTRACT=1` is set. Not taken: the `insta` crate, whose `.snap` files are not the plain JSON `contract_diff.py` reads.
- `contract_diff.py` is vendored at `tools/cli-contract/contract_diff.py`; the CI step runs only on `pull_request` and passes when the base branch has no `contract/schema.json` yet.
- Each command's `mutating` and `requires` values: `mutating` is true for setup add/remove/language/theme/board set/board reset, comment, time log, time report (it writes the report file), task create/set/attach and `mcp` (it serves `ac_write` and `ac_download_attachments`); `requires` always carries `fs` (the local store), `network` for a command that calls ActiveCollab and `exec:git` for a command that falls back to the current branch. Not taken: `mcp` as read-only because the process itself only serves, which would make a policy reading `mutating` underrate it.
- The `get` positional is named `ref` in the contract (clap id and value name), not the Rust field name `ref_`. Not taken: keeping `ref_`, which leaks an identifier into the public contract.

### Acceptance

- A1 — `ac schema` prints the contract; a committed copy is checked against it by the test suite.
- A2 — A pull request that renames a `--json` key or removes a flag fails CI with the breaking change named.

### Plan


Playback confirmed by the owner on 2026-12-16.

Approach: export the contract from the clap command tree plus one metadata table (examples, `mutating`, `requires`, `output`), as in the `cli-design` Rust recipe; `output` comes from `schemars` on the typed output structs ([ADR 0079](../adr/0079-each-json-output-is-a-typed-struct-whose-json-schema-is-derived-with-schemars.md)). A committed snapshot pins `ac schema` (A1) and the MCP tool list; `contract_diff.py` classifies the diff in CI (A2).

- S1: walking skeleton — `ac schema`, the metadata table for every runnable command with its guard test, the examples and the exit-code table in `--help`, the `contract/schema.json` and `contract/mcp-tools.json` snapshot tests, the `contract_diff.py` step in the `check` job, and `get`/`current` output as a `JsonSchema` struct with byte-identical output | files: src/contract.rs (create), src/cli.rs, src/main.rs, src/agent_json.rs, src/commands/task.rs, src/mcp/mod.rs, contract/schema.json (create), contract/mcp-tools.json (create), tools/cli-contract/contract_diff.py (create), .github/workflows/ci.yml | after: none | demo: renaming `task_list` fails the snapshot test and `contract_diff.py` names the break, while the string-pinned tests stay green | proof: `cargo test --test cli_e2e` (19 passed, incl. `schema_prints_the_contract` and `get_json_line_conforms_to_the_schema_output`), `cargo test contract` (24 + 5), `cargo test commands::tests` (337), `contract_diff.py` exit 1 naming `get output.task_list` on a rename, CI step unverified locally @ a74d60e (PR #73, CI step printed `origin/main has no contract/schema.json yet; nothing to compare.`)
- S2: `mine` and `browse` output as structs | files: src/agent_json.rs, src/commands/mine.rs, src/main.rs, src/contract.rs, contract/schema.json | after: S1 | demo: `ac schema` carries both outputs; output unchanged byte for byte | proof: `cargo test --test cli_e2e` (23 passed, incl. `mine_and_browse_json_lines_conform_to_the_schema_output`), `cargo test agent_json` (83), `cargo test commands::tests` (337), reviewer's run of main's code against the goldens (1 passed), `contract_diff.py` vs main: only `ADDITIVE mine output` and `ADDITIVE browse output`
- S3: the write results (`comment`, `time log`, `task set`, `task attach`, `task create`, the `{"ok":false,"error":...}` object) as structs | files: src/agent_json.rs, src/commands/presenter.rs, src/commands/task.rs, src/commands/attach.rs, src/commands/task_create.rs, src/contract.rs, contract/schema.json | after: S1 | demo: every `--json` command has an `output` | proof: `cargo test write_result_bytes` (7 goldens captured on the old builders), `cargo test contract` (33 + 6), `cargo test --test cli_e2e` (65, incl. `write_json_lines_conform` 10), reviewer's side-by-side run of main's builders (about 108 000 inputs, 0 diffs), `contract_diff.py` vs main: only ADDITIVE output schemas for the five write commands
- S4: the skill's reference generated by `gen_skill.py`, `--check` in the `check` job, ADR 0057 amended | files: tools/cli-contract/gen_skill.py (create), .claude/skills/active-collab/SKILL.md, .github/workflows/ci.yml | after: S2 S3 | demo: changing a flag description without regenerating fails CI

Each slice is proved by its filtered tests, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check` and `cargo test --test comment_policy` through `docker compose run --rm dev`; `conformance.py` against the binary closes the issue.
