---
type: Issue
title: ac mcp never answers a tools/call whose number overflows f64
description: ac mcp drops a tools/call whose arguments hold a number that overflows f64 (1e999) without any response, so a client waits forever on that id.
status: open
timestamp: 2026-12-17T04:42:58Z
---

## 0118. ac mcp never answers a tools/call whose number overflows f64

## Problem

`ac mcp` never answers a `tools/call` whose arguments hold a number that overflows `f64`, such as `"hours": 1e999`: the frame is dropped with no response and no error, and a client waiting on that request id waits forever. Reproduced on 2026-12-17 by piping `initialize`, `notifications/initialized`, a `tools/call` of `ac_write` `log_time` with `"hours": 1e999` (id 2) and `tools/list` (id 3) into `target/debug/ac mcp`: ids 1 and 3 were answered, id 2 never was. Other bad arguments, such as `"hours": "inf"`, do get `-32602 invalid arguments`. Found while proving issue 0117.

## Scope

Included: a `tools/call` whose arguments fail to parse as JSON numbers gets a JSON-RPC error response on its id.

Excluded: frames that are not JSON at all and carry no id.

## Decision

- The drop happens inside rmcp, not in `ac`'s argument parsing: `serde_json` reports `1e999` as `NumberOutOfRange`, which it classifies as `Category::Syntax` (`serde_json-1.0.157/src/error.rs:72-82`), and rmcp's stdio transport deliberately ignores syntax errors without a reply, "matching the other official MCP SDKs" (`rmcp-3.9.0/src/transport/async_rw.rs:317-323`, citing modelcontextprotocol/rust-sdk issue 938). The fix is therefore a choice between changing the input path and accepting the library's behavior; open, for the owner.

## Acceptance

- A1 — The `tools/call` above gets an error response on id 2, and the server keeps serving later requests.
