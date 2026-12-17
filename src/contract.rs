//! The machine-readable contract of the `ac` command line.
//!
//! The clap command tree supplies the commands, positionals and flags; the
//! `COMMANDS` table supplies what the tree cannot hold: examples, whether a
//! command changes data, what it needs from its environment and the JSON
//! Schema of its `--json` output. `ac schema` prints their union, and the same
//! table feeds the examples in `--help`, so the two cannot disagree.

use crate::agent_json::{
    BrowseOutput, CommentPosted, MineOutput, NewTask, TaskAttached, TaskOutput, TaskUpdated,
    TimeLogged, WriteOutput,
};
use crate::cli::Cli;
use crate::self_update::SelfUpdateOutput;
use clap::{Arg, Command, CommandFactory};
use schemars::generate::SchemaSettings;
use schemars::JsonSchema;
use serde_json::{json, Map, Value};

/// Name of the program in the contract, whatever name the binary was invoked as.
const NAME: &str = "ac";

/// Version of the contract format, not of the program.
const SCHEMA_VERSION: &str = "1";

/// The exit codes `ac` returns, with their stable names.
const EXIT_CODES: [(u8, &str); 3] = [(0, "SUCCESS"), (1, "ERROR"), (2, "INVALID_USAGE")];

/// What a command may need from its environment: the part of a `requires`
/// entry before the optional `:detail`.
#[cfg(test)]
const REQUIRE_KINDS: [&str; 8] = [
    "network", "fs", "keychain", "browser", "exec", "env", "gpu", "docker",
];

/// Fewest and most examples one command carries in its help.
#[cfg(test)]
const EXAMPLE_COUNTS: std::ops::RangeInclusive<usize> = 2..=4;

/// Everything about one runnable command that the clap tree does not hold.
pub struct CommandMeta {
    /// Space-separated command path, such as `task create`.
    pub path: &'static str,
    /// Copy-pasteable invocations, each starting with `ac` and the path.
    pub examples: &'static [&'static str],
    /// Whether the command changes ActiveCollab data or local configuration or files.
    pub mutating: bool,
    /// What the command needs from its environment, as `kind[:detail]`.
    pub requires: &'static [&'static str],
    /// JSON Schema of what `--json` prints; `None` while that output is untyped.
    pub output: Option<fn() -> Value>,
}

const STORE: &str = "fs";
const NETWORK: &str = "network";
const GIT: &str = "exec:git";

static COMMANDS: [CommandMeta; 23] = [
    CommandMeta {
        path: "setup add",
        examples: &[
            "ac setup add",
            "ac setup add --name work --url https://collab.example.com --email me@example.com",
        ],
        mutating: true,
        requires: &[NETWORK, STORE],
        output: None,
    },
    CommandMeta {
        path: "setup list",
        examples: &["ac setup list", "ac setup list | grep work"],
        mutating: false,
        requires: &[STORE],
        output: None,
    },
    CommandMeta {
        path: "setup remove",
        examples: &[
            "ac setup remove --name work",
            "ac setup remove --name staging && ac setup list",
        ],
        mutating: true,
        requires: &[STORE],
        output: None,
    },
    CommandMeta {
        path: "setup test",
        examples: &["ac setup test", "ac setup test --name work"],
        mutating: false,
        requires: &[NETWORK, STORE],
        output: None,
    },
    CommandMeta {
        path: "setup language",
        examples: &["ac setup language", "ac setup language pt_BR"],
        mutating: true,
        requires: &[STORE],
        output: None,
    },
    CommandMeta {
        path: "setup theme",
        examples: &["ac setup theme", "ac setup theme nord"],
        mutating: true,
        requires: &[STORE],
        output: None,
    },
    CommandMeta {
        path: "setup board",
        examples: &["ac setup board", "ac setup board > board-keywords.txt"],
        mutating: false,
        requires: &[STORE],
        output: None,
    },
    CommandMeta {
        path: "setup board set",
        examples: &[
            "ac setup board set in_progress --lists Doing,Development",
            "ac setup board set flag --labels STATUS:BLOCKED",
        ],
        mutating: true,
        requires: &[STORE],
        output: None,
    },
    CommandMeta {
        path: "setup board reset",
        examples: &[
            "ac setup board reset",
            "ac setup board reset && ac setup board",
        ],
        mutating: true,
        requires: &[STORE],
        output: None,
    },
    CommandMeta {
        path: "get",
        examples: &[
            "ac get 665/75159",
            "ac get 665/75159 --json",
            "ac get 665/75159 --json --no-dependencies --no-comments",
        ],
        mutating: false,
        requires: &[NETWORK, STORE],
        output: Some(output_schema::<TaskOutput>),
    },
    CommandMeta {
        path: "current",
        examples: &["ac current", "ac current --json"],
        mutating: false,
        requires: &[NETWORK, STORE, GIT],
        output: Some(output_schema::<TaskOutput>),
    },
    CommandMeta {
        path: "mine",
        examples: &[
            "ac mine",
            "ac mine --json",
            "ac mine --json --label \"STATUS:GO LIVE\" --phase in_progress",
        ],
        mutating: false,
        requires: &[NETWORK, STORE],
        output: Some(output_schema::<MineOutput>),
    },
    CommandMeta {
        path: "browse",
        examples: &["ac browse", "ac browse --json"],
        mutating: false,
        requires: &[NETWORK, STORE],
        output: Some(output_schema::<BrowseOutput>),
    },
    CommandMeta {
        path: "comment",
        examples: &[
            "ac comment 665/75159 -m \"Deployed to staging\"",
            "ac comment 665/75159 -m \"<p>Done</p>\" --html",
            "ac comment 665/75159 -m \"Done\" --json",
        ],
        mutating: true,
        requires: &[NETWORK, STORE, GIT],
        output: Some(output_schema::<WriteOutput<CommentPosted>>),
    },
    CommandMeta {
        path: "time log",
        examples: &[
            "ac time log 665/75159 --hours 1.5 --summary \"Code review\"",
            "ac time log --hours 2 --json",
        ],
        mutating: true,
        requires: &[NETWORK, STORE, GIT],
        output: Some(output_schema::<WriteOutput<TimeLogged>>),
    },
    CommandMeta {
        path: "time report",
        examples: &[
            "ac time report --period month",
            "ac time report --start 01-12-2026 --end 15-12-2026 --format csv",
        ],
        mutating: true,
        requires: &[NETWORK, STORE],
        output: None,
    },
    CommandMeta {
        path: "task create",
        examples: &[
            "ac task create --project 665 --name \"Fix login redirect\"",
            "ac task create --project 665 --name \"Fix login redirect\" -m \"Steps to reproduce\" --estimate 2 --json",
        ],
        mutating: true,
        requires: &[NETWORK, STORE],
        output: Some(output_schema::<WriteOutput<NewTask>>),
    },
    CommandMeta {
        path: "task set",
        examples: &[
            "ac task set 665/75159 --status completed",
            "ac task set 665/75159 --list \"Go live\" --estimate 3",
            "ac task set --assignee 12 --json",
        ],
        mutating: true,
        requires: &[NETWORK, STORE, GIT],
        output: Some(output_schema::<WriteOutput<TaskUpdated>>),
    },
    CommandMeta {
        path: "task attach",
        examples: &[
            "ac task attach 665/75159 --attach ./report.pdf",
            "ac task attach --attach a.png --attach b.png --json",
        ],
        mutating: true,
        requires: &[NETWORK, STORE, GIT],
        output: Some(output_schema::<WriteOutput<TaskAttached>>),
    },
    CommandMeta {
        path: "skill",
        examples: &["ac skill list", "ac skill active-collab"],
        mutating: false,
        requires: &[],
        output: None,
    },
    CommandMeta {
        path: "mcp",
        examples: &["ac mcp", "ac mcp 2> mcp.log"],
        mutating: true,
        requires: &[NETWORK, STORE, GIT],
        output: None,
    },
    CommandMeta {
        path: "schema",
        examples: &["ac schema", "ac schema > ac-contract.json"],
        mutating: false,
        requires: &[],
        output: None,
    },
    CommandMeta {
        path: "self-update",
        examples: &[
            "ac self-update",
            "ac self-update --check",
            "ac self-update --json",
        ],
        mutating: true,
        requires: &[NETWORK, STORE],
        output: Some(output_schema::<SelfUpdateOutput>),
    },
];

/// The metadata of the command at `path`.
///
/// # Arguments
/// * `path` - Space-separated command path, such as `setup board set`.
///
/// # Returns
/// The table entry, or `None` for a path with no entry (a parent command, the root).
pub fn meta(path: &str) -> Option<&'static CommandMeta> {
    COMMANDS.iter().find(|entry| entry.path == path)
}

/// The JSON Schema of a type as `serde` serializes it.
///
/// Subschemas are inlined and the meta-schema URL and type names are left out,
/// so a renamed Rust type is not a contract change and a consumer needs no
/// `$ref` resolution.
///
/// # Returns
/// The schema as a JSON object.
pub fn output_schema<T: JsonSchema>() -> Value {
    let settings = SchemaSettings::draft2020_12()
        .for_serialize()
        .with(|settings| {
            settings.meta_schema = None;
            settings.inline_subschemas = true;
        });
    let mut schema = settings
        .into_generator()
        .into_root_schema_for::<T>()
        .to_value();
    strip_type_names(&mut schema);
    schema
}

/// Remove the `title` that schemars derives from a Rust type name, at every depth.
/// A property that is itself called `title` holds an object, so it stays.
fn strip_type_names(schema: &mut Value) {
    match schema {
        Value::Object(map) => {
            if matches!(map.get("title"), Some(Value::String(_))) {
                map.remove("title");
            }
            map.values_mut().for_each(strip_type_names);
        }
        Value::Array(items) => items.iter_mut().for_each(strip_type_names),
        _ => {}
    }
}

/// The whole contract of the program.
///
/// # Returns
/// The `schema_version` 1 document: program name and version, exit codes,
/// global flags and one entry per runnable command.
pub fn schema() -> Value {
    let tree = Cli::command();
    let commands: Vec<Value> = runnable_commands(&tree)
        .into_iter()
        .filter_map(|(path, command)| meta(&path).map(|meta| command_entry(&path, command, meta)))
        .collect();
    let global_flags: Vec<Value> = tree
        .get_arguments()
        .filter(|arg| !is_builtin(arg))
        .map(flag_entry)
        .collect();
    let exit_codes: Map<String, Value> = EXIT_CODES
        .iter()
        .map(|(code, name)| (code.to_string(), json!(name)))
        .collect();
    json!({
        "schema_version": SCHEMA_VERSION,
        "name": NAME,
        "version": env!("CARGO_PKG_VERSION"),
        "exit_codes": exit_codes,
        "global_flags": global_flags,
        "commands": commands,
    })
}

/// Add the exit-code table to the root help and each command's examples to its long help.
///
/// # Arguments
/// * `root` - The command tree, before it is built.
///
/// # Returns
/// The same tree with the help text attached.
pub fn document(root: Command) -> Command {
    with_examples(root, "").after_help(exit_codes_help())
}

fn with_examples(command: Command, path: &str) -> Command {
    let names: Vec<String> = command
        .get_subcommands()
        .map(|sub| sub.get_name().to_owned())
        .collect();
    let command = names.iter().fold(command, |command, name| {
        let child = join_path(path, name);
        command.mut_subcommand(name, |sub| with_examples(sub, &child))
    });
    match meta(path) {
        Some(meta) => command.after_long_help(examples_help(meta.examples)),
        None => command,
    }
}

fn examples_help(examples: &[&str]) -> String {
    let lines: Vec<String> = examples
        .iter()
        .map(|example| format!("  {example}"))
        .collect();
    format!("Examples:\n{}", lines.join("\n"))
}

fn exit_codes_help() -> String {
    let lines: Vec<String> = EXIT_CODES
        .iter()
        .map(|(code, name)| format!("  {code}  {name}"))
        .collect();
    format!("Exit codes:\n{}", lines.join("\n"))
}

fn join_path(prefix: &str, name: &str) -> String {
    if prefix.is_empty() {
        name.to_owned()
    } else {
        format!("{prefix} {name}")
    }
}

/// Every command a user can run, as `(path, command)` in tree order: leaves,
/// and parents whose subcommand is optional (`setup board` shows the keywords).
fn runnable_commands(root: &Command) -> Vec<(String, &Command)> {
    let mut found = Vec::new();
    collect_runnable(root, "", &mut found);
    found
}

fn collect_runnable<'a>(parent: &'a Command, prefix: &str, found: &mut Vec<(String, &'a Command)>) {
    for sub in parent
        .get_subcommands()
        .filter(|sub| sub.get_name() != "help")
    {
        let path = join_path(prefix, sub.get_name());
        if !sub.is_subcommand_required_set() {
            found.push((path.clone(), sub));
        }
        collect_runnable(sub, &path, found);
    }
}

fn is_builtin(arg: &Arg) -> bool {
    matches!(arg.get_id().as_str(), "help" | "version")
}

fn help_text(arg: &Arg) -> String {
    arg.get_help().map(ToString::to_string).unwrap_or_default()
}

fn flag_entry(arg: &Arg) -> Value {
    json!({
        "name": arg.get_long().unwrap_or_else(|| arg.get_id().as_str()),
        "short": arg.get_short().map(String::from),
        "takes_value": arg.get_action().takes_values(),
        "required": arg.is_required_set(),
        "env": Value::Null,
        "default": arg
            .get_default_values()
            .first()
            .map(|value| value.to_string_lossy().into_owned()),
        "description": help_text(arg),
    })
}

fn positional_entry(arg: &Arg) -> Value {
    json!({
        "name": arg.get_id().as_str(),
        "required": arg.is_required_set(),
        "description": help_text(arg),
    })
}

fn command_entry(path: &str, command: &Command, meta: &CommandMeta) -> Value {
    let args: Vec<Value> = command
        .get_arguments()
        .filter(|arg| arg.is_positional())
        .map(positional_entry)
        .collect();
    let flags: Vec<Value> = command
        .get_arguments()
        .filter(|arg| !arg.is_positional() && !is_builtin(arg))
        .map(flag_entry)
        .collect();
    json!({
        "path": path,
        "summary": command.get_about().map(ToString::to_string).unwrap_or_default(),
        "mutating": meta.mutating,
        "requires": meta.requires,
        "args": args,
        "flags": flags,
        "examples": meta.examples,
        "output": meta.output.map(|schema| schema()),
    })
}

/// Problems that make `table` disagree with the runnable commands of `tree`.
///
/// # Arguments
/// * `tree` - The command tree, before it is built.
/// * `table` - The metadata entries to check against it.
///
/// # Returns
/// One message per problem; empty when every runnable path has exactly one
/// well-formed entry and no entry is left over.
#[cfg(test)]
fn check_metadata(tree: &Command, table: &[CommandMeta]) -> Vec<String> {
    let commands = runnable_commands(tree);
    let mut problems = Vec::new();
    for (path, command) in &commands {
        let mut entries = table.iter().filter(|entry| entry.path == path);
        match (entries.next(), entries.next()) {
            (None, _) => problems.push(format!("no metadata entry for `{path}`")),
            (Some(entry), None) => problems.extend(check_entry(entry, command)),
            (Some(_), Some(_)) => {
                problems.push(format!("more than one metadata entry for `{path}`"));
            }
        }
    }
    for entry in table {
        if !commands.iter().any(|(path, _)| path == entry.path) {
            problems.push(format!(
                "metadata entry `{}` matches no command",
                entry.path
            ));
        }
    }
    problems
}

#[cfg(test)]
fn check_entry(entry: &CommandMeta, command: &Command) -> Vec<String> {
    let path = entry.path;
    let mut problems = Vec::new();
    if !EXAMPLE_COUNTS.contains(&entry.examples.len()) {
        problems.push(format!(
            "`{path}` has {} examples, expected {} to {}",
            entry.examples.len(),
            EXAMPLE_COUNTS.start(),
            EXAMPLE_COUNTS.end()
        ));
    }
    let invocation = format!("{NAME} {path}");
    for example in entry.examples {
        let rest = example.strip_prefix(&invocation);
        if !rest.is_some_and(|rest| rest.is_empty() || rest.starts_with(' ')) {
            problems.push(format!(
                "example `{example}` does not start with `{invocation}`"
            ));
        }
    }
    let has_json_flag = command
        .get_arguments()
        .any(|arg| arg.get_long() == Some("json"));
    if has_json_flag
        && !entry
            .examples
            .iter()
            .any(|example| example.contains("--json"))
    {
        problems.push(format!("`{path}` has a --json flag but no example uses it"));
    }
    for requirement in entry.requires {
        let kind = requirement.split(':').next().unwrap_or_default();
        if !REQUIRE_KINDS.contains(&kind) {
            problems.push(format!("`{path}` requires unknown kind `{requirement}`"));
        }
    }
    problems
}

/// Path of a committed contract snapshot, under the repository's `contract` directory.
#[cfg(test)]
pub(crate) fn committed_path(file: &str) -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("contract")
        .join(file)
}

/// Whether the run asked to rewrite the committed snapshots (`AC_UPDATE_CONTRACT=1`).
#[cfg(test)]
pub(crate) fn update_requested() -> bool {
    std::env::var("AC_UPDATE_CONTRACT").is_ok_and(|value| value == "1")
}

/// The text of a contract snapshot file: the value as pretty JSON and one trailing newline.
#[cfg(test)]
pub(crate) fn snapshot_text(value: &Value) -> String {
    let mut text = serde_json::to_string_pretty(value).unwrap_or_default();
    text.push('\n');
    text
}

/// Compare a committed snapshot with what the code produces now.
///
/// # Arguments
/// * `path` - The committed snapshot file.
/// * `expected` - The snapshot text the code produces now.
/// * `update` - Rewrite the file instead of failing when it differs or is missing.
///
/// # Returns
/// `Ok` when the file holds `expected`, or was rewritten to.
///
/// # Errors
/// A message naming the file and `AC_UPDATE_CONTRACT=1` when the file is
/// missing, unreadable or different; a message naming the file when it cannot
/// be rewritten.
#[cfg(test)]
pub(crate) fn check_snapshot(
    path: &std::path::Path,
    expected: &str,
    update: bool,
) -> Result<(), String> {
    let committed = std::fs::read_to_string(path);
    if committed.as_deref().is_ok_and(|text| text == expected) {
        return Ok(());
    }
    if update {
        return write_snapshot(path, expected);
    }
    let reason = match committed {
        Ok(_) => "it differs from the current contract".to_owned(),
        Err(error) => format!("it cannot be read: {error}"),
    };
    Err(format!(
        "{} is out of date ({reason}); rewrite it by running the tests with AC_UPDATE_CONTRACT=1",
        path.display()
    ))
}

#[cfg(test)]
fn write_snapshot(path: &std::path::Path, text: &str) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)
            .map_err(|error| format!("cannot create {}: {error}", dir.display()))?;
    }
    std::fs::write(path, text).map_err(|error| format!("cannot write {}: {error}", path.display()))
}

#[cfg(test)]
#[path = "../tests/unit/contract.rs"]
mod tests;
