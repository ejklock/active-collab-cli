use super::*;
use crate::http::Http;
use serde_json::{json, Value};
use wiremock::matchers::{header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const TASKS_PATH: &str = "/api/v1/projects/665/tasks";

fn instance(base_url: &str) -> Instance {
    Instance {
        name: "testinst".to_owned(),
        base_url: base_url.to_owned(),
        email: "user@example.com".to_owned(),
        token: "tok".to_owned(),
        user_id: Some(1),
    }
}

fn request(name: &str) -> TaskCreateRequest<'_> {
    TaskCreateRequest {
        project_id: 665,
        name,
        body: "",
        html: false,
        list: None,
        assignee: None,
        estimate: None,
    }
}

struct Run {
    code: i32,
    out: String,
    err: String,
}

async fn run(server: &MockServer, request: &TaskCreateRequest<'_>, json: bool) -> Run {
    let inst = instance(&server.uri());
    let client = ActiveCollabClient::new(inst.clone(), Http::new().expect("http client builds"));
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = task_create_core(request, &inst, &client, json, &mut out, &mut err).await;
    Run {
        code,
        out: String::from_utf8(out).unwrap(),
        err: String::from_utf8(err).unwrap(),
    }
}

async fn server_replying(status: u16, reply: Value) -> MockServer {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path(TASKS_PATH))
        .and(header("x-angie-authapitoken", "tok"))
        .respond_with(ResponseTemplate::new(status).set_body_json(reply))
        .mount(&server)
        .await;
    server
}

async fn mount_read(server: &MockServer, route: &str, body: Value) {
    Mock::given(method("GET"))
        .and(path(route))
        .respond_with(ResponseTemplate::new(200).set_body_json(body))
        .mount(server)
        .await;
}

async fn mount_directory(server: &MockServer) {
    mount_read(
        server,
        "/api/v1/projects/665/task-lists",
        json!([{ "id": 12, "name": "Revisão" }, { "id": 13, "name": "Done" }, { "id": 14, "name": "done" }]),
    )
    .await;
    mount_read(
        server,
        "/api/v1/users",
        json!([{ "id": 9, "display_name": "Jane Doe" }]),
    )
    .await;
    mount_read(
        server,
        "/api/v1/job-types",
        json!([
            { "id": 2, "name": "Design", "is_default": false },
            { "id": 3, "name": "Development", "is_default": true }
        ]),
    )
    .await;
}

async fn posts(server: &MockServer) -> Vec<Value> {
    server
        .received_requests()
        .await
        .unwrap()
        .into_iter()
        .filter(|request| request.method.as_str() == "POST")
        .map(|request| serde_json::from_slice(&request.body).unwrap())
        .collect()
}

#[tokio::test]
async fn name_alone_posts_only_the_trimmed_name() {
    let server = server_replying(200, json!({ "single": { "id": 75159 } })).await;
    let run = run(&server, &request("  Fix <b> & tag  "), false).await;
    assert_eq!(run.code, 0, "{}", run.err);
    assert_eq!(
        posts(&server).await,
        vec![json!({ "name": "Fix <b> & tag" })]
    );
    let url = format!("{}/projects/665/tasks/75159", server.uri());
    assert!(run.out.contains("665/75159"), "{}", run.out);
    assert!(run.out.contains(&url), "{}", run.out);
}

#[tokio::test]
async fn every_field_is_resolved_into_one_post_and_reported() {
    let server = server_replying(201, json!({ "single": { "id": 75159 } })).await;
    mount_directory(&server).await;
    let request = TaskCreateRequest {
        body: "first <p>\nsecond\n\nthird",
        list: Some("REVISÃO"),
        assignee: Some("jane doe"),
        estimate: Some(2.5),
        ..request("Say \"hi\"")
    };
    let run = run(&server, &request, true).await;
    assert_eq!(run.code, 0, "{}", run.err);
    assert_eq!(
        posts(&server).await,
        vec![json!({
            "name": "Say \"hi\"",
            "body": "<p>first &lt;p&gt;<br>second</p><p>third</p>",
            "task_list_id": 12,
            "assignee_id": 9,
            "estimate": 2.5,
            "job_type_id": 3,
        })]
    );
    assert_eq!(run.out.lines().count(), 1, "{}", run.out);
    assert_eq!(
        serde_json::from_str::<Value>(&run.out).unwrap(),
        json!({
            "ok": true,
            "ref": "665/75159",
            "task_id": 75159,
            "project_id": 665,
            "name": "Say \"hi\"",
            "url": format!("{}/projects/665/tasks/75159", server.uri()),
            "assignee_id": 9,
            "estimate": 2.5,
            "task_list_id": 12,
            "task_list": "Revisão",
        })
    );
}

#[tokio::test]
async fn html_body_is_sent_unchanged() {
    let server = server_replying(200, json!({ "single": { "id": 1 } })).await;
    let request = TaskCreateRequest {
        body: "<p><strong>x</strong></p>\n",
        html: true,
        ..request("n")
    };
    assert_eq!(run(&server, &request, false).await.code, 0);
    assert_eq!(
        posts(&server).await[0]["body"],
        "<p><strong>x</strong></p>\n"
    );
}

#[tokio::test]
async fn a_flat_reply_gives_the_id_and_unasked_fields_are_left_out_of_the_result() {
    let server = server_replying(200, json!({ "id": 7, "estimate": 0 })).await;
    let run = run(&server, &request("n"), true).await;
    let result: Value = serde_json::from_str(&run.out).unwrap();
    assert_eq!(result["ref"], "665/7");
    for absent in ["assignee_id", "estimate", "task_list_id", "task_list"] {
        assert!(result.get(absent).is_none(), "{absent} in {result}");
    }
}

#[tokio::test]
async fn usage_errors_exit_2_before_any_request() {
    let cases = [
        TaskCreateRequest {
            project_id: 0,
            ..request("n")
        },
        request(" \n"),
        TaskCreateRequest {
            estimate: Some(-1.0),
            ..request("n")
        },
        TaskCreateRequest {
            estimate: Some(f64::NAN),
            ..request("n")
        },
        TaskCreateRequest {
            estimate: Some(f64::INFINITY),
            ..request("n")
        },
    ];
    let server = server_replying(200, json!({ "single": { "id": 1 } })).await;
    for (index, case) in cases.iter().enumerate() {
        let run = run(&server, case, true).await;
        assert_eq!(run.code, 2, "case {index}: {}", run.out);
        assert!(!run.err.is_empty(), "case {index}");
    }
    assert!(server.received_requests().await.unwrap().is_empty());
}

#[tokio::test]
async fn an_unresolved_list_or_assignee_exits_2_and_creates_nothing() {
    let server = server_replying(200, json!({ "single": { "id": 1 } })).await;
    mount_directory(&server).await;
    for (list, assignee, expected) in [
        (Some("Backlog"), None, "12 Revisão"),
        (Some("99"), None, "12 Revisão"),
        (Some("DONE"), None, "14 done"),
        (Some("12"), Some("Nobody"), "Nobody"),
    ] {
        let request = TaskCreateRequest {
            list,
            assignee,
            ..request("n")
        };
        let run = run(&server, &request, true).await;
        assert_eq!(run.code, 2, "{list:?} {assignee:?}: {}", run.out);
        assert!(run.err.contains(expected), "{}", run.err);
    }
    assert!(posts(&server).await.is_empty());
}

#[tokio::test]
async fn an_estimate_without_any_job_type_creates_nothing() {
    let server = server_replying(200, json!({ "single": { "id": 1 } })).await;
    mount_read(&server, "/api/v1/job-types", json!([])).await;
    let request = TaskCreateRequest {
        estimate: Some(1.0),
        ..request("n")
    };
    let run = run(&server, &request, true).await;
    assert_eq!(run.code, 1);
    assert!(run.out.contains("no job type available"), "{}", run.out);
    assert!(posts(&server).await.is_empty());
}

#[tokio::test]
async fn a_zero_estimate_needs_no_job_type() {
    let server = server_replying(200, json!({ "single": { "id": 1 } })).await;
    let request = TaskCreateRequest {
        estimate: Some(0.0),
        ..request("n")
    };
    assert_eq!(run(&server, &request, true).await.code, 0);
    assert_eq!(
        posts(&server).await,
        vec![json!({ "name": "n", "estimate": 0.0 })]
    );
}

#[tokio::test]
async fn failed_writes_exit_1_with_the_error_object() {
    for (status, reply, expected) in [
        (401, json!({}), "ac setup add"),
        (404, json!({}), "HTTP 404 creating a task in project 665"),
        (500, json!({}), "HTTP 500 creating a task in project 665"),
        (200, json!({ "single": {} }), "the task may exist"),
        (200, json!([]), "the task may exist"),
    ] {
        let server = server_replying(status, reply).await;
        let run = run(&server, &request("n"), true).await;
        assert_eq!(run.code, 1, "{status}");
        let result: Value = serde_json::from_str(&run.out).unwrap();
        assert_eq!(result["ok"], false, "{result}");
        let error = result["error"].as_str().unwrap();
        assert!(error.contains(expected), "{error}");
    }
}
