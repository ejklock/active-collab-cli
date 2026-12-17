---
type: Issue
title: The --json help of ac get and ac current says raw task JSON
description: The --json help on get and current says it prints the raw task JSON while it prints the curated minified object, so an agent reading --help expects the wrong shape.
status: open
timestamp: 2026-12-16T18:58:59Z
---

## 0111. The --json help of ac get and ac current says raw task JSON

### Problem

The help of `--json` on `ac get` and `ac current` says "Print raw task JSON." (doc comment at `src/cli.rs:173`, shared by both commands). According to [BDR 0010](../bdr/0010-agent-json-output-contract.md) and [issue 0015](0015-u21-agent-json-output.md), that flag prints the curated, minified ADR 0011 task object, not the raw API payload. So an agent reading `--help` expects the wrong shape. `ac mine --help` and `ac browse --help` already say "Print curated minified JSON for agent/LLM consumption". Found by a `cli-design` review (`ac get --help`). The docs-based claim about the output shape is to be confirmed against `dispatch_get` before the edit.

### Scope

Included: the `--json` help text of `get` and `current`, and any help snapshot test that pins it.

Excluded: the JSON output itself.

### Acceptance

- A1 — `ac get --help` and `ac current --help` describe `--json` as the curated minified task JSON, in the same words as `ac mine --help`.
