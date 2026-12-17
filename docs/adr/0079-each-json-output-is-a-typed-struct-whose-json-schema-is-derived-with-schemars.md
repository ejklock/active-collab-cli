---
type: ADR
title: Each --json output is a typed struct whose JSON Schema is derived with schemars
description: The --json output of every command is declared once as a Rust struct deriving Serialize and schemars::JsonSchema, and ac schema takes the command's output schema from it, so a renamed or removed field changes the contract snapshot instead of drifting silently.
owner: Evaldo Klock
status: Accepted
timestamp: 2026-12-16T19:26:09Z
---

# 0079. Each --json output is a typed struct whose JSON Schema is derived with schemars

## Context

`ac` publishes curated `--json` output ([ADR 0011](0011-agent-json-output-contract.md)) to three consumers: the embedded agent skill, `ac mcp` and the `active-collab-agent` package. [Issue 0112](../issues/0112-export-the-ac-contract-with-ac-schema-and-fail-ci-on-breaking-drift.md) adds `ac schema`, whose per-command `output` is a JSON Schema that `contract_diff.py` diffs field by field in CI. Today `src/agent_json.rs` builds every object with `json!` or `format!`, and `do_get_task` splices `parents`, `children` and `downloaded_attachments` into the resulting `Value`; the only description of a field is the code that emits it plus the string-pinned tests in `tests/unit/agent_json.rs`. A schema written next to that code would be a second copy that drifts unless a test compares the two.

## Decision

We will declare each `--json` output as a Rust struct deriving `Serialize` and `schemars::JsonSchema`, and take the command's `output` schema in `ac schema` from `schemars` on that struct. The struct is the one place a field is declared: the printed line is the serialization of the struct, including the fields spliced in today. `schemars` 1 is already a dependency (the MCP tool input schemas use it). The emitted bytes stay identical, so the existing string-pinned tests stay unchanged. `agent_json.rs` stays pure.

Options not taken:

- Hand-written JSON Schemas in the command metadata table, with a test that validates real output against them (the `cli-design` Rust recipe's pattern). Rejected by the owner: every field changes in two places, and drift is caught only as far as the test's fixtures reach.
- No output schemas. Rejected: a renamed JSON key, the most common drift, would pass CI.

## Consequences

- A renamed, removed or retyped field changes the derived schema, so the `contract/schema.json` snapshot test fails and `contract_diff.py` names the break; that pair is the fitness function.
- Optional and nullable fields must be spelled in the type (`Option<T>`, `#[serde(skip_serializing_if)]`), so absence becomes explicit rather than a `Value::Null` written by hand.
- Converting the existing builders is a refactor across `src/agent_json.rs` and its callers in `src/commands/` and `src/mcp/`, done one command family per slice; until a family is converted its command carries `output: null` in `ac schema`.
- Key order: `serde_json` without `preserve_order` sorts object keys, so an object serialized through `Value` keeps today's alphabetical order; an object serialized straight from a struct follows declaration order, so either path must be pinned by the existing byte-exact tests.
