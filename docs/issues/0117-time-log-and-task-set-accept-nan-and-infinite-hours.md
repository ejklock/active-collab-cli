---
type: Issue
title: time log and task set accept NaN and infinite hours
description: time log --hours and task set --estimate check only the sign, so NaN and inf pass validation and can reach the API and the --json result; reject non-finite values as task create does.
status: closed
timestamp: 2026-12-17T03:41:08Z
---

## 0117. time log and task set accept NaN and infinite hours

## Problem

`ac time log --hours` rejects only `hours <= 0.0` (`src/commands/time.rs:27`) and `ac task set --estimate` only `estimate < 0.0` (`src/commands/task.rs:651`). Rust's `f64` parser accepts `NaN`, `inf` and `infinity`, and `NaN <= 0.0` is false, so `--hours NaN`, `--hours inf` and `--estimate inf` pass validation and reach the ActiveCollab API. If the API accepts them, the `--json` result prints `"hours":null`, which breaks the output schema's required number (before the typed write results it printed the invalid token `NaN`). `ac task create` already rejects non-finite estimates (`src/commands/task_create.rs:92`). Found by review of the typed write results; whether the API rejects these values first is unverified.

## Scope

Included: `time log` and `task set` (CLI and the MCP `log_time` and `set_task` operations, which share these cores) reject a non-finite number with the same usage error as a negative one; the TUI's log-time and estimate inputs (`src/tui/model.rs`, which already filter `NaN` by comparison but let `inf` through) reject it with their existing message.

Excluded: other numeric flags.

## Decision

- Reject non-finite values with `is_finite()` beside the existing sign check, as `task create` does; the error text stays the existing one.

## Acceptance

- A1 — `--hours NaN`, `--hours inf` and `--estimate inf` exit 2 with the existing error, send no request, and print nothing on stdout; typing `inf` in the TUI's log-time or estimate input shows the existing error and sends nothing. The MCP `log_time` and `set_task` operations share the CLI cores, so the core check covers them; JSON cannot carry a non-finite number (string spellings get `invalid arguments`, an overflowing literal is issue 0118), so over MCP the proof is that no non-finite spelling reaches ActiveCollab.
