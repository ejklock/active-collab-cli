---
type: ADR
title: Creating a task joins the limited write surface
description: ac task create and the MCP create_task operation create one task in an existing project over the host-gated write seam; every lookup happens before the single POST.
owner: webalexm
status: Proposed
timestamp: 2026-12-16T19:00:00Z
---

# 0078. Creating a task joins the limited write surface

## Context

[ADR 0069](/adr/0069-active-collab-cli-becomes-a-limited-write-client.md) and constitution Amendment 1 let `ac` comment, log time and edit a bounded set of task fields, and left creating tasks to a later recorded decision. A person or an agent that finds follow-up work while using `ac` still has to open the web UI to record it.

The public API documentation shows `POST /projects/{id}/tasks` with `name` and `assignee_id`, and a reply that wraps the new task in `single`. Its page on estimates shows the same POST with `estimate` and says an estimate needs a `job_type_id` too. ActiveCollab's own `activecollab/taskform` sends `body` on it. The replied task carries `task_list_id`, the name `ac` already writes in the task PUT.

## Decision

We will add `ac task create --project <id> --name <name>` and the MCP `ac_write` operation `create_task`, both over one command core.

- Optional fields: a body, a task list, an assignee and an estimate. Only the given ones are sent, so the server applies its own defaults to the rest.
- The body is encoded like a comment body: plain text by default, unchanged with `--html`.
- The task list and the assignee resolve exactly as in `ac task set`, before the POST. An unknown or ambiguous value exits 2 and creates nothing.
- The CLI reads the body from stdin only for an explicit `--body -`. `ac comment` falls back to stdin when `-m` is missing because it needs a body; here the body is optional, and a script or agent whose stdin is an open pipe would wait forever.
- A positive estimate goes with the instance's default job type, the one `ac time log` uses without `--job-type`. When the instance has none, nothing is created.
- A 2xx reply without a task id is a failure that says the task may exist, so a caller checks before it retries.
- The result carries `ref`, `task_id`, `project_id`, `name` and `url`, plus the optional fields the caller gave.

Rejected alternatives:

- **Project by name**: no command resolves a project name today; `ac mine` and `ac browse` already print the ids.
- **Due date, labels, hidden from clients**: the documentation page for tasks shows no request that sets them.
- **A TUI form**: a larger flow; it can reuse this core later.

## Consequences

**Easier / gained:**
- A task is recorded from the terminal or by an agent, and its `ref` feeds `ac get`, `ac comment` and `ac time log`.

**Harder / accepted trade-offs:**
- A create is not idempotent: repeating a call whose reply was lost can create a second task.
- `task_list_id` on the POST is inferred from the task shape and the PUT, and no field is proved against a live instance.

**Follow-ups:**
- Constitution Amendment 3 records the widened scope.

## Verification

**Implementation impact:** `src/client.rs` (`create_task`), `src/commands/task_create.rs`, `src/agent_json.rs`, `src/cli.rs`, `src/main.rs`, `src/mcp/mod.rs`.

**Verification criteria:**
- A test asserts the POST body carries only the given fields, with the token, to the instance host.
- A test asserts an unknown or ambiguous list or assignee exits 2 and sends no POST.
- A test asserts the MCP result equals `ac task create --json`.
