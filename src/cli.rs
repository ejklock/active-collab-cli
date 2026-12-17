use crate::board::Phase;
use clap::builder::TypedValueParser;
use clap::{Args, CommandFactory, Parser, Subcommand, ValueEnum};

pub const KNOWN_COMMANDS: [&str; 13] = [
    "setup",
    "get",
    "current",
    "mine",
    "list",
    "browse",
    "comment",
    "skill",
    "time",
    "task",
    "mcp",
    "schema",
    "self-update",
];

/// Name used in help, usage, and version output when `argv[0]` is unavailable.
pub const DEFAULT_PROGRAM_NAME: &str = "active-collab";

/// The name the binary was invoked as, without directory or executable suffix.
/// The installers expose the same binary as both `active-collab` and the short
/// `ac` alias, so help and usage lines must echo whichever one the user typed.
pub fn invoked_name(argv0: Option<&str>) -> String {
    argv0
        .map(std::path::Path::new)
        .and_then(std::path::Path::file_stem)
        .map(|stem| stem.to_string_lossy().into_owned())
        .filter(|stem| !stem.is_empty())
        .unwrap_or_else(|| DEFAULT_PROGRAM_NAME.to_owned())
}

/// The clap command tree, presented under the name the user invoked, with the
/// examples of each command and the exit-code table in its help.
pub fn command_as(program: &str) -> clap::Command {
    crate::contract::document(
        Cli::command()
            .name(program.to_owned())
            .bin_name(program.to_owned()),
    )
}

/// Fetch ActiveCollab tasks from one or more configured instances.
#[derive(Parser, Debug)]
#[command(name = "active-collab", version)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Option<Command>,
}

#[derive(Subcommand, Debug)]
pub enum Command {
    /// Manage instance configuration.
    Setup(SetupOpts),
    /// Fetch and display a task.
    Get(GetArgs),
    /// Fetch the task from the current git branch.
    Current(DisplayArgs),
    /// List open tasks assigned to you.
    #[command(alias = "list")]
    Mine(MineArgs),
    /// Interactive TUI browser for your tasks.
    Browse(BrowseArgs),
    /// Post a comment to a task as the logged-in user.
    Comment(CommentArgs),
    /// Manage time tracking entries.
    Time(TimeOpts),
    /// Create a task, edit its fields or attach files to it.
    Task(TaskOpts),
    /// Print an embedded agent skill (ac skill list | ac skill <name>).
    Skill(SkillArgs),
    /// Serve the CLI as MCP tools over stdio (ac_read, ac_write, ac_download_attachments).
    Mcp,
    /// Print the machine-readable contract of this CLI: commands, flags, exit codes and output schemas.
    Schema,
    /// Replace this binary with the latest GitHub release for its platform.
    SelfUpdate(SelfUpdateArgs),
}

#[derive(Args, Debug)]
pub struct SelfUpdateArgs {
    /// Only report whether a newer release exists; download and replace nothing.
    #[arg(long)]
    pub check: bool,
    /// Print the result as one JSON line: the running version, the latest and whether it updated.
    #[arg(long)]
    pub json: bool,
}

/// Wrapper that holds the setup subcommand.
#[derive(Args, Debug)]
pub struct SetupOpts {
    #[command(subcommand)]
    pub subcommand: SetupCmd,
}

#[derive(Subcommand, Debug)]
pub enum SetupCmd {
    /// Register an ActiveCollab instance.
    Add(SetupAddArgs),
    /// List configured instances (no tokens).
    List,
    /// Remove an instance.
    Remove(RemoveArgs),
    /// Test connectivity.
    Test(TestArgs),
    /// Show or set the display language.
    Language(LanguageArgs),
    /// Show or set the color theme (angie, slate, nord).
    Theme(ThemeArgs),
    /// Show, set or reset the keywords that place tasks in board phases.
    Board(BoardArgs),
}

#[derive(Args, Debug)]
pub struct BoardArgs {
    #[command(subcommand)]
    pub action: Option<BoardCmd>,
}

#[derive(Subcommand, Debug)]
pub enum BoardCmd {
    /// Replace the list or label keywords of one column.
    Set(BoardSetArgs),
    /// Restore the built-in keywords.
    Reset,
}

#[derive(Args, Debug)]
pub struct BoardSetArgs {
    /// Column: to_do, in_progress, in_review, ready_for_release or flag.
    pub column: String,
    /// Comma-separated task list name keywords; an empty value clears them.
    #[arg(long)]
    pub lists: Option<String>,
    /// Comma-separated STATUS label keywords; an empty value clears them.
    #[arg(long)]
    pub labels: Option<String>,
}

#[derive(Args, Debug)]
pub struct SetupAddArgs {
    /// Unique name (prompted if omitted, interactive).
    #[arg(long)]
    pub name: Option<String>,
    /// Base URL, e.g. https://collab.example.com.
    #[arg(long)]
    pub url: Option<String>,
    /// Email for token exchange.
    #[arg(long)]
    pub email: Option<String>,
}

#[derive(Args, Debug)]
pub struct RemoveArgs {
    /// Name of the instance to remove.
    #[arg(long, required = true)]
    pub name: String,
}

#[derive(Args, Debug)]
pub struct TestArgs {
    /// Test only this instance.
    #[arg(long)]
    pub name: Option<String>,
}

#[derive(Args, Debug)]
pub struct LanguageArgs {
    /// Language code to set (en, pt_BR). Omit to show current.
    pub code: Option<String>,
}

#[derive(Args, Debug)]
pub struct ThemeArgs {
    /// Theme name: angie, slate, or nord. Omit to show current.
    pub code: Option<String>,
}

#[derive(Args, Debug)]
pub struct GetArgs {
    /// Task URL or PROJECT_ID/TASK_ID (e.g. 665/75159).
    #[arg(id = "ref", value_name = "REF")]
    pub ref_: String,
    #[command(flatten)]
    pub display: DisplayArgs,
}

#[derive(Args, Debug)]
pub struct DisplayArgs {
    /// Force a named instance.
    #[arg(long)]
    pub instance: Option<String>,
    /// Print PROJECT/TASK<TAB>name only.
    #[arg(long)]
    pub short: bool,
    /// Suppress comments.
    #[arg(long = "no-comments")]
    pub no_comments: bool,
    /// Print curated minified JSON for agent/LLM consumption; never launches the TUI.
    #[arg(long)]
    pub json: bool,
    /// Ignore cache and re-fetch.
    #[arg(long)]
    pub refresh: bool,
    /// Download task attachments and inline images to a local directory.
    #[arg(long)]
    pub download_attachments: bool,
    /// Destination directory for --download-attachments (defaults to a per-task temp path).
    #[arg(long, value_name = "DIR")]
    pub attachments_dir: Option<String>,
    /// With --json, skip the parents/children lookup (both print null).
    #[arg(long = "no-dependencies")]
    pub no_dependencies: bool,
}

#[derive(Args, Debug)]
pub struct MineArgs {
    /// Limit to this instance.
    #[arg(long)]
    pub instance: Option<String>,
    /// Print curated minified JSON for agent/LLM consumption; never launches the TUI.
    #[arg(long)]
    pub json: bool,
    /// Keep only tasks carrying this label (name, case-insensitive); repeat to require several.
    #[arg(long, value_name = "NAME", value_parser = non_empty_filter)]
    pub label: Vec<String>,
    /// Keep only tasks in this task list, by id (all digits) or name (case-insensitive).
    #[arg(long, value_name = "NAME|ID", value_parser = non_empty_filter)]
    pub task_list: Option<String>,
    /// Keep only tasks in this board phase.
    #[arg(long, value_name = "PHASE", value_parser = phase_parser())]
    pub phase: Option<Phase>,
}

fn phase_parser() -> impl clap::builder::TypedValueParser<Value = Phase> {
    clap::builder::PossibleValuesParser::new(Phase::ALL.map(Phase::key))
        .try_map(|key| Phase::from_key(&key).ok_or_else(|| format!("unknown phase '{key}'")))
}

fn non_empty_filter(value: &str) -> Result<String, String> {
    if value.is_empty() {
        Err("must not be empty".to_owned())
    } else {
        Ok(value.to_owned())
    }
}

#[derive(Args, Debug)]
pub struct BrowseArgs {
    /// Force a named instance.
    #[arg(long)]
    pub instance: Option<String>,
    /// Print curated minified JSON for agent/LLM consumption; never launches the TUI.
    #[arg(long)]
    pub json: bool,
}

#[derive(Args, Debug)]
pub struct CommentArgs {
    /// Task URL or PROJECT_ID/TASK_ID. When omitted, resolved from the current git branch.
    pub task_ref: Option<String>,
    /// Comment body. When omitted, the body is read from stdin.
    #[arg(short = 'm', long)]
    pub message: Option<String>,
    /// Print curated minified JSON write result for agent/LLM consumption.
    #[arg(long)]
    pub json: bool,
    /// Post the body unchanged, skipping the default plain-text-to-HTML
    /// encoding. The caller is responsible for valid markup.
    #[arg(long)]
    pub html: bool,
    /// Attach a local file to the comment; repeat for more files. With at
    /// least one file the body may be empty.
    #[arg(long, value_name = "PATH")]
    pub attach: Vec<std::path::PathBuf>,
    /// Force a named instance.
    #[arg(long)]
    pub instance: Option<String>,
}

/// Wrapper that holds the time subcommand.
#[derive(Args, Debug)]
pub struct TimeOpts {
    #[command(subcommand)]
    pub subcommand: TimeCmd,
}

#[derive(Subcommand, Debug)]
pub enum TimeCmd {
    /// Log time against a task as the logged-in user.
    Log(TimeLogArgs),
    /// Write the logged-in user's hours report for a period to an XLSX or CSV file.
    Report(TimeReportArgs),
}

/// Current period of the report, resolved from today's date.
#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum ReportPeriodArg {
    Month,
    Fortnight,
    Week,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum ReportFormatArg {
    Xlsx,
    Csv,
}

#[derive(Args, Debug)]
pub struct TimeReportArgs {
    /// First day of the period (DD-MM-YYYY).
    #[arg(long, requires = "end", conflicts_with = "period")]
    pub start: Option<String>,
    /// Last day of the period, inclusive (DD-MM-YYYY).
    #[arg(long, requires = "start", conflicts_with = "period")]
    pub end: Option<String>,
    /// Current month, fortnight (1-15 or 16-end) or ISO week.
    #[arg(long, value_enum, required_unless_present = "start")]
    pub period: Option<ReportPeriodArg>,
    /// Output file format.
    #[arg(long, value_enum, default_value = "xlsx")]
    pub format: ReportFormatArg,
    /// Force a named instance.
    #[arg(long)]
    pub instance: Option<String>,
}

#[derive(Args, Debug)]
pub struct TimeLogArgs {
    /// Task URL or PROJECT_ID/TASK_ID. When omitted, resolved from the current git branch.
    pub task_ref: Option<String>,
    /// Hours to log (must be a positive number).
    #[arg(long, required = true)]
    pub hours: f64,
    /// Record date (YYYY-MM-DD). Defaults to today.
    #[arg(long)]
    pub date: Option<String>,
    /// Free-text summary for the time record.
    #[arg(long)]
    pub summary: Option<String>,
    /// Job type id or name. Defaults to the instance's default job type.
    #[arg(long = "job-type")]
    pub job_type: Option<String>,
    /// Print curated minified JSON write result for agent/LLM consumption.
    #[arg(long)]
    pub json: bool,
    /// Force a named instance.
    #[arg(long)]
    pub instance: Option<String>,
}

/// Wrapper that holds the task subcommand.
#[derive(Args, Debug)]
pub struct TaskOpts {
    #[command(subcommand)]
    pub subcommand: TaskCmd,
}

#[derive(Subcommand, Debug)]
pub enum TaskCmd {
    /// Create a task in a project as the logged-in user.
    Create(TaskCreateArgs),
    /// Set the status, assignee, time estimate, and/or task list on a task.
    Set(TaskSetArgs),
    /// Attach local files directly to a task.
    Attach(TaskAttachArgs),
}

#[derive(Args, Debug)]
pub struct TaskCreateArgs {
    /// Numeric id of the project the task goes in.
    #[arg(long, value_name = "PROJECT_ID")]
    pub project: i64,
    /// Task name.
    #[arg(long)]
    pub name: String,
    /// Task description, as plain text; `-` reads it from stdin.
    #[arg(short = 'm', long)]
    pub body: Option<String>,
    /// Send the body unchanged, skipping the default plain-text-to-HTML
    /// encoding. The caller is responsible for valid markup.
    #[arg(long)]
    pub html: bool,
    /// Task list of the project: a numeric list id, or a list name matched exactly, ignoring case.
    #[arg(long)]
    pub list: Option<String>,
    /// Assignee: a numeric user id, or a name matched against the instance's users.
    #[arg(long)]
    pub assignee: Option<String>,
    /// Time estimate, in hours (zero or positive).
    #[arg(long)]
    pub estimate: Option<f64>,
    /// Print curated minified JSON write result for agent/LLM consumption.
    #[arg(long)]
    pub json: bool,
    /// Force a named instance.
    #[arg(long)]
    pub instance: Option<String>,
}

#[derive(Args, Debug)]
pub struct TaskAttachArgs {
    /// Task URL or PROJECT_ID/TASK_ID. When omitted, resolved from the current git branch.
    pub task_ref: Option<String>,
    /// A local file to attach; repeat for more files. All upload or none is attached.
    #[arg(long, value_name = "PATH", required = true)]
    pub attach: Vec<std::path::PathBuf>,
    /// Print curated minified JSON write result for agent/LLM consumption.
    #[arg(long)]
    pub json: bool,
    /// Force a named instance.
    #[arg(long)]
    pub instance: Option<String>,
}

#[derive(Args, Debug)]
pub struct TaskSetArgs {
    /// Task URL or PROJECT_ID/TASK_ID. When omitted, resolved from the current git branch.
    pub task_ref: Option<String>,
    /// New status: open or completed (also accepts complete/done/closed/reopen/todo).
    #[arg(long)]
    pub status: Option<String>,
    /// New assignee: a numeric user id, or a name matched against the instance's users.
    #[arg(long)]
    pub assignee: Option<String>,
    /// New time estimate, in hours (zero or positive).
    #[arg(long)]
    pub estimate: Option<f64>,
    /// Move the task to a task list of its project: a numeric list id, or a list name matched exactly, ignoring case.
    #[arg(long)]
    pub list: Option<String>,
    /// Print curated minified JSON write result for agent/LLM consumption.
    #[arg(long)]
    pub json: bool,
    /// Force a named instance.
    #[arg(long)]
    pub instance: Option<String>,
}

#[derive(Args, Debug)]
pub struct SkillArgs {
    /// Skill name, or `list`. Omit to print the single skill.
    pub name: Option<String>,
}

/// Mirror of Python `_normalize_argv`.
///
/// - A first arg that is not a known command and not a `-` flag gets `"get"` prepended.
/// - Empty argv with a branch matching `^(feature|hotfix|fix)/<pid>-<tid>$` maps to `["current"]`.
/// - Everything else passes through unchanged.
///
/// `current_branch` is injected so the function remains pure and unit-testable.
pub fn normalize_argv(argv: &[String], current_branch: Option<&str>) -> Vec<String> {
    if let Some(first) = argv.first() {
        if !first.starts_with('-') && !KNOWN_COMMANDS.contains(&first.as_str()) {
            let mut out = vec!["get".to_owned()];
            out.extend_from_slice(argv);
            return out;
        }
        return argv.to_vec();
    }

    // argv is empty
    if let Some(branch) = current_branch {
        if branch_matches_task_pattern(branch) {
            return vec!["current".to_owned()];
        }
    }

    argv.to_vec()
}

/// Return true when `branch` matches `^(feature|hotfix|fix)/\d+-\d+$`.
/// Hand-parsed to avoid pulling in the `regex` crate.
fn branch_matches_task_pattern(branch: &str) -> bool {
    let rest = if let Some(r) = branch.strip_prefix("feature/") {
        r
    } else if let Some(r) = branch.strip_prefix("hotfix/") {
        r
    } else if let Some(r) = branch.strip_prefix("fix/") {
        r
    } else {
        return false;
    };

    // rest must match \d+-\d+  (no other characters)
    let Some(dash) = rest.find('-') else {
        return false;
    };
    let (left, right) = (&rest[..dash], &rest[dash + 1..]);
    !left.is_empty()
        && !right.is_empty()
        && left.chars().all(|c| c.is_ascii_digit())
        && right.chars().all(|c| c.is_ascii_digit())
}

/// Routing decision when `ac` is invoked with no subcommand.
#[derive(Debug, PartialEq)]
pub enum BareNoCommandAction {
    RunMine,
    HelpExit2,
}

/// Pure routing function: in a full TTY session launch the personal task view;
/// in a pipe or script fall back to help output so scripts are unaffected.
pub fn bare_no_command_action(is_tty: bool) -> BareNoCommandAction {
    if is_tty {
        BareNoCommandAction::RunMine
    } else {
        BareNoCommandAction::HelpExit2
    }
}

#[cfg(test)]
#[path = "../tests/unit/cli.rs"]
mod tests;
