---
type: Issue
title: Load active-collab-agent as an OpenCode 2 plugin
description: OpenCode 2.4.2 refuses the package's 1.x-only factory, so the default export gains an OpenCode 2 setup beside it.
status: closed
timestamp: 2026-11-29T01:49:16Z
---

## 0108. Load active-collab-agent as an OpenCode 2 plugin

### Problem

OpenCode 2.4.2 refuses the npm package `active-collab-agent` at every start: `~/.local/share/opencode/log/opencode.log` reads `failed to load plugin target=active-collab-agent ... Plugin must export a default definition with an id and an effect or setup function`. The package exports only the OpenCode 1.19 factory `export const server` with a `config` hook ([issue 0092](0092-one-npm-package-installs-ac-in-both-opencode-and-pi.md)), so on OpenCode 2 neither the `ac mcp` server nor the `active-collab` skill registers.

### Scope

Included: a default export in `packages/active-collab-agent/index.ts` that OpenCode 2 loads, which registers the `active-collab` MCP server and the one shipped skill, `active-collab`; its unit tests; a changelog entry.

Kept: the named `server` export and its `config` hook, so OpenCode 1.x keeps loading the package; the Pi skill declaration.

Excluded: the other agent packages (`hc-teleport-agent`, `jira-cli-agent`, `bitbucket-agent`) live in other repositories; version bump, release and npm publish.

### Decision


- The default export carries both shapes: `{ id, server, setup }`, where `server` is the 1.x factory and `setup` uses the OpenCode 2 `ctx.mcp.transform` and `ctx.skill.transform` editors. Not taken: a 2-only default export as in se-project commit 6068b04, which drops OpenCode 1.x users.
- A user's own `active-collab` MCP entry still wins over the default, and the skills directory is listed once. Not taken: overwriting the entry.
- On OpenCode 2.4.2 the skill draft has no directory source: its `add` validates a `Skill.Info` `{ id, name, description?, autoinvoke?, path, content }` (schema read from the 2.4.2 binary; a live probe showed the draft methods `list, get, add, update, remove`). So `setup` reads the one shipped `skills/active-collab/SKILL.md`, takes `name` and `description` from its frontmatter and the body as `content`, and adds it unless a skill with that id is already listed; a second shipped skill would need its own read. Not taken: registering only the MCP server on 2.x and asking users to add the skills path by hand.

- The Rust test `vertical_due_line_colours_only_the_due_text` fails from 2026-11-29 on, in this branch and on `main`, because the mine screen's view reads `chrono::Local::now()` (`src/tui/view.rs`) while the model groups the tasks by the date it was opened with (`due_today`). The fix ships in this change (owner, 2026-11-29): the view takes the model's `due_today` when it is set and the wall clock only for screens without one. Not taken: a separate fix pull request merged first; stopping the ship and reporting it blocked.

### Acceptance

- OpenCode 2.4.2, with an isolated config pointing at the working-tree package, logs no `failed to load plugin` line for it, and lists the `active-collab` skill and MCP server.
- OpenCode 1.x behavior is unchanged: the `server` factory's `config` hook tests still pass.
- `node --test packages/active-collab-agent/` and the repository gates pass.
