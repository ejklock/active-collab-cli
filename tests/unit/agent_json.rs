use super::*;
use serde_json::{json, Value};
use std::collections::HashMap;

fn open_task() -> Value {
    json!({
        "id": 75159,
        "project_id": 665,
        "project_name": "Acme Project",
        "name": "Fix the widget",
        "is_completed": false,
        "assignee_id": 12,
        "start_on": 1735776000_i64,
        "due_on": 1736380800_i64,
        "estimate": 8,
        "tracked_time": 3,
        "body": "<p>Do the <b>thing</b></p>",
    })
}

fn completed_task() -> Value {
    json!({
        "id": 100,
        "project_id": 1,
        "project_name": "Beta",
        "name": "Old task",
        "is_completed": true,
        "assignee_id": Value::Null,
        "estimate": 0,
        "tracked_time": 0,
        "body": "",
    })
}

fn user_map_with_12() -> HashMap<i64, String> {
    let mut m = HashMap::new();
    m.insert(12, "Jane Doe".to_string());
    m
}

fn sample_comments() -> Vec<Value> {
    vec![json!({
        "created_by_name": "John",
        "created_by_id": 7,
        "created_on": 1736000000_i64,
        "body": "<em>Nice</em>",
    })]
}

#[test]
fn task_object_ref_equals_project_id_slash_task_id() {
    let obj = task_object(&open_task(), &[], &user_map_with_12(), "work", false);
    assert_eq!(obj["ref"], "665/75159", "ref must be project_id/task_id");
}

#[test]
fn task_object_open_status_is_literal_open() {
    let obj = task_object(&open_task(), &[], &user_map_with_12(), "work", false);
    assert_eq!(obj["status"], "open", "open task must have status 'open'");
}

#[test]
fn task_object_completed_status_is_literal_completed() {
    let obj = task_object(&completed_task(), &[], &HashMap::new(), "work", false);
    assert_eq!(
        obj["status"], "completed",
        "completed task must have status 'completed'"
    );
}

#[test]
fn task_object_assignee_resolved_from_user_map() {
    let obj = task_object(&open_task(), &[], &user_map_with_12(), "work", false);
    assert_eq!(
        obj["assignee"], "Jane Doe",
        "assignee must be resolved name when id is in user_map"
    );
    assert_eq!(obj["assignee_id"], 12);
}

#[test]
fn task_object_assignee_null_when_id_not_in_user_map() {
    let obj = task_object(&open_task(), &[], &HashMap::new(), "work", false);
    assert_eq!(
        obj["assignee"],
        Value::Null,
        "assignee must be null when assignee_id not in user_map"
    );
    assert_eq!(
        obj["assignee_id"], 12,
        "assignee_id must still be set even when name not found"
    );
}

#[test]
fn task_object_assignee_and_id_null_when_no_assignee_id() {
    let obj = task_object(&completed_task(), &[], &HashMap::new(), "work", false);
    assert_eq!(
        obj["assignee"],
        Value::Null,
        "assignee must be null when no assignee_id"
    );
    assert_eq!(
        obj["assignee_id"],
        Value::Null,
        "assignee_id must be null when absent from task"
    );
}

#[test]
fn task_object_no_comments_flag_yields_empty_comments_array() {
    let obj = task_object(
        &open_task(),
        &sample_comments(),
        &user_map_with_12(),
        "work",
        true,
    );
    assert_eq!(
        obj["comments"],
        Value::Array(vec![]),
        "no_comments=true must produce empty comments array"
    );
}

#[test]
fn task_object_with_comments_includes_them_when_flag_false() {
    let obj = task_object(
        &open_task(),
        &sample_comments(),
        &user_map_with_12(),
        "work",
        false,
    );
    let arr = obj["comments"].as_array().unwrap();
    assert_eq!(
        arr.len(),
        1,
        "one comment must appear when no_comments=false"
    );
    assert_eq!(arr[0]["author"], "John");
    assert_eq!(arr[0]["author_id"], 7);
    assert_eq!(arr[0]["body"], "Nice");
}

#[test]
fn task_object_absent_dates_are_json_null() {
    let task = json!({
        "id": 1,
        "project_id": 2,
        "project_name": "",
        "name": "no dates",
        "is_completed": false,
        "estimate": 0,
        "tracked_time": 0,
        "body": "",
    });
    let obj = task_object(&task, &[], &HashMap::new(), "inst", false);
    assert_eq!(
        obj["start_on"],
        Value::Null,
        "absent start_on must be JSON null"
    );
    assert_eq!(
        obj["due_on"],
        Value::Null,
        "absent due_on must be JSON null"
    );
}

#[test]
fn task_object_present_dates_are_strings() {
    let obj = task_object(&open_task(), &[], &user_map_with_12(), "work", false);
    assert!(
        obj["start_on"].as_str().is_some(),
        "present start_on must be a string"
    );
    assert!(
        obj["due_on"].as_str().is_some(),
        "present due_on must be a string"
    );
}

#[test]
fn task_object_assets_each_have_name_and_url() {
    let task = json!({
        "id": 1,
        "project_id": 2,
        "project_name": "",
        "name": "asset task",
        "is_completed": false,
        "estimate": 0,
        "tracked_time": 0,
        "body": "",
        "attachments": [{"name": "spec.pdf", "url": "https://cdn.example.com/spec.pdf"}],
    });
    let obj = task_object(&task, &[], &HashMap::new(), "inst", false);
    let assets = obj["assets"].as_array().unwrap();
    assert_eq!(assets.len(), 1, "one attachment must appear as an asset");
    assert_eq!(assets[0]["name"], "spec.pdf");
    assert_eq!(assets[0]["url"], "https://cdn.example.com/spec.pdf");
}

#[test]
fn task_object_description_strips_html() {
    let obj = task_object(&open_task(), &[], &user_map_with_12(), "work", false);
    let desc = obj["description"].as_str().unwrap();
    assert!(
        !desc.contains('<'),
        "description must not contain HTML tags"
    );
    assert!(
        desc.contains("thing"),
        "description must contain text content"
    );
}

#[test]
fn task_object_serializes_to_single_minified_line() {
    let obj = task_object(
        &open_task(),
        &sample_comments(),
        &user_map_with_12(),
        "work",
        false,
    );
    let line = serde_json::to_string(&obj).unwrap();
    assert!(
        !line.contains('\n'),
        "minified JSON must not contain newlines: {line}"
    );
    assert!(
        !line.contains("  "),
        "minified JSON must not have 2-space indent: {line}"
    );
}

#[test]
fn task_object_url_contains_project_and_task_ids() {
    let obj = task_object(
        &open_task(),
        &[],
        &user_map_with_12(),
        "https://collab.example.com",
        false,
    );
    let url = obj["url"].as_str().unwrap();
    assert!(
        url.contains("/projects/665/tasks/75159"),
        "url must contain the project and task path: {url}"
    );
    assert!(
        url.starts_with("https://collab.example.com"),
        "url must start with instance base: {url}"
    );
}

#[test]
fn task_object_carries_instance_name() {
    let obj = task_object(&open_task(), &[], &user_map_with_12(), "myinst", false);
    assert_eq!(obj["instance"], "myinst");
}

#[test]
fn task_object_has_all_required_top_level_keys() {
    let obj = task_object(&open_task(), &[], &user_map_with_12(), "work", false);
    for key in &[
        "ref",
        "instance",
        "project_id",
        "task_id",
        "name",
        "status",
        "assignee",
        "assignee_id",
        "project_name",
        "start_on",
        "due_on",
        "estimate_hours",
        "logged_hours",
        "url",
        "description",
        "assets",
        "comments",
    ] {
        assert!(
            obj.get(key).is_some(),
            "task_object must contain key '{key}'"
        );
    }
}

fn sample_mine_rows() -> Vec<crate::render::MineTableRow> {
    vec![
        crate::render::MineTableRow {
            instance: "work".to_owned(),
            project_id: 665,
            task_number: 100,
            task_id: 75159,
            name: "Fix the widget".to_owned(),
            due_on: None,
            task_list_id: None,
            task_list: None,
            labels: Vec::new(),
            phase: crate::board::Phase::default(),
            flagged: false,
            project_name: None,
            estimate: None,
            logged_week: None,
            logged_total: None,
        },
        crate::render::MineTableRow {
            instance: "personal".to_owned(),
            project_id: 10,
            task_number: 5,
            task_id: 500,
            name: "Another task".to_owned(),
            task_list_id: None,
            task_list: None,
            labels: Vec::new(),
            phase: crate::board::Phase::default(),
            flagged: false,
            due_on: None,
            project_name: None,
            estimate: None,
            logged_week: None,
            logged_total: None,
        },
    ]
}

#[test]
fn mine_object_count_matches_row_count() {
    let rows = sample_mine_rows();
    let obj = mine_object(&rows);
    assert_eq!(obj["count"], 2, "count must equal number of rows");
}

#[test]
fn mine_object_tasks_array_length_matches_count() {
    let rows = sample_mine_rows();
    let obj = mine_object(&rows);
    let tasks = obj["tasks"].as_array().expect("tasks must be an array");
    assert_eq!(tasks.len(), 2, "tasks array length must equal count");
}

#[test]
fn mine_object_task_ref_is_project_id_slash_task_id() {
    let rows = sample_mine_rows();
    let obj = mine_object(&rows);
    let tasks = obj["tasks"].as_array().unwrap();
    assert_eq!(
        tasks[0]["ref"], "665/75159",
        "ref must be project_id/task_id"
    );
    assert_eq!(tasks[1]["ref"], "10/500", "ref must be project_id/task_id");
}

#[test]
fn mine_object_task_has_all_required_fields() {
    let rows = sample_mine_rows();
    let obj = mine_object(&rows);
    let task = &obj["tasks"].as_array().unwrap()[0];
    for key in &[
        "ref",
        "instance",
        "project_id",
        "task_number",
        "task_id",
        "name",
    ] {
        assert!(
            task.get(key).is_some(),
            "mine task must contain key '{key}'"
        );
    }
}

#[test]
fn mine_object_task_field_values_match_row() {
    let rows = sample_mine_rows();
    let obj = mine_object(&rows);
    let task = &obj["tasks"].as_array().unwrap()[0];
    assert_eq!(task["instance"], "work");
    assert_eq!(task["project_id"], 665);
    assert_eq!(task["task_number"], 100);
    assert_eq!(task["task_id"], 75159);
    assert_eq!(task["name"], "Fix the widget");
}

#[test]
fn mine_object_serializes_to_single_minified_line() {
    let rows = sample_mine_rows();
    let obj = mine_object(&rows);
    let line = serde_json::to_string(&obj).unwrap();
    assert!(
        !line.contains('\n'),
        "minified JSON must not contain newlines: {line}"
    );
    assert!(
        !line.contains("  "),
        "minified JSON must not have 2-space indent: {line}"
    );
}

#[test]
fn mine_object_empty_rows_yields_count_zero_and_empty_tasks() {
    let obj = mine_object(&[]);
    assert_eq!(obj["count"], 0, "empty rows must yield count 0");
    let tasks = obj["tasks"].as_array().expect("tasks must be present");
    assert!(tasks.is_empty(), "empty rows must yield empty tasks array");
}

fn sample_task_row(
    task_id: i64,
    task_number: i64,
    name: &str,
    project_id: i64,
) -> crate::tui::model::TaskRow {
    crate::tui::model::TaskRow {
        task_id,
        task_number,
        name: name.to_owned(),
        instance: "work".to_owned(),
        project_id,
        phase: Default::default(),
        flagged: false,
        task_list: None,
        due_on: None,
        project_name: None,
        estimate: None,
        logged_week: None,
        logged_total: None,
    }
}

fn sample_project_groups() -> Vec<crate::tui::model::ProjectGroup> {
    vec![
        crate::tui::model::ProjectGroup {
            project_id: 665,
            project_name: "Acme Project".to_owned(),
            instance: "work".to_owned(),
            tasks: vec![
                sample_task_row(75159, 100, "Fix the widget", 665),
                sample_task_row(75200, 101, "Add the feature", 665),
            ],
        },
        crate::tui::model::ProjectGroup {
            project_id: 10,
            project_name: "Beta Project".to_owned(),
            instance: "personal".to_owned(),
            tasks: vec![sample_task_row(500, 5, "Another task", 10)],
        },
    ]
}

#[test]
fn browse_object_has_projects_array_at_top_level() {
    let obj = browse_object(&sample_project_groups());
    assert!(
        obj.get("projects").is_some(),
        "browse_object must have a 'projects' key"
    );
    let projects = obj["projects"]
        .as_array()
        .expect("projects must be an array");
    assert_eq!(projects.len(), 2, "projects length must match group count");
}

#[test]
fn browse_object_project_has_all_required_fields() {
    let obj = browse_object(&sample_project_groups());
    let project = &obj["projects"].as_array().unwrap()[0];
    for key in &[
        "project_id",
        "project_name",
        "instance",
        "task_count",
        "tasks",
    ] {
        assert!(
            project.get(key).is_some(),
            "project must contain key '{key}'"
        );
    }
}

#[test]
fn browse_object_project_field_values_match_group() {
    let obj = browse_object(&sample_project_groups());
    let project = &obj["projects"].as_array().unwrap()[0];
    assert_eq!(project["project_id"], 665);
    assert_eq!(project["project_name"], "Acme Project");
    assert_eq!(project["instance"], "work");
}

#[test]
fn browse_object_task_count_equals_group_tasks_len() {
    let obj = browse_object(&sample_project_groups());
    let projects = obj["projects"].as_array().unwrap();
    assert_eq!(
        projects[0]["task_count"], 2,
        "task_count must equal group.tasks.len()"
    );
    assert_eq!(
        projects[1]["task_count"], 1,
        "task_count must equal group.tasks.len()"
    );
}

#[test]
fn browse_object_task_ref_uses_group_project_id_and_row_task_id() {
    let obj = browse_object(&sample_project_groups());
    let tasks = obj["projects"].as_array().unwrap()[0]["tasks"]
        .as_array()
        .unwrap();
    assert_eq!(
        tasks[0]["ref"], "665/75159",
        "ref must be group.project_id/task_id"
    );
    assert_eq!(
        tasks[1]["ref"], "665/75200",
        "ref must be group.project_id/task_id"
    );
}

#[test]
fn browse_object_task_has_all_required_fields() {
    let obj = browse_object(&sample_project_groups());
    let task = &obj["projects"].as_array().unwrap()[0]["tasks"]
        .as_array()
        .unwrap()[0];
    for key in &["ref", "task_number", "task_id", "name"] {
        assert!(task.get(key).is_some(), "task must contain key '{key}'");
    }
}

#[test]
fn browse_object_task_field_values_match_row() {
    let obj = browse_object(&sample_project_groups());
    let task = &obj["projects"].as_array().unwrap()[0]["tasks"]
        .as_array()
        .unwrap()[0];
    assert_eq!(task["task_number"], 100);
    assert_eq!(task["task_id"], 75159);
    assert_eq!(task["name"], "Fix the widget");
}

#[test]
fn browse_object_serializes_to_single_minified_line() {
    let obj = browse_object(&sample_project_groups());
    let line = serde_json::to_string(&obj).unwrap();
    assert!(
        !line.contains('\n'),
        "minified JSON must not contain newlines: {line}"
    );
    assert!(
        !line.contains("  "),
        "minified JSON must not have 2-space indent: {line}"
    );
}

#[test]
fn browse_object_empty_groups_yields_empty_projects_array() {
    let obj = browse_object(&[]);
    let projects = obj["projects"]
        .as_array()
        .expect("projects must be present");
    assert!(
        projects.is_empty(),
        "empty groups must yield empty projects array"
    );
}

#[test]
fn comment_result_exact_minified_string() {
    let line = comment_result(123, 75346, 524);
    assert_eq!(
        line, r#"{"ok":true,"comment_id":123,"task_id":75346,"project_id":524}"#,
        "comment_result must match the exact minified contract"
    );
}

#[test]
fn comment_result_is_valid_json_with_ok_true() {
    let line = comment_result(1, 2, 3);
    let obj: serde_json::Value = serde_json::from_str(&line).expect("must be valid JSON");
    assert_eq!(obj["ok"], true);
    assert_eq!(obj["comment_id"], 1);
    assert_eq!(obj["task_id"], 2);
    assert_eq!(obj["project_id"], 3);
}

#[test]
fn comment_result_is_single_minified_line() {
    let line = comment_result(100, 200, 300);
    assert!(
        !line.contains('\n'),
        "comment_result must not contain newlines: {line:?}"
    );
    assert!(
        !line.contains("  "),
        "comment_result must not contain 2-space indent: {line:?}"
    );
}

#[test]
fn comment_error_exact_minified_string() {
    let line = comment_error("HTTP 403 posting comment to task 524/75346");
    let obj: serde_json::Value = serde_json::from_str(&line).expect("must be valid JSON");
    assert_eq!(obj["ok"], false, "ok must be false in error shape");
    assert!(
        obj.get("error").is_some(),
        "error field must be present: {obj}"
    );
    assert!(
        obj["error"].as_str().unwrap_or("").contains("403"),
        "error message must contain the provided reason"
    );
}

#[test]
fn comment_error_is_single_minified_line() {
    let line = comment_error("some failure");
    assert!(
        !line.contains('\n'),
        "comment_error must not contain newlines: {line:?}"
    );
}

#[test]
fn time_result_exact_minified_string() {
    let line = time_result(901, 75346, 524, 1.5);
    assert_eq!(
        line, r#"{"ok":true,"time_record_id":901,"task_id":75346,"project_id":524,"hours":1.5}"#,
        "time_result must match the exact minified contract"
    );
}

#[test]
fn time_result_is_valid_json_with_ok_true() {
    let line = time_result(1, 2, 3, 4.0);
    let obj: serde_json::Value = serde_json::from_str(&line).expect("must be valid JSON");
    assert_eq!(obj["ok"], true);
    assert_eq!(obj["time_record_id"], 1);
    assert_eq!(obj["task_id"], 2);
    assert_eq!(obj["project_id"], 3);
    assert_eq!(obj["hours"], 4.0);
}

#[test]
fn task_result_status_only_carries_only_status() {
    let line = task_result(75346, 524, Some(true), None, None, None);
    assert_eq!(
        line, r#"{"ok":true,"task_id":75346,"project_id":524,"status":"completed"}"#,
        "task_result must carry only the applied status field"
    );
}

#[test]
fn task_result_open_status_renders_open_literal() {
    let line = task_result(75346, 524, Some(false), None, None, None);
    assert_eq!(
        line,
        r#"{"ok":true,"task_id":75346,"project_id":524,"status":"open"}"#,
    );
}

#[test]
fn task_result_assignee_only_carries_only_assignee_id() {
    let line = task_result(75346, 524, None, Some(9), None, None);
    assert_eq!(
        line,
        r#"{"ok":true,"task_id":75346,"project_id":524,"assignee_id":9}"#,
    );
}

#[test]
fn task_result_estimate_only_carries_only_estimate() {
    let line = task_result(75346, 524, None, None, Some(8.5), None);
    assert_eq!(
        line,
        r#"{"ok":true,"task_id":75346,"project_id":524,"estimate":8.5}"#,
    );
}

#[test]
fn task_result_all_fields_present_when_all_applied() {
    let line = task_result(75346, 524, Some(true), Some(9), Some(8.0), None);
    let obj: serde_json::Value = serde_json::from_str(&line).expect("must be valid JSON");
    assert_eq!(obj["ok"], true);
    assert_eq!(obj["task_id"], 75346);
    assert_eq!(obj["project_id"], 524);
    assert_eq!(obj["status"], "completed");
    assert_eq!(obj["assignee_id"], 9);
    assert_eq!(obj["estimate"], 8.0);
}

#[test]
fn task_result_no_fields_applied_omits_every_optional_key() {
    let line = task_result(75346, 524, None, None, None, None);
    assert_eq!(line, r#"{"ok":true,"task_id":75346,"project_id":524}"#,);
}

#[test]
fn task_result_is_single_minified_line() {
    let line = task_result(75346, 524, Some(true), Some(9), Some(8.0), None);
    assert!(
        !line.contains('\n'),
        "task_result must not contain newlines: {line:?}"
    );
    assert!(
        !line.contains("  "),
        "task_result must not contain 2-space indent: {line:?}"
    );
}

#[test]
fn task_result_list_move_adds_id_and_name_after_the_other_keys() {
    let list = TaskList {
        id: 12,
        name: "In progress".to_string(),
    };
    let line = task_result(75346, 524, Some(true), Some(9), Some(8.0), Some(&list));
    assert_eq!(
        line,
        r#"{"ok":true,"task_id":75346,"project_id":524,"status":"completed","assignee_id":9,"estimate":8,"task_list_id":12,"task_list":"In progress"}"#,
    );
}

#[test]
fn task_result_list_name_with_quote_and_backslash_round_trips() {
    let list = TaskList {
        id: 7,
        name: r#"Q "A" \ Revisão"#.to_string(),
    };
    let line = task_result(75346, 524, None, None, None, Some(&list));
    let obj: serde_json::Value = serde_json::from_str(&line).expect("must be valid JSON");
    assert_eq!(obj["task_list_id"], 7);
    assert_eq!(obj["task_list"], list.name.as_str());
}

#[test]
fn time_result_is_single_minified_line() {
    let line = time_result(100, 200, 300, 0.5);
    assert!(
        !line.contains('\n'),
        "time_result must not contain newlines: {line:?}"
    );
    assert!(
        !line.contains("  "),
        "time_result must not contain 2-space indent: {line:?}"
    );
}

fn names(list: &[&str]) -> Vec<String> {
    list.iter().map(|name| (*name).to_owned()).collect()
}

fn task_list(id: i64, name: &str) -> TaskList {
    TaskList {
        id,
        name: name.to_owned(),
    }
}

#[test]
fn write_result_bytes_of_a_comment_keep_the_written_key_order() {
    assert_eq!(
        comment_result(123, 75346, 524),
        r#"{"ok":true,"comment_id":123,"task_id":75346,"project_id":524}"#
    );
}

#[test]
fn write_result_bytes_of_a_comment_with_attachments_sort_the_keys() {
    assert_eq!(
        attached_comment_result(123, 75346, 524, &[]),
        r#"{"attachments":[],"comment_id":123,"ok":true,"project_id":524,"task_id":75346}"#
    );
    assert_eq!(
        attached_comment_result(123, 75346, 524, &names(&["report.pdf"])),
        r#"{"attachments":["report.pdf"],"comment_id":123,"ok":true,"project_id":524,"task_id":75346}"#
    );
    assert_eq!(
        attached_comment_result(123, 75346, 524, &names(&[r#"Relatório "v2".pdf"#, "b.png"])),
        r#"{"attachments":["Relatório \"v2\".pdf","b.png"],"comment_id":123,"ok":true,"project_id":524,"task_id":75346}"#
    );
}

#[test]
fn write_result_bytes_of_a_task_attach_sort_the_keys() {
    assert_eq!(
        task_attach_result(75346, 524, &names(&["a.png", "b.png"])),
        r#"{"attachments":["a.png","b.png"],"ok":true,"project_id":524,"task_id":75346}"#
    );
}

#[test]
fn write_result_bytes_of_a_failure_escape_the_reason() {
    assert_eq!(
        comment_error("HTTP 403 posting comment to task 524/75346"),
        r#"{"ok":false,"error":"HTTP 403 posting comment to task 524/75346"}"#
    );
    assert_eq!(
        comment_error("He said \"no\" \\ path\nline é"),
        r#"{"ok":false,"error":"He said \"no\" \\ path\nline é"}"#
    );
}

#[test]
fn write_result_bytes_of_a_time_record_print_hours_without_a_trailing_zero() {
    let line = |hours| time_result(901, 75346, 524, hours);
    let expected = |hours: &str| {
        format!(
            r#"{{"ok":true,"time_record_id":901,"task_id":75346,"project_id":524,"hours":{hours}}}"#
        )
    };
    assert_eq!(line(2.0), expected("2"));
    assert_eq!(line(1.5), expected("1.5"));
    assert_eq!(line(0.25), expected("0.25"));
    assert_eq!(line(0.1), expected("0.1"));
}

#[test]
fn write_result_bytes_of_a_task_edit_carry_only_the_applied_fields() {
    let head = r#"{"ok":true,"task_id":75346,"project_id":524"#;
    let edit = |completed, assignee, estimate, list: Option<&TaskList>| {
        task_result(75346, 524, completed, assignee, estimate, list)
    };
    assert_eq!(edit(None, None, None, None), format!("{head}}}"));
    assert_eq!(
        edit(Some(true), None, None, None),
        format!(r#"{head},"status":"completed"}}"#)
    );
    assert_eq!(
        edit(Some(false), None, None, None),
        format!(r#"{head},"status":"open"}}"#)
    );
    assert_eq!(
        edit(None, Some(9), None, None),
        format!(r#"{head},"assignee_id":9}}"#)
    );
    assert_eq!(
        edit(None, None, Some(3.0), None),
        format!(r#"{head},"estimate":3}}"#)
    );
    assert_eq!(
        edit(None, None, Some(2.5), None),
        format!(r#"{head},"estimate":2.5}}"#)
    );
    assert_eq!(
        edit(None, None, None, Some(&task_list(12, "In progress"))),
        format!(r#"{head},"task_list_id":12,"task_list":"In progress"}}"#)
    );
    assert_eq!(
        edit(None, None, None, Some(&task_list(7, r#"Q "A""#))),
        format!(r#"{head},"task_list_id":7,"task_list":"Q \"A\""}}"#)
    );
    assert_eq!(
        edit(
            Some(true),
            Some(9),
            Some(3.0),
            Some(&task_list(12, "In progress"))
        ),
        format!(
            r#"{head},"status":"completed","assignee_id":9,"estimate":3,"task_list_id":12,"task_list":"In progress"}}"#
        )
    );
}

#[test]
fn write_result_bytes_of_a_created_task_sort_the_keys_and_keep_the_optional_ones_apart() {
    let list = task_list(6, "Review");
    let bare = CreatedTask {
        task_id: 75400,
        project_id: 10,
        name: r#"Fix "login" é"#,
        assignee_id: None,
        estimate: None,
        task_list: None,
    };
    assert_eq!(
        task_create_result(&bare, "https://collab.example.com/"),
        r#"{"name":"Fix \"login\" é","ok":true,"project_id":10,"ref":"10/75400","task_id":75400,"url":"https://collab.example.com/projects/10/tasks/75400"}"#
    );
    let full = CreatedTask {
        assignee_id: Some(9),
        estimate: Some(2.0),
        task_list: Some(&list),
        ..bare
    };
    assert_eq!(
        task_create_result(&full, "https://collab.example.com"),
        r#"{"assignee_id":9,"estimate":2.0,"name":"Fix \"login\" é","ok":true,"project_id":10,"ref":"10/75400","task_id":75400,"task_list":"Review","task_list_id":6,"url":"https://collab.example.com/projects/10/tasks/75400"}"#
    );
}

fn mine_row_with_hours(
    estimate: Option<f64>,
    logged_week: Option<f64>,
    logged_total: Option<f64>,
    due_on: Option<&str>,
) -> crate::render::MineTableRow {
    crate::render::MineTableRow {
        instance: "personal".to_owned(),
        project_id: 5,
        task_number: 1,
        task_id: 10,
        name: "A".to_owned(),
        due_on: due_on.map(str::to_owned),
        task_list_id: None,
        task_list: None,
        labels: Vec::new(),
        phase: crate::board::Phase::default(),
        flagged: false,
        project_name: None,
        estimate,
        logged_week,
        logged_total,
    }
}

#[test]
fn mine_json_hours_use_the_get_formatting() {
    let obj = mine_object(&[mine_row_with_hours(
        Some(4.0),
        Some(1.5),
        Some(7.25),
        Some("2026-11-20"),
    )]);
    let task = &obj["tasks"][0];
    assert_eq!(task["estimate_hours"], "4");
    assert_eq!(task["logged_week_hours"], "1.5");
    assert_eq!(task["logged_total_hours"], "7.25");
    assert_eq!(task["due_on"], "2026-11-20");
}

#[test]
fn mine_json_hours_are_null_when_unknown_and_zero_stays_zero() {
    let obj = mine_object(&[mine_row_with_hours(None, Some(0.0), None, None)]);
    let task = &obj["tasks"][0];
    assert!(task["estimate_hours"].is_null());
    assert_eq!(task["logged_week_hours"], "0");
    assert!(task["logged_total_hours"].is_null());
    assert!(task["due_on"].is_null());
}

#[test]
fn mine_json_keeps_the_existing_task_keys() {
    let obj = mine_object(&[mine_row_with_hours(None, None, None, None)]);
    let task = &obj["tasks"][0];
    assert_eq!(task["ref"], "5/10");
    assert_eq!(task["instance"], "personal");
    assert_eq!(task["project_id"], 5);
    assert_eq!(task["task_number"], 1);
    assert_eq!(task["task_id"], 10);
    assert_eq!(task["name"], "A");
    assert_eq!(task["due_bucket"], "none");
    assert!(task["due_on"].is_null());
    assert!(task["estimate_hours"].is_null());
    assert!(task["logged_week_hours"].is_null());
    assert!(task["logged_total_hours"].is_null());
    assert!(task["task_list_id"].is_null());
    assert!(task["task_list"].is_null());
    assert_eq!(task["labels"], json!([]));
    assert_eq!(task.as_object().unwrap().len(), 16);
}

fn bucket_today() -> chrono::NaiveDate {
    chrono::NaiveDate::from_ymd_opt(2026, 11, 11).unwrap()
}

#[test]
fn mine_json_buckets_of_no_rows_are_five_empty_buckets_in_order() {
    let obj = mine_object_on(&[], bucket_today());
    let buckets = obj["buckets"].as_array().unwrap();
    let keys: Vec<&str> = buckets.iter().map(|b| b["key"].as_str().unwrap()).collect();
    assert_eq!(keys, ["overdue", "today", "this_week", "later", "none"]);
    for bucket in buckets {
        assert_eq!(bucket["count"], 0);
        assert!(bucket["estimate_hours"].is_null());
        assert_eq!(bucket["logged_week_hours"], "0");
        assert_eq!(bucket["logged_total_hours"], "0");
    }
}

#[test]
fn mine_json_buckets_carry_counts_and_hours_per_bucket() {
    let rows = [
        mine_row_with_hours(Some(2.0), None, Some(3.0), Some("2026-11-01")),
        mine_row_with_hours(Some(1.5), Some(1.0), Some(0.5), Some("2026-11-02")),
    ];
    let obj = mine_object_on(&rows, bucket_today());
    let overdue = &obj["buckets"][0];
    assert_eq!(overdue["count"], 2);
    assert_eq!(overdue["estimate_hours"], "3.5");
    assert!(overdue["logged_week_hours"].is_null());
    assert_eq!(overdue["logged_total_hours"], "3.5");
    assert_eq!(obj["buckets"][1]["count"], 0);
}

#[test]
fn mine_json_buckets_tag_each_task_and_keep_the_input_order() {
    let rows = [
        mine_row_with_hours(None, None, None, Some("2026-12-30")),
        mine_row_with_hours(None, None, None, Some("2026-11-11")),
        mine_row_with_hours(None, None, None, None),
        mine_row_with_hours(None, None, None, Some("2026-11-12")),
    ];
    let obj = mine_object_on(&rows, bucket_today());
    let tagged: Vec<&str> = obj["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["due_bucket"].as_str().unwrap())
        .collect();
    assert_eq!(tagged, ["later", "today", "none", "this_week"]);
    let dues: Vec<&Value> = obj["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| &t["due_on"])
        .collect();
    assert_eq!(dues[0], "2026-12-30");
    assert_eq!(dues[1], "2026-11-11");
    assert_eq!(obj["count"], 4);
}

#[test]
fn mine_json_buckets_add_only_the_buckets_key_and_the_due_bucket_key() {
    let obj = mine_object_on(
        &[mine_row_with_hours(None, None, None, None)],
        bucket_today(),
    );
    let mut top: Vec<&String> = obj.as_object().unwrap().keys().collect();
    top.sort();
    assert_eq!(top, ["buckets", "count", "phases", "tasks"]);
    let mut task: Vec<&String> = obj["tasks"][0].as_object().unwrap().keys().collect();
    task.sort();
    assert_eq!(
        task,
        [
            "due_bucket",
            "due_on",
            "estimate_hours",
            "flagged",
            "instance",
            "labels",
            "logged_total_hours",
            "logged_week_hours",
            "name",
            "phase",
            "project_id",
            "ref",
            "task_id",
            "task_list",
            "task_list_id",
            "task_number"
        ]
    );
    let first = &obj["buckets"][0];
    let mut bucket_keys: Vec<&String> = first.as_object().unwrap().keys().collect();
    bucket_keys.sort();
    assert_eq!(
        bucket_keys,
        [
            "count",
            "estimate_hours",
            "key",
            "logged_total_hours",
            "logged_week_hours"
        ]
    );
}

fn task_with_labels(labels: Value) -> Value {
    let mut task = open_task();
    task["labels"] = labels;
    task
}

fn labels_of(task: &Value) -> Value {
    task_object(task, &[], &user_map_with_12(), "work", false)["labels"].clone()
}

#[test]
fn task_object_labels_keep_payload_order_and_only_id_and_name() {
    let labels = labels_of(&task_with_labels(json!([
        {"id": 707, "name": "STATUS:GO LIVE", "color": "#FBBB75", "is_default": false},
        {"id": 3, "name": "ROTINA MENSAL", "color": "#000000"}
    ])));
    assert_eq!(
        labels,
        json!([
            {"id": 707, "name": "STATUS:GO LIVE"},
            {"id": 3, "name": "ROTINA MENSAL"}
        ])
    );
}

#[test]
fn task_object_labels_empty_array_stays_empty() {
    assert_eq!(labels_of(&task_with_labels(json!([]))), json!([]));
}

#[test]
fn task_object_labels_absent_or_null_is_empty_array() {
    assert_eq!(labels_of(&open_task()), json!([]));
    assert_eq!(labels_of(&task_with_labels(Value::Null)), json!([]));
}

#[test]
fn task_object_labels_skip_entries_without_integer_id_or_name() {
    let labels = labels_of(&task_with_labels(json!([
        {"id": "7", "name": "string id"},
        {"id": 8},
        {"id": 9, "name": ""},
        {"id": 10, "name": "kept"}
    ])));
    assert_eq!(labels, json!([{"id": 10, "name": "kept"}]));
}

#[test]
fn task_object_task_list_comes_from_the_task_list_object_and_the_id_field() {
    let mut task = open_task();
    task["task_list_id"] = json!(8852);
    task["task_list"] = json!({"id": 8852, "name": "Go live", "class": "TaskList"});
    let obj = task_object(&task, &[], &user_map_with_12(), "work", false);
    assert_eq!(obj["task_list_id"], 8852);
    assert_eq!(obj["task_list"], "Go live");
}

#[test]
fn task_object_task_list_name_is_null_without_a_task_list_object() {
    let mut task = open_task();
    task["task_list_id"] = json!(8852);
    let obj = task_object(&task, &[], &user_map_with_12(), "work", false);
    assert_eq!(obj["task_list_id"], 8852);
    assert!(obj["task_list"].is_null());
    task["task_list"] = json!("Go live");
    let obj = task_object(&task, &[], &user_map_with_12(), "work", false);
    assert!(obj["task_list"].is_null());
}

#[test]
fn task_object_task_list_id_is_null_when_absent() {
    let obj = task_object(&open_task(), &[], &user_map_with_12(), "work", false);
    assert!(obj.get("task_list_id").is_some_and(Value::is_null));
}

#[test]
fn task_object_keeps_every_previous_key_with_its_value() {
    let obj = task_object(&open_task(), &[], &user_map_with_12(), "work", false);
    let mut previous = obj.clone();
    let map = previous.as_object_mut().unwrap();
    map.remove("task_list_id");
    map.remove("task_list");
    map.remove("labels");
    assert_eq!(
        previous,
        json!({
            "ref": "665/75159",
            "instance": "work",
            "project_id": 665,
            "task_id": 75159,
            "name": "Fix the widget",
            "status": "open",
            "assignee": "Jane Doe",
            "assignee_id": 12,
            "project_name": "Acme Project",
            "start_on": "2025-01-02",
            "due_on": "2025-01-09",
            "estimate_hours": "8",
            "logged_hours": "3",
            "url": "work/projects/665/tasks/75159",
            "description": "Do the thing",
            "assets": [],
            "comments": []
        })
    );
}

#[test]
fn dependency_object_prints_the_ref_status_list_and_label_objects() {
    let dep = crate::models::MineTask::from_api(
        &json!({
            "id": 78972, "project_id": 817, "task_number": 36, "name": "Ship it",
            "is_completed": true, "task_list_id": 8852,
            "labels": [{ "id": 707, "name": "STATUS:GO LIVE", "color": "#FBBB75" }]
        }),
        "",
    )
    .unwrap();

    assert_eq!(
        dependency_object(&dep, Some("Go live")),
        json!({
            "ref": "817/78972", "project_id": 817, "task_id": 78972, "task_number": 36,
            "name": "Ship it", "status": "completed", "task_list_id": 8852,
            "task_list": "Go live", "labels": [{ "id": 707, "name": "STATUS:GO LIVE" }]
        })
    );
    let unresolved = dependency_object(&dep, None);
    assert!(unresolved["task_list"].is_null());
    assert_eq!(unresolved["task_list_id"], 8852);
}

fn output_schema_of_get() -> Value {
    crate::contract::output_schema::<TaskOutput>()
}

fn dependency() -> crate::models::MineTask {
    crate::models::MineTask::from_api(
        &json!({
            "id": 7, "project_id": 2, "task_number": 12, "name": "Dep",
            "is_completed": false, "task_list_id": 4,
            "labels": [{ "id": 3, "name": "STATUS:GO" }]
        }),
        "",
    )
    .unwrap()
}

fn full_task_output() -> TaskOutput {
    let mut task = open_task();
    task["attachments"] =
        json!([{ "name": "report.txt", "url": "https://files.example.com/report.txt" }]);
    task["task_list_id"] = json!(4);
    task["task_list"] = json!({ "id": 4, "name": "Go live" });
    task["labels"] = json!([{ "id": 3, "name": "STATUS:GO" }]);
    let mut output = task_output(
        &task,
        &sample_comments(),
        &user_map_with_12(),
        "https://collab.example.com",
        false,
    );
    output.parents = Some(vec![dependency_output(&dependency(), Some("Go live"))]);
    output.children = Some(vec![]);
    output.downloaded_attachments = Some(vec![downloaded_output(
        &crate::controller::DownloadedAsset {
            name: "report.txt".to_owned(),
            url: "https://files.example.com/report.txt".to_owned(),
            path: Some("/tmp/report.txt".to_owned()),
            error: None,
        },
    )]);
    output
}

/// Checks `value` against the parts of a schema these outputs use: object
/// `properties` and `required`, array `items`, and a `type` that may be a list.
fn assert_conforms(value: &Value, schema: &Value, at: &str) {
    assert_declared_type(value, schema, at);
    if let (Value::Object(map), Some(properties)) = (value, schema["properties"].as_object()) {
        assert_declared_keys(map, schema, at);
        for (key, inner) in map {
            assert_conforms(inner, &properties[key], &format!("{at}.{key}"));
        }
    }
    if let (Value::Array(items), true) = (value, schema["items"].is_object()) {
        for (index, item) in items.iter().enumerate() {
            assert_conforms(item, &schema["items"], &format!("{at}[{index}]"));
        }
    }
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

fn assert_declared_type(value: &Value, schema: &Value, at: &str) {
    let kinds: Vec<&str> = match &schema["type"] {
        Value::String(kind) => vec![kind.as_str()],
        Value::Array(kinds) => kinds.iter().filter_map(Value::as_str).collect(),
        _ => vec![],
    };
    let kind = json_kind(value);
    assert!(
        kinds.contains(&kind) || (kind == "integer" && kinds.contains(&"number")),
        "{at}: a {kind} where the schema says {kinds:?}"
    );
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

#[test]
fn get_json_output_matches_its_schema_for_a_full_task() {
    let output = serde_json::to_value(full_task_output()).unwrap();
    let schema = output_schema_of_get();

    assert_conforms(&output, &schema, "get");

    let declared: Vec<&str> = schema["properties"]
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    let printed: Vec<&str> = output
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(printed, declared, "every declared key prints, none else");
    assert_eq!(output["assets"][0]["name"], "report.txt");
    assert_eq!(output["parents"][0]["labels"][0]["name"], "STATUS:GO");
    assert_eq!(
        output["downloaded_attachments"][0]["path"],
        "/tmp/report.txt"
    );
    assert_eq!(output["comments"][0]["author"], "John");
}

#[test]
fn get_json_output_matches_its_schema_with_dependencies_declared_nullable() {
    let mut output = full_task_output();
    output.parents = None;
    output.children = None;
    let value = serde_json::to_value(&output).unwrap();
    let schema = output_schema_of_get();

    assert_conforms(&value, &schema, "get");
    assert!(value["parents"].is_null() && value["children"].is_null());
    for key in ["parents", "children"] {
        let kinds = schema["properties"][key]["type"].as_array().unwrap();
        assert!(kinds.contains(&json!("null")), "{key}: {kinds:?}");
        assert!(kinds.contains(&json!("array")), "{key}: {kinds:?}");
        assert!(schema["required"].as_array().unwrap().contains(&json!(key)));
    }
}

#[test]
fn get_json_output_matches_its_schema_with_downloads_present_only_when_requested() {
    let schema = output_schema_of_get();
    let mut output = full_task_output();
    assert!(serde_json::to_value(&output).unwrap()["downloaded_attachments"].is_array());
    output.downloaded_attachments = None;
    let value = serde_json::to_value(&output).unwrap();

    assert!(!value
        .as_object()
        .unwrap()
        .contains_key("downloaded_attachments"));
    assert_conforms(&value, &schema, "get");
    assert!(schema["properties"]["downloaded_attachments"].is_object());
    assert!(!schema["required"]
        .as_array()
        .unwrap()
        .contains(&json!("downloaded_attachments")));
}

#[test]
fn get_json_output_matches_its_schema_when_nothing_is_set() {
    let output = task_output(&completed_task(), &[], &HashMap::new(), "work", false);
    let value = serde_json::to_value(&output).unwrap();

    assert_conforms(&value, &output_schema_of_get(), "get");
    assert!(value["due_on"].is_null() && value["start_on"].is_null());
    assert!(value["assignee"].is_null() && value["task_list"].is_null());
}

#[test]
fn get_json_output_matches_its_schema_and_prints_the_same_bytes_as_before() {
    let output = task_output(&completed_task(), &[], &HashMap::new(), "work", false);

    assert_eq!(
        json_line(&output),
        concat!(
            r#"{"assets":[],"assignee":null,"assignee_id":null,"children":null,"comments":[],"#,
            r#""description":"","due_on":null,"estimate_hours":"0","instance":"work","labels":[],"#,
            r#""logged_hours":"0","name":"Old task","parents":null,"project_id":1,"#,
            r#""project_name":"Beta","ref":"1/100","start_on":null,"status":"completed","#,
            r#""task_id":100,"task_list":null,"task_list_id":null,"url":"work/projects/1/tasks/100"}"#
        )
    );
}

#[test]
fn get_json_output_matches_its_schema_and_keeps_nested_keys_alphabetical() {
    let line = json_line(&full_task_output());

    assert!(
        line.contains(
            r#""parents":[{"labels":[{"id":3,"name":"STATUS:GO"}],"name":"Dep","project_id":2,"ref":"2/7","status":"open","task_id":7,"task_list":"Go live","task_list_id":4,"task_number":12}]"#
        ),
        "{line}"
    );
    assert!(
        line.contains(
            r#""downloaded_attachments":[{"error":null,"name":"report.txt","path":"/tmp/report.txt","url":"https://files.example.com/report.txt"}]"#
        ),
        "{line}"
    );
    assert!(
        line.contains(r#""comments":[{"author":"John","author_id":7,"body":"Nice","created_on":"#),
        "{line}"
    );
    assert!(
        line.starts_with(r#"{"assets":[{"name":"report.txt","url":"#),
        "{line}"
    );
}

fn full_mine_rows() -> Vec<crate::render::MineTableRow> {
    vec![
        crate::render::MineTableRow {
            instance: "work".to_owned(),
            project_id: 665,
            task_number: 100,
            task_id: 75159,
            name: "Fix the widget".to_owned(),
            due_on: Some("2026-11-01".to_owned()),
            project_name: Some("Acme Project".to_owned()),
            estimate: Some(8.0),
            logged_week: Some(2.5),
            logged_total: Some(6.0),
            task_list_id: Some(4),
            task_list: Some("Doing".to_owned()),
            labels: vec![crate::models::Label {
                id: 3,
                name: "STATUS:GO LIVE".to_owned(),
            }],
            phase: crate::board::Phase::InProgress,
            flagged: true,
        },
        mine_row_with_hours(None, Some(0.0), None, Some("2026-11-12")),
        mine_row_with_hours(Some(1.5), None, Some(0.25), None),
    ]
}

fn golden_project_groups() -> Vec<crate::tui::model::ProjectGroup> {
    let mut empty = sample_project_groups();
    empty[1].tasks.clear();
    empty
}

const MINE_GOLDEN: &str = concat!(
    r#"{"buckets":["#,
    r#"{"count":1,"estimate_hours":"8","key":"overdue","logged_total_hours":"6","logged_week_hours":"2.5"},"#,
    r#"{"count":0,"estimate_hours":null,"key":"today","logged_total_hours":"0","logged_week_hours":"0"},"#,
    r#"{"count":1,"estimate_hours":null,"key":"this_week","logged_total_hours":null,"logged_week_hours":"0"},"#,
    r#"{"count":0,"estimate_hours":null,"key":"later","logged_total_hours":"0","logged_week_hours":"0"},"#,
    r#"{"count":1,"estimate_hours":"1.5","key":"none","logged_total_hours":"0.25","logged_week_hours":null}],"#,
    r#""count":3,"phases":["#,
    r#"{"count":2,"key":"to_do"},{"count":1,"key":"in_progress"},"#,
    r#"{"count":0,"key":"in_review"},{"count":0,"key":"ready_for_release"}],"#,
    r#""tasks":["#,
    r#"{"due_bucket":"overdue","due_on":"2026-11-01","estimate_hours":"8","flagged":true,"instance":"work","labels":[{"id":3,"name":"STATUS:GO LIVE"}],"logged_total_hours":"6","logged_week_hours":"2.5","name":"Fix the widget","phase":"in_progress","project_id":665,"ref":"665/75159","task_id":75159,"task_list":"Doing","task_list_id":4,"task_number":100},"#,
    r#"{"due_bucket":"this_week","due_on":"2026-11-12","estimate_hours":null,"flagged":false,"instance":"personal","labels":[],"logged_total_hours":null,"logged_week_hours":"0","name":"A","phase":"to_do","project_id":5,"ref":"5/10","task_id":10,"task_list":null,"task_list_id":null,"task_number":1},"#,
    r#"{"due_bucket":"none","due_on":null,"estimate_hours":"1.5","flagged":false,"instance":"personal","labels":[],"logged_total_hours":"0.25","logged_week_hours":null,"name":"A","phase":"to_do","project_id":5,"ref":"5/10","task_id":10,"task_list":null,"task_list_id":null,"task_number":1}]}"#,
);

const BROWSE_GOLDEN: &str = concat!(
    r#"{"projects":["#,
    r#"{"instance":"work","project_id":665,"project_name":"Acme Project","task_count":2,"tasks":["#,
    r#"{"name":"Fix the widget","ref":"665/75159","task_id":75159,"task_number":100},"#,
    r#"{"name":"Add the feature","ref":"665/75200","task_id":75200,"task_number":101}]},"#,
    r#"{"instance":"personal","project_id":10,"project_name":"Beta Project","task_count":1,"tasks":["#,
    r#"{"name":"Another task","ref":"10/500","task_id":500,"task_number":5}]}]}"#,
);

fn mine_schema() -> Value {
    crate::contract::output_schema::<MineOutput>()
}

fn property_enum(schema: &Value, path: &[&str]) -> Vec<String> {
    let mut at = schema;
    for key in path {
        at = if *key == "[]" {
            &at["items"]
        } else {
            &at["properties"][*key]
        };
    }
    at["enum"]
        .as_array()
        .unwrap_or_else(|| panic!("no enum at {path:?} in {at}"))
        .iter()
        .map(|value| value.as_str().unwrap().to_owned())
        .collect()
}

fn property_kinds(schema: &Value, path: &[&str]) -> Vec<String> {
    let mut at = schema;
    for key in path {
        at = if *key == "[]" {
            &at["items"]
        } else {
            &at["properties"][*key]
        };
    }
    match &at["type"] {
        Value::String(kind) => vec![kind.clone()],
        Value::Array(kinds) => kinds
            .iter()
            .map(|kind| kind.as_str().unwrap().to_owned())
            .collect(),
        other => panic!("no type at {path:?}: {other} in {at}"),
    }
}

fn nullable_string() -> Vec<String> {
    vec!["string".to_owned(), "null".to_owned()]
}

#[test]
fn mine_json_output_matches_its_schema_and_prints_the_line_it_always_printed() {
    let line = json_line(&mine_output_on(&full_mine_rows(), bucket_today()));
    assert_eq!(line, MINE_GOLDEN);
}

#[test]
fn mine_json_output_matches_its_schema_with_unknown_hours_printed_null_and_declared_nullable() {
    let row = mine_row_with_hours(None, None, None, None);
    let line = json_line(&mine_output_on(&[row], bucket_today()));
    let value: Value = serde_json::from_str(&line).unwrap();
    let task = &value["tasks"][0];
    for key in ["estimate_hours", "logged_week_hours", "logged_total_hours"] {
        assert!(task[key].is_null(), "{key} in {line}");
    }

    let schema = mine_schema();
    for key in ["estimate_hours", "logged_week_hours", "logged_total_hours"] {
        assert_eq!(
            property_kinds(&schema, &["tasks", "[]", key]),
            nullable_string(),
            "task {key}"
        );
        assert_eq!(
            property_kinds(&schema, &["buckets", "[]", key]),
            nullable_string(),
            "bucket {key}"
        );
    }
    for key in ["due_on", "task_list", "task_list_id"] {
        let kinds = property_kinds(&schema, &["tasks", "[]", key]);
        assert!(kinds.contains(&"null".to_owned()), "{key}: {kinds:?}");
    }
}

#[test]
fn mine_json_output_matches_its_schema_with_zero_hours_printed_as_zero_not_null() {
    let row = mine_row_with_hours(Some(0.0), Some(0.0), Some(0.0), None);
    let line = json_line(&mine_output_on(&[row], bucket_today()));
    let value: Value = serde_json::from_str(&line).unwrap();
    let task = &value["tasks"][0];
    assert_eq!(task["estimate_hours"], "0", "{line}");
    assert_eq!(task["logged_week_hours"], "0", "{line}");
    assert_eq!(task["logged_total_hours"], "0", "{line}");
}

#[test]
fn mine_json_output_matches_its_schema_for_no_rows_with_every_bucket_and_phase() {
    let line = json_line(&mine_output_on(&[], bucket_today()));
    let value: Value = serde_json::from_str(&line).unwrap();
    assert_eq!(value["count"], 0, "{line}");
    assert_eq!(value["tasks"], json!([]), "{line}");
    let bucket_keys: Vec<&str> = value["buckets"]
        .as_array()
        .unwrap()
        .iter()
        .map(|bucket| bucket["key"].as_str().unwrap())
        .collect();
    assert_eq!(
        bucket_keys,
        ["overdue", "today", "this_week", "later", "none"]
    );
    let phase_keys: Vec<&str> = value["phases"]
        .as_array()
        .unwrap()
        .iter()
        .map(|phase| phase["key"].as_str().unwrap())
        .collect();
    assert_eq!(
        phase_keys,
        ["to_do", "in_progress", "in_review", "ready_for_release"]
    );
}

#[test]
fn mine_json_output_matches_its_schema_listing_exactly_the_allowed_keys() {
    let schema = mine_schema();
    let buckets = ["overdue", "today", "this_week", "later", "none"];
    let phases = ["to_do", "in_progress", "in_review", "ready_for_release"];
    assert_eq!(
        property_enum(&schema, &["tasks", "[]", "due_bucket"]),
        buckets
    );
    assert_eq!(property_enum(&schema, &["buckets", "[]", "key"]), buckets);
    assert_eq!(property_enum(&schema, &["tasks", "[]", "phase"]), phases);
    assert_eq!(property_enum(&schema, &["phases", "[]", "key"]), phases);
}

#[test]
fn mine_json_output_matches_its_schema_declaring_every_printed_key_required() {
    let schema = mine_schema();
    let required = |at: &Value| -> Vec<String> {
        let mut keys: Vec<String> = at["required"]
            .as_array()
            .unwrap()
            .iter()
            .map(|key| key.as_str().unwrap().to_owned())
            .collect();
        keys.sort();
        keys
    };
    assert_eq!(required(&schema), ["buckets", "count", "phases", "tasks"]);
    assert_eq!(required(&schema["properties"]["tasks"]["items"]).len(), 16);
    let line: Value = serde_json::from_str(&json_line(&mine_output_on(
        &full_mine_rows(),
        bucket_today(),
    )))
    .unwrap();
    let mut printed: Vec<String> = line["tasks"][0]
        .as_object()
        .unwrap()
        .keys()
        .cloned()
        .collect();
    printed.sort();
    assert_eq!(required(&schema["properties"]["tasks"]["items"]), printed);
}

#[test]
fn mine_json_output_matches_its_schema_with_each_due_bucket_printed_as_its_key() {
    for bucket in crate::render::buckets::DueBucket::ALL {
        let printed = serde_json::to_value(DueBucketOutput::from(bucket)).unwrap();
        assert_eq!(printed, bucket.key());
    }
    for phase in crate::board::Phase::ALL {
        let printed = serde_json::to_value(phase).unwrap();
        assert_eq!(printed, phase.key());
    }
}

#[test]
fn browse_json_output_matches_its_schema_and_prints_the_line_it_always_printed() {
    let line = json_line(&browse_output(&sample_project_groups()));
    assert_eq!(line, BROWSE_GOLDEN);
}

#[test]
fn browse_json_output_matches_its_schema_with_task_count_equal_to_the_tasks() {
    let value: Value =
        serde_json::from_str(&json_line(&browse_output(&sample_project_groups()))).unwrap();
    for project in value["projects"].as_array().unwrap() {
        assert_eq!(
            project["task_count"].as_u64().unwrap() as usize,
            project["tasks"].as_array().unwrap().len(),
            "{project}"
        );
    }
}

#[test]
fn browse_json_output_matches_its_schema_for_a_project_with_no_tasks() {
    let value: Value =
        serde_json::from_str(&json_line(&browse_output(&golden_project_groups()))).unwrap();
    let empty = &value["projects"][1];
    assert_eq!(empty["task_count"], 0, "{value}");
    assert_eq!(empty["tasks"], json!([]), "{value}");
    assert_eq!(empty["project_name"], "Beta Project", "{value}");
}

#[test]
fn browse_json_output_matches_its_schema_for_no_groups() {
    assert_eq!(json_line(&browse_output(&[])), r#"{"projects":[]}"#);
}

#[test]
fn browse_json_output_matches_its_schema_declaring_every_printed_key_required() {
    let schema = crate::contract::output_schema::<BrowseOutput>();
    let required = |at: &Value| -> Vec<String> {
        let mut keys: Vec<String> = at["required"]
            .as_array()
            .unwrap()
            .iter()
            .map(|key| key.as_str().unwrap().to_owned())
            .collect();
        keys.sort();
        keys
    };
    assert_eq!(required(&schema), ["projects"]);
    let project = &schema["properties"]["projects"]["items"];
    assert_eq!(
        required(project),
        [
            "instance",
            "project_id",
            "project_name",
            "task_count",
            "tasks"
        ]
    );
    assert_eq!(
        required(&project["properties"]["tasks"]["items"]),
        ["name", "ref", "task_id", "task_number"]
    );
}
