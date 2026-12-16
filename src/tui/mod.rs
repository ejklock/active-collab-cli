pub(crate) mod detail_geometry;
pub mod drawer;
pub mod events;
pub(crate) mod footer;
pub(crate) mod hit_test;
pub mod model;
pub mod screens;
pub(crate) mod task_layout;
pub mod theme;
pub mod view;
pub mod widgets;

pub use model::{
    init_browse, init_mine_in_view, update, ClickTarget, Cmd, DetailLoad, MineView,
    ModalButtonTarget, Model, Msg,
};
pub use view::view;

use crate::client::{CommentWriteOutcome, TaskWriteOutcome, TimeWriteOutcome};
use crate::commands::{
    export_hours_report, ExportError, ExportedReport, OwnedReportPeriod, ReportFormat,
    ReportRequest,
};
use crate::controller;
use crate::http::Http;
use crate::render::MineTableRow;
use crate::store::cache::{instances_key, TaskListCache};
use crate::store::instances::Instance;
use crossterm::{
    event::{DisableMouseCapture, EnableMouseCapture, Event},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use events::{
    map_assignee_picker_key_event, map_browse_key_event, map_browse_mouse_event,
    map_compose_key_event, map_compose_path_key_event, map_confirm_key_event,
    map_estimate_key_event, map_log_time_key_event, map_report_key_event,
    map_status_confirm_key_event, map_task_list_picker_key_event, map_view_modal_key_event,
};
use model::DownloadOutcome;
use ratatui::{backend::CrosstermBackend, Terminal};
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;
use tokio::sync::mpsc;
use tokio_stream::StreamExt as _;

/// Write `text` to the system clipboard via arboard.
///
/// Returns `Ok(())` on success. On failure (headless session, no display, etc.)
/// returns an error that the caller can degrade to a footer note — no panic.
fn write_clipboard(text: &str) -> Result<(), String> {
    arboard::Clipboard::new()
        .and_then(|mut cb| cb.set_text(text))
        .map_err(|e| e.to_string())
}

/// Heartbeat period: ~10 FPS redraw safety net for future spinners and animations.
/// Chosen to be low enough to avoid idle CPU burn while still providing timely redraws.
const FRAME_PERIOD: Duration = Duration::from_millis(100);

struct TerminalGuard {
    cleaned_up: bool,
}

impl TerminalGuard {
    fn new() -> io::Result<Self> {
        enable_raw_mode()?;
        execute!(io::stdout(), EnterAlternateScreen, EnableMouseCapture)?;
        Ok(TerminalGuard { cleaned_up: false })
    }

    fn restore(&mut self) {
        if !self.cleaned_up {
            self.cleaned_up = true;
            let _ = disable_raw_mode();
            let _ = execute!(io::stdout(), LeaveAlternateScreen, DisableMouseCapture);
        }
    }
}

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        self.restore();
    }
}

fn setup_terminal() -> io::Result<(TerminalGuard, Terminal<CrosstermBackend<io::Stdout>>)> {
    let guard = TerminalGuard::new()?;
    let backend = CrosstermBackend::new(io::stdout());
    let terminal = Terminal::new(backend)?;
    Ok((guard, terminal))
}

/// Return true when compose mode is active on the top screen.
fn compose_active(model: &Model) -> bool {
    matches!(
        model.top(),
        Some(model::Screen::Detail { overlay, .. }) if overlay.is_compose()
    )
}

/// Return true when the compose path field is open on the top screen.
fn compose_path_active(model: &Model) -> bool {
    matches!(
        model.top(),
        Some(model::Screen::Detail { overlay, .. })
            if overlay.compose().is_some_and(|cp| cp.attach.path_input.is_some())
    )
}

/// Return true when the delete-confirm modal is active on the top screen.
fn confirm_active(model: &Model) -> bool {
    matches!(
        model.top(),
        Some(model::Screen::Detail { overlay, .. }) if overlay.is_confirm()
    )
}

/// Return true when the log-time modal is active on the top screen.
fn log_time_active(model: &Model) -> bool {
    matches!(
        model.top(),
        Some(model::Screen::Detail { overlay, .. }) if overlay.is_log_time()
    )
}

/// Return true when the estimate-edit modal is active on the top screen.
fn estimate_active(model: &Model) -> bool {
    matches!(
        model.top(),
        Some(model::Screen::Detail { overlay, .. }) if overlay.is_estimate_edit()
    )
}

/// Return true when the status-confirm modal is active on the top screen.
fn status_confirm_active(model: &Model) -> bool {
    matches!(
        model.top(),
        Some(model::Screen::Detail { overlay, .. }) if overlay.is_status_confirm()
    )
}

/// Return true when the task-list picker is active on the top screen.
fn task_list_picker_active(model: &Model) -> bool {
    matches!(
        model.top(),
        Some(model::Screen::Detail { overlay, .. }) if overlay.task_list_picker().is_some()
    )
}

/// Return true when the assignee-picker modal is active on the top screen.
fn assignee_picker_active(model: &Model) -> bool {
    matches!(
        model.top(),
        Some(model::Screen::Detail { overlay, .. }) if overlay.is_assignee_picker()
    )
}

/// Map a key event to a Msg according to which modal, if any, owns the keyboard.
///
/// Key routing priority (highest first):
///   0. hours-report modal (model-level, open on any screen) — digits, `-`, Tab, Enter, Esc, arrows
///   0b. view modal (mine screen) — ↑/↓/Enter/Esc only
///   1. confirm sub-mode (delete-confirm modal open) — Enter/Esc only
///   2. compose sub-mode (comment compose open) — typed chars + Ctrl+S/Esc
///   3. log-time sub-mode (log-time modal open) — typed chars + Ctrl+S/Tab/Esc
///   4. estimate-edit sub-mode (estimate modal open) — typed chars + Ctrl+S/Esc
///   5. status-confirm sub-mode (status-confirm modal open) — Enter/Ctrl+S/Esc only
///   6. assignee-picker sub-mode (assignee-picker modal open) — j/k/Enter/Ctrl+S/Esc only
///   7. task-list picker sub-mode (task-list picker open) — same keys as the assignee picker
///   8. browse mode — navigation, shortcuts
pub(crate) fn route_key_event(model: &Model, key: crossterm::event::KeyEvent) -> Option<Msg> {
    let map = KEY_ROUTES
        .iter()
        .find(|(active, _)| active(model))
        .map_or(map_browse_key_event as KeyMapper, |(_, map)| *map);
    map(key)
}

type KeyMapper = fn(crossterm::event::KeyEvent) -> Option<Msg>;
type ModalActive = fn(&Model) -> bool;

/// The modal owners of the keyboard, each with the mapper of its keys; at most one
/// is active at a time, and no match leaves the browse map.
const KEY_ROUTES: [(ModalActive, KeyMapper); 10] = [
    (report_active, map_report_key_event),
    (view_modal_active, map_view_modal_key_event),
    (confirm_active, map_confirm_key_event),
    (compose_path_active, map_compose_path_key_event),
    (compose_active, map_compose_key_event),
    (log_time_active, map_log_time_key_event),
    (estimate_active, map_estimate_key_event),
    (status_confirm_active, map_status_confirm_key_event),
    (assignee_picker_active, map_assignee_picker_key_event),
    (task_list_picker_active, map_task_list_picker_key_event),
];

/// Return true when the hours-report modal is open (on any screen).
fn report_active(model: &Model) -> bool {
    model.report.is_some()
}

/// Return true when the view modal is open on the mine screen.
fn view_modal_active(model: &Model) -> bool {
    model.view_modal().is_some()
}

/// Handle a crossterm input event: map to a Msg, run update, and dispatch commands.
fn handle_input_event(
    ev: Event,
    model: Model,
    targets: &[Instance],
    http: &Http,
    db_path: &Path,
    tx: &mpsc::UnboundedSender<Msg>,
) -> Model {
    let msg_opt = match ev {
        Event::Key(key) => route_key_event(&model, key),
        Event::Mouse(mouse) => map_browse_mouse_event(mouse),
        _ => None,
    };
    if let Some(msg) = msg_opt {
        let (mut new_model, cmds) = update(model, msg);
        dispatch_cmds(cmds, &mut new_model, targets, http, db_path, tx.clone());
        return new_model;
    }
    model
}

/// Handle a background Msg from the channel: run update and dispatch resulting commands.
fn handle_channel_msg(
    msg: Msg,
    model: Model,
    targets: &[Instance],
    http: &Http,
    db_path: &Path,
    tx: &mpsc::UnboundedSender<Msg>,
) -> Model {
    let (mut new_model, cmds) = update(model, msg);
    dispatch_cmds(cmds, &mut new_model, targets, http, db_path, tx.clone());
    new_model
}

/// Handle a background Msg in browse context, writing the task-list snapshot after a load lands.
fn handle_channel_msg_browse(
    msg: Msg,
    model: Model,
    targets: &[Instance],
    http: &Http,
    db_path: &Path,
    tx: &mpsc::UnboundedSender<Msg>,
) -> Model {
    let is_loaded_tasks = matches!(msg, Msg::LoadedTasksByProject { .. });
    let new_model = handle_channel_msg(msg, model, targets, http, db_path, tx);
    if is_loaded_tasks {
        write_browse_snapshot(&new_model, targets, db_path);
    }
    new_model
}

/// Handle a background Msg in mine context, writing the mine snapshot after LoadedMineTasks lands.
fn handle_channel_msg_mine(
    msg: Msg,
    model: Model,
    targets: &[Instance],
    http: &Http,
    db_path: &Path,
    tx: &mpsc::UnboundedSender<Msg>,
) -> Model {
    let is_loaded_mine = matches!(
        msg,
        Msg::LoadedMineTasks { .. } | Msg::LoadedMineHours { .. }
    );
    let new_model = handle_channel_msg(msg, model, targets, http, db_path, tx);
    if is_loaded_mine {
        write_mine_snapshot(&new_model, targets, db_path);
    }
    new_model
}

/// Serialize the current Projects groups and write them to the task_list_cache.
/// Silently ignores errors so a cache write failure never crashes the TUI.
fn write_browse_snapshot(model: &Model, targets: &[Instance], db_path: &Path) {
    use crate::config::Config;
    use crate::store::Store;
    use crate::tui::model::Screen;
    let Some(Screen::Projects { groups, .. }) = model.top() else {
        return;
    };
    let Ok(list_json) = serde_json::to_string(groups) else {
        return;
    };
    let key = instances_key(targets);
    let config = Config {
        db_path: db_path.to_path_buf(),
        task_cache_ttl_hours: 24,
    };
    if let Ok(store) = Store::open(&config) {
        let _ = TaskListCache::new(store.conn()).write("browse", &key, &list_json);
    }
}

enum AppMode {
    Browse,
    Mine,
}

/// Async TEA loop driven by tokio::select! over three sources:
///   - crossterm EventStream  (keyboard / mouse input)
///   - tokio::sync::mpsc receiver  (background network results)
///   - frame heartbeat tick  (redraw safety net)
///
/// A Msg arriving on the channel updates the model and repaints on the next
/// loop iteration without requiring any input event — this is the fix for
/// "primeiro load demora".
///
/// The `mode` controls which snapshot write-back path runs after a load lands:
///   - `Browse`: writes scope="browse" after LoadedTasksByProject
///   - `Mine`: writes scope="mine" after LoadedMineTasks
async fn run_app(
    targets: Vec<Instance>,
    http: Http,
    db_path: PathBuf,
    mut model: Model,
    init_cmds: Vec<Cmd>,
    mode: AppMode,
) -> i32 {
    let (tx, mut rx) = mpsc::unbounded_channel::<Msg>();

    let (mut guard, mut terminal) = match setup_terminal() {
        Ok(t) => t,
        Err(e) => {
            eprintln!("Error initialising terminal: {e}");
            return 1;
        }
    };

    dispatch_cmds(init_cmds, &mut model, &targets, &http, &db_path, tx.clone());
    spawn_header_name_resolution(&targets, &http, &db_path, &model.header, &tx);

    let mut events = crossterm::event::EventStream::new();
    let mut heartbeat = tokio::time::interval(FRAME_PERIOD);

    loop {
        // Reflow render caches to the current terminal width before drawing.
        // Detail: 1-col border each side, so inner_width = terminal_width - 2.
        // Tasks: uses task_layout::inner_w (same formula as draw_tasks) to ensure
        // the cache is built at exactly the width the renderer will use.
        if let Ok(size) = terminal.size() {
            model.viewport = (size.width, size.height);
            model.reflow_detail(size.width.saturating_sub(2) as usize);
            model.reflow_tasks(crate::tui::task_layout::inner_w(size.width));
        }

        let mut frame_targets: Vec<ClickTarget> = Vec::new();
        let mut modal_btn_targets: Vec<ModalButtonTarget> = Vec::new();
        if let Err(e) =
            terminal.draw(|f| view(&model, f, &mut frame_targets, &mut modal_btn_targets))
        {
            guard.restore();
            eprintln!("Error drawing frame: {e}");
            return 1;
        }
        model.set_click_targets(frame_targets);
        model.set_modal_button_targets(modal_btn_targets);

        if model.should_quit {
            break;
        }

        tokio::select! {
            maybe_ev = events.next() => {
                match maybe_ev {
                    Some(Ok(ev)) => {
                        model = handle_input_event(ev, model, &targets, &http, &db_path, &tx);
                    }
                    Some(Err(e)) => {
                        guard.restore();
                        eprintln!("Error reading event: {e}");
                        return 1;
                    }
                    None => break,
                }
            }
            Some(msg) = rx.recv() => {
                model = match mode {
                    AppMode::Browse => {
                        handle_channel_msg_browse(msg, model, &targets, &http, &db_path, &tx)
                    }
                    AppMode::Mine => {
                        handle_channel_msg_mine(msg, model, &targets, &http, &db_path, &tx)
                    }
                };
            }
            _ = heartbeat.tick() => {}
        }
    }

    guard.restore();
    0
}

/// Run the browse TUI. Async — awaited directly on the main runtime.
///
/// On entry, reads a snapshot from TaskListCache and passes it as a seed so
/// the Projects list paints immediately while the revalidation fetch runs in
/// the background (SWR).  A cold cache falls back to the loading placeholder.
pub async fn browse(targets: Vec<Instance>, http: Http, db_path: PathBuf) -> i32 {
    let seed = read_browse_snapshot(&targets, &db_path);
    let header = build_header(&targets, &db_path);
    let (model, init_cmds) = init_browse(header, seed);
    run_app(targets, http, db_path, model, init_cmds, AppMode::Browse).await
}

/// Read the cached task list snapshot for the current set of instances.
/// Returns None on any error or cache miss.
fn read_browse_snapshot(
    targets: &[Instance],
    db_path: &std::path::Path,
) -> Option<Vec<model::ProjectGroup>> {
    use crate::config::Config;
    use crate::store::Store;
    const BROWSE_SNAPSHOT_MAX_AGE_SECS: i64 = 24 * 3600;
    let config = Config {
        db_path: db_path.to_path_buf(),
        task_cache_ttl_hours: 24,
    };
    let store = Store::open(&config).ok()?;
    let key = instances_key(targets);
    let list_json = TaskListCache::new(store.conn())
        .read("browse", &key, BROWSE_SNAPSHOT_MAX_AGE_SECS)
        .ok()??;
    serde_json::from_str(&list_json).ok()
}

/// Run the mine TUI.
///
/// On entry, reads the mine snapshot from TaskListCache and uses it as a seed
/// so the task list paints immediately while the revalidation fetch runs in
/// the background (SWR, scope="mine").  A cold cache falls back to the loading
/// placeholder.  The caller must NOT load the rows before this call —
/// revalidation runs inside the TUI loop via Cmd::LoadMineTasks.
pub async fn run_mine(targets: Vec<Instance>, http: Http, db_path: PathBuf) -> i32 {
    let seed = read_mine_snapshot(&targets, &db_path);
    let header = build_header(&targets, &db_path);
    let (model, init_cmds) = init_mine_in_view(
        header,
        seed,
        chrono::Local::now().date_naive(),
        stored_mine_view(&db_path),
    );
    run_app(targets, http, db_path, model, init_cmds, AppMode::Mine).await
}

const MINE_SNAPSHOT_MAX_AGE_SECS: i64 = 24 * 3600;

/// Read the cached mine task list snapshot for the current set of instances.
/// Returns None on any error or cache miss.
fn read_mine_snapshot(
    targets: &[Instance],
    db_path: &std::path::Path,
) -> Option<Vec<MineTableRow>> {
    use crate::config::Config;
    use crate::store::Store;
    let config = Config {
        db_path: db_path.to_path_buf(),
        task_cache_ttl_hours: 24,
    };
    let store = Store::open(&config).ok()?;
    let key = instances_key(targets);
    let list_json = TaskListCache::new(store.conn())
        .read("mine", &key, MINE_SNAPSHOT_MAX_AGE_SECS)
        .ok()??;
    serde_json::from_str(&list_json).ok()
}

const MINE_VIEW_KEY: &str = "mine_view";

/// Run `read` on the settings stored in the database at `db_path`; `None`
/// when the database cannot be opened.
fn with_settings<T>(
    db_path: &Path,
    read: impl FnOnce(&crate::store::settings::SettingsRepository<'_>) -> T,
) -> Option<T> {
    let config = crate::config::Config {
        db_path: db_path.to_path_buf(),
        task_cache_ttl_hours: 24,
    };
    let store = crate::store::Store::open(&config).ok()?;
    Some(read(&crate::store::settings::SettingsRepository::new(
        store.conn(),
    )))
}

/// The mine view stored in the database at `db_path`; the list when none is
/// stored or the database cannot be opened.
fn stored_mine_view(db_path: &Path) -> MineView {
    let stored = with_settings(db_path, |settings| {
        settings.get(MINE_VIEW_KEY, None).ok().flatten()
    })
    .flatten();
    MineView::from_setting(stored.as_deref())
}

/// Remember the chosen mine view in the database at `db_path`; a failure only
/// means the next launch opens in the list.
fn save_mine_view(db_path: &Path, view: MineView) {
    let _ = with_settings(db_path, |settings| {
        settings.set(MINE_VIEW_KEY, view.setting())
    });
}

/// The board mapping stored in the database at `db_path`; the built-in
/// keywords when the database cannot be opened.
fn stored_board_mapping(db_path: &Path) -> crate::board::BoardMapping {
    with_settings(db_path, crate::board::load).unwrap_or_default()
}

/// Loads the mine tasks: sends the rows as soon as the task lists arrive, then
/// the hours once their requests finish.
async fn load_mine_tasks(
    targets: Vec<Instance>,
    http: Http,
    db_path: PathBuf,
    tx: mpsc::UnboundedSender<Msg>,
) {
    let lists = crate::commands::collect_mine_task_lists(&targets, &http).await;
    let mapping = stored_board_mapping(&db_path);
    let rows =
        controller::attach_project_names(&db_path, crate::commands::mine_rows_of(&lists, &mapping));
    let loaded_at = crate::store::now_brt_iso();
    let today = chrono::Local::now().date_naive();
    let _ = tx.send(Msg::LoadedMineTasks {
        rows,
        loaded_at,
        today,
    });
    let hours = crate::commands::collect_mine_hours(&lists, &http).await;
    let _ = tx.send(Msg::LoadedMineHours { hours });
}

/// Serialize the current mine tasks and write them to the task_list_cache.
/// Silently ignores errors so a cache write failure never crashes the TUI.
fn write_mine_snapshot(model: &Model, targets: &[Instance], db_path: &Path) {
    use crate::config::Config;
    use crate::store::Store;
    use crate::tui::model::Screen;
    let Some(Screen::Tasks { tasks, .. }) = model.tasks_screen() else {
        return;
    };
    let rows: Vec<MineTableRow> = tasks
        .iter()
        .map(|t| MineTableRow {
            instance: t.instance.clone(),
            project_id: t.project_id,
            task_number: t.task_number,
            task_id: t.task_id,
            name: t.name.clone(),
            due_on: t.due_on.clone(),
            project_name: t.project_name.clone(),
            estimate: t.estimate,
            logged_week: t.logged_week,
            logged_total: t.logged_total,
            task_list_id: None,
            task_list: t.task_list.clone(),
            labels: Vec::new(),
            phase: t.phase,
            flagged: t.flagged,
        })
        .collect();
    let Ok(list_json) = serde_json::to_string(&rows) else {
        return;
    };
    let key = instances_key(targets);
    let config = Config {
        db_path: db_path.to_path_buf(),
        task_cache_ttl_hours: 24,
    };
    if let Ok(store) = Store::open(&config) {
        let _ = TaskListCache::new(store.conn()).write("mine", &key, &list_json);
    }
}

/// Resolve the cached display name for the first instance's user_id and
/// build the Header value. Pure data threading — no network call.
fn build_header(targets: &[Instance], db_path: &std::path::Path) -> model::Header {
    let name = targets.first().and_then(|inst| {
        inst.user_id.and_then(|id| {
            controller::cached_user_map(db_path, inst).and_then(|m| m.get(&id).cloned())
        })
    });
    model::Header::from_instances(targets, name)
}

struct DetailRequest {
    instance: String,
    project_id: i64,
    task_id: i64,
    refresh: bool,
}

fn dispatch_comment_write(
    cmd: Cmd,
    targets: &[Instance],
    http: &Http,
    tx: &mpsc::UnboundedSender<Msg>,
) {
    match cmd {
        Cmd::SubmitComment {
            instance,
            task_id,
            body,
            attachments,
            ..
        } => spawn_comment_write(
            targets,
            http,
            tx,
            instance,
            body,
            CommentWrite::Create {
                task_id,
                attachments,
            },
        ),
        Cmd::UpdateComment {
            instance,
            comment_id,
            body,
        } => spawn_comment_write(
            targets,
            http,
            tx,
            instance,
            body,
            CommentWrite::Update { comment_id },
        ),
        Cmd::DeleteComment {
            instance,
            comment_id,
        } => spawn_comment_write(
            targets,
            http,
            tx,
            instance,
            String::new(),
            CommentWrite::Delete { comment_id },
        ),
        _ => unreachable!("dispatch_comment_write called with non-comment Cmd"),
    }
}

fn dispatch_load(
    cmd: Cmd,
    targets: &[Instance],
    http: &Http,
    db_path: &Path,
    tx: &mpsc::UnboundedSender<Msg>,
) {
    match cmd {
        Cmd::LoadTasksByProject => {
            let targets = targets.to_vec();
            let http = http.clone();
            let tx = tx.clone();
            let db_path = db_path.to_path_buf();
            tokio::spawn(async move {
                let groups = controller::tasks_by_project(db_path, &targets, &http).await;
                let loaded_at = crate::store::now_brt_iso();
                let _ = tx.send(Msg::LoadedTasksByProject { groups, loaded_at });
            });
        }
        Cmd::LoadMineTasks => {
            let targets = targets.to_vec();
            let http = http.clone();
            let tx = tx.clone();
            let db_path = db_path.to_path_buf();
            tokio::spawn(load_mine_tasks(targets, http, db_path, tx));
        }
        Cmd::LoadDetail {
            instance,
            project_id,
            task_id,
            refresh,
        } => {
            let req = DetailRequest {
                instance,
                project_id,
                task_id,
                refresh,
            };
            spawn_load_detail(targets, http, db_path, tx, req);
        }
        Cmd::LoadTaskLists {
            instance,
            project_id,
            task_id,
        } => spawn_task_lists_read(targets, http, tx, (instance, project_id, task_id)),
        _ => unreachable!("dispatch_load called with a non-load Cmd"),
    }
}

fn dispatch_cmds(
    cmds: Vec<Cmd>,
    model: &mut Model,
    targets: &[Instance],
    http: &Http,
    db_path: &Path,
    tx: mpsc::UnboundedSender<Msg>,
) {
    for cmd in cmds {
        match cmd {
            cmd @ (Cmd::LoadTasksByProject
            | Cmd::LoadMineTasks
            | Cmd::LoadDetail { .. }
            | Cmd::LoadTaskLists { .. }) => {
                dispatch_load(cmd, targets, http, db_path, &tx);
            }
            Cmd::OpenAsset { instance, url } => {
                spawn_open_asset(targets, &tx, instance, url);
            }
            Cmd::CopyToClipboard(text) => {
                // Clipboard unavailable (headless/no display): set feedback anyway
                // so the footer note still renders; the text is simply not in clipboard.
                let _ = write_clipboard(&text);
                model.copied_feedback = true;
            }
            cmd @ (Cmd::SubmitComment { .. }
            | Cmd::UpdateComment { .. }
            | Cmd::DeleteComment { .. }) => {
                dispatch_comment_write(cmd, targets, http, &tx);
            }
            Cmd::SubmitTimeLog {
                instance,
                project_id,
                task_id,
                hours,
                summary,
            } => {
                spawn_time_write(
                    targets, http, &tx, instance, project_id, task_id, hours, summary,
                );
            }
            Cmd::SubmitTaskEdit {
                instance,
                project_id,
                task_id,
                completion,
                assignee_id,
                estimate,
                task_list_id,
            } => {
                spawn_task_edit(
                    targets,
                    http,
                    &tx,
                    instance,
                    project_id,
                    task_id,
                    completion,
                    (assignee_id, estimate, task_list_id),
                );
            }
            cmd @ (Cmd::LoadImage { .. } | Cmd::SaveMineView(_)) => dispatch_local(cmd, db_path),
            cmd @ (Cmd::ExportHoursReport { .. } | Cmd::DownloadAttachments { .. }) => {
                dispatch_file_export(cmd, targets, http, &tx);
            }
        }
    }
}

/// Run an effect that needs no network: remember the mine view, or the image
/// viewer's fetch, which is not wired so the viewer stays on its Loading
/// placeholder.
fn dispatch_local(cmd: Cmd, db_path: &Path) {
    match cmd {
        Cmd::SaveMineView(view) => save_mine_view(db_path, view),
        Cmd::LoadImage { .. } => {}
        _ => unreachable!("dispatch_local called with a non-local Cmd"),
    }
}

/// Run an effect that writes files for the user: the hours report or a task's
/// attachments.
fn dispatch_file_export(
    cmd: Cmd,
    targets: &[Instance],
    http: &Http,
    tx: &mpsc::UnboundedSender<Msg>,
) {
    match cmd {
        Cmd::ExportHoursReport {
            instance,
            period,
            format,
        } => spawn_hours_report(targets, http, tx, instance, period, format),
        Cmd::DownloadAttachments {
            instance,
            project_id,
            task_id,
            assets,
        } => spawn_attachment_download(targets, http, tx, (instance, project_id, task_id), assets),
        _ => unreachable!("dispatch_file_export called with a non-export Cmd"),
    }
}

fn spawn_header_name_resolution(
    targets: &[Instance],
    http: &Http,
    db_path: &Path,
    header: &model::Header,
    tx: &mpsc::UnboundedSender<Msg>,
) {
    if header.name.is_some() {
        return;
    }
    let Some(inst) = targets.first().cloned() else {
        return;
    };
    let Some(user_id) = inst.user_id else {
        return;
    };
    let http = http.clone();
    let db_path = db_path.to_path_buf();
    let tx = tx.clone();
    tokio::spawn(async move {
        let map = controller::refresh_user_map(db_path, inst, http).await;
        if let Some(name) = map.get(&user_id).cloned() {
            let _ = tx.send(Msg::HeaderNameResolved(name));
        }
    });
}

fn spawn_load_detail(
    targets: &[Instance],
    http: &Http,
    db_path: &Path,
    tx: &mpsc::UnboundedSender<Msg>,
    req: DetailRequest,
) {
    let inst = targets.iter().find(|t| t.name == req.instance).cloned();
    let http = http.clone();
    let db_path = db_path.to_path_buf();
    let tx = tx.clone();
    let DetailRequest {
        project_id,
        task_id,
        refresh,
        ..
    } = req;
    tokio::spawn(async move {
        let inst = match inst {
            Some(i) => i,
            None => {
                let loaded_at = crate::store::now_brt_iso();
                let _ = tx.send(Msg::LoadedDetail(DetailLoad {
                    task: serde_json::Value::Null,
                    comments: vec![],
                    assets: vec![],
                    user_map: std::collections::HashMap::new(),
                    loaded_at,
                    current_user_id: None,
                    unauthorized: false,
                }));
                return;
            }
        };

        // Phase 1: load task content and send immediately with the cached user_map
        // (or empty if none). The shell will call reflow_detail before drawing.
        let cached_map = controller::cached_user_map(&db_path, &inst).unwrap_or_default();
        let current_user_id = inst.user_id;
        let core = controller::load_task_core(
            db_path.clone(),
            inst.clone(),
            http.clone(),
            project_id,
            task_id,
            refresh,
        )
        .await;

        let loaded_at = crate::store::now_brt_iso();
        let _ = tx.send(Msg::LoadedDetail(DetailLoad {
            task: core.task.clone(),
            comments: core.comments.clone(),
            assets: core.assets.clone(),
            user_map: cached_map,
            loaded_at,
            current_user_id,
            unauthorized: core.unauthorized,
        }));

        // Phase 2: refresh user directory in the background; send UserMapResolved
        // when the fresh map is available so the assignee name fills in.
        let needs_user_refresh = controller::cached_user_map(&db_path, &inst).is_none() || refresh;
        if needs_user_refresh {
            let fresh_map = controller::refresh_user_map(db_path, inst.clone(), http).await;
            if !fresh_map.is_empty() {
                let _ = tx.send(Msg::UserMapResolved(fresh_map));
            }
        }
    });
}

fn spawn_open_asset(
    targets: &[Instance],
    tx: &mpsc::UnboundedSender<Msg>,
    instance: String,
    url: String,
) {
    let inst = targets.iter().find(|t| t.name == instance).cloned();
    let tx = tx.clone();
    tokio::spawn(async move {
        spawn_opener(inst, &url);
        let _ = tx.send(Msg::AssetActionResult);
    });
}

/// Resolve `instance` among `targets`, build its client and run `work` on a
/// spawned task; an unknown instance sends `missing` instead.
fn spawn_with_client<F, Fut>(
    targets: &[Instance],
    http: &Http,
    tx: &mpsc::UnboundedSender<Msg>,
    instance: &str,
    missing: Msg,
    work: F,
) where
    F: FnOnce(crate::client::ActiveCollabClient, mpsc::UnboundedSender<Msg>) -> Fut
        + Send
        + 'static,
    Fut: std::future::Future<Output = ()> + Send + 'static,
{
    let inst = targets.iter().find(|t| t.name == instance).cloned();
    let http = http.clone();
    let tx = tx.clone();
    tokio::spawn(async move {
        let Some(inst) = inst else {
            let _ = tx.send(missing);
            return;
        };
        work(crate::client::ActiveCollabClient::new(inst, http), tx).await;
    });
}

enum CommentWrite {
    Create {
        task_id: i64,
        attachments: Vec<std::path::PathBuf>,
    },
    Update {
        comment_id: i64,
    },
    Delete {
        comment_id: i64,
    },
}

fn spawn_comment_write(
    targets: &[Instance],
    http: &Http,
    tx: &mpsc::UnboundedSender<Msg>,
    instance: String,
    body: String,
    write: CommentWrite,
) {
    let missing = Msg::CommentMutationErr(crate::i18n::t("Failed to post comment"));
    spawn_with_client(
        targets,
        http,
        tx,
        &instance,
        missing,
        move |client, tx| async move {
            let msg = match write {
                CommentWrite::Create {
                    task_id,
                    attachments,
                } => post_comment_with_files(&client, task_id, &body, &attachments).await,
                CommentWrite::Update { comment_id } => {
                    comment_write_msg(client.update_comment(comment_id, &body).await)
                }
                CommentWrite::Delete { comment_id } => {
                    comment_write_msg(client.delete_comment(comment_id).await)
                }
            };
            let _ = tx.send(msg);
        },
    );
}

/// The message a finished comment write reports to the model.
fn comment_write_msg(outcome: anyhow::Result<CommentWriteOutcome>) -> Msg {
    match outcome {
        Ok(CommentWriteOutcome::Ok(_)) => Msg::CommentMutationOk,
        Ok(CommentWriteOutcome::Unauthorized) => Msg::AuthExpired,
        Ok(CommentWriteOutcome::Failed(_)) | Err(_) => {
            Msg::CommentMutationErr(crate::i18n::t("Failed to post comment"))
        }
    }
}

/// Upload the picked files, then post the comment carrying their codes. A
/// failed upload posts nothing and reports why.
async fn post_comment_with_files(
    client: &crate::client::ActiveCollabClient,
    task_id: i64,
    body: &str,
    attachments: &[std::path::PathBuf],
) -> Msg {
    let reporter = crate::commands::UploadReporter::silent();
    match crate::commands::upload_files(client, attachments, &reporter).await {
        Ok(uploaded) => comment_write_msg(
            client
                .create_comment(
                    task_id,
                    body,
                    crate::client::BodyFormat::Text,
                    &uploaded.codes,
                )
                .await,
        ),
        Err(crate::commands::UploadFailure::Unauthorized) => Msg::AuthExpired,
        Err(failure) => Msg::CommentMutationErr(failure.message()),
    }
}

/// Spawn the log-time write: fetch the instance's job types, resolve the default one,
/// then POST the time record and map the outcome to a `Msg`.
///
/// Errors out with `Msg::TimeMutationErr` WITHOUT calling `create_time_record` when no
/// job type can be resolved (empty or failed job-types fetch) — mirroring the CLI's
/// `time_log_core` guard so the TUI never posts a record with a missing job type.
#[allow(clippy::too_many_arguments)]
fn spawn_time_write(
    targets: &[Instance],
    http: &Http,
    tx: &mpsc::UnboundedSender<Msg>,
    instance: String,
    project_id: i64,
    task_id: i64,
    hours: f64,
    summary: Option<String>,
) {
    let missing = Msg::TimeMutationErr(crate::i18n::t("Failed to log time"));
    spawn_with_client(
        targets,
        http,
        tx,
        &instance,
        missing,
        move |client, tx| async move {
            let job_types = client.fetch_job_types().await.unwrap_or_default();
            let Some(job_type_id) = crate::client::pick_default_job_type(&job_types) else {
                let _ = tx.send(Msg::TimeMutationErr(crate::i18n::t(
                    "No job type available for this instance",
                )));
                return;
            };
            let record_date = crate::commands::time::resolve_record_date(None);
            let outcome = client
                .create_time_record(
                    project_id,
                    task_id,
                    hours,
                    &record_date,
                    job_type_id,
                    summary.as_deref(),
                )
                .await;
            match outcome {
                Ok(TimeWriteOutcome::Ok(_)) => {
                    let _ = tx.send(Msg::TimeMutationOk);
                }
                Ok(TimeWriteOutcome::Unauthorized) => {
                    let _ = tx.send(Msg::AuthExpired);
                }
                Ok(TimeWriteOutcome::Failed(_)) | Err(_) => {
                    let _ = tx.send(Msg::TimeMutationErr(crate::i18n::t("Failed to log time")));
                }
            }
        },
    );
}

/// Map a finished export to the `Msg` the modal reacts to: success carries the
/// saved path and total, a 401 is an expired session, anything else is its
/// translated message.
pub(crate) fn report_outcome_msg(outcome: Result<ExportedReport, ExportError>) -> Msg {
    match outcome {
        Ok(exported) => Msg::ReportOk {
            path: exported.path.display().to_string(),
            total: exported.total,
        },
        Err(ExportError::Unauthorized) => Msg::AuthExpired,
        Err(e) => Msg::ReportErr(e.to_string()),
    }
}

/// Spawn the hours-report export for `instance`, writing into the process's
/// current directory with today's local date, through the same function the
/// `ac time report` command uses.
fn spawn_hours_report(
    targets: &[Instance],
    http: &Http,
    tx: &mpsc::UnboundedSender<Msg>,
    instance: String,
    period: OwnedReportPeriod,
    format: ReportFormat,
) {
    let user_id = targets
        .iter()
        .find(|t| t.name == instance)
        .and_then(|t| t.user_id);
    let missing = Msg::ReportErr(crate::i18n::t("Unknown instance"));
    spawn_with_client(
        targets,
        http,
        tx,
        &instance,
        missing,
        move |client, tx| async move {
            let out_dir = match std::env::current_dir() {
                Ok(dir) => dir,
                Err(e) => {
                    let _ = tx.send(Msg::ReportErr(e.to_string()));
                    return;
                }
            };
            let request = ReportRequest {
                period: period.as_period(),
                format,
                today: chrono::Local::now().date_naive(),
                user_id,
                out_dir: &out_dir,
            };
            let outcome = export_hours_report(&request, &client).await;
            let _ = tx.send(report_outcome_msg(outcome));
        },
    );
}

/// The folder a task's attachments are saved to: `Downloads/ac-attachments/<project_id>-<task_id>`
/// under the home directory. No home directory means no destination, never a fallback path.
pub(crate) fn attachments_destination(
    home: Option<&Path>,
    project_id: i64,
    task_id: i64,
) -> Option<PathBuf> {
    home.map(|home| {
        home.join("Downloads")
            .join("ac-attachments")
            .join(format!("{project_id}-{task_id}"))
    })
}

/// Count the saved assets of a finished download. A download whose assets all
/// failed is still a finished one: each asset carries its own error.
pub(crate) fn download_summary(
    dir: PathBuf,
    results: &[controller::DownloadedAsset],
) -> DownloadOutcome {
    DownloadOutcome::Done {
        saved: results.iter().filter(|r| r.path.is_some()).count(),
        total: results.len(),
        dir,
    }
}

/// Download `assets` of one task into its folder under `home` through the same
/// function `ac get --download-attachments` uses. The outcome names the folder
/// with `home` shown as `~`, so the footer line stays short.
pub(crate) async fn download_task_outcome(
    client: &crate::client::ActiveCollabClient,
    home: Option<&Path>,
    project_id: i64,
    task_id: i64,
    assets: &[crate::render::Asset],
) -> DownloadOutcome {
    let Some(dir) = attachments_destination(home, project_id, task_id) else {
        return DownloadOutcome::Failed(crate::i18n::t("Could not find the home directory"));
    };
    let results = controller::download_task_attachments(client, assets, &dir).await;
    let shown = home.and_then(|home| dir.strip_prefix(home).ok());
    let shown = shown.map_or_else(|| dir.clone(), |rest| Path::new("~").join(rest));
    download_summary(shown, &results)
}

/// Spawn the attachment download of one task; the home directory is resolved on
/// the spawned task and one `Msg` reports the outcome.
fn spawn_attachment_download(
    targets: &[Instance],
    http: &Http,
    tx: &mpsc::UnboundedSender<Msg>,
    task_ref: (String, i64, i64),
    assets: Vec<crate::render::Asset>,
) {
    let (instance, project_id, task_id) = task_ref;
    let finished = move |instance: String, outcome| Msg::AttachmentsDownloaded {
        instance,
        project_id,
        task_id,
        outcome,
    };
    let missing = finished(
        instance.clone(),
        DownloadOutcome::Failed(crate::i18n::t("Unknown instance")),
    );
    let reply_instance = instance.clone();
    spawn_with_client(
        targets,
        http,
        tx,
        &instance,
        missing,
        move |client, tx| async move {
            let home = dirs::home_dir();
            let outcome =
                download_task_outcome(&client, home.as_deref(), project_id, task_id, &assets).await;
            let _ = tx.send(finished(reply_instance, outcome));
        },
    );
}

/// Whether a task-write step succeeded (continue on to the next step) or must stop
/// the pipeline, and with which `Msg` to report the stop.
enum TaskEditStep {
    Continue,
    Stop(Msg),
}

/// Classify one `TaskWriteOutcome` into a `TaskEditStep`, shared by every write
/// step in `spawn_task_edit` so the 2xx/401/else mapping lives in one place.
fn classify_task_edit_outcome(outcome: anyhow::Result<TaskWriteOutcome>) -> TaskEditStep {
    match outcome {
        Ok(TaskWriteOutcome::Ok(_)) => TaskEditStep::Continue,
        Ok(TaskWriteOutcome::Unauthorized) => TaskEditStep::Stop(Msg::AuthExpired),
        Ok(TaskWriteOutcome::Failed(_)) | Err(_) => {
            TaskEditStep::Stop(Msg::TaskEditErr(crate::i18n::t("Failed to update task")))
        }
    }
}

/// Read the project's task lists for the task-list picker and report them for the
/// same instance, project and task; an unknown instance or a failed read reports
/// the failure text, and a 401 asks for re-authentication and also ends the picker's
/// loading with the re-authentication text.
fn spawn_task_lists_read(
    targets: &[Instance],
    http: &Http,
    tx: &mpsc::UnboundedSender<Msg>,
    task_ref: (String, i64, i64),
) {
    let (instance, project_id, task_id) = task_ref;
    let finished = move |instance: String, lists| Msg::TaskListsLoaded {
        instance,
        project_id,
        task_id,
        lists,
    };
    let failure = crate::i18n::t("Failed to load task lists");
    let reauthentication =
        crate::i18n::t("Token invalid or revoked — run `ac setup add` to re-authenticate.");
    let missing = finished(instance.clone(), Err(failure.clone()));
    let reply_instance = instance.clone();
    spawn_with_client(
        targets,
        http,
        tx,
        &instance,
        missing,
        move |client, tx| async move {
            let msgs = match client.fetch_task_lists(project_id).await {
                Ok(crate::client::TaskListsOutcome::Ok(lists)) => vec![finished(
                    reply_instance,
                    Ok(lists.into_iter().map(|l| (l.id, l.name)).collect()),
                )],
                Ok(crate::client::TaskListsOutcome::Unauthorized) => vec![
                    Msg::AuthExpired,
                    finished(reply_instance, Err(reauthentication)),
                ],
                Ok(crate::client::TaskListsOutcome::Failed(_)) | Err(_) => {
                    vec![finished(reply_instance, Err(failure))]
                }
            };
            for msg in msgs {
                let _ = tx.send(msg);
            }
        },
    );
}

/// Spawn the task-field write: apply `set_task_completion` when `completion` is
/// given, then `update_task` when an assignee, an estimate and/or a task list are
/// given (`fields`, in that order), stopping at the first non-Ok outcome.
/// Written generally enough that a future status toggle or picker reuses it
/// unchanged (only their `Cmd::SubmitTaskEdit` fields differ).
#[allow(clippy::too_many_arguments)]
fn spawn_task_edit(
    targets: &[Instance],
    http: &Http,
    tx: &mpsc::UnboundedSender<Msg>,
    instance: String,
    project_id: i64,
    task_id: i64,
    completion: Option<bool>,
    fields: (Option<i64>, Option<f64>, Option<i64>),
) {
    let (assignee_id, estimate, task_list_id) = fields;
    let missing = Msg::TaskEditErr(crate::i18n::t("Failed to update task"));
    spawn_with_client(
        targets,
        http,
        tx,
        &instance,
        missing,
        move |client, tx| async move {
            if let Some(completed) = completion {
                let outcome = client.set_task_completion(task_id, completed).await;
                if let TaskEditStep::Stop(msg) = classify_task_edit_outcome(outcome) {
                    let _ = tx.send(msg);
                    return;
                }
            }

            if assignee_id.is_some() || estimate.is_some() || task_list_id.is_some() {
                let outcome = client
                    .update_task(project_id, task_id, assignee_id, estimate, task_list_id)
                    .await;
                if let TaskEditStep::Stop(msg) = classify_task_edit_outcome(outcome) {
                    let _ = tx.send(msg);
                    return;
                }
            }

            let _ = tx.send(Msg::TaskEditOk);
        },
    );
}

fn spawn_opener(inst: Option<Instance>, url: &str) -> String {
    let _inst = match inst {
        Some(i) => i,
        None => return crate::i18n::t("Error: instance not found"),
    };
    if let Err(e) = controller::open_asset(url) {
        return format!("{} {}", crate::i18n::t("Error:"), e);
    }
    let opener = platform_opener();
    match std::process::Command::new(opener).arg(url).spawn() {
        Ok(_) => format!("{} {}", crate::i18n::t("Downloaded:"), url),
        Err(e) => format!("{} {}", crate::i18n::t("Error:"), e),
    }
}

fn platform_opener() -> &'static str {
    if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    }
}

#[cfg(test)]
#[path = "../../tests/unit/tui_mine_snapshot.rs"]
mod mine_snapshot_tests;

#[cfg(test)]
#[path = "../../tests/unit/tui_comment_write.rs"]
mod comment_write_tests;
