use crate::board::Phase;
use crate::client::TaskList;
use crate::controller::extract_assets;
use crate::models::{parse_labels, Label, MineTask};
use crate::render::buckets::{due_bucket, group_by_bucket, DueBucket};
use crate::render::{fmt_date, fmt_hours, fmt_ts, html_to_text};
use schemars::JsonSchema;
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::HashMap;

/// Whether a task is still open or already completed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum TaskStatus {
    Open,
    Completed,
}

/// A label on a task.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct LabelOutput {
    id: i64,
    name: String,
}

/// A file or link found in the task or its comments.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct AssetOutput {
    name: String,
    url: String,
}

/// A comment on the task; `author` falls back to the author id when the name is unknown.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct CommentOutput {
    author: Option<String>,
    author_id: Option<i64>,
    created_on: String,
    body: String,
}

/// A parent or child task of the printed task.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct DependencyOutput {
    #[serde(rename = "ref")]
    reference: String,
    project_id: i64,
    task_id: i64,
    task_number: Option<i64>,
    name: String,
    status: TaskStatus,
    task_list_id: Option<i64>,
    task_list: Option<String>,
    labels: Vec<LabelOutput>,
}

/// One downloaded attachment: `path` when it was saved, `error` when it was not.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct DownloadedOutput {
    name: String,
    url: String,
    path: Option<String>,
    error: Option<String>,
}

/// The task that `get --json` and `current --json` print on one line.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct TaskOutput {
    /// What `ac get` takes: `PROJECT_ID/TASK_ID`.
    #[serde(rename = "ref")]
    reference: String,
    instance: String,
    project_id: i64,
    task_id: i64,
    name: String,
    status: TaskStatus,
    assignee: Option<String>,
    assignee_id: Option<i64>,
    project_name: String,
    start_on: Option<String>,
    due_on: Option<String>,
    estimate_hours: String,
    logged_hours: String,
    url: String,
    description: String,
    assets: Vec<AssetOutput>,
    comments: Vec<CommentOutput>,
    task_list_id: Option<i64>,
    task_list: Option<String>,
    labels: Vec<LabelOutput>,
    /// Tasks this one depends on; null when the lookup was skipped or failed.
    pub parents: Option<Vec<DependencyOutput>>,
    /// Tasks that depend on this one; null when the lookup was skipped or failed.
    pub children: Option<Vec<DependencyOutput>>,
    /// Present only when the attachments were downloaded.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Vec<DownloadedOutput>")]
    pub downloaded_attachments: Option<Vec<DownloadedOutput>>,
}

/// Build the get/current task for agent/LLM consumption, without its
/// dependencies and downloads: the caller sets those fields.
///
/// Pure: no network, no I/O.  All fields are derived from the same helpers
/// used by the human renderer so JSON and text stay in sync.
///
/// # Arguments
/// * `task` - The task payload.
/// * `comments` - The task's comments, oldest first.
/// * `user_map` - User names by id, to resolve the assignee.
/// * `instance` - Base URL of the instance the task lives on.
/// * `no_comments` - Print an empty comment list.
///
/// # Returns
/// The task with `parents` and `children` null and no `downloaded_attachments`.
pub fn task_output(
    task: &Value,
    comments: &[Value],
    user_map: &HashMap<i64, String>,
    instance: &str,
    no_comments: bool,
) -> TaskOutput {
    let project_id = extract_i64(task, "project_id");
    let task_id = extract_i64(task, "id");
    let assignee_id = task.get("assignee_id").and_then(Value::as_i64);
    TaskOutput {
        reference: format!("{project_id}/{task_id}"),
        instance: instance.to_owned(),
        project_id,
        task_id,
        name: text_field(task, "name"),
        status: TaskStatus::of(task.get("is_completed").and_then(Value::as_bool) == Some(true)),
        assignee: assignee_id.and_then(|id| user_map.get(&id).cloned()),
        assignee_id,
        project_name: text_field(task, "project_name"),
        start_on: date_field(task, "start_on"),
        due_on: date_field(task, "due_on"),
        estimate_hours: fmt_hours(task.get("estimate").unwrap_or(&Value::Null)),
        logged_hours: fmt_hours(task.get("tracked_time").unwrap_or(&Value::Null)),
        url: build_task_url(instance, project_id, task_id),
        description: html_to_text(task.get("body").and_then(Value::as_str).unwrap_or("")),
        assets: extract_assets(task, comments)
            .into_iter()
            .map(|asset| AssetOutput {
                name: asset.name,
                url: asset.url,
            })
            .collect(),
        comments: if no_comments {
            Vec::new()
        } else {
            comments.iter().map(comment_output).collect()
        },
        task_list_id: task.get("task_list_id").and_then(Value::as_i64),
        task_list: task
            .get("task_list")
            .and_then(|list| list.get("name"))
            .and_then(Value::as_str)
            .filter(|name| !name.is_empty())
            .map(str::to_owned),
        labels: parse_labels(task).iter().map(LabelOutput::from).collect(),
        parents: None,
        children: None,
        downloaded_attachments: None,
    }
}

/// One parent or child task of `get --json`.
///
/// # Arguments
/// * `dep` - The dependency as listed by the API.
/// * `task_list` - The resolved task list name, `None` when it could not be resolved.
///
/// # Returns
/// The dependency as it is printed.
pub fn dependency_output(dep: &MineTask, task_list: Option<&str>) -> DependencyOutput {
    DependencyOutput {
        reference: format!("{}/{}", dep.project_id, dep.id),
        project_id: dep.project_id,
        task_id: dep.id,
        task_number: dep.task_number,
        name: dep.name.clone(),
        status: TaskStatus::of(dep.is_completed),
        task_list_id: dep.task_list_id,
        task_list: task_list.map(str::to_owned),
        labels: dep.labels.iter().map(LabelOutput::from).collect(),
    }
}

/// One downloaded attachment as `get --json` prints it.
///
/// # Arguments
/// * `asset` - The outcome of downloading one attachment.
///
/// # Returns
/// The attachment with its saved `path` or its `error`.
pub fn downloaded_output(asset: &crate::controller::DownloadedAsset) -> DownloadedOutput {
    DownloadedOutput {
        name: asset.name.clone(),
        url: asset.url.clone(),
        path: asset.path.clone(),
        error: asset.error.clone(),
    }
}

impl TaskStatus {
    fn of(completed: bool) -> Self {
        if completed {
            TaskStatus::Completed
        } else {
            TaskStatus::Open
        }
    }
}

impl From<&Label> for LabelOutput {
    fn from(label: &Label) -> Self {
        LabelOutput {
            id: label.id,
            name: label.name.clone(),
        }
    }
}

/// One minified JSON line for an output struct, its keys in alphabetical order
/// as they have always been printed.
///
/// Going through `Value` sorts every object's keys, so the line does not
/// depend on the order the fields are declared in.
///
/// # Arguments
/// * `output` - The output struct to print.
///
/// # Returns
/// The one-line JSON text; empty if the value cannot be serialized.
pub fn json_line<T: Serialize>(output: &T) -> String {
    serde_json::to_value(output)
        .and_then(|value| serde_json::to_string(&value))
        .unwrap_or_default()
}

/// The fields of `task_output` that come from the task payload, as a JSON
/// object for readers that look fields up by key: the fields the caller sets
/// afterwards (`parents`, `children`, `downloaded_attachments`) are left out.
#[cfg(test)]
pub fn task_object(
    task: &Value,
    comments: &[Value],
    user_map: &HashMap<i64, String>,
    instance: &str,
    no_comments: bool,
) -> Value {
    let mut object =
        serde_json::to_value(task_output(task, comments, user_map, instance, no_comments))
            .unwrap_or(Value::Null);
    if let Value::Object(map) = &mut object {
        map.remove("parents");
        map.remove("children");
    }
    object
}

/// A parent or child task as a JSON object, for readers that look fields up by key.
#[cfg(test)]
pub fn dependency_object(dep: &MineTask, task_list: Option<&str>) -> Value {
    serde_json::to_value(dependency_output(dep, task_list)).unwrap_or(Value::Null)
}

fn extract_i64(obj: &Value, key: &str) -> i64 {
    obj.get(key).and_then(|v| v.as_i64()).unwrap_or(0)
}

fn text_field(task: &Value, key: &str) -> String {
    task.get(key)
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned()
}

fn date_field(task: &Value, key: &str) -> Option<String> {
    Some(fmt_date(task.get(key).unwrap_or(&Value::Null))).filter(|date| !date.is_empty())
}

pub(crate) fn build_task_url(instance_base: &str, project_id: i64, task_id: i64) -> String {
    let base = instance_base.trim_end_matches('/');
    format!("{base}/projects/{project_id}/tasks/{task_id}")
}

fn comment_output(comment: &Value) -> CommentOutput {
    let author_id = comment.get("created_by_id").and_then(Value::as_i64);
    let author = comment
        .get("created_by_name")
        .and_then(Value::as_str)
        .filter(|name| !name.is_empty())
        .map(str::to_owned)
        .or_else(|| author_id.map(|id| id.to_string()));
    CommentOutput {
        author,
        author_id,
        created_on: fmt_ts(comment.get("created_on").unwrap_or(&Value::Null)),
        body: html_to_text(comment.get("body").and_then(Value::as_str).unwrap_or("")),
    }
}

/// The command's success object, or the failure object.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum WriteOutput<T> {
    Done(T),
    Failed(WriteFailure),
}

/// The failure object of a write command, the same for every command.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct WriteFailure {
    #[schemars(extend("const" = false))]
    ok: bool,
    /// Why the write did not happen.
    error: String,
}

/// A comment that was posted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct CommentPosted {
    #[schemars(extend("const" = true))]
    ok: bool,
    comment_id: i64,
    task_id: i64,
    project_id: i64,
    /// The attached file names in upload order; present only when files were attached.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Vec<String>")]
    attachments: Option<Vec<String>>,
}

/// A time record that was logged.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct TimeLogged {
    #[schemars(extend("const" = true))]
    ok: bool,
    time_record_id: i64,
    task_id: i64,
    project_id: i64,
    #[serde(serialize_with = "serialize_hours")]
    hours: f64,
}

/// A task edit that was applied; only the fields the caller gave are present.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct TaskUpdated {
    #[schemars(extend("const" = true))]
    ok: bool,
    task_id: i64,
    project_id: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schemars(with = "TaskStatus")]
    status: Option<TaskStatus>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schemars(with = "i64")]
    assignee_id: Option<i64>,
    #[serde(
        skip_serializing_if = "Option::is_none",
        serialize_with = "serialize_optional_hours"
    )]
    #[schemars(with = "f64")]
    estimate: Option<f64>,
    #[serde(flatten)]
    list: Option<TaskListRef>,
}

/// The task list a task was put in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct TaskListRef {
    task_list_id: i64,
    task_list: String,
}

impl From<&TaskList> for TaskListRef {
    fn from(list: &TaskList) -> Self {
        TaskListRef {
            task_list_id: list.id,
            task_list: list.name.clone(),
        }
    }
}

/// Files that were attached to a task.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct TaskAttached {
    #[schemars(extend("const" = true))]
    ok: bool,
    task_id: i64,
    project_id: i64,
    /// The attached file names in upload order.
    attachments: Vec<String>,
}

/// A task that was created; only the optional fields the caller gave are present.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct NewTask {
    #[schemars(extend("const" = true))]
    ok: bool,
    /// What `ac get` takes: `PROJECT_ID/TASK_ID`.
    #[serde(rename = "ref")]
    reference: String,
    task_id: i64,
    project_id: i64,
    name: String,
    url: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schemars(with = "i64")]
    assignee_id: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schemars(with = "f64")]
    estimate: Option<f64>,
    #[serde(flatten)]
    list: Option<TaskListRef>,
}

/// Print hours as `Display` does for every realistic value: a whole number
/// carries no `.0`.
///
/// Whole numbers below 1e15 and fractions of realistic size print as
/// `Display` does. From 1e15 a whole number gains `.0`, a fraction below about
/// 1e-6 prints in exponent form, `NaN` and the infinities print `null`, and
/// `-0` prints `0`.
///
/// # Arguments
/// * `hours` - The hours to print.
/// * `serializer` - The serializer that writes the number.
///
/// # Returns
/// The serializer's result for the number.
fn serialize_hours<S: serde::Serializer>(hours: &f64, serializer: S) -> Result<S::Ok, S::Error> {
    let whole = hours.fract() == 0.0 && hours.abs() < 1e15;
    if whole {
        serializer.serialize_i64(*hours as i64)
    } else {
        serializer.serialize_f64(*hours)
    }
}

fn serialize_optional_hours<S: serde::Serializer>(
    hours: &Option<f64>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    match hours {
        Some(hours) => serialize_hours(hours, serializer),
        None => serializer.serialize_none(),
    }
}

/// One minified JSON line for a write output, its keys in the order they are declared.
fn write_line<T: Serialize>(output: &T) -> String {
    serde_json::to_string(output).unwrap_or_default()
}

fn comment_posted(
    comment_id: i64,
    task_id: i64,
    project_id: i64,
    attachments: Option<Vec<String>>,
) -> WriteOutput<CommentPosted> {
    WriteOutput::Done(CommentPosted {
        ok: true,
        comment_id,
        task_id,
        project_id,
        attachments,
    })
}

/// Build the write-result for a newly posted comment.
///
/// # Arguments
/// * `comment_id` - Id of the new comment.
/// * `task_id` - Id of the task it was posted on.
/// * `project_id` - Id of the project of the task.
///
/// # Returns
/// The one-line JSON `{"ok":true,"comment_id":N,"task_id":N,"project_id":N}`.
pub fn comment_result(comment_id: i64, task_id: i64, project_id: i64) -> String {
    write_line(&comment_posted(comment_id, task_id, project_id, None))
}

/// Build the write-result for a comment posted with attachments: the
/// `comment_result` fields plus the attached file names in upload order.
///
/// # Arguments
/// * `comment_id` - Id of the new comment.
/// * `task_id` - Id of the task it was posted on.
/// * `project_id` - Id of the project of the task.
/// * `attachments` - The attached file names in upload order.
///
/// # Returns
/// The one-line JSON, its keys in alphabetical order.
pub fn attached_comment_result(
    comment_id: i64,
    task_id: i64,
    project_id: i64,
    attachments: &[String],
) -> String {
    json_line(&comment_posted(
        comment_id,
        task_id,
        project_id,
        Some(attachments.to_vec()),
    ))
}

/// Build the write-result for files attached directly to a task.
///
/// # Arguments
/// * `task_id` - Id of the task.
/// * `project_id` - Id of the project of the task.
/// * `attachments` - The attached file names in upload order.
///
/// # Returns
/// The one-line JSON, its keys in alphabetical order.
pub fn task_attach_result(task_id: i64, project_id: i64, attachments: &[String]) -> String {
    json_line(&WriteOutput::Done(TaskAttached {
        ok: true,
        task_id,
        project_id,
        attachments: attachments.to_vec(),
    }))
}

/// Build the error object of a failed write; every write command prints it.
///
/// # Arguments
/// * `reason` - Why the write did not happen.
///
/// # Returns
/// The one-line JSON `{"ok":false,"error":"<reason>"}`.
pub fn comment_error(reason: &str) -> String {
    write_line(&WriteOutput::<()>::Failed(WriteFailure {
        ok: false,
        error: reason.to_owned(),
    }))
}

/// Build the write-result for a newly posted time record.
///
/// # Arguments
/// * `time_record_id` - Id of the new time record.
/// * `task_id` - Id of the task the time was logged on.
/// * `project_id` - Id of the project of the task.
/// * `hours` - The hours logged.
///
/// # Returns
/// The one-line JSON `{"ok":true,"time_record_id":N,"task_id":N,"project_id":N,"hours":H}`.
pub fn time_result(time_record_id: i64, task_id: i64, project_id: i64, hours: f64) -> String {
    write_line(&WriteOutput::Done(TimeLogged {
        ok: true,
        time_record_id,
        task_id,
        project_id,
        hours,
    }))
}

/// Build the write-result for an applied task field edit.
///
/// # Arguments
/// * `task_id` - Id of the task.
/// * `project_id` - Id of the project of the task.
/// * `completed` - The status applied, `None` when it was not edited.
/// * `assignee_id` - The assignee applied, `None` when it was not edited.
/// * `estimate` - The estimate in hours applied, `None` when it was not edited.
/// * `task_list` - The task list moved to, `None` when it was not edited.
///
/// # Returns
/// The one-line JSON carrying only the fields the caller applied:
/// `{"ok":true,"task_id":N,"project_id":N[,"status":"completed"|"open"][,"assignee_id":N][,"estimate":H][,"task_list_id":N,"task_list":"name"]}`.
pub fn task_result(
    task_id: i64,
    project_id: i64,
    completed: Option<bool>,
    assignee_id: Option<i64>,
    estimate: Option<f64>,
    task_list: Option<&TaskList>,
) -> String {
    write_line(&WriteOutput::Done(TaskUpdated {
        ok: true,
        task_id,
        project_id,
        status: completed.map(TaskStatus::of),
        assignee_id,
        estimate,
        list: task_list.map(TaskListRef::from),
    }))
}

/// A task just created, with only the optional fields the caller gave.
pub struct CreatedTask<'a> {
    pub task_id: i64,
    pub project_id: i64,
    pub name: &'a str,
    pub assignee_id: Option<i64>,
    pub estimate: Option<f64>,
    pub task_list: Option<&'a TaskList>,
}

/// Build the write-result for a newly created task.
///
/// # Arguments
/// * `task` - The task that was created.
/// * `instance_base` - Base URL of the instance, for the task URL.
///
/// # Returns
/// The one-line JSON, its keys in alphabetical order, whose `ref` is what `ac get`
/// takes, with the same optional fields as `task_result`.
pub fn task_create_result(task: &CreatedTask<'_>, instance_base: &str) -> String {
    json_line(&WriteOutput::Done(NewTask {
        ok: true,
        reference: format!("{}/{}", task.project_id, task.task_id),
        task_id: task.task_id,
        project_id: task.project_id,
        name: task.name.to_owned(),
        url: build_task_url(instance_base, task.project_id, task.task_id),
        assignee_id: task.assignee_id,
        estimate: task.estimate,
        list: task.task_list.map(TaskListRef::from),
    }))
}

/// One task of the browse output.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct BrowseTaskOutput {
    /// What `ac get` takes: `PROJECT_ID/TASK_ID`.
    #[serde(rename = "ref")]
    reference: String,
    task_number: i64,
    task_id: i64,
    name: String,
}

/// One project of the browse output with its open tasks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct BrowseProjectOutput {
    project_id: i64,
    project_name: String,
    instance: String,
    /// The number of entries in `tasks`.
    task_count: usize,
    tasks: Vec<BrowseTaskOutput>,
}

/// The projects that `browse --json` prints on one line.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct BrowseOutput {
    projects: Vec<BrowseProjectOutput>,
}

/// Where a task's due date falls relative to today.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum DueBucketOutput {
    Overdue,
    Today,
    ThisWeek,
    Later,
    #[serde(rename = "none")]
    NoDueDate,
}

/// One task of the mine output.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct MineTaskOutput {
    due_bucket: DueBucketOutput,
    /// What `ac get` takes: `PROJECT_ID/TASK_ID`.
    #[serde(rename = "ref")]
    reference: String,
    instance: String,
    project_id: i64,
    task_number: i64,
    task_id: i64,
    name: String,
    due_on: Option<String>,
    /// Hours as `get` formats them; null when unknown.
    estimate_hours: Option<String>,
    /// The user's hours this week; null when unknown.
    logged_week_hours: Option<String>,
    /// All logged hours; null when unknown.
    logged_total_hours: Option<String>,
    task_list_id: Option<i64>,
    task_list: Option<String>,
    labels: Vec<LabelOutput>,
    phase: Phase,
    flagged: bool,
}

/// The tasks of one due bucket and their hour sums.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct MineBucketOutput {
    key: DueBucketOutput,
    count: usize,
    /// Sum of the estimates; null when no task has one.
    estimate_hours: Option<String>,
    /// Sum of this week's hours; null when unknown.
    logged_week_hours: Option<String>,
    /// Sum of all logged hours; null when unknown.
    logged_total_hours: Option<String>,
}

/// How many tasks sit in one board phase.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct MinePhaseOutput {
    key: Phase,
    count: usize,
}

/// The open tasks that `mine --json` and `ac mcp`'s `mine` print on one line.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct MineOutput {
    count: usize,
    tasks: Vec<MineTaskOutput>,
    /// Every due bucket in display order, empty ones included.
    buckets: Vec<MineBucketOutput>,
    /// Every board phase in board order, empty ones included.
    phases: Vec<MinePhaseOutput>,
}

impl From<DueBucket> for DueBucketOutput {
    fn from(bucket: DueBucket) -> Self {
        match bucket {
            DueBucket::Overdue => DueBucketOutput::Overdue,
            DueBucket::Today => DueBucketOutput::Today,
            DueBucket::ThisWeek => DueBucketOutput::ThisWeek,
            DueBucket::Later => DueBucketOutput::Later,
            DueBucket::None => DueBucketOutput::NoDueDate,
        }
    }
}

/// The browse output for agent/LLM consumption.
///
/// Pure: no network, no I/O. Accepts the same `ProjectGroup` slice the TUI
/// browser receives so JSON and TUI stay in sync.
///
/// # Arguments
/// * `groups` - The open tasks grouped by project.
///
/// # Returns
/// The projects in the given order, each with its task count and tasks.
pub fn browse_output(groups: &[crate::tui::model::ProjectGroup]) -> BrowseOutput {
    BrowseOutput {
        projects: groups.iter().map(browse_project_output).collect(),
    }
}

fn browse_project_output(group: &crate::tui::model::ProjectGroup) -> BrowseProjectOutput {
    BrowseProjectOutput {
        project_id: group.project_id,
        project_name: group.project_name.clone(),
        instance: group.instance.clone(),
        task_count: group.tasks.len(),
        tasks: group
            .tasks
            .iter()
            .map(|row| BrowseTaskOutput {
                reference: format!("{}/{}", group.project_id, row.task_id),
                task_number: row.task_number,
                task_id: row.task_id,
                name: row.name.clone(),
            })
            .collect(),
    }
}

/// The browse output as a JSON object, for readers that look fields up by key.
#[cfg(test)]
pub fn browse_object(groups: &[crate::tui::model::ProjectGroup]) -> Value {
    serde_json::to_value(browse_output(groups)).unwrap_or(Value::Null)
}

/// The mine output for agent/LLM consumption, bucketed against today.
///
/// Pure: no network, no I/O. Accepts the same `MineTableRow` slice the human
/// renderer receives so JSON and table stay in sync.
///
/// # Arguments
/// * `rows` - The open tasks to print.
///
/// # Returns
/// The tasks, the five due buckets and the four board phases.
pub fn mine_output(rows: &[crate::render::MineTableRow]) -> MineOutput {
    mine_output_on(rows, chrono::Local::now().date_naive())
}

/// `mine_output` with an explicit "today" for the due-date buckets.
///
/// # Arguments
/// * `rows` - The open tasks to print.
/// * `today` - The date the due dates are compared with.
///
/// # Returns
/// The tasks, the five due buckets and the four board phases.
pub fn mine_output_on(
    rows: &[crate::render::MineTableRow],
    today: chrono::NaiveDate,
) -> MineOutput {
    MineOutput {
        count: rows.len(),
        tasks: rows
            .iter()
            .map(|row| mine_task_output(row, today))
            .collect(),
        buckets: group_by_bucket(rows, today)
            .iter()
            .map(|group| MineBucketOutput {
                key: group.bucket.into(),
                count: group.items.len(),
                estimate_hours: hours_text(group.sums.estimate),
                logged_week_hours: hours_text(group.sums.logged_week),
                logged_total_hours: hours_text(group.sums.logged_total),
            })
            .collect(),
        phases: Phase::ALL
            .iter()
            .map(|phase| MinePhaseOutput {
                key: *phase,
                count: rows.iter().filter(|row| row.phase == *phase).count(),
            })
            .collect(),
    }
}

/// The mine output as a JSON object, for readers that look fields up by key.
#[cfg(test)]
pub fn mine_object(rows: &[crate::render::MineTableRow]) -> Value {
    serde_json::to_value(mine_output(rows)).unwrap_or(Value::Null)
}

/// `mine_object` with an explicit "today" for the due-date buckets.
#[cfg(test)]
pub fn mine_object_on(rows: &[crate::render::MineTableRow], today: chrono::NaiveDate) -> Value {
    serde_json::to_value(mine_output_on(rows, today)).unwrap_or(Value::Null)
}

fn mine_task_output(row: &crate::render::MineTableRow, today: chrono::NaiveDate) -> MineTaskOutput {
    MineTaskOutput {
        due_bucket: due_bucket(row.due_on.as_deref(), today).into(),
        reference: format!("{}/{}", row.project_id, row.task_id),
        instance: row.instance.clone(),
        project_id: row.project_id,
        task_number: row.task_number,
        task_id: row.task_id,
        name: row.name.clone(),
        due_on: row.due_on.clone(),
        estimate_hours: hours_text(row.estimate),
        logged_week_hours: hours_text(row.logged_week),
        logged_total_hours: hours_text(row.logged_total),
        task_list_id: row.task_list_id,
        task_list: row.task_list.clone(),
        labels: row.labels.iter().map(LabelOutput::from).collect(),
        phase: row.phase,
        flagged: row.flagged,
    }
}

/// Hours formatted as in the task JSON (`fmt_hours`), or `None` when unknown.
fn hours_text(hours: Option<f64>) -> Option<String> {
    hours.map(|h| fmt_hours(&json!(h)))
}

#[cfg(test)]
#[path = "../tests/unit/agent_json.rs"]
mod tests;
