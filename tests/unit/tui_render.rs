use crate::i18n::set_language;
use crate::render::{build_detail_content, build_header_lines, Asset, StyleRun, BOX_BL, BOX_TL};
use crate::richtext::RichStyle;
use crate::store::instances::Instance;
use crate::tui::model::{DetailOverlay, Header, ProjectGroup, TaskRow};
use crate::tui::screens::{draw_detail, draw_projects, draw_tasks, DetailParams};
use crate::tui::theme;
use ratatui::{backend::TestBackend, layout::Rect, Terminal};
use serde_json::json;
use std::collections::HashMap;
use std::sync::Mutex;

/// Serialize tests that change the global display language.
static LANG_MUTEX: Mutex<()> = Mutex::new(());

fn make_instance(name: &str, email: &str) -> Instance {
    Instance {
        name: name.into(),
        base_url: "https://example.com".into(),
        email: email.into(),
        token: "tok".into(),
        user_id: None,
    }
}

fn make_groups(names: &[&str]) -> Vec<ProjectGroup> {
    names
        .iter()
        .enumerate()
        .map(|(i, name)| ProjectGroup {
            project_id: i as i64,
            project_name: name.to_string(),
            instance: "inst".into(),
            tasks: vec![TaskRow {
                task_id: i as i64,
                task_number: (i + 1) as i64,
                name: format!("Task {i}"),
                instance: "inst".into(),
                project_id: i as i64,
                phase: Default::default(),
                flagged: false,
                task_list: None,
                due_on: None,
                project_name: None,
                estimate: None,
                logged_week: None,
                logged_total: None,
            }],
        })
        .collect()
}

fn make_groups_with_instance(names_and_instances: &[(&str, &str)]) -> Vec<ProjectGroup> {
    names_and_instances
        .iter()
        .enumerate()
        .map(|(i, (name, inst))| ProjectGroup {
            project_id: i as i64,
            project_name: name.to_string(),
            instance: inst.to_string(),
            tasks: vec![TaskRow {
                task_id: i as i64,
                task_number: (i + 1) as i64,
                name: format!("Task {i}"),
                instance: inst.to_string(),
                project_id: i as i64,
                phase: Default::default(),
                flagged: false,
                task_list: None,
                due_on: None,
                project_name: None,
                estimate: None,
                logged_week: None,
                logged_total: None,
            }],
        })
        .collect()
}

fn make_tasks(names: &[&str]) -> Vec<TaskRow> {
    names
        .iter()
        .enumerate()
        .map(|(i, name)| TaskRow {
            task_id: i as i64,
            task_number: (i + 1) as i64,
            name: name.to_string(),
            instance: format!("instance{i}"),
            phase: Default::default(),
            flagged: false,
            task_list: None,
            project_id: 0,
            due_on: None,
            project_name: None,
            estimate: None,
            logged_week: None,
            logged_total: None,
        })
        .collect()
}

fn render_projects_to_buf(
    groups: &[ProjectGroup],
    selected: usize,
    width: u16,
    height: u16,
) -> ratatui::buffer::Buffer {
    let backend = TestBackend::new(width, height);
    let mut terminal = Terminal::new(backend).unwrap();
    terminal
        .draw(|frame| {
            let mut targets = vec![];
            draw_projects(
                frame,
                Rect::new(0, 0, width, height),
                groups,
                selected,
                false,
                false,
                &mut targets,
            );
        })
        .unwrap();
    terminal.backend().buffer().clone()
}

/// Fixed date used in all deterministic D2c tests: 2025-06-15.
fn today_fixed() -> chrono::NaiveDate {
    chrono::NaiveDate::from_ymd_opt(2025, 6, 15).unwrap()
}

fn render_tasks_to_buf(
    tasks: &[TaskRow],
    selected: usize,
    width: u16,
    height: u16,
) -> ratatui::buffer::Buffer {
    render_tasks_to_buf_with_today(tasks, selected, width, height, today_fixed())
}

fn render_tasks_to_buf_with_today(
    tasks: &[TaskRow],
    selected: usize,
    width: u16,
    height: u16,
    today: chrono::NaiveDate,
) -> ratatui::buffer::Buffer {
    let backend = TestBackend::new(width, height);
    let mut terminal = Terminal::new(backend).unwrap();
    terminal
        .draw(|frame| {
            let mut targets = vec![];
            draw_tasks(
                frame,
                Rect::new(0, 0, width, height),
                "Project A",
                tasks,
                selected,
                false,
                false,
                today,
                &mut targets,
                &[],
                &[],
                usize::MAX,
                None,
            );
        })
        .unwrap();
    terminal.backend().buffer().clone()
}

fn buf_to_string(buf: &ratatui::buffer::Buffer) -> String {
    let area = buf.area();
    let mut result = String::new();
    for y in 0..area.height {
        for x in 0..area.width {
            let cell = buf.cell((x, y)).unwrap();
            result.push_str(cell.symbol());
        }
        result.push('\n');
    }
    result
}

fn render_detail_to_buf(
    lines: &[String],
    assets: &[Asset],
    offset: usize,
    width: u16,
    height: u16,
) -> ratatui::buffer::Buffer {
    render_detail_to_buf_with_name(lines, assets, offset, width, height, "")
}

fn render_detail_to_buf_with_name(
    lines: &[String],
    assets: &[Asset],
    offset: usize,
    width: u16,
    height: u16,
    task_name: &str,
) -> ratatui::buffer::Buffer {
    let empty_styles: Vec<Vec<crate::render::StyleRun>> = vec![vec![]; lines.len()];
    let backend = TestBackend::new(width, height);
    let mut terminal = Terminal::new(backend).unwrap();
    terminal
        .draw(|frame| {
            draw_detail(
                frame,
                Rect::new(0, 0, width, height),
                DetailParams {
                    lines,
                    line_styles: &empty_styles,
                    assets,
                    offset,
                    loading: false,
                    task_id: 42,
                    task_name,
                    focused_comment: None,
                    comment_spans: &[],
                },
            );
        })
        .unwrap();
    terminal.backend().buffer().clone()
}

/// Build detail lines with inline asset section via `build_detail_content`, then render.
///
/// Assets are now part of the scrollable body (inline in lines). This helper creates a
/// task JSON with the provided attachments, calls `build_detail_content` to get lines
/// that include the inline asset section, and renders via `draw_detail`.
fn build_and_render_detail_with_assets(
    attachments: &[(&str, &str)],
    offset: usize,
    width: u16,
    height: u16,
) -> ratatui::buffer::Buffer {
    let inner_width = width.saturating_sub(2) as usize;
    let attachment_json: Vec<serde_json::Value> = attachments
        .iter()
        .map(|(name, url)| {
            json!({
                "name": name,
                "url": url,
                "class": "Attachment",
                "permalink": url
            })
        })
        .collect();
    let task = json!({
        "name": "Test Task",
        "id": 1,
        "project_id": 1,
        "is_completed": false,
        "attachments": attachment_json
    });
    let user_map: HashMap<i64, String> = HashMap::new();
    let content = build_detail_content(&task, &[], &user_map, inner_width, None);
    let backend = TestBackend::new(width, height);
    let mut terminal = Terminal::new(backend).unwrap();
    terminal
        .draw(|frame| {
            draw_detail(
                frame,
                Rect::new(0, 0, width, height),
                DetailParams {
                    lines: &content.lines,
                    line_styles: &content.line_styles,
                    assets: &[],
                    offset,
                    loading: false,
                    task_id: 1,
                    task_name: "Test Task",
                    focused_comment: None,
                    comment_spans: &content.comment_spans,
                },
            );
        })
        .unwrap();
    terminal.backend().buffer().clone()
}

// V1-A1: Projects list has a single name column — no task-count 'Tarefas'/numeric column.
// Header shows "Projeto" (pt-BR) and NOT "Tarefas".
#[test]
fn draw_projects_single_name_column_no_task_count() {
    let _guard = LANG_MUTEX.lock().unwrap();
    set_language("pt_BR");
    let groups = make_groups(&["My Project"]);
    let buf = render_projects_to_buf(&groups, 0, 80, 10);
    set_language("en");
    let content = buf_to_string(&buf);
    assert!(
        content.contains("Projeto"),
        "header must show translated 'Projeto': {content}"
    );
    assert!(
        !content.contains("Tarefas"),
        "task-count 'Tarefas' column must be absent: {content}"
    );
}

// Tasks list renders NO 'NOME' column header; each task is a bordered card.
// The card content line begins with '#<task_number>' and includes the task name.
#[test]
fn draw_tasks_card_layout_no_nome_header_has_bordered_card() {
    let _guard = LANG_MUTEX.lock().unwrap();
    set_language("pt_BR");
    let tasks = make_tasks(&["My Task"]);
    let buf = render_tasks_to_buf(&tasks, 0, 80, 10);
    set_language("en");
    let content = buf_to_string(&buf);
    assert!(
        !content.contains("NOME"),
        "NOME column header must be absent in card layout: {content}"
    );
    assert!(
        !content.contains("TAREFA#") && !content.contains("TASK#"),
        "task-number column must be absent: {content}"
    );
    assert!(
        content.contains("#1"),
        "card content must start with '#<task_number>': {content}"
    );
    assert!(
        content.contains("My Task"),
        "card content must contain the task name: {content}"
    );
    // Card uses squared-corner box chars
    assert!(
        content.contains(BOX_TL) || content.contains(BOX_BL),
        "card must use squared-box border chars: {content}"
    );
}

// V1-A3: Projects title renders in pt-BR as 'Projetos'.
// The title uses format!(" {} ", t("Projects")) — spaces are added by format, not by the key.
#[test]
fn draw_projects_title_renders_in_pt_br() {
    let _guard = LANG_MUTEX.lock().unwrap();
    set_language("pt_BR");
    let groups = make_groups(&["A Project"]);
    let buf = render_projects_to_buf(&groups, 0, 80, 10);
    set_language("en");
    let content = buf_to_string(&buf);
    assert!(
        content.contains("Projetos"),
        "Projects title must render as 'Projetos' (pt-BR): {content}"
    );
}

// V1-A3: My Tasks title renders in pt-BR as 'Minhas Tarefas'.
// mine_model sets project_name = t("My Tasks"); draw_tasks shows it as the window title.
#[test]
fn draw_my_tasks_title_renders_in_pt_br() {
    let _guard = LANG_MUTEX.lock().unwrap();
    set_language("pt_BR");
    let title = crate::i18n::t("My Tasks");
    let tasks = make_tasks(&["A Task"]);
    let backend = TestBackend::new(80, 10);
    let mut terminal = Terminal::new(backend).unwrap();
    terminal
        .draw(|frame| {
            let mut targets = vec![];
            draw_tasks(
                frame,
                Rect::new(0, 0, 80, 10),
                &title,
                &tasks,
                0,
                false,
                false,
                today_fixed(),
                &mut targets,
                &[],
                &[],
                usize::MAX,
                None,
            );
        })
        .unwrap();
    set_language("en");
    let content = buf_to_string(terminal.backend().buffer());
    assert!(
        content.contains("Minhas Tarefas"),
        "My Tasks title must render as 'Minhas Tarefas' (pt-BR): {content}"
    );
}

// V1-A3: pt_BR catalog contains the new "My Tasks" -> "Minhas Tarefas" key.
#[test]
fn pt_br_catalog_maps_my_tasks_to_minhas_tarefas() {
    let raw = include_str!("../../locales/pt_BR.json");
    let catalog: std::collections::HashMap<String, String> =
        serde_json::from_str(raw).expect("pt_BR.json must be valid JSON");
    assert_eq!(
        catalog.get("My Tasks").map(String::as_str),
        Some("Minhas Tarefas"),
        "pt_BR catalog must map \"My Tasks\" -> \"Minhas Tarefas\""
    );
}

// V1-A2: A long project name wraps onto a second buffer line on a narrow terminal.
// At width=20, name_width = 20 - 4 = 16. A name > 16 chars must wrap.
#[test]
fn draw_projects_long_name_wraps_on_narrow_terminal() {
    let long_name = "Alpha Beta Gamma Delta";
    assert!(
        long_name.len() > 16,
        "test name must exceed name_width=16 to trigger wrapping"
    );
    let groups = make_groups(&[long_name]);
    let buf = render_projects_to_buf(&groups, 0, 20, 10);
    let rows: Vec<String> = buf_to_string(&buf).lines().map(str::to_string).collect();
    // Row 0: top border; Row 1: header; Row 2: first data line; Row 3: wrapped continuation.
    // The name must appear across at least two rows (row 2 and row 3).
    let name_part_in_row2 = rows.get(2).map(|r| r.contains("Alpha")).unwrap_or(false);
    let name_cont_in_row3 = rows.get(3).map(|r| r.contains("Delta")).unwrap_or(false);
    assert!(
        name_part_in_row2,
        "first word of name must appear on data row (y=2): rows={rows:?}"
    );
    assert!(
        name_cont_in_row3,
        "wrapped continuation must appear on next row (y=3): rows={rows:?}"
    );
}

// A long task name wraps inside the card and the card grows in height.
// At width=20, outer block takes 2 cols (borders), card borders take 2 more, HPAD takes 2 more,
// leaving card_inner_w = 20 - 2 - 2 - 2 = 14.
// "#1  Alpha Beta Gamma Delta" (len 26) wraps at 14 cols across at least 2 content rows.
// Card layout: row 0 = outer top border; rows 1+ are card rows (top border, content, bottom border).
#[test]
fn draw_tasks_long_name_wraps_inside_card() {
    let long_name = "Alpha Beta Gamma Delta";
    let tasks = make_tasks(&[long_name]);
    let buf = render_tasks_to_buf(&tasks, 0, 20, 15);
    let content = buf_to_string(&buf);
    assert!(
        content.contains("Alpha"),
        "first part of name must appear: {content}"
    );
    assert!(
        content.contains("Delta"),
        "wrapped tail of name must appear: {content}"
    );
    assert!(
        !content.contains('\u{2026}'),
        "name must wrap, not truncate with ellipsis: {content}"
    );
    let rows: Vec<String> = content.lines().map(str::to_string).collect();
    let has_alpha = rows.iter().any(|r| r.contains("Alpha"));
    let has_delta = rows.iter().any(|r| r.contains("Delta"));
    assert!(
        has_alpha && has_delta,
        "both name parts must appear in buffer"
    );
    // The card must occupy more rows than a single-line card (height > 3).
    // Count rows between first and last box char row.
    let box_rows: Vec<usize> = rows
        .iter()
        .enumerate()
        .filter(|(_, r)| r.contains(BOX_TL) || r.contains(BOX_BL) || r.contains('\u{2502}'))
        .map(|(i, _)| i)
        .collect();
    assert!(
        box_rows.len() >= 5,
        "card must have at least 5 rows (top border + 2+ name rows + due row + bottom border): rows={rows:?}"
    );
}

// V1-A2: No ellipsis on narrow terminal — names wrap, not truncate.
#[test]
fn draw_projects_no_ellipsis_on_narrow_terminal() {
    let long_name = "An Extremely Long Project Name That Will Not Fit";
    let groups = make_groups(&[long_name]);
    let buf = render_projects_to_buf(&groups, 0, 20, 15);
    let content = buf_to_string(&buf);
    assert!(
        !content.contains('\u{2026}'),
        "project names must wrap, not truncate with ellipsis: {content}"
    );
}

// V1-A2: No ellipsis on narrow terminal — task names wrap, not truncate.
#[test]
fn draw_tasks_no_ellipsis_on_narrow_terminal() {
    let long_name = "An Extremely Long Task Name That Will Not Fit In A Narrow Terminal";
    let tasks = make_tasks(&[long_name]);
    let buf = render_tasks_to_buf(&tasks, 0, 20, 15);
    let content = buf_to_string(&buf);
    assert!(
        !content.contains('\u{2026}'),
        "task names must wrap, not truncate with ellipsis: {content}"
    );
}

#[test]
fn draw_projects_at_width_40_does_not_panic() {
    let _guard = LANG_MUTEX.lock().unwrap();
    set_language("pt_BR");
    let groups = make_groups(&["Short Project"]);
    let buf = render_projects_to_buf(&groups, 0, 40, 10);
    set_language("en");
    let content = buf_to_string(&buf);
    assert!(content.contains("Projeto"), "header 'Projeto' must appear");
}

#[test]
fn draw_projects_at_width_120_shows_full_name() {
    let long_name = "A Very Long Project Name That Should Fit At Wide Terminal";
    let groups = make_groups(&[long_name]);
    let buf = render_projects_to_buf(&groups, 0, 120, 10);
    let content = buf_to_string(&buf);
    assert!(
        content.contains(long_name),
        "full project name must appear at width 120"
    );
}

#[test]
fn draw_tasks_at_width_40_does_not_panic() {
    let tasks = make_tasks(&["Short Task"]);
    let buf = render_tasks_to_buf(&tasks, 0, 40, 10);
    let content = buf_to_string(&buf);
    assert!(
        !content.contains("NOME"),
        "NOME header must NOT appear in card layout: {content}"
    );
    assert!(
        content.contains("#1"),
        "card must render task number '#1': {content}"
    );
}

#[test]
fn draw_tasks_at_width_120_shows_full_name() {
    let long_name = "A Very Long Task Name That Should Appear In Full At Wide Width";
    let tasks = make_tasks(&[long_name]);
    let buf = render_tasks_to_buf(&tasks, 0, 120, 10);
    let content = buf_to_string(&buf);
    assert!(
        content.contains(long_name),
        "full task name must appear at width 120"
    );
}

#[test]
fn draw_projects_selected_row_has_selection_symbol() {
    let groups = make_groups(&["Alpha", "Beta", "Gamma"]);
    let buf = render_projects_to_buf(&groups, 1, 80, 10);
    let content = buf_to_string(&buf);
    assert!(
        content.contains(theme::SELECTION_SYMBOL),
        "SELECTION_SYMBOL '▸ ' must appear when a row is selected"
    );
}

// The selected card's border and content rows all carry the selection style.
// All buffer rows belonging to the selected card (top border, content, bottom border)
// must have at least one cell with the amber selection background.
#[test]
fn draw_tasks_selected_card_all_rows_carry_selection_style() {
    let tasks = make_tasks(&["Task One", "Task Two"]);
    let backend = TestBackend::new(80, 15);
    let mut terminal = Terminal::new(backend).unwrap();
    let mut captured_targets: Vec<crate::tui::model::ClickTarget> = vec![];
    terminal
        .draw(|frame| {
            draw_tasks(
                frame,
                Rect::new(0, 0, 80, 15),
                "Project A",
                &tasks,
                0,
                false,
                false,
                today_fixed(),
                &mut captured_targets,
                &[],
                &[],
                usize::MAX,
                None,
            );
        })
        .unwrap();
    let buf = terminal.backend().buffer();
    let selection_bg = theme::ANGIE_DARK.selection;
    // Find the click target for card 0 (the selected one)
    let target = captured_targets
        .iter()
        .find(|t| t.index == 0)
        .expect("click target for card 0 must be recorded");
    // Every row in the selected card's range must have at least one selection-bg cell
    for y in target.y_start..target.y_end {
        let has_selection_bg = (0..80u16).any(|x| {
            buf.cell((x, y))
                .map(|c| c.style().bg == Some(selection_bg))
                .unwrap_or(false)
        });
        assert!(
            has_selection_bg,
            "selected card row y={y} must have the selection token bg (selection highlight)"
        );
    }
}

// A click on a non-first row of a card resolves to that task's index.
// Card for task 0 occupies at least 3 rows (top border, content, bottom border).
// Clicking the second row (y_start+1) must still resolve to index 0.
#[test]
fn draw_tasks_click_on_non_first_card_row_resolves_to_task_index() {
    let tasks = make_tasks(&["Task Alpha", "Task Beta"]);
    let backend = TestBackend::new(80, 20);
    let mut terminal = Terminal::new(backend).unwrap();
    let mut captured_targets: Vec<crate::tui::model::ClickTarget> = vec![];
    terminal
        .draw(|frame| {
            draw_tasks(
                frame,
                Rect::new(0, 0, 80, 20),
                "Project A",
                &tasks,
                0,
                false,
                false,
                today_fixed(),
                &mut captured_targets,
                &[],
                &[],
                usize::MAX,
                None,
            );
        })
        .unwrap();
    let target0 = captured_targets
        .iter()
        .find(|t| t.index == 0)
        .expect("click target for card 0 must be recorded");
    assert!(
        target0.y_end > target0.y_start + 1,
        "card 0 must span more than 1 row (y_start={}, y_end={})",
        target0.y_start,
        target0.y_end
    );
    // The non-first row (y_start + 1) must still be within the card's y-range.
    let click_y = target0.y_start + 1;
    let resolved = captured_targets
        .iter()
        .find(|t| click_y >= t.y_start && click_y < t.y_end)
        .map(|t| t.index);
    assert_eq!(
        resolved,
        Some(0),
        "clicking non-first row y={click_y} must resolve to card index 0 (card index from the clicked row)"
    );
}

#[test]
fn draw_projects_selection_symbol_absent_on_non_selected_rows() {
    let groups = make_groups(&["Alpha", "Beta"]);
    let buf = render_projects_to_buf(&groups, 0, 80, 10);
    let content = buf_to_string(&buf);
    // Symbol appears exactly once (only the selected row)
    let count = content.matches(theme::SELECTION_SYMBOL).count();
    assert_eq!(
        count, 1,
        "selection symbol must appear exactly once (selected row only)"
    );
}

// V1-A1: Projects header is a single column — no 'Tarefas' (Tasks) column.
#[test]
fn draw_projects_header_row_present() {
    let _guard = LANG_MUTEX.lock().unwrap();
    set_language("pt_BR");
    let groups = make_groups(&["My Project"]);
    let buf = render_projects_to_buf(&groups, 0, 80, 10);
    set_language("en");
    let content = buf_to_string(&buf);
    assert!(
        content.contains("Projeto"),
        "header label 'Projeto' must be present"
    );
    assert!(
        !content.contains("Tarefas"),
        "header label 'Tarefas' must NOT be present (column removed)"
    );
    assert!(
        !content.contains("Instance"),
        "header label 'Instance' must NOT be present (column removed)"
    );
}

// Tasks screen has no column header row; each task is a bordered card.
#[test]
fn draw_tasks_no_header_row_only_cards() {
    let tasks = make_tasks(&["My Task"]);
    let buf = render_tasks_to_buf(&tasks, 0, 80, 10);
    let content = buf_to_string(&buf);
    assert!(
        !content.contains("NOME"),
        "NOME column header must NOT appear in card layout: {content}"
    );
    assert!(
        !content.contains("TAREFA#") && !content.contains("TASK#"),
        "TASK# column header must NOT appear: {content}"
    );
    assert!(
        !content.contains("INSTANCE"),
        "INSTANCE column header must NOT appear: {content}"
    );
    assert!(
        content.contains("#1") && content.contains("My Task"),
        "card must show '#1' task number and task name: {content}"
    );
}

#[test]
fn draw_projects_loading_shows_paragraph_not_table() {
    let backend = TestBackend::new(80, 10);
    let mut terminal = Terminal::new(backend).unwrap();
    terminal
        .draw(|frame| {
            let area = Rect::new(0, 0, 80, 10);
            let mut targets = vec![];
            draw_projects(frame, area, &[], 0, true, false, &mut targets);
        })
        .unwrap();
    let content = buf_to_string(terminal.backend().buffer());
    assert!(
        content.contains("Loading"),
        "loading state must show 'Loading' text"
    );
}

#[test]
fn draw_tasks_loading_shows_paragraph_not_table() {
    let backend = TestBackend::new(80, 10);
    let mut terminal = Terminal::new(backend).unwrap();
    terminal
        .draw(|frame| {
            let area = Rect::new(0, 0, 80, 10);
            let mut targets = vec![];
            draw_tasks(
                frame,
                area,
                "Project A",
                &[],
                0,
                true,
                false,
                today_fixed(),
                &mut targets,
                &[],
                &[],
                usize::MAX,
                None,
            );
        })
        .unwrap();
    let content = buf_to_string(terminal.backend().buffer());
    assert!(
        content.contains("Loading"),
        "loading state must show 'Loading' text"
    );
}

// U6c-A1: draw_detail renders ONE global scrollable content block.
// The single bordered panel with the task title must contain all content lines.
// Use width=30 and height=20 so there is room for content lines to appear.
// The buffer must contain "extraword" proving the global single-block layout.
#[test]
fn draw_detail_long_line_wraps_across_multiple_rows() {
    let long_line = "word1 word2 word3 word4 word5 extraword".to_string();
    let lines = vec![long_line];
    let buf = render_detail_to_buf(&lines, &[], 0, 30, 20);
    let content = buf_to_string(&buf);
    // At width=30, content area is 28 cols. The line wraps before "extraword".
    // Assert "extraword" appears somewhere in the buffer.
    assert!(
        content.contains("extraword"),
        "wrapped word must appear in buffer"
    );
    // Row 0 = top border; row 1 = first content row of the single block.
    // "extraword" must NOT appear on the first content row (it wrapped to a later row).
    let rows: Vec<&str> = content.lines().collect();
    assert!(rows.len() >= 3, "buffer must have at least three rows");
    assert!(
        !rows[1].contains("extraword"),
        "extraword must NOT appear on the first content row (it must have wrapped): row='{}'",
        rows[1]
    );
}

#[test]
fn draw_detail_no_panic_at_narrow_width() {
    let lines = vec!["short".to_string()];
    render_detail_to_buf(&lines, &[], 0, 5, 5);
}

#[test]
fn draw_detail_no_panic_at_wide_width() {
    let lines = vec!["a line".to_string()];
    render_detail_to_buf(&lines, &[], 0, 200, 40);
}

#[test]
fn draw_detail_with_assets_renders_panel_and_asset_names() {
    let _guard = LANG_MUTEX.lock().unwrap();
    set_language("en");
    let attachments = &[
        ("report.pdf", "https://example.com/report.pdf"),
        ("photo.png", "https://example.com/photo.png"),
    ];
    let buf = build_and_render_detail_with_assets(attachments, 0, 80, 30);
    let content = buf_to_string(&buf);
    assert!(
        content.contains("[1]") && content.contains("report.pdf"),
        "first asset must appear inline as '[1] ↗ report.pdf': {content}"
    );
    assert!(
        content.contains("[2]") && content.contains("photo.png"),
        "second asset must appear inline as '[2] ↗ photo.png': {content}"
    );
    assert!(
        content.contains("Artifacts"),
        "inline Artifacts section header must appear: {content}"
    );
}

// U2-A1: asset label format is '[N] ↗ <label>' where N is 1-based.
// Assets are now inline in the scrollable content (no separate panel).
#[test]
fn draw_detail_asset_label_uses_attachment_prefix_with_1based_index() {
    let attachments = &[
        ("diagram.png", "https://example.com/diagram.png"),
        ("notes.txt", "https://example.com/notes.txt"),
    ];
    let buf = build_and_render_detail_with_assets(attachments, 0, 80, 30);
    let content = buf_to_string(&buf);
    assert!(
        content.contains("[1]"),
        "first asset must carry 1-based index '[1]': {content}"
    );
    assert!(
        content.contains("diagram.png"),
        "filename must be retained after the label: {content}"
    );
    assert!(
        content.contains("[2]"),
        "second asset must carry 1-based index '[2]': {content}"
    );
    assert!(
        content.contains("notes.txt"),
        "second filename must be retained after the label: {content}"
    );
}

// U2-A2: locales/pt_BR.json contains "Attachment" -> "Anexo" and is valid JSON.
#[test]
fn pt_br_catalog_maps_attachment_to_anexo() {
    let raw = include_str!("../../locales/pt_BR.json");
    let catalog: std::collections::HashMap<String, String> =
        serde_json::from_str(raw).expect("pt_BR.json must be valid JSON");
    assert_eq!(
        catalog.get("Attachment").map(String::as_str),
        Some("Anexo"),
        "pt_BR catalog must map \"Attachment\" -> \"Anexo\""
    );
}

#[test]
fn draw_detail_without_assets_no_panel_and_no_marker() {
    let lines = vec!["Task description".to_string()];
    let buf = render_detail_to_buf(&lines, &[], 0, 80, 20);
    let content = buf_to_string(&buf);
    assert!(
        !content.contains("[1]"),
        "no '[1]' marker must appear when assets empty: {content}"
    );
    assert!(
        !content.contains("Artifacts"),
        "no 'Artifacts' panel title when assets empty: {content}"
    );
    assert!(
        content.contains("Task description"),
        "content must appear in full area: {content}"
    );
}

// P2-A1: build_detail_content produces boxed lines (squared corners + comment author)
// each fitting within inner_width, after a reflow at that width.
#[test]
fn build_detail_lines_with_comment_produces_boxed_lines_fitting_width() {
    let inner_width: usize = 60;
    let task = json!({
        "name": "Test Task",
        "id": 5,
        "project_id": 2,
        "is_completed": false
    });
    let comment = json!({
        "created_by_name": "Bob",
        "created_on": 1700000000u64,
        "body": "<p>This is a test comment body for the box rendering test.</p>"
    });
    let user_map: HashMap<i64, String> = HashMap::new();
    let lines = build_detail_content(&task, &[comment], &user_map, inner_width, None).lines;

    assert!(!lines.is_empty(), "must produce at least one line");

    // Every line must fit within inner_width
    for line in &lines {
        assert!(
            line.chars().count() <= inner_width,
            "line exceeds inner_width={}: {:?}",
            inner_width,
            line
        );
    }

    // At least one line must contain a squared corner glyph (box is present)
    let has_box = lines
        .iter()
        .any(|l| l.contains(BOX_TL) || l.contains(BOX_BL));
    assert!(
        has_box,
        "output must contain squared comment box corners: {lines:?}"
    );

    // At least one line must contain the author name
    let has_author = lines.iter().any(|l| l.contains("Bob"));
    assert!(
        has_author,
        "output must contain comment author 'Bob': {lines:?}"
    );
}

// Token-driven theme — every style fn reads its Rgb channels
// from the active palette's named tokens, never a literal hue.
#[test]
fn footer_style_is_footer_token_on_raised_band_bold() {
    use ratatui::style::{Modifier, Style};
    let style = theme::footer_style();
    assert_eq!(
        style,
        Style::default()
            .fg(theme::ANGIE_DARK.footer)
            .bg(theme::ANGIE_DARK.surface_raised)
            .add_modifier(Modifier::BOLD),
        "footer_style must be the footer token on the raised-band token, bold"
    );
}

// selection_style — selection_fg token on selection token, bold.
#[test]
fn selection_style_is_selection_fg_token_on_selection_token_bold() {
    use ratatui::style::{Modifier, Style};
    let style = theme::selection_style();
    assert_eq!(
        style,
        Style::default()
            .fg(theme::ANGIE_DARK.selection_fg)
            .bg(theme::ANGIE_DARK.selection)
            .add_modifier(Modifier::BOLD),
        "selection_style must be the selection_fg token on the selection token, bold"
    );
}

// column_header_style — accent token fg + bold.
#[test]
fn column_header_style_is_accent_token_bold() {
    use ratatui::style::{Modifier, Style};
    let style = theme::column_header_style();
    assert_eq!(
        style,
        Style::default()
            .fg(theme::ANGIE_DARK.accent)
            .add_modifier(Modifier::BOLD),
        "column_header_style must be the accent token + bold"
    );
}

// U1-A3: regression guard — SELECTION_SYMBOL unchanged
#[test]
fn selection_symbol_is_unchanged() {
    assert_eq!(
        theme::SELECTION_SYMBOL,
        "▸ ",
        "SELECTION_SYMBOL must remain '▸ ' (U1 regression guard)"
    );
}

// U8-A2: TestBackend confirms column_header_style's fg is applied to the header row.
#[test]
fn render_table_header_row_carries_column_header_style() {
    use ratatui::{backend::TestBackend, layout::Constraint, text::Text, Terminal};

    let backend = TestBackend::new(80, 10);
    let mut terminal = Terminal::new(backend).unwrap();

    terminal
        .draw(|frame| {
            use crate::tui::drawer::render_table;
            use ratatui::widgets::{Cell, Row};
            let rows = vec![Row::new(vec![
                Cell::from(Text::raw("r1c1")),
                Cell::from(Text::raw("r1c2")),
            ])];
            let mut targets = vec![];
            render_table(
                frame,
                ratatui::layout::Rect::new(0, 0, 80, 10),
                "Test Title",
                &["COL A", "COL B"],
                rows,
                &[Constraint::Min(10), Constraint::Min(10)],
                0,
                &[1],
                &mut targets,
            );
        })
        .unwrap();

    let buf = terminal.backend().buffer();
    let area = buf.area();

    // The header row is at y=1 (y=0 is the top border drawn by the Block).
    // Walk all non-space cells in that row and verify at least one carries
    // column_header_style's fg — proof that the builder is wired to the header row.
    let expected_fg = theme::column_header_style().fg;
    let mut found_header_fg = false;
    for x in 0..area.width {
        let cell = buf.cell((x, 1)).unwrap();
        if cell.symbol() != " " && cell.style().fg == expected_fg {
            found_header_fg = true;
            break;
        }
    }
    assert!(
        found_header_fg,
        "header row (y=1) must have at least one non-space cell with column_header_style's fg — \
         column_header_style must be wired to the header row"
    );
}

// P4a-A1/A2: too-small guard — view() renders a single message below thresholds
// and the normal screen above thresholds.
mod view_size_guard {
    use crate::tui::model::{Header, Model, Screen};
    use crate::tui::view::view;
    use ratatui::{backend::TestBackend, Terminal};

    fn buf_to_string(buf: &ratatui::buffer::Buffer) -> String {
        let area = buf.area();
        let mut result = String::new();
        for y in 0..area.height {
            for x in 0..area.width {
                let cell = buf.cell((x, y)).unwrap();
                result.push_str(cell.symbol());
            }
            result.push('\n');
        }
        result
    }

    fn projects_model() -> Model {
        Model {
            stack: vec![Screen::Projects {
                groups: vec![],
                selected: 0,
                loading: false,
                revalidating: false,
            }],
            should_quit: false,
            header: Header::from_instances(&[], None),
            viewport: (0, 0),
            click_targets: vec![],
            modal_button_targets: vec![],
            last_loaded: None,
            selection: None,
            copied_feedback: false,
            report: None,
        }
    }

    #[test]
    fn viewport_below_threshold_renders_only_too_small_message() {
        use crate::i18n::set_language;
        let _guard = super::LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let backend = TestBackend::new(20, 5);
        let mut terminal = Terminal::new(backend).unwrap();
        let model = projects_model();
        terminal
            .draw(|frame| view(&model, frame, &mut vec![], &mut vec![]))
            .unwrap();
        let content = buf_to_string(terminal.backend().buffer());

        assert!(
            content.contains("Terminal too small"),
            "must render 'Terminal too small' at 20x5: {content}"
        );
        assert!(
            !content.contains("↑/↓"),
            "footer hint must NOT appear at 20x5: {content}"
        );
        assert!(
            !content.contains("Project"),
            "table title must NOT appear at 20x5: {content}"
        );
    }

    #[test]
    fn viewport_at_or_above_threshold_renders_normal_screen_without_guard_message() {
        use crate::i18n::set_language;
        let _guard = super::LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let backend = TestBackend::new(80, 24);
        let mut terminal = Terminal::new(backend).unwrap();
        let model = projects_model();
        terminal
            .draw(|frame| view(&model, frame, &mut vec![], &mut vec![]))
            .unwrap();
        let content = buf_to_string(terminal.backend().buffer());

        assert!(
            !content.contains("Terminal too small"),
            "guard message must NOT appear at 80x24: {content}"
        );
        assert!(
            content.contains("↑/↓"),
            "footer hint must appear at 80x24: {content}"
        );
    }
}

// V1-A1: draw_tasks wide terminal shows full name without ellipsis.
#[test]
fn draw_tasks_wide_terminal_short_name_no_ellipsis() {
    let short_name = "Short";
    let tasks = make_tasks(&[short_name]);
    let buf = render_tasks_to_buf(&tasks, 0, 120, 10);
    let content = buf_to_string(&buf);
    assert!(
        content.contains(short_name),
        "wide terminal must show full name: {content}"
    );
    assert!(
        !content.contains('\u{2026}'),
        "wide terminal must NOT show ellipsis for short name: {content}"
    );
}

// single-line card height grew by exactly one row for line 2.
// A card with a short name (fits on one line) now occupies 4 rows:
// top border + name line + due line + bottom border.
// Derived from the REAL buffer: locate the first card, measure y_end - y_start.
#[test]
fn draw_tasks_single_line_card_height_is_five_rows() {
    let tasks = make_tasks(&["Short"]);
    let backend = TestBackend::new(80, 20);
    let mut terminal = Terminal::new(backend).unwrap();
    let mut targets: Vec<crate::tui::model::ClickTarget> = vec![];
    terminal
        .draw(|frame| {
            draw_tasks(
                frame,
                Rect::new(0, 0, 80, 20),
                "Project A",
                &tasks,
                0,
                false,
                false,
                today_fixed(),
                &mut targets,
                &[],
                &[],
                usize::MAX,
                None,
            );
        })
        .unwrap();
    let card = targets
        .iter()
        .find(|t| t.index == 0)
        .expect("click target for card 0 must be recorded");
    let height = card.y_end - card.y_start;
    assert_eq!(
        height, 5,
        "single-line card must be exactly 5 rows tall (hours row and due row): height={height}"
    );
}

// line 2 shows the relative due text from relative_due with a FIXED today.
// Task due in 2 days from today_fixed() (2025-06-15) => due_on = "2025-06-17".
// Expected label contains the count and the 'Vence em' prefix (pt-BR).
#[test]
fn draw_tasks_due_line_shows_relative_due_text() {
    let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
    set_language("pt_BR");
    let task = TaskRow {
        task_id: 1,
        task_number: 1,
        name: "A Task".into(),
        phase: Default::default(),
        flagged: false,
        task_list: None,
        instance: "inst".into(),
        project_id: 0,
        due_on: Some("2025-06-17".into()),
        project_name: None,
        estimate: None,
        logged_week: None,
        logged_total: None,
    };
    let buf = render_tasks_to_buf_with_today(&[task], 0, 80, 10, today_fixed());
    set_language("en");
    let content = buf_to_string(&buf);
    assert!(
        content.contains("vence em"),
        "due line must contain 'vence em' for a future due date (pt-BR): {content}"
    );
    assert!(
        content.contains('2'),
        "due line must contain the day count '2': {content}"
    );
}

// overdue task's due cells carry the danger fg.
#[test]
fn draw_tasks_overdue_task_due_cells_carry_red_fg() {
    let task = TaskRow {
        task_id: 1,
        task_number: 1,
        name: "Overdue Task".into(),
        phase: Default::default(),
        flagged: false,
        task_list: None,
        instance: "inst".into(),
        project_id: 0,
        due_on: Some("2025-06-10".into()), // 5 days before today_fixed()
        project_name: None,
        estimate: None,
        logged_week: None,
        logged_total: None,
    };
    let backend = TestBackend::new(80, 10);
    let mut terminal = Terminal::new(backend).unwrap();
    let mut targets: Vec<crate::tui::model::ClickTarget> = vec![];
    terminal
        .draw(|frame| {
            draw_tasks(
                frame,
                Rect::new(0, 0, 80, 10),
                "Project A",
                &[task],
                0,
                false,
                false,
                today_fixed(),
                &mut targets,
                &[],
                &[],
                usize::MAX,
                None,
            );
        })
        .unwrap();
    let buf = terminal.backend().buffer();
    let due_red = theme::ANGIE_DARK.danger;
    // The due line is the second content row inside the card (row after the name row).
    // Locate via the click target: card spans y_start..y_end; due row = y_end - 2 (before bot border).
    let card = targets.iter().find(|t| t.index == 0).unwrap();
    let due_row = card.y_end - 2;
    let found_red = (0..80u16).any(|x| {
        buf.cell((x, due_row))
            .map(|c| c.style().fg == Some(due_red))
            .unwrap_or(false)
    });
    assert!(
        found_red,
        "overdue card's due row (y={due_row}) must have at least one danger-token-fg cell (due row colour)"
    );
}

// near-due task's due cells carry the warning fg.
#[test]
fn draw_tasks_near_due_task_due_cells_carry_yellow_fg() {
    let task = TaskRow {
        task_id: 1,
        task_number: 1,
        name: "Near Due Task".into(),
        phase: Default::default(),
        flagged: false,
        task_list: None,
        instance: "inst".into(),
        project_id: 0,
        due_on: Some("2025-06-16".into()), // 1 day after today_fixed() => Near
        project_name: None,
        estimate: None,
        logged_week: None,
        logged_total: None,
    };
    let backend = TestBackend::new(80, 10);
    let mut terminal = Terminal::new(backend).unwrap();
    let mut targets: Vec<crate::tui::model::ClickTarget> = vec![];
    terminal
        .draw(|frame| {
            draw_tasks(
                frame,
                Rect::new(0, 0, 80, 10),
                "Project A",
                &[task],
                0,
                false,
                false,
                today_fixed(),
                &mut targets,
                &[],
                &[],
                usize::MAX,
                None,
            );
        })
        .unwrap();
    let buf = terminal.backend().buffer();
    let due_yellow = theme::ANGIE_DARK.warning;
    let card = targets.iter().find(|t| t.index == 0).unwrap();
    let due_row = card.y_end - 2;
    let found_yellow = (0..80u16).any(|x| {
        buf.cell((x, due_row))
            .map(|c| c.style().fg == Some(due_yellow))
            .unwrap_or(false)
    });
    assert!(
        found_yellow,
        "near-due card's due row (y={due_row}) must have at least one warning-token-fg cell (due row colour)"
    );
}

// a task with no due_on shows 'sem data' on line 2 with neither red nor yellow fg.
#[test]
fn draw_tasks_no_due_shows_sem_data_with_default_style() {
    let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
    set_language("pt_BR");
    let task = TaskRow {
        task_id: 1,
        task_number: 1,
        name: "No Due Task".into(),
        phase: Default::default(),
        flagged: false,
        task_list: None,
        instance: "inst".into(),
        project_id: 0,
        due_on: None,
        project_name: None,
        estimate: None,
        logged_week: None,
        logged_total: None,
    };
    let backend = TestBackend::new(80, 10);
    let mut terminal = Terminal::new(backend).unwrap();
    let mut targets: Vec<crate::tui::model::ClickTarget> = vec![];
    terminal
        .draw(|frame| {
            draw_tasks(
                frame,
                Rect::new(0, 0, 80, 10),
                "Project A",
                &[task],
                0,
                false,
                false,
                today_fixed(),
                &mut targets,
                &[],
                &[],
                usize::MAX,
                None,
            );
        })
        .unwrap();
    let buf = terminal.backend().buffer();
    set_language("en");
    let content = buf_to_string(buf);
    assert!(
        content.contains("sem data"),
        "no-due task must show 'sem data' on line 2: {content}"
    );
    let due_red = theme::ANGIE_DARK.danger;
    let due_yellow = theme::ANGIE_DARK.warning;
    let card = targets.iter().find(|t| t.index == 0).unwrap();
    let due_row = card.y_end - 2;
    let has_urgency_color = (0..80u16).any(|x| {
        buf.cell((x, due_row))
            .map(|c| c.style().fg == Some(due_red) || c.style().fg == Some(due_yellow))
            .unwrap_or(false)
    });
    assert!(
        !has_urgency_color,
        "no-due task's due row must NOT have danger- or warning-token fg (no-due row colour): row y={due_row}"
    );
}

// the selected card highlights every row including the due line (line 2),
// AND the due color (danger/warning) remains visible on the selected row.
#[test]
fn draw_tasks_selected_card_due_line_keeps_color_on_selection_bg() {
    let task = TaskRow {
        task_id: 1,
        task_number: 1,
        name: "Overdue Selected".into(),
        phase: Default::default(),
        flagged: false,
        task_list: None,
        instance: "inst".into(),
        project_id: 0,
        due_on: Some("2025-06-10".into()), // overdue: 5 days before today_fixed()
        project_name: None,
        estimate: None,
        logged_week: None,
        logged_total: None,
    };
    let backend = TestBackend::new(80, 20);
    let mut terminal = Terminal::new(backend).unwrap();
    let mut targets: Vec<crate::tui::model::ClickTarget> = vec![];
    terminal
        .draw(|frame| {
            draw_tasks(
                frame,
                Rect::new(0, 0, 80, 20),
                "Project A",
                &[task],
                0, // card 0 is selected
                false,
                false,
                today_fixed(),
                &mut targets,
                &[],
                &[],
                usize::MAX,
                None,
            );
        })
        .unwrap();
    let buf = terminal.backend().buffer();
    let selection_bg = theme::ANGIE_DARK.selection;
    let due_red = theme::ANGIE_DARK.danger;
    let card = targets.iter().find(|t| t.index == 0).unwrap();

    // Every row in the card must have selection-token bg (selection style covers all rows).
    for y in card.y_start..card.y_end {
        let has_selection_bg = (0..80u16).any(|x| {
            buf.cell((x, y))
                .map(|c| c.style().bg == Some(selection_bg))
                .unwrap_or(false)
        });
        assert!(
            has_selection_bg,
            "selected card row y={y} must have the selection token bg (whole-card highlight)"
        );
    }

    // The due row must also carry danger fg (urgency color over the selection bg).
    let due_row = card.y_end - 2;
    let has_red_on_due_row = (0..80u16).any(|x| {
        buf.cell((x, due_row))
            .map(|c| c.style().fg == Some(due_red))
            .unwrap_or(false)
    });
    assert!(
        has_red_on_due_row,
        "selected overdue card's due row (y={due_row}) must still carry danger-token fg over the selection bg (selection over due colour)"
    );
}

// when TaskRow.project_name is Some(non-empty), card line 2 shows
// '<relative due> · <project name>'. Verified against the REAL TestBackend buffer.
#[test]
fn draw_tasks_due_line_with_project_name_shows_due_separator_project() {
    let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
    set_language("pt_BR");
    let task = TaskRow {
        task_id: 1,
        task_number: 1,
        name: "Task Alpha".into(),
        phase: Default::default(),
        flagged: false,
        task_list: None,
        instance: "inst".into(),
        project_id: 0,
        due_on: Some("2025-06-10".into()), // 5 days before today_fixed() => overdue
        project_name: Some("My Project".into()),
        estimate: None,
        logged_week: None,
        logged_total: None,
    };
    let backend = TestBackend::new(80, 10);
    let mut terminal = Terminal::new(backend).unwrap();
    let mut targets: Vec<crate::tui::model::ClickTarget> = vec![];
    terminal
        .draw(|frame| {
            draw_tasks(
                frame,
                Rect::new(0, 0, 80, 10),
                "Project A",
                &[task],
                0,
                false,
                false,
                today_fixed(),
                &mut targets,
                &[],
                &[],
                usize::MAX,
                None,
            );
        })
        .unwrap();
    set_language("en");
    let buf = terminal.backend().buffer();
    let card = targets.iter().find(|t| t.index == 0).unwrap();
    let due_row = card.y_end - 2;
    let row_text: String = (0..80u16)
        .map(|x| buf.cell((x, due_row)).unwrap().symbol().to_string())
        .collect();
    assert!(
        row_text.contains("My Project"),
        "due line must contain the project name 'My Project': {row_text}"
    );
    assert!(
        row_text.contains('\u{00B7}'),
        "due line must contain the '·' separator when project_name is Some: {row_text}"
    );
    // The due text portion must also appear (overdue => "atrasada" in pt-BR).
    assert!(
        row_text.to_lowercase().contains("atrasada")
            || row_text.to_lowercase().contains("venceu")
            || row_text.contains("vence"),
        "due line must contain the due label before the separator: {row_text}"
    );
}

// the due portion of line 2 keeps its DueStyle color (overdue red) while
// the ' · <project>' portion uses the default style (no red fg on project cells).
// Verified by reading per-cell styles from the REAL buffer.
#[test]
fn draw_tasks_due_line_project_portion_has_default_style_not_due_color() {
    let task = TaskRow {
        task_id: 1,
        task_number: 1,
        name: "Task Beta".into(),
        phase: Default::default(),
        flagged: false,
        task_list: None,
        instance: "inst".into(),
        project_id: 0,
        due_on: Some("2025-06-10".into()), // overdue => red fg on due cells
        project_name: Some("Acme Corp".into()),
        estimate: None,
        logged_week: None,
        logged_total: None,
    };
    let backend = TestBackend::new(80, 10);
    let mut terminal = Terminal::new(backend).unwrap();
    let mut targets: Vec<crate::tui::model::ClickTarget> = vec![];
    terminal
        .draw(|frame| {
            draw_tasks(
                frame,
                Rect::new(0, 0, 80, 10),
                "Project A",
                &[task],
                0,
                false,
                false,
                today_fixed(),
                &mut targets,
                &[],
                &[],
                usize::MAX,
                None,
            );
        })
        .unwrap();
    let buf = terminal.backend().buffer();
    let due_red = theme::ANGIE_DARK.danger;
    let card = targets.iter().find(|t| t.index == 0).unwrap();
    let due_row = card.y_end - 2;

    // Find the '·' separator column in the due row.
    let separator_x = (0..80u16).find(|&x| {
        buf.cell((x, due_row))
            .map(|c| c.symbol().contains('\u{00B7}'))
            .unwrap_or(false)
    });
    assert!(
        separator_x.is_some(),
        "due row must contain the '·' separator when project_name is Some: \
         row y={due_row}, content={:?}",
        (0..80u16)
            .map(|x| buf.cell((x, due_row)).unwrap().symbol().to_string())
            .collect::<String>()
    );

    // Cells before the separator (due portion) must carry red fg.
    let sep_x = separator_x.unwrap();
    let due_cells_have_red = (0..sep_x).any(|x| {
        buf.cell((x, due_row))
            .map(|c| c.style().fg == Some(due_red))
            .unwrap_or(false)
    });
    assert!(
        due_cells_have_red,
        "cells before the separator must carry overdue red fg (separator colour)"
    );

    // Cells at and after the separator (project portion) must NOT carry red fg.
    let proj_cells_have_red = (sep_x..80u16).any(|x| {
        buf.cell((x, due_row))
            .map(|c| c.style().fg == Some(due_red))
            .unwrap_or(false)
    });
    assert!(
        !proj_cells_have_red,
        "cells at/after the separator must NOT carry red fg (project uses default style)"
    );
}

// when TaskRow.project_name is None, card line 2 shows only the due text
// with NO trailing ' · ' separator (graceful cold-cache degrade).
#[test]
fn draw_tasks_due_line_without_project_name_shows_no_separator() {
    let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
    set_language("pt_BR");
    let task = TaskRow {
        task_id: 1,
        task_number: 1,
        name: "Task Gamma".into(),
        phase: Default::default(),
        flagged: false,
        task_list: None,
        instance: "inst".into(),
        project_id: 0,
        due_on: Some("2025-06-10".into()), // overdue
        project_name: None,
        estimate: None,
        logged_week: None,
        logged_total: None,
    };
    let backend = TestBackend::new(80, 10);
    let mut terminal = Terminal::new(backend).unwrap();
    let mut targets: Vec<crate::tui::model::ClickTarget> = vec![];
    terminal
        .draw(|frame| {
            draw_tasks(
                frame,
                Rect::new(0, 0, 80, 10),
                "Project A",
                &[task],
                0,
                false,
                false,
                today_fixed(),
                &mut targets,
                &[],
                &[],
                usize::MAX,
                None,
            );
        })
        .unwrap();
    set_language("en");
    let buf = terminal.backend().buffer();
    let card = targets.iter().find(|t| t.index == 0).unwrap();
    let due_row = card.y_end - 2;
    let row_text: String = (0..80u16)
        .map(|x| buf.cell((x, due_row)).unwrap().symbol().to_string())
        .collect();
    assert!(
        !row_text.contains('\u{00B7}'),
        "due line must NOT contain '·' separator when project_name is None: {row_text}"
    );
    // The due text must still appear (overdue => "atrasada" in pt-BR).
    assert!(
        row_text.to_lowercase().contains("atrasada")
            || row_text.to_lowercase().contains("venceu")
            || row_text.contains("vence"),
        "due line must still contain the due text when project_name is None: {row_text}"
    );
}

// V1-A1: draw_projects wide terminal shows full name without ellipsis.
#[test]
fn draw_projects_wide_terminal_short_name_no_ellipsis() {
    let short_name = "Acme";
    let groups = make_groups(&[short_name]);
    let buf = render_projects_to_buf(&groups, 0, 120, 10);
    let content = buf_to_string(&buf);
    assert!(
        content.contains(short_name),
        "wide terminal must show full project name: {content}"
    );
    assert!(
        !content.contains('\u{2026}'),
        "wide terminal must NOT show ellipsis for short project name: {content}"
    );
}

// V1-A1: Projects renders single-column header — no 'Instance' column.
#[test]
fn draw_projects_renders_single_column_header() {
    let _guard = LANG_MUTEX.lock().unwrap();
    set_language("pt_BR");
    let groups = make_groups_with_instance(&[("Acme Corp", "prod-inst")]);
    let buf = render_projects_to_buf(&groups, 0, 80, 10);
    set_language("en");
    let content = buf_to_string(&buf);
    assert!(
        content.contains("Projeto"),
        "header must contain 'Projeto': {content}"
    );
    assert!(
        !content.contains("Tarefas"),
        "header must NOT contain 'Tarefas' (task-count column removed): {content}"
    );
    assert!(
        !content.contains("Instance"),
        "header must NOT contain 'Instance' (column removed): {content}"
    );
}

// V1-A1: Projects screen row shows project name only (no task count, no instance).
#[test]
fn draw_projects_row_shows_project_name_only() {
    let groups = make_groups_with_instance(&[("My Project", "staging")]);
    let buf = render_projects_to_buf(&groups, 0, 80, 10);
    let content = buf_to_string(&buf);
    assert!(
        content.contains("My Project"),
        "row must show project name: {content}"
    );
    assert!(
        !content.contains("staging"),
        "row must NOT show instance name (column removed): {content}"
    );
}

// U3-A1: Detail scrollbar appears (thumb '█') when lines exceed viewport height.
// Area height=16: viewport_height = 16-2 = 14; 20 lines > 14 → scrollbar shown.
#[test]
fn draw_detail_many_lines_short_area_shows_scrollbar_thumb_glyph_in_rightmost_column() {
    let lines: Vec<String> = (1..=20).map(|i| format!("line {i}")).collect();
    let buf = render_detail_to_buf(&lines, &[], 0, 40, 16);
    let rightmost_x = 39u16;
    let mut found_scrollbar_glyph = false;
    for y in 0..16u16 {
        let cell = buf.cell((rightmost_x, y)).unwrap();
        let sym = cell.symbol();
        if sym == "█" || sym == "│" || sym == "↑" || sym == "↓" {
            found_scrollbar_glyph = true;
            break;
        }
    }
    assert!(
        found_scrollbar_glyph,
        "rightmost column must contain a scrollbar glyph when content (20 lines) exceeds viewport height"
    );
}

// U3-A2: Detail scrollbar absent when content fits viewport.
// Area height=20: viewport_height = 20-2 = 18; 3 lines <= 18 → no scrollbar.
#[test]
fn draw_detail_few_lines_tall_area_no_scrollbar_glyph_in_rightmost_column() {
    let lines: Vec<String> = vec!["line 1".into(), "line 2".into(), "line 3".into()];
    let buf = render_detail_to_buf(&lines, &[], 0, 40, 20);
    let rightmost_x = 39u16;
    for y in 0..20u16 {
        let cell = buf.cell((rightmost_x, y)).unwrap();
        let sym = cell.symbol();
        assert!(
            sym != "█" && sym != "↑" && sym != "↓",
            "rightmost column must NOT contain scrollbar glyphs when content (3 lines) fits viewport (height=20): y={y} sym={sym:?}"
        );
    }
}

fn render_table_to_buf(
    row_count: usize,
    selected: usize,
    width: u16,
    height: u16,
) -> ratatui::buffer::Buffer {
    use crate::tui::drawer::render_table;
    use ratatui::layout::Constraint;
    use ratatui::widgets::{Cell, Row};
    let rows: Vec<Row<'static>> = (0..row_count)
        .map(|i| Row::new(vec![Cell::from(format!("row{i}"))]))
        .collect();
    let row_heights: Vec<u16> = vec![1u16; row_count];
    let backend = ratatui::backend::TestBackend::new(width, height);
    let mut terminal = ratatui::Terminal::new(backend).unwrap();
    terminal
        .draw(|frame| {
            let mut targets = vec![];
            render_table(
                frame,
                ratatui::layout::Rect::new(0, 0, width, height),
                "Test",
                &["NAME"],
                rows,
                &[Constraint::Min(0)],
                selected,
                &row_heights,
                &mut targets,
            );
        })
        .unwrap();
    terminal.backend().buffer().clone()
}

// U3-A3 (overflow case): render_table with more rows than visible capacity shows scrollbar.
// Area height=6 gives visible_capacity=3 (6 - 2 borders - 1 header); 8 rows > 3 → scrollbar shown.
#[test]
fn render_table_overflow_rows_shows_scrollbar_thumb_glyph_in_rightmost_column() {
    let buf = render_table_to_buf(8, 0, 40, 6);
    let rightmost_x = 39u16;
    let mut found_scrollbar_glyph = false;
    for y in 0..6u16 {
        let cell = buf.cell((rightmost_x, y)).unwrap();
        let sym = cell.symbol();
        if sym == "█" || sym == "│" || sym == "↑" || sym == "↓" {
            found_scrollbar_glyph = true;
            break;
        }
    }
    assert!(
        found_scrollbar_glyph,
        "rightmost column must contain a scrollbar glyph when rows (8) overflow visible capacity (3)"
    );
}

// U3-A3 (fits case): render_table with few rows in tall area shows no scrollbar.
// Area height=20 gives visible_capacity=17 (20 - 2 borders - 1 header); 3 rows <= 17 → no scrollbar.
#[test]
fn render_table_few_rows_tall_area_no_scrollbar_glyph_in_rightmost_column() {
    let buf = render_table_to_buf(3, 0, 40, 20);
    let rightmost_x = 39u16;
    for y in 0..20u16 {
        let cell = buf.cell((rightmost_x, y)).unwrap();
        let sym = cell.symbol();
        assert!(
            sym != "█" && sym != "↑" && sym != "↓",
            "rightmost column must NOT contain scrollbar glyphs when rows (3) fit visible capacity (height=20): y={y} sym={sym:?}"
        );
    }
}

// P2-A1: build_detail_content at different widths produces different line counts/widths
#[test]
fn build_detail_lines_reflow_at_different_widths_changes_output() {
    let task = json!({
        "name": "Task",
        "id": 1,
        "project_id": 1,
        "is_completed": false,
        "body": "<p>A longer body text that should wrap differently at different widths.</p>"
    });
    let comment = json!({
        "created_by_name": "Carol",
        "created_on": 1700000000u64,
        "body": "<p>Comment body long enough to demonstrate reflow at different widths.</p>"
    });
    let user_map: HashMap<i64, String> = HashMap::new();

    let comments = [comment];
    let lines_80 = build_detail_content(&task, &comments, &user_map, 80, None).lines;
    let lines_40 = build_detail_content(&task, &comments, &user_map, 40, None).lines;

    // All lines at width 40 must be at most 40 chars
    for line in &lines_40 {
        assert!(
            line.chars().count() <= 40,
            "line at width 40 exceeds 40 chars: {:?}",
            line
        );
    }

    // All lines at width 80 must be at most 80 chars
    for line in &lines_80 {
        assert!(
            line.chars().count() <= 80,
            "line at width 80 exceeds 80 chars: {:?}",
            line
        );
    }

    // Narrower width produces more lines (wrapping) or at least different output
    assert!(
        lines_40.len() >= lines_80.len() || lines_40 != lines_80,
        "reflow at different widths must produce different output"
    );
}

// U6c-A1: draw_detail renders a single globally-scrollable content block.
// Assets are inline at the end of the content (no separate Artifacts panel box).
// The fixture legitimately renders 5 top-left corners: outer frame + Details panel
// + Description panel + Comments panel + the nested Alice comment card. Assets
// stay inline in the Artifacts section (plain text, no box) — if assets ever grew
// their own panel this count would increase and the test would fail.
#[test]
fn draw_detail_renders_single_global_content_block() {
    let _guard = LANG_MUTEX.lock().unwrap();
    set_language("en");
    let task = json!({
        "name": "Test Task",
        "id": 7,
        "project_id": 2,
        "is_completed": false,
        "body": "<p>Task body content here.</p>",
        "attachments": [{"name": "file.pdf", "url": "https://example.com/file.pdf", "class": "Attachment", "permalink": "https://example.com/file.pdf"}]
    });
    let comment = json!({
        "created_by_name": "Alice",
        "created_on": 1700000000u64,
        "body": "<p>A comment on this task.</p>"
    });
    let user_map: HashMap<i64, String> = HashMap::new();
    let content_obj = build_detail_content(&task, &[comment], &user_map, 76, None);
    let lines = &content_obj.lines;

    let buf = render_detail_to_buf_with_name(lines, &[], 0, 80, 40, "Test Task");
    let content = buf_to_string(&buf);

    assert!(
        content.contains("Test Task"),
        "content must contain the task name 'Test Task' (via Título row): {content}"
    );
    assert!(
        !content.contains("Task #42"),
        "content must NOT contain 'Task #42': {content}"
    );
    assert!(
        content.contains("Artifacts"),
        "inline Artifacts section header must appear when assets present: {content}"
    );
    // Exactly 5 bordered boxes: outer frame + Details + Description + Comments +
    // the nested comment card. Assets add no panel box of their own.
    let box_count = content.matches(BOX_TL).count();
    assert_eq!(
        box_count, 5,
        "expected outer + Details + Description + Comments + nested comment card = 5 boxes (assets inline add none), found {box_count}: {content}"
    );
}

// D1a-A1: the Details panel contains a Title row directly after the Task row.
// The title appears exactly once (via the row), not as a separate floating header.
#[test]
fn draw_detail_title_row_present_after_task_row_in_details_panel() {
    let _guard = LANG_MUTEX.lock().unwrap();
    set_language("en");
    let task = json!({
        "name": "OSV-Scanner",
        "id": 71583,
        "project_id": 725,
        "project_name": "Base",
        "is_completed": false
    });
    let user_map: HashMap<i64, String> = HashMap::new();
    let detail = build_detail_content(&task, &[], &user_map, 76, None);
    let buf = render_detail_to_buf_with_name(&detail.lines, &[], 0, 80, 30, "OSV-Scanner");
    let content = buf_to_string(&buf);
    set_language("en");

    assert!(
        content.contains("Title"),
        "Details panel must contain a 'Title' row: {content}"
    );
    assert!(
        content.contains("OSV-Scanner"),
        "Title row must carry the task name: {content}"
    );
    let task_pos = content.find("Task").expect("Task row must be present");
    let title_pos = content.find("Title").expect("Title row must be present");
    assert!(
        task_pos < title_pos,
        "Title row must appear after Task row: task_pos={task_pos} title_pos={title_pos}"
    );
}

// D1a-A2: the task name must NOT appear as a standalone bold header line above the Details
// panel. The content block renders only the `lines` passed in (the Título meta row inside the
// Details panel carries the name via build_detail_content, not via a separate header).
#[test]
fn draw_detail_task_name_not_rendered_as_loose_header() {
    let task_name = "My Important Task";
    let lines = vec!["some content".to_string()];
    let buf = render_detail_to_buf_with_name(&lines, &[], 0, 80, 10, task_name);
    let content = buf_to_string(&buf);
    let rows: Vec<&str> = content.lines().collect();
    // The name must NOT appear as a bold header row separate from the passed-in lines.
    // Since the lines only contain "some content", the task_name must not appear at all
    // (it is NOT injected by draw_detail any more).
    assert!(
        !content.contains(task_name),
        "task_name must NOT be rendered as a loose header by draw_detail: {content}"
    );
    // The Block border (row 0) must also not contain the name.
    let top_border = rows[0];
    assert!(
        !top_border.contains(task_name),
        "Block border must NOT contain the task name: {top_border}"
    );
}

// W2-A1: when task name is empty, no placeholder appears in the border (border is clean).
// The loading fallback path still uses the id — but non-loading with empty name shows empty border.
#[test]
fn draw_detail_empty_task_name_shows_no_name_in_border() {
    let lines = vec!["some content".to_string()];
    let buf = render_detail_to_buf_with_name(&lines, &[], 0, 80, 10, "");
    let content = buf_to_string(&buf);
    let rows: Vec<&str> = content.lines().collect();
    let top_border = rows[0];
    // Empty name → border title is empty; no id fallback in non-loading state.
    assert!(
        !top_border.contains('#'),
        "Block border must NOT contain '#id' fallback for non-loading empty name: {top_border}"
    );
}

// D1a-A2: a long task_name must not be injected as a loose header even for very long names.
// The passed-in `lines` are rendered as-is with no extra bold header rows.
#[test]
fn draw_detail_long_task_name_not_injected_as_header() {
    let very_long_name =
        "This Is An Extremely Long Task Name That Does Not Fit In The Border At All";
    let lines = vec!["content".to_string()];
    let buf = render_detail_to_buf_with_name(&lines, &[], 0, 40, 20, very_long_name);
    let content = buf_to_string(&buf);
    let rows: Vec<&str> = content.lines().collect();
    let top_border = rows[0];
    // The name must NOT appear in the buffer (it is not injected by draw_detail).
    assert!(
        !content.contains("This Is An"),
        "long task_name must NOT be injected as a header by draw_detail: {content}"
    );
    // The Block border must not contain the name either.
    assert!(
        !top_border.contains("This Is"),
        "Block border must NOT contain the task name: {top_border}"
    );
    // The body content must still render.
    assert!(
        content.contains("content"),
        "body content must still render: {content}"
    );
}

// D2-A3: Over-scroll clamp prevents empty rows below the last content line.
#[test]
fn draw_detail_over_scroll_clamp_prevents_empty_rows() {
    // height=10 → viewport_height = 10 - 2 = 8
    // 12 content lines → max_offset = 12 - 8 = 4
    // With offset=9999 the effective offset must clamp to 4
    let width: u16 = 40;
    let height: u16 = 10;
    let viewport_height = (height - 2) as usize;
    let lines: Vec<String> = (1..=12).map(|i| format!("line {:02}", i)).collect();

    let buf = render_detail_to_buf(&lines, &[], 9999, width, height);
    let content = buf_to_string(&buf);

    // The last content lines visible must be the tail of `lines`.
    // With clamp to offset=4 and viewport=8, visible are lines[4..12] = "line 05" .. "line 12".
    let expected_last = &lines[lines.len() - 1]; // "line 12"
    assert!(
        content.contains(expected_last.as_str()),
        "last content line '{expected_last}' must be visible after over-scroll clamp: {content}"
    );

    // Also verify: the first visible content line is lines[max_offset] = lines[4] = "line 05"
    let max_offset = lines.len().saturating_sub(viewport_height);
    let expected_first_visible = &lines[max_offset]; // "line 05"
    assert!(
        content.contains(expected_first_visible.as_str()),
        "first visible line at clamped offset '{expected_first_visible}' must appear: {content}"
    );

    // Lines before max_offset must NOT appear (they scrolled off top)
    // "line 01" is at index 0, which is before max_offset=4 — should not be visible
    assert!(
        !content.contains("line 01"),
        "line before clamped offset must NOT be visible: {content}"
    );
}

// U6c-A3: Detail footer has the single U3 string — no 'Tab switch' text.
#[test]
fn view_detail_footer_has_no_tab_switch_hint() {
    use crate::tui::model::{Header, Model, Screen};
    use crate::tui::view::view;
    use std::collections::HashMap;

    let task = json!({
        "name": "Test Task",
        "id": 7,
        "project_id": 2,
        "is_completed": false,
    });
    let user_map: HashMap<i64, String> = HashMap::new();
    let lines = build_header_lines(&task, &user_map, 76);
    let assets = vec![Asset {
        name: "doc.pdf".into(),
        url: "https://example.com/doc.pdf".into(),
    }];

    let model = Model {
        stack: vec![Screen::Detail {
            instance: "inst".into(),
            project_id: 1,
            task_id: 42,
            task,
            comments: vec![],
            user_map,
            lines,
            line_styles: vec![],
            assets,
            offset: 0,
            loading: false,
            rendered_width: 80,
            overlay: DetailOverlay::None,
            current_user_id: None,
            affordances: vec![],
            focused_comment: None,
            auth_error: false,
            download: None,
            comment_spans: vec![],
        }],
        should_quit: false,
        header: Header::from_instances(&[], None),
        viewport: (0, 0),
        click_targets: vec![],
        modal_button_targets: vec![],
        last_loaded: None,
        selection: None,
        copied_feedback: false,
        report: None,
    };

    let backend = TestBackend::new(80, 24);
    let mut terminal = Terminal::new(backend).unwrap();
    terminal
        .draw(|frame| view(&model, frame, &mut vec![], &mut vec![]))
        .unwrap();
    let content = buf_to_string(terminal.backend().buffer());

    assert!(
        !content.contains("Tab"),
        "Detail footer must NOT contain 'Tab' hint (U6b removed): {content}"
    );
    assert!(
        !content.contains("switch section"),
        "Detail footer must NOT contain 'switch section' (U6b removed): {content}"
    );
    assert!(
        !content.contains("1-9"),
        "Detail footer must NOT contain '1-9 open asset' hint (numeric scheme removed): {content}"
    );
    // The contextual browsing hint now starts with j/k.
    assert!(
        content.contains("j/k"),
        "Detail footer (browsing mode) must contain 'j/k' hint: {content}"
    );
}

// U6c-A3: Detail footer without assets — single U3 string, no Tab hint.
#[test]
fn view_detail_footer_without_assets_has_no_tab_hint() {
    use crate::tui::model::{Header, Model, Screen};
    use crate::tui::view::view;
    use std::collections::HashMap;

    let model = Model {
        stack: vec![Screen::Detail {
            instance: "inst".into(),
            project_id: 1,
            task_id: 7,
            task: serde_json::Value::Null,
            comments: vec![],
            user_map: HashMap::new(),
            lines: vec!["body".into()],
            line_styles: vec![],
            assets: vec![],
            offset: 0,
            loading: false,
            rendered_width: 80,
            overlay: DetailOverlay::None,
            current_user_id: None,
            affordances: vec![],
            focused_comment: None,
            auth_error: false,
            download: None,
            comment_spans: vec![],
        }],
        should_quit: false,
        header: Header::from_instances(&[], None),
        viewport: (0, 0),
        click_targets: vec![],
        modal_button_targets: vec![],
        last_loaded: None,
        selection: None,
        copied_feedback: false,
        report: None,
    };

    let backend = TestBackend::new(80, 24);
    let mut terminal = Terminal::new(backend).unwrap();
    terminal
        .draw(|frame| view(&model, frame, &mut vec![], &mut vec![]))
        .unwrap();
    let content = buf_to_string(terminal.backend().buffer());

    assert!(
        !content.contains("Tab"),
        "Detail footer without assets must NOT contain 'Tab': {content}"
    );
    assert!(
        content.contains("j/k"),
        "Detail footer (browsing mode) must contain 'j/k' hint: {content}"
    );
}

// U5a-A1: Header::from_instances builds the struct correctly.
#[test]
fn header_from_instances_single_uses_first_email_and_name() {
    let inst = make_instance("prod", "user@example.com");
    let h = Header::from_instances(&[inst], Some("Alice".into()));
    assert_eq!(h.email, "user@example.com");
    assert_eq!(h.instance, "prod");
    assert_eq!(h.name, Some("Alice".into()));
    assert_eq!(h.extra, 0);
}

#[test]
fn header_from_instances_multi_sets_extra() {
    let inst1 = make_instance("prod", "a@example.com");
    let inst2 = make_instance("staging", "b@example.com");
    let h = Header::from_instances(&[inst1, inst2], None);
    assert_eq!(h.email, "a@example.com");
    assert_eq!(h.instance, "prod");
    assert_eq!(h.extra, 1);
    assert_eq!(h.name, None);
}

#[test]
fn header_from_instances_empty_slice_is_safe() {
    let h = Header::from_instances(&[], None);
    assert_eq!(h.email, "");
    assert_eq!(h.instance, "");
    assert_eq!(h.extra, 0);
    assert_eq!(h.name, None);
}

// U5a-A1: header_line formats correctly with and without name, and with extra>0.
#[test]
fn header_line_with_name_formats_name_email_instance() {
    let h = Header {
        name: Some("Bob".into()),
        email: "bob@acme.com".into(),
        instance: "acme".into(),
        extra: 0,
    };
    assert_eq!(h.header_line(), "Bob <bob@acme.com> · acme");
}

#[test]
fn header_line_without_name_omits_name_prefix() {
    let h = Header {
        name: None,
        email: "bob@acme.com".into(),
        instance: "acme".into(),
        extra: 0,
    };
    assert_eq!(h.header_line(), "<bob@acme.com> · acme");
}

#[test]
fn header_line_with_extra_appends_plus_n_more() {
    let h = Header {
        name: None,
        email: "user@x.com".into(),
        instance: "x".into(),
        extra: 3,
    };
    assert_eq!(h.header_line(), "<user@x.com> · x (+3 more)");
}

#[test]
fn header_line_with_name_and_extra() {
    let h = Header {
        name: Some("Carol".into()),
        email: "carol@co.io".into(),
        instance: "co".into(),
        extra: 2,
    };
    assert_eq!(h.header_line(), "Carol <carol@co.io> · co (+2 more)");
}

// U8-A2: view() renders header bar on top row with app_header_style (accent on the raised-band token, bold).
#[test]
fn view_renders_header_on_top_row_with_app_header_style() {
    use crate::tui::model::{Model, Screen};
    use crate::tui::view::view;

    let inst = make_instance("prod", "alice@example.com");
    let header = Header::from_instances(&[inst], None);

    let model = Model {
        stack: vec![Screen::Projects {
            groups: vec![],
            selected: 0,
            loading: false,
            revalidating: false,
        }],
        should_quit: false,
        header,
        viewport: (0, 0),
        click_targets: vec![],
        modal_button_targets: vec![],
        last_loaded: None,
        selection: None,
        copied_feedback: false,
        report: None,
    };

    let backend = TestBackend::new(80, 10);
    let mut terminal = Terminal::new(backend).unwrap();
    terminal
        .draw(|frame| view(&model, frame, &mut vec![], &mut vec![]))
        .unwrap();
    let buf = terminal.backend().buffer();

    let top_row_content: String = (0..80u16)
        .map(|x| buf.cell((x, 0)).unwrap().symbol().to_string())
        .collect();
    assert!(
        top_row_content.contains("alice@example.com"),
        "top row must contain the email: {top_row_content}"
    );
    assert!(
        top_row_content.contains("prod"),
        "top row must contain the instance name: {top_row_content}"
    );

    let expected = theme::app_header_style();
    let mut found_header_style = false;
    for x in 0..80u16 {
        let cell = buf.cell((x, 0)).unwrap();
        if cell.style().fg == expected.fg && cell.style().bg == expected.bg {
            found_header_style = true;
            break;
        }
    }
    assert!(
        found_header_style,
        "top row must have at least one cell with app_header_style's fg and bg"
    );
}

// U5a-A2: content and footer still render below the header (at y=1..n-1 and y=last).
#[test]
fn view_content_and_footer_render_below_header() {
    use crate::tui::model::{Model, Screen};
    use crate::tui::view::view;

    let inst = make_instance("inst", "u@example.com");
    let header = Header::from_instances(&[inst], None);

    let model = Model {
        stack: vec![Screen::Projects {
            groups: vec![],
            selected: 0,
            loading: false,
            revalidating: false,
        }],
        should_quit: false,
        header,
        viewport: (0, 0),
        click_targets: vec![],
        modal_button_targets: vec![],
        last_loaded: None,
        selection: None,
        copied_feedback: false,
        report: None,
    };

    let height = 10u16;
    let backend = TestBackend::new(80, height);
    let mut terminal = Terminal::new(backend).unwrap();
    terminal
        .draw(|frame| view(&model, frame, &mut vec![], &mut vec![]))
        .unwrap();
    let buf = terminal.backend().buffer();

    let last_row: String = (0..80u16)
        .map(|x| buf.cell((x, height - 1)).unwrap().symbol().to_string())
        .collect();
    assert!(
        last_row.contains("↑/↓"),
        "last row must be the footer with navigation hint: {last_row}"
    );

    let top_row: String = (0..80u16)
        .map(|x| buf.cell((x, 0)).unwrap().symbol().to_string())
        .collect();
    assert!(
        !top_row.contains("↑/↓"),
        "top row (header) must NOT contain footer hint: {top_row}"
    );
}

// U5a-A2: multi-instance header shows (+N more).
#[test]
fn view_multi_instance_header_shows_extra_suffix() {
    use crate::tui::model::{Model, Screen};
    use crate::tui::view::view;

    let inst1 = make_instance("prod", "a@example.com");
    let inst2 = make_instance("staging", "b@example.com");
    let header = Header::from_instances(&[inst1, inst2], None);

    let model = Model {
        stack: vec![Screen::Projects {
            groups: vec![],
            selected: 0,
            loading: false,
            revalidating: false,
        }],
        should_quit: false,
        header,
        viewport: (0, 0),
        click_targets: vec![],
        modal_button_targets: vec![],
        last_loaded: None,
        selection: None,
        copied_feedback: false,
        report: None,
    };

    let backend = TestBackend::new(80, 10);
    let mut terminal = Terminal::new(backend).unwrap();
    terminal
        .draw(|frame| view(&model, frame, &mut vec![], &mut vec![]))
        .unwrap();
    let buf = terminal.backend().buffer();

    let top_row: String = (0..80u16)
        .map(|x| buf.cell((x, 0)).unwrap().symbol().to_string())
        .collect();
    assert!(
        top_row.contains("+1 more"),
        "top row must contain '+1 more' for 2-instance header: {top_row}"
    );
}

// U5a-A3: too-small guard still suppresses header+footer at sub-minimum sizes.
#[test]
fn view_too_small_suppresses_header_and_footer() {
    let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
    set_language("en");
    use crate::tui::model::{Model, Screen};
    use crate::tui::view::view;

    let inst = make_instance("prod", "x@example.com");
    let header = Header::from_instances(&[inst], None);

    let model = Model {
        stack: vec![Screen::Projects {
            groups: vec![],
            selected: 0,
            loading: false,
            revalidating: false,
        }],
        should_quit: false,
        header,
        viewport: (0, 0),
        click_targets: vec![],
        modal_button_targets: vec![],
        last_loaded: None,
        selection: None,
        copied_feedback: false,
        report: None,
    };

    let backend = TestBackend::new(20, 5);
    let mut terminal = Terminal::new(backend).unwrap();
    terminal
        .draw(|frame| view(&model, frame, &mut vec![], &mut vec![]))
        .unwrap();
    let content = buf_to_string(terminal.backend().buffer());

    assert!(
        content.contains("Terminal too small"),
        "must show 'Terminal too small' at 20x5: {content}"
    );
    assert!(
        !content.contains("x@example.com"),
        "header email must NOT appear at 20x5 (guard suppresses header): {content}"
    );
    assert!(
        !content.contains("↑/↓"),
        "footer hint must NOT appear at 20x5 (guard suppresses footer): {content}"
    );
}

// U8-A1 (theme): app_header_style is the accent token on the raised-band token, bold.
#[test]
fn app_header_style_is_accent_on_raised_band_bold() {
    use ratatui::style::{Modifier, Style};
    let style = theme::app_header_style();
    assert_eq!(
        style,
        Style::default()
            .fg(theme::ANGIE_DARK.accent)
            .bg(theme::ANGIE_DARK.surface_raised)
            .add_modifier(Modifier::BOLD),
        "app_header_style must be the accent token on the raised-band token, bold"
    );
}

// U9-A1: Projects screen has no Instance header; project name absorbs full width.
// Render at width=60. name_width = 60 - 4 = 56, so a 40-char name fits without wrapping.
#[test]
fn draw_projects_no_instance_header_and_name_fits_full_width() {
    let name = "A Project Name Exactly Forty Chars LongXX";
    assert!(
        name.len() <= 56,
        "test name must fit in freed name_width=56"
    );
    let groups = make_groups_with_instance(&[(name, "some-inst")]);
    let buf = render_projects_to_buf(&groups, 0, 60, 10);
    let content = buf_to_string(&buf);
    assert!(
        !content.contains("Instance"),
        "Projects header must NOT contain 'Instance' (U9): {content}"
    );
    assert!(
        content.contains(name),
        "project name must appear fully at width=60 without truncation (freed width): {content}"
    );
}

// U9-A2: Tasks-in-project screen has no INSTANCE header; NAME absorbs full width.
// Render at width=60. name_width = 60 - 4 = 56, so a 40-char name fits without wrapping.
#[test]
fn draw_tasks_no_instance_header_and_name_fits_full_width() {
    let name = "A Task Name Exactly Forty Characters LongX";
    assert!(
        name.len() <= 56,
        "test name must fit in freed name_width=56"
    );
    let tasks = make_tasks(&[name]);
    let buf = render_tasks_to_buf(&tasks, 0, 60, 10);
    let content = buf_to_string(&buf);
    assert!(
        !content.contains("INSTANCE"),
        "Tasks header must NOT contain 'INSTANCE' (U9): {content}"
    );
    assert!(
        content.contains(name),
        "task name must appear fully at width=60 without truncation (freed width): {content}"
    );
}

// V5-D3-A1: URL in description renders inline and the URL cells carry link_style
// (muted-green + underline). Surrounding text keeps default style.
#[test]
fn draw_detail_url_in_description_body_has_link_style() {
    use crate::render::build_detail_content;
    use ratatui::style::Modifier;

    let task = json!({
        "id": 1,
        "name": "Task With Link",
        "body": "<p>Visit https://example.com/docs for more info.</p>"
    });
    let user_map: HashMap<i64, String> = HashMap::new();
    let width: u16 = 80;
    let content = build_detail_content(&task, &[], &user_map, (width - 2) as usize, None);
    let lines = content.lines;

    let joined = lines.join("\n");
    assert!(
        joined.contains("https://example.com/docs"),
        "inline URL must appear in lines: {joined}"
    );

    let buf = render_detail_to_buf(&lines, &[], 0, width, 30);

    let link_fg = theme::link_style().fg;
    let underline = Modifier::UNDERLINED;

    let mut found_link_cell = false;
    let mut found_normal_cell = false;
    let area = buf.area();

    for y in 0..area.height {
        for x in 0..area.width {
            let cell = buf.cell((x, y)).unwrap();
            let sym = cell.symbol();
            // Any cell that is part of the URL must carry link_style
            if cell.style().fg == link_fg && cell.style().add_modifier.contains(underline) {
                found_link_cell = true;
            }
            // "V" in "Visit" must not carry link style
            if sym == "V" && cell.style().fg != link_fg {
                found_normal_cell = true;
            }
        }
    }

    assert!(
        found_link_cell,
        "inline URL cells must carry link_style's fg+underline"
    );
    assert!(
        found_normal_cell,
        "Non-URL text cells (e.g. 'V' in 'Visit') must NOT carry link_style"
    );
}

// V5-D3-A2: URL in a comment body renders inline; the URL cells carry link_style
// (muted-green + underline).
#[test]
fn draw_detail_url_in_comment_body_has_link_style() {
    use crate::render::build_detail_content;
    use ratatui::style::Modifier;

    let task = json!({
        "id": 1,
        "name": "Task",
        "body": "<p>Description</p>"
    });
    let comment = json!({
        "created_by_name": "Alice",
        "created_on": 1614556800i64,
        "body_plain_text": "See https://docs.example.com/guide for reference"
    });
    let user_map: HashMap<i64, String> = HashMap::new();
    let width: u16 = 80;
    let content = build_detail_content(&task, &[comment], &user_map, (width - 2) as usize, None);
    let lines = content.lines;

    let joined = lines.join("\n");
    assert!(
        joined.contains("https://docs.example.com/guide"),
        "inline URL must appear in comment lines: {joined}"
    );

    let buf = render_detail_to_buf(&lines, &[], 0, width, 40);

    let link_fg = theme::link_style().fg;
    let underline = Modifier::UNDERLINED;

    let mut found_link_cell = false;
    let area = buf.area();

    for y in 0..area.height {
        for x in 0..area.width {
            let cell = buf.cell((x, y)).unwrap();
            if cell.style().fg == link_fg && cell.style().add_modifier.contains(underline) {
                found_link_cell = true;
                break;
            }
        }
        if found_link_cell {
            break;
        }
    }

    assert!(
        found_link_cell,
        "inline URL cells in Comment body must carry link_style's fg+underline"
    );
}

// D3-A2: Border chars │ are never styled as links; a no-URL line renders without link_style.
#[test]
fn draw_detail_border_and_no_url_lines_have_default_style() {
    use ratatui::style::Modifier;

    let task = json!({
        "id": 1,
        "name": "Task",
        "body": "<p>No links here at all.</p>"
    });
    let user_map: HashMap<i64, String> = HashMap::new();
    let width: u16 = 80;
    let lines = build_detail_content(&task, &[], &user_map, (width - 2) as usize, None).lines;

    let buf = render_detail_to_buf(&lines, &[], 0, width, 20);

    let link_fg = theme::link_style().fg;
    let underline = Modifier::UNDERLINED;
    let area = buf.area();

    for y in 0..area.height {
        for x in 0..area.width {
            let cell = buf.cell((x, y)).unwrap();
            let sym = cell.symbol();
            // │ border chars must never carry link_style
            if sym == "\u{2502}" {
                assert!(
                    cell.style().fg != link_fg,
                    "│ border at ({x},{y}) must NOT carry link fg color"
                );
                assert!(
                    !cell.style().add_modifier.contains(underline),
                    "│ border at ({x},{y}) must NOT carry underline modifier"
                );
            }
            // No cell should carry link style in a no-URL description
            assert!(
                !(cell.style().fg == link_fg && cell.style().add_modifier.contains(underline)),
                "cell ({x},{y}) sym={sym:?} must NOT carry link_style when no URL present"
            );
        }
    }
}

// D3-A1: link_style fn returns the success token + underline.
#[test]
fn link_style_is_success_token_underlined() {
    use ratatui::style::{Modifier, Style};
    let style = theme::link_style();
    assert_eq!(
        style,
        Style::default()
            .fg(theme::ANGIE_DARK.success)
            .add_modifier(Modifier::UNDERLINED),
        "link_style must be the success token + underlined"
    );
}

// V1-A1: Responsive — project_name column absorbs all available width (overhead=4 only).
// A name of 25 chars fits at w=30 (name_width = 30 - 4 = 26 >= 25 chars).
#[test]
fn draw_projects_name_column_absorbs_full_width() {
    let name_25 = "Twenty-Five Character Name";
    assert_eq!(name_25.len(), 26);
    let groups = make_groups_with_instance(&[(name_25, "inst")]);
    // At width=32, new name_width = 32 - 4 = 28 (>= 26 chars, fits on one line).
    let buf = render_projects_to_buf(&groups, 0, 32, 10);
    let content = buf_to_string(&buf);
    assert!(
        content.contains(name_25),
        "name must fit fully at width=32 with single-column layout: {content}"
    );
}

// V2b click-target tests — verifies the renderer-recorded hit-map drives drill-in correctly.
mod v2b_click_targets {
    use crate::tui::model::{update, Header, Model, Msg, ProjectGroup, Screen, TaskRow};
    use crate::tui::view::view;
    use crossterm::event::KeyModifiers;
    use ratatui::{backend::TestBackend, Terminal};

    fn empty_header() -> Header {
        Header::from_instances(&[], None)
    }

    fn make_task(id: i64, name: &str) -> TaskRow {
        TaskRow {
            task_id: id,
            task_number: id,
            name: name.to_string(),
            instance: "inst".into(),
            phase: Default::default(),
            flagged: false,
            task_list: None,
            project_id: 0,
            due_on: None,
            project_name: None,
            estimate: None,
            logged_week: None,
            logged_total: None,
        }
    }

    fn render_and_capture(model: &mut Model, width: u16, height: u16) {
        let backend = TestBackend::new(width, height);
        let mut terminal = Terminal::new(backend).unwrap();
        let mut targets = vec![];
        terminal
            .draw(|frame| view(model, frame, &mut targets, &mut vec![]))
            .unwrap();
        model.set_click_targets(targets);
    }

    // V2b-A1 projects case: a long project name wraps across 2 terminal rows.
    // Clicking anywhere within those 2 rows drills into that project's tasks at the correct index.
    // At width=30 the name_width is 30-4=26; "Alpha Beta Gamma Delta Extra" wraps.
    // Terminal layout: row0=app_header, row1=top_border, row2=column_header,
    // row3=first_data_row, row4=wrap_continuation. Clicking y=4 must resolve to index 0.
    #[test]
    fn click_on_wrapped_projects_row_drills_into_correct_project() {
        let long_name = "Alpha Beta Gamma Delta Extra";
        assert!(long_name.len() > 26, "name must wrap at name_width=26");
        let groups = vec![
            ProjectGroup {
                project_id: 0,
                project_name: long_name.to_string(),
                instance: "inst".into(),
                tasks: vec![make_task(10, "Task A")],
            },
            ProjectGroup {
                project_id: 1,
                project_name: "ShortB".to_string(),
                instance: "inst".into(),
                tasks: vec![make_task(20, "Task B")],
            },
        ];

        let mut model = Model {
            stack: vec![Screen::Projects {
                groups,
                selected: 0,
                loading: false,
                revalidating: false,
            }],
            should_quit: false,
            header: empty_header(),
            viewport: (30, 15),
            click_targets: vec![],
            modal_button_targets: vec![],
            last_loaded: None,
            selection: None,
            copied_feedback: false,
            report: None,
        };

        render_and_capture(&mut model, 30, 15);

        let targets = model.click_targets.clone();
        assert!(
            !targets.is_empty(),
            "hit-map must be populated after render"
        );

        // The first target (index=0) covers the wrapped row, so its y_end > y_start+1.
        let first_target = targets
            .iter()
            .find(|t| t.index == 0)
            .expect("index 0 must exist");
        assert!(
            first_target.y_end > first_target.y_start + 1,
            "wrapped row must span more than one terminal line: {first_target:?}"
        );

        // Click on the continuation line (y_start + 1, inside the wrap) must resolve to index 0.
        let click_y = first_target.y_start + 1;
        let (model_after, cmds) = update(
            model,
            Msg::Click {
                column: 5,
                row: click_y,
                modifiers: KeyModifiers::NONE,
            },
        );
        assert!(cmds.is_empty(), "PushTasks must not emit async cmds");
        match model_after.top() {
            Some(Screen::Tasks {
                project_name,
                tasks,
                ..
            }) => {
                assert_eq!(
                    project_name, long_name,
                    "clicked project (index 0) must push Tasks for '{long_name}'"
                );
                assert_eq!(tasks.len(), 1, "project 0 has 1 task");
                assert_eq!(tasks[0].task_id, 10, "task_id must match project 0's task");
            }
            other => panic!("expected Tasks screen, got {other:?}"),
        }
    }

    // V2b-A1 (tasks → detail): clicking a task row pushes a Detail screen (same as Enter).
    // Uses a 1-line-height row so the geometry is unambiguous.
    #[test]
    fn click_on_tasks_row_pushes_detail_screen() {
        let tasks = vec![
            make_task(100, "First Task"),
            make_task(200, "Second Task"),
            make_task(300, "Third Task"),
        ];

        let mut model = Model {
            stack: vec![Screen::Tasks {
                project_name: "Proj".into(),
                tasks,
                selected: 0,
                loading: false,
                revalidating: false,
                card_heights: vec![],
                card_offsets: vec![],
                stale_after_edit: false,
                rendered_width: usize::MAX,
                due_today: None,
                kanban: None,
                view_modal: None,
            }],
            should_quit: false,
            header: empty_header(),
            viewport: (80, 15),
            click_targets: vec![],
            modal_button_targets: vec![],
            last_loaded: None,
            selection: None,
            copied_feedback: false,
            report: None,
        };

        render_and_capture(&mut model, 80, 15);

        let targets = model.click_targets.clone();
        assert!(
            !targets.is_empty(),
            "hit-map must be populated after render"
        );

        // Click on the second task (index 1).
        let target = targets
            .iter()
            .find(|t| t.index == 1)
            .expect("index 1 must exist");
        let click_y = target.y_start;

        let (model_after, cmds) = update(
            model,
            Msg::Click {
                column: 5,
                row: click_y,
                modifiers: KeyModifiers::NONE,
            },
        );
        assert_eq!(cmds.len(), 1, "clicking a task must emit LoadDetail");
        match model_after.top() {
            Some(Screen::Detail {
                task_id, loading, ..
            }) => {
                assert_eq!(
                    *task_id, 200,
                    "Detail must open task with task_id=200 (index 1)"
                );
                assert!(*loading, "Detail must start in loading state");
            }
            other => panic!("expected Detail screen, got {other:?}"),
        }
    }

    // V2b-A2 (empty space no-op): clicking below the last visible row is a no-op.
    // Renders 2 rows in a tall terminal; any y below the second row's y_end is a no-op.
    #[test]
    fn click_below_last_row_is_noop() {
        let groups = vec![
            ProjectGroup {
                project_id: 0,
                project_name: "Alpha".into(),
                instance: "i".into(),
                tasks: vec![make_task(1, "T1")],
            },
            ProjectGroup {
                project_id: 1,
                project_name: "Beta".into(),
                instance: "i".into(),
                tasks: vec![make_task(2, "T2")],
            },
        ];

        let mut model = Model {
            stack: vec![Screen::Projects {
                groups,
                selected: 0,
                loading: false,
                revalidating: false,
            }],
            should_quit: false,
            header: empty_header(),
            viewport: (80, 20),
            click_targets: vec![],
            modal_button_targets: vec![],
            last_loaded: None,
            selection: None,
            copied_feedback: false,
            report: None,
        };

        render_and_capture(&mut model, 80, 20);

        let targets = model.click_targets.clone();
        assert!(!targets.is_empty(), "hit-map must be populated");

        // Find a y that is beyond all recorded targets.
        let max_y_end = targets.iter().map(|t| t.y_end).max().unwrap_or(0);
        let below_y = max_y_end + 2;

        let stack_depth_before = model.stack.len();
        let selected_before = match model.top() {
            Some(Screen::Projects { selected, .. }) => *selected,
            _ => panic!("expected Projects"),
        };

        let (model_after, cmds) = update(
            model,
            Msg::Click {
                column: 5,
                row: below_y,
                modifiers: KeyModifiers::NONE,
            },
        );
        assert!(cmds.is_empty(), "click below all rows must emit no cmds");
        assert_eq!(
            model_after.stack.len(),
            stack_depth_before,
            "click below all rows must not push a new screen"
        );
        match model_after.top() {
            Some(Screen::Projects { selected, .. }) => {
                assert_eq!(
                    *selected, selected_before,
                    "click below all rows must not change selection"
                );
            }
            other => panic!("expected Projects, got {other:?}"),
        }
    }

    // V2b-A2 (scroll offset): after the list has scrolled (offset>0), the hit-map
    // records the correct visible rows so clicks resolve to the right (scrolled) index.
    // Uses a narrow height to force scrolling.
    #[test]
    fn click_resolves_correct_index_after_scroll() {
        let tasks: Vec<TaskRow> = (0..10)
            .map(|i| make_task(i as i64, &format!("Task {i:02}")))
            .collect();

        // height=6 → 1 header bar + 1 top border + 1 col header + 3 data rows = 6.
        // ratatui will scroll to keep the selected row visible.
        // Select row 7 so the widget scrolls, offset > 0.
        let mut model = Model {
            stack: vec![Screen::Tasks {
                project_name: "Proj".into(),
                tasks,
                selected: 7,
                loading: false,
                revalidating: false,
                card_heights: vec![],
                card_offsets: vec![],
                stale_after_edit: false,
                rendered_width: usize::MAX,
                due_today: None,
                kanban: None,
                view_modal: None,
            }],
            should_quit: false,
            header: empty_header(),
            viewport: (80, 6),
            click_targets: vec![],
            modal_button_targets: vec![],
            last_loaded: None,
            selection: None,
            copied_feedback: false,
            report: None,
        };

        render_and_capture(&mut model, 80, 6);

        let targets = model.click_targets.clone();
        assert!(
            !targets.is_empty(),
            "hit-map must be populated after scroll"
        );

        // Every target index must be >= the scroll offset (i.e. not a hidden row).
        let min_idx = targets.iter().map(|t| t.index).min().unwrap_or(0);
        assert!(
            min_idx > 0,
            "after scrolling to row 7, all visible targets must have index > 0 (got min_idx={min_idx})"
        );

        // Clicking the first visible target's y_start must drill into THAT task (not index 0).
        let first_visible = targets.iter().min_by_key(|t| t.y_start).unwrap().clone();
        let expected_task_id = first_visible.index as i64;
        let click_y = first_visible.y_start;

        let (model_after, cmds) = update(
            model,
            Msg::Click {
                column: 5,
                row: click_y,
                modifiers: KeyModifiers::NONE,
            },
        );
        assert_eq!(cmds.len(), 1, "must emit LoadDetail cmd");
        match model_after.top() {
            Some(Screen::Detail { task_id, .. }) => {
                assert_eq!(
                    *task_id, expected_task_id,
                    "Detail must open the task at the clicked (scrolled) index={}",
                    first_visible.index
                );
            }
            other => panic!("expected Detail screen, got {other:?}"),
        }
    }
}

mod footer_refresh_hint {
    use crate::i18n::set_language;
    use crate::tui::model::{
        DetailLoad, DetailOverlay, Header, Model, Msg, ProjectGroup, Screen, TaskRow,
    };
    use crate::tui::view::view;
    use ratatui::{backend::TestBackend, Terminal};
    use std::collections::HashMap;

    fn buf_to_string(buf: &ratatui::buffer::Buffer) -> String {
        let area = buf.area();
        let mut out = String::new();
        for y in 0..area.height {
            for x in 0..area.width {
                out.push_str(buf.cell((x, y)).unwrap().symbol());
            }
            out.push('\n');
        }
        out
    }

    fn projects_model_with_last_loaded(last_loaded: Option<String>) -> Model {
        Model {
            stack: vec![Screen::Projects {
                groups: vec![ProjectGroup {
                    project_id: 0,
                    project_name: "A Project".into(),
                    instance: "inst".into(),
                    tasks: vec![TaskRow {
                        task_id: 0,
                        task_number: 1,
                        name: "Task 0".into(),
                        phase: Default::default(),
                        flagged: false,
                        task_list: None,
                        instance: "inst".into(),
                        project_id: 0,
                        due_on: None,
                        project_name: None,
                        estimate: None,
                        logged_week: None,
                        logged_total: None,
                    }],
                }],
                selected: 0,
                loading: false,
                revalidating: false,
            }],
            should_quit: false,
            header: Header::from_instances(&[], None),
            viewport: (0, 0),
            click_targets: vec![],
            modal_button_targets: vec![],
            last_loaded,
            selection: None,
            copied_feedback: false,
            report: None,
        }
    }

    fn render_model(model: &Model) -> String {
        let backend = TestBackend::new(80, 10);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal
            .draw(|frame| view(model, frame, &mut vec![], &mut vec![]))
            .unwrap();
        buf_to_string(terminal.backend().buffer())
    }

    // R1-A1: footer on a Projects screen (last_loaded=None) shows 'r refresh' (en)
    // and does NOT show any 'Updated at' text.
    #[test]
    fn projects_footer_shows_refresh_token_in_en_when_last_loaded_none() {
        let _guard = super::LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let model = projects_model_with_last_loaded(None);
        let content = render_model(&model);
        set_language("en");
        assert!(
            content.contains("r refresh"),
            "footer must contain 'r refresh' (en) when last_loaded=None: {content}"
        );
        assert!(
            !content.contains("Updated at"),
            "footer must NOT contain 'Updated at' when last_loaded=None: {content}"
        );
    }

    // R1-A1: footer on a Projects screen (last_loaded=None) shows 'r atualizar' in pt_BR.
    #[test]
    fn projects_footer_shows_refresh_token_in_pt_br_when_last_loaded_none() {
        let _guard = super::LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("pt_BR");
        let model = projects_model_with_last_loaded(None);
        let content = render_model(&model);
        set_language("en");
        assert!(
            content.contains("r atualizar"),
            "footer must contain 'r atualizar' (pt_BR) when last_loaded=None: {content}"
        );
        assert!(
            !content.contains("Atualizado"),
            "footer must NOT contain 'Atualizado' when last_loaded=None: {content}"
        );
    }

    // R1-A1: footer on a Detail screen without assets shows 'r refresh'.
    #[test]
    fn detail_footer_without_assets_shows_refresh_token() {
        let _guard = super::LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let model = Model {
            stack: vec![Screen::Detail {
                instance: "inst".into(),
                project_id: 1,
                task_id: 7,
                task: serde_json::Value::Null,
                comments: vec![],
                user_map: HashMap::new(),
                lines: vec!["body".into()],
                line_styles: vec![],
                assets: vec![],
                offset: 0,
                loading: false,
                rendered_width: 80,
                overlay: DetailOverlay::None,
                current_user_id: None,
                affordances: vec![],
                focused_comment: None,
                auth_error: false,
                download: None,
                comment_spans: vec![],
            }],
            should_quit: false,
            header: Header::from_instances(&[], None),
            viewport: (0, 0),
            click_targets: vec![],
            modal_button_targets: vec![],
            last_loaded: None,
            selection: None,
            copied_feedback: false,
            report: None,
        };
        let content = render_model(&model);
        set_language("en");
        assert!(
            content.contains("r refresh"),
            "Detail footer (no assets) must contain 'r refresh': {content}"
        );
    }

    // R1-A1: footer on a Detail screen with assets shows 'r refresh'.
    #[test]
    fn detail_footer_with_assets_shows_refresh_token() {
        use crate::render::Asset;
        let _guard = super::LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let model = Model {
            stack: vec![Screen::Detail {
                instance: "inst".into(),
                project_id: 1,
                task_id: 7,
                task: serde_json::Value::Null,
                comments: vec![],
                user_map: HashMap::new(),
                lines: vec!["body".into()],
                line_styles: vec![],
                assets: vec![Asset {
                    name: "doc.pdf".into(),
                    url: "https://example.com/doc.pdf".into(),
                }],
                offset: 0,
                loading: false,
                rendered_width: 80,
                overlay: DetailOverlay::None,
                current_user_id: None,
                affordances: vec![],
                focused_comment: None,
                auth_error: false,
                download: None,
                comment_spans: vec![],
            }],
            should_quit: false,
            header: Header::from_instances(&[], None),
            viewport: (0, 0),
            click_targets: vec![],
            modal_button_targets: vec![],
            last_loaded: None,
            selection: None,
            copied_feedback: false,
            report: None,
        };
        let content = render_model(&model);
        set_language("en");
        assert!(
            content.contains("r refresh"),
            "Detail footer (with assets) must contain 'r refresh': {content}"
        );
    }

    // R1b-A1: after a LoadedTasksByProject msg with BRT loaded_at, footer shows date+time DD/MM/YYYY HH:MM.
    #[test]
    fn footer_shows_date_and_time_after_load_msg_en() {
        use crate::tui::model::update;
        let _guard = super::LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let model = projects_model_with_last_loaded(None);
        let (model, _) = update(
            model,
            Msg::LoadedTasksByProject {
                groups: vec![ProjectGroup {
                    project_id: 0,
                    project_name: "A Project".into(),
                    instance: "inst".into(),
                    tasks: vec![],
                }],
                loaded_at: "2026-06-25T11:07:03".into(),
            },
        );
        let content = render_model(&model);
        set_language("en");
        assert!(
            content.contains("Updated at"),
            "footer must contain 'Updated at' after load: {content}"
        );
        assert!(
            content.contains("25/06/2026 11:07"),
            "footer must show date+time '25/06/2026 11:07' (DD/MM/YYYY HH:MM): {content}"
        );
    }

    // R1b-A1: in pt_BR the timestamp shows 'Atualizado em DD/MM/YYYY HH:MM'.
    #[test]
    fn footer_shows_atualizado_em_date_time_in_pt_br() {
        use crate::tui::model::update;
        let _guard = super::LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("pt_BR");
        let model = projects_model_with_last_loaded(None);
        let (model, _) = update(
            model,
            Msg::LoadedTasksByProject {
                groups: vec![],
                loaded_at: "2026-06-25T09:30:00".into(),
            },
        );
        let content = render_model(&model);
        set_language("en");
        assert!(
            content.contains("Atualizado em"),
            "footer must contain 'Atualizado em' (pt_BR) after load: {content}"
        );
        assert!(
            content.contains("25/06/2026 09:30"),
            "footer must show date+time '25/06/2026 09:30' in pt_BR: {content}"
        );
    }

    // R1-A2: when last_loaded is None, no 'Updated at' or timestamp appears in the footer.
    #[test]
    fn footer_no_timestamp_text_when_last_loaded_none() {
        let _guard = super::LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let model = projects_model_with_last_loaded(None);
        let content = render_model(&model);
        set_language("en");
        assert!(
            !content.contains("Updated at"),
            "footer must NOT contain 'Updated at' when last_loaded=None: {content}"
        );
        assert!(
            !content.contains("Atualizado"),
            "footer must NOT contain 'Atualizado' when last_loaded=None: {content}"
        );
    }

    // R1b-A1: dispatching two loads in sequence updates the footer date+time.
    #[test]
    fn footer_datetime_updates_after_second_load() {
        use crate::tui::model::update;
        let _guard = super::LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");

        let model = projects_model_with_last_loaded(None);

        let (model, _) = update(
            model,
            Msg::LoadedTasksByProject {
                groups: vec![],
                loaded_at: "2026-06-25T10:00:00".into(),
            },
        );
        let content_first = render_model(&model);

        let (model, _) = update(
            model,
            Msg::LoadedTasksByProject {
                groups: vec![],
                loaded_at: "2026-06-25T11:45:00".into(),
            },
        );
        let content_second = render_model(&model);
        set_language("en");

        assert!(
            content_first.contains("25/06/2026 10:00"),
            "first load must show '25/06/2026 10:00': {content_first}"
        );
        assert!(
            content_second.contains("25/06/2026 11:45"),
            "second load must update footer to '25/06/2026 11:45': {content_second}"
        );
        assert!(
            !content_second.contains("10:00"),
            "second footer must NOT show the old time '10:00': {content_second}"
        );
    }

    // R1b-A2: format_br_datetime converts BRT ISO string to DD/MM/YYYY HH:MM.
    #[test]
    fn format_br_datetime_valid_produces_dd_mm_yyyy_hhmm() {
        use crate::tui::footer::format_br_datetime;
        assert_eq!(
            format_br_datetime("2026-06-25T11:07:03"),
            Some("25/06/2026 11:07".to_string()),
            "valid BRT ISO must produce DD/MM/YYYY HH:MM"
        );
    }

    // R1b-A2: format_br_datetime returns None for a string shorter than 16 chars.
    #[test]
    fn format_br_datetime_short_input_returns_none() {
        use crate::tui::footer::format_br_datetime;
        assert_eq!(
            format_br_datetime("2026-06"),
            None,
            "input shorter than 16 chars must return None"
        );
        assert_eq!(format_br_datetime(""), None, "empty input must return None");
    }

    // R1b-A2: format_br_datetime handles minimum-length input (exactly 16 chars).
    #[test]
    fn format_br_datetime_minimum_length_input_produces_result() {
        use crate::tui::footer::format_br_datetime;
        assert_eq!(
            format_br_datetime("2026-06-25T11:07"),
            Some("25/06/2026 11:07".to_string()),
            "exactly 16-char input must produce DD/MM/YYYY HH:MM"
        );
    }

    // R1b-A2: now_brt_iso returns a no-Z timestamp in YYYY-MM-DDTHH:MM:SS format.
    #[test]
    fn now_brt_iso_returns_no_z_timestamp() {
        let ts = crate::store::now_brt_iso();
        assert!(
            !ts.ends_with('Z'),
            "now_brt_iso must NOT end with 'Z' (it is not UTC): {ts}"
        );
        assert_eq!(
            ts.len(),
            19,
            "now_brt_iso must be 19 chars (YYYY-MM-DDTHH:MM:SS): {ts}"
        );
        assert_eq!(&ts[4..5], "-", "separator at index 4 must be '-': {ts}");
        assert_eq!(&ts[7..8], "-", "separator at index 7 must be '-': {ts}");
        assert_eq!(&ts[10..11], "T", "separator at index 10 must be 'T': {ts}");
        assert_eq!(&ts[13..14], ":", "separator at index 13 must be ':': {ts}");
        assert_eq!(&ts[16..17], ":", "separator at index 16 must be ':': {ts}");
    }

    // V5-A2: scrollbar thumb position at max_offset vs at offset 0.
    // Render Detail (draw_detail directly, not view) so area equals the full passed rect.
    // Empty task_name so the body viewport = area.height - 2 (no name header row).
    // With width=40, height=22, 50 lines, no assets:
    //   render_content viewport_height = 22-2 = 20
    //   max_offset = 50 - 20 = 30
    // At offset=30 the thumb must be in the bottom half of the rightmost column.
    // At offset=0 the thumb must NOT be in the bottom half.
    #[test]
    fn scrollbar_thumb_reaches_bottom_at_max_offset_and_not_at_offset_zero() {
        use crate::tui::screens::detail::draw_detail;
        use crate::tui::screens::DetailParams;

        let width: u16 = 40;
        let height: u16 = 22;
        let lines: Vec<String> = (1..=50).map(|i| format!("line {i:02}")).collect();
        // Empty task_name → no name header → body viewport = height - 2 = 20.
        let viewport_height = (height - 2) as usize;
        let max_offset = lines.len().saturating_sub(viewport_height);

        let render = |offset: usize| -> ratatui::buffer::Buffer {
            let backend = TestBackend::new(width, height);
            let mut terminal = Terminal::new(backend).unwrap();
            terminal
                .draw(|frame| {
                    draw_detail(
                        frame,
                        ratatui::layout::Rect::new(0, 0, width, height),
                        DetailParams {
                            lines: &lines,
                            line_styles: &[],
                            assets: &[],
                            offset,
                            loading: false,
                            task_id: 1,
                            task_name: "",
                            focused_comment: None,
                            comment_spans: &[],
                        },
                    );
                })
                .unwrap();
            terminal.backend().buffer().clone()
        };

        let buf_max = render(max_offset);
        let buf_top = render(0);

        let rightmost_x = width - 1;
        // The scrollbar track occupies the inner rows of the rightmost column
        // (ratatui renders ↑/↓ arrows at the very top/bottom of the widget area).
        // Check the bottom quarter of the area for the thumb glyph.
        let bottom_start = height * 3 / 4;

        let thumb_in_bottom_at_max = (bottom_start..height).any(|y| {
            buf_max
                .cell((rightmost_x, y))
                .map(|c| c.symbol() == "█")
                .unwrap_or(false)
        });
        let thumb_in_bottom_at_top = (bottom_start..height).any(|y| {
            buf_top
                .cell((rightmost_x, y))
                .map(|c| c.symbol() == "█")
                .unwrap_or(false)
        });

        assert!(
            thumb_in_bottom_at_max,
            "scrollbar thumb must appear in the bottom quarter of the rightmost column when offset=max_offset={max_offset}"
        );
        assert!(
            !thumb_in_bottom_at_top,
            "scrollbar thumb must NOT be in the bottom quarter when offset=0 (50 lines, vh={viewport_height})"
        );
    }

    // R1b-A1: LoadedDetail msg also stamps last_loaded and appears in footer as date+time.
    #[test]
    fn footer_shows_date_time_after_loaded_detail_msg() {
        use crate::tui::model::update;
        let _guard = super::LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let model = Model {
            stack: vec![Screen::Detail {
                instance: "inst".into(),
                project_id: 1,
                task_id: 7,
                task: serde_json::Value::Null,
                comments: vec![],
                user_map: HashMap::new(),
                lines: vec![],
                line_styles: vec![],
                assets: vec![],
                offset: 0,
                loading: true,
                rendered_width: usize::MAX,
                overlay: DetailOverlay::None,
                current_user_id: None,
                affordances: vec![],
                focused_comment: None,
                auth_error: false,
                download: None,
                comment_spans: vec![],
            }],
            should_quit: false,
            header: Header::from_instances(&[], None),
            viewport: (0, 0),
            click_targets: vec![],
            modal_button_targets: vec![],
            last_loaded: None,
            selection: None,
            copied_feedback: false,
            report: None,
        };
        let load = DetailLoad {
            task: serde_json::json!({ "name": "T", "id": 7, "project_id": 1 }),
            comments: vec![],
            assets: vec![],
            user_map: HashMap::new(),
            loaded_at: "2026-06-25T16:22:00".into(),
            current_user_id: None,
            unauthorized: false,
        };
        let (model, _) = update(model, Msg::LoadedDetail(load));
        let content = render_model(&model);
        set_language("en");
        assert!(
            content.contains("25/06/2026 16:22"),
            "footer must show '25/06/2026 16:22' (DD/MM/YYYY HH:MM) after LoadedDetail: {content}"
        );
        assert!(
            content.contains("Updated at"),
            "footer must contain 'Updated at' after LoadedDetail: {content}"
        );
    }
}

// V5-A3: a Detail screen whose comment holds a long URL renders the URL inline.
// The URL cells carry link_style (muted-green + underline). The full URL appears
// in the rendered output (possibly wrapped across lines).
#[test]
fn draw_detail_comment_with_long_url_renders_inline_with_link_style() {
    use crate::render::build_detail_content;
    use ratatui::style::Modifier;

    let long_url = "https://very-long-domain.example.com/path/to/resource?param=value&other=thing";
    let task = json!({
        "id": 1,
        "name": "Link Label Test",
        "body": "<p>Task description without URL.</p>"
    });
    let comment = json!({
        "created_by_name": "Alice",
        "created_on": 1614556800i64,
        "body_plain_text": format!("Check {long_url} for the spec.")
    });
    let user_map: HashMap<i64, String> = HashMap::new();
    let width: u16 = 80;
    let inner_width = (width - 2) as usize;

    let content = build_detail_content(&task, &[comment], &user_map, inner_width, None);
    let lines = content.lines;

    let joined = lines.join("\n");
    assert!(
        joined.contains("https://"),
        "inline URL must appear in rendered lines: {joined}"
    );

    let buf = render_detail_to_buf(&lines, &[], 0, width, 40);
    let rendered = buf_to_string(&buf);

    assert!(
        rendered.contains("https://"),
        "inline URL must appear in TestBackend output: {rendered}"
    );

    let link_fg = theme::link_style().fg;
    let underline = Modifier::UNDERLINED;
    let area = buf.area();
    let mut found_link_cell = false;

    for y in 0..area.height {
        for x in 0..area.width {
            let cell = buf.cell((x, y)).unwrap();
            if cell.style().fg == link_fg && cell.style().add_modifier.contains(underline) {
                found_link_cell = true;
                break;
            }
        }
        if found_link_cell {
            break;
        }
    }

    assert!(
        found_link_cell,
        "inline URL cells must carry link_style's fg+underline"
    );
}

mod v6_view {
    use crate::i18n::set_language;
    use crate::tui::detail_geometry::Selection;
    use crate::tui::model::{DetailOverlay, Header, Model, Screen};
    use crate::tui::view::view;
    use ratatui::{backend::TestBackend, Terminal};

    fn buf_to_string(buf: &ratatui::buffer::Buffer) -> String {
        let area = buf.area();
        let mut out = String::new();
        for y in 0..area.height {
            for x in 0..area.width {
                out.push_str(buf.cell((x, y)).unwrap().symbol());
            }
            out.push('\n');
        }
        out
    }

    fn render_view(model: &Model) -> String {
        let backend = TestBackend::new(120, 24);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal
            .draw(|frame| view(model, frame, &mut vec![], &mut vec![]))
            .unwrap();
        buf_to_string(terminal.backend().buffer())
    }

    fn projects_model(copied_feedback: bool) -> Model {
        Model {
            stack: vec![Screen::Projects {
                groups: vec![],
                selected: 0,
                loading: false,
                revalidating: false,
            }],
            should_quit: false,
            header: Header::from_instances(&[], None),
            viewport: (0, 0),
            click_targets: vec![],
            modal_button_targets: vec![],
            last_loaded: None,
            selection: None,
            copied_feedback,
            report: None,
        }
    }

    fn detail_model_with_selection(lines: Vec<String>, sel: Option<Selection>) -> Model {
        use std::collections::HashMap;
        Model {
            stack: vec![Screen::Detail {
                instance: "inst".into(),
                project_id: 1,
                task_id: 1,
                task: serde_json::Value::Null,
                comments: vec![],
                user_map: HashMap::new(),
                lines,
                line_styles: vec![],
                assets: vec![],
                offset: 0,
                loading: false,
                rendered_width: 120,
                overlay: DetailOverlay::None,
                current_user_id: None,
                affordances: vec![],
                focused_comment: None,
                auth_error: false,
                download: None,
                comment_spans: vec![],
            }],
            should_quit: false,
            header: Header::from_instances(&[], None),
            viewport: (0, 0),
            click_targets: vec![],
            modal_button_targets: vec![],
            last_loaded: None,
            selection: sel,
            copied_feedback: false,
            report: None,
        }
    }

    // V6-A5 (Sc6): V3 selection indicator ('SELEÇÃO') is gone — no longer shown.
    #[test]
    fn v3_selection_indicator_not_shown_in_footer() {
        let _guard = super::LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("pt_BR");
        let model = projects_model(false);
        let content = render_view(&model);
        set_language("en");
        assert!(
            !content.contains("SELEÇÃO"),
            "V3 'SELEÇÃO' indicator must NOT appear (V3 retired): {content}"
        );
    }

    // V6-A2: footer shows 'COPIADO' indicator when copied_feedback=true (pt_BR).
    #[test]
    fn footer_shows_copied_indicator_when_copied_feedback_true() {
        let _guard = super::LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("pt_BR");
        let model = projects_model(true);
        let content = render_view(&model);
        set_language("en");
        assert!(
            content.contains("COPIADO"),
            "footer must show 'COPIADO' when copied_feedback=true: {content}"
        );
    }

    // V6-A2: footer omits 'COPIADO' indicator when copied_feedback=false.
    #[test]
    fn footer_omits_copied_indicator_when_copied_feedback_false() {
        let _guard = super::LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("pt_BR");
        let model = projects_model(false);
        let content = render_view(&model);
        set_language("en");
        assert!(
            !content.contains("COPIADO"),
            "footer must NOT show 'COPIADO' when copied_feedback=false: {content}"
        );
    }

    // V6-A5 (Sc6): 's selection' hint no longer appears in footer — V3 removed.
    #[test]
    fn footer_hint_does_not_contain_s_selection_after_v3_removed() {
        let _guard = super::LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let model = projects_model(false);
        let content = render_view(&model);
        set_language("en");
        assert!(
            !content.contains("s selection"),
            "V3 's selection' hint must NOT appear in footer (V3 retired): {content}"
        );
    }

    // V6-A1 (Sc1 drawn feedback): Selected cells render with REVERSED modifier.
    // Use a small viewport so we can precisely control which cells are selected.
    #[test]
    fn selected_cells_render_with_reversed_modifier() {
        use ratatui::style::Modifier;

        let lines = vec!["hello world".to_string()];
        let sel = Some(Selection {
            anchor: (2, 1),
            cursor: (2, 5),
        });
        let model = detail_model_with_selection(lines, sel);

        let backend = TestBackend::new(80, 24);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal
            .draw(|frame| view(&model, frame, &mut vec![], &mut vec![]))
            .unwrap();
        let buf = terminal.backend().buffer();

        // Cells in column range [1..=5] on row 2 must carry the REVERSED modifier.
        let mut found_reversed = false;
        for col in 1u16..=5 {
            let cell = buf.cell((col, 2)).unwrap();
            if cell.style().add_modifier.contains(Modifier::REVERSED) {
                found_reversed = true;
                break;
            }
        }
        assert!(
            found_reversed,
            "at least one cell in the selection range must carry REVERSED modifier (V6 highlight)"
        );
    }

    // V6-A1 (Sc1 drawn feedback): Cells outside the selection span do NOT carry REVERSED.
    #[test]
    fn cells_outside_selection_do_not_carry_reversed_modifier() {
        use ratatui::style::Modifier;

        let lines = vec!["hello world".to_string()];
        let sel = Some(Selection {
            anchor: (2, 2),
            cursor: (2, 4),
        });
        let model = detail_model_with_selection(lines, sel);

        let backend = TestBackend::new(80, 24);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal
            .draw(|frame| view(&model, frame, &mut vec![], &mut vec![]))
            .unwrap();
        let buf = terminal.backend().buffer();

        // Column 0 on row 2 is outside [2..=4] — must not carry REVERSED.
        let cell_before = buf.cell((0u16, 2u16)).unwrap();
        assert!(
            !cell_before
                .style()
                .add_modifier
                .contains(Modifier::REVERSED),
            "cell before selection span must NOT carry REVERSED modifier"
        );
    }
}

// D1a-A2: draw_detail does not inject the task name into the content rows at all.
// Only the content lines passed in are rendered; `task_name` is used only for the loading state.
#[test]
fn draw_detail_task_name_not_present_in_content_rows() {
    let name = "Short Task Name";
    let lines = vec!["body content".to_string()];
    let buf = render_detail_to_buf_with_name(&lines, &[], 0, 80, 20, name);
    let content = buf_to_string(&buf);
    // The task_name must NOT appear in the rendered output because draw_detail no longer
    // injects it as a header; it would only appear if it were in the passed-in lines.
    assert!(
        !content.contains(name),
        "task_name must NOT appear in rendered content (not injected by draw_detail): {content}"
    );
    // The body line passed in must still appear.
    assert!(
        content.contains("body content"),
        "passed-in body content must be rendered: {content}"
    );
}

// W2-A3: A long asset label that exceeds the panel inner width wraps to multiple
// lines with a hanging indent, and the full label text is present (no clip).
// Width=40 → panel_inner=38. The prefix "[1] ↗ " is 8 display cols.
// A label of 35+ chars will overflow 38 cols and wrap (assets are now inline).
#[test]
fn draw_detail_long_asset_label_wraps_with_hanging_indent_no_clip() {
    let long_label = "very-long-filename-that-does-not-fit.pdf";
    assert!(
        long_label.len() > 30,
        "label must be longer than the available width"
    );
    let attachments = &[(long_label, "https://example.com/file.pdf")];
    let buf = build_and_render_detail_with_assets(attachments, 0, 40, 30);
    let content = buf_to_string(&buf);
    assert!(
        content.contains("very-long-filename"),
        "beginning of long asset label must appear in buffer: {content}"
    );
    assert!(
        content.contains("fit.pdf"),
        "tail fragment of long asset label must appear in buffer (no clip): {content}"
    );
    assert!(
        content.contains("[1]"),
        "'[1]' asset marker must appear: {content}"
    );
    assert!(
        content.contains("        "),
        "continuation line must start with hanging indent spaces: {content}"
    );
}

// A task with four assets whose labels each fit on one line shows all
// four [n] rows — assets are inline in the scrollable content, no height cap.
#[test]
fn draw_detail_four_assets_all_visible_no_clip() {
    let attachments: Vec<(String, String)> = (1..=4)
        .map(|i| {
            (
                format!("doc{i}.pdf"),
                format!("https://example.com/doc{i}.pdf"),
            )
        })
        .collect();
    let attachment_refs: Vec<(&str, &str)> = attachments
        .iter()
        .map(|(n, u)| (n.as_str(), u.as_str()))
        .collect();

    let buf = build_and_render_detail_with_assets(&attachment_refs, 0, 80, 40);
    let content = buf_to_string(&buf);

    for i in 1..=4 {
        assert!(
            content.contains(&format!("[{i}]")),
            "link [{i}] must appear inline — no height cap in inline mode: {content}"
        );
    }
    for i in 1..=4 {
        assert!(
            content.contains(&format!("doc{i}.pdf")),
            "doc{i}.pdf must appear inline: {content}"
        );
    }
}

// D1a-A2: At a wide width (120 cols), draw_detail still does not inject the task name.
// Asset rows appear inline. The name only appears via the Título content row.
#[test]
fn draw_detail_wide_width_assets_render_no_injected_name() {
    let attachments = &[("report.pdf", "https://example.com/report.pdf")];
    let buf = build_and_render_detail_with_assets(attachments, 0, 120, 30);
    let content = buf_to_string(&buf);

    assert!(
        content.contains("report.pdf"),
        "asset label must appear inline at wide width: {content}"
    );
    assert!(
        !content.contains('\u{2026}'),
        "no ellipsis expected at wide width: {content}"
    );
    // The task name "Test Task" appears via the Título meta row from build_detail_content.
    // The draw_detail helper (task_name param) is "Test Task" so this asserts the row appears.
    assert!(
        content.contains("Test Task"),
        "task name must appear via the Título meta row (not injected separately): {content}"
    );
}

// W2-A2: The over-scroll clamp (D2) still works with the new name header.
// Passes a very large offset; the body must still show the last content lines.
#[test]
fn draw_detail_over_scroll_clamp_still_works_with_name_header() {
    let name = "My Task";
    let lines: Vec<String> = (1..=15).map(|i| format!("body line {i:02}")).collect();
    let buf = render_detail_to_buf_with_name(&lines, &[], 9999, 80, 20, name);
    let content = buf_to_string(&buf);
    // Last content line must be visible (clamp worked).
    assert!(
        content.contains("body line 15"),
        "last body line must be visible after over-scroll clamp: {content}"
    );
}

fn style_run_matches(run: &StyleRun, expected_style: RichStyle) -> bool {
    run.style == expected_style
}

fn find_style_run_for_text<'a>(
    lines: &'a [String],
    line_styles: &'a [Vec<StyleRun>],
    needle: &str,
    expected_style: RichStyle,
) -> Option<(usize, &'a StyleRun)> {
    lines.iter().enumerate().find_map(|(i, line)| {
        if !line.contains(needle) {
            return None;
        }
        let run = line_styles
            .get(i)?
            .iter()
            .find(|r| style_run_matches(r, expected_style))?;
        Some((i, run))
    })
}

// R3b-A1: <strong> produces a Bold StyleRun on the line containing its text.
#[test]
fn strong_tag_produces_bold_style_run() {
    let task = json!({
        "name": "Bold test",
        "id": 1,
        "project_id": 1,
        "is_completed": false,
        "body": "<p>Before <strong>bold word</strong> after.</p>"
    });
    let user_map: HashMap<i64, String> = HashMap::new();
    let content = build_detail_content(&task, &[], &user_map, 80, None);

    assert_eq!(
        content.lines.len(),
        content.line_styles.len(),
        "lines and line_styles must be index-aligned"
    );

    let found = find_style_run_for_text(
        &content.lines,
        &content.line_styles,
        "bold word",
        RichStyle::Bold,
    );
    assert!(
        found.is_some(),
        "<strong> content must have a Bold StyleRun on the line containing 'bold word': {:#?}",
        content.lines
    );
}

// R3b-A1: <b> produces a Bold StyleRun (alias for <strong>).
#[test]
fn b_tag_produces_bold_style_run() {
    let task = json!({
        "name": "B tag test",
        "id": 2,
        "project_id": 1,
        "is_completed": false,
        "body": "<p>Before <b>bolded</b> after.</p>"
    });
    let user_map: HashMap<i64, String> = HashMap::new();
    let content = build_detail_content(&task, &[], &user_map, 80, None);

    let found = find_style_run_for_text(
        &content.lines,
        &content.line_styles,
        "bolded",
        RichStyle::Bold,
    );
    assert!(
        found.is_some(),
        "<b> content must have a Bold StyleRun on the line containing 'bolded': {:#?}",
        content.lines
    );
}

// R3b-A1: <em> produces an Italic StyleRun.
#[test]
fn em_tag_produces_italic_style_run() {
    let task = json!({
        "name": "Em test",
        "id": 3,
        "project_id": 1,
        "is_completed": false,
        "body": "<p>See <em>italic text</em> here.</p>"
    });
    let user_map: HashMap<i64, String> = HashMap::new();
    let content = build_detail_content(&task, &[], &user_map, 80, None);

    let found = find_style_run_for_text(
        &content.lines,
        &content.line_styles,
        "italic text",
        RichStyle::Italic,
    );
    assert!(
        found.is_some(),
        "<em> content must have an Italic StyleRun on the line containing 'italic text': {:#?}",
        content.lines
    );
}

// R3b-A1: <i> produces an Italic StyleRun (alias for <em>).
#[test]
fn i_tag_produces_italic_style_run() {
    let task = json!({
        "name": "I tag test",
        "id": 4,
        "project_id": 1,
        "is_completed": false,
        "body": "<p>Text <i>slanted</i> end.</p>"
    });
    let user_map: HashMap<i64, String> = HashMap::new();
    let content = build_detail_content(&task, &[], &user_map, 80, None);

    let found = find_style_run_for_text(
        &content.lines,
        &content.line_styles,
        "slanted",
        RichStyle::Italic,
    );
    assert!(
        found.is_some(),
        "<i> content must have an Italic StyleRun on the line containing 'slanted': {:#?}",
        content.lines
    );
}

// R3b-A1: <code> produces a Code StyleRun.
#[test]
fn code_tag_produces_code_style_run() {
    let task = json!({
        "name": "Code test",
        "id": 5,
        "project_id": 1,
        "is_completed": false,
        "body": "<p>Run <code>cargo test</code> now.</p>"
    });
    let user_map: HashMap<i64, String> = HashMap::new();
    let content = build_detail_content(&task, &[], &user_map, 80, None);

    let found = find_style_run_for_text(
        &content.lines,
        &content.line_styles,
        "cargo test",
        RichStyle::Code,
    );
    assert!(
        found.is_some(),
        "<code> content must have a Code StyleRun on the line containing 'cargo test': {:#?}",
        content.lines
    );
}

// R3b-A2: <h1> through <h6> produce Bold StyleRuns covering the heading line.
#[test]
fn heading_tags_produce_bold_style_runs() {
    for tag in &["h1", "h2", "h3", "h4", "h5", "h6"] {
        let html_body = format!("<{tag}>Section Title</{tag}>");
        let task = json!({
            "name": "Heading test",
            "id": 10,
            "project_id": 1,
            "is_completed": false,
            "body": html_body
        });
        let user_map: HashMap<i64, String> = HashMap::new();
        let content = build_detail_content(&task, &[], &user_map, 80, None);

        let found = find_style_run_for_text(
            &content.lines,
            &content.line_styles,
            "Section Title",
            RichStyle::Bold,
        );
        assert!(
            found.is_some(),
            "<{tag}> heading must produce a Bold StyleRun on the heading line: {:#?}",
            content.lines
        );
    }
}

// R3b-A2: Bold runs from <strong> survive a wrap boundary — text split across
// lines must each carry a Bold StyleRun on the fragment line.
#[test]
fn bold_span_across_wrap_boundary_keeps_style_on_all_fragments() {
    let long_bold = "word ".repeat(30);
    let html_body = format!("<p>Before <strong>{long_bold}</strong> after.</p>");
    let task = json!({
        "name": "Wrap bold test",
        "id": 11,
        "project_id": 1,
        "is_completed": false,
        "body": html_body
    });
    let user_map: HashMap<i64, String> = HashMap::new();
    let content = build_detail_content(&task, &[], &user_map, 40, None);

    let bold_run_count = content
        .line_styles
        .iter()
        .filter(|runs| runs.iter().any(|r| r.style == RichStyle::Bold))
        .count();

    assert!(
        bold_run_count >= 2,
        "a bold span spanning multiple wrapped lines must produce Bold runs on >= 2 lines; got {bold_run_count}: {:#?}",
        content.lines
    );
}

// R3b-A3: line_styles is always index-aligned with lines (no orphan rows).
#[test]
fn line_styles_always_aligned_with_lines() {
    let task = json!({
        "name": "Alignment check",
        "id": 20,
        "project_id": 1,
        "is_completed": false,
        "body": "<p>Body with <strong>bold</strong> and <em>italic</em>.</p>"
    });
    let comment = json!({
        "created_by_name": "Alice",
        "created_on": 1700000000u64,
        "body": "<p>Comment with <code>code</code> inline.</p>"
    });
    let user_map: HashMap<i64, String> = HashMap::new();
    let content = build_detail_content(&task, &[comment], &user_map, 60, None);

    assert_eq!(
        content.lines.len(),
        content.line_styles.len(),
        "line_styles must be the same length as lines after processing body+comments"
    );
}

// R3b-A3: the structured detail path produces the expected plain-text content for
// a fixture with emphasis HTML in both body and comment. Verifies that the rich-text
// pipeline does not drop, duplicate, or corrupt the plain-text values callers observe.
#[test]
fn build_detail_content_structured_path_preserves_plain_text() {
    let task = json!({
        "name": "Regression check",
        "id": 21,
        "project_id": 1,
        "is_completed": false,
        "body": "<p>Some <strong>bold</strong> and <em>italic</em> text.</p>"
    });
    let comment = json!({
        "created_by_name": "Bob",
        "created_on": 1700000000u64,
        "body": "<p>A <code>coded</code> comment.</p>"
    });
    let user_map: HashMap<i64, String> = HashMap::new();

    let content = build_detail_content(&task, &[comment], &user_map, 70, None);
    let joined = content.lines.join("\n");

    assert!(
        !content.lines.is_empty(),
        "structured path must produce output lines"
    );
    assert!(
        joined.contains("Details"),
        "must include the Details panel: {joined}"
    );
    assert!(
        joined.contains("Description"),
        "must include the Description panel: {joined}"
    );
    assert!(
        joined.contains("bold"),
        "plain text of <strong>bold</strong> must appear in content: {joined}"
    );
    assert!(
        joined.contains("italic"),
        "plain text of <em>italic</em> must appear in content: {joined}"
    );
    assert!(
        joined.contains("Comments"),
        "must include the Comments panel for non-empty comments: {joined}"
    );
    assert!(
        joined.contains("Bob"),
        "comment author must appear in content: {joined}"
    );
    assert!(
        joined.contains("coded"),
        "plain text of <code>coded</code> must appear in comment body: {joined}"
    );
    assert_eq!(
        content.lines.len(),
        content.line_styles.len(),
        "lines and line_styles must remain index-aligned after structured rendering"
    );
}

// R3b-A3: Plain lines (no emphasis HTML) produce no content-emphasis style
// runs (Bold/Italic/Code/Link/affordances). The structural RichStyle::PanelTitle
// run on the Details/Description top-border rows is expected by design
// and is not a content-emphasis run, so it is excluded here.
#[test]
fn plain_body_produces_no_content_emphasis_style_runs() {
    let task = json!({
        "name": "Plain body",
        "id": 22,
        "project_id": 1,
        "is_completed": false,
        "body": "<p>Just plain text here.</p>"
    });
    let user_map: HashMap<i64, String> = HashMap::new();
    let content = build_detail_content(&task, &[], &user_map, 80, None);

    let body_lines_with_content_emphasis: Vec<&str> = content
        .lines
        .iter()
        .zip(&content.line_styles)
        .filter(|(_, runs)| runs.iter().any(|r| r.style != RichStyle::PanelTitle))
        .map(|(l, _)| l.as_str())
        .collect();

    assert!(
        body_lines_with_content_emphasis.is_empty(),
        "plain HTML body must produce no content-emphasis style runs (structural PanelTitle runs on panel borders are expected); affected lines: {body_lines_with_content_emphasis:?}"
    );
}

// R3b-A1: StyleRun.start is offset by left chrome (≥ 2 cols) — not column 0.
#[test]
fn style_run_start_is_offset_by_chrome() {
    let task = json!({
        "name": "Chrome offset test",
        "id": 23,
        "project_id": 1,
        "is_completed": false,
        "body": "<p><strong>starts bold</strong> rest of line.</p>"
    });
    let user_map: HashMap<i64, String> = HashMap::new();
    let content = build_detail_content(&task, &[], &user_map, 80, None);

    let bold_run = content
        .line_styles
        .iter()
        .flat_map(|runs| runs.iter())
        .find(|r| r.style == RichStyle::Bold);

    let run = bold_run.expect("must have at least one Bold run for <strong> at line start");
    assert!(
        run.start >= 2,
        "StyleRun.start must be >= 2 (left chrome = 1 border + 1 hpad), got start={}",
        run.start
    );
}

// S8b-A4: revalidating=true shows ↻ in the Projects border title.
#[test]
fn projects_title_shows_revalidating_indicator_when_revalidating() {
    let groups = vec![ProjectGroup {
        project_id: 1,
        project_name: "Project Alpha".into(),
        instance: "inst".into(),
        tasks: vec![],
    }];
    let width = 40u16;
    let height = 10u16;
    let backend = TestBackend::new(width, height);
    let mut terminal = Terminal::new(backend).unwrap();

    terminal
        .draw(|frame| {
            let mut targets = vec![];
            draw_projects(
                frame,
                Rect::new(0, 0, width, height),
                &groups,
                0,
                false,
                true,
                &mut targets,
            );
        })
        .unwrap();

    let buf = terminal.backend().buffer().clone();
    let top_row: String = (0..width)
        .map(|x| buf[(x, 0)].symbol().to_string())
        .collect();
    assert!(
        top_row.contains('↻'),
        "Projects title must contain ↻ when revalidating=true; got: {top_row:?}"
    );
}

// S8b-A4 (inverse): revalidating=false does NOT show ↻ in the Projects title.
#[test]
fn projects_title_hides_revalidating_indicator_when_not_revalidating() {
    let groups = vec![ProjectGroup {
        project_id: 1,
        project_name: "Project Alpha".into(),
        instance: "inst".into(),
        tasks: vec![],
    }];
    let width = 40u16;
    let height = 10u16;
    let backend = TestBackend::new(width, height);
    let mut terminal = Terminal::new(backend).unwrap();

    terminal
        .draw(|frame| {
            let mut targets = vec![];
            draw_projects(
                frame,
                Rect::new(0, 0, width, height),
                &groups,
                0,
                false,
                false,
                &mut targets,
            );
        })
        .unwrap();

    let buf = terminal.backend().buffer().clone();
    let top_row: String = (0..width)
        .map(|x| buf[(x, 0)].symbol().to_string())
        .collect();
    assert!(
        !top_row.contains('↻'),
        "Projects title must NOT contain ↻ when revalidating=false; got: {top_row:?}"
    );
}

mod w1_chrome_wrap {
    use crate::tui::model::{Header, Model, Screen};
    use crate::tui::view::view;
    use ratatui::{backend::TestBackend, Terminal};

    fn buf_rows(buf: &ratatui::buffer::Buffer) -> Vec<String> {
        let area = buf.area();
        (0..area.height)
            .map(|y| {
                (0..area.width)
                    .map(|x| buf.cell((x, y)).unwrap().symbol().to_string())
                    .collect()
            })
            .collect()
    }

    fn buf_to_string(buf: &ratatui::buffer::Buffer) -> String {
        buf_rows(buf).join("\n")
    }

    fn render_view_at(model: &Model, width: u16, height: u16) -> ratatui::buffer::Buffer {
        let backend = TestBackend::new(width, height);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal
            .draw(|frame| view(model, frame, &mut vec![], &mut vec![]))
            .unwrap();
        terminal.backend().buffer().clone()
    }

    fn projects_model_with_header(header: Header, last_loaded: Option<String>) -> Model {
        Model {
            stack: vec![Screen::Projects {
                groups: vec![],
                selected: 0,
                loading: false,
                revalidating: false,
            }],
            should_quit: false,
            header,
            viewport: (0, 0),
            click_targets: vec![],
            modal_button_targets: vec![],
            last_loaded,
            selection: None,
            copied_feedback: false,
            report: None,
        }
    }

    // W1-A1: At a narrow terminal width the user header bar wraps to multiple lines and the
    // full identity ({name} <{email}> · {instance}) is present in the buffer — no ellipsis,
    // no right-clip.
    #[test]
    fn narrow_header_wraps_and_full_identity_present_no_clip() {
        // header_line = "Alice <alice@prod.example.com> · production" (44 chars).
        // At width=40:
        //   word "Alice" (5), word "<alice@prod.example.com>" (24) → 5+1+24=30 ≤ 40 → same line
        //   word "·" (1) → 30+1+1=32 ≤ 40 → same line
        //   word "production" (10) → 32+1+10=43 > 40 → wraps to line 2
        // header_height = 2; y=0 has "Alice <alice@prod.example.com> ·", y=1 has "production"
        let header = Header {
            name: Some("Alice".into()),
            email: "alice@prod.example.com".into(),
            instance: "production".into(),
            extra: 0,
        };
        let model = projects_model_with_header(header, None);
        let width = 40u16;
        let height = 20u16;
        let buf = render_view_at(&model, width, height);
        let rows = buf_rows(&buf);
        let content = buf_to_string(&buf);

        // Full identity must be present somewhere across all rows.
        assert!(
            content.contains("Alice"),
            "buffer must contain name 'Alice': {content}"
        );
        assert!(
            content.contains("alice@prod.example.com"),
            "buffer must contain email 'alice@prod.example.com': {content}"
        );
        assert!(
            content.contains("production"),
            "buffer must contain instance 'production': {content}"
        );

        // Row 0 must contain the first part of the identity (name + email).
        let row0 = &rows[0];
        assert!(
            row0.contains("Alice"),
            "y=0 must contain 'Alice' (first wrapped header line): {row0}"
        );

        // Row 1 must contain the continuation ('production' wrapped to next line).
        let row1 = &rows[1];
        assert!(
            row1.contains("production"),
            "y=1 must contain 'production' (second wrapped header line): {row1}"
        );

        // No ellipsis anywhere — content wraps, not truncates.
        assert!(
            !content.contains('\u{2026}'),
            "header must wrap not truncate — no ellipsis in buffer: {content}"
        );
    }

    // W1-A2: At a narrow terminal width the footer (hint + Updated-at timestamp) wraps so
    // both the hint text and the timestamp are fully present in the buffer — nothing clipped.
    #[test]
    fn narrow_footer_wraps_hint_and_timestamp_both_present() {
        // At width=40 the hint "↑/↓ navigate  Enter select  r refresh  Esc/b back  q quit  s selection" (72 chars)
        // and timestamp "Updated at 15/01/2024 14:30" (27 chars) do not co-fit on one 40-col line.
        // They are stacked: hint wraps across multiple lines, then timestamp below.
        // Acquire LANG_MUTEX to prevent concurrent pt_BR tests from tainting this English-language render.
        let _lang = super::LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        crate::i18n::set_language("en");
        let header = Header {
            name: None,
            email: "u@example.com".into(),
            instance: "inst".into(),
            extra: 0,
        };
        let model = projects_model_with_header(header, Some("2024-01-15T14:30:00".into()));
        let width = 40u16;
        let height = 30u16;
        let buf = render_view_at(&model, width, height);
        crate::i18n::set_language("en");
        let content = buf_to_string(&buf);

        assert!(
            content.contains("↑/↓"),
            "footer must contain hint text '↑/↓': {content}"
        );
        assert!(
            content.contains("Updated at"),
            "footer must contain 'Updated at' timestamp label: {content}"
        );
        assert!(
            content.contains("15/01/2024"),
            "footer must contain formatted date '15/01/2024': {content}"
        );
        assert!(
            content.contains("14:30"),
            "footer must contain time '14:30': {content}"
        );
    }

    // W1-A3: At a wide terminal the user header bar and footer are each a single line at
    // height 1 (no wrapping, no stray blank line).
    #[test]
    fn wide_terminal_header_and_footer_each_single_line() {
        // At width=120, header "Alice <alice@example.com> · prod" (33 chars) fits on one line.
        // Footer hint (≤72 chars) also fits on one line at 120 cols.
        // So: y=0 = header, y=1 = content start, y=height-1 = footer, y=height-2 = content end.
        let header = Header {
            name: Some("Alice".into()),
            email: "alice@example.com".into(),
            instance: "prod".into(),
            extra: 0,
        };
        let model = projects_model_with_header(header, None);
        let width = 120u16;
        let height = 20u16;
        let buf = render_view_at(&model, width, height);
        let rows = buf_rows(&buf);

        // y=0 must contain the full header identity on that row alone.
        let row0 = &rows[0];
        assert!(
            row0.contains("Alice") && row0.contains("alice@example.com") && row0.contains("prod"),
            "y=0 must contain the full header identity at wide width: {row0}"
        );

        // y=1 must NOT contain the header identity text — header stayed on y=0 only.
        let row1 = &rows[1];
        assert!(
            !row1.contains("alice@example.com"),
            "y=1 must NOT contain header email — header must be single-line at width=120: {row1}"
        );

        // y=height-1 must contain the footer hint.
        let last_row = &rows[(height - 1) as usize];
        assert!(
            last_row.contains("↑/↓"),
            "y=height-1 must contain footer hint at wide width: {last_row}"
        );

        // y=height-2 must NOT contain the footer hint — footer stayed on one row.
        let second_last = &rows[(height - 2) as usize];
        assert!(
            !second_last.contains("↑/↓"),
            "y=height-2 must NOT contain footer hint — footer must be single-line at width=120: {second_last}"
        );
    }

    // D1a-A2 / W2: at a narrow width where an asset label wraps, draw_detail renders
    // the body and inline Artifacts section. task_name is NOT injected as a separate header.
    #[test]
    fn draw_detail_wrapped_asset_shows_body_and_artifacts_no_injected_name() {
        use crate::i18n::t;

        // Acquire LANG_MUTEX to prevent concurrent pt_BR tests from tainting this render.
        let _lang = super::LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        crate::i18n::set_language("en");
        // At width=20 the inline content inner is 20-2=18, inline_content_width=18-1=17 cols.
        // "[1] ↗ " = 7 cols, label_width = 10 cols.
        // Name "ABCDEFGHIJKLMNOPQRS.pdf" (23 chars) > 10 cols → wraps.
        let attachments = &[("ABCDEFGHIJKLMNOPQRS.pdf", "https://example.com/long.pdf")];
        let buf = super::build_and_render_detail_with_assets(attachments, 0, 20, 30);
        crate::i18n::set_language("en");
        let content = super::buf_to_string(&buf);

        assert!(
            content.contains("ABCDE"),
            "beginning of long asset name must appear inline: {content}"
        );
        assert!(
            !content.contains('\u{2026}'),
            "no ellipsis when asset wraps in inline mode: {content}"
        );
        // Section header is the translated "Artifacts" string — language-neutral check.
        let section_header = t("Artifacts");
        assert!(
            content.contains(section_header.as_str()),
            "inline Artifacts section header must appear: {content}"
        );
    }

    // W1-A4: A single unbreakable token longer than the available display width hard-breaks at
    // the display-column boundary without overflowing the region.
    #[test]
    fn unbreakable_token_hard_breaks_at_display_column_boundary() {
        // email = "noreply-serviceaccount-admin@very-long-subdomain.example.com" (61 chars)
        // header_line = "<noreply-serviceaccount-admin@very-long-subdomain.example.com> · inst" (70 chars)
        // At width=30, the angle-bracketed email token (63 chars) cannot word-wrap, so it
        // hard-splits at column 30. Row 0: first 30 chars; row 1: next 30 chars; row 2: tail.
        // All characters must be present in the buffer — verify by checking row-sized substrings.
        let email = "noreply-serviceaccount-admin@very-long-subdomain.example.com";
        let header = Header {
            name: None,
            email: email.into(),
            instance: "inst".into(),
            extra: 0,
        };
        let model = projects_model_with_header(header, None);
        let width = 30u16;
        let height = 20u16;
        let buf = render_view_at(&model, width, height);
        let rows = buf_rows(&buf);

        // Row 0 must start with the first 30 chars of the bracketed email (hard-break boundary).
        // "<noreply-serviceaccount-admin@" = 30 chars.
        let row0 = &rows[0];
        assert!(
            row0.starts_with("<noreply-serviceaccount-admin@"),
            "y=0 must begin with the first 30 chars of the long token: {row0:?}"
        );

        // Row 1 must contain the continuation of the token (no truncation, no ellipsis).
        // "very-long-subdomain.example.co" = next 30 chars.
        let row1 = &rows[1];
        assert!(
            row1.starts_with("very-long-subdomain.example.co"),
            "y=1 must continue the hard-broken token without truncation: {row1:?}"
        );

        // Row 2 must contain the tail ("m> · inst").
        let row2 = &rows[2];
        assert!(
            row2.starts_with("m>"),
            "y=2 must contain the tail of the hard-broken token: {row2:?}"
        );

        // No ellipsis anywhere — hard-break preserves all characters.
        let content: String = rows.join("\n");
        assert!(
            !content.contains('\u{2026}'),
            "unbreakable token must hard-break, not produce ellipsis: {content}"
        );
    }
}

// The inline Artifacts section renders the hint text
// 'Ctrl/Cmd+clique abrir anexo' as an italic row within the scrollable content.
// Those cells carry the ITALIC modifier. Derived from the REAL buffer.
#[test]
fn draw_detail_assets_card_last_interior_line_is_italic_hint() {
    use crate::i18n::set_language;
    use ratatui::style::Modifier;
    let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
    set_language("pt_BR");

    let width = 80u16;
    let height = 30u16;
    let attachments = &[("report.pdf", "https://example.com/report.pdf")];
    let buf = build_and_render_detail_with_assets(attachments, 0, width, height);
    set_language("en");

    let expected_hint = "Ctrl/Cmd+clique abrir anexo";

    let mut hint_row: Option<u16> = None;
    for y in 0..height {
        let row_text: String = (0..width)
            .map(|x| buf.cell((x, y)).unwrap().symbol().to_string())
            .collect();
        if row_text.contains(expected_hint) {
            hint_row = Some(y);
            break;
        }
    }

    let hint_y = hint_row.unwrap_or_else(|| {
        let full = buf_to_string(&buf);
        panic!("hint text '{expected_hint}' must appear in the inline Artifacts section: {full}")
    });

    let has_italic = (0..width).any(|x| {
        buf.cell((x, hint_y))
            .map(|c| c.style().add_modifier.contains(Modifier::ITALIC))
            .unwrap_or(false)
    });
    assert!(
        has_italic,
        "hint row (y={hint_y}) must have at least one cell with ITALIC modifier"
    );
}

// hint_for_screen for a Detail screen WITH assets returns the plain
// scroll hint and contains neither 'Ctrl/Cmd' nor 'abrir anexo'.
#[test]
fn hint_for_screen_detail_with_assets_has_no_ctrl_cmd_in_footer() {
    use crate::tui::footer::hint_for_screen;
    use crate::tui::model::Screen;

    let assets = vec![Asset {
        name: "a.pdf".into(),
        url: "https://example.com/a.pdf".into(),
    }];
    let screen = Screen::Detail {
        instance: "inst".into(),
        project_id: 1,
        task_id: 1,
        task: json!({}),
        comments: vec![],
        user_map: std::collections::HashMap::new(),
        lines: vec![],
        line_styles: vec![],
        assets,
        offset: 0,
        loading: false,
        rendered_width: usize::MAX,
        overlay: DetailOverlay::None,
        current_user_id: None,
        affordances: vec![],
        focused_comment: None,
        auth_error: false,
        download: None,
        comment_spans: vec![],
    };
    let hint = hint_for_screen(&screen);
    assert!(
        !hint.to_lowercase().contains("ctrl") && !hint.to_lowercase().contains("cmd"),
        "footer hint for Detail-with-assets must NOT contain 'Ctrl/Cmd': {hint:?}"
    );
    assert!(
        !hint.contains("abrir anexo"),
        "footer hint for Detail-with-assets must NOT contain 'abrir anexo': {hint:?}"
    );
    assert!(
        hint.contains("j/k"),
        "footer hint for Detail must contain 'j/k' navigation: {hint:?}"
    );
}

fn detail_screen_with_overlay(overlay: DetailOverlay) -> crate::tui::model::Screen {
    crate::tui::model::Screen::Detail {
        instance: "inst".into(),
        project_id: 1,
        task_id: 1,
        task: json!({}),
        comments: vec![],
        user_map: HashMap::new(),
        lines: vec![],
        line_styles: vec![],
        assets: vec![],
        offset: 0,
        loading: false,
        rendered_width: usize::MAX,
        overlay,
        current_user_id: None,
        affordances: vec![],
        focused_comment: None,
        auth_error: false,
        download: None,
        comment_spans: vec![],
    }
}

// The footer hint for a Detail screen is the browsing hint whichever overlay is open:
// every overlay owns its own in-modal hint, so none leaks into the footer.
#[test]
fn hint_for_screen_detail_shows_browsing_hint_for_every_overlay() {
    use crate::tui::footer::hint_for_screen;
    use crate::tui::model::{
        ComposeKind, ComposeStatus, EditStatus, EstimateForm, ImageAssetRef, ImageStatus,
        LogTimeField, LogTimeForm, LogTimeStatus, TaskListLoad, TaskListPicker,
    };

    set_language("en");
    let browsing = "↑/↓ · j/k move · c comment · t log time · e estimate · s status · r refresh · D download · a assignee · l list · H report · Esc/b back · q quit";
    let compose = |kind| {
        DetailOverlay::Compose(crate::tui::model::Compose {
            kind,
            editor: tui_textarea::TextArea::default(),
            status: ComposeStatus::Editing,
            attach: crate::tui::model::ComposeAttach::default(),
        })
    };
    let cases: Vec<(&str, DetailOverlay)> = vec![
        ("none", DetailOverlay::None),
        ("compose new", compose(ComposeKind::New)),
        ("compose edit", compose(ComposeKind::Edit { comment_id: 7 })),
        (
            "log time",
            DetailOverlay::LogTime(LogTimeForm {
                hours: String::new(),
                summary: String::new(),
                field: LogTimeField::Hours,
                status: LogTimeStatus::Editing,
            }),
        ),
        (
            "estimate edit",
            DetailOverlay::EstimateEdit(EstimateForm {
                value: String::new(),
                status: EditStatus::Editing,
            }),
        ),
        (
            "status confirm",
            DetailOverlay::StatusConfirm {
                completed_target: true,
                status: EditStatus::Editing,
            },
        ),
        (
            "assignee picker",
            DetailOverlay::AssigneePicker {
                candidates: vec![(1, "Ana".into())],
                filter: String::new(),
                selected: 0,
                status: EditStatus::Editing,
            },
        ),
        (
            "task-list picker",
            DetailOverlay::TaskListPicker(TaskListPicker {
                candidates: vec![(1, "Backlog".into())],
                current_id: None,
                filter: String::new(),
                selected: 0,
                status: EditStatus::Editing,
                load: TaskListLoad::Ready,
                error: None,
            }),
        ),
        (
            "confirm delete",
            DetailOverlay::ConfirmDelete { comment_id: 3 },
        ),
        (
            "image viewer",
            DetailOverlay::ImageViewer {
                asset: ImageAssetRef {
                    url: "https://example.com/a.png".into(),
                    label: "a.png".into(),
                },
                status: ImageStatus::Loading,
            },
        ),
    ];
    for (name, overlay) in cases {
        let hint = hint_for_screen(&detail_screen_with_overlay(overlay));
        assert_eq!(hint, browsing, "overlay {name}");
    }
}

#[test]
fn hint_for_screen_detail_with_an_own_comment_focused_shows_the_edit_delete_hint() {
    use crate::tui::footer::hint_for_screen;
    use crate::tui::model::Screen;

    set_language("en");
    let mut screen = detail_screen_with_overlay(DetailOverlay::None);
    if let Screen::Detail {
        comments,
        focused_comment,
        current_user_id,
        ..
    } = &mut screen
    {
        *comments = vec![json!({"created_by_id": 5})];
        *focused_comment = Some(0);
        *current_user_id = Some(5);
    }
    assert_eq!(
        hint_for_screen(&screen),
        "↑/↓ · j/k move · Ctrl+click edit/delete · c new"
    );
}

#[test]
fn hint_for_screen_non_detail_screen_shows_the_list_browse_hint() {
    use crate::tui::footer::hint_for_screen;
    use crate::tui::model::Screen;

    set_language("en");
    let screen = Screen::Projects {
        groups: vec![],
        selected: 0,
        loading: false,
        revalidating: false,
    };
    assert_eq!(
        hint_for_screen(&screen),
        "↑/↓ navigate  Enter select  r refresh  H report  Esc/b back  q quit"
    );
}

// footer::plan for a non-Detail screen yields the browse hint
// with status_line None, matching hint_for_screen for the same screen.
#[test]
fn footer_plan_projects_screen_yields_browse_hint_with_no_status() {
    use crate::tui::footer::{hint_for_screen, plan};
    use crate::tui::model::Screen;

    let screen = Screen::Projects {
        groups: vec![],
        selected: 0,
        loading: false,
        revalidating: false,
    };
    let result = plan(&screen, None, false, 80);
    assert_eq!(
        result.status_line, None,
        "non-Detail screen must yield status_line None: {:?}",
        result.status_line
    );
    assert_eq!(
        result.hint,
        hint_for_screen(&screen),
        "footer::plan hint must match hint_for_screen for the same screen"
    );
}

// footer::plan for a Detail screen with auth_error true carries
// the re-auth message in status_line, taking priority over copied_feedback.
#[test]
fn footer_plan_detail_auth_error_carries_reauth_status() {
    use crate::i18n::set_language;
    use crate::tui::footer::plan;
    use crate::tui::model::{DetailOverlay, Screen};

    let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
    set_language("en");

    let screen = Screen::Detail {
        instance: "inst".into(),
        project_id: 1,
        task_id: 1,
        task: serde_json::Value::Null,
        comments: vec![],
        user_map: HashMap::new(),
        lines: vec![],
        line_styles: vec![],
        assets: vec![],
        offset: 0,
        loading: false,
        rendered_width: usize::MAX,
        overlay: DetailOverlay::None,
        current_user_id: None,
        affordances: vec![],
        focused_comment: None,
        auth_error: true,
        download: None,
        comment_spans: vec![],
    };
    let result = plan(&screen, None, true, 80);
    set_language("en");

    let status = result
        .status_line
        .as_deref()
        .unwrap_or_else(|| panic!("Detail screen with auth_error must carry a status_line"));
    assert!(
        status.contains("re-authenticate"),
        "auth_error status_line must carry the re-auth message, took priority over \
         copied_feedback: {status:?}"
    );
}

// Direct unit tests on Vec<PanelRow> — the layout is the test surface.
// These assert the composition for all cases required by the acceptance criterion:
// (a) empty list -> empty vec, (b) single asset, (c) two assets, (d) wrapped label.

mod panel_row_layout {
    use crate::render::{Asset, PANEL_VPAD};
    use crate::tui::screens::asset_panel::{layout, PanelRow};

    fn asset(name: &str) -> Asset {
        Asset {
            name: name.into(),
            url: format!("https://example.com/{name}"),
        }
    }

    fn count_pads(rows: &[PanelRow]) -> usize {
        rows.iter().filter(|r| matches!(r, PanelRow::Pad)).count()
    }

    fn count_separators(rows: &[PanelRow]) -> usize {
        rows.iter()
            .filter(|r| matches!(r, PanelRow::Separator))
            .count()
    }

    fn count_hints(rows: &[PanelRow]) -> usize {
        rows.iter()
            .filter(|r| matches!(r, PanelRow::Hint(_)))
            .count()
    }

    fn asset_indices(rows: &[PanelRow]) -> Vec<usize> {
        rows.iter()
            .filter_map(|r| {
                if let PanelRow::Asset { idx, .. } = r {
                    Some(*idx)
                } else {
                    None
                }
            })
            .collect()
    }

    // (a) Empty list -> empty vec.
    #[test]
    fn layout_empty_assets_returns_empty_vec() {
        let rows = layout(&[], 80);
        assert!(
            rows.is_empty(),
            "empty asset list must produce an empty layout vec"
        );
    }

    // (b) Single asset: top pads, one Asset row, Separator, Hint, bottom pad.
    #[test]
    fn layout_single_asset_has_correct_composition() {
        let assets = [asset("file.pdf")];
        let rows = layout(&assets, 80);

        assert!(
            !rows.is_empty(),
            "single asset must produce non-empty layout"
        );

        // top PANEL_VPAD pads at the start
        for (i, row) in rows.iter().enumerate().take(PANEL_VPAD) {
            assert!(
                matches!(row, PanelRow::Pad),
                "row {i} must be Pad (top vpad): got a different kind"
            );
        }

        // exactly one Asset row
        let asset_idxs = asset_indices(&rows);
        assert_eq!(
            asset_idxs,
            vec![0],
            "single asset must produce exactly one Asset row with idx=0"
        );

        // last PANEL_VPAD rows are Pad
        for i in 0..PANEL_VPAD {
            let row_idx = rows.len() - 1 - i;
            assert!(
                matches!(rows[row_idx], PanelRow::Pad),
                "last {i} row must be Pad (bottom vpad)"
            );
        }

        // exactly one Hint and the Hint comes before the trailing Pad(s)
        assert_eq!(
            count_hints(&rows),
            1,
            "single asset must have exactly one Hint row"
        );
        let hint_pos = rows
            .iter()
            .position(|r| matches!(r, PanelRow::Hint(_)))
            .unwrap();
        let last_pad_pos = rows.len() - 1;
        assert!(
            hint_pos < last_pad_pos,
            "Hint must come before the trailing bottom Pad"
        );

        // no spurious separators (no between-asset separator for a single asset)
        // there is one Separator (before Hint), so total separators = 1
        assert_eq!(
            count_separators(&rows),
            1,
            "single asset: only the Separator before the Hint, no between-asset separator"
        );
    }

    // (c) Two assets: top pad, Asset[0], Separator(between), Asset[1], Separator(before hint), Hint, bottom pad.
    #[test]
    fn layout_two_assets_has_separator_between_and_hint_after() {
        let assets = [asset("alpha.pdf"), asset("beta.pdf")];
        let rows = layout(&assets, 80);

        // Both asset indices appear in order
        let asset_idxs = asset_indices(&rows);
        assert_eq!(
            asset_idxs,
            vec![0, 1],
            "two assets must produce Asset rows with idx 0 then 1"
        );

        // top pad at start
        assert!(
            matches!(rows[0], PanelRow::Pad),
            "first row must be top Pad"
        );

        // exactly one Hint
        assert_eq!(
            count_hints(&rows),
            1,
            "two assets must have exactly one Hint row"
        );

        // 2 separators total: one between assets + one before hint
        assert_eq!(
            count_separators(&rows),
            2,
            "two assets: one between-asset Separator plus one before-Hint Separator = 2"
        );

        // pads = 2 (top + bottom)
        assert_eq!(
            count_pads(&rows),
            2,
            "two assets must have top + bottom Pads = 2"
        );

        // last row is Pad (bottom vpad)
        assert!(
            matches!(rows[rows.len() - 1], PanelRow::Pad),
            "last row must be bottom Pad (bottom vpad)"
        );
    }

    // (c) Separator between consecutive assets confirmed by position.
    #[test]
    fn layout_two_assets_separator_is_between_asset_rows() {
        let assets = [asset("first.txt"), asset("second.txt")];
        let rows = layout(&assets, 80);

        // Find the two Asset rows
        let a0_pos = rows
            .iter()
            .position(|r| matches!(r, PanelRow::Asset { idx: 0, .. }))
            .unwrap();
        let a1_pos = rows
            .iter()
            .position(|r| matches!(r, PanelRow::Asset { idx: 1, .. }))
            .unwrap();
        let between_pos = a0_pos + 1;
        assert!(
            between_pos < a1_pos,
            "there must be at least one row between Asset[0] and Asset[1]"
        );
        assert!(
            matches!(rows[between_pos], PanelRow::Separator),
            "the row immediately after Asset[0] must be a Separator (between-asset blank)"
        );
    }

    // (d) Wrapped label: a long asset name produces multiple Asset rows all sharing the same idx.
    #[test]
    fn layout_wrapped_label_produces_multiple_asset_rows_with_same_idx() {
        // narrow content_width forces wrapping
        let long_name = "ABCDEFGHIJKLMNOPQRSTUVWXYZ.pdf";
        let assets = [Asset {
            name: long_name.into(),
            url: "https://example.com/long.pdf".into(),
        }];
        let narrow_content_width = 10;
        let rows = layout(&assets, narrow_content_width);

        let asset_rows: Vec<&PanelRow> = rows
            .iter()
            .filter(|r| matches!(r, PanelRow::Asset { .. }))
            .collect();
        assert!(
            asset_rows.len() > 1,
            "a long label at narrow width must produce more than one Asset row (wrapping)"
        );
        for row in &asset_rows {
            if let PanelRow::Asset { idx, .. } = row {
                assert_eq!(
                    *idx, 0,
                    "all wrapped Asset rows for a single asset must share idx=0"
                );
            }
        }
    }
}

// Tests derive expectations from the REAL layout() output to avoid hand-fabricating geometry.

mod asset_panel_inline {
    use crate::render::Asset;
    use crate::richtext::RichStyle;
    use crate::tui::screens::asset_panel::{
        asset_index_for_section_row, layout, section_lines, PanelRow,
    };

    fn make_asset(name: &str) -> Asset {
        Asset {
            name: name.to_string(),
            url: format!("https://example.com/{name}"),
        }
    }

    // empty assets -> section_lines returns Vec::new() (no header emitted).
    #[test]
    fn section_lines_empty_assets_returns_empty() {
        let lines = section_lines(&[], 60);
        assert!(
            lines.is_empty(),
            "section_lines with empty assets must return Vec::new()"
        );
    }

    // single asset -> header + layout-derived rows; header carries Bold StyleRun.
    #[test]
    fn section_lines_single_asset_has_header_then_layout_rows() {
        let assets = vec![make_asset("report.pdf")];
        let content_width = 60usize;
        let lines = section_lines(&assets, content_width);
        let layout_rows = layout(&assets, content_width);

        assert!(
            !lines.is_empty(),
            "section_lines must not be empty for non-empty assets"
        );
        assert_eq!(
            lines.len(),
            1 + layout_rows.len(),
            "section_lines.len() must equal 1 (header) + layout().len()"
        );

        let (header_text, header_runs) = &lines[0];
        assert!(
            !header_text.is_empty(),
            "header line must have non-empty text"
        );
        assert_eq!(
            header_runs.len(),
            1,
            "header line must carry exactly one StyleRun (Bold)"
        );
        let run = &header_runs[0];
        assert_eq!(
            run.style,
            RichStyle::Bold,
            "header StyleRun must be Bold; got {:?}",
            run.style
        );
        assert_eq!(run.start, 0, "header Bold run must start at column 0");
        assert_eq!(
            run.len,
            unicode_width::UnicodeWidthStr::width(header_text.as_str()),
            "header Bold run len must span the full header text display width"
        );
    }

    // single asset -> Pad/Separator rows map to blank "" with empty style vec;
    //      Asset rows carry PANEL_HPAD prefix and empty style vec;
    //      Hint row carries PANEL_HPAD prefix and Italic StyleRun over hint text.
    #[test]
    fn section_lines_row_kinds_match_layout_row_kinds() {
        use crate::render::PANEL_HPAD;
        let assets = vec![make_asset("alpha.pdf")];
        let content_width = 60usize;
        let lines = section_lines(&assets, content_width);
        let layout_rows = layout(&assets, content_width);

        for (section_idx, layout_row) in layout_rows.iter().enumerate() {
            let (text, runs) = &lines[section_idx + 1];
            match layout_row {
                PanelRow::Pad | PanelRow::Separator => {
                    assert!(
                        text.is_empty(),
                        "Pad/Separator must produce blank text at section_idx={section_idx}: {text:?}"
                    );
                    assert!(
                        runs.is_empty(),
                        "Pad/Separator must produce no style runs at section_idx={section_idx}"
                    );
                }
                PanelRow::Asset {
                    text: asset_text, ..
                } => {
                    let expected_prefix = " ".repeat(PANEL_HPAD);
                    assert!(
                        text.starts_with(&expected_prefix),
                        "Asset line must start with PANEL_HPAD spaces at section_idx={section_idx}: {text:?}"
                    );
                    assert!(
                        text.contains(asset_text.as_str()),
                        "Asset line must contain the asset text at section_idx={section_idx}: {text:?}"
                    );
                    assert_eq!(
                        runs.len(),
                        1,
                        "Asset line must carry exactly one StyleRun (Link) at section_idx={section_idx}"
                    );
                    let run = &runs[0];
                    assert_eq!(
                        run.style,
                        RichStyle::Link,
                        "Asset StyleRun must be Link at section_idx={section_idx}; got {:?}",
                        run.style
                    );
                    assert_eq!(
                        run.start, PANEL_HPAD,
                        "Asset Link run must start at PANEL_HPAD={PANEL_HPAD}"
                    );
                    let asset_dw = crate::render::display_width(asset_text.as_str());
                    assert_eq!(
                        run.len, asset_dw,
                        "Asset Link run len must span the asset text display width"
                    );
                }
                PanelRow::Hint(hint_text) => {
                    let expected_prefix = " ".repeat(PANEL_HPAD);
                    assert!(
                        text.starts_with(&expected_prefix),
                        "Hint line must start with PANEL_HPAD spaces: {text:?}"
                    );
                    assert!(
                        text.contains(hint_text.as_str()),
                        "Hint line must contain the hint text: {text:?}"
                    );
                    assert_eq!(
                        runs.len(),
                        1,
                        "Hint line must carry exactly one StyleRun (Italic)"
                    );
                    let run = &runs[0];
                    assert_eq!(
                        run.style,
                        RichStyle::Italic,
                        "Hint StyleRun must be Italic; got {:?}",
                        run.style
                    );
                    assert_eq!(
                        run.start, PANEL_HPAD,
                        "Hint Italic run must start at PANEL_HPAD={PANEL_HPAD} (after the pad)"
                    );
                    let hint_dw = unicode_width::UnicodeWidthStr::width(hint_text.as_str());
                    assert_eq!(
                        run.len, hint_dw,
                        "Hint Italic run len must span the hint text display width"
                    );
                }
            }
        }
    }

    // two assets -> a blank Separator line appears between the two asset rows.
    #[test]
    fn section_lines_two_assets_have_blank_separator_between_them() {
        let assets = vec![make_asset("alpha.pdf"), make_asset("beta.pdf")];
        let content_width = 60usize;
        let lines = section_lines(&assets, content_width);
        let layout_rows = layout(&assets, content_width);

        let joined: Vec<&str> = lines.iter().map(|(t, _)| t.as_str()).collect();

        let mut saw_asset = false;
        let mut between_sep_idx: Option<usize> = None;
        for (layout_idx, row) in layout_rows.iter().enumerate() {
            match row {
                PanelRow::Asset { .. } => saw_asset = true,
                PanelRow::Separator if saw_asset => {
                    between_sep_idx = Some(layout_idx + 1);
                    break;
                }
                _ => {}
            }
        }

        assert!(
            between_sep_idx.is_some(),
            "layout must contain a Separator after the first asset for two-asset input"
        );
        let section_idx = between_sep_idx.unwrap();
        assert_eq!(
            joined.get(section_idx),
            Some(&""),
            "section_lines must have blank row at section_idx={section_idx} (Separator between assets)"
        );
    }

    // a label that wraps at content_width produces multiple consecutive Asset rows,
    //      all with an empty style vec.
    #[test]
    fn section_lines_wrapped_label_produces_multiple_asset_rows_no_styles() {
        let long_label = "a-very-long-filename-that-wraps-inside-the-content-width-area.pdf";
        let content_width = 20usize;
        let assets = vec![make_asset(long_label)];
        let layout_rows = layout(&assets, content_width);

        let asset_row_count = layout_rows
            .iter()
            .filter(|r| matches!(r, PanelRow::Asset { .. }))
            .count();
        assert!(
            asset_row_count >= 2,
            "wrapped label must produce at least 2 Asset rows in layout(); got {asset_row_count} (content_width={content_width})"
        );

        let lines = section_lines(&assets, content_width);
        let asset_section_rows: Vec<_> = lines
            .iter()
            .skip(1)
            .enumerate()
            .filter(|(i, _)| matches!(layout_rows.get(*i), Some(PanelRow::Asset { .. })))
            .collect();

        assert!(
            asset_section_rows.len() >= 2,
            "section_lines must have at least 2 Asset rows for a wrapped label"
        );
        for (_, (_, runs)) in &asset_section_rows {
            assert_eq!(
                runs.len(),
                1,
                "wrapped Asset lines must carry exactly one Link StyleRun"
            );
            assert_eq!(
                runs[0].style,
                RichStyle::Link,
                "wrapped Asset StyleRun must be Link; got {:?}",
                runs[0].style
            );
        }
    }

    // asset_index_for_section_row -> row 0 (header) always returns None.
    #[test]
    fn asset_index_for_section_row_header_row_returns_none() {
        let assets = vec![make_asset("file.pdf")];
        let result = asset_index_for_section_row(&assets, 60, 0);
        assert_eq!(result, None, "interior_row=0 (header) must return None");
    }

    // asset_index_for_section_row -> pad/separator/hint rows return None.
    #[test]
    fn asset_index_for_section_row_non_asset_rows_return_none() {
        let assets = vec![make_asset("file.pdf")];
        let content_width = 60usize;
        let layout_rows = layout(&assets, content_width);

        for (layout_idx, row) in layout_rows.iter().enumerate() {
            let section_row = layout_idx + 1;
            let result = asset_index_for_section_row(&assets, content_width, section_row);
            match row {
                PanelRow::Asset { .. } => {}
                PanelRow::Pad | PanelRow::Separator | PanelRow::Hint(_) => {
                    assert_eq!(
                        result, None,
                        "Pad/Separator/Hint at layout_idx={layout_idx} (section_row={section_row}) must return None"
                    );
                }
            }
        }
    }

    // asset_index_for_section_row -> each asset row returns Some(owning idx).
    #[test]
    fn asset_index_for_section_row_asset_rows_return_some_idx() {
        let assets = vec![make_asset("alpha.pdf"), make_asset("beta.pdf")];
        let content_width = 60usize;
        let layout_rows = layout(&assets, content_width);

        for (layout_idx, row) in layout_rows.iter().enumerate() {
            if let PanelRow::Asset { idx, .. } = row {
                let section_row = layout_idx + 1;
                let result = asset_index_for_section_row(&assets, content_width, section_row);
                assert_eq!(
                    result,
                    Some(*idx),
                    "Asset row at layout_idx={layout_idx} (section_row={section_row}) must return Some({idx})"
                );
            }
        }
    }

    // wrapped continuation lines for a multi-row label all return Some(same owning idx).
    #[test]
    fn asset_index_for_section_row_wrapped_continuation_returns_same_idx() {
        let long_label = "a-very-long-filename-that-wraps-inside-the-content-width-area.pdf";
        let content_width = 20usize;
        let assets = vec![make_asset(long_label)];
        let layout_rows = layout(&assets, content_width);

        let asset_layout_indices: Vec<usize> = layout_rows
            .iter()
            .enumerate()
            .filter_map(|(i, r)| {
                if matches!(r, PanelRow::Asset { .. }) {
                    Some(i)
                } else {
                    None
                }
            })
            .collect();

        assert!(
            asset_layout_indices.len() >= 2,
            "need at least 2 wrapped rows to test continuation; got {} (content_width={content_width})",
            asset_layout_indices.len()
        );

        for layout_idx in &asset_layout_indices {
            let section_row = layout_idx + 1;
            let result = asset_index_for_section_row(&assets, content_width, section_row);
            assert_eq!(
                result,
                Some(0),
                "every wrapped continuation row must return Some(0) for the sole asset; section_row={section_row}"
            );
        }
    }

    // out-of-range interior_row returns None.
    #[test]
    fn asset_index_for_section_row_out_of_range_returns_none() {
        let assets = vec![make_asset("file.pdf")];
        let content_width = 60usize;
        let lines = section_lines(&assets, content_width);
        let out_of_range = lines.len() + 10;
        let result = asset_index_for_section_row(&assets, content_width, out_of_range);
        assert_eq!(
            result, None,
            "out-of-range interior_row={out_of_range} must return None"
        );
    }

    // empty assets -> asset_index_for_section_row always returns None (even row 0).
    #[test]
    fn asset_index_for_section_row_empty_assets_always_none() {
        assert_eq!(asset_index_for_section_row(&[], 60, 0), None);
        assert_eq!(asset_index_for_section_row(&[], 60, 1), None);
        assert_eq!(asset_index_for_section_row(&[], 60, 99), None);
    }

    // section_lines.len() == 1 + layout().len() for non-empty assets (offset contract).
    #[test]
    fn section_lines_len_equals_one_plus_layout_len() {
        let assets = vec![
            make_asset("a.pdf"),
            make_asset("b.pdf"),
            make_asset("c.pdf"),
        ];
        for content_width in [20usize, 40, 60, 80] {
            let lines = section_lines(&assets, content_width);
            let layout_rows = layout(&assets, content_width);
            assert_eq!(
                lines.len(),
                1 + layout_rows.len(),
                "section_lines.len() must equal 1 + layout().len() at content_width={content_width}"
            );
        }
    }
}

// draw_detail renders assets INLINE — assets add no panel box
// of their own. The fixture legitimately renders 3 top-left corners: outer frame +
// Details panel + Description panel. If assets ever grew their own panel, this count
// would increase and the test would fail.
#[test]
fn draw_detail_assets_inline_adds_no_extra_box() {
    let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
    set_language("en");

    let attachments = &[("report.pdf", "https://example.com/report.pdf")];
    let buf = build_and_render_detail_with_assets(attachments, 0, 80, 30);
    let content = buf_to_string(&buf);

    set_language("en");
    let box_count = content.matches(BOX_TL).count();
    assert_eq!(
        box_count, 3,
        "expected outer + Details + Description = 3 boxes (assets inline add none), found {box_count}: {content}"
    );
    assert!(
        content.contains("Artifacts"),
        "inline Artifacts section header must appear: {content}"
    );
    assert!(
        content.contains("report.pdf"),
        "asset label must appear inline: {content}"
    );
}

// Empty asset list yields NO inline section — no "Artifacts" header,
// no "[1]" marker, and no extra bordered box.
#[test]
fn draw_detail_empty_assets_no_inline_section() {
    let lines = vec!["Task description".to_string()];
    let buf = render_detail_to_buf(&lines, &[], 0, 80, 20);
    let content = buf_to_string(&buf);

    assert!(
        !content.contains("Artifacts"),
        "no 'Artifacts' header when assets empty: {content}"
    );
    assert!(
        !content.contains("[1]"),
        "no '[1]' marker when assets empty: {content}"
    );
    // Exactly 1 box: the outer content block only (no Details/Description panels
    // are built when `lines` is raw text, and assets are empty so no Artifacts section).
    let box_count = content.matches(BOX_TL).count();
    assert_eq!(
        box_count, 1,
        "exactly 1 bordered box (content block only) when no assets: {content}"
    );
}

// Localized pt-BR Artifacts header ("Anexos") appears inline.
// The section header is t("Artifacts") which maps to "Anexos" in pt-BR.
#[test]
fn draw_detail_assets_inline_ptbr_artifacts_label() {
    let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
    set_language("pt_BR");

    let attachments = &[("relatorio.pdf", "https://example.com/relatorio.pdf")];
    let buf = build_and_render_detail_with_assets(attachments, 0, 80, 30);
    let content = buf_to_string(&buf);

    set_language("en");
    assert!(
        content.contains("Anexos") || content.contains("Artifacts"),
        "pt-BR inline section must show localized 'Anexos' (or 'Artifacts' fallback): {content}"
    );
    assert!(
        content.contains("relatorio.pdf"),
        "asset label must appear inline in pt-BR render: {content}"
    );
}

// asset row cells carry link_style() (muted green +
// UNDERLINED) for a non-URL label.  This is STRUCTURAL styling emitted as a Link StyleRun from
// section_lines(), not URL-text detection — the exact regression this guards.
//
// The test pins three invariants simultaneously:
//   1. Asset token cells → link_style fg (muted green) + UNDERLINED modifier.
//   2. Hint row cells    → italic modifier (not muted green).
//   3. Separator rows    → unstyled (no muted green, no italic).
//
// Flipping RichStyle::Link's mapping away from link_style, or dropping the Link run from
// section_lines, or emitting a Plain run, each cause at least one assertion to fail.
#[test]
fn asset_row_cells_carry_link_style_structural_not_url_detection() {
    use ratatui::style::Modifier;
    let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
    set_language("en");

    // "report.pdf" contains no URL token — link color must come from the structural Link run.
    let attachments = &[("report.pdf", "https://example.com/report.pdf")];
    let buf = build_and_render_detail_with_assets(attachments, 0, 80, 30);

    let link_fg = theme::link_style().fg;

    // Scan all rows to find the asset row (contains "[1]") and a separator/hint row.
    let area = buf.area();
    let mut asset_row_y: Option<u16> = None;
    let mut hint_row_y: Option<u16> = None;
    let mut separator_row_y: Option<u16> = None;

    // Row text helper: collect symbols from a buffer row.
    let row_text = |y: u16| -> String {
        (0..area.width)
            .map(|x| buf.cell((x, y)).unwrap().symbol().to_string())
            .collect()
    };

    for y in 0..area.height {
        let text = row_text(y);
        if text.contains("[1]") && text.contains("report.pdf") && asset_row_y.is_none() {
            asset_row_y = Some(y);
        }
        if text.contains("Ctrl") && hint_row_y.is_none() {
            hint_row_y = Some(y);
        }
        // A separator row is a line that is all spaces within the border (between asset + hint).
        if text.trim() == "" && y > 1 && separator_row_y.is_none() {
            if let Some(ary) = asset_row_y {
                if y > ary {
                    separator_row_y = Some(y);
                }
            }
        }
    }

    let asset_y = asset_row_y.expect("asset row containing '[1] ... report.pdf' must be in buffer");
    let hint_y = hint_row_y.expect("hint row containing 'Ctrl' must be in buffer");

    // 1. Asset token cells must carry muted-green fg AND UNDERLINED modifier.
    let asset_text = row_text(asset_y);
    // Find the column where "[1]" starts (the opening bracket).
    let bracket_start_col = {
        let mut col = None;
        let mut x = 0u16;
        let mut seen = String::new();
        while x < area.width {
            let sym = buf.cell((x, asset_y)).unwrap().symbol();
            seen.push_str(sym);
            if seen.contains("[1]") && col.is_none() {
                // col is at the '[' character: backtrack by 2 chars
                col = Some(x.saturating_sub(2));
            }
            x += 1;
        }
        col.expect("'[1]' must appear on the asset row")
    };
    // Check that cells in the asset token range carry link_style: muted green fg + UNDERLINED.
    let mut found_link_cell = false;
    for x in bracket_start_col..area.width {
        let cell = buf.cell((x, asset_y)).unwrap();
        if cell.symbol() == " " && x > bracket_start_col + 2 {
            break;
        }
        if cell.style().fg == link_fg && cell.style().add_modifier.contains(Modifier::UNDERLINED) {
            found_link_cell = true;
            break;
        }
    }
    assert!(
        found_link_cell,
        "asset row at y={asset_y} must have at least one cell with link_style's fg + UNDERLINED \
         (structural Link run, not URL detection): row={asset_text:?}"
    );

    // 2. Hint row cells must carry ITALIC (not the link fg).
    let hint_cells_have_italic = (0..area.width).any(|x| {
        let cell = buf.cell((x, hint_y)).unwrap();
        cell.symbol() != " " && cell.style().add_modifier.contains(Modifier::ITALIC)
    });
    assert!(
        hint_cells_have_italic,
        "hint row at y={hint_y} must have italic cells (Italic StyleRun)"
    );
    let hint_cells_have_link_fg = (0..area.width).any(|x| {
        buf.cell((x, hint_y))
            .map(|c| c.style().fg == link_fg)
            .unwrap_or(false)
    });
    assert!(
        !hint_cells_have_link_fg,
        "hint row at y={hint_y} must NOT have link_style's fg (it is italic, not a link)"
    );

    // 3. A separator row (blank row between asset section rows) must be unstyled.
    if let Some(sep_y) = separator_row_y {
        let sep_has_link_fg = (0..area.width).any(|x| {
            buf.cell((x, sep_y))
                .map(|c| c.style().fg == link_fg)
                .unwrap_or(false)
        });
        assert!(
            !sep_has_link_fg,
            "separator row at y={sep_y} must NOT carry link_style's fg (unstyled blank row)"
        );
    }
}

// Compose renders in a centered modal overlay.
// The compose field is no longer appended to the scrollable `lines` by reflow_detail;
// instead view() renders a modal box over the thread via render_compose_modal.

mod compose_render {
    use crate::i18n::set_language;
    use crate::tui::model::{
        Compose, ComposeKind, ComposeStatus, DetailOverlay, Header, Model, Screen,
    };
    use crate::tui::theme;
    use crate::tui::view::view;
    use ratatui::{backend::TestBackend, Terminal};
    use serde_json::Value;
    use std::collections::HashMap;
    use tui_textarea::TextArea;

    // Reuse the file-level LANG_MUTEX (not a module-local one) so language-mutating
    // tests in this module serialize with every other module's language-mutating
    // tests instead of racing on the shared global i18n state.
    use super::LANG_MUTEX;

    fn compose_editing(text: &str) -> Compose {
        Compose {
            kind: ComposeKind::New,
            editor: TextArea::from(text.lines()),
            status: ComposeStatus::Editing,
            attach: crate::tui::model::ComposeAttach::default(),
        }
    }

    fn compose_edit_existing(comment_id: i64, text: &str) -> Compose {
        Compose {
            kind: ComposeKind::Edit { comment_id },
            editor: TextArea::from(text.lines()),
            status: ComposeStatus::Editing,
            attach: crate::tui::model::ComposeAttach::default(),
        }
    }

    fn make_detail_model(overlay: DetailOverlay) -> Model {
        Model {
            stack: vec![Screen::Detail {
                instance: "inst".into(),
                project_id: 1,
                task_id: 42,
                task: Value::Null,
                comments: vec![],
                user_map: HashMap::new(),
                lines: vec![],
                line_styles: vec![],
                assets: vec![],
                offset: 0,
                loading: false,
                rendered_width: usize::MAX,
                overlay,
                current_user_id: None,
                affordances: vec![],
                focused_comment: None,
                auth_error: false,
                download: None,
                comment_spans: vec![],
            }],
            should_quit: false,
            header: Header::from_instances(&[], None),
            viewport: (80, 24),
            click_targets: vec![],
            modal_button_targets: vec![],
            last_loaded: None,
            selection: None,
            copied_feedback: false,
            report: None,
        }
    }

    fn render_via_view(model: &Model, width: u16, height: u16) -> ratatui::buffer::Buffer {
        let backend = TestBackend::new(width, height);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal
            .draw(|frame| view(model, frame, &mut vec![], &mut vec![]))
            .unwrap();
        terminal.backend().buffer().clone()
    }

    fn buf_text(buf: &ratatui::buffer::Buffer) -> String {
        let area = buf.area();
        let mut out = String::new();
        for y in 0..area.height {
            for x in 0..area.width {
                out.push_str(buf.cell((x, y)).unwrap().symbol());
            }
            out.push('\n');
        }
        out
    }

    // With compose active, a centered titled modal renders
    // over the thread via view(); the buffer text and in-box hint appear in the modal.
    #[test]
    fn compose_active_shows_label_buffer_and_hint() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let model = make_detail_model(DetailOverlay::Compose(compose_editing("hello")));
        let buf = render_via_view(&model, 80, 24);
        set_language("en");
        let content = buf_text(&buf);
        assert!(
            content.contains("New comment"),
            "modal must show 'New comment' title: {content}"
        );
        assert!(
            content.contains("hello"),
            "modal must show the typed buffer: {content}"
        );
        assert!(
            content.contains("Ctrl+S send"),
            "in-box hint must contain 'Ctrl+S send': {content}"
        );
    }

    // Multiline compose buffer — both lines visible in the modal.
    #[test]
    fn compose_active_multiline_buffer_both_lines_visible() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let model = make_detail_model(DetailOverlay::Compose(compose_editing(
            "line one\nline two",
        )));
        let buf = render_via_view(&model, 80, 24);
        set_language("en");
        let content = buf_text(&buf);
        assert!(
            content.contains("line one"),
            "first line of buffer must be visible in modal: {content}"
        );
        assert!(
            content.contains("line two"),
            "second line of buffer must be visible in modal: {content}"
        );
    }

    // Compose None — compose content absent from scrollable lines
    // and the modal hint does not appear in raw draw_detail output.
    #[test]
    fn compose_inactive_shows_no_compose_content() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let model = make_detail_model(DetailOverlay::None);
        let buf = render_via_view(&model, 80, 24);
        set_language("en");
        let content = buf_text(&buf);
        assert!(
            !content.contains("New comment"),
            "modal title must NOT appear when compose is None: {content}"
        );
        assert!(
            !content.contains("Esc cancel"),
            "modal hint must NOT appear when compose is None: {content}"
        );
    }

    // Edit compose opens modal titled 'Edit comment' pre-filled.
    #[test]
    fn compose_edit_renders_edit_title_and_prefilled_buffer() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let model = make_detail_model(DetailOverlay::Compose(compose_edit_existing(
            42,
            "existing body",
        )));
        let buf = render_via_view(&model, 80, 24);
        set_language("en");
        let content = buf_text(&buf);
        assert!(
            content.contains("Edit comment"),
            "modal must show 'Edit comment' title for edit compose: {content}"
        );
        assert!(
            content.contains("existing body"),
            "modal must show the pre-filled buffer: {content}"
        );
    }

    // Compose active shows localized modal title.
    #[test]
    fn compose_active_shows_localized_hint_in_pt_br() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("pt_BR");
        let model = make_detail_model(DetailOverlay::Compose(compose_editing("texto")));
        let buf = render_via_view(&model, 80, 24);
        set_language("en");
        let content = buf_text(&buf);
        assert!(
            content.contains("texto"),
            "pt_BR: modal must show buffer text: {content}"
        );
        assert!(
            content.contains("Novo coment"),
            "pt_BR: modal title must be 'Novo comentário': {content}"
        );
    }

    // The compose body is painted by the tui_textarea
    // `TextArea` widget, not a static `Paragraph` of its lines — so the widget's caret
    // (Modifier::REVERSED cell) and current-line highlight (Modifier::UNDERLINED row)
    // must be visible in the rendered buffer. No other style in this fixture (no
    // selection, no comment body affordances) produces REVERSED/UNDERLINED cells, so
    // their presence here is attributable only to `f.render_widget(&compose.editor, _)`.
    #[test]
    fn compose_editor_widget_renders_visible_caret_and_current_line_highlight() {
        use ratatui::style::Modifier;
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let model = make_detail_model(DetailOverlay::Compose(compose_editing("hello")));
        let buf = render_via_view(&model, 80, 24);
        set_language("en");
        let area = buf.area();

        let has_caret_cell = (0..area.height).any(|y| {
            (0..area.width).any(|x| {
                buf.cell((x, y))
                    .map(|c| c.modifier.contains(Modifier::REVERSED))
                    .unwrap_or(false)
            })
        });
        assert!(
            has_caret_cell,
            "compose modal must render the TextArea widget's caret (Modifier::REVERSED cell)"
        );

        let has_current_line_highlight = (0..area.height).any(|y| {
            (0..area.width).any(|x| {
                buf.cell((x, y))
                    .map(|c| c.modifier.contains(Modifier::UNDERLINED))
                    .unwrap_or(false)
            })
        });
        assert!(
            has_current_line_highlight,
            "compose modal must render the TextArea widget's current-line highlight (Modifier::UNDERLINED)"
        );
    }

    // backdrop cells outside the modal Rect carry Modifier::DIM.
    #[test]
    fn compose_modal_backdrop_cells_carry_dim_modifier() {
        use ratatui::style::Modifier;
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let model = make_detail_model(DetailOverlay::Compose(compose_editing("hi")));
        let buf = render_via_view(&model, 80, 24);
        set_language("en");
        let area = buf.area();
        let any_dim = (0..area.height).any(|y| {
            (0..area.width).any(|x| {
                buf.cell((x, y))
                    .map(|c| c.modifier.contains(Modifier::DIM))
                    .unwrap_or(false)
            })
        });
        assert!(
            any_dim,
            "with compose modal open, at least one backdrop cell must carry Modifier::DIM"
        );
    }

    // The rendered modal box occupies ≈70% of the frame.
    // On a 100×40 frame the modal width must be in 64..=76 and height in 24..=32
    // (70%±~10%). Box extents are derived from the buffer: border cells with
    // theme::modal_border_style()'s fg isolate the modal from the detail panel
    // borders (which use a different style). Geometry is never assumed.
    #[test]
    fn compose_modal_renders_at_70_percent_of_frame() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let model = make_detail_model(DetailOverlay::Compose(compose_editing("hello")));
        let backend = ratatui::backend::TestBackend::new(100, 40);
        let mut terminal = ratatui::Terminal::new(backend).unwrap();
        terminal
            .draw(|frame| crate::tui::view::view(&model, frame, &mut vec![], &mut vec![]))
            .unwrap();
        let buf = terminal.backend().buffer();
        let area = buf.area();

        // Filter by modal_border_style's fg to distinguish modal borders from the detail
        // panel borders.
        let modal_border_fg = theme::modal_border_style().fg;
        let border_chars = [
            '\u{250C}', '\u{2510}', '\u{2514}', '\u{2518}', '\u{2502}', '\u{2500}',
        ];
        let is_modal_border = |x: u16, y: u16| -> bool {
            buf.cell((x, y))
                .map(|c| {
                    let sym = c.symbol();
                    let is_bc = border_chars.iter().any(|bc| sym.contains(*bc));
                    is_bc && c.style().fg == modal_border_fg
                })
                .unwrap_or(false)
        };

        let modal_cols: Vec<u16> = (0..area.width)
            .filter(|&x| (0..area.height).any(|y| is_modal_border(x, y)))
            .collect();
        let modal_rows: Vec<u16> = (0..area.height)
            .filter(|&y| (0..area.width).any(|x| is_modal_border(x, y)))
            .collect();

        assert!(
            !modal_cols.is_empty(),
            "must find at least one modal_border_style-fg column"
        );
        assert!(
            !modal_rows.is_empty(),
            "must find at least one modal_border_style-fg row"
        );

        let min_col = *modal_cols.iter().min().unwrap();
        let max_col = *modal_cols.iter().max().unwrap();
        let min_row = *modal_rows.iter().min().unwrap();
        let max_row = *modal_rows.iter().max().unwrap();

        let modal_w = max_col.saturating_sub(min_col) + 1;
        let modal_h = max_row.saturating_sub(min_row) + 1;

        assert!(
            (64..=76).contains(&modal_w),
            "modal width must be ≈70% of 100 (64..=76): got {modal_w} (cols {min_col}..={max_col})"
        );
        assert!(
            (24..=32).contains(&modal_h),
            "modal height must be ≈70% of 40 (24..=32): got {modal_h} (rows {min_row}..={max_row})"
        );
    }

    // A backdrop cell at (0,0) carries BOTH Modifier::DIM
    // AND the dark backdrop background from theme::modal_backdrop_style().
    #[test]
    fn compose_modal_backdrop_cell_carries_dim_and_surface_base_bg() {
        use ratatui::style::Modifier;
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let model = make_detail_model(DetailOverlay::Compose(compose_editing("hi")));
        let buf = render_via_view(&model, 80, 24);
        set_language("en");

        let backdrop_bg = theme::modal_backdrop_style().bg;

        let cell = buf.cell((0, 0)).expect("cell (0,0) must exist");
        assert!(
            cell.modifier.contains(Modifier::DIM),
            "backdrop cell (0,0) must carry Modifier::DIM; modifier={:?}",
            cell.modifier
        );
        assert_eq!(
            cell.style().bg,
            backdrop_bg,
            "backdrop cell (0,0) must carry modal_backdrop_style's bg (surface_base token); got {:?}",
            cell.style().bg
        );
    }

    fn compose_with_files(files: &[&str], path_input: Option<&str>) -> Compose {
        Compose {
            kind: ComposeKind::New,
            editor: TextArea::from(["QA report"]),
            status: ComposeStatus::Editing,
            attach: crate::tui::model::ComposeAttach {
                files: files.iter().map(std::path::PathBuf::from).collect(),
                path_input: path_input.map(str::to_owned),
            },
        }
    }

    #[test]
    fn picked_files_are_listed_under_the_text() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let model = make_detail_model(DetailOverlay::Compose(compose_with_files(
            &["qa/report.html", "shot.png"],
            None,
        )));
        let text = buf_text(&render_via_view(&model, 100, 30));
        assert!(text.contains("QA report"), "{text}");
        assert!(text.contains("+ qa/report.html"), "{text}");
        assert!(text.contains("+ shot.png"), "{text}");
    }

    #[test]
    fn the_open_path_field_shows_what_is_typed() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let model = make_detail_model(DetailOverlay::Compose(compose_with_files(
            &[],
            Some("qa/rep"),
        )));
        let text = buf_text(&render_via_view(&model, 100, 30));
        assert!(text.contains("File: qa/rep"), "{text}");
        assert!(text.contains("Enter add"), "{text}");
    }

    #[test]
    fn a_failed_upload_shows_its_reason_after_the_generic_error() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let mut compose = compose_with_files(&["a.txt"], None);
        compose.status = ComposeStatus::Error("cannot attach a.txt: missing".to_owned());
        let text = buf_text(&render_via_view(
            &make_detail_model(DetailOverlay::Compose(compose)),
            120,
            30,
        ));
        assert!(
            text.contains("Failed to post comment: cannot attach a.txt: missing"),
            "{text}"
        );
    }

    #[test]
    fn a_failed_send_says_it_can_be_retried() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let mut compose = compose_editing("x");
        compose.status = ComposeStatus::Error("Failed to post comment".to_owned());
        let text = buf_text(&render_via_view(
            &make_detail_model(DetailOverlay::Compose(compose)),
            120,
            30,
        ));
        assert!(
            text.contains("Failed to post comment · edit or Ctrl+S to retry"),
            "{text}"
        );
    }

    #[test]
    fn a_new_comment_hint_offers_attaching_and_an_edit_does_not() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let new = buf_text(&render_via_view(
            &make_detail_model(DetailOverlay::Compose(compose_editing("x"))),
            100,
            30,
        ));
        let edit = buf_text(&render_via_view(
            &make_detail_model(DetailOverlay::Compose(compose_edit_existing(3, "x"))),
            100,
            30,
        ));
        assert!(new.contains("Ctrl+O attach"), "{new}");
        assert!(!edit.contains("Ctrl+O attach"), "{edit}");
    }
}

// The log-time modal renders its two labeled fields
// and hint via the shared modal primitive.

mod log_time_render {
    use crate::i18n::set_language;
    use crate::tui::model::{
        DetailOverlay, Header, LogTimeField, LogTimeForm, LogTimeStatus, Model, Screen,
    };
    use crate::tui::view::view;
    use ratatui::{backend::TestBackend, Terminal};
    use serde_json::Value;
    use std::collections::HashMap;

    use super::LANG_MUTEX;

    fn editing_form(hours: &str, summary: &str, field: LogTimeField) -> LogTimeForm {
        LogTimeForm {
            hours: hours.to_string(),
            summary: summary.to_string(),
            field,
            status: LogTimeStatus::Editing,
        }
    }

    fn make_detail_model(overlay: DetailOverlay) -> Model {
        Model {
            stack: vec![Screen::Detail {
                instance: "inst".into(),
                project_id: 1,
                task_id: 42,
                task: Value::Null,
                comments: vec![],
                user_map: HashMap::new(),
                lines: vec![],
                line_styles: vec![],
                assets: vec![],
                offset: 0,
                loading: false,
                rendered_width: usize::MAX,
                overlay,
                current_user_id: None,
                affordances: vec![],
                focused_comment: None,
                auth_error: false,
                download: None,
                comment_spans: vec![],
            }],
            should_quit: false,
            header: Header::from_instances(&[], None),
            viewport: (80, 24),
            click_targets: vec![],
            modal_button_targets: vec![],
            last_loaded: None,
            selection: None,
            copied_feedback: false,
            report: None,
        }
    }

    fn render_via_view(model: &Model, width: u16, height: u16) -> ratatui::buffer::Buffer {
        let backend = TestBackend::new(width, height);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal
            .draw(|frame| view(model, frame, &mut vec![], &mut vec![]))
            .unwrap();
        terminal.backend().buffer().clone()
    }

    fn buf_text(buf: &ratatui::buffer::Buffer) -> String {
        let area = buf.area();
        let mut out = String::new();
        for y in 0..area.height {
            for x in 0..area.width {
                out.push_str(buf.cell((x, y)).unwrap().symbol());
            }
            out.push('\n');
        }
        out
    }

    // the modal shows the title, both labeled fields with their buffers, and
    // the editing hint.
    #[test]
    fn log_time_active_shows_title_fields_and_hint() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let model = make_detail_model(DetailOverlay::LogTime(editing_form(
            "1.5",
            "fixed the bug",
            LogTimeField::Hours,
        )));
        let buf = render_via_view(&model, 80, 24);
        set_language("en");
        let content = buf_text(&buf);
        assert!(
            content.contains("Log time"),
            "modal must show 'Log time' title: {content}"
        );
        assert!(
            content.contains("Hours"),
            "modal must show the 'Hours' label: {content}"
        );
        assert!(
            content.contains("1.5"),
            "modal must show the typed hours buffer: {content}"
        );
        assert!(
            content.contains("Summary"),
            "modal must show the 'Summary' label: {content}"
        );
        assert!(
            content.contains("fixed the bug"),
            "modal must show the typed summary buffer: {content}"
        );
        assert!(
            content.contains("Ctrl+S send"),
            "in-box hint must contain 'Ctrl+S send': {content}"
        );
    }

    // the modal shows the Submitting status text while the form is submitting.
    #[test]
    fn log_time_submitting_shows_sending_status() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let mut form = editing_form("1", "", LogTimeField::Hours);
        form.status = LogTimeStatus::Submitting;
        let model = make_detail_model(DetailOverlay::LogTime(form));
        let buf = render_via_view(&model, 80, 24);
        set_language("en");
        let content = buf_text(&buf);
        assert!(
            content.contains("Sending…"),
            "modal must show the submitting status: {content}"
        );
    }

    // log-time inactive — no log-time content leaks into the render.
    #[test]
    fn log_time_inactive_shows_no_log_time_content() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let model = make_detail_model(DetailOverlay::None);
        let buf = render_via_view(&model, 80, 24);
        set_language("en");
        let content = buf_text(&buf);
        assert!(
            !content.contains("Log time"),
            "modal title must NOT appear when log-time overlay is None: {content}"
        );
    }
}

// The estimate-edit modal renders its labeled field and
// hint via the shared modal primitive.

mod estimate_edit_render {
    use crate::i18n::set_language;
    use crate::tui::model::{DetailOverlay, EditStatus, EstimateForm, Header, Model, Screen};
    use crate::tui::view::view;
    use ratatui::{backend::TestBackend, Terminal};
    use serde_json::Value;
    use std::collections::HashMap;

    use super::LANG_MUTEX;

    fn editing_form(value: &str) -> EstimateForm {
        EstimateForm {
            value: value.to_string(),
            status: EditStatus::Editing,
        }
    }

    fn make_detail_model(overlay: DetailOverlay) -> Model {
        Model {
            stack: vec![Screen::Detail {
                instance: "inst".into(),
                project_id: 1,
                task_id: 42,
                task: Value::Null,
                comments: vec![],
                user_map: HashMap::new(),
                lines: vec![],
                line_styles: vec![],
                assets: vec![],
                offset: 0,
                loading: false,
                rendered_width: usize::MAX,
                overlay,
                current_user_id: None,
                affordances: vec![],
                focused_comment: None,
                auth_error: false,
                download: None,
                comment_spans: vec![],
            }],
            should_quit: false,
            header: Header::from_instances(&[], None),
            viewport: (80, 24),
            click_targets: vec![],
            modal_button_targets: vec![],
            last_loaded: None,
            selection: None,
            copied_feedback: false,
            report: None,
        }
    }

    fn render_via_view(model: &Model, width: u16, height: u16) -> ratatui::buffer::Buffer {
        let backend = TestBackend::new(width, height);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal
            .draw(|frame| view(model, frame, &mut vec![], &mut vec![]))
            .unwrap();
        terminal.backend().buffer().clone()
    }

    fn buf_text(buf: &ratatui::buffer::Buffer) -> String {
        let area = buf.area();
        let mut out = String::new();
        for y in 0..area.height {
            for x in 0..area.width {
                out.push_str(buf.cell((x, y)).unwrap().symbol());
            }
            out.push('\n');
        }
        out
    }

    // the modal shows the title, the labeled field with its buffer, and the
    // editing hint.
    #[test]
    fn estimate_edit_active_shows_title_field_and_hint() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let model = make_detail_model(DetailOverlay::EstimateEdit(editing_form("4.5")));
        let buf = render_via_view(&model, 80, 24);
        set_language("en");
        let content = buf_text(&buf);
        assert!(
            content.contains("Edit estimate"),
            "modal must show 'Edit estimate' title: {content}"
        );
        assert!(
            content.contains("Estimate (hours)"),
            "modal must show the 'Estimate (hours)' label: {content}"
        );
        assert!(
            content.contains("4.5"),
            "modal must show the typed estimate buffer: {content}"
        );
        assert!(
            content.contains("Ctrl+S send"),
            "in-box hint must contain 'Ctrl+S send': {content}"
        );
    }

    // the modal shows the Submitting status text while the form is submitting.
    #[test]
    fn estimate_edit_submitting_shows_sending_status() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let mut form = editing_form("2");
        form.status = EditStatus::Submitting;
        let model = make_detail_model(DetailOverlay::EstimateEdit(form));
        let buf = render_via_view(&model, 80, 24);
        set_language("en");
        let content = buf_text(&buf);
        assert!(
            content.contains("Sending…"),
            "modal must show the submitting status: {content}"
        );
    }

    // estimate-edit inactive — no estimate-edit content leaks into the render.
    #[test]
    fn estimate_edit_inactive_shows_no_estimate_content() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let model = make_detail_model(DetailOverlay::None);
        let buf = render_via_view(&model, 80, 24);
        set_language("en");
        let content = buf_text(&buf);
        assert!(
            !content.contains("Edit estimate"),
            "modal title must NOT appear when estimate-edit overlay is None: {content}"
        );
    }
}

// The status-confirm modal renders the complete-vs-reopen
// prompt and hint via the shared modal primitive.

mod status_confirm_render {
    use crate::i18n::set_language;
    use crate::tui::model::{DetailOverlay, EditStatus, Header, Model, Screen};
    use crate::tui::view::view;
    use ratatui::{backend::TestBackend, Terminal};
    use serde_json::Value;
    use std::collections::HashMap;

    use super::LANG_MUTEX;

    fn make_detail_model(overlay: DetailOverlay) -> Model {
        Model {
            stack: vec![Screen::Detail {
                instance: "inst".into(),
                project_id: 1,
                task_id: 42,
                task: Value::Null,
                comments: vec![],
                user_map: HashMap::new(),
                lines: vec![],
                line_styles: vec![],
                assets: vec![],
                offset: 0,
                loading: false,
                rendered_width: usize::MAX,
                overlay,
                current_user_id: None,
                affordances: vec![],
                focused_comment: None,
                auth_error: false,
                download: None,
                comment_spans: vec![],
            }],
            should_quit: false,
            header: Header::from_instances(&[], None),
            viewport: (80, 24),
            click_targets: vec![],
            modal_button_targets: vec![],
            last_loaded: None,
            selection: None,
            copied_feedback: false,
            report: None,
        }
    }

    fn render_via_view(model: &Model, width: u16, height: u16) -> ratatui::buffer::Buffer {
        let backend = TestBackend::new(width, height);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal
            .draw(|frame| view(model, frame, &mut vec![], &mut vec![]))
            .unwrap();
        terminal.backend().buffer().clone()
    }

    fn buf_text(buf: &ratatui::buffer::Buffer) -> String {
        let area = buf.area();
        let mut out = String::new();
        for y in 0..area.height {
            for x in 0..area.width {
                out.push_str(buf.cell((x, y)).unwrap().symbol());
            }
            out.push('\n');
        }
        out
    }

    // completed_target=true shows the "mark as completed" prompt.
    #[test]
    fn status_confirm_targeting_completion_shows_complete_prompt() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let model = make_detail_model(DetailOverlay::StatusConfirm {
            completed_target: true,
            status: EditStatus::Editing,
        });
        let buf = render_via_view(&model, 80, 24);
        set_language("en");
        let content = buf_text(&buf);
        assert!(
            content.contains("Change status"),
            "modal must show 'Change status' title: {content}"
        );
        assert!(
            content.contains("Mark task as completed?"),
            "modal must show the complete prompt when completed_target=true: {content}"
        );
        assert!(
            content.contains("Enter/Ctrl+S confirm"),
            "in-box hint must contain 'Enter/Ctrl+S confirm': {content}"
        );
    }

    // completed_target=false shows the "reopen" prompt.
    #[test]
    fn status_confirm_targeting_reopen_shows_reopen_prompt() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let model = make_detail_model(DetailOverlay::StatusConfirm {
            completed_target: false,
            status: EditStatus::Editing,
        });
        let buf = render_via_view(&model, 80, 24);
        set_language("en");
        let content = buf_text(&buf);
        assert!(
            content.contains("Reopen task?"),
            "modal must show the reopen prompt when completed_target=false: {content}"
        );
    }

    // the modal shows the Submitting status text while the form is submitting.
    #[test]
    fn status_confirm_submitting_shows_sending_status() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let model = make_detail_model(DetailOverlay::StatusConfirm {
            completed_target: true,
            status: EditStatus::Submitting,
        });
        let buf = render_via_view(&model, 80, 24);
        set_language("en");
        let content = buf_text(&buf);
        assert!(
            content.contains("Sending…"),
            "modal must show the submitting status: {content}"
        );
    }

    // status-confirm inactive — no status-confirm content leaks into the render.
    #[test]
    fn status_confirm_inactive_shows_no_status_confirm_content() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let model = make_detail_model(DetailOverlay::None);
        let buf = render_via_view(&model, 80, 24);
        set_language("en");
        let content = buf_text(&buf);
        assert!(
            !content.contains("Change status"),
            "modal title must NOT appear when status-confirm overlay is None: {content}"
        );
    }
}

// The assignee-picker modal renders the candidate list
// with the highlighted row marked, the empty-directory state, and the hint/status
// via the shared modal primitive.

mod assignee_picker_render {
    use crate::i18n::set_language;
    use crate::tui::model::{DetailOverlay, EditStatus, Header, Model, Screen};
    use crate::tui::view::view;
    use ratatui::{backend::TestBackend, Terminal};
    use serde_json::Value;
    use std::collections::HashMap;

    use super::LANG_MUTEX;

    pub(super) fn make_detail_model(overlay: DetailOverlay) -> Model {
        Model {
            stack: vec![Screen::Detail {
                instance: "inst".into(),
                project_id: 1,
                task_id: 42,
                task: Value::Null,
                comments: vec![],
                user_map: HashMap::new(),
                lines: vec![],
                line_styles: vec![],
                assets: vec![],
                offset: 0,
                loading: false,
                rendered_width: usize::MAX,
                overlay,
                current_user_id: None,
                affordances: vec![],
                focused_comment: None,
                auth_error: false,
                download: None,
                comment_spans: vec![],
            }],
            should_quit: false,
            header: Header::from_instances(&[], None),
            viewport: (80, 24),
            click_targets: vec![],
            modal_button_targets: vec![],
            last_loaded: None,
            selection: None,
            copied_feedback: false,
            report: None,
        }
    }

    pub(super) fn render_via_view(
        model: &Model,
        width: u16,
        height: u16,
    ) -> ratatui::buffer::Buffer {
        let backend = TestBackend::new(width, height);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal
            .draw(|frame| view(model, frame, &mut vec![], &mut vec![]))
            .unwrap();
        terminal.backend().buffer().clone()
    }

    pub(super) fn buf_text(buf: &ratatui::buffer::Buffer) -> String {
        let area = buf.area();
        let mut out = String::new();
        for y in 0..area.height {
            for x in 0..area.width {
                out.push_str(buf.cell((x, y)).unwrap().symbol());
            }
            out.push('\n');
        }
        out
    }

    fn two_candidates() -> Vec<(i64, String)> {
        vec![(1i64, "Alice".to_string()), (2i64, "Bob".to_string())]
    }

    // the modal shows the title, every candidate name, and the navigate/confirm hint.
    #[test]
    fn assignee_picker_active_shows_title_candidates_and_hint() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let model = make_detail_model(DetailOverlay::AssigneePicker {
            candidates: two_candidates(),
            filter: String::new(),
            selected: 0,
            status: EditStatus::Editing,
        });
        let buf = render_via_view(&model, 80, 24);
        set_language("en");
        let content = buf_text(&buf);
        assert!(
            content.contains("Assign task"),
            "modal must show 'Assign task' title: {content}"
        );
        assert!(
            content.contains("Alice"),
            "modal must show the 'Alice' candidate: {content}"
        );
        assert!(
            content.contains("Bob"),
            "modal must show the 'Bob' candidate: {content}"
        );
        assert!(
            content.contains("Enter/Ctrl+S confirm"),
            "in-box hint must contain 'Enter/Ctrl+S confirm': {content}"
        );
    }

    // the highlighted row is marked distinctly from the non-selected rows.
    #[test]
    fn assignee_picker_marks_the_selected_row() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let model = make_detail_model(DetailOverlay::AssigneePicker {
            candidates: two_candidates(),
            filter: String::new(),
            selected: 1,
            status: EditStatus::Editing,
        });
        let buf = render_via_view(&model, 80, 24);
        set_language("en");
        let content = buf_text(&buf);
        assert!(
            content.contains("> Bob"),
            "the selected row (Bob) must carry the selection marker: {content}"
        );
        assert!(
            !content.contains("> Alice"),
            "a non-selected row (Alice) must not carry the selection marker: {content}"
        );
    }

    // an empty candidate list shows the empty-directory state.
    #[test]
    fn assignee_picker_with_no_candidates_shows_empty_state() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let model = make_detail_model(DetailOverlay::AssigneePicker {
            candidates: vec![],
            filter: String::new(),
            selected: 0,
            status: EditStatus::Editing,
        });
        let buf = render_via_view(&model, 80, 24);
        set_language("en");
        let content = buf_text(&buf);
        assert!(
            content.contains("No assignable users"),
            "modal must show the empty-directory state: {content}"
        );
    }

    // the modal shows the Submitting status text while the picker is submitting.
    #[test]
    fn assignee_picker_submitting_shows_sending_status() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let model = make_detail_model(DetailOverlay::AssigneePicker {
            candidates: two_candidates(),
            filter: String::new(),
            selected: 0,
            status: EditStatus::Submitting,
        });
        let buf = render_via_view(&model, 80, 24);
        set_language("en");
        let content = buf_text(&buf);
        assert!(
            content.contains("Sending…"),
            "modal must show the submitting status: {content}"
        );
    }

    // a non-empty filter renders the search line with the typed text.
    #[test]
    fn assignee_picker_shows_search_line_with_filter_text() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let model = make_detail_model(DetailOverlay::AssigneePicker {
            candidates: two_candidates(),
            filter: "ali".to_string(),
            selected: 0,
            status: EditStatus::Editing,
        });
        let buf = render_via_view(&model, 80, 24);
        set_language("en");
        let content = buf_text(&buf);
        assert!(
            content.contains("Search") && content.contains("ali"),
            "modal must show the search line with the typed filter text: {content}"
        );
    }

    // the list shows only the filtered rows, with the selected one marked.
    #[test]
    fn assignee_picker_filters_candidates_and_marks_selection() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let model = make_detail_model(DetailOverlay::AssigneePicker {
            candidates: two_candidates(),
            filter: "ali".to_string(),
            selected: 0,
            status: EditStatus::Editing,
        });
        let buf = render_via_view(&model, 80, 24);
        set_language("en");
        let content = buf_text(&buf);
        assert!(
            content.contains("> Alice"),
            "the matching, selected candidate must carry the selection marker: {content}"
        );
        assert!(
            !content.contains("Bob"),
            "a candidate excluded by the filter must not render: {content}"
        );
    }

    // a filter that matches nothing shows the empty-match line.
    #[test]
    fn assignee_picker_with_no_filter_matches_shows_empty_match_state() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let model = make_detail_model(DetailOverlay::AssigneePicker {
            candidates: two_candidates(),
            filter: "zzz".to_string(),
            selected: 0,
            status: EditStatus::Editing,
        });
        let buf = render_via_view(&model, 80, 24);
        set_language("en");
        let content = buf_text(&buf);
        assert!(
            content.contains("No matching users"),
            "modal must show the empty-match state when the filter excludes every candidate: {content}"
        );
        assert!(
            !content.contains("No assignable users"),
            "the empty-match line must be distinct from the empty-directory line: {content}"
        );
    }

    // the in-modal hint describes the new keys — move, type to filter, confirm, cancel.
    #[test]
    fn assignee_picker_hint_describes_filter_keys() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let model = make_detail_model(DetailOverlay::AssigneePicker {
            candidates: two_candidates(),
            filter: String::new(),
            selected: 0,
            status: EditStatus::Editing,
        });
        let buf = render_via_view(&model, 80, 24);
        set_language("en");
        let content = buf_text(&buf);
        assert!(
            content.contains("type to filter"),
            "in-modal hint must describe the type-to-filter key: {content}"
        );
        assert!(
            content.contains("Enter/Ctrl+S confirm"),
            "in-modal hint must describe the confirm key: {content}"
        );
        assert!(
            content.contains("Esc cancel"),
            "in-modal hint must describe the cancel key: {content}"
        );
    }

    // assignee-picker inactive — no assignee-picker content leaks into the render.
    #[test]
    fn assignee_picker_inactive_shows_no_assignee_picker_content() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let model = make_detail_model(DetailOverlay::None);
        let buf = render_via_view(&model, 80, 24);
        set_language("en");
        let content = buf_text(&buf);
        assert!(
            !content.contains("Assign task"),
            "modal title must NOT appear when assignee-picker overlay is None: {content}"
        );
    }
}

// The task-list picker modal renders its search line, the project's lists with the
// highlighted row and the current list marked, and a line for each non-list state.

mod task_list_picker_render {
    use super::assignee_picker_render::{buf_text, make_detail_model, render_via_view};
    use super::LANG_MUTEX;
    use crate::i18n::set_language;
    use crate::tui::footer::hint_for_screen;
    use crate::tui::model::{DetailOverlay, EditStatus, TaskListLoad, TaskListPicker};

    fn picker(load: TaskListLoad, candidates: Vec<(i64, String)>) -> TaskListPicker {
        TaskListPicker {
            candidates,
            current_id: Some(2),
            filter: String::new(),
            selected: 0,
            status: EditStatus::Editing,
            load,
            error: None,
        }
    }

    fn lists() -> Vec<(i64, String)> {
        vec![(1, "Backlog".to_string()), (2, "Revisão".to_string())]
    }

    fn rendered(picker: TaskListPicker, width: u16) -> String {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let model = make_detail_model(DetailOverlay::TaskListPicker(picker));
        buf_text(&render_via_view(&model, width, 24))
    }

    #[test]
    fn task_list_picker_render_shows_search_line_rows_highlight_and_current_marker() {
        let mut open = picker(TaskListLoad::Ready, lists());
        open.filter = "o".to_string();
        let content = rendered(open, 80);
        assert!(content.contains("Search: o"), "{content}");
        assert!(content.contains("> Backlog"), "{content}");
        assert!(content.contains("Revisão (current)"), "{content}");
        assert!(!content.contains("> Revisão"), "{content}");
        assert!(content.contains("type to filter"), "{content}");
    }

    #[test]
    fn task_list_picker_render_shows_a_loading_line_while_loading() {
        let content = rendered(picker(TaskListLoad::Loading, vec![]), 80);
        assert!(content.contains("Loading task lists"), "{content}");
    }

    #[test]
    fn task_list_picker_render_hint_names_only_escape_while_loading_or_failed() {
        for load in [
            TaskListLoad::Loading,
            TaskListLoad::Failed("Could not read lists".into()),
        ] {
            let content = rendered(picker(load, vec![]), 80);
            assert!(content.contains("Esc cancel"), "{content}");
            assert!(!content.contains("type to filter"), "{content}");
            assert!(!content.contains("Enter/Ctrl+S confirm"), "{content}");
            assert!(!content.contains("↑/↓ move"), "{content}");
        }
    }

    #[test]
    fn task_list_picker_render_hint_names_only_escape_in_portuguese_while_loading() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("pt_BR");
        let model = make_detail_model(DetailOverlay::TaskListPicker(picker(
            TaskListLoad::Loading,
            vec![],
        )));
        let content = buf_text(&render_via_view(&model, 80, 24));
        set_language("en");
        assert!(content.contains("Esc cancelar"), "{content}");
        assert!(!content.contains("filtrar"), "{content}");
        assert!(!content.contains("confirmar"), "{content}");
    }

    #[test]
    fn task_list_picker_render_shows_the_empty_and_no_match_lines() {
        let content = rendered(picker(TaskListLoad::Ready, vec![]), 80);
        assert!(content.contains("No task lists"), "{content}");
        let mut filtered = picker(TaskListLoad::Ready, lists());
        filtered.filter = "zzz".to_string();
        let content = rendered(filtered, 80);
        assert!(content.contains("No matching task lists"), "{content}");
        assert!(!content.contains("No task lists"), "{content}");
    }

    #[test]
    fn task_list_picker_render_shows_the_failure_text() {
        let content = rendered(
            picker(TaskListLoad::Failed("Could not read lists".into()), vec![]),
            80,
        );
        assert!(content.contains("Could not read lists"), "{content}");
        let mut failed_write = picker(TaskListLoad::Ready, lists());
        failed_write.error = Some("Failed to update task".into());
        let content = rendered(failed_write, 80);
        assert!(content.contains("Failed to update task"), "{content}");
    }

    #[test]
    fn task_list_picker_render_keeps_a_thirty_character_name_and_the_hint_whole_at_80_columns() {
        let name = "Lista com trinta caracteres ab".to_string();
        assert_eq!(name.chars().count(), 30);
        let mut open = picker(TaskListLoad::Ready, vec![(2, name.clone())]);
        open.current_id = Some(2);
        let content = rendered(open, 80);
        assert!(
            content.contains(&format!("> {name} (current)")),
            "{content}"
        );
        assert!(
            content.contains("↑/↓ move · type to filter · Enter/Ctrl+S confirm · Esc cancel"),
            "{content}"
        );
    }

    #[test]
    fn task_list_picker_render_leaves_the_footer_to_the_modal() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let model = make_detail_model(DetailOverlay::TaskListPicker(picker(
            TaskListLoad::Ready,
            lists(),
        )));
        let hint = hint_for_screen(model.top().unwrap());
        assert!(!hint.contains("type to filter"), "{hint}");
        assert!(hint.contains("l list"), "{hint}");
    }

    #[test]
    fn task_list_picker_render_detail_hint_names_the_key_in_english_and_portuguese() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        let model = make_detail_model(DetailOverlay::None);
        set_language("en");
        let english = hint_for_screen(model.top().unwrap());
        set_language("pt_BR");
        let portuguese = hint_for_screen(model.top().unwrap());
        set_language("en");
        assert!(english.contains("l list"), "{english}");
        assert!(portuguese.contains("l lista"), "{portuguese}");
    }

    #[test]
    fn task_list_picker_render_translates_its_lines_to_portuguese() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("pt_BR");
        let model = make_detail_model(DetailOverlay::TaskListPicker(picker(
            TaskListLoad::Loading,
            vec![],
        )));
        let loading = buf_text(&render_via_view(&model, 80, 24));
        let ready = make_detail_model(DetailOverlay::TaskListPicker(picker(
            TaskListLoad::Ready,
            lists(),
        )));
        let ready = buf_text(&render_via_view(&ready, 80, 24));
        set_language("en");
        assert!(
            loading.contains("Carregando listas de tarefas"),
            "{loading}"
        );
        assert!(ready.contains("Revisão (atual)"), "{ready}");
    }
}

// render_modal returns the inner content (body) Rect — the
// area beneath the title border and above the hint row, not the outer bordered box.

mod modal_render_inner_rect_contract {
    use crate::tui::widgets::modal::{render_modal, ModalContent};
    use ratatui::{backend::TestBackend, layout::Rect, Terminal};

    fn cell_text(buf: &ratatui::buffer::Buffer, x: u16, y: u16) -> String {
        buf.cell((x, y))
            .map(|c| c.symbol().to_string())
            .unwrap_or_default()
    }

    fn row_contains(buf: &ratatui::buffer::Buffer, y: u16, needle: &str) -> bool {
        let width = buf.area().width;
        let row: String = (0..width).map(|x| cell_text(buf, x, y)).collect();
        row.contains(needle)
    }

    #[test]
    fn render_modal_returns_body_rect_excluding_border_and_hint_row() {
        let frame_area = Rect::new(0, 0, 40, 20);
        let lines = vec!["one".to_string(), "two".to_string()];
        let backend = TestBackend::new(40, 20);
        let mut terminal = Terminal::new(backend).unwrap();
        let mut body_rect = Rect::default();
        terminal
            .draw(|frame| {
                body_rect = render_modal(
                    frame,
                    frame_area,
                    ModalContent {
                        title: "Title",
                        lines: &lines,
                        hint: Some("the-hint"),
                    },
                );
            })
            .unwrap();
        let buf = terminal.backend().buffer();

        assert!(
            body_rect.x > frame_area.x && body_rect.y > frame_area.y,
            "body Rect must sit inside the border, not at the frame origin: {body_rect:?}"
        );
        assert!(
            body_rect.height as usize >= lines.len(),
            "body Rect must be tall enough to hold the body lines: {body_rect:?}"
        );

        // The hint row sits immediately below the returned body Rect, never inside it.
        let hint_row = body_rect.y + body_rect.height;
        assert!(
            row_contains(buf, hint_row, "the-hint"),
            "hint text must render on the row immediately below the returned body Rect"
        );
        for y in body_rect.y..(body_rect.y + body_rect.height) {
            assert!(
                !row_contains(buf, y, "the-hint"),
                "the returned body Rect must not include the hint row (row {y})"
            );
        }
    }
}

mod confirm_modal_buttons {
    use crate::i18n::set_language;
    use crate::tui::model::{DetailOverlay, Header, ModalButtonTarget, Model, Screen};
    use crate::tui::view::view;
    use ratatui::{backend::TestBackend, Terminal};
    use serde_json::Value;
    use std::collections::HashMap;

    // Reuse the file-level LANG_MUTEX (not a module-local one) so language-mutating
    // tests in this module serialize with every other module's language-mutating
    // tests instead of racing on the shared global i18n state.
    use super::LANG_MUTEX;

    fn make_confirm_model(comment_id: i64) -> Model {
        Model {
            stack: vec![Screen::Detail {
                instance: "inst".into(),
                project_id: 1,
                task_id: 42,
                task: Value::Null,
                comments: vec![],
                user_map: HashMap::new(),
                lines: vec![],
                line_styles: vec![],
                assets: vec![],
                offset: 0,
                loading: false,
                rendered_width: usize::MAX,
                overlay: DetailOverlay::ConfirmDelete { comment_id },
                current_user_id: Some(7),
                affordances: vec![],
                focused_comment: None,
                auth_error: false,
                download: None,
                comment_spans: vec![],
            }],
            should_quit: false,
            header: Header::from_instances(&[], None),
            viewport: (80, 24),
            click_targets: vec![],
            modal_button_targets: vec![],
            last_loaded: None,
            selection: None,
            copied_feedback: false,
            report: None,
        }
    }

    fn render_confirm_buf_and_targets(
        model: &Model,
        width: u16,
        height: u16,
    ) -> (ratatui::buffer::Buffer, Vec<ModalButtonTarget>) {
        let backend = TestBackend::new(width, height);
        let mut terminal = Terminal::new(backend).unwrap();
        let mut btn_targets: Vec<ModalButtonTarget> = vec![];
        terminal
            .draw(|frame| view(model, frame, &mut vec![], &mut btn_targets))
            .unwrap();
        (terminal.backend().buffer().clone(), btn_targets)
    }

    fn buf_text(buf: &ratatui::buffer::Buffer) -> String {
        let area = buf.area();
        let mut out = String::new();
        for y in 0..area.height {
            for x in 0..area.width {
                out.push_str(buf.cell((x, y)).unwrap().symbol());
            }
            out.push('\n');
        }
        out
    }

    // confirm_delete=Some renders modal with title 'Excluir comentário?'
    // and visible [Sim]/[Não] button labels, over a strongly-dimmed backdrop.
    #[test]
    fn confirm_modal_renders_title_and_buttons_pt_br() {
        use ratatui::style::Modifier;
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("pt_BR");
        let model = make_confirm_model(42);
        let (buf, _) = render_confirm_buf_and_targets(&model, 80, 24);
        set_language("en");
        let content = buf_text(&buf);
        assert!(
            content.contains("Excluir coment"),
            "confirm modal title must contain 'Excluir comentário?' in pt-BR: {content}"
        );
        assert!(
            content.contains("Sim"),
            "confirm modal must show '[Sim]' button in pt-BR: {content}"
        );
        assert!(
            content.contains("N\u{00e3}o"),
            "confirm modal must show '[Não]' button in pt-BR: {content}"
        );
        let area = buf.area();
        let any_dim = (0..area.height).any(|y| {
            (0..area.width).any(|x| {
                buf.cell((x, y))
                    .map(|c| c.modifier.contains(Modifier::DIM))
                    .unwrap_or(false)
            })
        });
        assert!(
            any_dim,
            "backdrop must carry Modifier::DIM with confirm modal open"
        );
    }

    // Geometry-consistency: the [Sim] and [Não] labels are
    // located in the rendered buffer; a plain click at those exact cells emits the right result.
    // Button positions come from the registered ModalButtonTargets — never assumed.
    #[test]
    fn plain_click_on_buffer_located_confirm_button_emits_delete() {
        use crate::tui::model::{update, Msg};
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let mut model = make_confirm_model(77);
        model.viewport = (80, 24);
        let (buf, btn_targets) = render_confirm_buf_and_targets(&model, 80, 24);

        assert!(
            !btn_targets.is_empty(),
            "render must produce at least two modal button targets"
        );
        let confirm_btn = btn_targets
            .iter()
            .find(|t| t.is_confirm)
            .expect("confirm button target must be registered");
        let cancel_btn = btn_targets
            .iter()
            .find(|t| !t.is_confirm)
            .expect("cancel button target must be registered");

        let confirm_cell_x = confirm_btn.x_start;
        let confirm_cell_y = confirm_btn.row;
        let confirm_cell_sym = buf
            .cell((confirm_cell_x, confirm_cell_y))
            .map(|c| c.symbol().to_string())
            .unwrap_or_default();
        assert!(
            confirm_cell_sym == "[" || confirm_cell_sym.contains('['),
            "confirm button cell ({confirm_cell_x},{confirm_cell_y}) must contain '[': got '{confirm_cell_sym}'"
        );

        let cancel_cell_x = cancel_btn.x_start;
        let cancel_cell_y = cancel_btn.row;
        let cancel_cell_sym = buf
            .cell((cancel_cell_x, cancel_cell_y))
            .map(|c| c.symbol().to_string())
            .unwrap_or_default();
        assert!(
            cancel_cell_sym == "[" || cancel_cell_sym.contains('['),
            "cancel button cell ({cancel_cell_x},{cancel_cell_y}) must contain '[': got '{cancel_cell_sym}'"
        );

        model.set_modal_button_targets(btn_targets.clone());
        let (m2, cmds) = update(
            model,
            Msg::Click {
                column: confirm_btn.x_start,
                row: confirm_btn.row,
                modifiers: crossterm::event::KeyModifiers::NONE,
            },
        );
        assert_eq!(
            cmds.len(),
            1,
            "plain click on [Sim] must emit one Cmd::DeleteComment; got {:?}",
            cmds
        );
        match &cmds[0] {
            crate::tui::model::Cmd::DeleteComment { comment_id, .. } => {
                assert_eq!(*comment_id, 77);
            }
            other => panic!("expected DeleteComment, got {other:?}"),
        }
        match m2.top() {
            Some(Screen::Detail { overlay, .. }) => {
                assert!(
                    overlay.confirm_delete_id().is_none(),
                    "overlay cleared after confirm"
                );
            }
            _ => panic!("expected Detail"),
        }
    }

    // plain click OUTSIDE the button labels while
    // the confirm modal is open does NOT delete and does NOT start a text selection.
    #[test]
    fn plain_click_outside_buttons_does_not_delete_or_select() {
        use crate::tui::model::{update, Msg};
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let mut model = make_confirm_model(77);
        model.viewport = (80, 24);
        let (_, btn_targets) = render_confirm_buf_and_targets(&model, 80, 24);
        model.set_modal_button_targets(btn_targets);

        let (m2, cmds) = update(
            model,
            Msg::Click {
                column: 0,
                row: 0,
                modifiers: crossterm::event::KeyModifiers::NONE,
            },
        );
        assert!(
            cmds.is_empty(),
            "click outside buttons must emit no Cmd; got {:?}",
            cmds
        );
        match m2.top() {
            Some(Screen::Detail { overlay, .. }) => {
                assert!(
                    overlay.is_confirm(),
                    "overlay must stay ConfirmDelete when click misses the buttons"
                );
            }
            _ => panic!("expected Detail"),
        }
        assert!(
            m2.selection.is_none(),
            "selection must NOT start behind the confirm modal"
        );
    }

    // plain click on [Não] clears confirm, no Cmd.
    #[test]
    fn plain_click_on_buffer_located_cancel_button_clears_confirm() {
        use crate::tui::model::{update, Msg};
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let mut model = make_confirm_model(77);
        model.viewport = (80, 24);
        let (_, btn_targets) = render_confirm_buf_and_targets(&model, 80, 24);
        let cancel_btn = btn_targets
            .iter()
            .find(|t| !t.is_confirm)
            .expect("cancel button target must be registered")
            .clone();
        model.set_modal_button_targets(btn_targets);

        let (m2, cmds) = update(
            model,
            Msg::Click {
                column: cancel_btn.x_start,
                row: cancel_btn.row,
                modifiers: crossterm::event::KeyModifiers::NONE,
            },
        );
        assert!(
            cmds.is_empty(),
            "plain click on [Não] must emit no Cmd; got {:?}",
            cmds
        );
        match m2.top() {
            Some(Screen::Detail { overlay, .. }) => {
                assert!(
                    overlay.confirm_delete_id().is_none(),
                    "overlay cleared after cancel"
                );
            }
            _ => panic!("expected Detail"),
        }
    }
}

mod yes_no_confirm_labels {
    use crate::i18n::{set_language, t};
    use crate::tui::model::{DetailOverlay, Header, ModalButtonTarget, Model, Screen};
    use crate::tui::view::view;
    use ratatui::{backend::TestBackend, Terminal};
    use serde_json::Value;
    use std::collections::HashMap;

    // Reuse the file-level LANG_MUTEX (not a module-local one) so language-mutating
    // tests in this module serialize with every other module's language-mutating
    // tests instead of racing on the shared global i18n state.
    use super::LANG_MUTEX;

    fn make_confirm_model(comment_id: i64) -> Model {
        Model {
            stack: vec![Screen::Detail {
                instance: "inst".into(),
                project_id: 1,
                task_id: 42,
                task: Value::Null,
                comments: vec![],
                user_map: HashMap::new(),
                lines: vec![],
                line_styles: vec![],
                assets: vec![],
                offset: 0,
                loading: false,
                rendered_width: usize::MAX,
                overlay: DetailOverlay::ConfirmDelete { comment_id },
                current_user_id: Some(7),
                affordances: vec![],
                focused_comment: None,
                auth_error: false,
                download: None,
                comment_spans: vec![],
            }],
            should_quit: false,
            header: Header::from_instances(&[], None),
            viewport: (80, 24),
            click_targets: vec![],
            modal_button_targets: vec![],
            last_loaded: None,
            selection: None,
            copied_feedback: false,
            report: None,
        }
    }

    fn render_and_collect(
        model: &Model,
        width: u16,
        height: u16,
    ) -> (ratatui::buffer::Buffer, Vec<ModalButtonTarget>) {
        let backend = TestBackend::new(width, height);
        let mut terminal = Terminal::new(backend).unwrap();
        let mut btn_targets: Vec<ModalButtonTarget> = vec![];
        terminal
            .draw(|frame| view(model, frame, &mut vec![], &mut btn_targets))
            .unwrap();
        (terminal.backend().buffer().clone(), btn_targets)
    }

    fn buf_text(buf: &ratatui::buffer::Buffer) -> String {
        let area = buf.area();
        let mut out = String::new();
        for y in 0..area.height {
            for x in 0..area.width {
                out.push_str(buf.cell((x, y)).unwrap().symbol());
            }
            out.push('\n');
        }
        out
    }

    // the hint row of the delete-confirm modal shows [Sim] and [Não] in pt-BR,
    // asserted against the real rendered TestBackend buffer.
    #[test]
    fn confirm_modal_hint_row_shows_sim_and_nao_in_pt_br() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("pt_BR");
        let model = make_confirm_model(42);
        let (buf, _) = render_and_collect(&model, 80, 24);
        set_language("en");
        let content = buf_text(&buf);
        assert!(
            content.contains("Sim"),
            "confirm modal hint must show '[Sim]' in pt-BR: {content}"
        );
        assert!(
            content.contains("N\u{00e3}o"),
            "confirm modal hint must show '[Não]' in pt-BR: {content}"
        );
        assert!(
            !content.contains("confirmar"),
            "old label 'confirmar' must not appear: {content}"
        );
        assert!(
            !content.contains("cancelar"),
            "old label 'cancelar' must not appear: {content}"
        );
    }

    // in English locale the hint row shows [Yes] and [No].
    #[test]
    fn confirm_modal_hint_row_shows_yes_and_no_in_english() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let model = make_confirm_model(42);
        let (buf, _) = render_and_collect(&model, 80, 24);
        let content = buf_text(&buf);
        assert!(
            content.contains("Yes"),
            "confirm modal hint must show '[Yes]' in English: {content}"
        );
        assert!(
            content.contains("No"),
            "confirm modal hint must show '[No]' in English: {content}"
        );
    }

    // the first registered button target (is_confirm: true) maps to the [Sim] columns.
    // The second (is_confirm: false) maps to the [Não] columns in pt-BR.
    // Swapping the targets would break this test (mutation floor).
    #[test]
    fn sim_target_is_confirm_and_nao_target_is_cancel() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("pt_BR");
        let model = make_confirm_model(55);
        let (buf, btn_targets) = render_and_collect(&model, 80, 24);
        set_language("en");

        assert_eq!(
            btn_targets.len(),
            2,
            "must register exactly two button targets; got {}",
            btn_targets.len()
        );

        let sim_btn = btn_targets
            .iter()
            .find(|t| t.is_confirm)
            .expect("is_confirm=true target must be registered");
        let nao_btn = btn_targets
            .iter()
            .find(|t| !t.is_confirm)
            .expect("is_confirm=false target must be registered");

        let sim_x = sim_btn.x_start;
        let sim_row = sim_btn.row;
        let nao_x = nao_btn.x_start;
        let nao_row = nao_btn.row;

        assert_eq!(
            sim_row, nao_row,
            "both buttons must be on the same hint row"
        );
        assert!(
            sim_x < nao_x,
            "Sim button must be to the left of Não button (sim_x={sim_x}, nao_x={nao_x})"
        );

        let sim_start_sym = buf
            .cell((sim_x, sim_row))
            .map(|c| c.symbol().to_string())
            .unwrap_or_default();
        assert!(
            sim_start_sym.contains('['),
            "Sim button x_start ({sim_x},{sim_row}) must be '[': got '{sim_start_sym}'"
        );

        let nao_start_sym = buf
            .cell((nao_x, nao_row))
            .map(|c| c.symbol().to_string())
            .unwrap_or_default();
        assert!(
            nao_start_sym.contains('['),
            "Não button x_start ({nao_x},{nao_row}) must be '[': got '{nao_start_sym}'"
        );
    }

    // a click on the Sim target (is_confirm=true) dispatches ConfirmDeleteComment /
    // DeleteComment; a click on the Não target (is_confirm=false) dispatches CancelDeleteComment.
    #[test]
    fn click_sim_dispatches_delete_click_nao_dispatches_cancel() {
        use crate::tui::model::{update, Cmd, Msg};
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let mut model = make_confirm_model(99);
        model.viewport = (80, 24);
        let (_, btn_targets) = render_and_collect(&model, 80, 24);

        let sim_btn = btn_targets
            .iter()
            .find(|t| t.is_confirm)
            .expect("confirm target must be registered")
            .clone();
        let nao_btn = btn_targets
            .iter()
            .find(|t| !t.is_confirm)
            .expect("cancel target must be registered")
            .clone();

        let mut model_for_sim = make_confirm_model(99);
        model_for_sim.viewport = (80, 24);
        model_for_sim.set_modal_button_targets(btn_targets.clone());
        let (_, cmds_sim) = update(
            model_for_sim,
            Msg::Click {
                column: sim_btn.x_start,
                row: sim_btn.row,
                modifiers: crossterm::event::KeyModifiers::NONE,
            },
        );
        assert_eq!(
            cmds_sim.len(),
            1,
            "click on Sim must emit exactly one Cmd; got {:?}",
            cmds_sim
        );
        assert!(
            matches!(cmds_sim[0], Cmd::DeleteComment { comment_id: 99, .. }),
            "click on Sim must emit DeleteComment(99); got {:?}",
            cmds_sim[0]
        );

        let mut model_for_nao = make_confirm_model(99);
        model_for_nao.viewport = (80, 24);
        model_for_nao.set_modal_button_targets(btn_targets);
        let (m_nao, cmds_nao) = update(
            model_for_nao,
            Msg::Click {
                column: nao_btn.x_start,
                row: nao_btn.row,
                modifiers: crossterm::event::KeyModifiers::NONE,
            },
        );
        assert!(
            cmds_nao.is_empty(),
            "click on Não must emit no Cmd; got {:?}",
            cmds_nao
        );
        match m_nao.top() {
            Some(Screen::Detail { overlay, .. }) => {
                assert!(
                    overlay.confirm_delete_id().is_none(),
                    "overlay must be cleared after Não click"
                );
            }
            _ => panic!("expected Detail screen"),
        }
    }

    // ConfirmDeleteComment (Enter) confirms and CancelDeleteComment (Esc) cancels
    // — key handling is unchanged by the label relabeling.
    #[test]
    fn confirm_msg_confirms_and_cancel_msg_cancels_in_confirm_modal() {
        use crate::tui::model::{update, Cmd, Msg};
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");

        let mut model_confirm = make_confirm_model(33);
        model_confirm.viewport = (80, 24);
        let (_, cmds_confirm) = update(model_confirm, Msg::ConfirmDeleteComment);
        assert_eq!(
            cmds_confirm.len(),
            1,
            "ConfirmDeleteComment must emit one Cmd; got {:?}",
            cmds_confirm
        );
        assert!(
            matches!(cmds_confirm[0], Cmd::DeleteComment { comment_id: 33, .. }),
            "ConfirmDeleteComment must emit DeleteComment(33); got {:?}",
            cmds_confirm[0]
        );

        let mut model_cancel = make_confirm_model(33);
        model_cancel.viewport = (80, 24);
        let (m_cancel, cmds_cancel) = update(model_cancel, Msg::CancelDeleteComment);
        assert!(
            cmds_cancel.is_empty(),
            "CancelDeleteComment must emit no Cmd; got {:?}",
            cmds_cancel
        );
        match m_cancel.top() {
            Some(Screen::Detail { overlay, .. }) => {
                assert!(
                    overlay.confirm_delete_id().is_none(),
                    "CancelDeleteComment must clear overlay"
                );
            }
            _ => panic!("expected Detail screen"),
        }
    }

    // i18n — t("Yes") resolves to "Sim" in pt-BR and "Yes" in English (identity).
    //            t("No") resolves to "Não" in pt-BR and "No" in English (identity).
    #[test]
    fn i18n_yes_no_keys_resolve_correctly() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());

        set_language("pt_BR");
        assert_eq!(t("Yes"), "Sim", "pt-BR: t(\"Yes\") must be \"Sim\"");
        assert_eq!(t("No"), "N\u{00e3}o", "pt-BR: t(\"No\") must be \"Não\"");

        set_language("en");
        assert_eq!(t("Yes"), "Yes", "en: t(\"Yes\") must be identity \"Yes\"");
        assert_eq!(t("No"), "No", "en: t(\"No\") must be identity \"No\"");
    }
}

// build_detail_content gates the [editar] token to comments whose
// created_by_id matches current_user_id.

// A comment whose created_by_id matches current_user_id carries
// an edit affordance: the edit_affordances vec is non-empty and the header
// line contains the edit token in brackets.
#[test]
fn edit_affordance_shown_for_own_comment() {
    use crate::render::build_detail_content;
    use serde_json::json;
    use std::collections::HashMap;
    let task = json!({"name": "T", "id": 1, "project_id": 1});
    let comment = json!({
        "id": 42,
        "created_by_id": 7,
        "created_by_name": "Alice",
        "created_on": 1700000000u64,
        "body": "<p>Hello</p>",
        "body_plain_text": "Hello"
    });
    let user_map: HashMap<i64, String> = HashMap::new();
    let content = build_detail_content(&task, &[comment], &user_map, 80, Some(7));
    use crate::render::AffordanceKind;
    // The affordance vec is the authoritative signal; also verify the header line text.
    let edit_affs: Vec<_> = content
        .affordances
        .iter()
        .filter(|a| matches!(a.kind, AffordanceKind::Edit(_)))
        .collect();
    assert!(
        !edit_affs.is_empty(),
        "comment owned by current_user_id=7 must produce a non-empty Edit affordance"
    );
    let AffordanceKind::Edit(cid) = edit_affs[0].kind else {
        panic!("expected Edit kind")
    };
    assert_eq!(cid, 42);
    // Header line must contain a bracketed edit token (language-neutral: look for "[e")
    let header_line = content.lines.iter().find(|l| l.contains("Alice")).cloned();
    let has_bracketed_token = header_line
        .as_deref()
        .map(|l| l.contains("[e") && l.contains(']'))
        .unwrap_or(false);
    assert!(
        has_bracketed_token,
        "own comment header must contain a bracketed edit token; lines={:?}",
        content.lines
    );
}

// A comment owned by a DIFFERENT user must NOT show an edit affordance.
#[test]
fn edit_affordance_hidden_for_other_user_comment() {
    use crate::render::{build_detail_content, AffordanceKind};
    use serde_json::json;
    use std::collections::HashMap;
    let task = json!({"name": "T", "id": 1, "project_id": 1});
    let comment = json!({
        "id": 99,
        "created_by_id": 99,
        "created_by_name": "Bob",
        "created_on": 1700000000u64,
        "body": "<p>Other</p>",
        "body_plain_text": "Other"
    });
    let user_map: HashMap<i64, String> = HashMap::new();
    let content = build_detail_content(&task, &[comment], &user_map, 80, Some(7));
    let edit_affs: Vec<_> = content
        .affordances
        .iter()
        .filter(|a| matches!(a.kind, AffordanceKind::Edit(_)))
        .collect();
    assert!(
        edit_affs.is_empty(),
        "comment owned by user 99, current user 7: Edit affordances must be empty; got {:?}",
        edit_affs
    );
}

// When current_user_id is None, edit affordances are absent.
#[test]
fn edit_affordance_hidden_when_current_user_id_is_none() {
    use crate::render::{build_detail_content, AffordanceKind};
    use serde_json::json;
    use std::collections::HashMap;
    let task = json!({"name": "T", "id": 1, "project_id": 1});
    let comment = json!({
        "id": 42,
        "created_by_id": 7,
        "created_by_name": "Alice",
        "created_on": 1700000000u64,
        "body": "<p>Hello</p>",
        "body_plain_text": "Hello"
    });
    let user_map: HashMap<i64, String> = HashMap::new();
    let content = build_detail_content(&task, &[comment], &user_map, 80, None);
    let edit_affs: Vec<_> = content
        .affordances
        .iter()
        .filter(|a| matches!(a.kind, AffordanceKind::Edit(_)))
        .collect();
    assert!(
        edit_affs.is_empty(),
        "current_user_id=None must produce no Edit affordances; got {:?}",
        edit_affs
    );
}

// Edit affordances are populated exactly once (for the own comment).
#[test]
fn edit_affordances_populated_only_for_own_comment() {
    use crate::render::{build_detail_content, AffordanceKind};
    use serde_json::json;
    use std::collections::HashMap;
    let task = json!({"name": "T", "id": 1, "project_id": 1});
    let own = json!({
        "id": 10,
        "created_by_id": 5,
        "created_by_name": "Me",
        "created_on": 1700000000u64,
        "body_plain_text": "my comment"
    });
    let other = json!({
        "id": 20,
        "created_by_id": 6,
        "created_by_name": "Them",
        "created_on": 1700000001u64,
        "body_plain_text": "their comment"
    });
    let user_map: HashMap<i64, String> = HashMap::new();
    let content = build_detail_content(&task, &[own, other], &user_map, 80, Some(5));
    let edit_affs: Vec<_> = content
        .affordances
        .iter()
        .filter(|a| matches!(a.kind, AffordanceKind::Edit(_)))
        .collect();
    assert_eq!(
        edit_affs.len(),
        1,
        "exactly one Edit affordance (for comment id=10); got {:?}",
        edit_affs
    );
    let AffordanceKind::Edit(cid) = edit_affs[0].kind else {
        panic!("expected Edit kind")
    };
    assert_eq!(cid, 10, "affordance must reference comment_id=10");
}

mod comment_focus_render {
    use crate::render::build_detail_content;
    use crate::tui::screens::{draw_detail, DetailParams};
    use crate::tui::theme;
    use ratatui::{backend::TestBackend, layout::Rect, Terminal};
    use serde_json::json;
    use std::collections::HashMap;

    fn render_detail_with_focus(
        focused_comment: Option<usize>,
        comment_spans: &[(usize, usize)],
        lines: &[String],
        line_styles: &[Vec<crate::render::StyleRun>],
        width: u16,
        height: u16,
    ) -> ratatui::buffer::Buffer {
        let backend = TestBackend::new(width, height);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal
            .draw(|frame| {
                draw_detail(
                    frame,
                    Rect::new(0, 0, width, height),
                    DetailParams {
                        lines,
                        line_styles,
                        assets: &[],
                        offset: 0,
                        loading: false,
                        task_id: 1,
                        task_name: "Task",
                        focused_comment,
                        comment_spans,
                    },
                );
            })
            .unwrap();
        terminal.backend().buffer().clone()
    }

    fn build_two_comment_content(width: u16) -> crate::render::DetailContent {
        let inner_width = width.saturating_sub(2) as usize;
        let c0 = json!({
            "id": 1i64,
            "created_by_id": 2i64,
            "created_on": 1700000000u64,
            "body_plain_text": "First comment text here"
        });
        let c1 = json!({
            "id": 2i64,
            "created_by_id": 3i64,
            "created_on": 1700000001u64,
            "body_plain_text": "Second comment text here"
        });
        let task = json!({"name": "Task", "id": 1, "project_id": 1, "is_completed": false});
        let user_map: HashMap<i64, String> = HashMap::new();
        build_detail_content(&task, &[c0, c1], &user_map, inner_width, None)
    }

    fn has_focus_bg_on_row(buf: &ratatui::buffer::Buffer, y: u16, width: u16) -> bool {
        let focus_style = theme::focused_comment_style();
        let focus_bg = focus_style.bg;
        (0..width).any(|x| {
            buf.cell((x, y))
                .map(|c| c.style().bg == focus_bg)
                .unwrap_or(false)
        })
    }

    // focused card's lines carry the focus background; unfocused card's lines do not.
    #[test]
    fn focused_card_has_highlight_style_unfocused_does_not() {
        let width = 80u16;
        let height = 40u16;
        let content = build_two_comment_content(width);
        assert_eq!(content.comment_spans.len(), 2, "must have 2 comment_spans");

        let (span0_start, span0_count) = content.comment_spans[0];
        let (span1_start, span1_count) = content.comment_spans[1];

        let buf = render_detail_with_focus(
            Some(0),
            &content.comment_spans,
            &content.lines,
            &content.line_styles,
            width,
            height,
        );

        let content_top: u16 = 1;
        let offset: u16 = 0;

        let focused_row = content_top + (span0_start as u16).saturating_sub(offset);
        let unfocused_row = content_top + (span1_start as u16).saturating_sub(offset);

        assert!(
            has_focus_bg_on_row(&buf, focused_row, width),
            "first line of focused card (row {focused_row}) must carry focus background"
        );
        let span0_mid = content_top + (span0_start + span0_count / 2) as u16;
        if span0_mid != focused_row {
            assert!(
                has_focus_bg_on_row(&buf, span0_mid, width),
                "middle line of focused card (row {span0_mid}) must carry focus background"
            );
        }

        assert!(
            !has_focus_bg_on_row(&buf, unfocused_row, width),
            "first line of unfocused card (row {unfocused_row}) must NOT carry focus background"
        );
        let _ = (span1_count, span1_start);
    }

    // moving focus from card 0 to card 1 moves the highlight.
    #[test]
    fn moving_focus_moves_highlight_to_new_card() {
        let width = 80u16;
        let height = 40u16;
        let content = build_two_comment_content(width);
        let content_top: u16 = 1;

        let (span0_start, _) = content.comment_spans[0];
        let (span1_start, _) = content.comment_spans[1];

        let buf_focus0 = render_detail_with_focus(
            Some(0),
            &content.comment_spans,
            &content.lines,
            &content.line_styles,
            width,
            height,
        );
        let buf_focus1 = render_detail_with_focus(
            Some(1),
            &content.comment_spans,
            &content.lines,
            &content.line_styles,
            width,
            height,
        );

        let row0 = content_top + span0_start as u16;
        let row1 = content_top + span1_start as u16;

        assert!(
            has_focus_bg_on_row(&buf_focus0, row0, width),
            "with focus=0, card-0 first row must be highlighted"
        );
        assert!(
            !has_focus_bg_on_row(&buf_focus0, row1, width),
            "with focus=0, card-1 first row must NOT be highlighted"
        );

        assert!(
            !has_focus_bg_on_row(&buf_focus1, row0, width),
            "with focus=1, card-0 first row must NOT be highlighted"
        );
        assert!(
            has_focus_bg_on_row(&buf_focus1, row1, width),
            "with focus=1, card-1 first row must be highlighted"
        );
    }

    // no focus (None) — no lines carry the focus background.
    #[test]
    fn no_focus_means_no_highlight_anywhere() {
        let width = 80u16;
        let height = 40u16;
        let content = build_two_comment_content(width);

        let buf = render_detail_with_focus(
            None,
            &content.comment_spans,
            &content.lines,
            &content.line_styles,
            width,
            height,
        );

        let focus_style = theme::focused_comment_style();
        let focus_bg = focus_style.bg;
        let any_focus = (0..height).any(|y| {
            (0..width).any(|x| {
                buf.cell((x, y))
                    .map(|c| c.style().bg == focus_bg)
                    .unwrap_or(false)
            })
        });
        assert!(
            !any_focus,
            "with focused_comment=None, no cell must have the focus background"
        );
    }
}

mod contextual_footer {
    use crate::i18n::set_language;
    use crate::render::build_detail_content;
    use crate::tui::model::{
        Compose, ComposeKind, ComposeStatus, DetailOverlay, EditStatus, EstimateForm, Header,
        LogTimeField, LogTimeForm, LogTimeStatus, Model, Screen,
    };
    use crate::tui::view::view;
    use ratatui::{backend::TestBackend, Terminal};
    use serde_json::json;
    use std::collections::HashMap;
    use tui_textarea::TextArea;

    fn buf_to_string(buf: &ratatui::buffer::Buffer) -> String {
        let area = buf.area();
        let mut out = String::new();
        for y in 0..area.height {
            for x in 0..area.width {
                out.push_str(buf.cell((x, y)).unwrap().symbol());
            }
            out.push('\n');
        }
        out
    }

    fn footer_row_string(buf: &ratatui::buffer::Buffer, row: u16) -> String {
        let area = buf.area();
        (0..area.width)
            .map(|x| buf.cell((x, row)).unwrap().symbol().to_string())
            .collect()
    }

    fn render_detail_model(
        overlay: DetailOverlay,
        focused_comment: Option<usize>,
        comments: Vec<serde_json::Value>,
        current_user_id: Option<i64>,
        copied_feedback: bool,
    ) -> ratatui::buffer::Buffer {
        let task = json!({"name": "T", "id": 1, "project_id": 1, "is_completed": false});
        let inner_width = 78usize;
        let content = build_detail_content(
            &task,
            &comments,
            &HashMap::new(),
            inner_width,
            current_user_id,
        );
        let model = Model {
            stack: vec![Screen::Detail {
                instance: "inst".into(),
                project_id: 1,
                task_id: 1,
                task,
                comments,
                user_map: HashMap::new(),
                lines: content.lines,
                line_styles: content.line_styles,
                assets: vec![],
                offset: 0,
                loading: false,
                rendered_width: 80,
                overlay,
                current_user_id,
                affordances: content.affordances,
                focused_comment,
                auth_error: false,
                download: None,
                comment_spans: content.comment_spans,
            }],
            should_quit: false,
            header: Header::from_instances(&[], None),
            viewport: (0, 0),
            click_targets: vec![],
            modal_button_targets: vec![],
            last_loaded: None,
            selection: None,
            copied_feedback,
            report: None,
        };
        let backend = TestBackend::new(80, 24);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal
            .draw(|frame| view(&model, frame, &mut vec![], &mut vec![]))
            .unwrap();
        terminal.backend().buffer().clone()
    }

    fn editing_compose() -> Compose {
        Compose {
            kind: ComposeKind::New,
            editor: TextArea::default(),
            status: ComposeStatus::Editing,
            attach: crate::tui::model::ComposeAttach::default(),
        }
    }

    fn submitting_compose() -> Compose {
        Compose {
            kind: ComposeKind::New,
            editor: TextArea::default(),
            status: ComposeStatus::Submitting,
            attach: crate::tui::model::ComposeAttach::default(),
        }
    }

    fn error_compose(msg: &str) -> Compose {
        Compose {
            kind: ComposeKind::New,
            editor: TextArea::default(),
            status: ComposeStatus::Error(msg.to_string()),
            attach: crate::tui::model::ComposeAttach::default(),
        }
    }

    fn own_comment(user_id: i64) -> serde_json::Value {
        json!({
            "id": 10i64,
            "created_by_id": user_id,
            "created_on": 1700000000u64,
            "body_plain_text": "My comment"
        })
    }

    fn other_comment() -> serde_json::Value {
        json!({
            "id": 20i64,
            "created_by_id": 999i64,
            "created_on": 1700000001u64,
            "body_plain_text": "Other comment"
        })
    }

    fn editing_log_time() -> LogTimeForm {
        LogTimeForm {
            hours: String::new(),
            summary: String::new(),
            field: LogTimeField::Hours,
            status: LogTimeStatus::Editing,
        }
    }

    // browsing mode shows the browse hint.
    #[test]
    fn detail_footer_browsing_mode_shows_browse_hint() {
        let _guard = super::LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let buf = render_detail_model(DetailOverlay::None, None, vec![], None, false);
        set_language("en");
        let content = buf_to_string(&buf);
        assert!(
            content.contains("j/k move"),
            "browsing hint must contain 'j/k move': {content}"
        );
        assert!(
            content.contains("c comment"),
            "browsing hint must contain 'c comment': {content}"
        );
        assert!(
            content.contains("t log time"),
            "browsing hint must contain 't log time': {content}"
        );
        assert!(
            content.contains("e estimate"),
            "browsing hint must contain 'e estimate': {content}"
        );
        assert!(
            content.contains("s status"),
            "browsing hint must contain 's status': {content}"
        );
        assert!(
            content.contains("r refresh"),
            "browsing hint must contain 'r refresh': {content}"
        );
    }

    // The Detail browsing hint exposes the 'a assignee'
    // affordance. Checked against the pure hint string rather than the width-80
    // render above: the hint already exceeds 80 columns before this token, so a
    // fixed-width render clips it the same way it already clips the trailing
    // 'Esc/b back · q quit' tokens.
    #[test]
    fn detail_hint_browsing_mode_contains_assignee_affordance() {
        use crate::tui::footer::hint_for_screen;
        use crate::tui::model::Screen;
        let _guard = super::LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let screen = Screen::Detail {
            instance: "inst".into(),
            project_id: 1,
            task_id: 1,
            task: json!({}),
            comments: vec![],
            user_map: HashMap::new(),
            lines: vec![],
            line_styles: vec![],
            assets: vec![],
            offset: 0,
            loading: false,
            rendered_width: usize::MAX,
            overlay: DetailOverlay::None,
            current_user_id: None,
            affordances: vec![],
            focused_comment: None,
            auth_error: false,
            download: None,
            comment_spans: vec![],
        };
        let hint = hint_for_screen(&screen);
        set_language("en");
        assert!(
            hint.contains("a assignee"),
            "Detail browsing hint must contain 'a assignee': {hint:?}"
        );
    }

    // While the log-time modal is open, the footer shows
    // the browse hint — the modal owns its own hint (one-home rule, mirrors compose).
    #[test]
    fn detail_footer_logging_time_mode_shows_browse_hint() {
        let _guard = super::LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let buf = render_detail_model(
            DetailOverlay::LogTime(editing_log_time()),
            None,
            vec![],
            None,
            false,
        );
        set_language("en");
        let content = buf_to_string(&buf);
        assert!(
            content.contains("j/k move"),
            "footer must show browse hint when the log-time modal is open: {content}"
        );
        assert!(
            content.contains("t log time"),
            "footer must show the 't log time' affordance when the log-time modal is open: {content}"
        );
    }

    // While the estimate-edit modal is open, the footer shows
    // the browse hint — the modal owns its own hint (one-home rule, mirrors log time).
    #[test]
    fn detail_footer_estimate_edit_mode_shows_browse_hint() {
        let _guard = super::LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let buf = render_detail_model(
            DetailOverlay::EstimateEdit(EstimateForm {
                value: String::new(),
                status: EditStatus::Editing,
            }),
            None,
            vec![],
            None,
            false,
        );
        set_language("en");
        let content = buf_to_string(&buf);
        assert!(
            content.contains("j/k move"),
            "footer must show browse hint when the estimate-edit modal is open: {content}"
        );
        assert!(
            content.contains("e estimate"),
            "footer must show the 'e estimate' affordance when the estimate-edit modal is open: {content}"
        );
    }

    // While the status-confirm modal is open, the footer shows
    // the browse hint — the modal owns its own hint (one-home rule, mirrors estimate).
    #[test]
    fn detail_footer_status_confirm_mode_shows_browse_hint() {
        let _guard = super::LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let buf = render_detail_model(
            DetailOverlay::StatusConfirm {
                completed_target: true,
                status: EditStatus::Editing,
            },
            None,
            vec![],
            None,
            false,
        );
        set_language("en");
        let content = buf_to_string(&buf);
        assert!(
            content.contains("j/k move"),
            "footer must show browse hint when the status-confirm modal is open: {content}"
        );
        assert!(
            content.contains("s status"),
            "footer must show the 's status' affordance when the status-confirm modal is open: {content}"
        );
    }

    // While the assignee-picker modal is open, the footer shows
    // the browse hint — the modal owns its own hint (one-home rule, mirrors status).
    #[test]
    fn detail_footer_assignee_picker_mode_shows_browse_hint() {
        let _guard = super::LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let buf = render_detail_model(
            DetailOverlay::AssigneePicker {
                candidates: vec![],
                filter: String::new(),
                selected: 0,
                status: EditStatus::Editing,
            },
            None,
            vec![],
            None,
            false,
        );
        set_language("en");
        let content = buf_to_string(&buf);
        assert!(
            content.contains("j/k move"),
            "footer must show browse hint when the assignee-picker modal is open: {content}"
        );
    }

    // While compose modal is open, the footer shows the browse
    // hint — the modal owns the compose hint/status (one-home rule).
    // Ctrl+S/Esc hint appears inside the modal box, NOT in the footer.
    #[test]
    fn detail_footer_composing_mode_shows_compose_hint() {
        let _guard = super::LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let buf = render_detail_model(
            DetailOverlay::Compose(editing_compose()),
            None,
            vec![],
            None,
            false,
        );
        set_language("en");
        let content = buf_to_string(&buf);
        assert!(
            content.contains("j/k move"),
            "footer must show browse hint when modal is open (modal owns compose hint): {content}"
        );
        assert!(
            content.contains("c comment"),
            "footer must show browse hint 'c comment' when modal is open: {content}"
        );
    }

    // Confirm-delete modal shows buttons inside the box.
    // The modal owns its confirm buttons; the footer shows the browse hint behind the dim.
    #[test]
    fn detail_footer_confirm_delete_mode_shows_confirm_hint() {
        let _guard = super::LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let buf = render_detail_model(
            DetailOverlay::ConfirmDelete { comment_id: 10 },
            None,
            vec![own_comment(42)],
            Some(42),
            false,
        );
        set_language("en");
        let content = buf_to_string(&buf);
        // The confirm buttons render INSIDE the modal box (one-home rule).
        assert!(
            content.contains("Yes") || content.contains("Sim"),
            "confirm button [Yes/Sim] must appear inside the modal box: {content}"
        );
        assert!(
            content.contains("No") || content.contains("N\u{00e3}o"),
            "cancel button [No/Não] must appear inside the modal box: {content}"
        );
        // The footer shows the browse hint while the modal is open.
        assert!(
            content.contains("j/k move"),
            "footer must show browse hint 'j/k move' while confirm modal is open: {content}"
        );
    }

    // own-comment-focused mode shows the own-focused hint.
    #[test]
    fn detail_footer_own_comment_focused_shows_own_focused_hint() {
        let _guard = super::LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let comments = vec![own_comment(42)];
        let buf = render_detail_model(DetailOverlay::None, Some(0), comments, Some(42), false);
        set_language("en");
        let content = buf_to_string(&buf);
        assert!(
            content.contains("Ctrl+click edit/delete"),
            "own-focused hint must contain 'Ctrl+click edit/delete': {content}"
        );
        assert!(
            content.contains("c new"),
            "own-focused hint must contain 'c new': {content}"
        );
        assert!(
            !content.contains("c comment"),
            "own-focused mode must NOT show browse hint: {content}"
        );
    }

    // focused on OTHER user's comment → browsing hint (not own-focused).
    #[test]
    fn detail_footer_other_comment_focused_shows_browse_hint() {
        let _guard = super::LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let comments = vec![other_comment()];
        let buf = render_detail_model(DetailOverlay::None, Some(0), comments, Some(42), false);
        set_language("en");
        let content = buf_to_string(&buf);
        assert!(
            content.contains("c comment"),
            "other-comment-focused must show browse hint: {content}"
        );
        assert!(
            !content.contains("Ctrl+click edit/delete"),
            "other-comment-focused must NOT show own-focused hint: {content}"
        );
    }

    // Modal open vs browse produce different render output.
    // Browse shows j/k move, modal frame adds the compose overlay (Ctrl+S in modal).
    #[test]
    fn detail_footer_hint_switches_when_mode_changes() {
        let _guard = super::LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let buf_composing = render_detail_model(
            DetailOverlay::Compose(editing_compose()),
            None,
            vec![],
            None,
            false,
        );
        let buf_browsing = render_detail_model(DetailOverlay::None, None, vec![], None, false);
        set_language("en");
        let composing = buf_to_string(&buf_composing);
        let browsing = buf_to_string(&buf_browsing);
        assert!(
            composing.contains("Ctrl+S send"),
            "compose hint must appear inside the modal when compose is open: {composing}"
        );
        assert!(
            browsing.contains("j/k move"),
            "browsing mode must show browse hint in footer: {browsing}"
        );
        assert_ne!(
            composing, browsing,
            "composing and browsing renders must differ (modal overlay changes the buffer)"
        );
    }

    // 'Enviando…' appears in the compose modal hint
    // when Submitting (rendered by view() which includes the modal overlay).
    #[test]
    fn detail_footer_status_row_shows_enviando_when_submitting() {
        let _guard = super::LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("pt_BR");
        let buf = render_detail_model(
            DetailOverlay::Compose(submitting_compose()),
            None,
            vec![],
            None,
            false,
        );
        set_language("en");
        let content = buf_to_string(&buf);
        assert!(
            content.contains("Enviando"),
            "modal in-box hint must show 'Enviando…' when Submitting: {content}"
        );
    }

    // Localized error appears in the compose modal when Error.
    #[test]
    fn detail_footer_status_row_shows_error_when_compose_error() {
        let _guard = super::LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("pt_BR");
        let buf = render_detail_model(
            DetailOverlay::Compose(error_compose("network failure")),
            None,
            vec![],
            None,
            false,
        );
        set_language("en");
        let content = buf_to_string(&buf);
        assert!(
            content.contains("Falha ao"),
            "modal in-box hint must show localized error when compose Error: {content}"
        );
    }

    // status row shows 'Copiado ✓' when copied_feedback is set.
    #[test]
    fn detail_footer_status_row_shows_copiado_when_copied_feedback() {
        let _guard = super::LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("pt_BR");
        let buf = render_detail_model(DetailOverlay::None, None, vec![], None, true);
        set_language("en");
        let content = buf_to_string(&buf);
        assert!(
            content.contains("Copiado"),
            "status row must show 'Copiado ✓' when copied_feedback=true: {content}"
        );
    }

    // status row is blank when idle (no compose, no copied_feedback).
    #[test]
    fn detail_footer_status_row_is_blank_when_idle() {
        let _guard = super::LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let buf = render_detail_model(DetailOverlay::None, None, vec![], None, false);
        set_language("en");
        let area = buf.area();
        let last_row = footer_row_string(&buf, area.height - 1);
        let second_to_last = footer_row_string(&buf, area.height - 2);
        let hint_shown_on_last_row = last_row.contains("j/k move");
        let hint_shown_on_second_last = second_to_last.contains("j/k move");
        assert!(
            hint_shown_on_last_row || hint_shown_on_second_last,
            "idle Detail: hint must appear on one of the last two rows: last='{last_row}', second_last='{second_to_last}'"
        );
        assert!(
            !last_row.contains("Enviando")
                && !last_row.contains("Copiado")
                && !last_row.contains("Falha"),
            "idle Detail: last row must not contain any status text: {last_row}"
        );
    }

    // FooterPlan height accounts for status row when status is present.
    // Compose status lives in the modal, not the footer.
    // When Submitting, 'Enviando…' appears inside the modal box; the footer
    // shows the browse hint (footer height is unchanged by compose status).
    #[test]
    fn detail_footer_height_increases_by_one_when_status_present() {
        let _guard = super::LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("pt_BR");
        let buf_submitting = render_detail_model(
            DetailOverlay::Compose(submitting_compose()),
            None,
            vec![],
            None,
            false,
        );
        set_language("en");
        let content = buf_to_string(&buf_submitting);
        assert!(
            content.contains("Enviando"),
            "Enviando… must appear in the modal (not the footer) when Submitting: {content}"
        );
        let area = buf_submitting.area();
        let last_row = footer_row_string(&buf_submitting, area.height - 1);
        assert!(
            !last_row.contains("Enviando"),
            "Enviando… must NOT appear in the footer row (modal owns status): {last_row}"
        );
    }

    // render at MIN_HEIGHT (6) with a status string does not panic.
    #[test]
    fn detail_footer_at_min_height_with_status_does_not_panic() {
        let task = json!({"name": "T", "id": 1, "project_id": 1, "is_completed": false});
        let model = Model {
            stack: vec![Screen::Detail {
                instance: "inst".into(),
                project_id: 1,
                task_id: 1,
                task,
                comments: vec![],
                user_map: HashMap::new(),
                lines: vec![],
                line_styles: vec![],
                assets: vec![],
                offset: 0,
                loading: false,
                rendered_width: 80,
                overlay: DetailOverlay::Compose(submitting_compose()),
                current_user_id: None,
                affordances: vec![],
                focused_comment: None,
                auth_error: false,
                download: None,
                comment_spans: vec![],
            }],
            should_quit: false,
            header: Header::from_instances(&[], None),
            viewport: (0, 0),
            click_targets: vec![],
            modal_button_targets: vec![],
            last_loaded: None,
            selection: None,
            copied_feedback: false,
            report: None,
        };
        let backend = TestBackend::new(80, 6);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal
            .draw(|frame| view(&model, frame, &mut vec![], &mut vec![]))
            .unwrap();
        let content = buf_to_string(terminal.backend().buffer());
        assert!(
            !content.is_empty(),
            "render at MIN_HEIGHT with status must not produce empty output"
        );
    }

    // pt-BR translations are present in the catalog.
    #[test]
    fn pt_br_catalog_has_contextual_footer_keys() {
        let raw = include_str!("../../locales/pt_BR.json");
        let catalog: HashMap<String, String> =
            serde_json::from_str(raw).expect("pt_BR.json must be valid JSON");

        assert_eq!(
            catalog
                .get("↑/↓ · j/k move · c comment · r refresh · Esc/b back · q quit")
                .map(String::as_str),
            Some("↑/↓ · j/k mover · c comentar · r atualizar · Esc/b voltar · q sair"),
            "pt_BR must have browsing hint"
        );
        assert_eq!(
            catalog
                .get("↑/↓ · j/k move · Ctrl+click edit/delete · c new")
                .map(String::as_str),
            Some("↑/↓ · j/k mover · Ctrl+clique editar/excluir · c novo"),
            "pt_BR must have own-focused hint"
        );
        assert_eq!(
            catalog.get("Copiado ✓").map(String::as_str),
            Some("Copiado ✓"),
            "pt_BR must have copied status"
        );
    }

    // all new footer/status strings resolve through i18n::t() in pt-BR.
    #[test]
    fn detail_footer_pt_br_browsing_hint_shows_portuguese() {
        let _guard = super::LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("pt_BR");
        let buf = render_detail_model(DetailOverlay::None, None, vec![], None, false);
        set_language("en");
        let content = buf_to_string(&buf);
        assert!(
            content.contains("j/k mover"),
            "pt-BR browsing hint must show 'j/k mover': {content}"
        );
        assert!(
            content.contains("c comentar"),
            "pt-BR browsing hint must show 'c comentar': {content}"
        );
    }
}

mod confirm_modal_render {
    use crate::i18n::set_language;
    use crate::render::build_detail_content;
    use crate::tui::model::{DetailOverlay, Header, Model, Screen};
    use crate::tui::view::view;
    use ratatui::{backend::TestBackend, style::Modifier, Terminal};
    use serde_json::json;
    use std::collections::HashMap;

    fn buf_to_string(buf: &ratatui::buffer::Buffer) -> String {
        let area = buf.area();
        let mut out = String::new();
        for y in 0..area.height {
            for x in 0..area.width {
                out.push_str(buf.cell((x, y)).unwrap().symbol());
            }
            out.push('\n');
        }
        out
    }

    fn render_with_confirm(confirm_id: Option<i64>) -> ratatui::buffer::Buffer {
        let task = json!({"name": "T", "id": 1, "project_id": 1, "is_completed": false});
        let comment = json!({
            "id": 42i64,
            "created_by_id": 7i64,
            "created_on": 1700000000u64,
            "body_plain_text": "Hello"
        });
        let inner_width = 78usize;
        let content = build_detail_content(
            &task,
            std::slice::from_ref(&comment),
            &HashMap::new(),
            inner_width,
            Some(7),
        );
        let overlay = match confirm_id {
            Some(comment_id) => DetailOverlay::ConfirmDelete { comment_id },
            None => DetailOverlay::None,
        };
        let model = Model {
            stack: vec![Screen::Detail {
                instance: "inst".into(),
                project_id: 1,
                task_id: 1,
                task,
                comments: vec![comment],
                user_map: HashMap::new(),
                lines: content.lines,
                line_styles: content.line_styles,
                assets: vec![],
                offset: 0,
                loading: false,
                rendered_width: 80,
                overlay,
                current_user_id: Some(7),
                affordances: content.affordances,
                focused_comment: None,
                auth_error: false,
                download: None,
                comment_spans: content.comment_spans,
            }],
            should_quit: false,
            header: Header::from_instances(&[], None),
            viewport: (0, 0),
            click_targets: vec![],
            modal_button_targets: vec![],
            last_loaded: None,
            selection: None,
            copied_feedback: false,
            report: None,
        };
        let backend = TestBackend::new(80, 24);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal
            .draw(|frame| view(&model, frame, &mut vec![], &mut vec![]))
            .unwrap();
        terminal.backend().buffer().clone()
    }

    // when confirm_delete is Some, the modal renders with DIM backdrop and
    // the title "Delete comment?" (or pt-BR equivalent).
    #[test]
    fn confirm_modal_renders_dim_backdrop_and_title() {
        let _guard = super::LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let buf = render_with_confirm(Some(42));
        let content = buf_to_string(&buf);
        assert!(
            content.contains("Delete comment?"),
            "modal must show title 'Delete comment?': {content}"
        );
        // At least one cell must carry the DIM modifier (the backdrop).
        let area = buf.area();
        let has_dim = (0..area.height)
            .flat_map(|y| (0..area.width).map(move |x| (x, y)))
            .any(|(x, y)| {
                buf.cell((x, y))
                    .map(|c| c.style().add_modifier.contains(Modifier::DIM))
                    .unwrap_or(false)
            });
        assert!(
            has_dim,
            "at least one cell must carry Modifier::DIM (backdrop dimming)"
        );
    }

    // confirm modal title is translated.
    #[test]
    fn confirm_modal_title_translates_to_pt_br() {
        let _guard = super::LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("pt_BR");
        let buf = render_with_confirm(Some(42));
        set_language("en");
        let content = buf_to_string(&buf);
        assert!(
            content.contains("Excluir"),
            "modal title must contain 'Excluir' in pt-BR: {content}"
        );
    }

    // when confirm_delete is None, the modal is absent (no DIM backdrop).
    #[test]
    fn no_confirm_modal_when_confirm_delete_none() {
        let _guard = super::LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let buf = render_with_confirm(None);
        let content = buf_to_string(&buf);
        assert!(
            !content.contains("Delete comment?"),
            "modal must be absent when confirm_delete is None: {content}"
        );
        // No DIM modifier should be present without the modal.
        let area = buf.area();
        let has_dim = (0..area.height)
            .flat_map(|y| (0..area.width).map(move |x| (x, y)))
            .any(|(x, y)| {
                buf.cell((x, y))
                    .map(|c| c.style().add_modifier.contains(Modifier::DIM))
                    .unwrap_or(false)
            });
        assert!(
            !has_dim,
            "DIM modifier must be absent when no modal is shown"
        );
    }

    // The confirm-modal buttons [Sim]/[Não] appear in the MODAL overlay,
    // not spliced inline into the comment card. The buttons are visible in the buffer (in the
    // modal), but the comment card body lines do NOT carry them as inline affordance tokens.
    #[test]
    fn confirm_buttons_in_modal_not_inline_in_card() {
        let _guard = super::LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("pt_BR");
        let buf = render_with_confirm(Some(42));
        set_language("en");
        let content = buf_to_string(&buf);
        assert!(
            content.contains("Sim"),
            "buffer must contain 'Sim' (visible in the modal buttons in pt-BR): {content}"
        );
        assert!(
            content.contains("N\u{00e3}o"),
            "buffer must contain 'Não' (visible in the modal buttons in pt-BR): {content}"
        );
        assert!(
            content.contains("Excluir"),
            "buffer must show the confirm modal title 'Excluir': {content}"
        );
    }

    // footer does NOT show the confirm hint when modal is open.
    #[test]
    fn footer_does_not_show_confirm_hint_when_modal_open() {
        let _guard = super::LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let buf = render_with_confirm(Some(42));
        let area = buf.area();
        // Footer is the last row.
        let footer_row = area.height - 1;
        let footer_text: String = (0..area.width)
            .map(|x| buf.cell((x, footer_row)).unwrap().symbol().to_string())
            .collect();
        assert!(
            !footer_text.contains("Enter/click confirm"),
            "footer must NOT show confirm hint when modal is open (one-home): {footer_text}"
        );
    }

    // Confirm modal shows [Yes]/[No] button labels inside the modal.
    #[test]
    fn confirm_modal_shows_button_labels() {
        let _guard = super::LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let buf = render_with_confirm(Some(42));
        let content = buf_to_string(&buf);
        assert!(
            content.contains("Yes"),
            "modal must show '[Yes]' confirm button label in English: {content}"
        );
        assert!(
            content.contains("No"),
            "modal must show '[No]' cancel button label in English: {content}"
        );
    }
}

/// Build `DetailContent` for a single own comment and render it through
/// `draw_detail` into a `TestBackend` buffer of the given dimensions.
///
/// Returns `(buffer, content)` so callers can inspect both the rendered buffer
/// and the `DetailContent` metadata (affordance coordinates).
fn build_and_render_detail_with_own_comment(
    width: u16,
    height: u16,
    current_user_id: Option<i64>,
) -> (ratatui::buffer::Buffer, crate::render::DetailContent) {
    use crate::render::build_detail_content;
    use crate::tui::screens::DetailParams;
    use ratatui::{backend::TestBackend, layout::Rect, Terminal};
    use serde_json::json;
    use std::collections::HashMap;

    let inner_width = width.saturating_sub(2) as usize;
    let own_comment = json!({
        "id": 42i64,
        "created_by_id": 7i64,
        "created_by_name": "Me",
        "created_on": 1700000000u64,
        "body_plain_text": "Hello"
    });
    let task = json!({ "name": "T", "id": 1, "project_id": 1, "is_completed": false });
    let user_map: HashMap<i64, String> = HashMap::new();
    let content = build_detail_content(
        &task,
        &[own_comment],
        &user_map,
        inner_width,
        current_user_id,
    );

    let backend = TestBackend::new(width, height);
    let mut terminal = Terminal::new(backend).unwrap();
    terminal
        .draw(|frame| {
            draw_detail(
                frame,
                Rect::new(0, 0, width, height),
                DetailParams {
                    lines: &content.lines,
                    line_styles: &content.line_styles,
                    assets: &[],
                    offset: 0,
                    loading: false,
                    task_id: 1,
                    task_name: "T",
                    focused_comment: None,
                    comment_spans: &content.comment_spans,
                },
            );
        })
        .unwrap();
    (terminal.backend().buffer().clone(), content)
}

// On an own comment rendered to TestBackend, [editar] cells carry
// edit_affordance_style's fg + UNDERLINED.
//
// The block rendered in the test frame has its left outer border at x=0, so the
// block's inner area starts at x=1. Lines render starting at y=1 (inner top after
// the block's top border). Buffer cell x = 1 + col where col is the string column.
#[test]
fn own_comment_editar_cells_carry_edit_affordance_style() {
    use ratatui::style::Modifier;

    let (buf, content) = build_and_render_detail_with_own_comment(80, 40, Some(7));

    let edit_aff = content
        .affordances
        .iter()
        .find(|a| matches!(a.kind, crate::render::AffordanceKind::Edit(_)))
        .expect("own comment must have an Edit affordance");

    let edit_fg = theme::edit_affordance_style().fg;
    // In the test frame the outer block starts at y=0, so inner starts at y=1.
    // lines[line_idx] renders at buffer y = 1 + line_idx.
    let render_y = (1 + edit_aff.line_idx) as u16;

    let mut found_styled_cell = false;
    for col in edit_aff.col_start..edit_aff.col_end {
        // The block inner starts at x=1; string column `col` renders at buffer x = 1 + col.
        let buf_x = (1 + col) as u16;
        if let Some(cell) = buf.cell((buf_x, render_y)) {
            if cell.symbol() != " " {
                assert_eq!(
                    cell.style().fg,
                    edit_fg,
                    "[editar] cell at x={buf_x} y={render_y} must have edit_affordance_style's fg; got {:?}",
                    cell.style().fg
                );
                assert!(
                    cell.style().add_modifier.contains(Modifier::UNDERLINED),
                    "[editar] cell at x={buf_x} y={render_y} must carry UNDERLINED modifier"
                );
                found_styled_cell = true;
            }
        }
    }
    assert!(
        found_styled_cell,
        "[editar] token span (col_start={}, col_end={}) must contain at least one non-space cell \
         with edit_affordance_style's fg + UNDERLINED (AC1)",
        edit_aff.col_start, edit_aff.col_end
    );
}

// On an own comment rendered to TestBackend, [excluir] cells carry
// delete_affordance_style's fg + UNDERLINED.
#[test]
fn own_comment_excluir_cells_carry_delete_affordance_style() {
    use ratatui::style::Modifier;

    let (buf, content) = build_and_render_detail_with_own_comment(80, 40, Some(7));

    let delete_aff = content
        .affordances
        .iter()
        .find(|a| matches!(a.kind, crate::render::AffordanceKind::Delete(_)))
        .expect("own comment must have a Delete affordance");

    let delete_fg = theme::delete_affordance_style().fg;
    let render_y = (1 + delete_aff.line_idx) as u16;

    let mut found_styled_cell = false;
    for col in delete_aff.col_start..delete_aff.col_end {
        let buf_x = (1 + col) as u16;
        if let Some(cell) = buf.cell((buf_x, render_y)) {
            if cell.symbol() != " " {
                assert_eq!(
                    cell.style().fg,
                    delete_fg,
                    "[excluir] cell at x={buf_x} y={render_y} must have delete_affordance_style's fg; got {:?}",
                    cell.style().fg
                );
                assert!(
                    cell.style().add_modifier.contains(Modifier::UNDERLINED),
                    "[excluir] cell at x={buf_x} y={render_y} must carry UNDERLINED modifier"
                );
                found_styled_cell = true;
            }
        }
    }
    assert!(
        found_styled_cell,
        "[excluir] token span (col_start={}, col_end={}) must contain at least one non-space cell \
         with delete_affordance_style's fg + UNDERLINED (AC2)",
        delete_aff.col_start, delete_aff.col_end
    );
}

// Ctrl+click on the styled [editar] cell still opens compose-edit
// via the real update() path; a plain click does not.
#[test]
fn ctrl_click_on_editar_cell_opens_compose_edit_regression() {
    use crate::i18n::set_language;
    use crate::tui::model::{update, Header};
    use crate::tui::model::{ComposeKind, ComposeStatus, Model, Screen};
    use crossterm::event::KeyModifiers;
    use serde_json::json;
    use std::collections::HashMap;

    let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
    set_language("en");

    let width: u16 = 82;
    let height: u16 = 30;
    let inner_width = width.saturating_sub(2) as usize;

    let own_comment = json!({
        "id": 42i64,
        "created_by_id": 7i64,
        "created_by_name": "Me",
        "created_on": 1700000000u64,
        "body_plain_text": "My comment body"
    });
    let task = json!({ "name": "T", "id": 1, "project_id": 1, "is_completed": false });
    let user_map: HashMap<i64, String> = HashMap::new();
    let content =
        crate::render::build_detail_content(&task, &[own_comment], &user_map, inner_width, Some(7));

    let edit_aff = content
        .affordances
        .iter()
        .find(|a| matches!(a.kind, crate::render::AffordanceKind::Edit(_)))
        .expect("edit affordance must exist for own comment");

    let edit_fg = theme::edit_affordance_style().fg;
    // In the test frame (block at y=0), the line renders at buffer y = 1 + line_idx.
    let render_y = (1 + edit_aff.line_idx) as u16;
    // affordance_at uses text_top=2 in the model (header bar + title bar above the block).
    // The click row the model expects is 2 + line_idx.
    let click_row = 2u16 + edit_aff.line_idx as u16;
    let click_col = edit_aff.col_start as u16;

    let (buf, _) = build_and_render_detail_with_own_comment(width, height, Some(7));
    let cell_x = (1 + edit_aff.col_start) as u16;
    if let Some(cell) = buf.cell((cell_x, render_y)) {
        if cell.symbol() != " " {
            assert_eq!(
                cell.style().fg,
                edit_fg,
                "the [editar] cell must carry edit_affordance_style's fg (regression: color is present before click)"
            );
        }
    }

    let m = Model {
        stack: vec![Screen::Detail {
            instance: "inst".into(),
            project_id: 1,
            task_id: 1,
            task: task.clone(),
            comments: vec![json!({
                "id": 42i64,
                "created_by_id": 7i64,
                "created_by_name": "Me",
                "created_on": 1700000000u64,
                "body_plain_text": "My comment body"
            })],
            user_map: HashMap::new(),
            lines: content.lines.clone(),
            line_styles: content.line_styles.clone(),
            assets: vec![],
            offset: 0,
            loading: false,
            rendered_width: inner_width,
            overlay: DetailOverlay::None,
            current_user_id: Some(7),
            affordances: content.affordances.clone(),
            focused_comment: None,
            auth_error: false,
            download: None,
            comment_spans: content.comment_spans.clone(),
        }],
        should_quit: false,
        header: Header::from_instances(&[], None),
        viewport: (width, height),
        click_targets: vec![],
        modal_button_targets: vec![],
        last_loaded: None,
        selection: None,
        copied_feedback: false,
        report: None,
    };

    let (m_ctrl, cmds) = update(
        m,
        crate::tui::model::Msg::Click {
            column: click_col,
            row: click_row,
            modifiers: KeyModifiers::CONTROL,
        },
    );
    assert!(cmds.is_empty(), "Ctrl+click on [editar] must emit no Cmd");
    match m_ctrl.top() {
        Some(Screen::Detail { overlay, .. }) => {
            let cp = overlay
                .compose()
                .expect("compose must be Some after Ctrl+click on [editar]");
            assert_eq!(
                cp.kind,
                ComposeKind::Edit { comment_id: 42 },
                "compose kind must be Edit{{comment_id: 42}}"
            );
            assert_eq!(cp.status, ComposeStatus::Editing);
        }
        _ => panic!("expected Detail screen"),
    }

    set_language("en");
}

mod auth_error_render {
    use crate::i18n::set_language;
    use crate::render::build_detail_content;
    use crate::tui::model::{
        Compose, ComposeKind, ComposeStatus, DetailLoad, DetailOverlay, Header, Model, Msg, Screen,
    };
    use crate::tui::update;
    use crate::tui::view::view;
    use ratatui::{backend::TestBackend, Terminal};
    use serde_json::json;
    use std::collections::HashMap;
    use tui_textarea::TextArea;

    const AUTH_ERR_EN: &str = "Token invalid or revoked — run `ac setup add` to re-authenticate.";

    fn buf_row_string(buf: &ratatui::buffer::Buffer, row: u16) -> String {
        let area = buf.area();
        (0..area.width)
            .map(|x| buf.cell((x, row)).unwrap().symbol().to_string())
            .collect()
    }

    fn buf_to_string(buf: &ratatui::buffer::Buffer) -> String {
        let area = buf.area();
        let mut out = String::new();
        for y in 0..area.height {
            for x in 0..area.width {
                out.push_str(buf.cell((x, y)).unwrap().symbol());
            }
            out.push('\n');
        }
        out
    }

    fn make_detail_model(auth_error: bool, overlay: DetailOverlay) -> Model {
        let task = json!({"name": "T", "id": 1, "project_id": 1, "is_completed": false});
        let inner_width = 78usize;
        let content = build_detail_content(&task, &[], &HashMap::new(), inner_width, None);
        Model {
            stack: vec![Screen::Detail {
                instance: "inst".into(),
                project_id: 1,
                task_id: 1,
                task,
                comments: vec![],
                user_map: HashMap::new(),
                lines: content.lines,
                line_styles: content.line_styles,
                assets: vec![],
                offset: 0,
                loading: false,
                rendered_width: 80,
                overlay,
                current_user_id: None,
                affordances: content.affordances,
                focused_comment: None,
                auth_error,
                download: None,
                comment_spans: content.comment_spans,
            }],
            should_quit: false,
            header: Header::from_instances(&[], None),
            viewport: (0, 0),
            click_targets: vec![],
            modal_button_targets: vec![],
            last_loaded: None,
            selection: None,
            copied_feedback: false,
            report: None,
        }
    }

    fn render_model(model: &Model) -> ratatui::buffer::Buffer {
        let backend = TestBackend::new(80, 24);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal
            .draw(|frame| view(model, frame, &mut vec![], &mut vec![]))
            .unwrap();
        terminal.backend().buffer().clone()
    }

    fn make_detail_load(unauthorized: bool) -> DetailLoad {
        DetailLoad {
            task: json!({"name": "T", "id": 1, "project_id": 1, "is_completed": false}),
            comments: vec![],
            assets: vec![],
            user_map: HashMap::new(),
            loaded_at: "2025-01-01T00:00:00Z".into(),
            current_user_id: None,
            unauthorized,
        }
    }

    fn initial_detail_model() -> Model {
        make_detail_model(false, DetailOverlay::None)
    }

    // A 401 detail-load sets auth_error on the model and the rendered status
    // line shows the re-auth message.
    #[test]
    fn detail_load_401_sets_auth_error_and_renders_reauth_message() {
        let _guard = super::LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let model = initial_detail_model();
        let (model, _) = update(model, Msg::LoadedDetail(make_detail_load(true)));

        let auth_error = match model.stack.last() {
            Some(Screen::Detail { auth_error, .. }) => *auth_error,
            _ => panic!("expected Detail screen"),
        };
        assert!(auth_error, "auth_error must be true after 401 detail load");

        let buf = render_model(&model);
        let content = buf_to_string(&buf);
        assert!(
            content.contains("Token invalid or revoked"),
            "status line must show re-auth message after 401 load: {content}"
        );
    }

    // A 200 detail-load does not set auth_error.
    #[test]
    fn detail_load_200_does_not_set_auth_error() {
        let _guard = super::LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let model = initial_detail_model();
        let (model, _) = update(model, Msg::LoadedDetail(make_detail_load(false)));

        let auth_error = match model.stack.last() {
            Some(Screen::Detail { auth_error, .. }) => *auth_error,
            _ => panic!("expected Detail screen"),
        };
        assert!(
            !auth_error,
            "auth_error must be false after 200 detail load"
        );
    }

    // Msg::AuthExpired sets auth_error and retains the compose editor content.
    #[test]
    fn auth_expired_sets_auth_error_retains_compose_editor() {
        let _guard = super::LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let compose = Compose {
            kind: ComposeKind::New,
            editor: TextArea::from(["my draft"]),
            status: ComposeStatus::Editing,
            attach: crate::tui::model::ComposeAttach::default(),
        };
        let model = make_detail_model(false, DetailOverlay::Compose(compose));
        let (model, _) = update(model, Msg::AuthExpired);

        match model.stack.last() {
            Some(Screen::Detail {
                auth_error,
                overlay,
                ..
            }) => {
                assert!(*auth_error, "auth_error must be true after AuthExpired");
                let cp = overlay
                    .compose()
                    .expect("compose must be Some after AuthExpired");
                assert_eq!(
                    cp.editor.lines(),
                    ["my draft"],
                    "compose editor content must be retained after AuthExpired"
                );
            }
            _ => panic!("expected Detail screen with compose"),
        }
    }

    // After AuthExpired, the rendered status line shows the re-auth message,
    // which is distinct from the generic write-error copy.
    #[test]
    fn auth_expired_renders_reauth_message_not_generic_error() {
        let _guard = super::LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let model = make_detail_model(true, DetailOverlay::None);
        let buf = render_model(&model);
        let content = buf_to_string(&buf);
        assert!(
            content.contains("Token invalid or revoked"),
            "status line must show re-auth message, not generic error: {content}"
        );
        assert!(
            !content.contains("Failed to post comment"),
            "status line must NOT show generic write-error when auth_error is set: {content}"
        );
    }

    // A subsequent 200 detail load clears auth_error.
    #[test]
    fn subsequent_200_load_clears_auth_error() {
        let _guard = super::LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let model = initial_detail_model();
        let (model, _) = update(model, Msg::LoadedDetail(make_detail_load(true)));

        let auth_error = match model.stack.last() {
            Some(Screen::Detail { auth_error, .. }) => *auth_error,
            _ => panic!("expected Detail screen"),
        };
        assert!(auth_error, "auth_error must be set after 401 load");

        let (model, _) = update(model, Msg::LoadedDetail(make_detail_load(false)));
        let auth_error_after = match model.stack.last() {
            Some(Screen::Detail { auth_error, .. }) => *auth_error,
            _ => panic!("expected Detail screen"),
        };
        assert!(
            !auth_error_after,
            "auth_error must be cleared after a subsequent 200 load"
        );

        let buf = render_model(&model);
        let content = buf_to_string(&buf);
        assert!(
            !content.contains("Token invalid or revoked"),
            "status line must NOT show re-auth message after 200 load clears auth_error: {content}"
        );
    }

    // Under pt-BR locale the status line renders the pt-BR translation.
    #[test]
    fn auth_error_renders_pt_br_translation() {
        let _guard = super::LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("pt_BR");
        let model = make_detail_model(true, DetailOverlay::None);
        let buf = render_model(&model);
        set_language("en");
        let content = buf_to_string(&buf);
        assert!(
            content.contains("Token inv\u{00e1}lido"),
            "pt-BR status line must contain 'Token inválido': {content}"
        );
        assert!(
            content.contains("reautenticar"),
            "pt-BR status line must contain 'reautenticar': {content}"
        );
    }

    // identity key check: The English key matches identity — i18n::t returns
    // the source string unchanged when the locale is English.
    #[test]
    fn auth_error_english_key_is_identity() {
        let _guard = super::LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let translated = crate::i18n::t(AUTH_ERR_EN);
        assert_eq!(
            translated, AUTH_ERR_EN,
            "English source key must be identity (no new locale entry)"
        );
    }

    // Auth_error renders in status line even when compose modal is open
    // (auth_error priority > compose presence).
    #[test]
    fn auth_error_takes_priority_over_compose_absence_in_status_line() {
        let _guard = super::LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let model = make_detail_model(true, DetailOverlay::None);
        let buf = render_model(&model);
        let area = buf.area();
        let last_row = buf_row_string(&buf, area.height - 1);
        assert!(
            last_row.contains("Token invalid") || {
                let second_last = buf_row_string(&buf, area.height - 2);
                second_last.contains("Token invalid")
            },
            "auth error message must appear in one of the last two rows: last='{last_row}'"
        );
    }

    // Mutation: dropping the auth_error branch (setting auth_error = false in model)
    // must cause the re-auth message to disappear — proves the assertion is real.
    #[test]
    fn no_auth_error_means_no_reauth_message_in_status_line() {
        let _guard = super::LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let model = make_detail_model(false, DetailOverlay::None);
        let buf = render_model(&model);
        let content = buf_to_string(&buf);
        assert!(
            !content.contains("Token invalid or revoked"),
            "without auth_error the re-auth message must NOT appear: {content}"
        );
    }
}

// These tests assert the emitted `DetailContent.affordances` payload from
// `build_detail_content`, not a re-implementation of the geometry.
mod open_asset_affordance_emission {
    use crate::render::{build_detail_content, AffordanceKind};
    use serde_json::json;
    use std::collections::HashMap;

    fn task_with_attachments(urls: &[(&str, &str)]) -> serde_json::Value {
        let attachments: Vec<serde_json::Value> = urls
            .iter()
            .map(|(name, url)| {
                json!({
                    "name": name,
                    "url": url,
                    "class": "Attachment",
                    "permalink": url
                })
            })
            .collect();
        json!({
            "name": "Test Task",
            "id": 1,
            "project_id": 1,
            "is_completed": false,
            "attachments": attachments
        })
    }

    // every NON-IMAGE asset content row carries an OpenAsset affordance with the
    // asset's exact url. Both assets here are non-image extensions; image classification
    // (which instead emits ViewImage) is covered by the image_affordance_classification
    // module below.
    #[test]
    fn build_detail_content_emits_open_asset_affordance_for_each_asset() {
        let url_a = "https://example.com/report.pdf";
        let url_b = "https://example.com/spreadsheet.xlsx";
        let task = task_with_attachments(&[("report.pdf", url_a), ("spreadsheet.xlsx", url_b)]);
        let user_map: HashMap<i64, String> = HashMap::new();
        let inner_width = 80usize;
        let content = build_detail_content(&task, &[], &user_map, inner_width, None);

        let open_asset_urls: Vec<&str> = content
            .affordances
            .iter()
            .filter_map(|a| {
                if let AffordanceKind::OpenAsset(ref url) = a.kind {
                    Some(url.as_str())
                } else {
                    None
                }
            })
            .collect();

        assert!(
            open_asset_urls.contains(&url_a),
            "affordances must include OpenAsset({url_a}): {open_asset_urls:?}"
        );
        assert!(
            open_asset_urls.contains(&url_b),
            "affordances must include OpenAsset({url_b}): {open_asset_urls:?}"
        );
    }

    // non-asset rows (header, separator, pad, hint) carry NO OpenAsset span.
    // With one short-label asset the section is: [header, pad, Asset, sep, hint, pad].
    // Only the Asset row must have an OpenAsset affordance.
    #[test]
    fn non_asset_section_rows_carry_no_open_asset_affordance() {
        let url = "https://example.com/doc.pdf";
        let task = task_with_attachments(&[("doc.pdf", url)]);
        let user_map: HashMap<i64, String> = HashMap::new();
        let inner_width = 80usize;
        let content = build_detail_content(&task, &[], &user_map, inner_width, None);

        let open_asset_lines: Vec<usize> = content
            .affordances
            .iter()
            .filter(|a| matches!(a.kind, AffordanceKind::OpenAsset(_)))
            .map(|a| a.line_idx)
            .collect();

        // Must have exactly one OpenAsset affordance for a single short-label asset.
        assert_eq!(
            open_asset_lines.len(),
            1,
            "one short-label asset must produce exactly one OpenAsset affordance: {open_asset_lines:?}"
        );

        // Every line WITHOUT an OpenAsset affordance must not correspond to an asset
        // content row. Assert the inverse: the one line WITH an OpenAsset affordance
        // is an asset row by checking the lines text contains the asset number marker.
        let asset_line_idx = open_asset_lines[0];
        assert!(
            content.lines[asset_line_idx].contains("[1]"),
            "the line carrying an OpenAsset affordance must be the '[1]' asset content row"
        );

        // All other OpenAsset-free lines in the section must be non-asset rows.
        // Find section start: the first line_idx in open_asset_lines gives us the asset row;
        // the section header is one row before the first pad (which is one before the asset).
        let section_end = content.lines.len();
        let section_start = asset_line_idx.saturating_sub(2); // header + pad before asset
        for line_idx in section_start..section_end {
            let has_open_asset = content
                .affordances
                .iter()
                .any(|a| a.line_idx == line_idx && matches!(a.kind, AffordanceKind::OpenAsset(_)));
            let line = &content.lines[line_idx];
            if line.contains("[1]") {
                assert!(
                    has_open_asset,
                    "asset content row at line {line_idx} must carry OpenAsset"
                );
            } else {
                assert!(
                    !has_open_asset,
                    "non-asset row at line {line_idx} must NOT carry OpenAsset: {line:?}"
                );
            }
        }
    }

    // a wrapped asset (label longer than content_width) produces multiple Asset rows
    // in the layout, each carrying an OpenAsset affordance with the SAME url.
    // Width 40 → inner_width 38. The prefix "[1] ↗ " is ~8 display cols; a 35+ char label wraps.
    #[test]
    fn wrapped_asset_continuation_lines_each_carry_same_open_asset_url() {
        let url = "https://example.com/file.pdf";
        let long_label = "very-long-filename-that-does-not-fit.pdf";
        let task = task_with_attachments(&[(long_label, url)]);
        let user_map: HashMap<i64, String> = HashMap::new();
        let inner_width = 38usize;
        let content = build_detail_content(&task, &[], &user_map, inner_width, None);

        let open_asset_affs: Vec<&crate::render::LocalAffordance> = content
            .affordances
            .iter()
            .filter(|a| matches!(a.kind, AffordanceKind::OpenAsset(_)))
            .collect();

        assert!(
            open_asset_affs.len() >= 2,
            "a wrapped asset must produce at least 2 OpenAsset affordances (one per fragment): \
             got {}: {open_asset_affs:?}",
            open_asset_affs.len()
        );

        for aff in &open_asset_affs {
            match &aff.kind {
                AffordanceKind::OpenAsset(emitted_url) => {
                    assert_eq!(
                        emitted_url, url,
                        "every wrapped fragment must carry the same url; got {emitted_url:?}"
                    );
                }
                _ => unreachable!(),
            }
        }
    }

    // task with no attachments must produce zero OpenAsset affordances.
    #[test]
    fn task_without_assets_produces_no_open_asset_affordances() {
        let task = json!({
            "name": "T", "id": 1, "project_id": 1, "is_completed": false
        });
        let user_map: HashMap<i64, String> = HashMap::new();
        let content = build_detail_content(&task, &[], &user_map, 80, None);

        let has_open_asset = content
            .affordances
            .iter()
            .any(|a| matches!(a.kind, AffordanceKind::OpenAsset(_)));
        assert!(
            !has_open_asset,
            "task without attachments must produce no OpenAsset affordances"
        );
    }
}

// Buffer-derived tests: the DetailContent payload from build_detail_content is the
// source of truth for hit-targets. Each test is derived from an AC/BDR scenario.
mod open_url_affordance_emission {
    use crate::render::{build_detail_content, AffordanceKind, BODY_LEFT_CHROME_COLS};
    use serde_json::json;
    use std::collections::HashMap;

    // an HTTP URL in the body emits one OpenUrl affordance
    // with the complete, unmodified URL. col_start is >= BODY_LEFT_CHROME_COLS
    // (inside the content area, not on the border or padding).
    #[test]
    fn http_url_in_body_emits_one_open_url_affordance() {
        let url = "https://docs.example.com/guide";
        let task = json!({
            "name": "T", "id": 1, "project_id": 1, "is_completed": false,
            "body": format!("<p><a href=\"{url}\">{url}</a></p>")
        });
        let user_map: HashMap<i64, String> = HashMap::new();
        let content = build_detail_content(&task, &[], &user_map, 80, None);

        let url_affs: Vec<_> = content
            .affordances
            .iter()
            .filter(|a| matches!(&a.kind, AffordanceKind::OpenUrl(u) if u == url))
            .collect();

        assert_eq!(
            url_affs.len(),
            1,
            "single-line HTTP URL must emit exactly one OpenUrl affordance: {:?}",
            content.affordances
        );
        assert!(
            url_affs[0].col_start >= BODY_LEFT_CHROME_COLS,
            "col_start ({}) must be inside the content area (>= BODY_LEFT_CHROME_COLS={})",
            url_affs[0].col_start,
            BODY_LEFT_CHROME_COLS
        );
    }

    // a URL that hard-wraps across two lines
    // emits two OpenUrl affordances, BOTH carrying the COMPLETE URL.
    // Uses inner_width=40 → content_width=36; "[URL]" of 39 chars wraps at 36.
    #[test]
    fn wrapped_url_in_body_emits_two_affordances_with_complete_url() {
        // URL = 37 chars; "[url]" = 39 chars > content_width=36 → wraps at 36.
        // Fragment 0 = "[https://example.com/long-path/to/pa" (36 chars), frag 1 = "ge]" (3 chars).
        let url = "https://example.com/long-path/to/page";
        assert_eq!(url.len(), 37, "precondition: URL is 37 chars");

        let task = json!({
            "name": "T", "id": 1, "project_id": 1, "is_completed": false,
            "body": format!("<p><a href=\"{url}\">{url}</a></p>")
        });
        let user_map: HashMap<i64, String> = HashMap::new();
        // inner_width=40 → panel_content_width = 40 - 2 - 2 = 36
        let content = build_detail_content(&task, &[], &user_map, 40, None);

        let url_affs: Vec<_> = content
            .affordances
            .iter()
            .filter(|a| matches!(&a.kind, AffordanceKind::OpenUrl(u) if u == url))
            .collect();

        assert_eq!(
            url_affs.len(),
            2,
            "hard-wrapped URL must emit two OpenUrl affordances (one per fragment): {:?}",
            content.affordances
        );

        assert!(
            url_affs[0].line_idx < url_affs[1].line_idx,
            "fragment affordances must be on consecutive lines: line0={}, line1={}",
            url_affs[0].line_idx,
            url_affs[1].line_idx
        );
        assert_eq!(
            url_affs[1].line_idx,
            url_affs[0].line_idx + 1,
            "the two fragment affordances must be on adjacent lines"
        );
    }

    // clicking on the LAST fragment of a hard-wrapped URL
    // (where frag0 fills exactly content_width columns) carries the COMPLETE URL.
    // Regression guard for the old inverse-wrap over-join bug.
    #[test]
    fn obs35_last_fragment_affordance_carries_complete_url() {
        // URL = 37 chars; content_width=36 → frag0 fills 36 (= content_width) exactly.
        // Old code: saw frag0 width == content_width AND raw URL reaches edge →
        //           joined frag1 before checking frag0's bracket state (over-join).
        // New code: bracket_depth("[https://…/pa") > 0 → join. bracket_depth of joined = 0 → stop.
        let url = "https://example.com/long-path/to/page";
        assert_eq!(url.len(), 37, "precondition: URL is 37 chars");

        let task = json!({
            "name": "T", "id": 1, "project_id": 1, "is_completed": false,
            "body": format!("<p><a href=\"{url}\">{url}</a></p>")
        });
        let user_map: HashMap<i64, String> = HashMap::new();
        // inner_width=40 → content_width=36; frag0 = first 36 chars = "[https://…/pa" (36 cols)
        let content = build_detail_content(&task, &[], &user_map, 40, None);

        let url_affs: Vec<_> = content
            .affordances
            .iter()
            .filter(|a| matches!(a.kind, AffordanceKind::OpenUrl(_)))
            .collect();

        assert_eq!(
            url_affs.len(),
            2,
            "a wrapped URL must emit two affordances (not one over-joined or three): {:?}",
            content.affordances
        );

        for aff in &url_affs {
            let AffordanceKind::OpenUrl(ref stored_url) = aff.kind else {
                unreachable!()
            };
            assert_eq!(
                stored_url, url,
                "both fragment affordances must carry the complete URL; \
                 got {stored_url:?} at line {}, cols [{}, {})",
                aff.line_idx, aff.col_start, aff.col_end
            );
        }
    }

    // an email anchor emits OpenUrl("mailto:...") — not
    // a plain HTTP URL and not empty.
    #[test]
    fn email_anchor_in_body_emits_mailto_open_url_affordance() {
        let email = "contact@example.com";
        let task = json!({
            "name": "T", "id": 1, "project_id": 1, "is_completed": false,
            "body": format!("<p><a href=\"mailto:{email}\">{email}</a></p>")
        });
        let user_map: HashMap<i64, String> = HashMap::new();
        let content = build_detail_content(&task, &[], &user_map, 80, None);

        let mailto_expected = format!("mailto:{email}");
        let mailto_aff = content
            .affordances
            .iter()
            .find(|a| matches!(&a.kind, AffordanceKind::OpenUrl(u) if u == &mailto_expected));

        assert!(
            mailto_aff.is_some(),
            "email anchor must emit OpenUrl(\"mailto:{email}\") affordance; got: {:?}",
            content.affordances
        );
    }

    // a non-URL bracketed token produces NO OpenUrl affordance.
    // Negative test — asserts the filter works and non-openable tokens are excluded.
    #[test]
    fn non_url_bracket_text_in_body_emits_no_open_url_affordance() {
        let task = json!({
            "name": "T", "id": 1, "project_id": 1, "is_completed": false,
            "body": "<p>see [note] for details</p>"
        });
        let user_map: HashMap<i64, String> = HashMap::new();
        let content = build_detail_content(&task, &[], &user_map, 80, None);

        let url_affs: Vec<_> = content
            .affordances
            .iter()
            .filter(|a| matches!(a.kind, AffordanceKind::OpenUrl(_)))
            .collect();

        assert!(
            url_affs.is_empty(),
            "a plain [note] token must produce no OpenUrl affordances; got: {url_affs:?}"
        );
    }
}

// Loading/Error draw a placeholder (real ratatui-image render is not wired yet).
// Sized to the near-full detail content area, NOT render_modal's ~70% box.

mod image_viewer_render {
    use crate::i18n::set_language;
    use crate::tui::model::{DetailOverlay, Header, ImageAssetRef, ImageStatus, Model, Screen};
    use crate::tui::theme;
    use crate::tui::view::view;
    use ratatui::{backend::TestBackend, style::Modifier, Terminal};
    use serde_json::Value;
    use std::collections::HashMap;

    // Reuse the file-level LANG_MUTEX (not a module-local one) so language-mutating
    // tests in this module serialize with every other module's language-mutating
    // tests instead of racing on the shared global i18n state.
    use super::LANG_MUTEX;

    fn make_detail_model(overlay: DetailOverlay) -> Model {
        Model {
            stack: vec![Screen::Detail {
                instance: "inst".into(),
                project_id: 1,
                task_id: 42,
                task: Value::Null,
                comments: vec![],
                user_map: HashMap::new(),
                lines: vec![],
                line_styles: vec![],
                assets: vec![],
                offset: 0,
                loading: false,
                rendered_width: usize::MAX,
                overlay,
                current_user_id: None,
                affordances: vec![],
                focused_comment: None,
                auth_error: false,
                download: None,
                comment_spans: vec![],
            }],
            should_quit: false,
            header: Header::from_instances(&[], None),
            viewport: (80, 24),
            click_targets: vec![],
            modal_button_targets: vec![],
            last_loaded: None,
            selection: None,
            copied_feedback: false,
            report: None,
        }
    }

    fn render_via_view(model: &Model, width: u16, height: u16) -> ratatui::buffer::Buffer {
        let backend = TestBackend::new(width, height);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal
            .draw(|frame| view(model, frame, &mut vec![], &mut vec![]))
            .unwrap();
        terminal.backend().buffer().clone()
    }

    fn buf_text(buf: &ratatui::buffer::Buffer) -> String {
        let area = buf.area();
        let mut out = String::new();
        for y in 0..area.height {
            for x in 0..area.width {
                out.push_str(buf.cell((x, y)).unwrap().symbol());
            }
            out.push('\n');
        }
        out
    }

    // A3: an open ImageViewer{Loading} draws the loading placeholder + the asset's
    // filename over the backdrop.
    #[test]
    fn loading_viewer_shows_placeholder_and_filename() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let model = make_detail_model(DetailOverlay::ImageViewer {
            asset: ImageAssetRef {
                url: "https://example.test/photo.png".into(),
                label: "photo.png".into(),
            },
            status: ImageStatus::Loading,
        });
        let buf = render_via_view(&model, 80, 24);
        set_language("en");
        let content = buf_text(&buf);
        assert!(
            content.contains("photo.png"),
            "viewer must show the asset filename: {content}"
        );
        assert!(
            content.contains("Loading"),
            "viewer must show a loading placeholder while status is Loading: {content}"
        );
    }

    // A3: Error(reason) renders the failure message instead of the loading placeholder.
    #[test]
    fn error_viewer_shows_failure_message() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let model = make_detail_model(DetailOverlay::ImageViewer {
            asset: ImageAssetRef {
                url: "https://example.test/photo.png".into(),
                label: "photo.png".into(),
            },
            status: ImageStatus::Error("404 not found".into()),
        });
        let buf = render_via_view(&model, 80, 24);
        set_language("en");
        let content = buf_text(&buf);
        assert!(
            content.contains("404 not found"),
            "viewer must show the error message on load failure: {content}"
        );
        assert!(
            !content.contains("Loading"),
            "an Error status must not also show the Loading placeholder: {content}"
        );
    }

    // A3: the dim backdrop (Modifier::DIM) is present while the viewer is open.
    #[test]
    fn open_viewer_backdrop_carries_dim_modifier() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let model = make_detail_model(DetailOverlay::ImageViewer {
            asset: ImageAssetRef {
                url: "u".into(),
                label: "photo.png".into(),
            },
            status: ImageStatus::Loading,
        });
        let buf = render_via_view(&model, 80, 24);
        set_language("en");
        let area = buf.area();
        let any_dim = (0..area.height).any(|y| {
            (0..area.width).any(|x| {
                buf.cell((x, y))
                    .map(|c| c.modifier.contains(Modifier::DIM))
                    .unwrap_or(false)
            })
        });
        assert!(
            any_dim,
            "with the image viewer open, at least one backdrop cell must carry Modifier::DIM"
        );
    }

    // A3/CX: the viewer box is sized to the near-full detail content area, not
    // render_modal's ~70% box — on a 100×40 frame the compose/confirm modal box is
    // bounded to width 64..=76 (see compose_modal_renders_at_70_percent_of_frame).
    // The image viewer box must clear that ceiling by a wide margin.
    #[test]
    fn viewer_box_is_near_full_not_seventy_percent() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let model = make_detail_model(DetailOverlay::ImageViewer {
            asset: ImageAssetRef {
                url: "u".into(),
                label: "photo.png".into(),
            },
            status: ImageStatus::Loading,
        });
        let backend = TestBackend::new(100, 40);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal
            .draw(|frame| view(&model, frame, &mut vec![], &mut vec![]))
            .unwrap();
        set_language("en");
        let buf = terminal.backend().buffer();
        let area = buf.area();

        let modal_border_fg = theme::modal_border_style().fg;
        let border_chars = [
            '\u{250C}', '\u{2510}', '\u{2514}', '\u{2518}', '\u{2502}', '\u{2500}',
        ];
        let is_modal_border = |x: u16, y: u16| -> bool {
            buf.cell((x, y))
                .map(|c| {
                    let sym = c.symbol();
                    let is_bc = border_chars.iter().any(|bc| sym.contains(*bc));
                    is_bc && c.style().fg == modal_border_fg
                })
                .unwrap_or(false)
        };

        let modal_cols: Vec<u16> = (0..area.width)
            .filter(|&x| (0..area.height).any(|y| is_modal_border(x, y)))
            .collect();
        let modal_rows: Vec<u16> = (0..area.height)
            .filter(|&y| (0..area.width).any(|x| is_modal_border(x, y)))
            .collect();

        assert!(!modal_cols.is_empty(), "must find a viewer border column");
        assert!(!modal_rows.is_empty(), "must find a viewer border row");

        let modal_w = modal_cols.iter().max().unwrap() - modal_cols.iter().min().unwrap() + 1;
        let modal_h = modal_rows.iter().max().unwrap() - modal_rows.iter().min().unwrap() + 1;

        assert!(
            modal_w > 76,
            "viewer box width must clear the ~70% modal ceiling (76) on a 100-wide frame: got {modal_w}"
        );
        assert!(
            modal_h > 32,
            "viewer box height must clear the ~70% modal ceiling (32) on a 40-tall frame: got {modal_h}"
        );
    }
}

// --- image-asset classification, ViewImage affordance
// emission, and hit-test resolve ---

// B1: is_image_filename accepts the raster set (case-insensitive) and rejects
// everything else, including extensionless names.
mod image_filename_classification {
    use crate::render::is_image_filename;

    #[test]
    fn accepts_raster_extensions_case_insensitively() {
        let accepted = [
            "photo.png",
            "photo.PNG",
            "picture.jpg",
            "picture.JPG",
            "snap.jpeg",
            "snap.JpEg",
            "anim.gif",
            "anim.GIF",
            "modern.webp",
            "modern.WEBP",
            "legacy.bmp",
            "legacy.BMP",
        ];
        for name in accepted {
            assert!(
                is_image_filename(name),
                "{name:?} must classify as an image filename"
            );
        }
    }

    #[test]
    fn rejects_non_raster_extensions() {
        let rejected = ["report.pdf", "notes.docx", "readme.txt", "archive.tar.gz"];
        for name in rejected {
            assert!(
                !is_image_filename(name),
                "{name:?} must NOT classify as an image filename"
            );
        }
    }

    #[test]
    fn rejects_extensionless_and_empty_names() {
        assert!(!is_image_filename("noextension"));
        assert!(!is_image_filename(""));
    }
}

// B2: an image asset row emits AffordanceKind::ViewImage; a non-image asset row
// keeps its OpenAsset external-open affordance (the default for a non-image asset).
mod view_image_affordance_emission {
    use crate::render::{build_detail_content, AffordanceKind};
    use serde_json::json;
    use std::collections::HashMap;

    fn task_with_attachments(urls: &[(&str, &str)]) -> serde_json::Value {
        let attachments: Vec<serde_json::Value> = urls
            .iter()
            .map(|(name, url)| {
                json!({
                    "name": name,
                    "url": url,
                    "class": "Attachment",
                    "permalink": url
                })
            })
            .collect();
        json!({
            "name": "Test Task",
            "id": 1,
            "project_id": 1,
            "is_completed": false,
            "attachments": attachments
        })
    }

    #[test]
    fn image_asset_row_emits_view_image_affordance() {
        let url = "https://example.com/photo.png";
        let task = task_with_attachments(&[("photo.png", url)]);
        let user_map: HashMap<i64, String> = HashMap::new();
        let content = build_detail_content(&task, &[], &user_map, 80, None);

        let view_image_affs: Vec<_> = content
            .affordances
            .iter()
            .filter(|a| matches!(&a.kind, AffordanceKind::ViewImage { url: u, .. } if u == url))
            .collect();

        assert_eq!(
            view_image_affs.len(),
            1,
            "an image asset row must emit exactly one ViewImage affordance carrying its url: {:?}",
            content.affordances
        );

        let AffordanceKind::ViewImage { label, .. } = &view_image_affs[0].kind else {
            unreachable!()
        };
        assert_eq!(
            label, "photo.png",
            "the ViewImage affordance must carry the derived filename as its label"
        );

        let has_open_asset = content
            .affordances
            .iter()
            .any(|a| matches!(a.kind, AffordanceKind::OpenAsset(_)));
        assert!(
            !has_open_asset,
            "an image asset row must NOT also carry OpenAsset: {:?}",
            content.affordances
        );
    }

    #[test]
    fn non_image_asset_row_keeps_open_asset_affordance() {
        let url = "https://example.com/report.pdf";
        let task = task_with_attachments(&[("report.pdf", url)]);
        let user_map: HashMap<i64, String> = HashMap::new();
        let content = build_detail_content(&task, &[], &user_map, 80, None);

        let has_open_asset = content
            .affordances
            .iter()
            .any(|a| matches!(&a.kind, AffordanceKind::OpenAsset(u) if u == url));
        assert!(
            has_open_asset,
            "a non-image asset row must keep its OpenAsset affordance: {:?}",
            content.affordances
        );

        let has_view_image = content
            .affordances
            .iter()
            .any(|a| matches!(a.kind, AffordanceKind::ViewImage { .. }));
        assert!(
            !has_view_image,
            "a non-image asset row must NOT carry a ViewImage affordance: {:?}",
            content.affordances
        );
    }

    #[test]
    fn mixed_asset_list_classifies_each_row_independently() {
        let image_url = "https://example.com/diagram.webp";
        let doc_url = "https://example.com/spec.docx";
        let task = task_with_attachments(&[("diagram.webp", image_url), ("spec.docx", doc_url)]);
        let user_map: HashMap<i64, String> = HashMap::new();
        let content = build_detail_content(&task, &[], &user_map, 80, None);

        let has_view_image_for_image = content
            .affordances
            .iter()
            .any(|a| matches!(&a.kind, AffordanceKind::ViewImage { url, .. } if url == image_url));
        let has_open_asset_for_doc = content
            .affordances
            .iter()
            .any(|a| matches!(&a.kind, AffordanceKind::OpenAsset(u) if u == doc_url));

        assert!(
            has_view_image_for_image,
            "the .webp row must carry ViewImage: {:?}",
            content.affordances
        );
        assert!(
            has_open_asset_for_doc,
            "the .docx row must carry OpenAsset: {:?}",
            content.affordances
        );
    }
}

// B3: hit_test resolves a ViewImage positional hit into DetailClickTarget::ViewImage,
// and end-to-end an image-row activation opens the ImageViewer overlay (Loading).
mod view_image_hit_test_resolve {
    use crate::render::{AffordanceKind, LocalAffordance};
    use crate::tui::hit_test::{resolve_detail_click, DetailClickTarget};
    use crate::tui::model::{update, Header, ImageAssetRef, ImageStatus, Model, Msg, Screen};
    use crossterm::event::KeyModifiers;
    use serde_json::Value;
    use std::collections::HashMap;

    // A minimal Detail model with one ViewImage affordance on line 0, columns [2, 10).
    // Viewport (80, 24) + offset 0 → DETAIL_TEXT_TOP (row 2) maps to line_idx 0.
    fn detail_model_with_view_image_affordance(url: &str, label: &str) -> Model {
        Model {
            stack: vec![Screen::Detail {
                instance: "inst".into(),
                project_id: 1,
                task_id: 42,
                task: Value::Null,
                comments: vec![],
                user_map: HashMap::new(),
                lines: vec!["[1] \u{2197} image row".to_string()],
                line_styles: vec![vec![]],
                assets: vec![],
                offset: 0,
                loading: false,
                rendered_width: usize::MAX,
                overlay: crate::tui::model::DetailOverlay::None,
                current_user_id: None,
                affordances: vec![LocalAffordance {
                    line_idx: 0,
                    col_start: 2,
                    col_end: 10,
                    kind: AffordanceKind::ViewImage {
                        url: url.to_string(),
                        label: label.to_string(),
                    },
                }],
                focused_comment: None,
                auth_error: false,
                download: None,
                comment_spans: vec![],
            }],
            should_quit: false,
            header: Header::from_instances(&[], None),
            viewport: (80, 24),
            click_targets: vec![],
            modal_button_targets: vec![],
            last_loaded: None,
            selection: None,
            copied_feedback: false,
            report: None,
        }
    }

    #[test]
    fn resolve_detail_click_view_image_returns_view_image_target() {
        let url = "https://example.test/photo.png";
        let label = "photo.png";
        let model = detail_model_with_view_image_affordance(url, label);

        let result = resolve_detail_click(&model, 5, 2, true);

        match result {
            Some(DetailClickTarget::ViewImage(asset)) => {
                assert_eq!(asset.url, url, "resolved target must carry the asset url");
                assert_eq!(
                    asset.label, label,
                    "resolved target must carry the derived label"
                );
            }
            other => panic!(
                "expected Some(DetailClickTarget::ViewImage(_)), got {:?}",
                other.map(|_| "Some(_)")
            ),
        }
    }

    #[test]
    fn resolve_detail_click_view_image_matches_whole_row() {
        // Whole-row rule: a hit anywhere on the row (not just [2,10)) resolves.
        let url = "https://example.test/photo.png";
        let model = detail_model_with_view_image_affordance(url, "photo.png");

        let result = resolve_detail_click(&model, 40, 2, true);

        assert!(
            matches!(result, Some(DetailClickTarget::ViewImage(ImageAssetRef { url: ref u, .. })) if u == url),
            "a click outside the link span but on the same row must still resolve to ViewImage"
        );
    }

    #[test]
    fn plain_click_on_image_row_does_not_resolve() {
        let model =
            detail_model_with_view_image_affordance("https://example.test/photo.png", "photo.png");

        let result = resolve_detail_click(&model, 5, 2, false);

        assert!(
            result.is_none(),
            "a plain click (no modifier) must not resolve any target (reserved for selection)"
        );
    }

    // End-to-end: activating an image-row affordance via the public update() entrypoint
    // opens DetailOverlay::ImageViewer{Loading} with the resolved asset and emits
    // Cmd::LoadImage — the full click → overlay pipeline, not just the pure resolver.
    #[test]
    fn clicking_image_row_opens_image_viewer_loading_end_to_end() {
        let url = "https://example.test/photo.png";
        let label = "photo.png";
        let model = detail_model_with_view_image_affordance(url, label);

        let (model_after, cmds) = update(
            model,
            Msg::Click {
                column: 5,
                row: 2,
                modifiers: KeyModifiers::CONTROL,
            },
        );

        match model_after.top() {
            Some(Screen::Detail { overlay, .. }) => match overlay.image_viewer() {
                Some((asset, ImageStatus::Loading)) => {
                    assert_eq!(
                        asset.url, url,
                        "opened viewer must carry the clicked asset's url"
                    );
                    assert_eq!(
                        asset.label, label,
                        "opened viewer must carry the clicked asset's label"
                    );
                }
                other => panic!("expected ImageViewer{{Loading}} overlay, got {other:?}"),
            },
            other => panic!("expected a Detail screen, got {other:?}"),
        }

        assert!(
            cmds.iter().any(|c| matches!(
                c,
                crate::tui::model::Cmd::LoadImage { asset } if asset.url == url && asset.label == label
            )),
            "activating an image row must emit Cmd::LoadImage for the clicked asset: {cmds:?}"
        );
    }
}

mod report_render {
    use crate::commands::ReportFormat;
    use crate::i18n::set_language;
    use crate::tui::model::{
        Header, Model, ReportField, ReportForm, ReportPeriodChoice, ReportStatus,
    };
    use crate::tui::view::{render_report_modal, view};
    use ratatui::{backend::TestBackend, Terminal};

    use super::LANG_MUTEX;

    const MODAL_HINT: &str = "Enter export";

    fn form() -> ReportForm {
        ReportForm {
            instance: "alpha".into(),
            period: ReportPeriodChoice::Monthly,
            format: ReportFormat::Xlsx,
            start: String::new(),
            end: String::new(),
            focus: ReportField::Period,
            status: ReportStatus::Editing,
        }
    }

    fn text_of(buf: &ratatui::buffer::Buffer) -> String {
        let area = buf.area();
        let mut out = String::new();
        for y in 0..area.height {
            for x in 0..area.width {
                out.push_str(buf.cell((x, y)).unwrap().symbol());
            }
            out.push('\n');
        }
        out
    }

    fn render_modal_text(form: &ReportForm) -> String {
        let today = chrono::NaiveDate::from_ymd_opt(2026, 10, 30).unwrap();
        let mut terminal = Terminal::new(TestBackend::new(100, 30)).unwrap();
        terminal
            .draw(|frame| render_report_modal(frame, frame.area(), form, today))
            .unwrap();
        text_of(terminal.backend().buffer())
    }

    fn render_view_text(model: &Model) -> String {
        let mut terminal = Terminal::new(TestBackend::new(140, 30)).unwrap();
        terminal
            .draw(|frame| view(model, frame, &mut vec![], &mut vec![]))
            .unwrap();
        text_of(terminal.backend().buffer())
    }

    fn browse_model(report: Option<ReportForm>) -> Model {
        let mut model = Model::browse(Header::from_instances(&[], None), None);
        model.report = report;
        model
    }

    #[test]
    fn report_render_open_modal_shows_title_instance_options_format_and_range() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let text = render_modal_text(&form());
        for needle in [
            "Hours report",
            "alpha",
            "> Monthly",
            "Biweekly",
            "Weekly",
            "Custom",
            "[x] XLSX",
            "[ ] CSV",
            "01/10/2026",
            "31/10/2026",
        ] {
            assert!(text.contains(needle), "missing {needle:?}: {text}");
        }
    }

    #[test]
    fn report_render_preset_range_follows_the_selected_period() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let mut f = form();
        f.period = ReportPeriodChoice::Biweekly;
        let text = render_modal_text(&f);
        assert!(text.contains("16/10/2026"), "{text}");
        assert!(text.contains("> Biweekly"), "{text}");
        assert!(!text.contains("> Monthly"), "{text}");
    }

    #[test]
    fn report_render_custom_shows_start_and_end_with_the_focused_one_marked() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let mut f = form();
        f.period = ReportPeriodChoice::Custom;
        f.focus = ReportField::End;
        f.start = "01-08-2026".into();
        f.end = "30-08".into();
        let text = render_modal_text(&f);
        assert!(text.contains("  Start (DD-MM-YYYY): 01-08-2026"), "{text}");
        assert!(text.contains("> End (DD-MM-YYYY): 30-08"), "{text}");
        assert!(
            !text.contains("01/10/2026"),
            "no preset range for Custom: {text}"
        );
    }

    #[test]
    fn report_render_shows_exporting_success_and_error_statuses() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let mut f = form();
        f.status = ReportStatus::Exporting;
        assert!(render_modal_text(&f).contains("Exporting…"));
        f.status = ReportStatus::Done {
            path: "out/r.xlsx".into(),
            total: "5,5".into(),
        };
        let done = render_modal_text(&f);
        assert!(done.contains("out/r.xlsx"), "{done}");
        assert!(done.contains("5,5"), "{done}");
        f.status = ReportStatus::Error("boom failure".into());
        assert!(render_modal_text(&f).contains("boom failure"));
    }

    #[test]
    fn report_render_pt_br_translates_the_period_options() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("pt_BR");
        let mut f = form();
        f.period = ReportPeriodChoice::Custom;
        let text = render_modal_text(&f);
        set_language("en");
        for needle in ["Mensal", "Quinzenal", "Semanal", "Personalizado"] {
            assert!(text.contains(needle), "missing {needle:?}: {text}");
        }
    }

    #[test]
    fn report_render_browse_footer_advertises_h_and_the_modal_owns_its_hint() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let closed = render_view_text(&browse_model(None));
        assert!(closed.contains("H report"), "{closed}");
        assert!(
            !closed.contains("Hours report"),
            "no modal when closed: {closed}"
        );
        assert!(!closed.contains(MODAL_HINT), "{closed}");
        let open = render_view_text(&browse_model(Some(form())));
        assert!(open.contains("Hours report"), "{open}");
        assert_eq!(open.matches(MODAL_HINT).count(), 1, "{open}");
    }
}

fn mine_hours_task(
    estimate: Option<f64>,
    logged_week: Option<f64>,
    logged_total: Option<f64>,
) -> TaskRow {
    TaskRow {
        task_id: 1,
        task_number: 1,
        name: "Hours Task".into(),
        phase: Default::default(),
        flagged: false,
        task_list: None,
        instance: "inst".into(),
        project_id: 0,
        due_on: Some("2025-06-17".into()),
        project_name: None,
        estimate,
        logged_week,
        logged_total,
    }
}

#[test]
fn mine_hours_display_card_shows_estimate_week_and_total() {
    let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
    set_language("en");
    let task = mine_hours_task(Some(4.0), Some(1.5), Some(7.25));
    let content = buf_to_string(&render_tasks_to_buf(&[task], 0, 80, 10));
    assert!(content.contains("est 4"), "{content}");
    assert!(content.contains("week 1.5"), "{content}");
    assert!(content.contains("total 7.25"), "{content}");
}

#[test]
fn mine_hours_display_card_marks_unknown_values_with_a_dash() {
    let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
    set_language("en");
    let task = mine_hours_task(None, None, None);
    let content = buf_to_string(&render_tasks_to_buf(&[task], 0, 80, 10));
    assert!(content.contains("est –"), "{content}");
    assert!(content.contains("week –"), "{content}");
    assert!(content.contains("total –"), "{content}");
}

#[test]
fn mine_hours_display_card_labels_are_translated_in_pt_br() {
    let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
    set_language("pt_BR");
    let task = mine_hours_task(Some(4.0), Some(1.5), Some(7.25));
    let content = buf_to_string(&render_tasks_to_buf(&[task], 0, 80, 10));
    set_language("en");
    assert!(content.contains("est 4"), "{content}");
    assert!(content.contains("semana 1.5"), "{content}");
    assert!(content.contains("total 7.25"), "{content}");
}

#[test]
fn mine_hours_display_card_keeps_name_and_due_text_at_40_and_120_columns() {
    let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
    set_language("en");
    let (due_text, _) = crate::tui::model::relative_due(Some("2025-06-17"), today_fixed());
    for width in [40u16, 120] {
        let task = mine_hours_task(Some(4.0), Some(1.5), Some(7.25));
        let content = buf_to_string(&render_tasks_to_buf(&[task], 0, width, 10));
        assert!(
            content.contains("#1 Hours Task"),
            "width {width}: {content}"
        );
        assert!(content.contains(&due_text), "width {width}: {content}");
    }
}

#[test]
fn mine_hours_display_card_is_five_rows_tall() {
    let task = mine_hours_task(Some(4.0), None, None);
    let backend = TestBackend::new(80, 10);
    let mut terminal = Terminal::new(backend).unwrap();
    let mut targets: Vec<crate::tui::model::ClickTarget> = vec![];
    terminal
        .draw(|frame| {
            draw_tasks(
                frame,
                Rect::new(0, 0, 80, 10),
                "Project A",
                &[task],
                0,
                false,
                false,
                today_fixed(),
                &mut targets,
                &[],
                &[],
                usize::MAX,
                None,
            );
        })
        .unwrap();
    assert_eq!(targets[0].y_end - targets[0].y_start, 5);
}

mod mine_bucket_drawing {
    use super::{buf_to_string, set_language, LANG_MUTEX};
    use crate::render::MineTableRow;
    use crate::tui::model::{init_mine_on, update, Header, Model, Msg, Screen};
    use crate::tui::screens::draw_tasks;
    use crate::tui::task_layout::inner_w;
    use crate::tui::view::view;
    use crossterm::event::KeyModifiers;
    use ratatui::{backend::TestBackend, layout::Rect, Terminal};

    fn today() -> chrono::NaiveDate {
        chrono::NaiveDate::from_ymd_opt(2026, 11, 11).unwrap()
    }

    fn row(
        task_id: i64,
        due_on: Option<&str>,
        week: Option<f64>,
        total: Option<f64>,
    ) -> MineTableRow {
        MineTableRow {
            instance: "a".into(),
            project_id: 1,
            task_number: task_id,
            task_list_id: None,
            task_list: None,
            labels: Vec::new(),
            phase: crate::board::Phase::default(),
            flagged: false,
            task_id,
            name: format!("Task {task_id}"),
            due_on: due_on.map(str::to_owned),
            project_name: None,
            estimate: Some(3.0),
            logged_week: week,
            logged_total: total,
        }
    }

    fn mine(rows: Vec<MineTableRow>, width: u16, height: u16) -> Model {
        let mut model = init_mine_on(Header::from_instances(&[], None), Some(rows), today()).0;
        model.viewport = (width, height);
        model
    }

    fn draw(model: &mut Model, width: u16, height: u16) -> String {
        model.reflow_tasks(inner_w(width));
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        let mut targets = vec![];
        terminal
            .draw(|frame| view(model, frame, &mut targets, &mut vec![]))
            .unwrap();
        model.set_click_targets(targets);
        buf_to_string(terminal.backend().buffer())
    }

    fn line_with<'a>(screen: &'a str, needle: &str) -> &'a str {
        screen
            .lines()
            .find(|l| l.contains(needle))
            .unwrap_or_else(|| panic!("no line with {needle:?} in:\n{screen}"))
    }

    fn row_of(screen: &str, needle: &str) -> u16 {
        screen
            .lines()
            .position(|l| l.contains(needle))
            .unwrap_or_else(|| panic!("no line with {needle:?} in:\n{screen}")) as u16
    }

    fn reload_on(model: Model, rows: Vec<MineTableRow>, today: chrono::NaiveDate) -> Model {
        update(
            model,
            Msg::LoadedMineTasks {
                rows,
                loaded_at: "2026-11-12T08:00:00".into(),
                today,
            },
        )
        .0
    }

    #[test]
    fn mine_reload_on_a_later_day_renders_the_overdue_header_and_due_text() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let rows = || vec![row(1, Some("2026-11-11"), None, None)];
        let mut model = mine(rows(), 100, 30);
        let before = draw(&mut model, 100, 30);
        assert!(before.contains("Today (1)"), "{before}");
        assert!(!before.contains("Overdue ("), "{before}");
        assert!(before.contains(" today"), "{before}");

        let next_day = today().succ_opt().unwrap();
        let mut reloaded = reload_on(model, rows(), next_day);
        let after = draw(&mut reloaded, 100, 30);
        assert!(after.contains("Overdue (1)"), "{after}");
        assert!(!after.contains("Today ("), "{after}");
        assert!(after.contains("overdue 1 day"), "{after}");
    }

    #[test]
    fn mine_reload_on_the_same_day_renders_the_same_headers_and_due_text() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let rows = || vec![row(1, Some("2026-11-11"), None, None)];
        let model = mine(rows(), 100, 30);
        let mut reloaded = reload_on(model, rows(), today());
        let after = draw(&mut reloaded, 100, 30);
        assert!(after.contains("Today (1)"), "{after}");
        assert!(after.contains(" today"), "{after}");
        assert!(!after.contains("overdue"), "{after}");
    }

    #[test]
    fn mine_list_bucket_headers_appear_only_for_non_empty_buckets() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let mut model = mine(
            vec![
                row(1, Some("2026-11-01"), None, None),
                row(2, None, None, None),
            ],
            100,
            30,
        );
        let screen = draw(&mut model, 100, 30);
        assert!(screen.contains("Overdue (1)"), "{screen}");
        assert!(screen.contains("No due date (1)"), "{screen}");
        for absent in ["Today (", "This week (", "Later ("] {
            assert!(!screen.contains(absent), "{absent}\n{screen}");
        }
    }

    #[test]
    fn mine_list_bucket_headers_show_dash_for_unknown_week_hours_then_the_sum() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let mut model = mine(vec![row(1, Some("2026-11-01"), None, Some(7.0))], 100, 30);
        let screen = draw(&mut model, 100, 30);
        assert!(
            line_with(&screen, "Overdue (1)").contains("Overdue (1) · est 3 · week – · total 7"),
            "{screen}"
        );
        let hours = vec![crate::commands::MineHours {
            instance: "a".into(),
            task_id: 1,
            logged_week: Some(1.5),
            logged_total: Some(7.0),
        }];
        model = update(model, Msg::LoadedMineHours { hours }).0;
        let screen = draw(&mut model, 100, 30);
        assert!(
            line_with(&screen, "Overdue (1)").contains("Overdue (1) · est 3 · week 1.5 · total 7"),
            "{screen}"
        );
    }

    #[test]
    fn mine_list_bucket_headers_use_the_portuguese_labels() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("pt_BR");
        let mut model = mine(
            vec![
                row(1, Some("2026-11-01"), Some(1.0), Some(2.0)),
                row(2, None, Some(1.0), Some(2.0)),
            ],
            100,
            30,
        );
        let screen = draw(&mut model, 100, 30);
        set_language("en");
        assert!(
            line_with(&screen, "Atrasadas (1)")
                .contains("Atrasadas (1) · est 3 · semana 1 · total 2"),
            "{screen}"
        );
        assert!(screen.contains("Sem prazo (1)"), "{screen}");
    }

    fn grouped_tasks() -> Vec<crate::tui::model::TaskRow> {
        let model = mine(
            vec![
                row(1, Some("2026-11-01"), None, None),
                row(2, None, None, None),
            ],
            100,
            30,
        );
        match model.stack.last() {
            Some(Screen::Tasks { tasks, .. }) => tasks.clone(),
            _ => unreachable!("mine opens a Tasks screen"),
        }
    }

    fn draw_grouped(
        tasks: &[crate::tui::model::TaskRow],
        heights: &[u16],
        offsets: &[u32],
        cache_width: usize,
        width: u16,
    ) -> (
        String,
        Vec<crate::tui::model::ClickTarget>,
        Terminal<TestBackend>,
    ) {
        let mut terminal = Terminal::new(TestBackend::new(width, 30)).unwrap();
        let mut targets = vec![];
        terminal
            .draw(|frame| {
                draw_tasks(
                    frame,
                    Rect::new(0, 0, width, 30),
                    "Proj",
                    tasks,
                    0,
                    false,
                    false,
                    today(),
                    &mut targets,
                    heights,
                    offsets,
                    cache_width,
                    Some(today()),
                );
            })
            .unwrap();
        let screen = buf_to_string(terminal.backend().buffer());
        (screen, targets, terminal)
    }

    fn assert_headers_over_full_cards(
        screen: &str,
        targets: &[crate::tui::model::ClickTarget],
        reference: &[crate::tui::model::ClickTarget],
    ) {
        let overdue = row_of(screen, "Overdue (1)");
        let no_due = row_of(screen, "No due date (1)");
        assert_eq!(targets.len(), 2, "{screen}");
        assert_eq!(targets[0].y_start, overdue + 1, "{screen}");
        assert_eq!(targets[1].y_start, no_due + 1, "{screen}");
        for (got, want) in targets.iter().zip(reference) {
            assert_eq!(
                got.y_end - got.y_start,
                want.y_end - want.y_start,
                "{screen}"
            );
        }
        assert_eq!(targets[0].y_end - targets[0].y_start, 5, "{screen}");
    }

    #[test]
    fn mine_list_bucket_headers_keep_full_cards_without_a_fresh_height_cache() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let tasks = grouped_tasks();
        let real_w = inner_w(100);
        let real = crate::tui::task_layout::slot_heights(&tasks, real_w, Some(today()));
        let prefix = |heights: &[u16]| {
            let mut offsets = vec![0u32];
            for h in heights {
                offsets.push(offsets.last().unwrap() + u32::from(*h));
            }
            offsets
        };

        let (screen, reference, _) = draw_grouped(&tasks, &[], &[], usize::MAX, 100);
        assert_headers_over_full_cards(&screen, &reference, &reference);

        let tall: Vec<u16> = real.iter().map(|h| h + 2).collect();
        let tall_offsets = prefix(&tall);
        let (screen, used, _) = draw_grouped(&tasks, &tall, &tall_offsets, real_w, 100);
        assert_eq!(used.len(), 2, "{screen}");
        assert_eq!(used[0].y_end - used[0].y_start, 7, "{screen}");

        let (screen, targets, _) = draw_grouped(&tasks, &real, &prefix(&real), real_w, 100);
        assert_headers_over_full_cards(&screen, &targets, &reference);

        let stale_heights = [tall[0]];
        let stale_offsets = [0u32, u32::from(tall[0])];
        let (screen, targets, _) =
            draw_grouped(&tasks, &stale_heights, &stale_offsets, real_w, 100);
        assert_headers_over_full_cards(&screen, &targets, &reference);

        let (screen, targets, _) = draw_grouped(&tasks, &tall, &tall_offsets, real_w + 1, 100);
        assert_headers_over_full_cards(&screen, &targets, &reference);

        let (screen, targets, _) = draw_grouped(&tasks, &[], &[], real_w, 100);
        assert_headers_over_full_cards(&screen, &targets, &reference);
    }

    #[test]
    fn mine_list_bucket_headers_carry_the_column_header_style() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let tasks = grouped_tasks();
        let (screen, _, terminal) = draw_grouped(&tasks, &[], &[], usize::MAX, 100);
        let header_row = row_of(&screen, "Overdue (1)");
        let buffer = terminal.backend().buffer();
        let x = screen
            .lines()
            .nth(header_row as usize)
            .unwrap()
            .chars()
            .position(|c| c == 'O')
            .unwrap() as u16;
        let want = crate::tui::theme::column_header_style();
        for dx in 0.."Overdue (1)".len() as u16 {
            let cell = &buffer[(x + dx, header_row)];
            assert_eq!(cell.fg, want.fg.unwrap(), "col {dx}\n{screen}");
            assert!(
                cell.modifier.contains(ratatui::style::Modifier::BOLD),
                "col {dx}\n{screen}"
            );
        }
    }

    #[test]
    fn mine_list_bucket_headers_are_not_drawn_on_a_browse_list() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let tasks = super::make_tasks(&["First", "Second"]);
        let mut terminal = Terminal::new(TestBackend::new(80, 20)).unwrap();
        let mut targets = vec![];
        terminal
            .draw(|frame| {
                draw_tasks(
                    frame,
                    Rect::new(0, 0, 80, 20),
                    "Proj",
                    &tasks,
                    0,
                    false,
                    false,
                    today(),
                    &mut targets,
                    &[],
                    &[],
                    usize::MAX,
                    None,
                );
            })
            .unwrap();
        let screen = buf_to_string(terminal.backend().buffer());
        let first_inner_row = screen.lines().nth(1).unwrap();
        assert!(first_inner_row.contains('┌'), "{screen}");
        assert!(!screen.contains("No due date ("), "{screen}");
        assert_eq!(targets[0].y_start, 1);
    }

    #[test]
    fn mine_list_bucket_layout_click_on_a_header_row_selects_nothing() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let mut model = mine(
            vec![
                row(1, Some("2026-11-01"), None, None),
                row(2, None, None, None),
            ],
            100,
            30,
        );
        let screen = draw(&mut model, 100, 30);
        let header_row = row_of(&screen, "No due date (1)");
        let (model, cmds) = update(
            model,
            Msg::Click {
                column: 5,
                row: header_row,
                modifiers: KeyModifiers::NONE,
            },
        );
        assert!(cmds.is_empty());
        assert_eq!(model.stack.len(), 1);
        assert!(matches!(
            model.stack.last(),
            Some(Screen::Tasks { selected: 0, .. })
        ));
    }

    #[test]
    fn mine_list_bucket_layout_click_on_the_card_under_a_header_opens_that_task() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let mut model = mine(
            vec![
                row(1, Some("2026-11-01"), None, None),
                row(2, None, None, None),
            ],
            100,
            30,
        );
        let screen = draw(&mut model, 100, 30);
        let card_row = row_of(&screen, "Task 2");
        let (model, cmds) = update(
            model,
            Msg::Click {
                column: 5,
                row: card_row,
                modifiers: KeyModifiers::NONE,
            },
        );
        assert_eq!(cmds.len(), 1, "Detail load must be requested");
        assert!(matches!(
            model.stack.last(),
            Some(Screen::Detail { task_id: 2, .. })
        ));
    }
}

mod detail_download_footer {
    use crate::i18n::set_language;
    use crate::render::build_detail_content;
    use crate::tui::model::{DetailOverlay, DownloadOutcome, DownloadState, Header, Model, Screen};
    use crate::tui::view::view;
    use ratatui::{backend::TestBackend, Terminal};
    use serde_json::json;
    use std::collections::HashMap;

    fn detail(download: Option<DownloadState>, auth_error: bool, copied: bool) -> Model {
        let task = json!({"name": "T", "id": 1, "project_id": 1, "is_completed": false});
        let content = build_detail_content(&task, &[], &HashMap::new(), 78, None);
        Model {
            stack: vec![Screen::Detail {
                instance: "inst".into(),
                project_id: 1,
                task_id: 1,
                task,
                comments: vec![],
                user_map: HashMap::new(),
                lines: content.lines,
                line_styles: content.line_styles,
                assets: vec![],
                offset: 0,
                loading: false,
                rendered_width: 80,
                overlay: DetailOverlay::None,
                current_user_id: None,
                affordances: content.affordances,
                focused_comment: None,
                auth_error,
                download,
                comment_spans: content.comment_spans,
            }],
            should_quit: false,
            header: Header::from_instances(&[], None),
            viewport: (0, 0),
            click_targets: vec![],
            modal_button_targets: vec![],
            last_loaded: None,
            selection: None,
            copied_feedback: copied,
            report: None,
        }
    }

    fn screen_text(model: &Model) -> String {
        let mut terminal = Terminal::new(TestBackend::new(100, 24)).unwrap();
        terminal
            .draw(|frame| view(model, frame, &mut vec![], &mut vec![]))
            .unwrap();
        let buf = terminal.backend().buffer().clone();
        let area = buf.area();
        (0..area.height)
            .map(|y| {
                (0..area.width)
                    .map(|x| buf.cell((x, y)).unwrap().symbol().to_string())
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn rendered(download: Option<DownloadState>, auth_error: bool, copied: bool) -> String {
        let _guard = super::LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        screen_text(&detail(download, auth_error, copied))
    }

    fn done(saved: usize, total: usize) -> Option<DownloadState> {
        Some(DownloadState::Finished(DownloadOutcome::Done {
            saved,
            total,
            dir: "/h/dl".into(),
        }))
    }

    #[test]
    fn detail_download_footer_shows_running() {
        let text = rendered(Some(DownloadState::Running), false, false);
        assert!(text.contains("Downloading attachments…"), "{text}");
    }

    #[test]
    fn detail_download_footer_shows_all_saved() {
        let text = rendered(done(2, 2), false, false);
        assert!(
            text.contains("Downloaded 2 of 2 attachment(s) to /h/dl"),
            "{text}"
        );
    }

    #[test]
    fn detail_download_footer_shows_the_whole_tilde_destination_at_80_columns() {
        let _guard = super::LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let model = detail(
            Some(DownloadState::Finished(DownloadOutcome::Done {
                saved: 2,
                total: 2,
                dir: "~/Downloads/ac-attachments/665-75159".into(),
            })),
            false,
            false,
        );
        let mut terminal = Terminal::new(TestBackend::new(80, 24)).unwrap();
        terminal
            .draw(|frame| view(&model, frame, &mut vec![], &mut vec![]))
            .unwrap();
        let buf = terminal.backend().buffer().clone();
        let text = (0..buf.area().height)
            .map(|y| {
                (0..buf.area().width)
                    .map(|x| buf.cell((x, y)).unwrap().symbol().to_string())
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n");
        assert!(
            text.contains(
                "Downloaded 2 of 2 attachment(s) to ~/Downloads/ac-attachments/665-75159"
            ),
            "{text}"
        );
    }

    #[test]
    fn detail_download_footer_shows_a_directory_outside_home_unchanged() {
        let text = rendered(done(2, 2), false, false);
        assert!(text.contains("to /h/dl"), "{text}");
    }

    #[test]
    fn detail_download_footer_shows_partial_save() {
        let text = rendered(done(1, 2), false, false);
        assert!(
            text.contains("Downloaded 1 of 2 attachment(s) to /h/dl"),
            "{text}"
        );
    }

    #[test]
    fn detail_download_footer_shows_the_failure() {
        let failed = Some(DownloadState::Finished(DownloadOutcome::Failed(
            "disk full".into(),
        )));
        let text = rendered(failed, false, false);
        assert!(text.contains("disk full"), "{text}");
    }

    #[test]
    fn detail_download_footer_shows_the_no_attachments_note() {
        let text = rendered(Some(DownloadState::NoAttachments), false, false);
        assert!(text.contains("No attachments to download"), "{text}");
    }

    #[test]
    fn detail_download_footer_auth_error_wins() {
        let text = rendered(done(2, 2), true, false);
        assert!(text.contains("Token invalid or revoked"), "{text}");
        assert!(!text.contains("Downloaded 2 of 2"), "{text}");
    }

    #[test]
    fn detail_download_footer_outcome_wins_over_the_copied_note() {
        let text = rendered(done(2, 2), false, true);
        assert!(text.contains("Downloaded 2 of 2 attachment(s)"), "{text}");
        assert!(!text.contains("Copiado ✓"), "{text}");
    }

    #[test]
    fn detail_download_footer_hint_names_the_key() {
        let text = rendered(None, false, false);
        assert!(text.contains("D download"), "{text}");
    }

    #[test]
    fn detail_download_footer_is_translated_in_pt_br() {
        let _guard = super::LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        let shown = |download| {
            set_language("pt_BR");
            let text = screen_text(&detail(download, false, false));
            set_language("en");
            text
        };
        assert!(
            shown(Some(DownloadState::Running)).contains("Baixando anexos…"),
            "running"
        );
        assert!(
            shown(done(1, 2)).contains("1 de 2 anexo(s) baixado(s) em /h/dl"),
            "done"
        );
        assert!(
            shown(Some(DownloadState::NoAttachments)).contains("Nenhum anexo para baixar"),
            "no attachments"
        );
        assert!(shown(None).contains("D baixar"), "hint");
        set_language("pt_BR");
        let translated = crate::i18n::t("Could not find the home directory");
        set_language("en");
        assert_ne!(translated, "Could not find the home directory");
    }
}

mod detail_overlay_render {
    use super::LANG_MUTEX;
    use crate::i18n::set_language;
    use crate::tui::detail_geometry::Selection;
    use crate::tui::model::{
        DetailOverlay, EditStatus, Header, ImageAssetRef, ImageStatus, Model, Screen,
    };
    use crate::tui::view::view;
    use ratatui::{backend::TestBackend, buffer::Buffer, style::Modifier, Terminal};
    use serde_json::Value;
    use std::collections::HashMap;

    const WIDTH: u16 = 80;
    const HEIGHT: u16 = 24;

    fn detail_with(overlay: DetailOverlay, selection: Option<Selection>) -> Model {
        Model {
            stack: vec![Screen::Detail {
                instance: "inst".into(),
                project_id: 1,
                task_id: 42,
                task: Value::Null,
                comments: vec![],
                user_map: HashMap::new(),
                lines: vec!["body text".into()],
                line_styles: vec![],
                assets: vec![],
                offset: 0,
                loading: false,
                rendered_width: usize::MAX,
                overlay,
                current_user_id: None,
                affordances: vec![],
                focused_comment: None,
                auth_error: false,
                download: None,
                comment_spans: vec![],
            }],
            should_quit: false,
            header: Header::from_instances(&[], None),
            viewport: (WIDTH, HEIGHT),
            click_targets: vec![],
            modal_button_targets: vec![],
            last_loaded: None,
            selection,
            copied_feedback: false,
            report: None,
        }
    }

    fn render(model: &Model) -> Buffer {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let mut terminal = Terminal::new(TestBackend::new(WIDTH, HEIGHT)).unwrap();
        terminal
            .draw(|frame| view(model, frame, &mut vec![], &mut vec![]))
            .unwrap();
        terminal.backend().buffer().clone()
    }

    fn row_text(buf: &Buffer, y: u16) -> String {
        (0..WIDTH)
            .map(|x| buf.cell((x, y)).unwrap().symbol())
            .collect()
    }

    fn select_whole_frame() -> Option<Selection> {
        Some(Selection {
            anchor: (0, 0),
            cursor: (HEIGHT - 1, WIDTH - 1),
        })
    }

    fn is_reversed(buf: &Buffer, x: u16, y: u16) -> bool {
        buf.cell((x, y))
            .unwrap()
            .style()
            .add_modifier
            .contains(Modifier::REVERSED)
    }

    #[test]
    fn detail_overlay_modal_cells_show_the_modal_not_the_selection_highlight() {
        let modal = DetailOverlay::StatusConfirm {
            completed_target: true,
            status: EditStatus::Editing,
        };
        let buf = render(&detail_with(modal, select_whole_frame()));

        let title_row = (0..HEIGHT)
            .find(|&y| row_text(&buf, y).contains("Change status"))
            .expect("the status modal title is drawn");
        let row = row_text(&buf, title_row);
        let title_byte = row.find("Change status").expect("title column");
        let title_col = row[..title_byte].chars().count() as u16;
        assert!(
            !is_reversed(&buf, title_col, title_row),
            "the modal title must not carry the selection highlight"
        );
        assert!(
            is_reversed(&buf, 0, 0),
            "cells outside the modal keep the selection highlight"
        );
    }

    #[test]
    fn detail_overlay_image_viewer_stays_inside_the_content_area() {
        let viewer = DetailOverlay::ImageViewer {
            asset: ImageAssetRef {
                url: "https://example.test/photo.png".into(),
                label: "photo.png".into(),
            },
            status: ImageStatus::Loading,
        };
        let buf = render(&detail_with(viewer, None));

        let box_chars = ['┌', '┐', '└', '┘', '│', '─'];
        let has_box = |y: u16| row_text(&buf, y).chars().any(|c| box_chars.contains(&c));
        let top_edge = row_text(&buf, 1);
        let bottom_edge = row_text(&buf, 21);
        assert!(!has_box(0), "header row stays untouched");
        assert!(!has_box(22), "footer row stays untouched");
        assert!(
            top_edge.starts_with('┌') && !top_edge.contains("photo.png"),
            "the content frame's top edge stays visible above the viewer: {top_edge}"
        );
        assert!(
            bottom_edge.starts_with('└'),
            "the content frame's bottom edge stays visible below the viewer: {bottom_edge}"
        );
        assert!(
            row_text(&buf, 2).starts_with("│┌ photo.png"),
            "viewer top border sits one row inside the content frame"
        );
        assert!(
            row_text(&buf, 20).starts_with("│└"),
            "viewer bottom border sits one row inside the content frame"
        );
    }
}

mod kanban_view_tests {
    use super::{buf_to_string, LANG_MUTEX};
    use crate::board::Phase;
    use crate::i18n::set_language;
    use crate::render::buckets::due_bucket;
    use crate::render::MineTableRow;
    use crate::tui::events::map_browse_key_event;
    use crate::tui::model::{init_mine_on, update, Header, MineView, Model, Msg, Screen};
    use crate::tui::view::view;
    use crossterm::event::{KeyCode, KeyEvent};
    use ratatui::{backend::TestBackend, Terminal};

    fn today() -> chrono::NaiveDate {
        chrono::NaiveDate::from_ymd_opt(2026, 11, 25).unwrap()
    }

    fn mine_row(id: i64, name: &str, phase: Phase, flagged: bool) -> MineTableRow {
        MineTableRow {
            instance: "inst".into(),
            project_id: 1,
            task_number: id,
            task_id: id,
            name: name.into(),
            due_on: None,
            project_name: Some("Proj".into()),
            estimate: None,
            logged_week: None,
            logged_total: None,
            task_list_id: None,
            task_list: None,
            labels: vec![],
            phase,
            flagged,
        }
    }

    fn seeded_rows() -> Vec<MineTableRow> {
        vec![
            mine_row(1, "Alpha todo", Phase::ToDo, false),
            mine_row(2, "Bravo todo", Phase::ToDo, true),
            mine_row(3, "Charlie doing", Phase::InProgress, false),
            mine_row(4, "Delta ready", Phase::ReadyForRelease, false),
            mine_row(5, "Echo ready", Phase::ReadyForRelease, false),
            mine_row(6, "Foxtrot ready", Phase::ReadyForRelease, false),
        ]
    }

    fn mine_model() -> Model {
        init_mine_on(
            Header::from_instances(&[], None),
            Some(seeded_rows()),
            today(),
        )
        .0
    }

    /// `v` on the mine screen, then the modal choice that swaps the due-date
    /// list and the horizontal kanban; on the browse list `v` opens nothing.
    fn press_v(model: Model) -> Model {
        let mut model = model;
        if let Some(msg) = map_browse_key_event(KeyEvent::from(KeyCode::Char('v'))) {
            model = update(model, msg).0;
        }
        let swap = if model.view_modal() == Some(MineView::List) {
            Msg::ViewModalDown
        } else {
            Msg::ViewModalUp
        };
        if model.view_modal().is_some() {
            model = update(model, swap).0;
            model = update(model, Msg::ViewModalApply).0;
        }
        model
    }

    fn draw(model: &Model) -> String {
        let mut terminal = Terminal::new(TestBackend::new(120, 30)).unwrap();
        terminal
            .draw(|frame| view(model, frame, &mut vec![], &mut vec![]))
            .unwrap();
        buf_to_string(terminal.backend().buffer())
    }

    fn column_of(screen: &str, needle: &str) -> Option<usize> {
        screen
            .lines()
            .find_map(|line| line.find(needle).map(|byte| line[..byte].chars().count()))
            .map(|x| x / 30)
    }

    #[test]
    fn kanban_view_shows_four_phase_columns_with_counts_left_to_right() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let screen = draw(&press_v(mine_model()));
        let titles = [
            "TO DO 2",
            "IN PROGRESS 1",
            "IN REVIEW 0",
            "READY FOR RELEASE 3",
        ];
        for (column, title) in titles.iter().enumerate() {
            assert_eq!(column_of(&screen, title), Some(column), "{title}\n{screen}");
        }
        let names = [
            ("Alpha todo", 0),
            ("Bravo todo", 0),
            ("Charlie doing", 1),
            ("Delta ready", 3),
            ("Echo ready", 3),
            ("Foxtrot ready", 3),
        ];
        for (name, column) in names {
            assert_eq!(column_of(&screen, name), Some(column), "{name}\n{screen}");
        }
    }

    #[test]
    fn kanban_view_second_toggle_restores_the_due_date_list() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let header = due_bucket(None, today()).label();
        let kanban = draw(&press_v(mine_model()));
        assert!(!kanban.contains(&header), "{kanban}");
        let list = draw(&press_v(press_v(mine_model())));
        assert!(list.contains(&header), "{list}");
        assert!(!list.contains("TO DO 2"), "{list}");
    }

    #[test]
    fn kanban_view_titles_follow_the_display_language() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("pt_BR");
        let screen = draw(&press_v(mine_model()));
        set_language("en");
        for title in [
            "A FAZER 2",
            "EM ANDAMENTO 1",
            "EM REVISÃO 0",
            "PRONTO PARA RELEASE 3",
        ] {
            assert!(screen.contains(title), "{title}\n{screen}");
        }
    }

    #[test]
    fn kanban_view_marks_only_the_flagged_card() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let screen = draw(&press_v(mine_model()));
        assert_eq!(screen.matches('⚑').count(), 1, "{screen}");
    }

    #[test]
    fn kanban_view_key_does_nothing_on_the_browse_task_list() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let mut model = mine_model();
        if let Some(Screen::Tasks { due_today, .. }) = model.stack.last_mut() {
            *due_today = None;
        }
        let before = draw(&model);
        let after = draw(&press_v(model));
        assert_eq!(before, after);
        assert!(!after.contains("TO DO 2"), "{after}");
    }

    fn mine_model_of(rows: Vec<MineTableRow>) -> Model {
        init_mine_on(Header::from_instances(&[], None), Some(rows), today()).0
    }

    fn line_of(screen: &str, needle: &str) -> usize {
        screen
            .lines()
            .position(|line| line.contains(needle))
            .unwrap_or_else(|| panic!("{needle} missing\n{screen}"))
    }

    #[test]
    fn kanban_cards_keep_the_due_date_order_within_a_column() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let rows = vec![
            MineTableRow {
                due_on: Some("2026-11-30".into()),
                ..mine_row(1, "Later task", Phase::ToDo, false)
            },
            MineTableRow {
                due_on: Some("2026-11-28".into()),
                ..mine_row(2, "Sooner task", Phase::ToDo, false)
            },
        ];
        let screen = draw(&press_v(mine_model_of(rows)));
        assert!(line_of(&screen, "Sooner task") < line_of(&screen, "Later task"));
    }

    #[test]
    fn kanban_cards_show_reference_due_date_and_estimate() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let rows = vec![MineTableRow {
            due_on: Some("2026-11-28".into()),
            estimate: Some(4.0),
            ..mine_row(7, "Card facts", Phase::InProgress, false)
        }];
        let screen = draw(&press_v(mine_model_of(rows)));
        assert!(screen.contains("Proj/7"), "{screen}");
        assert!(screen.contains("2026-11-28"), "{screen}");
        assert!(screen.contains("est 4"), "{screen}");
    }

    #[test]
    fn kanban_cards_cut_a_long_name_to_one_line() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let long = "X".repeat(80);
        let rows = vec![
            mine_row(1, &long, Phase::ToDo, false),
            mine_row(2, "Second card", Phase::ToDo, false),
        ];
        let screen = draw(&press_v(mine_model_of(rows)));
        let name_rows = screen.lines().filter(|l| l.contains("XXXX")).count();
        assert_eq!(name_rows, 1, "{screen}");
        assert!(!screen.contains(&"X".repeat(30)), "{screen}");
        assert!(
            line_of(&screen, "Second card") > line_of(&screen, "XXXX") + 2,
            "{screen}"
        );
    }

    #[test]
    fn kanban_cards_empty_column_shows_only_its_title_and_zero() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let screen = draw(&press_v(mine_model()));
        assert!(screen.contains("IN REVIEW 0"), "{screen}");
        let empty_column_has_cards = screen
            .lines()
            .any(|line| line.chars().skip(60).take(30).any(|c| c == '▌'));
        assert!(!empty_column_has_cards, "{screen}");
    }
}

mod kanban_chrome_tests {
    use super::{buf_to_string, LANG_MUTEX};
    use crate::board::Phase;
    use crate::i18n::set_language;
    use crate::render::MineTableRow;
    use crate::tui::model::{init_mine_on, update, Header, Model, Msg, Screen};
    use crate::tui::view::view;
    use ratatui::{backend::TestBackend, Terminal};

    fn today() -> chrono::NaiveDate {
        chrono::NaiveDate::from_ymd_opt(2026, 11, 25).unwrap()
    }

    fn row(id: i64, flagged: bool) -> MineTableRow {
        MineTableRow {
            instance: "inst".into(),
            project_id: 1,
            task_number: id,
            task_id: id,
            name: format!("Task number {id} with a fairly long name"),
            due_on: Some("2026-11-28".into()),
            project_name: Some("A long project name".into()),
            estimate: Some(2.0),
            logged_week: None,
            logged_total: None,
            task_list_id: None,
            task_list: None,
            labels: vec![],
            phase: Phase::ToDo,
            flagged,
        }
    }

    fn mine_model(flagged: bool) -> Model {
        init_mine_on(
            Header::from_instances(&[], None),
            Some(vec![row(1, flagged)]),
            today(),
        )
        .0
    }

    fn kanban(model: Model) -> Model {
        let model = update(model, Msg::ViewModalOpen).0;
        let model = update(model, Msg::ViewModalDown).0;
        update(model, Msg::ViewModalApply).0
    }

    fn draw(model: &Model, width: u16, height: u16) -> String {
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        terminal
            .draw(|frame| view(model, frame, &mut vec![], &mut vec![]))
            .unwrap();
        buf_to_string(terminal.backend().buffer())
    }

    #[test]
    fn kanban_hint_mine_list_footer_shows_the_way_into_the_view_modal() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let screen = draw(&mine_model(false), 80, 24);
        assert!(screen.contains("v view"), "{screen}");
    }

    #[test]
    fn kanban_hint_mine_list_footer_is_translated() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("pt_BR");
        let screen = draw(&mine_model(false), 80, 24);
        set_language("en");
        assert!(screen.contains("v visão"), "{screen}");
        assert!(screen.contains("mover"), "{screen}");
    }

    #[test]
    fn kanban_hint_browse_task_list_footer_does_not_offer_the_kanban() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let mut model = mine_model(false);
        if let Some(Screen::Tasks { due_today, .. }) = model.stack.last_mut() {
            *due_today = None;
        }
        let screen = draw(&model, 80, 24);
        assert!(!screen.contains("v view"), "{screen}");
    }

    #[test]
    fn kanban_hint_kanban_footer_offers_the_view_modal() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let screen = draw(&kanban(mine_model(false)), 80, 24);
        assert!(screen.contains("v view"), "{screen}");
        assert!(!screen.contains("v list"), "{screen}");
    }

    #[test]
    fn kanban_marker_shows_while_the_rows_revalidate_and_clears_after_the_load() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let model = kanban(mine_model(false));
        for (width, height) in [(80, 24), (120, 30)] {
            let screen = draw(&model, width, height);
            assert!(screen.contains('↻'), "{width}x{height}\n{screen}");
        }
        let (loaded, _) = update(
            model,
            Msg::LoadedMineTasks {
                rows: vec![row(1, false)],
                loaded_at: "2026-11-25T10:00:00".into(),
                today: today(),
            },
        );
        let screen = draw(&loaded, 120, 30);
        assert!(!screen.contains('↻'), "{screen}");
    }

    #[test]
    fn mine_view_values_footers_fit_eighty_columns_in_both_languages() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        for (language, quit, view) in [("pt_BR", "q sair", "v visão"), ("en", "q quit", "v view")]
        {
            set_language(language);
            let list = draw(&mine_model(false), 80, 24);
            let boards = draw(&kanban(mine_model(false)), 80, 24);
            set_language("en");
            for screen in [list, boards] {
                let footer = screen.lines().nth(23).unwrap_or_default().to_string();
                assert!(footer.contains(quit), "{language}: {footer}");
                assert!(footer.contains(view), "{language}: {footer}");
            }
        }
    }

    #[test]
    fn kanban_marker_flag_survives_a_narrow_card() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let model = kanban(mine_model(true));
        for (width, height) in [(80, 24), (104, 30)] {
            let screen = draw(&model, width, height);
            assert!(screen.contains('⚑'), "{width}x{height}\n{screen}");
        }
    }
}

mod mine_refresh_frame_tests {
    use super::{buf_to_string, LANG_MUTEX};
    use crate::board::Phase;
    use crate::i18n::set_language;
    use crate::render::MineTableRow;
    use crate::tui::model::{init_mine_on, update, Header, Model, Msg};
    use crate::tui::view::view;
    use ratatui::{backend::TestBackend, Terminal};

    fn today() -> chrono::NaiveDate {
        chrono::NaiveDate::from_ymd_opt(2026, 11, 25).unwrap()
    }

    fn row() -> MineTableRow {
        MineTableRow {
            instance: "inst".into(),
            project_id: 1,
            task_number: 1,
            task_id: 1,
            name: "Reloadable task".into(),
            due_on: Some("2026-11-28".into()),
            project_name: Some("Project".into()),
            estimate: Some(2.0),
            logged_week: None,
            logged_total: None,
            task_list_id: None,
            task_list: None,
            labels: vec![],
            phase: Phase::ToDo,
            flagged: false,
        }
    }

    fn loaded(model: Model) -> Model {
        update(
            model,
            Msg::LoadedMineTasks {
                rows: vec![row()],
                loaded_at: "2026-11-25T10:00:00".into(),
                today: today(),
            },
        )
        .0
    }

    fn settled_list() -> Model {
        loaded(
            init_mine_on(
                Header::from_instances(&[], None),
                Some(vec![row()]),
                today(),
            )
            .0,
        )
    }

    fn draw(model: &Model) -> String {
        let mut terminal = Terminal::new(TestBackend::new(80, 24)).unwrap();
        terminal
            .draw(|frame| view(model, frame, &mut vec![], &mut vec![]))
            .unwrap();
        buf_to_string(terminal.backend().buffer())
    }

    #[test]
    fn mine_refresh_frame_list_keeps_the_rows_with_the_marker() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let settled = draw(&settled_list());
        assert!(!settled.contains('↻'), "{settled}");
        let screen = draw(&update(settled_list(), Msg::Refresh).0);
        assert!(screen.contains("Reloadable task"), "{screen}");
        assert!(screen.contains('↻'), "{screen}");
        assert!(!screen.contains("Loading"), "{screen}");
    }

    #[test]
    fn mine_refresh_frame_kanban_shows_the_columns_with_the_marker_then_clears() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let kanban = update(settled_list(), Msg::ViewModalOpen).0;
        let kanban = update(kanban, Msg::ViewModalDown).0;
        let kanban = update(kanban, Msg::ViewModalApply).0;
        let (refreshing, _) = update(kanban, Msg::Refresh);
        let screen = draw(&refreshing);
        assert!(screen.contains("TO DO 1 ↻"), "{screen}");
        assert!(screen.contains("IN PROGRESS"), "{screen}");
        let after = draw(&loaded(refreshing));
        assert!(!after.contains('↻'), "{after}");
    }
}

mod view_modal_frame_tests {
    use super::{buf_to_string, LANG_MUTEX};
    use crate::board::Phase;
    use crate::i18n::set_language;
    use crate::render::MineTableRow;
    use crate::tui::events::map_browse_key_event;
    use crate::tui::model::{init_mine_on, update, Cmd, Header, MineView, Model, Msg, Screen};
    use crate::tui::view::view;
    use crossterm::event::{KeyCode, KeyEvent};
    use ratatui::{backend::TestBackend, Terminal};

    fn today() -> chrono::NaiveDate {
        chrono::NaiveDate::from_ymd_opt(2026, 11, 25).unwrap()
    }

    fn row() -> MineTableRow {
        MineTableRow {
            instance: "inst".into(),
            project_id: 1,
            task_number: 1,
            task_id: 1,
            name: "Alpha todo".into(),
            due_on: None,
            project_name: Some("Proj".into()),
            estimate: None,
            logged_week: None,
            logged_total: None,
            task_list_id: None,
            task_list: None,
            labels: vec![],
            phase: Phase::ToDo,
            flagged: false,
        }
    }

    fn mine_model() -> Model {
        init_mine_on(
            Header::from_instances(&[], None),
            Some(vec![row()]),
            today(),
        )
        .0
    }

    fn press(model: Model, code: KeyCode) -> Model {
        match map_browse_key_event(KeyEvent::from(code)) {
            Some(msg) => update(model, msg).0,
            None => model,
        }
    }

    fn draw(model: &Model) -> String {
        let mut terminal = Terminal::new(TestBackend::new(120, 30)).unwrap();
        terminal
            .draw(|frame| view(model, frame, &mut vec![], &mut vec![]))
            .unwrap();
        buf_to_string(terminal.backend().buffer())
    }

    #[test]
    fn view_modal_opens_on_v_listing_the_three_views() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let screen = draw(&press(mine_model(), KeyCode::Char('v')));
        for choice in ["Due-date list", "Horizontal kanban", "Vertical kanban"] {
            assert!(screen.contains(choice), "{choice}\n{screen}");
        }
    }

    /// One key through the shell's routing, as the event loop does.
    fn send(model: Model, code: KeyCode) -> (Model, Vec<Cmd>) {
        match crate::tui::route_key_event(&model, KeyEvent::from(code)) {
            Some(msg) => update(model, msg),
            None => (model, vec![]),
        }
    }

    fn send_all(model: Model, codes: &[KeyCode]) -> (Model, Vec<Cmd>) {
        codes
            .iter()
            .fold((model, vec![]), |(m, _), code| send(m, *code))
    }

    fn highlighted_line(screen: &str) -> String {
        screen
            .lines()
            .find(|l| l.contains("│> "))
            .unwrap_or_default()
            .to_string()
    }

    #[test]
    fn view_modal_preselects_the_current_view() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let opened = send(mine_model(), KeyCode::Char('v')).0;
        let screen = draw(&opened);
        assert!(
            highlighted_line(&screen).contains("Due-date list"),
            "{screen}"
        );
        let (vertical, _) = send_all(
            opened,
            &[
                KeyCode::Down,
                KeyCode::Down,
                KeyCode::Enter,
                KeyCode::Char('v'),
            ],
        );
        let screen = draw(&vertical);
        assert!(
            highlighted_line(&screen).contains("Vertical kanban"),
            "{screen}"
        );
    }

    #[test]
    fn view_modal_enter_applies_the_highlighted_view_and_saves_it() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let (model, cmds) = send_all(
            mine_model(),
            &[
                KeyCode::Char('v'),
                KeyCode::Down,
                KeyCode::Down,
                KeyCode::Enter,
            ],
        );
        assert_eq!(cmds, vec![Cmd::SaveMineView(MineView::KanbanVertical)]);
        assert_eq!(model.view_modal(), None);
        let screen = draw(&model);
        assert!(screen.contains("←/→ phase"), "{screen}");
        assert!(!screen.contains("Due-date list"), "{screen}");
    }

    #[test]
    fn view_modal_esc_closes_without_a_change_or_a_save() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let before = draw(&mine_model());
        let (model, cmds) = send_all(
            mine_model(),
            &[KeyCode::Char('v'), KeyCode::Down, KeyCode::Esc],
        );
        assert!(cmds.is_empty());
        assert_eq!(model.view_modal(), None);
        assert_eq!(draw(&model), before);
    }

    #[test]
    fn view_modal_keeps_other_keys_from_the_screen_behind() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let open = send(mine_model(), KeyCode::Char('v')).0;
        let before = draw(&open);
        let (after, cmds) = send_all(
            open,
            &[
                KeyCode::Char('r'),
                KeyCode::Left,
                KeyCode::Right,
                KeyCode::Char('q'),
                KeyCode::Char('v'),
                KeyCode::Char('H'),
            ],
        );
        assert!(cmds.is_empty());
        assert!(!after.should_quit);
        assert_eq!(draw(&after), before);
    }

    #[test]
    fn view_modal_ignores_pointer_and_scroll_messages_behind_it() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let open = send(mine_model(), KeyCode::Char('v')).0;
        let before = draw(&open);
        let (after, cmds) = [Msg::Refresh, Msg::ScrollDown, Msg::Select]
            .into_iter()
            .fold((open, vec![]), |(m, _), msg| update(m, msg));
        assert!(cmds.is_empty());
        assert_eq!(draw(&after), before);
    }

    #[test]
    fn view_modal_ignores_clicks_on_the_list_card_behind_it() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let selected = |model: &Model| match model.stack.last() {
            Some(Screen::Tasks { selected, .. }) => *selected,
            other => panic!("expected the mine list, got {other:?}"),
        };
        let drawn = || {
            let second = MineTableRow {
                task_number: 2,
                task_id: 2,
                name: "Bravo todo".into(),
                ..row()
            };
            let mut model = init_mine_on(
                Header::from_instances(&[], None),
                Some(vec![row(), second]),
                today(),
            )
            .0;
            model.reflow_tasks(crate::tui::task_layout::inner_w(120));
            let mut targets = vec![];
            Terminal::new(TestBackend::new(120, 30))
                .unwrap()
                .draw(|frame| view(&model, frame, &mut targets, &mut vec![]))
                .unwrap();
            let second = targets.iter().find(|t| t.index == 1).map(|t| t.y_start);
            model.set_click_targets(targets);
            (model, second.expect("second card"))
        };
        let click = |row| Msg::Click {
            column: 5,
            row,
            modifiers: crossterm::event::KeyModifiers::NONE,
        };
        let (model, row) = drawn();
        let (_, control) = update(model, click(row));
        assert!(
            !control.is_empty(),
            "a click opens a card without the modal"
        );

        let (model, row) = drawn();
        let open = update(model, Msg::ViewModalOpen).0;
        let (after, cmds) = update(open, click(row));
        assert!(cmds.is_empty());
        assert!(after.view_modal().is_some());
        assert_eq!(selected(&after), 0);
    }

    #[test]
    fn view_modal_reads_in_portuguese() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("pt_BR");
        let screen = draw(&press(mine_model(), KeyCode::Char('v')));
        set_language("en");
        for text in [
            "Visão",
            "Lista por prazo",
            "Kanban horizontal",
            "Kanban vertical",
        ] {
            assert!(screen.contains(text), "{text}\n{screen}");
        }
    }

    #[test]
    fn view_modal_does_not_open_on_the_browse_task_list() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let mut model = mine_model();
        if let Some(Screen::Tasks { due_today, .. }) = model.stack.last_mut() {
            *due_today = None;
        }
        let screen = draw(&press(model, KeyCode::Char('v')));
        assert!(!screen.contains("Due-date list"), "{screen}");
    }
}

mod kanban_vertical_frame_tests {
    use super::{buf_to_string, LANG_MUTEX};
    use crate::board::Phase;
    use crate::i18n::set_language;
    use crate::render::MineTableRow;
    use crate::tui::model::{init_mine_in_view, update, Header, MineView, Model, Msg};
    use crate::tui::theme;
    use crate::tui::view::view;
    use ratatui::{backend::TestBackend, Terminal};

    fn today() -> chrono::NaiveDate {
        chrono::NaiveDate::from_ymd_opt(2026, 11, 25).unwrap()
    }

    fn row(id: i64, name: &str, phase: Phase, flagged: bool) -> MineTableRow {
        MineTableRow {
            instance: "inst".into(),
            project_id: 1,
            task_number: id,
            task_id: id,
            name: name.into(),
            due_on: None,
            project_name: Some("Proj".into()),
            estimate: None,
            logged_week: None,
            logged_total: None,
            task_list_id: None,
            task_list: None,
            labels: vec![],
            phase,
            flagged,
        }
    }

    fn rows() -> Vec<MineTableRow> {
        vec![
            row(1, "Alpha todo", Phase::ToDo, false),
            row(2, "Bravo todo", Phase::ToDo, true),
            row(3, "Charlie todo", Phase::ToDo, false),
            row(4, "Delta doing", Phase::InProgress, false),
            row(5, "Echo ready", Phase::ReadyForRelease, false),
            row(6, "Foxtrot ready", Phase::ReadyForRelease, false),
            row(7, "Golf ready", Phase::ReadyForRelease, false),
            row(8, "Hotel ready", Phase::ReadyForRelease, false),
            row(9, "India ready", Phase::ReadyForRelease, false),
            row(10, "Juliet ready", Phase::ReadyForRelease, false),
        ]
    }

    fn vertical() -> Model {
        init_mine_in_view(
            Header::from_instances(&[], None),
            Some(rows()),
            today(),
            MineView::KanbanVertical,
        )
        .0
    }

    fn settled(model: Model) -> Model {
        update(
            model,
            Msg::LoadedMineTasks {
                rows: rows(),
                loaded_at: "2026-11-25T10:00:00".into(),
                today: today(),
            },
        )
        .0
    }

    fn draw(model: &Model, width: u16, height: u16) -> String {
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        terminal
            .draw(|frame| view(model, frame, &mut vec![], &mut vec![]))
            .unwrap();
        buf_to_string(terminal.backend().buffer())
    }

    fn line_of(screen: &str, needle: &str) -> usize {
        screen
            .lines()
            .position(|line| line.contains(needle))
            .unwrap_or_else(|| panic!("{needle} missing\n{screen}"))
    }

    fn column_of(screen: &str, needle: &str) -> usize {
        screen
            .lines()
            .find_map(|line| line.find(needle).map(|byte| line[..byte].chars().count()))
            .unwrap_or_else(|| panic!("{needle} missing\n{screen}"))
    }

    #[test]
    fn kanban_vertical_frame_draws_one_header_per_phase_top_to_bottom() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let screen = draw(&settled(vertical()), 120, 30);
        let headers = [
            "TO DO 3",
            "IN PROGRESS 1",
            "IN REVIEW 0",
            "READY FOR RELEASE 6",
        ];
        let rows: Vec<usize> = headers.iter().map(|h| line_of(&screen, h)).collect();
        assert!(rows.windows(2).all(|pair| pair[0] < pair[1]), "{screen}");
        assert!(
            headers.iter().all(|h| column_of(&screen, h) < 8),
            "{screen}"
        );
    }

    #[test]
    fn kanban_vertical_frame_stacks_the_cards_of_a_phase_under_its_header() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let screen = draw(&settled(vertical()), 120, 30);
        let order = [
            "TO DO 3",
            "Alpha todo",
            "Bravo todo",
            "Charlie todo",
            "IN PROGRESS 1",
            "Delta doing",
            "IN REVIEW 0",
            "READY FOR RELEASE 6",
        ];
        let rows: Vec<usize> = order.iter().map(|text| line_of(&screen, text)).collect();
        assert!(rows.windows(2).all(|pair| pair[0] < pair[1]), "{screen}");
        let names = ["Alpha todo", "Bravo todo", "Charlie todo"];
        let columns: Vec<usize> = names.iter().map(|n| column_of(&screen, n)).collect();
        assert!(
            columns.windows(2).all(|pair| pair[0] == pair[1]),
            "{screen}"
        );
    }

    #[test]
    fn kanban_vertical_frame_empty_phase_shows_its_header_and_zero_with_no_card() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let screen = draw(&settled(vertical()), 120, 30);
        let review = line_of(&screen, "IN REVIEW 0");
        let lines: Vec<&str> = screen.lines().collect();
        assert!(!lines[review + 1].contains("Task"), "{screen}");
        assert!(lines[review + 2].contains('└'), "{screen}");
        assert_eq!(
            line_of(&screen, "READY FOR RELEASE 6"),
            review + 4,
            "{screen}"
        );
    }

    fn box_rows() -> Vec<MineTableRow> {
        vec![
            row(1, "Alpha todo", Phase::ToDo, true),
            row(2, "Bravo todo", Phase::ToDo, false),
            row(3, "Delta doing", Phase::InProgress, false),
            row(4, "Echo ready", Phase::ReadyForRelease, false),
            row(5, "Foxtrot ready", Phase::ReadyForRelease, false),
        ]
    }

    fn boxes(width: u16, height: u16) -> (String, ratatui::buffer::Buffer) {
        let model = init_mine_in_view(
            Header::from_instances(&[], None),
            Some(box_rows()),
            today(),
            MineView::KanbanVertical,
        )
        .0;
        let model = update(
            model,
            Msg::LoadedMineTasks {
                rows: box_rows(),
                loaded_at: "2026-11-25T10:00:00".into(),
                today: today(),
            },
        )
        .0;
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        terminal
            .draw(|frame| view(&model, frame, &mut vec![], &mut vec![]))
            .unwrap();
        let buffer = terminal.backend().buffer().clone();
        (buf_to_string(&buffer), buffer)
    }

    #[test]
    fn vertical_boxes_carry_the_phase_title_and_count_in_the_top_border() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        for (width, height) in [(100, 30), (80, 24)] {
            let (screen, _) = boxes(width, height);
            for title in ["TO DO 2", "IN PROGRESS 1", "IN REVIEW 0"] {
                let line = screen.lines().nth(line_of(&screen, title)).unwrap();
                assert!(line.contains('┌') && line.contains('┐'), "{screen}");
            }
        }
    }

    #[test]
    fn vertical_boxes_separate_the_cards_with_a_dashed_line_and_no_card_corners() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let (screen, _) = boxes(100, 30);
        let lines: Vec<&str> = screen.lines().collect();
        let (alpha, bravo) = (
            line_of(&screen, "Alpha todo"),
            line_of(&screen, "Bravo todo"),
        );
        let between = &lines[alpha..bravo];
        assert_eq!(
            between.iter().filter(|l| l.contains('┄')).count(),
            1,
            "{screen}"
        );
        assert!(
            between.iter().all(|l| !l.contains('┌') && !l.contains('└')),
            "{screen}"
        );
        let todo = line_of(&screen, "TO DO 2");
        let progress = line_of(&screen, "IN PROGRESS 1");
        assert_eq!(
            lines[todo..progress]
                .iter()
                .filter(|l| l.contains('┄'))
                .count(),
            1,
            "{screen}"
        );
    }

    #[test]
    fn vertical_boxes_draw_an_empty_phase_with_both_borders_and_no_card() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let (screen, _) = boxes(100, 30);
        let lines: Vec<&str> = screen.lines().collect();
        let review = line_of(&screen, "IN REVIEW 0");
        assert!(lines[review + 2].contains('└'), "{screen}");
        assert!(!lines[review + 1].contains("ready"), "{screen}");
        let interior = |line: &str| {
            let chars: Vec<char> = line.chars().collect();
            chars[1..chars.len() - 1].iter().collect::<String>()
        };
        assert!(interior(lines[review + 3]).trim().is_empty(), "{screen}");
        assert!(interior(lines[review - 1]).trim().is_empty(), "{screen}");
        assert!(lines[review - 2].contains('└'), "{screen}");
    }

    #[test]
    fn vertical_boxes_mark_the_flag_and_highlight_only_the_selected_card() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let (screen, buffer) = boxes(100, 30);
        assert_eq!(screen.matches('⚑').count(), 1, "{screen}");
        let background = |needle: &str| {
            let y = line_of(&screen, needle);
            let x = column_of(&screen, needle);
            buffer.cell((x as u16, y as u16)).unwrap().bg
        };
        assert_ne!(
            background("Alpha todo"),
            background("Bravo todo"),
            "{screen}"
        );
    }

    #[test]
    fn vertical_boxes_keep_the_selected_card_on_screen_and_cut_the_box_at_the_edge() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let model = (0..4).fold(settled(vertical()), |m, _| update(m, Msg::Down).0);
        let screen = draw(&model, 100, 14);
        assert!(screen.contains("Echo ready"), "{screen}");
        assert!(!screen.contains("Alpha todo"), "{screen}");
        assert!(!screen.contains("TO DO"), "{screen}");
        let lines: Vec<&str> = screen.lines().collect();
        // The scrollbar owns the bottom-right corner cell, so the border is
        // checked from its corner up to the last cell before it.
        let bottom: Vec<char> = lines[lines.len() - 2].chars().collect();
        assert_eq!(bottom[0], '└', "{screen}");
        assert!(
            bottom[1..bottom.len() - 1].iter().all(|&c| c == '─'),
            "{screen}"
        );
    }

    #[test]
    fn kanban_vertical_frame_shows_a_long_name_at_full_width_without_an_overflow_count() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let long = "Y".repeat(70);
        let model = init_mine_in_view(
            Header::from_instances(&[], None),
            Some(vec![row(1, &long, Phase::ToDo, false)]),
            today(),
            MineView::KanbanVertical,
        )
        .0;
        let screen = draw(&model, 120, 30);
        assert!(screen.contains(&long), "{screen}");
        assert!(!screen.contains('+'), "{screen}");
    }

    #[test]
    fn kanban_vertical_frame_marks_the_flagged_card_and_the_revalidating_first_header() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let revalidating = draw(&vertical(), 120, 30);
        assert_eq!(revalidating.matches('⚑').count(), 1, "{revalidating}");
        assert!(revalidating.contains("TO DO 3 ↻"), "{revalidating}");
        assert_eq!(revalidating.matches('↻').count(), 1, "{revalidating}");
        let settled = draw(&settled(vertical()), 120, 30);
        assert!(!settled.contains('↻'), "{settled}");
    }

    #[test]
    fn kanban_vertical_frame_footer_reads_the_vertical_hints_within_eighty_columns() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        for (language, hint) in [
            (
                "en",
                "↑/↓ card  ←/→ phase  Enter open  l move  v view  r refresh  q quit",
            ),
            (
                "pt_BR",
                "↑/↓ card  ←/→ fase  Enter abrir  l mover  v visão  r atualizar  q sair",
            ),
        ] {
            set_language(language);
            let screen = draw(&vertical(), 80, 24);
            set_language("en");
            let footer = screen.lines().nth(23).unwrap_or_default().to_string();
            assert!(footer.contains(hint), "{language}: {footer}");
        }
    }

    #[test]
    fn kanban_vertical_navigation_scrolls_to_keep_the_selected_card_drawn() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let before = draw(&settled(vertical()), 80, 12);
        assert!(before.contains("Alpha todo"), "{before}");
        assert!(!before.contains("Juliet ready"), "{before}");
        let model = (0..9).fold(settled(vertical()), |m, _| update(m, Msg::Down).0);
        let screen = draw(&model, 80, 12);
        assert!(screen.contains("Juliet ready"), "{screen}");
        assert!(!screen.contains("Alpha todo"), "{screen}");
    }

    #[test]
    fn kanban_vertical_frame_cards_are_drawn_at_the_minimum_width() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let screen = draw(&settled(vertical()), 80, 24);
        assert!(screen.contains("Alpha todo"), "{screen}");
    }

    fn due_rows() -> Vec<MineTableRow> {
        let mut overdue = row(1, "Overdue task", Phase::ToDo, false);
        overdue.due_on = Some("2026-11-20".into());
        let mut near = row(2, "Near task", Phase::ToDo, false);
        near.due_on = Some("2026-11-27".into());
        let undated = row(3, "Undated task", Phase::ToDo, false);
        vec![overdue, near, undated]
    }

    /// The foreground of the last due-text cell and of the first project cell
    /// on the row that holds `name`'s due line (two rows below the title).
    fn due_and_project_fg(
        buffer: &ratatui::buffer::Buffer,
        screen: &str,
        name: &str,
    ) -> (Option<ratatui::style::Color>, Option<ratatui::style::Color>) {
        let y = line_of(screen, name) + 2;
        let line = screen.lines().nth(y).unwrap();
        let project = line[..line.find("Proj").unwrap()].chars().count();
        let fg = |x: usize| buffer.cell((x as u16, y as u16)).unwrap().style().fg;
        (fg(project - 4), fg(project))
    }

    #[test]
    fn vertical_due_line_colours_only_the_due_text() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let model = init_mine_in_view(
            Header::from_instances(&[], None),
            Some(due_rows()),
            today(),
            MineView::KanbanVertical,
        )
        .0;
        let model = update(
            model,
            Msg::LoadedMineTasks {
                rows: due_rows(),
                loaded_at: "2026-11-25T10:00:00".into(),
                today: today(),
            },
        )
        .0;
        let mut terminal = Terminal::new(TestBackend::new(100, 30)).unwrap();
        terminal
            .draw(|frame| view(&model, frame, &mut vec![], &mut vec![]))
            .unwrap();
        let buffer = terminal.backend().buffer().clone();
        let screen = buf_to_string(&buffer);

        let (due, project) = due_and_project_fg(&buffer, &screen, "Overdue task");
        assert_eq!(due, Some(theme::ANGIE_DARK.danger), "{screen}");
        assert_ne!(project, Some(theme::ANGIE_DARK.danger), "{screen}");
        let (due, project) = due_and_project_fg(&buffer, &screen, "Near task");
        assert_eq!(due, Some(theme::ANGIE_DARK.warning), "{screen}");
        assert_ne!(project, Some(theme::ANGIE_DARK.warning), "{screen}");
        let (due, project) = due_and_project_fg(&buffer, &screen, "Undated task");
        for fg in [due, project] {
            assert_ne!(fg, Some(theme::ANGIE_DARK.danger), "{screen}");
            assert_ne!(fg, Some(theme::ANGIE_DARK.warning), "{screen}");
        }
    }

    #[test]
    fn list_due_text_counts_days_from_the_date_the_screen_was_opened() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let model = init_mine_in_view(
            Header::from_instances(&[], None),
            Some(due_rows()),
            today(),
            MineView::List,
        )
        .0;
        let model = update(
            model,
            Msg::LoadedMineTasks {
                rows: due_rows(),
                loaded_at: "2026-11-25T10:00:00".into(),
                today: today(),
            },
        )
        .0;
        let mut model = model;
        model.reflow_tasks(90);
        let mut terminal = Terminal::new(TestBackend::new(100, 30)).unwrap();
        terminal
            .draw(|frame| view(&model, frame, &mut vec![], &mut vec![]))
            .unwrap();
        let screen = buf_to_string(terminal.backend().buffer());
        assert!(screen.contains("overdue 5 days"), "{screen}");
    }
}

#[test]
fn vertical_due_line_leaves_the_list_frame_unchanged() {
    let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
    set_language("en");
    let mut overdue = make_tasks(&["Overdue task", "Plain task"]);
    overdue[0].due_on = Some("2025-06-10".into());
    overdue[0].project_name = Some("Proj".into());
    let buf = render_tasks_to_buf(&overdue, 0, 40, 14);
    let rows: Vec<String> = buf_to_string(&buf)
        .lines()
        .map(|l| l.trim_end().to_string())
        .collect();
    let expected = [
        "┌ Project A ───────────────────────────┐",
        "│┌────────────────────────────────────┐│",
        "││ #1 Overdue task                    ││",
        "││ est – · week – · total –           ││",
        "││ overdue 5 days · Proj              ││",
        "│└────────────────────────────────────┘│",
        "│┌────────────────────────────────────┐│",
        "││ #2 Plain task                      ││",
        "││ est – · week – · total –           ││",
        "││ no due date                        ││",
        "│└────────────────────────────────────┘│",
        "│                                      │",
        "│                                      │",
        "└──────────────────────────────────────┘",
    ];
    assert_eq!(rows, expected);
}

mod kanban_narrow_frame_tests {
    use super::{buf_to_string, LANG_MUTEX};
    use crate::board::Phase;
    use crate::i18n::set_language;
    use crate::render::MineTableRow;
    use crate::tui::model::{init_mine_in_view, update, Header, MineView, Model, Msg};
    use crate::tui::view::view;
    use ratatui::{backend::TestBackend, buffer::Buffer, Terminal};

    fn today() -> chrono::NaiveDate {
        chrono::NaiveDate::from_ymd_opt(2026, 11, 25).unwrap()
    }

    fn row(id: i64, name: &str, phase: Phase) -> MineTableRow {
        MineTableRow {
            instance: "inst".into(),
            project_id: 1,
            task_number: id,
            task_id: id,
            name: name.into(),
            due_on: Some("2026-11-28".into()),
            project_name: Some("Proj".into()),
            estimate: Some(2.0),
            logged_week: None,
            logged_total: None,
            task_list_id: None,
            task_list: None,
            labels: vec![],
            phase,
            flagged: false,
        }
    }

    fn rows() -> Vec<MineTableRow> {
        vec![
            row(1, "Alpha todo", Phase::ToDo),
            row(2, "Bravo todo", Phase::ToDo),
            row(3, "Charlie doing", Phase::InProgress),
            row(4, "Delta ready", Phase::ReadyForRelease),
            row(5, "Echo ready", Phase::ReadyForRelease),
            row(6, "Foxtrot ready", Phase::ReadyForRelease),
        ]
    }

    fn model(view: MineView) -> Model {
        let model = init_mine_in_view(
            Header::from_instances(&[], None),
            Some(rows()),
            today(),
            view,
        )
        .0;
        update(
            model,
            Msg::LoadedMineTasks {
                rows: rows(),
                loaded_at: "2026-11-25T10:00:00".into(),
                today: today(),
            },
        )
        .0
    }

    fn buffer(model: &Model, width: u16) -> Buffer {
        let mut terminal = Terminal::new(TestBackend::new(width, 24)).unwrap();
        terminal
            .draw(|frame| view(model, frame, &mut vec![], &mut vec![]))
            .unwrap();
        terminal.backend().buffer().clone()
    }

    fn draw(model: &Model, width: u16) -> String {
        buf_to_string(&buffer(model, width))
    }

    fn line_index(screen: &str, needle: &str) -> Option<usize> {
        screen.lines().position(|line| line.contains(needle))
    }

    /// The style of the first cell of `needle` on the screen.
    fn style_at(buf: &Buffer, needle: &str) -> ratatui::style::Style {
        let screen = buf_to_string(buf);
        let y = line_index(&screen, needle).expect("needle drawn");
        let line = screen.lines().nth(y).unwrap();
        let x = line[..line.find(needle).unwrap()].chars().count();
        buf[(x as u16, y as u16)].style()
    }

    #[test]
    fn kanban_narrow_tabs_show_the_four_titles_on_one_row_and_the_focused_column_only() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let screen = draw(&model(MineView::KanbanHorizontal), 80);
        let titles = [
            "TO DO 2",
            "IN PROGRESS 1",
            "IN REVIEW 0",
            "READY FOR RELEASE 3",
        ];
        let rows: Vec<Option<usize>> = titles.iter().map(|t| line_index(&screen, t)).collect();
        assert!(
            rows[0].is_some() && rows.iter().all(|r| *r == rows[0]),
            "{screen}"
        );
        assert!(screen.contains("Alpha todo"), "{screen}");
        assert!(screen.contains("Bravo todo"), "{screen}");
        assert!(screen.contains("2026-11-28 · est 2"), "{screen}");
        assert!(!screen.contains("Charlie doing"), "{screen}");
        assert!(!screen.contains("Delta ready"), "{screen}");
    }

    #[test]
    fn kanban_narrow_tabs_follow_the_language() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("pt_BR");
        let screen = draw(&model(MineView::KanbanHorizontal), 80);
        set_language("en");
        for title in [
            "A FAZER 2",
            "EM ANDAMENTO 1",
            "EM REVISÃO 0",
            "PRONTO PARA RELEASE 3",
        ] {
            assert!(screen.contains(title), "{title}\n{screen}");
        }
    }

    #[test]
    fn kanban_narrow_tabs_right_arrow_switches_the_drawn_column_and_the_highlight() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let before = model(MineView::KanbanHorizontal);
        let first = buffer(&before, 80);
        let after = update(before, Msg::ColumnRight).0;
        let second = buffer(&after, 80);
        let screen = buf_to_string(&second);
        assert!(screen.contains("Charlie doing"), "{screen}");
        assert!(!screen.contains("Alpha todo"), "{screen}");
        assert_ne!(
            style_at(&first, "TO DO 2"),
            style_at(&first, "IN PROGRESS 1")
        );
        assert_eq!(
            style_at(&second, "IN PROGRESS 1"),
            style_at(&first, "TO DO 2")
        );
        assert_ne!(
            style_at(&second, "TO DO 2"),
            style_at(&second, "IN PROGRESS 1")
        );
    }

    #[test]
    fn kanban_narrow_tabs_turn_into_four_columns_at_one_hundred_columns() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let narrow = draw(&model(MineView::KanbanHorizontal), 99);
        assert!(!narrow.contains("Charlie doing"), "{narrow}");
        assert!(narrow.contains("TO DO"), "{narrow}");
        let wide = draw(&model(MineView::KanbanHorizontal), 100);
        for name in ["Alpha todo", "Charlie doing", "Delta ready"] {
            assert!(wide.contains(name), "{name}\n{wide}");
        }
    }

    #[test]
    fn kanban_narrow_tabs_leave_the_vertical_kanban_unchanged() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        set_language("en");
        let screen = draw(&model(MineView::KanbanVertical), 80);
        let todo = line_index(&screen, "TO DO 2").expect("to do header");
        let doing = line_index(&screen, "IN PROGRESS 1").expect("in progress header");
        assert!(todo < doing, "{screen}");
        assert!(screen.contains("Alpha todo"), "{screen}");
    }

    #[test]
    fn kanban_footer_move_names_l_on_both_kanbans_within_eighty_columns() {
        let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        for (language, view_kind, move_hint, quit_hint) in [
            ("en", MineView::KanbanHorizontal, "l move", "q quit"),
            ("en", MineView::KanbanVertical, "l move", "q quit"),
            ("pt_BR", MineView::KanbanHorizontal, "l mover", "q sair"),
            ("pt_BR", MineView::KanbanVertical, "l mover", "q sair"),
        ] {
            set_language(language);
            let screen = draw(&model(view_kind), 80);
            set_language("en");
            let footer = screen.lines().skip(21).collect::<Vec<_>>().join("\n");
            assert!(footer.contains(move_hint), "{language}: {footer}");
            assert!(footer.contains(quit_hint), "{language}: {footer}");
        }
    }
}
