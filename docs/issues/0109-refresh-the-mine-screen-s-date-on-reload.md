---
type: Issue
title: Refresh the mine screen's date on reload
description: A mine screen left open past midnight keeps the opening date for buckets and card due text until restart.
status: closed
timestamp: 2026-11-29T03:00:40Z
---

## 0109. Refresh the mine screen's date on reload

### Problem

The mine screen fixes its date once, when it opens: `Screen::Tasks.due_today` is set by `init_mine_in_view` and a reload keeps it (`handle_loaded_mine_tasks` in `src/tui/model.rs` reads `*due_today` without changing it). Since the view takes that date for the cards' due text and colour as well as for the bucket headers ([issue 0108](0108-load-active-collab-agent-as-an-opencode-2-plugin.md)), a mine screen left open past midnight keeps showing the opening day: a task due on that day still reads "due today" in the warning colour after a reload, instead of "overdue 1 day" in danger. Found by the review of issue 0108; reproduce by opening mine on day D with a task due D, crossing midnight, and pressing `r`.

### Scope

Included: refreshing `due_today` from the shell's date when the mine tasks reload, so the buckets and the cards move to the new day together.

Excluded: a timer that redraws at midnight without a reload.

### Acceptance

- After a reload on a later day, the bucket headers and the cards' due text both count from the new date; the pure `update` stays free of a clock read (the date arrives as data).

### Decision

- The date arrives with the reload: `Msg::LoadedMineTasks` gains a `today: chrono::NaiveDate` field that the shell fills in `load_mine_tasks` (`src/tui/mod.rs`) from `chrono::Local::now().date_naive()`, the same clock `run_mine` uses to open the screen. `handle_loaded_mine_tasks` stores it in `due_today` before `order_by_bucket`, so the bucket order, the headers and the card due text all count from the reload date. A separate date message was rejected: it would add an ordering dependency between two messages for one fact.
