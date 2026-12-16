---
type: Issue
title: Create a task from the CLI and MCP
description: ac task create and the MCP ac_write create_task operation create a task in a project, with an optional body, task list, assignee and estimate.
status: open
labels: [cli, agent, write]
timestamp: 2026-12-16T19:00:00Z
---

## 0110. Create a task from the CLI and MCP

### Problem

`ac` reads, comments on, edits and attaches files to a task, but a new task can only be created in the web UI. Implements [ADR 0078](/adr/0078-creating-a-task-joins-the-limited-write-surface.md).

### Scope

Included: `ac task create` and `ac_write` `create_task` with project, name, body, task list, assignee and estimate; the `--json` result; the skill, README and architecture text.

Excluded: a TUI form, resolving a project by name, due date, labels, hidden from clients, attachments on create (use `ac task attach` with the returned `ref`), bulk creation.

### Acceptance

- AC1: the POST carries `name` and only the given fields, with a plain-text body encoded like a comment's and an `--html` body unchanged: `tests/unit/task_create.rs`.
- AC2: an empty name, a bad project id or estimate, and an unknown or ambiguous list or assignee exit 2 and create nothing: `tests/unit/task_create.rs`.
- AC3: a 401, an HTTP error or a reply without a task id exits 1 with the error object: `tests/unit/task_create.rs`.
- AC4: `--body -` reads stdin, and a missing body never waits on it: `tests/cli_e2e.rs`.
- AC5: the MCP `create_task` result equals `ac task create --json`: `tests/mcp_stdio.rs`.
- AC6: a live create with a body, a list, an assignee and an estimate shows all four in ActiveCollab. Not done yet.

### Verification commands

- `docker compose run --rm dev cargo test -- --test-threads=1`
- `docker compose run --rm dev cargo clippy --all-targets -- -D warnings`
- `docker compose run --rm dev cargo fmt --check`
- `docker compose run --rm dev cargo test --test comment_policy`
