use serde_json::Value;
use std::io::Write;
use std::process::{Output, Stdio};
use wiremock::MockServer;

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

fn assert_declared_keys(map: &serde_json::Map<String, Value>, schema: &Value, at: &str) {
    for required in schema["required"].as_array().into_iter().flatten() {
        let key = required.as_str().unwrap();
        assert!(map.contains_key(key), "{at}: required key {key} is missing");
    }
    for key in map.keys() {
        assert!(
            schema["properties"].get(key).is_some(),
            "{at}: key {key} is not in the schema properties"
        );
    }
}

/// Checks `value` against the parts of a schema the outputs use: object
/// `properties` and `required`, array `items`, and a `type` that may be a list.
fn assert_conforms(value: &Value, schema: &Value, at: &str) {
    let kinds = declared_kinds(schema);
    let kind = json_kind(value);
    assert!(
        kinds.contains(&kind) || (kind == "integer" && kinds.contains(&"number")),
        "{at}: a {kind} where the schema says {kinds:?}"
    );
    if let (Value::Object(map), true) = (value, schema["properties"].is_object()) {
        assert_declared_keys(map, schema, at);
        for (key, inner) in map {
            assert_conforms(inner, &schema["properties"][key], &format!("{at}.{key}"));
        }
    }
    if let (Value::Array(items), true) = (value, schema["items"].is_object()) {
        for (index, item) in items.iter().enumerate() {
            assert_conforms(item, &schema["items"], &format!("{at}[{index}]"));
        }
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
