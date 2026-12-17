use super::*;
use clap::ArgAction;

const TWO_EXAMPLES: &[&str] = &["ac alpha", "ac alpha --fast"];

fn entry(path: &'static str, examples: &'static [&'static str]) -> CommandMeta {
    CommandMeta {
        path,
        examples,
        mutating: false,
        requires: &[],
        output: None,
    }
}

fn synthetic_tree() -> Command {
    Command::new("ac")
        .subcommand(Command::new("alpha"))
        .subcommand(
            Command::new("beta").arg(Arg::new("json").long("json").action(ArgAction::SetTrue)),
        )
}

fn beta_examples() -> &'static [&'static str] {
    &["ac beta", "ac beta --json"]
}

fn assert_problem(problems: &[String], expected: &str) {
    assert!(
        problems.iter().any(|problem| problem.contains(expected)),
        "expected a problem containing {expected:?}, got {problems:?}"
    );
}

#[test]
fn every_command_has_metadata_in_the_real_tree() {
    let problems = check_metadata(&Cli::command(), &COMMANDS);
    assert!(problems.is_empty(), "{problems:?}");
}

#[test]
fn every_command_has_metadata_names_a_path_missing_from_the_table() {
    let table = [entry("alpha", TWO_EXAMPLES)];
    let problems = check_metadata(&synthetic_tree(), &table);
    assert_problem(&problems, "no metadata entry for `beta`");
}

#[test]
fn every_command_has_metadata_names_an_entry_with_no_command() {
    let table = [
        entry("alpha", TWO_EXAMPLES),
        entry("beta", beta_examples()),
        entry("gamma", &["ac gamma", "ac gamma --x"]),
    ];
    let problems = check_metadata(&synthetic_tree(), &table);
    assert_problem(&problems, "metadata entry `gamma` matches no command");
}

#[test]
fn every_command_has_metadata_passes_a_complete_synthetic_table() {
    let table = [entry("alpha", TWO_EXAMPLES), entry("beta", beta_examples())];
    let problems = check_metadata(&synthetic_tree(), &table);
    assert!(problems.is_empty(), "{problems:?}");
}

#[test]
fn every_command_has_metadata_rejects_two_entries_for_one_path() {
    let table = [
        entry("alpha", TWO_EXAMPLES),
        entry("alpha", TWO_EXAMPLES),
        entry("beta", beta_examples()),
    ];
    let problems = check_metadata(&synthetic_tree(), &table);
    assert_problem(&problems, "more than one metadata entry for `alpha`");
}

#[test]
fn every_command_has_metadata_rejects_one_example_and_five_examples() {
    let one: &'static [&'static str] = &["ac alpha"];
    let five: &'static [&'static str] = &[
        "ac alpha",
        "ac alpha -a",
        "ac alpha -b",
        "ac alpha -c",
        "ac alpha -d",
    ];
    for examples in [one, five] {
        let table = [entry("alpha", examples), entry("beta", beta_examples())];
        let problems = check_metadata(&synthetic_tree(), &table);
        assert_problem(&problems, "`alpha` has");
    }
}

#[test]
fn every_command_has_metadata_accepts_two_and_four_examples() {
    let four: &'static [&'static str] = &["ac alpha", "ac alpha 1", "ac alpha 2", "ac alpha 3"];
    for examples in [TWO_EXAMPLES, four] {
        let table = [entry("alpha", examples), entry("beta", beta_examples())];
        assert_eq!(
            check_metadata(&synthetic_tree(), &table),
            Vec::<String>::new()
        );
    }
}

#[test]
fn every_command_has_metadata_rejects_an_example_of_another_command() {
    let wrong: &'static [&'static str] = &["ac alpha", "ac alphabet"];
    let table = [entry("alpha", wrong), entry("beta", beta_examples())];
    let problems = check_metadata(&synthetic_tree(), &table);
    assert_problem(
        &problems,
        "example `ac alphabet` does not start with `ac alpha`",
    );
    let unprefixed: &'static [&'static str] = &["alpha", "ac alpha"];
    let table = [entry("alpha", unprefixed), entry("beta", beta_examples())];
    let problems = check_metadata(&synthetic_tree(), &table);
    assert_problem(&problems, "example `alpha` does not start with `ac alpha`");
}

#[test]
fn every_command_has_metadata_requires_a_json_example_for_a_json_flag() {
    let without: &'static [&'static str] = &["ac beta", "ac beta --other"];
    let table = [entry("alpha", TWO_EXAMPLES), entry("beta", without)];
    let problems = check_metadata(&synthetic_tree(), &table);
    assert_problem(&problems, "`beta` has a --json flag but no example uses it");
}

#[test]
fn every_command_has_metadata_rejects_a_requires_kind_outside_the_list() {
    let mut alpha = entry("alpha", TWO_EXAMPLES);
    alpha.requires = &["network:collab.example.com", "telepathy"];
    let table = [alpha, entry("beta", beta_examples())];
    let problems = check_metadata(&synthetic_tree(), &table);
    assert_problem(&problems, "`alpha` requires unknown kind `telepathy`");
    assert_eq!(problems.len(), 1, "{problems:?}");
}

#[test]
fn every_command_has_metadata_counts_a_parent_with_an_optional_subcommand_as_runnable() {
    let optional =
        Command::new("ac").subcommand(Command::new("board").subcommand(Command::new("set")));
    let required = Command::new("ac").subcommand(
        Command::new("setup")
            .subcommand_required(true)
            .subcommand(Command::new("add")),
    );
    let set = entry("board set", &["ac board set", "ac board set -x"]);
    assert_problem(
        &check_metadata(&optional, &[set]),
        "no metadata entry for `board`",
    );
    let add = entry("setup add", &["ac setup add", "ac setup add -x"]);
    assert_eq!(check_metadata(&required, &[add]), Vec::<String>::new());
    let parent = entry("setup", &["ac setup", "ac setup -x"]);
    assert_problem(
        &check_metadata(&required, &[parent]),
        "metadata entry `setup` matches no command",
    );
}

/// Splits an example into the words `ac` receives: stops at a shell operator
/// and keeps a double-quoted run as one word.
fn example_words(example: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut current = String::new();
    let mut quoted = false;
    let mut started = false;
    for ch in example.chars() {
        match ch {
            '"' => {
                quoted = !quoted;
                started = true;
            }
            ' ' if !quoted => {
                if started {
                    words.push(std::mem::take(&mut current));
                    started = false;
                }
            }
            other => {
                current.push(other);
                started = true;
            }
        }
    }
    if started {
        words.push(current);
    }
    let end = words
        .iter()
        .position(|word| ["|", ">", "2>", "&&"].contains(&word.as_str()))
        .unwrap_or(words.len());
    words.truncate(end);
    words
}

#[test]
fn the_examples_of_every_command_parse_against_the_command_tree() {
    for entry in &COMMANDS {
        for example in entry.examples {
            let words = example_words(example);
            let parsed = crate::cli::command_as("ac").try_get_matches_from(&words);
            assert!(
                parsed.is_ok(),
                "example `{example}` does not parse: {:?}",
                parsed.err().map(|e| e.to_string())
            );
        }
    }
}

fn mentions_key(value: &Value, key: &str) -> bool {
    match value {
        Value::Object(map) => map.contains_key(key) || map.values().any(|v| mentions_key(v, key)),
        Value::Array(items) => items.iter().any(|v| mentions_key(v, key)),
        _ => false,
    }
}

fn has_json_flag(command: &Value) -> bool {
    command["flags"]
        .as_array()
        .unwrap()
        .iter()
        .any(|flag| flag["name"] == "json")
}

#[test]
fn schema_types_the_output_of_every_command_with_a_json_flag_and_leaves_the_others_null() {
    let contract = schema();
    for command in contract["commands"].as_array().unwrap() {
        let path = command["path"].as_str().unwrap();
        let typed = has_json_flag(command);
        assert_eq!(command["output"].is_object(), typed, "{path}");
        assert_eq!(command["output"].is_null(), !typed, "{path}");
    }
    let output = |path: &str| {
        contract["commands"]
            .as_array()
            .unwrap()
            .iter()
            .find(|command| command["path"] == path)
            .unwrap()["output"]
            .clone()
    };
    assert_eq!(output("get"), output("current"));
    assert_eq!(output("get")["type"], "object");
    assert!(output("get")["required"]
        .as_array()
        .unwrap()
        .contains(&json!("ref")));
    assert!(output("get")["properties"]["comments"]["items"]["properties"]["body"].is_object());
}

#[test]
fn schema_output_is_self_contained_and_free_of_rust_type_names() {
    let contract = schema();
    let get = contract["commands"]
        .as_array()
        .unwrap()
        .iter()
        .find(|command| command["path"] == "get")
        .unwrap();
    let output = &get["output"];
    for key in ["$schema", "$ref", "$defs", "title"] {
        assert!(!mentions_key(output, key), "{key} in {output}");
    }
}

fn contract_command(contract: &Value, path: &str) -> Value {
    contract["commands"]
        .as_array()
        .unwrap()
        .iter()
        .find(|command| command["path"] == path)
        .unwrap_or_else(|| panic!("no `{path}` command"))
        .clone()
}

#[test]
fn contract_records_the_owner_decisions_on_mcp_and_the_get_positional() {
    let contract = schema();

    assert_eq!(contract_command(&contract, "mcp")["mutating"], true);
    let get = contract_command(&contract, "get");
    let positionals = get["args"].as_array().unwrap();
    assert_eq!(positionals.len(), 1, "{positionals:?}");
    assert_eq!(positionals[0]["name"], "ref");
    assert_eq!(positionals[0]["required"], true);
    assert_eq!(contract_command(&contract, "current")["args"], json!([]));
}

#[test]
fn contract_records_the_owner_decisions_and_keeps_the_get_usage_text() {
    let usage = crate::cli::command_as("ac")
        .find_subcommand("get")
        .unwrap()
        .clone()
        .render_usage()
        .to_string();
    assert!(usage.contains("<REF>"), "{usage}");

    let missing = crate::cli::command_as("ac")
        .try_get_matches_from(["ac", "get"])
        .unwrap_err();
    assert_eq!(missing.exit_code(), 2);
}

#[test]
fn committed_contract_matches_the_current_contract() {
    let current = snapshot_text(&schema());
    let committed = committed_path("schema.json");
    if let Err(message) = check_snapshot(&committed, &current, update_requested()) {
        panic!("{message}");
    }
}

#[test]
fn committed_contract_matches_fails_on_a_stale_file_naming_the_switch_and_the_file() {
    let dir = tempfile::TempDir::new().unwrap();
    let path = dir.path().join("schema.json");
    std::fs::write(&path, "{\"stale\":true}\n").unwrap();

    let message = check_snapshot(&path, &snapshot_text(&schema()), false).unwrap_err();

    assert!(message.contains("AC_UPDATE_CONTRACT=1"), "{message}");
    assert!(message.contains(&path.display().to_string()), "{message}");
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        "{\"stale\":true}\n"
    );
}

#[test]
fn committed_contract_matches_fails_on_a_missing_file_with_the_same_message() {
    let dir = tempfile::TempDir::new().unwrap();
    let path = dir.path().join("contract").join("schema.json");

    let message = check_snapshot(&path, &snapshot_text(&schema()), false).unwrap_err();

    assert!(message.contains("AC_UPDATE_CONTRACT=1"), "{message}");
    assert!(message.contains(&path.display().to_string()), "{message}");
    assert!(!path.exists());
}

#[test]
fn committed_contract_matches_rewrites_a_stale_or_missing_file_when_updating() {
    let dir = tempfile::TempDir::new().unwrap();
    let stale = dir.path().join("stale.json");
    std::fs::write(&stale, "old\n").unwrap();
    let missing = dir.path().join("new").join("schema.json");
    let current = snapshot_text(&schema());

    check_snapshot(&stale, &current, true).unwrap();
    check_snapshot(&missing, &current, true).unwrap();

    for path in [&stale, &missing] {
        let written = std::fs::read_to_string(path).unwrap();
        assert_eq!(written, current);
        assert!(written.ends_with("}\n") && !written.ends_with("\n\n"));
        check_snapshot(path, &current, false).unwrap();
    }
}

#[test]
fn committed_contract_matches_reports_an_unwritable_target() {
    let dir = tempfile::TempDir::new().unwrap();
    let blocker = dir.path().join("blocker");
    std::fs::write(&blocker, "file").unwrap();

    let message = check_snapshot(&blocker.join("schema.json"), "{}\n", true).unwrap_err();

    assert!(message.contains("cannot"), "{message}");
}

#[test]
fn contract_lists_self_update_as_a_mutating_command_that_needs_network_and_fs() {
    let contract = schema();
    let entry = contract_command(&contract, "self-update");

    assert_eq!(entry["mutating"], true);
    assert_eq!(entry["requires"], json!(["network", "fs"]));
    let flags: Vec<&str> = entry["flags"]
        .as_array()
        .unwrap()
        .iter()
        .map(|flag| flag["name"].as_str().unwrap())
        .collect();
    assert_eq!(flags, ["check", "json"]);
    let examples = entry["examples"].as_array().unwrap();
    assert!(examples
        .iter()
        .any(|example| example.as_str().is_some_and(|text| text.contains("--json"))));
}

#[test]
fn contract_types_the_self_update_output_with_its_three_fields_required() {
    let contract = schema();
    let output = contract_command(&contract, "self-update")["output"].clone();

    assert_eq!(output["type"], "object");
    let mut required: Vec<&str> = output["required"]
        .as_array()
        .unwrap()
        .iter()
        .map(|field| field.as_str().unwrap())
        .collect();
    required.sort_unstable();
    assert_eq!(required, ["current", "latest", "updated"]);
    assert_eq!(output["properties"]["current"]["type"], "string");
    assert_eq!(output["properties"]["latest"]["type"], "string");
    assert_eq!(output["properties"]["updated"]["type"], "boolean");
    for key in ["$schema", "$ref", "$defs", "title"] {
        assert!(!mentions_key(&output, key), "{key} in {output}");
    }
}

#[test]
fn contract_parses_self_update_as_its_command_and_never_as_a_task_reference() {
    let argv = |words: &[&str]| -> Vec<String> { words.iter().map(|w| (*w).to_owned()).collect() };
    assert_eq!(
        crate::cli::normalize_argv(&argv(&["self-update", "--check"]), None),
        argv(&["self-update", "--check"])
    );

    let matches = crate::cli::command_as("ac")
        .try_get_matches_from(["ac", "self-update", "--check", "--json"])
        .unwrap();
    let (name, sub) = matches.subcommand().unwrap();
    assert_eq!(name, "self-update");
    assert!(sub.get_flag("check") && sub.get_flag("json"));
    let bare = crate::cli::command_as("ac")
        .try_get_matches_from(["ac", "self-update"])
        .unwrap();
    let sub = bare.subcommand_matches("self-update").unwrap();
    assert!(!sub.get_flag("check") && !sub.get_flag("json"));
}

fn sorted_strings(value: &Value) -> Vec<String> {
    let mut found: Vec<String> = value
        .as_array()
        .unwrap_or_else(|| panic!("not a list: {value}"))
        .iter()
        .map(|item| item.as_str().unwrap().to_owned())
        .collect();
    found.sort_unstable();
    found
}

fn property_names(object: &Value) -> Vec<String> {
    let mut names: Vec<String> = object["properties"]
        .as_object()
        .unwrap_or_else(|| panic!("no properties in {object}"))
        .keys()
        .cloned()
        .collect();
    names.sort_unstable();
    names
}

/// The branch of an `anyOf` whose `ok` property is the constant `ok`.
fn branch_with_ok(output: &Value, ok: bool) -> Value {
    let branches = output["anyOf"]
        .as_array()
        .unwrap_or_else(|| panic!("no anyOf in {output}"));
    assert_eq!(branches.len(), 2, "{output}");
    let matching: Vec<&Value> = branches
        .iter()
        .filter(|branch| branch["properties"]["ok"]["const"] == ok)
        .collect();
    assert_eq!(matching.len(), 1, "ok = {ok} in {output}");
    matching[0].clone()
}

fn assert_write_output(path: &str, required: &[&str], optional: &[&str]) {
    let output = contract_command(&schema(), path)["output"].clone();
    assert!(output.is_object(), "{path}: no output schema");

    let success = branch_with_ok(&output, true);
    assert_eq!(success["type"], "object", "{path}");
    assert_eq!(success["properties"]["ok"]["type"], "boolean", "{path}");
    assert_eq!(sorted_strings(&success["required"]), required, "{path}");
    let mut every_key: Vec<&str> = required.iter().chain(optional).copied().collect();
    every_key.sort_unstable();
    assert_eq!(property_names(&success), every_key, "{path}");

    let failure = branch_with_ok(&output, false);
    assert_eq!(failure["type"], "object", "{path}");
    assert_eq!(
        sorted_strings(&failure["required"]),
        ["error", "ok"],
        "{path}"
    );
    assert_eq!(property_names(&failure), ["error", "ok"], "{path}");
    assert_eq!(failure["properties"]["error"]["type"], "string", "{path}");

    for key in ["$schema", "$ref", "$defs", "title"] {
        assert!(!mentions_key(&output, key), "{path}: {key} in {output}");
    }
}

#[test]
fn contract_types_the_comment_output_as_a_success_with_optional_attachments_or_a_failure() {
    assert_write_output(
        "comment",
        &["comment_id", "ok", "project_id", "task_id"],
        &["attachments"],
    );
    let output = contract_command(&schema(), "comment")["output"].clone();
    let attachments = &branch_with_ok(&output, true)["properties"]["attachments"];
    assert_eq!(attachments["type"], "array");
    assert_eq!(attachments["items"]["type"], "string");
}

#[test]
fn contract_types_the_time_log_output_with_hours_as_a_number() {
    assert_write_output(
        "time log",
        &["hours", "ok", "project_id", "task_id", "time_record_id"],
        &[],
    );
    let output = contract_command(&schema(), "time log")["output"].clone();
    let success = branch_with_ok(&output, true);
    assert_eq!(success["properties"]["hours"]["type"], "number");
    assert_eq!(success["properties"]["time_record_id"]["type"], "integer");
}

#[test]
fn contract_types_the_task_set_output_with_only_the_applied_fields_optional() {
    assert_write_output(
        "task set",
        &["ok", "project_id", "task_id"],
        &[
            "assignee_id",
            "estimate",
            "status",
            "task_list",
            "task_list_id",
        ],
    );
    let output = contract_command(&schema(), "task set")["output"].clone();
    let success = branch_with_ok(&output, true);
    assert_eq!(success["properties"]["estimate"]["type"], "number");
    assert_eq!(
        sorted_strings(&success["properties"]["status"]["enum"]),
        ["completed", "open"]
    );
}

#[test]
fn contract_types_the_task_attach_output_with_the_attached_names_required() {
    assert_write_output(
        "task attach",
        &["attachments", "ok", "project_id", "task_id"],
        &[],
    );
}

#[test]
fn contract_types_the_task_create_output_with_the_ref_and_the_url_required() {
    assert_write_output(
        "task create",
        &["name", "ok", "project_id", "ref", "task_id", "url"],
        &["assignee_id", "estimate", "task_list", "task_list_id"],
    );
}

#[test]
fn contract_leaves_time_report_without_an_output_schema() {
    let report = contract_command(&schema(), "time report");

    assert!(report["output"].is_null());
    assert!(!has_json_flag(&report));
}
