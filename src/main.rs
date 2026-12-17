mod agent_json;
mod board;
mod cli;
mod client;
mod commands;
mod config;
mod contract;
mod controller;
mod http;
mod i18n;
mod mcp;
mod models;
mod render;
mod richtext;
mod sanitize;
mod self_update;
mod store;
mod timing;
mod tui;

use clap::FromArgMatches;
use cli::{bare_no_command_action, BareNoCommandAction, Cli, Command};
use commands::{
    comment_core, current_core, current_git_branch, get_core, mine_core, setup_add, setup_language,
    setup_list, setup_remove, setup_test, setup_theme, skill_output, task_attach_core,
    task_create_core, task_set_core, time_log_core, DisplayFlags, MineOutcome, SetupAddFields,
    TaskCreateRequest, UploadReporter,
};
use std::io::IsTerminal;
use std::process;

#[tokio::main]
async fn main() {
    let program = cli::invoked_name(std::env::args().next().as_deref());
    let code = run(&program, std::env::args().skip(1).collect()).await;
    process::exit(code);
}

async fn run(program: &str, raw_argv: Vec<String>) -> i32 {
    let branch = current_git_branch();
    let argv = cli::normalize_argv(&raw_argv, branch.as_deref());

    let cli_result = cli::command_as(program)
        .try_get_matches_from(std::iter::once(program.to_owned()).chain(argv))
        .and_then(|matches| Cli::from_arg_matches(&matches));

    let cli = match cli_result {
        Ok(c) => c,
        Err(e) => {
            // clap writes the error to stderr itself; we honour its exit code.
            e.print().ok();
            // clap usage errors exit 2, other errors exit 1 — preserve the kind.
            return if e.exit_code() == 0 { 0 } else { e.exit_code() };
        }
    };

    let Some(command) = cli.command else {
        let is_tty = std::io::stdout().is_terminal() && std::io::stdin().is_terminal();
        return match bare_no_command_action(is_tty) {
            BareNoCommandAction::RunMine => {
                init_language();
                init_theme();
                let command = Command::Mine(cli::MineArgs {
                    instance: None,
                    json: false,
                    label: Vec::new(),
                    task_list: None,
                    phase: None,
                });
                self_update::with_update_notice(notice_eligible(&command), dispatch(command)).await
            }
            BareNoCommandAction::HelpExit2 => {
                cli::command_as(program).print_help().ok();
                eprintln!();
                2
            }
        };
    };

    // The update needs neither the settings store nor an instance, so it must
    // not open (and so create) the store that these two read.
    if !matches!(command, Command::SelfUpdate(_)) {
        init_language();
        init_theme();
    }

    self_update::with_update_notice(notice_eligible(&command), dispatch(command)).await
}

/// Whether this run may look up the latest release and print the update notice.
fn notice_eligible(command: &Command) -> bool {
    self_update::update_notice_eligible(
        command,
        std::io::stderr().is_terminal(),
        std::env::var("AC_NO_UPDATE_CHECK").ok().as_deref(),
    )
}

/// Read ACTIVE_COLLAB_LANG env + DB `language` setting, then call `i18n::set_language`.
/// Any error reading the DB is silently ignored (falls back to env or "en").
fn init_language() {
    let env_value = std::env::var("ACTIVE_COLLAB_LANG").ok();

    let db_value: Option<String> = (|| -> Option<String> {
        let config = config::load();
        let store = store::Store::open(&config).ok()?;
        store::settings::SettingsRepository::new(store.conn())
            .get("language", None)
            .ok()
            .flatten()
    })();

    let lang = i18n::resolve_language(env_value.as_deref(), db_value.as_deref());
    i18n::set_language(&lang);
}

/// Read ACTIVE_COLLAB_THEME env + DB `theme` setting, then apply via `tui::theme::set_active`.
/// Any error reading the DB is silently ignored (falls back to env or "angie").
fn init_theme() {
    let env_value = std::env::var("ACTIVE_COLLAB_THEME").ok();

    let db_value: Option<String> = (|| -> Option<String> {
        let config = config::load();
        let store = store::Store::open(&config).ok()?;
        store::settings::SettingsRepository::new(store.conn())
            .get("theme", None)
            .ok()
            .flatten()
    })();

    let resolved = env_value
        .as_deref()
        .or(db_value.as_deref())
        .unwrap_or("angie");
    let choice = tui::theme::theme_from_str(resolved);
    tui::theme::set_active(choice, tui::theme::Mode::Dark);
}

async fn dispatch(command: Command) -> i32 {
    match command {
        Command::Setup(opts) => dispatch_setup(opts.subcommand).await,
        Command::Get(args) => dispatch_get(args).await,
        Command::Current(args) => dispatch_current(args).await,
        Command::Mine(args) => dispatch_mine(args).await,
        Command::Browse(args) => dispatch_browse(args).await,
        Command::Comment(args) => dispatch_comment(args).await,
        Command::Time(opts) => dispatch_time(opts.subcommand).await,
        Command::Task(opts) => dispatch_task(opts.subcommand).await,
        Command::Skill(_) | Command::Mcp | Command::Schema | Command::SelfUpdate(_) => {
            dispatch_standalone(command).await
        }
    }
}

/// Print the contract as pretty JSON; it needs no store and no network.
///
/// # Returns
/// The exit code: 0 once the contract is printed, 1 when it cannot be rendered.
fn dispatch_schema() -> i32 {
    match serde_json::to_string_pretty(&contract::schema()) {
        Ok(text) => {
            println!("{text}");
            0
        }
        Err(e) => {
            render::print_error(&format!("Error rendering the contract: {e}"));
            1
        }
    }
}

/// The commands that do not run against the settings store directly: `skill`
/// and `schema` print, `mcp` serves, `self-update` replaces the binary.
/// `dispatch` routes only these four here.
async fn dispatch_standalone(command: Command) -> i32 {
    match command {
        Command::Skill(args) => dispatch_skill(args),
        Command::Schema => dispatch_schema(),
        Command::SelfUpdate(args) => self_update::run(&args).await,
        _ => mcp::serve().await,
    }
}

fn dispatch_skill(args: cli::SkillArgs) -> i32 {
    skill_output(
        args.name.as_deref(),
        &mut std::io::stdout(),
        &mut std::io::stderr(),
    )
}

async fn dispatch_setup(cmd: cli::SetupCmd) -> i32 {
    match cmd {
        cli::SetupCmd::Add(args) => dispatch_setup_add(args).await,
        cli::SetupCmd::List => dispatch_setup_list(),
        cli::SetupCmd::Remove(args) => dispatch_setup_remove(args),
        cli::SetupCmd::Test(args) => dispatch_setup_test(args).await,
        cli::SetupCmd::Language(args) => dispatch_setup_language(args),
        cli::SetupCmd::Theme(args) => dispatch_setup_theme(args),
        cli::SetupCmd::Board(args) => dispatch_setup_board(args),
    }
}

fn open_store() -> Option<store::Store> {
    commands::open_store(&mut std::io::stderr())
}

/// Shared instance+client bootstrap for get/current/comment/time, writing any
/// user-facing error to stderr. Returns `Err(exit_code)` on failure.
fn setup_instance_client(
    instance_name: Option<&str>,
) -> Result<
    (
        store::Store,
        store::instances::Instance,
        client::ActiveCollabClient,
    ),
    i32,
> {
    let ctx = commands::setup_instance_client(instance_name, &mut std::io::stderr())?;
    Ok((ctx.store, ctx.instance, ctx.client))
}

fn dispatch_setup_list() -> i32 {
    let store = match open_store() {
        Some(s) => s,
        None => return 1,
    };
    let repo = store::instances::InstanceRepository::new(store.conn());
    setup_list(&repo, &mut std::io::stdout())
}

fn dispatch_setup_remove(args: cli::RemoveArgs) -> i32 {
    let store = match open_store() {
        Some(s) => s,
        None => return 1,
    };
    let repo = store::instances::InstanceRepository::new(store.conn());
    let cache = store::cache::TaskCache::new(store.conn());
    setup_remove(
        &repo,
        &cache,
        &args.name,
        &mut std::io::stdout(),
        &mut std::io::stderr(),
    )
}

fn dispatch_setup_language(args: cli::LanguageArgs) -> i32 {
    let store = match open_store() {
        Some(s) => s,
        None => return 1,
    };
    let settings = store::settings::SettingsRepository::new(store.conn());
    setup_language(
        &settings,
        args.code.as_deref(),
        &mut std::io::stdout(),
        &mut std::io::stderr(),
    )
}

fn dispatch_setup_theme(args: cli::ThemeArgs) -> i32 {
    let store = match open_store() {
        Some(s) => s,
        None => return 1,
    };
    let settings = store::settings::SettingsRepository::new(store.conn());
    setup_theme(
        &settings,
        args.code.as_deref(),
        &mut std::io::stdout(),
        &mut std::io::stderr(),
    )
}

fn dispatch_setup_board(args: cli::BoardArgs) -> i32 {
    let Some(store) = open_store() else {
        return 1;
    };
    let settings = store::settings::SettingsRepository::new(store.conn());
    let action = match &args.action {
        None => commands::BoardAction::Show,
        Some(cli::BoardCmd::Reset) => commands::BoardAction::Reset,
        Some(cli::BoardCmd::Set(set)) => commands::BoardAction::Set {
            column: &set.column,
            lists: set.lists.as_deref(),
            labels: set.labels.as_deref(),
        },
    };
    commands::setup_board(
        &settings,
        action,
        &mut std::io::stdout(),
        &mut std::io::stderr(),
    )
}

async fn dispatch_setup_test(args: cli::TestArgs) -> i32 {
    let store = match open_store() {
        Some(s) => s,
        None => return 1,
    };
    let http = match http::Http::new() {
        Ok(h) => h,
        Err(e) => {
            render::print_error(&format!("Error building HTTP client: {e}"));
            return 1;
        }
    };
    let repo = store::instances::InstanceRepository::new(store.conn());
    setup_test(
        &repo,
        args.name.as_deref(),
        http,
        &mut std::io::stdout(),
        &mut std::io::stderr(),
    )
    .await
}

async fn dispatch_setup_add(args: cli::SetupAddArgs) -> i32 {
    let interactive = stdin_is_tty();

    let name = resolve_field(args.name, "Instance name", interactive);
    let url = resolve_field(args.url, "Base URL (https://...)", interactive);
    let email = resolve_field(args.email, "Email", interactive);

    let password = if interactive {
        rpassword::prompt_password("Password (input hidden): ").ok()
    } else {
        // Non-interactive: read from stdin line (matches Python getpass fallback)
        let mut line = String::new();
        std::io::stdin().read_line(&mut line).ok();
        let trimmed = line
            .trim_end_matches('\n')
            .trim_end_matches('\r')
            .to_owned();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed)
        }
    };

    let store = match open_store() {
        Some(s) => s,
        None => return 1,
    };
    let http = match http::Http::new() {
        Ok(h) => h,
        Err(e) => {
            render::print_error(&format!("Error building HTTP client: {e}"));
            return 1;
        }
    };
    let repo = store::instances::InstanceRepository::new(store.conn());
    setup_add(
        SetupAddFields { name, url, email },
        password,
        &repo,
        http,
        interactive,
        &mut std::io::stdout(),
        &mut std::io::stderr(),
    )
    .await
}

/// Resolve a field value: use the flag if provided, else prompt when interactive.
/// Mirrors Python `_resolve_field`.
fn resolve_field(value: Option<String>, label: &str, interactive: bool) -> Option<String> {
    if let Some(v) = value {
        if !v.is_empty() {
            return Some(v);
        }
    }
    if !interactive {
        return None;
    }
    loop {
        print!("{label}: ");
        let _ = std::io::Write::flush(&mut std::io::stdout());
        let mut input = String::new();
        match std::io::stdin().read_line(&mut input) {
            Ok(0) | Err(_) => return None,
            Ok(_) => {}
        }
        let val = input.trim().to_owned();
        if !val.is_empty() {
            return Some(val);
        }
        eprintln!("{label} cannot be empty.");
    }
}

/// True when stdin is connected to a terminal.
fn stdin_is_tty() -> bool {
    std::io::stdin().is_terminal()
}

async fn dispatch_get(args: cli::GetArgs) -> i32 {
    let (store, inst, ac_client) = match setup_instance_client(args.display.instance.as_deref()) {
        Ok(v) => v,
        Err(code) => return code,
    };
    let cache = store::cache::TaskCache::new(store.conn());
    let flags = DisplayFlags {
        json: args.display.json,
        short: args.display.short,
        refresh: args.display.refresh,
        no_comments: args.display.no_comments,
        download_attachments: args.display.download_attachments,
        attachments_dir: args.display.attachments_dir.clone(),
        no_dependencies: args.display.no_dependencies,
    };
    get_core(
        &args.ref_,
        &inst,
        &cache,
        &ac_client,
        &flags,
        &mut std::io::stdout(),
        &mut std::io::stderr(),
    )
    .await
}

async fn dispatch_current(args: cli::DisplayArgs) -> i32 {
    let branch = current_git_branch();
    let (store, inst, ac_client) = match setup_instance_client(args.instance.as_deref()) {
        Ok(v) => v,
        Err(code) => return code,
    };
    let cache = store::cache::TaskCache::new(store.conn());
    let flags = DisplayFlags {
        json: args.json,
        short: args.short,
        refresh: args.refresh,
        no_comments: args.no_comments,
        download_attachments: args.download_attachments,
        attachments_dir: args.attachments_dir.clone(),
        no_dependencies: args.no_dependencies,
    };
    current_core(
        branch.as_deref(),
        &inst,
        &cache,
        &ac_client,
        &flags,
        &mut std::io::stdout(),
        &mut std::io::stderr(),
    )
    .await
}

async fn dispatch_mine(args: cli::MineArgs) -> i32 {
    let config = config::load();
    let db_path = config.db_path.clone();
    let (store, http) = match commands::open_store_and_http(&mut std::io::stderr()) {
        Ok(pair) => pair,
        Err(code) => return code,
    };
    let repo = store::instances::InstanceRepository::new(store.conn());
    let is_tty = std::io::stdout().is_terminal() && std::io::stdin().is_terminal();

    let mapping = board::load(&store::settings::SettingsRepository::new(store.conn()));
    let filter = commands::MineFilter::new(&args.label, args.task_list.as_deref())
        .with_phase(args.phase)
        .with_mapping(mapping);
    let outcome = mine_core(
        &repo,
        &http.clone(),
        args.instance.as_deref(),
        &filter,
        args.json,
        is_tty,
        &mut std::io::stdout(),
        &mut std::io::stderr(),
    )
    .await;

    match outcome {
        MineOutcome::TuiLaunch { targets } => tui::run_mine(targets, http, db_path).await,
        MineOutcome::Done(code) => code,
    }
}

async fn dispatch_browse(args: cli::BrowseArgs) -> i32 {
    let config = config::load();
    let db_path = config.db_path.clone();
    let store = match open_store() {
        Some(s) => s,
        None => return 1,
    };
    let http = match http::Http::new() {
        Ok(h) => h,
        Err(e) => {
            render::print_error(&format!("Error building HTTP client: {e}"));
            return 1;
        }
    };
    let repo = store::instances::InstanceRepository::new(store.conn());
    let targets = match commands::load_targets(&repo, args.instance.as_deref()) {
        Ok(targets) => targets,
        Err(failure) => {
            render::print_error(&failure.message);
            return failure.code;
        }
    };
    if args.json {
        let groups = controller::tasks_by_project(db_path.clone(), &targets, &http).await;
        println!(
            "{}",
            agent_json::json_line(&agent_json::browse_output(&groups))
        );
        return 0;
    }
    tui::browse(targets, http, db_path).await
}

async fn dispatch_comment(args: cli::CommentArgs) -> i32 {
    let (_store, inst, ac_client) = match setup_instance_client(args.instance.as_deref()) {
        Ok(v) => v,
        Err(code) => return code,
    };

    let body = if let Some(msg) = args.message {
        msg
    } else if !stdin_is_tty() {
        let mut buf = String::new();
        use std::io::Read;
        std::io::stdin().read_to_string(&mut buf).ok();
        buf
    } else {
        String::new()
    };

    let branch = current_git_branch();
    comment_core(
        args.task_ref.as_deref(),
        branch.as_deref(),
        &body,
        args.html,
        &args.attach,
        &UploadReporter::silent(),
        &inst,
        &ac_client,
        args.json,
        &mut std::io::stdout(),
        &mut std::io::stderr(),
    )
    .await
}

async fn dispatch_time(cmd: cli::TimeCmd) -> i32 {
    match cmd {
        cli::TimeCmd::Log(args) => dispatch_time_log(args).await,
        cli::TimeCmd::Report(args) => dispatch_time_report(args).await,
    }
}

async fn dispatch_time_report(args: cli::TimeReportArgs) -> i32 {
    let (_store, inst, ac_client) = match setup_instance_client(args.instance.as_deref()) {
        Ok(v) => v,
        Err(code) => return code,
    };
    let out_dir = match std::env::current_dir() {
        Ok(dir) => dir,
        Err(e) => {
            render::print_error(&format!("Error reading current directory: {e}"));
            return 1;
        }
    };
    let period = match (args.period, args.start.as_deref(), args.end.as_deref()) {
        (Some(preset), _, _) => commands::ReportPeriod::Preset(match preset {
            cli::ReportPeriodArg::Month => commands::PeriodPreset::Month,
            cli::ReportPeriodArg::Fortnight => commands::PeriodPreset::Fortnight,
            cli::ReportPeriodArg::Week => commands::PeriodPreset::Week,
        }),
        (None, Some(start), Some(end)) => commands::ReportPeriod::Range { start, end },
        (None, _, _) => return 2,
    };
    let request = commands::ReportRequest {
        period,
        format: match args.format {
            cli::ReportFormatArg::Xlsx => commands::ReportFormat::Xlsx,
            cli::ReportFormatArg::Csv => commands::ReportFormat::Csv,
        },
        today: chrono::Local::now().date_naive(),
        user_id: inst.user_id,
        out_dir: &out_dir,
    };
    commands::time_report_core(
        &request,
        &ac_client,
        &mut std::io::stdout(),
        &mut std::io::stderr(),
    )
    .await
}

async fn dispatch_time_log(args: cli::TimeLogArgs) -> i32 {
    let (_store, _inst, ac_client) = match setup_instance_client(args.instance.as_deref()) {
        Ok(v) => v,
        Err(code) => return code,
    };

    let branch = current_git_branch();
    time_log_core(
        args.task_ref.as_deref(),
        branch.as_deref(),
        args.hours,
        args.date.as_deref(),
        args.summary.as_deref(),
        args.job_type.as_deref(),
        &ac_client,
        args.json,
        &mut std::io::stdout(),
        &mut std::io::stderr(),
    )
    .await
}

async fn dispatch_task(cmd: cli::TaskCmd) -> i32 {
    match cmd {
        cli::TaskCmd::Create(args) => dispatch_task_create(args).await,
        cli::TaskCmd::Set(args) => dispatch_task_set(args).await,
        cli::TaskCmd::Attach(args) => dispatch_task_attach(args).await,
    }
}

/// The description of a new task. Stdin is read only for an explicit `-`: the
/// description is optional, so a missing one must not wait on an open pipe.
fn task_body(body: Option<String>) -> std::io::Result<String> {
    match body.as_deref() {
        Some("-") => std::io::read_to_string(std::io::stdin()),
        _ => Ok(body.unwrap_or_default()),
    }
}

async fn dispatch_task_create(args: cli::TaskCreateArgs) -> i32 {
    let (_store, inst, ac_client) = match setup_instance_client(args.instance.as_deref()) {
        Ok(v) => v,
        Err(code) => return code,
    };
    let body = match task_body(args.body) {
        Ok(body) => body,
        Err(e) => {
            render::print_error(&format!("Error reading the body from stdin: {e}"));
            return 1;
        }
    };
    let request = TaskCreateRequest {
        project_id: args.project,
        name: &args.name,
        body: &body,
        html: args.html,
        list: args.list.as_deref(),
        assignee: args.assignee.as_deref(),
        estimate: args.estimate,
    };
    task_create_core(
        &request,
        &inst,
        &ac_client,
        args.json,
        &mut std::io::stdout(),
        &mut std::io::stderr(),
    )
    .await
}

async fn dispatch_task_attach(args: cli::TaskAttachArgs) -> i32 {
    let ac_client = match setup_instance_client(args.instance.as_deref()) {
        Ok((_store, _inst, client)) => client,
        Err(code) => return code,
    };
    let (mut out, mut err) = (std::io::stdout(), std::io::stderr());
    task_attach_core(
        args.task_ref.as_deref(),
        current_git_branch().as_deref(),
        &args.attach,
        &UploadReporter::silent(),
        &ac_client,
        args.json,
        &mut out,
        &mut err,
    )
    .await
}

async fn dispatch_task_set(args: cli::TaskSetArgs) -> i32 {
    let (_store, _inst, ac_client) = match setup_instance_client(args.instance.as_deref()) {
        Ok(v) => v,
        Err(code) => return code,
    };

    let branch = current_git_branch();
    task_set_core(
        args.task_ref.as_deref(),
        branch.as_deref(),
        args.status.as_deref(),
        args.assignee.as_deref(),
        args.estimate,
        args.list.as_deref(),
        &ac_client,
        args.json,
        &mut std::io::stdout(),
        &mut std::io::stderr(),
    )
    .await
}
