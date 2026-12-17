---
type: Issue
title: A mistyped subcommand is read as a task reference and never gets a suggestion
description: ac mien prints a task-reference parse error instead of clap's unknown-subcommand suggestion, because normalize_argv rewrites every unknown first word to get.
status: open
timestamp: 2026-12-16T18:58:59Z
---

## 0113. A mistyped subcommand is read as a task reference and never gets a suggestion

### Problem

A mistyped subcommand reads as a task reference. `ac mien`, `ac nosuchcmd` or `ac schema` all print `Erro: não foi possível interpretar a referência de tarefa '<word>'. Use URL ou PROJECT_ID/TASK_ID (ex: 665/75159).` and exit 2. The exit code is right; the message sends the user to fix a task reference they never typed, and clap's "did you mean" suggestion never runs. Cause: `normalize_argv` (`src/cli.rs:428`) prepends `get` to any first argument that is not a flag and not in `KNOWN_COMMANDS`, as [BDR 0003](../bdr/0003-cli-command-output-parity.md) scenario 1 specifies for `ac 665/75159`. Found by a `cli-design` review: `python3 -I scripts/conformance.py -- ac` failed its `schema` probe with this message.

### Scope

Included: the bare-invocation rewrite in `normalize_argv` and its unit tests; amending BDR 0003's normalization rule and scenario 1.

Kept: `ac 665/75159` and `ac <task URL>` still run `get`; the empty-argv branch shortcut to `current`; every known command and the `list` alias of `mine`.

### Decision

- Rewrite to `get` only when the first argument parses as a task reference (a URL or `PROJECT_ID/TASK_ID`); any other unknown word goes to clap unchanged, so clap reports the unknown subcommand with its suggestion and exits 2. Rejected: keep rewriting every unknown word and only reword the parse error, because the suggestion would still never appear.

### Acceptance

- A1 — `ac mien` exits 2, prints nothing on stdout, and stderr names `mien` as an unrecognized subcommand and suggests `mine`.
- A2 — `ac 665/75159` and `ac https://<instance>/projects/665/tasks/75159` still normalize to `get <ref>` (unit test on `normalize_argv`).
- A3 — BDR 0003 states the narrowed rule.
