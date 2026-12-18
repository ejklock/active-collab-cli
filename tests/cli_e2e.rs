use serde_json::Value;
use std::io::Write;
use std::process::{Output, Stdio};
use wiremock::matchers::{method, path as url_path};
use wiremock::{Mock, MockServer, ResponseTemplate};

#[path = "support/ac_env.rs"]
mod ac_env;
#[path = "support/mock_collab.rs"]
mod mock_collab;

use ac_env::Env;
use mock_collab::{mount_routes, Fixture, COMMENT_TEXT, CREATED_TASK_ID};

const TASK_ROUTE: &str = "/api/v1/projects/10/tasks/101";

async fn seeded_env() -> (MockServer, Env) {
    let fixture = Fixture::seeded();
    let server = MockServer::start().await;
    mount_routes(&server, &fixture, None).await;
    let env = Env::new(&[("alpha", &server, fixture.user_id)]);
    (server, env)
}

fn run(env: &Env, args: &[&str]) -> Output {
    env.command().args(args).output().unwrap()
}

fn stdout_of(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).unwrap()
}

fn stderr_of(output: &Output) -> String {
    String::from_utf8(output.stderr.clone()).unwrap()
}

fn json_of(env: &Env, args: &[&str]) -> Value {
    serde_json::from_str(&env.cli(args)).unwrap()
}

async fn task_puts(server: &MockServer) -> Vec<Value> {
    server
        .received_requests()
        .await
        .unwrap()
        .iter()
        .filter(|request| request.method.as_str() == "PUT" && request.url.path() == TASK_ROUTE)
        .map(|request| serde_json::from_slice(&request.body).unwrap())
        .collect()
}

#[tokio::test]
async fn get_prints_the_task_with_assignee_and_comment() {
    let (_server, env) = seeded_env().await;
    let text = env.cli(&["get", "10/101"]);
    let assignee = text
        .lines()
        .find(|line| line.starts_with("Assignee:"))
        .unwrap_or_else(|| panic!("no assignee line in {text}"));
    assert!(assignee.contains("Ada Lovelace"), "{assignee:?} in {text}");
    for expected in ["Draft the quarterly report", COMMENT_TEXT] {
        assert!(text.contains(expected), "missing {expected:?} in {text}");
    }
}

#[tokio::test]
async fn get_json_carries_the_task_with_assignee_comment_and_attachment() {
    let (_server, env) = seeded_env().await;
    let json = json_of(&env, &["get", "10/101", "--json"]);
    assert_eq!(json["name"], "Draft the quarterly report", "{json}");
    assert_eq!(json["assignee"], "Ada Lovelace", "{json}");
    assert_eq!(json["comments"][0]["body"], COMMENT_TEXT, "{json}");
    let assets = json["assets"]
        .as_array()
        .unwrap_or_else(|| panic!("{json}"));
    assert!(
        assets.iter().any(|asset| asset["name"] == "report.txt"),
        "{json}"
    );
}

#[tokio::test]
async fn get_of_an_unseeded_task_fails_with_not_found() {
    let (_server, env) = seeded_env().await;
    let output = run(&env, &["get", "10/999"]);
    assert!(!output.status.success(), "{output:?}");
    assert!(
        stderr_of(&output).to_lowercase().contains("not found"),
        "{output:?}"
    );
}

#[tokio::test]
async fn mine_json_lists_the_seeded_tasks_with_their_hours() {
    let (_server, env) = seeded_env().await;
    let json = json_of(&env, &["mine", "--json"]);
    let tasks = json["tasks"].as_array().unwrap_or_else(|| panic!("{json}"));
    let mut rows: Vec<(i64, Value, Value, Value)> = tasks
        .iter()
        .map(|task| {
            (
                task["task_id"].as_i64().unwrap(),
                task["estimate_hours"].clone(),
                task["logged_week_hours"].clone(),
                task["logged_total_hours"].clone(),
            )
        })
        .collect();
    rows.sort_by_key(|row| row.0);
    let hours = |id, estimate: Option<&str>, week, total| {
        (
            id,
            estimate.map_or(Value::Null, Value::from),
            Value::from(week),
            Value::from(total),
        )
    };
    let expected = [
        hours(101, Some("8"), "2.5", "6"),
        hours(102, Some("4"), "0", "3"),
        hours(103, None, "0", "0"),
    ];
    assert_eq!(rows, expected, "{json}");
}

#[tokio::test]
async fn mine_prints_the_titles_and_the_totals_line() {
    let (_server, env) = seeded_env().await;
    let text = env.cli(&["mine"]);
    for task in Fixture::seeded().tasks {
        assert!(
            text.contains(task.name),
            "missing {:?} in {text}",
            task.name
        );
    }
    assert!(text.contains("EST 12 · WEEK 2.5 · TOTAL 9"), "{text}");
}

#[tokio::test]
async fn task_set_list_by_lower_case_name_moves_the_task() {
    let (server, env) = seeded_env().await;
    let output = run(&env, &["task", "set", "10/101", "--list", "review"]);
    assert!(output.status.success(), "{output:?}");
    assert!(stdout_of(&output).contains("list=Review"), "{output:?}");
    let puts = task_puts(&server).await;
    assert_eq!(puts.len(), 1, "{puts:?}");
    assert_eq!(puts[0]["task_list_id"], 6, "{puts:?}");
}

#[tokio::test]
async fn task_set_list_by_id_moves_the_task() {
    let (server, env) = seeded_env().await;
    let output = run(&env, &["task", "set", "10/101", "--list", "5", "--json"]);
    assert!(output.status.success(), "{output:?}");
    let json: Value = serde_json::from_str(&stdout_of(&output)).unwrap();
    assert_eq!(json["task_list_id"], 5, "{json}");
    assert_eq!(json["task_list"], "In progress", "{json}");
    let puts = task_puts(&server).await;
    assert_eq!(puts.len(), 1, "{puts:?}");
    assert_eq!(puts[0]["task_list_id"], 5, "{puts:?}");
}

#[tokio::test]
async fn task_set_list_with_an_unknown_name_fails_and_sends_no_update() {
    let (server, env) = seeded_env().await;
    let output = run(&env, &["task", "set", "10/101", "--list", "nowhere"]);
    assert!(!output.status.success(), "{output:?}");
    assert!(stderr_of(&output).contains("nowhere"), "{output:?}");
    assert_eq!(task_puts(&server).await.len(), 0);
}

async fn created_tasks(server: &MockServer) -> Vec<Value> {
    server
        .received_requests()
        .await
        .unwrap()
        .iter()
        .filter(|request| {
            request.method.as_str() == "POST" && request.url.path() == "/api/v1/projects/10/tasks"
        })
        .map(|request| serde_json::from_slice(&request.body).unwrap())
        .collect()
}

#[tokio::test]
async fn task_create_reads_a_dash_body_from_stdin_and_prints_the_ref() {
    let (server, env) = seeded_env().await;
    let mut child = env
        .command()
        .args(["task", "create", "--project", "10", "--name", "New"])
        .args(["--list", "review", "--body", "-", "--json"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(b"from stdin")
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success(), "{output:?}");
    let json: Value = serde_json::from_str(&stdout_of(&output)).unwrap();
    assert_eq!(json["ref"], format!("10/{CREATED_TASK_ID}"), "{json}");
    assert_eq!(
        created_tasks(&server).await,
        vec![serde_json::json!({ "name": "New", "body": "<p>from stdin</p>", "task_list_id": 6 })]
    );
}

#[tokio::test]
async fn task_create_without_a_body_does_not_wait_on_an_open_stdin() {
    let (server, env) = seeded_env().await;
    let mut child = env
        .command()
        .args(["task", "create", "--project", "10", "--name", "New"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    let held_open = child.stdin.take();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break status;
        }
        if std::time::Instant::now() > deadline {
            child.kill().unwrap();
            panic!("task create waited on stdin");
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    };
    drop(held_open);
    assert!(status.success());
    assert_eq!(
        created_tasks(&server).await,
        vec![serde_json::json!({ "name": "New" })]
    );
}

fn schema_contract(env: &Env) -> Value {
    serde_json::from_str(&env.cli(&["schema"])).unwrap()
}

fn schema_command<'a>(contract: &'a Value, path: &str) -> &'a Value {
    contract["commands"]
        .as_array()
        .unwrap()
        .iter()
        .find(|command| command["path"] == path)
        .unwrap_or_else(|| panic!("no `{path}` entry in {contract}"))
}

fn schema_flag<'a>(command: &'a Value, name: &str) -> &'a Value {
    command["flags"]
        .as_array()
        .unwrap()
        .iter()
        .find(|flag| flag["name"] == name)
        .unwrap_or_else(|| panic!("no --{name} flag in {command}"))
}

#[test]
fn schema_prints_the_contract_header_and_exit_codes_on_a_quiet_stderr() {
    let env = Env::new(&[]);
    let output = run(&env, &["schema"]);
    assert!(output.status.success(), "{output:?}");
    assert_eq!(stderr_of(&output), "");
    let contract: Value = serde_json::from_str(&stdout_of(&output)).unwrap();
    assert_eq!(contract["schema_version"], "1");
    assert_eq!(contract["name"], "ac");
    let version = contract["version"].as_str().unwrap();
    let core = version.split(['-', '+']).next().unwrap();
    let parts: Vec<&str> = core.split('.').collect();
    assert!(
        parts.len() == 3 && parts.iter().all(|p| p.parse::<u32>().is_ok()),
        "not a semver: {version}"
    );
    assert_eq!(
        contract["exit_codes"],
        serde_json::json!({ "0": "SUCCESS", "1": "ERROR", "2": "INVALID_USAGE" })
    );
    assert_eq!(contract["global_flags"], serde_json::json!([]));
}

#[test]
fn schema_prints_the_contract_with_one_entry_per_runnable_path() {
    let env = Env::new(&[]);
    let contract = schema_contract(&env);
    let paths: Vec<&str> = contract["commands"]
        .as_array()
        .unwrap()
        .iter()
        .map(|command| command["path"].as_str().unwrap())
        .collect();
    assert_eq!(
        paths,
        [
            "setup add",
            "setup list",
            "setup remove",
            "setup test",
            "setup language",
            "setup theme",
            "setup board",
            "setup board set",
            "setup board reset",
            "get",
            "current",
            "mine",
            "browse",
            "comment",
            "time log",
            "time report",
            "task create",
            "task set",
            "task attach",
            "skill",
            "mcp",
            "schema",
            "self-update",
        ]
    );
}

#[test]
fn schema_prints_the_contract_flags_and_mutating_marks_of_the_commands() {
    let env = Env::new(&[]);
    let contract = schema_contract(&env);
    let get = schema_command(&contract, "get");
    assert_eq!(schema_flag(get, "json")["takes_value"], false);
    assert_eq!(schema_flag(get, "no-dependencies")["takes_value"], false);
    assert_eq!(schema_flag(get, "instance")["takes_value"], true);
    assert_eq!(get["mutating"], false);
    assert_eq!(schema_command(&contract, "task set")["mutating"], true);
}

#[cfg(unix)]
#[test]
fn schema_prints_the_contract_under_the_name_ac_whatever_the_invoked_name() {
    use std::os::unix::process::CommandExt;
    let env = Env::new(&[]);
    let output = env
        .command()
        .arg0("active-collab")
        .arg("schema")
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let contract: Value = serde_json::from_str(&stdout_of(&output)).unwrap();
    assert_eq!(contract["name"], "ac");
}

#[test]
fn schema_prints_the_contract_only_for_known_flags() {
    let env = Env::new(&[]);
    let output = run(&env, &["schema", "--bogus"]);
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    assert_eq!(stdout_of(&output), "");
}

fn json_kind(value: &Value) -> &'static str {
    match value {
        Value::Null => "null",
        Value::Bool(_) => "boolean",
        Value::Number(n) if n.is_i64() || n.is_u64() => "integer",
        Value::Number(_) => "number",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    }
}

fn declared_kinds(schema: &Value) -> Vec<&str> {
    match &schema["type"] {
        Value::String(kind) => vec![kind.as_str()],
        Value::Array(kinds) => kinds.iter().filter_map(Value::as_str).collect(),
        _ => vec![],
    }
}

fn undeclared_keys(
    map: &serde_json::Map<String, Value>,
    schema: &Value,
    at: &str,
) -> Option<String> {
    for required in schema["required"].as_array().into_iter().flatten() {
        let key = required.as_str().unwrap();
        if !map.contains_key(key) {
            return Some(format!("{at}: required key {key} is missing"));
        }
    }
    map.keys()
        .find(|key| schema["properties"].get(key.as_str()).is_none())
        .map(|key| format!("{at}: key {key} is not in the schema properties"))
}

/// Checks `value` against the parts of a schema the outputs use: object
/// `properties` and `required`, array `items`, a `type` that may be a list,
/// a `const`, and an `anyOf` of which one branch must hold.
fn assert_conforms(value: &Value, schema: &Value, at: &str) {
    if let Some(problem) = nonconformity(value, schema, at) {
        panic!("{problem}");
    }
}

/// The first way `value` departs from `schema`, or `None` when it conforms.
fn nonconformity(value: &Value, schema: &Value, at: &str) -> Option<String> {
    match schema["anyOf"].as_array() {
        Some(branches) => no_branch_holds(value, branches, at),
        None => shape_problem(value, schema, at).or_else(|| nested_problem(value, schema, at)),
    }
}

fn no_branch_holds(value: &Value, branches: &[Value], at: &str) -> Option<String> {
    let problems: Vec<String> = branches
        .iter()
        .filter_map(|branch| nonconformity(value, branch, at))
        .collect();
    (problems.len() == branches.len()).then(|| {
        format!(
            "{at}: matches none of the {} anyOf branches: {problems:?}",
            branches.len()
        )
    })
}

/// The `const` and the `type` of `schema`, checked on `value` alone.
fn shape_problem(value: &Value, schema: &Value, at: &str) -> Option<String> {
    if let Some(expected) = schema.get("const").filter(|expected| *expected != value) {
        return Some(format!(
            "{at}: {value} where the schema says const {expected}"
        ));
    }
    let kinds = declared_kinds(schema);
    let kind = json_kind(value);
    let declared = kinds.contains(&kind) || (kind == "integer" && kinds.contains(&"number"));
    (!declared).then(|| format!("{at}: a {kind} where the schema says {kinds:?}"))
}

/// The object keys and array items of `value`, checked against their schemas.
fn nested_problem(value: &Value, schema: &Value, at: &str) -> Option<String> {
    match value {
        Value::Object(map) if schema["properties"].is_object() => undeclared_keys(map, schema, at)
            .or_else(|| {
                map.iter().find_map(|(key, inner)| {
                    nonconformity(inner, &schema["properties"][key], &format!("{at}.{key}"))
                })
            }),
        Value::Array(items) if schema["items"].is_object() => {
            items.iter().enumerate().find_map(|(index, item)| {
                nonconformity(item, &schema["items"], &format!("{at}[{index}]"))
            })
        }
        _ => None,
    }
}

fn get_output_schema(env: &Env) -> Value {
    schema_command(&schema_contract(env), "get")["output"].clone()
}

#[tokio::test]
async fn get_json_line_conforms_to_the_schema_output_by_default() {
    let (_server, env) = seeded_env().await;
    let schema = get_output_schema(&env);
    let line = json_of(&env, &["get", "10/101", "--json"]);

    assert_conforms(&line, &schema, "get");
    assert!(line["parents"].is_array() || line["parents"].is_null());
    assert!(line["children"].is_array() || line["children"].is_null());
    assert!(!line
        .as_object()
        .unwrap()
        .contains_key("downloaded_attachments"));
}

#[tokio::test]
async fn get_json_line_conforms_to_the_schema_output_without_dependencies() {
    let (_server, env) = seeded_env().await;
    let schema = get_output_schema(&env);
    let line = json_of(&env, &["get", "10/101", "--json", "--no-dependencies"]);

    assert_conforms(&line, &schema, "get");
    assert!(line["parents"].is_null() && line["children"].is_null());
}

#[tokio::test]
async fn get_json_line_conforms_to_the_schema_output_with_downloads() {
    let (_server, env) = seeded_env().await;
    let schema = get_output_schema(&env);
    let dir = env.dir.path().join("downloads");
    let dir_arg = dir.to_str().unwrap();
    let line = json_of(
        &env,
        &[
            "get",
            "10/101",
            "--json",
            "--download-attachments",
            "--attachments-dir",
            dir_arg,
        ],
    );

    assert_conforms(&line, &schema, "get");
    assert!(line["downloaded_attachments"].is_array(), "{line}");
}

#[test]
fn get_json_line_conforms_to_the_schema_output_declares_downloads_as_an_array_only() {
    let env = Env::new(&[]);
    let schema = get_output_schema(&env);

    assert_eq!(
        schema["properties"]["downloaded_attachments"]["type"],
        "array"
    );
    let required = schema["required"].as_array().unwrap();
    assert!(!required.contains(&Value::from("downloaded_attachments")));
}

fn command_output_schema(env: &Env, path: &str) -> Value {
    schema_command(&schema_contract(env), path)["output"].clone()
}

fn assert_in_schema_enum(value: &Value, schema: &Value, at: &str) {
    let allowed = schema["enum"]
        .as_array()
        .unwrap_or_else(|| panic!("{at}: no enum in {schema}"));
    assert!(
        allowed.contains(value),
        "{at}: {value} is not in {allowed:?}"
    );
}

#[test]
fn mine_and_browse_json_lines_conform_to_the_schema_output_are_declared_in_the_schema() {
    let env = Env::new(&[]);
    for path in ["mine", "browse"] {
        let output = command_output_schema(&env, path);
        assert_eq!(output["type"], "object", "{path}: {output}");
    }
    let mine = command_output_schema(&env, "mine");
    let task = &mine["properties"]["tasks"]["items"]["properties"];
    assert_eq!(task["due_bucket"]["enum"].as_array().unwrap().len(), 5);
    assert_eq!(task["phase"]["enum"].as_array().unwrap().len(), 4);
}

#[tokio::test]
async fn mine_and_browse_json_lines_conform_to_the_schema_output_for_mine_by_default() {
    let (_server, env) = seeded_env().await;
    let schema = command_output_schema(&env, "mine");
    let line = json_of(&env, &["mine", "--json"]);

    assert_conforms(&line, &schema, "mine");
    let tasks = line["tasks"].as_array().unwrap();
    assert!(!tasks.is_empty(), "{line}");
    let task_schema = &schema["properties"]["tasks"]["items"]["properties"];
    for task in tasks {
        assert_in_schema_enum(
            &task["due_bucket"],
            &task_schema["due_bucket"],
            "due_bucket",
        );
        assert_in_schema_enum(&task["phase"], &task_schema["phase"], "phase");
    }
    for bucket in line["buckets"].as_array().unwrap() {
        let key = &schema["properties"]["buckets"]["items"]["properties"]["key"];
        assert_in_schema_enum(&bucket["key"], key, "bucket key");
    }
}

#[tokio::test]
async fn mine_and_browse_json_lines_conform_to_the_schema_output_for_mine_filtered_by_phase() {
    let (_server, env) = seeded_env().await;
    let schema = command_output_schema(&env, "mine");
    let line = json_of(&env, &["mine", "--json", "--phase", "in_progress"]);

    assert_conforms(&line, &schema, "mine");
    assert_eq!(
        line["count"].as_u64().unwrap() as usize,
        line["tasks"].as_array().unwrap().len(),
        "{line}"
    );
    assert_eq!(line["phases"].as_array().unwrap().len(), 4, "{line}");
}

#[tokio::test]
async fn mine_and_browse_json_lines_conform_to_the_schema_output_for_browse() {
    let (_server, env) = seeded_env().await;
    let schema = command_output_schema(&env, "browse");
    let line = json_of(&env, &["browse", "--json"]);

    assert_conforms(&line, &schema, "browse");
    let projects = line["projects"].as_array().unwrap();
    assert!(!projects.is_empty(), "{line}");
    for project in projects {
        assert_eq!(
            project["task_count"].as_u64().unwrap() as usize,
            project["tasks"].as_array().unwrap().len(),
            "{project}"
        );
    }
}

const UPLOAD_CODE: &str = "upload-code-1";

async fn mount_upload(server: &MockServer) {
    Mock::given(method("POST"))
        .and(url_path("/api/v1/upload-files"))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(serde_json::json!([{ "code": UPLOAD_CODE }])),
        )
        .mount(server)
        .await;
}

fn write_file(env: &Env, name: &str) -> String {
    let file = env.dir.path().join(name);
    std::fs::write(&file, "attached bytes").unwrap();
    file.to_str().unwrap().to_owned()
}

/// The `--json` line of a command that must fail, read from stdout.
fn failure_line(env: &Env, args: &[&str]) -> Value {
    let output = run(env, args);
    assert!(!output.status.success(), "{output:?}");
    serde_json::from_str(&stdout_of(&output)).unwrap_or_else(|_| panic!("{output:?}"))
}

#[tokio::test]
async fn write_json_lines_conform_to_the_schema_output_for_a_plain_comment() {
    let (_server, env) = seeded_env().await;
    let schema = command_output_schema(&env, "comment");
    let line = json_of(&env, &["comment", "10/101", "-m", "Deployed", "--json"]);

    assert_conforms(&line, &schema, "comment");
    assert_eq!(line["ok"], true, "{line}");
    assert!(line.get("attachments").is_none(), "{line}");
}

#[tokio::test]
async fn write_json_lines_conform_to_the_schema_output_for_a_comment_with_an_attachment() {
    let (server, env) = seeded_env().await;
    mount_upload(&server).await;
    let schema = command_output_schema(&env, "comment");
    let file = write_file(&env, "note.txt");
    let line = json_of(
        &env,
        &[
            "comment", "10/101", "-m", "See file", "--attach", &file, "--json",
        ],
    );

    assert_conforms(&line, &schema, "comment");
    assert_eq!(
        line["attachments"],
        serde_json::json!(["note.txt"]),
        "{line}"
    );
}

#[tokio::test]
async fn write_json_lines_conform_to_the_schema_output_for_a_time_record() {
    let (_server, env) = seeded_env().await;
    let schema = command_output_schema(&env, "time log");
    for (hours, printed) in [("2", r#""hours":2}"#), ("1.5", r#""hours":1.5}"#)] {
        let raw = env.cli(&["time", "log", "10/101", "--hours", hours, "--json"]);
        let line: Value = serde_json::from_str(&raw).unwrap();

        assert_conforms(&line, &schema, "time log");
        assert!(raw.trim_end().ends_with(printed), "{raw}");
    }
}

#[tokio::test]
async fn write_json_lines_conform_to_the_schema_output_for_a_task_set_of_one_field_and_of_several()
{
    let (_server, env) = seeded_env().await;
    let schema = command_output_schema(&env, "task set");
    let one = json_of(
        &env,
        &["task", "set", "10/101", "--status", "completed", "--json"],
    );
    assert_conforms(&one, &schema, "task set");
    assert_eq!(one["status"], "completed", "{one}");
    assert!(one.get("estimate").is_none(), "{one}");

    let several = json_of(
        &env,
        &[
            "task",
            "set",
            "10/101",
            "--assignee",
            "7",
            "--estimate",
            "3",
            "--list",
            "review",
            "--json",
        ],
    );
    assert_conforms(&several, &schema, "task set");
    assert_eq!(several["assignee_id"], 7, "{several}");
    assert_eq!(several["estimate"], 3, "{several}");
    assert_eq!(several["task_list"], "Review", "{several}");
}

#[tokio::test]
async fn write_json_lines_conform_to_the_schema_output_for_a_task_attach() {
    let (server, env) = seeded_env().await;
    mount_upload(&server).await;
    let schema = command_output_schema(&env, "task attach");
    let file = write_file(&env, "spec.txt");
    let line = json_of(
        &env,
        &["task", "attach", "10/101", "--attach", &file, "--json"],
    );

    assert_conforms(&line, &schema, "task attach");
    assert_eq!(
        line["attachments"],
        serde_json::json!(["spec.txt"]),
        "{line}"
    );
}

#[tokio::test]
async fn write_json_lines_conform_to_the_schema_output_for_a_created_task() {
    let (_server, env) = seeded_env().await;
    let schema = command_output_schema(&env, "task create");
    let bare = json_of(
        &env,
        &[
            "task",
            "create",
            "--project",
            "10",
            "--name",
            "New",
            "--json",
        ],
    );
    assert_conforms(&bare, &schema, "task create");
    assert_eq!(bare["ref"], format!("10/{CREATED_TASK_ID}"), "{bare}");

    let full = json_of(
        &env,
        &[
            "task",
            "create",
            "--project",
            "10",
            "--name",
            "New",
            "--estimate",
            "2",
            "--list",
            "review",
            "--json",
        ],
    );
    assert_conforms(&full, &schema, "task create");
    assert_eq!(full["task_list"], "Review", "{full}");
}

#[tokio::test]
async fn write_json_lines_conform_to_the_schema_output_for_the_failure_of_a_comment_and_a_task_set()
{
    let (_server, env) = seeded_env().await;
    for (path, args) in [
        (
            "comment",
            ["comment", "10/999", "-m", "Hi", "--json"].as_slice(),
        ),
        (
            "task set",
            ["task", "set", "10/999", "--status", "completed", "--json"].as_slice(),
        ),
    ] {
        let line = failure_line(&env, args);

        assert_conforms(&line, &command_output_schema(&env, path), path);
        assert_eq!(line["ok"], false, "{path}: {line}");
        assert!(line["error"].is_string(), "{path}: {line}");
    }
}

#[test]
#[should_panic(expected = "matches none of the 2 anyOf branches")]
fn write_json_lines_conform_rejects_a_success_line_missing_a_required_key() {
    let env = Env::new(&[]);
    let schema = command_output_schema(&env, "comment");

    assert_conforms(&serde_json::json!({ "ok": true }), &schema, "comment");
}

#[test]
#[should_panic(expected = "matches none of the 2 anyOf branches")]
fn write_json_lines_conform_rejects_a_line_that_mixes_the_success_and_failure_shapes() {
    let env = Env::new(&[]);
    let schema = command_output_schema(&env, "task set");
    let mixed = serde_json::json!({ "ok": false, "error": "x", "task_id": 1, "project_id": 2 });

    assert_conforms(&mixed, &schema, "task set");
}

#[test]
#[should_panic(expected = "where the schema says const false")]
fn write_json_lines_conform_rejects_a_failure_shape_that_says_ok_true() {
    let env = Env::new(&[]);
    let schema = command_output_schema(&env, "comment");
    let contradicting = serde_json::json!({ "ok": true, "error": "x" });

    assert_conforms(&contradicting, &schema, "comment");
}

#[cfg(unix)]
mod self_update_e2e {
    use super::{assert_conforms, schema_command, schema_contract, stderr_of, stdout_of, Env};
    use serde_json::{json, Value};
    use std::path::PathBuf;
    use std::process::{Command, Output};
    use std::sync::OnceLock;
    use tempfile::TempDir;
    use wiremock::matchers::{method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    const ASSET_NAME: &str = if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        "active-collab-linux-x86_64"
    } else if cfg!(all(target_os = "linux", target_arch = "aarch64")) {
        "active-collab-linux-arm64"
    } else if cfg!(all(target_os = "macos", target_arch = "x86_64")) {
        "active-collab-macos-x86_64"
    } else {
        "active-collab-macos-arm64"
    };

    /// The release asset: a script that prints the version it stands for.
    const NEW_BINARY: &[u8] = b"#!/bin/sh\necho \"active-collab 99.0.0\"\n";

    /// SHA-256 of `NEW_BINARY`, from `sha256sum`.
    const NEW_BINARY_DIGEST: &str =
        "sha256:fc82654fd3ea29762741f1317649a4a1608aeb60179a4a85ebea89cdac692168";

    const RUNNING_VERSION: &str = env!("CARGO_PKG_VERSION");

    fn built_binary() -> &'static [u8] {
        static BYTES: OnceLock<Vec<u8>> = OnceLock::new();
        BYTES.get_or_init(|| std::fs::read(env!("CARGO_BIN_EXE_ac")).unwrap())
    }

    /// A copy of the built binary named `active-collab`, with an `ac` symlink
    /// to it, in a directory of its own.
    struct Install {
        dir: TempDir,
        bin: PathBuf,
        alias: PathBuf,
    }

    impl Install {
        fn new() -> Install {
            let dir = TempDir::new().unwrap();
            let bin_dir = dir.path().join("bin");
            std::fs::create_dir(&bin_dir).unwrap();
            std::fs::create_dir(dir.path().join("tmp")).unwrap();
            let bin = bin_dir.join("active-collab");
            std::fs::copy(env!("CARGO_BIN_EXE_ac"), &bin).unwrap();
            let alias = bin_dir.join("ac");
            std::os::unix::fs::symlink("active-collab", &alias).unwrap();
            Install { dir, bin, alias }
        }

        fn absent_store_dir(&self) -> PathBuf {
            self.dir.path().join("absent")
        }

        fn self_update(&self, server: &MockServer, args: &[&str]) -> Output {
            self.self_update_through(&self.alias, server, args)
        }

        fn self_update_through(
            &self,
            program: &std::path::Path,
            server: &MockServer,
            args: &[&str],
        ) -> Output {
            let mut command = Command::new(program);
            command
                .arg("self-update")
                .args(args)
                .env("AC_SELF_UPDATE_URL", server.uri())
                .env("ACTIVE_COLLAB_DB", self.absent_store_dir().join("ac.db"))
                .env("HOME", self.dir.path())
                .env("TMPDIR", self.dir.path().join("tmp"))
                .current_dir(self.dir.path());
            // Install::new wrote this copy moments ago. A child that another test
            // thread forked meanwhile holds the write descriptor until it execs,
            // and executing the copy fails with "Text file busy" in that window.
            for _ in 0..200 {
                match command.output() {
                    Err(e) if e.kind() == std::io::ErrorKind::ExecutableFileBusy => {
                        std::thread::sleep(std::time::Duration::from_millis(10));
                    }
                    result => return result.unwrap(),
                }
            }
            panic!("{} stayed busy after 200 tries", program.display())
        }

        fn listing(&self) -> Vec<String> {
            let mut names: Vec<String> = std::fs::read_dir(self.bin.parent().unwrap())
                .unwrap()
                .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
                .collect();
            names.sort();
            names
        }

        fn assert_untouched(&self) {
            assert!(
                std::fs::read(&self.bin).unwrap() == built_binary(),
                "the installed binary changed"
            );
            assert_eq!(self.listing(), ["ac", "active-collab"]);
        }

        fn assert_replaced(&self) {
            assert_eq!(std::fs::read(&self.bin).unwrap(), NEW_BINARY);
            assert_eq!(self.listing(), ["ac", "active-collab"]);
        }
    }

    fn asset_entry(name: &str, url: &str, digest: Option<Value>) -> Value {
        let mut entry = json!({ "name": name, "browser_download_url": url });
        if let Some(digest) = digest {
            entry["digest"] = digest;
        }
        entry
    }

    async fn mount_release_document(server: &MockServer, status: u16, body: Value) {
        Mock::given(method("GET"))
            .and(path("/releases/latest"))
            .respond_with(ResponseTemplate::new(status).set_body_json(body))
            .mount(server)
            .await;
    }

    async fn mount_latest(server: &MockServer, tag: &str, digest: Option<Value>) {
        let uri = server.uri();
        let body = json!({
            "tag_name": tag,
            "assets": [
                asset_entry(
                    "active-collab-other-platform",
                    &format!("{uri}/download/other"),
                    Some(json!(NEW_BINARY_DIGEST)),
                ),
                asset_entry(ASSET_NAME, &format!("{uri}/download/{ASSET_NAME}"), digest),
            ],
        });
        mount_release_document(server, 200, body).await;
    }

    async fn mount_asset(server: &MockServer, bytes: &[u8]) {
        Mock::given(method("GET"))
            .and(path(format!("/download/{ASSET_NAME}")))
            .respond_with(
                ResponseTemplate::new(302)
                    .insert_header("location", format!("{}/cdn/asset", server.uri())),
            )
            .mount(server)
            .await;
        Mock::given(method("GET"))
            .and(path("/cdn/asset"))
            .respond_with(ResponseTemplate::new(200).set_body_bytes(bytes.to_vec()))
            .mount(server)
            .await;
    }

    async fn release_server(tag: &str) -> MockServer {
        let server = MockServer::start().await;
        mount_latest(&server, tag, Some(json!(NEW_BINARY_DIGEST))).await;
        mount_asset(&server, NEW_BINARY).await;
        server
    }

    async fn asset_requests(server: &MockServer) -> usize {
        server
            .received_requests()
            .await
            .unwrap()
            .iter()
            .filter(|request| {
                request.url.path().starts_with("/download/") || request.url.path() == "/cdn/asset"
            })
            .count()
    }

    fn assert_refused(install: &Install, output: &Output, cause: &str) {
        assert_eq!(output.status.code(), Some(1), "{output:?}");
        assert!(stderr_of(output).contains(cause), "{output:?}");
        assert_eq!(stdout_of(output), "", "{output:?}");
        install.assert_untouched();
    }

    fn running_parts() -> [u64; 3] {
        let parts: Vec<u64> = RUNNING_VERSION
            .split('.')
            .map(|part| part.parse().unwrap())
            .collect();
        [parts[0], parts[1], parts[2]]
    }

    fn newer_by(step: &str) -> String {
        let [major, minor, patch] = running_parts();
        match step {
            "patch" => format!("{major}.{minor}.{}", patch + 1),
            "minor" => format!("{major}.{}.0", minor + 1),
            _ => format!("{}.0.0", major + 1),
        }
    }

    #[tokio::test]
    async fn self_update_replaces_the_binary_behind_the_alias_and_keeps_the_symlink() {
        let server = release_server("v99.0.0").await;
        let install = Install::new();

        let output = install.self_update(&server, &[]);

        assert!(output.status.success(), "{output:?}");
        assert!(std::fs::symlink_metadata(&install.alias)
            .unwrap()
            .file_type()
            .is_symlink());
        assert_eq!(
            std::fs::read_link(&install.alias).unwrap(),
            PathBuf::from("active-collab")
        );
        install.assert_replaced();
        let mode = std::os::unix::fs::PermissionsExt::mode(
            &std::fs::metadata(&install.bin).unwrap().permissions(),
        );
        assert!(mode & 0o111 != 0, "not executable: {mode:o}");
        let version = Command::new(&install.alias)
            .arg("--version")
            .output()
            .unwrap();
        assert!(stdout_of(&version).contains("99.0.0"), "{version:?}");
        let requests = server.received_requests().await.unwrap();
        assert!(requests.len() >= 3, "{requests:?}");
        for request in &requests {
            let agent = request
                .headers
                .get("user-agent")
                .map(|value| value.to_str().unwrap().to_owned());
            assert!(
                agent.is_some_and(|agent| agent.starts_with("ac/")),
                "{request:?}"
            );
            assert!(
                !request.headers.contains_key("x-angie-authapitoken"),
                "{request:?}"
            );
        }
    }

    #[tokio::test]
    async fn self_update_replaces_the_real_binary_through_a_chain_of_links() {
        let server = release_server("v99.0.0").await;
        let install = Install::new();
        let outer_dir = install.dir.path().join("outer");
        std::fs::create_dir(&outer_dir).unwrap();
        let outer = outer_dir.join("ac");
        std::os::unix::fs::symlink(&install.alias, &outer).unwrap();

        let output = install.self_update_through(&outer, &server, &[]);

        assert!(output.status.success(), "{output:?}");
        assert_eq!(std::fs::read_link(&outer).unwrap(), install.alias);
        assert_eq!(
            std::fs::read_link(&install.alias).unwrap(),
            PathBuf::from("active-collab")
        );
        install.assert_replaced();
        let mode = std::os::unix::fs::PermissionsExt::mode(
            &std::fs::metadata(&install.bin).unwrap().permissions(),
        );
        assert!(mode & 0o111 != 0, "not executable: {mode:o}");
        assert_eq!(
            std::fs::read_dir(&outer_dir).unwrap().count(),
            1,
            "outer directory holds more than the link"
        );
        let version = Command::new(&outer).arg("--version").output().unwrap();
        assert!(stdout_of(&version).contains("99.0.0"), "{version:?}");
    }

    #[tokio::test]
    async fn self_update_refuses_a_download_that_differs_from_the_digest() {
        let server = MockServer::start().await;
        mount_latest(&server, "v99.0.0", Some(json!(NEW_BINARY_DIGEST))).await;
        mount_asset(&server, b"#!/bin/sh\necho tampered\n").await;
        let install = Install::new();

        let output = install.self_update(&server, &[]);

        assert_refused(&install, &output, "does not match");
    }

    #[tokio::test]
    async fn self_update_refuses_an_asset_with_no_digest_field() {
        let server = MockServer::start().await;
        mount_latest(&server, "v99.0.0", None).await;
        mount_asset(&server, NEW_BINARY).await;
        let install = Install::new();

        let output = install.self_update(&server, &[]);

        assert_refused(&install, &output, "no digest");
    }

    #[tokio::test]
    async fn self_update_refuses_an_asset_with_a_null_digest() {
        let server = MockServer::start().await;
        mount_latest(&server, "v99.0.0", Some(Value::Null)).await;
        mount_asset(&server, NEW_BINARY).await;
        let install = Install::new();

        let output = install.self_update(&server, &[]);

        assert_refused(&install, &output, "no digest");
    }

    #[tokio::test]
    async fn self_update_refuses_a_digest_of_another_algorithm() {
        let server = MockServer::start().await;
        let sha512 = format!("sha512:{}", "ab".repeat(64));
        mount_latest(&server, "v99.0.0", Some(json!(sha512))).await;
        mount_asset(&server, NEW_BINARY).await;
        let install = Install::new();

        let output = install.self_update(&server, &[]);

        assert_refused(&install, &output, "unsupported digest");
    }

    #[tokio::test]
    async fn self_update_refuses_a_release_with_no_asset_for_this_platform() {
        let server = MockServer::start().await;
        let body = json!({
            "tag_name": "v99.0.0",
            "assets": [asset_entry(
                "active-collab-other-platform",
                &format!("{}/download/other", server.uri()),
                Some(json!(NEW_BINARY_DIGEST)),
            )],
        });
        mount_release_document(&server, 200, body).await;
        let install = Install::new();

        let output = install.self_update(&server, &[]);

        assert_refused(&install, &output, ASSET_NAME);
    }

    #[tokio::test]
    async fn self_update_refuses_when_the_release_lookup_answers_404() {
        let server = MockServer::start().await;
        mount_release_document(&server, 404, json!({ "message": "Not Found" })).await;
        let install = Install::new();

        let output = install.self_update(&server, &[]);

        assert_refused(&install, &output, "404");
    }

    #[tokio::test]
    async fn self_update_refuses_a_release_lookup_that_is_not_json() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/releases/latest"))
            .respond_with(ResponseTemplate::new(200).set_body_string("{not json"))
            .mount(&server)
            .await;
        let install = Install::new();

        let output = install.self_update(&server, &[]);

        assert_refused(&install, &output, "latest release");
    }

    #[tokio::test]
    async fn self_update_refuses_when_the_download_answers_500() {
        let server = MockServer::start().await;
        mount_latest(&server, "v99.0.0", Some(json!(NEW_BINARY_DIGEST))).await;
        Mock::given(method("GET"))
            .and(path(format!("/download/{ASSET_NAME}")))
            .respond_with(ResponseTemplate::new(500))
            .mount(&server)
            .await;
        let install = Install::new();

        let output = install.self_update(&server, &[]);

        assert_refused(&install, &output, "500");
    }

    #[tokio::test]
    async fn self_update_version_says_it_is_up_to_date_when_equal_with_or_without_the_v_prefix() {
        for tag in [RUNNING_VERSION.to_owned(), format!("v{RUNNING_VERSION}")] {
            let server = release_server(&tag).await;
            let install = Install::new();

            let output = install.self_update(&server, &[]);

            assert!(output.status.success(), "{tag}: {output:?}");
            let said = format!("{}{}", stdout_of(&output), stderr_of(&output));
            assert!(said.contains("up to date"), "{tag}: {said}");
            assert_eq!(asset_requests(&server).await, 0, "{tag}");
            install.assert_untouched();
        }
    }

    #[tokio::test]
    async fn self_update_version_replaces_when_the_release_is_newer_by_patch_minor_or_major() {
        for step in ["patch", "minor", "major"] {
            let server = release_server(&newer_by(step)).await;
            let install = Install::new();

            let output = install.self_update(&server, &[]);

            assert!(output.status.success(), "{step}: {output:?}");
            install.assert_replaced();
        }
    }

    #[tokio::test]
    async fn self_update_version_leaves_a_newer_running_version_alone() {
        let server = release_server("v0.0.1").await;
        let install = Install::new();

        let output = install.self_update(&server, &[]);

        assert!(output.status.success(), "{output:?}");
        assert_eq!(asset_requests(&server).await, 0);
        install.assert_untouched();
    }

    #[tokio::test]
    async fn self_update_version_refuses_a_malformed_tag() {
        for tag in ["nightly", "v1.2", "1.2.3.4", "v1.2.x", ""] {
            let server = release_server(tag).await;
            let install = Install::new();

            let output = install.self_update(&server, &[]);

            assert_refused(&install, &output, "tag");
            assert_eq!(asset_requests(&server).await, 0, "{tag:?}");
        }
    }

    #[tokio::test]
    async fn self_update_check_names_both_versions_for_a_newer_release_and_fetches_nothing() {
        let server = release_server("v99.0.0").await;
        let install = Install::new();

        let output = install.self_update(&server, &["--check"]);

        assert!(output.status.success(), "{output:?}");
        let said = stdout_of(&output);
        assert!(
            said.contains(RUNNING_VERSION) && said.contains("99.0.0"),
            "{said}"
        );
        assert_eq!(asset_requests(&server).await, 0);
        install.assert_untouched();
    }

    #[tokio::test]
    async fn self_update_check_names_both_versions_when_the_install_is_current() {
        let server = release_server(RUNNING_VERSION).await;
        let install = Install::new();

        let output = install.self_update(&server, &["--check"]);

        assert!(output.status.success(), "{output:?}");
        let said = stdout_of(&output);
        assert!(said.matches(RUNNING_VERSION).count() >= 2, "{said}");
        assert_eq!(asset_requests(&server).await, 0);
        install.assert_untouched();
    }

    #[tokio::test]
    async fn self_update_check_still_fails_on_a_malformed_tag() {
        let server = release_server("nightly").await;
        let install = Install::new();

        let output = install.self_update(&server, &["--check"]);

        assert_refused(&install, &output, "tag");
    }

    #[tokio::test]
    async fn self_update_check_still_fails_when_the_release_lookup_fails() {
        let server = MockServer::start().await;
        mount_release_document(&server, 500, json!({})).await;
        let install = Install::new();

        let output = install.self_update(&server, &["--check"]);

        assert_refused(&install, &output, "500");
    }

    fn only_json_line(output: &Output) -> Value {
        let text = stdout_of(output);
        assert_eq!(text.lines().count(), 1, "{output:?}");
        assert!(text.ends_with('\n'), "{text:?}");
        serde_json::from_str(&text).unwrap()
    }

    fn self_update_output_schema() -> Value {
        let env = Env::new(&[]);
        schema_command(&schema_contract(&env), "self-update")["output"].clone()
    }

    #[tokio::test]
    async fn self_update_json_prints_one_conforming_line_after_a_replacement() {
        let server = release_server("v99.0.0").await;
        let install = Install::new();

        let output = install.self_update(&server, &["--json"]);

        assert!(output.status.success(), "{output:?}");
        let line = only_json_line(&output);
        assert_conforms(&line, &self_update_output_schema(), "self-update");
        assert_eq!(
            line,
            json!({ "current": RUNNING_VERSION, "latest": "99.0.0", "updated": true })
        );
        install.assert_replaced();
    }

    #[tokio::test]
    async fn self_update_json_reports_no_update_when_the_install_is_current() {
        let server = release_server(&format!("v{RUNNING_VERSION}")).await;
        let install = Install::new();

        let output = install.self_update(&server, &["--json"]);

        assert!(output.status.success(), "{output:?}");
        let line = only_json_line(&output);
        assert_conforms(&line, &self_update_output_schema(), "self-update");
        assert_eq!(
            line,
            json!({ "current": RUNNING_VERSION, "latest": RUNNING_VERSION, "updated": false })
        );
    }

    #[tokio::test]
    async fn self_update_json_reports_no_update_with_check() {
        let server = release_server("v99.0.0").await;
        let install = Install::new();

        let output = install.self_update(&server, &["--check", "--json"]);

        assert!(output.status.success(), "{output:?}");
        let line = only_json_line(&output);
        assert_conforms(&line, &self_update_output_schema(), "self-update");
        assert_eq!(
            line,
            json!({ "current": RUNNING_VERSION, "latest": "99.0.0", "updated": false })
        );
        install.assert_untouched();
    }

    #[tokio::test]
    async fn self_update_json_writes_nothing_to_stdout_on_an_error() {
        let server = MockServer::start().await;
        mount_latest(&server, "v99.0.0", None).await;
        mount_asset(&server, NEW_BINARY).await;
        let install = Install::new();

        let output = install.self_update(&server, &["--json"]);

        assert_refused(&install, &output, "no digest");
    }

    #[tokio::test]
    async fn self_update_swap_never_opens_the_settings_store() {
        for args in [&[][..], &["--check"][..], &["--json"][..]] {
            let server = release_server("v99.0.0").await;
            let install = Install::new();

            let output = install.self_update(&server, args);

            assert!(output.status.success(), "{args:?}: {output:?}");
            assert!(
                !install.absent_store_dir().exists(),
                "{args:?}: the store directory was created"
            );
        }
    }
}

/// Runs of `ac` under a pseudo-terminal (util-linux `script`), so stderr is a
/// terminal, against a mock of the GitHub releases API.
#[cfg(unix)]
mod update_notice_e2e {
    use super::{seeded_env, stdout_of, Env};
    use serde_json::{json, Value};
    use std::io::{BufRead, BufReader, Write};
    use std::process::{Child, Command, Output, Stdio};
    use std::time::{Duration, Instant};
    use wiremock::matchers::{method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    const NOTICE: &str = "A new version of ac is available: 99.0.0";
    const KEYS: [&str; 3] = ["update_check_at", "update_latest", "update_notice_at"];

    fn latest_release(tag: &str, delay: Duration) -> Mock {
        Mock::given(method("GET"))
            .and(path("/releases/latest"))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_delay(delay)
                    .set_body_json(json!({ "tag_name": tag, "assets": [] })),
            )
    }

    async fn newer_release() -> MockServer {
        let github = MockServer::start().await;
        latest_release("v99.0.0", Duration::ZERO)
            .mount(&github)
            .await;
        github
    }

    /// `script` running `ac` with `command_line` after the binary, the
    /// environment of `env` and the releases API at `github`.
    fn script(env: &Env, github: &MockServer, command_line: &str) -> Command {
        let line = format!("'{}' {command_line}", env!("CARGO_BIN_EXE_ac"));
        let mut cmd = Command::new("script");
        cmd.args(["-qec", &line, "/dev/null"])
            .current_dir(env.dir.path())
            .env("AC_SELF_UPDATE_URL", github.uri());
        for (key, value) in env.command().get_envs() {
            if let Some(value) = value {
                cmd.env(key, value);
            }
        }
        cmd
    }

    fn under_terminal(env: &Env, github: &MockServer, command_line: &str) -> Output {
        script(env, github, command_line)
            .stdin(Stdio::null())
            .output()
            .unwrap()
    }

    fn stored(env: &Env, key: &str) -> Option<String> {
        let conn = rusqlite::Connection::open(&env.db).unwrap();
        conn.query_row("SELECT value FROM settings WHERE key = ?1", [key], |row| {
            row.get(0)
        })
        .ok()
    }

    async fn assert_no_lookup_and_no_keys(env: &Env, github: &MockServer, case: &str) {
        let requests = github.received_requests().await.unwrap();
        assert!(requests.is_empty(), "{case}: made {requests:?}");
        for key in KEYS {
            assert_eq!(stored(env, key), None, "{case}: stored {key}");
        }
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn update_notice_prints_after_the_output_and_looks_up_once_a_day() {
        let (_collab, env) = seeded_env().await;
        let github = MockServer::start().await;
        latest_release("v99.0.0", Duration::ZERO)
            .expect(1)
            .mount(&github)
            .await;

        let first = under_terminal(&env, &github, "setup list");

        let text = stdout_of(&first);
        assert!(first.status.success(), "{first:?}");
        let listed = text.find("alpha").unwrap_or_else(|| panic!("{text:?}"));
        let noticed = text.find(NOTICE).unwrap_or_else(|| panic!("{text:?}"));
        assert!(listed < noticed, "{text:?}");
        assert!(text.contains("(installed: "), "{text:?}");
        assert!(text.contains("\"ac self-update\""), "{text:?}");
        assert_eq!(stored(&env, "update_latest").as_deref(), Some("99.0.0"));
        for key in ["update_check_at", "update_notice_at"] {
            let value = stored(&env, key).unwrap_or_else(|| panic!("{key} not stored"));
            assert!(value.parse::<u64>().is_ok(), "{key}: {value}");
        }

        let second = under_terminal(&env, &github, "setup list");

        let text = stdout_of(&second);
        assert!(second.status.success(), "{second:?}");
        assert!(text.contains("alpha"), "{text:?}");
        assert!(!text.contains(NOTICE), "{text:?}");
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn update_notice_prints_nothing_and_does_not_wait_for_a_slow_lookup() {
        let (_collab, env) = seeded_env().await;
        let github = MockServer::start().await;
        latest_release("v99.0.0", Duration::from_secs(5))
            .mount(&github)
            .await;

        let started = Instant::now();
        let first = under_terminal(&env, &github, "setup list");
        let elapsed = started.elapsed();

        let text = stdout_of(&first);
        assert!(elapsed < Duration::from_secs(2), "{elapsed:?}");
        assert!(first.status.success(), "{first:?}");
        assert!(text.contains("alpha"), "{text:?}");
        assert!(!text.contains(NOTICE), "{text:?}");
        assert!(stored(&env, "update_check_at").is_some());
        assert_eq!(stored(&env, "update_latest"), None);

        let second = under_terminal(&env, &github, "setup list");

        assert!(second.status.success(), "{second:?}");
        let requests = github.received_requests().await.unwrap();
        assert_eq!(requests.len(), 1, "{requests:?}");
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn update_notice_prints_the_command_exit_code_unchanged() {
        let (_collab, env) = seeded_env().await;
        let github = newer_release().await;

        let output = under_terminal(&env, &github, "setup remove --name nobody");

        let own = env
            .command()
            .args(["setup", "remove", "--name", "nobody"])
            .output()
            .unwrap();
        assert_eq!(own.status.code(), Some(2), "{own:?}");
        assert_eq!(output.status.code(), own.status.code(), "{output:?}");
        assert!(stdout_of(&output).contains(NOTICE), "{output:?}");
    }

    /// A second connection on the store holding the write lock until dropped.
    fn hold_write_lock(env: &Env) -> rusqlite::Connection {
        let conn = rusqlite::Connection::open(&env.db).unwrap();
        conn.execute_batch("BEGIN IMMEDIATE").unwrap();
        conn
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn update_notice_locked_store_neither_delays_nor_changes_the_run() {
        let (_collab, env) = seeded_env().await;
        let github = newer_release().await;
        let lock = hold_write_lock(&env);

        let started = Instant::now();
        let output = under_terminal(&env, &github, "setup list");
        let elapsed = started.elapsed();

        let text = stdout_of(&output);
        assert!(elapsed < Duration::from_secs(2), "{elapsed:?}");
        assert!(output.status.success(), "{output:?}");
        assert!(text.contains("alpha"), "{text:?}");
        assert!(!text.contains(NOTICE), "{text:?}");
        drop(lock);
        assert_no_lookup_and_no_keys(&env, &github, "locked store").await;
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn update_notice_locked_store_released_before_the_run_prints_the_notice() {
        let (_collab, env) = seeded_env().await;
        let github = newer_release().await;
        drop(hold_write_lock(&env));

        let output = under_terminal(&env, &github, "setup list");

        assert!(output.status.success(), "{output:?}");
        assert!(stdout_of(&output).contains(NOTICE), "{output:?}");
    }

    /// A releases API base URL nothing listens on.
    fn refused_url() -> String {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        format!("http://{}", listener.local_addr().unwrap())
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn update_notice_lookup_fails_silently_and_is_not_retried_within_a_day() {
        let answering_500 = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/releases/latest"))
            .respond_with(ResponseTemplate::new(500).set_body_string("boom"))
            .mount(&answering_500)
            .await;
        let malformed_tag = MockServer::start().await;
        latest_release("nightly", Duration::ZERO)
            .mount(&malformed_tag)
            .await;
        let unused = MockServer::start().await;

        for (case, server, url) in [
            ("500", &answering_500, answering_500.uri()),
            ("malformed tag", &malformed_tag, malformed_tag.uri()),
            ("refused", &unused, refused_url()),
        ] {
            let (_collab, env) = seeded_env().await;
            let silent = script(&env, server, "setup list")
                .env("AC_NO_UPDATE_CHECK", "1")
                .stdin(Stdio::null())
                .output()
                .unwrap();

            let output = script(&env, server, "setup list")
                .env("AC_SELF_UPDATE_URL", &url)
                .stdin(Stdio::null())
                .output()
                .unwrap();

            assert_eq!(output.status.code(), silent.status.code(), "{case}");
            assert_eq!(stdout_of(&output), stdout_of(&silent), "{case}");
            assert!(output.stderr.is_empty(), "{case}: {output:?}");
            assert!(stored(&env, "update_check_at").is_some(), "{case}");
            assert_eq!(stored(&env, "update_latest"), None, "{case}");

            let again = script(&env, server, "setup list")
                .env("AC_SELF_UPDATE_URL", &url)
                .stdin(Stdio::null())
                .output()
                .unwrap();

            assert_eq!(stdout_of(&again), stdout_of(&silent), "{case}: second run");
            let lookups = server.received_requests().await.unwrap().len();
            let expected = if case == "refused" { 0 } else { 1 };
            assert_eq!(lookups, expected, "{case}: lookups over two runs");
        }
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn update_notice_silent_for_json_runs_the_contract_and_the_opt_out() {
        let (_collab, env) = seeded_env().await;
        let github = newer_release().await;

        for command_line in ["get 10/101 --json", "mine --json"] {
            let output = under_terminal(&env, &github, command_line);
            let text = stdout_of(&output);
            assert!(output.status.success(), "{command_line}: {output:?}");
            serde_json::from_str::<Value>(&text)
                .unwrap_or_else(|e| panic!("{command_line}: {e}: {text:?}"));
            assert_no_lookup_and_no_keys(&env, &github, command_line).await;
        }

        let schema = under_terminal(&env, &github, "schema");
        assert!(schema.status.success(), "{schema:?}");
        assert!(!stdout_of(&schema).contains(NOTICE));
        assert_no_lookup_and_no_keys(&env, &github, "schema").await;

        let opted_out = script(&env, &github, "setup list")
            .env("AC_NO_UPDATE_CHECK", "1")
            .stdin(Stdio::null())
            .output()
            .unwrap();
        let text = stdout_of(&opted_out);
        assert!(text.contains("alpha"), "{text:?}");
        assert!(!text.contains(NOTICE), "{text:?}");
        assert_no_lookup_and_no_keys(&env, &github, "AC_NO_UPDATE_CHECK=1").await;
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn update_notice_silent_when_stderr_is_not_a_terminal() {
        let (_collab, env) = seeded_env().await;
        let github = newer_release().await;

        let output = under_terminal(&env, &github, "setup list 2>stderr.txt");

        let text = stdout_of(&output);
        let stderr = std::fs::read_to_string(env.dir.path().join("stderr.txt")).unwrap();
        assert!(text.contains("alpha"), "{text:?}");
        assert!(!text.contains(NOTICE), "{text:?}");
        assert!(!stderr.contains(NOTICE), "{stderr:?}");
        assert_no_lookup_and_no_keys(&env, &github, "stderr redirected").await;

        let piped = env
            .command()
            .env("AC_SELF_UPDATE_URL", github.uri())
            .args(["setup", "list"])
            .output()
            .unwrap();
        assert!(piped.status.success(), "{piped:?}");
        assert!(!String::from_utf8_lossy(&piped.stderr).contains(NOTICE));
        assert_no_lookup_and_no_keys(&env, &github, "everything piped").await;
    }

    fn read_line_within(child: &mut Child, wait: Duration) -> Option<String> {
        let stdout = child.stdout.take().unwrap();
        let (sender, receiver) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                if line.contains("\"id\":1") && line.contains("\"result\"") {
                    sender.send(line).ok();
                    return;
                }
            }
        });
        receiver.recv_timeout(wait).ok()
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn update_notice_silent_in_an_mcp_session_under_a_terminal() {
        let (_collab, env) = seeded_env().await;
        let github = newer_release().await;
        let initialize = json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {
                "protocolVersion": "2025-03-26",
                "capabilities": {},
                "clientInfo": { "name": "notice-test", "version": "0" },
            },
        });
        let mut child = script(&env, &github, "mcp")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut stdin = child.stdin.take().unwrap();
        writeln!(stdin, "{initialize}").unwrap();

        let answer = read_line_within(&mut child, Duration::from_secs(20));

        tokio::time::sleep(Duration::from_millis(800)).await;
        child.kill().ok();
        child.wait().ok();
        let answer = answer.unwrap_or_else(|| panic!("no initialize answer"));
        assert!(!answer.contains(NOTICE), "{answer:?}");
        assert_no_lookup_and_no_keys(&env, &github, "mcp").await;
    }
}
