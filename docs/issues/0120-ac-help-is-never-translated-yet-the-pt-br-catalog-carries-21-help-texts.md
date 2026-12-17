---
type: Issue
title: ac --help is never translated, yet the pt_BR catalog carries 21 help texts
description: pt_BR catalog entries matching clap help texts are removed, since --help is never translated; a test keeps them out.
status: closed
timestamp: 2026-12-17T22:11:47Z
---

## 0120. ac --help is never translated, yet the pt_BR catalog carries 21 help texts

## Problem

`ac --help` is always English: clap renders the doc comments of `src/cli.rs` and no code passes them through `i18n::t`. Yet `locales/pt_BR.json` carried 22 entries whose keys are those help texts (transcribed from the Python version, which did translate its help), one of them templated (`Language code to set ({supported}). Omit to show current.`), and the completeness test in `tests/unit/i18n.rs` required them, so the catalog suggested a translation that never happens. About 60 other help texts had no entry at all. Found by the post-merge review of [issue 0111](0111-the-json-help-of-ac-get-and-ac-current-says-raw-task-json.md).

## Scope

Included: the help-text entries of the pt_BR catalog and the test list that required them.

Excluded: translating `--help`; the runtime messages and the TUI, which stay translated.

## Decision

- `--help` stays English, like most CLIs, and the 22 dead entries leave the catalog and the completeness list (owner, 2026-12-17). A new test fails when a catalog key matches a clap help text, reading a `{name}` placeholder as any text, so a dead entry cannot come back unnoticed. Not taken: translating every help text (about 90, plus the examples and the exit-code table) at render time while keeping `ac schema` English, a medium feature where every new flag needs a translation; leaving the dead entries in place. Proof: `cargo test --bin ac no_catalog_key_is_a_help_text` failed listing the 21 exact keys, then, with placeholders read as wildcards, the templated one; it passes with all 22 removed; `cargo test --bin ac i18n -- --test-threads=1` 26 passed.

## Acceptance

- A1 — No pt_BR catalog key equals a clap help text, and a test enforces it.
