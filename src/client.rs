#![allow(dead_code)]

use crate::http::{Http, HTTP_UNAUTHORIZED};
use crate::models::{JobType, MineTask, TimeRecordsReport};
use crate::store::instances::Instance;
use anyhow::Result;
use serde_json::Value;

/// Typed error raised by fetch_open_tasks when the server returns HTTP 401.
/// Carried by anyhow::Result so callers can downcast and surface re-auth guidance.
#[derive(Debug)]
pub struct Unauthorized;

impl std::fmt::Display for Unauthorized {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "HTTP 401 Unauthorized")
    }
}

impl std::error::Error for Unauthorized {}

/// Typed outcome of a comment-write call (create/update/delete), classified
/// once by the client instead of by each caller.
#[derive(Debug)]
pub enum CommentWriteOutcome {
    /// 2xx — carries the response body when present (`None` for delete).
    Ok(Option<Value>),
    /// HTTP 401.
    Unauthorized,
    /// Any other status.
    Failed(u16),
}

/// Typed outcome of a time-record write call, classified the same way as
/// `CommentWriteOutcome`.
#[derive(Debug)]
pub enum TimeWriteOutcome {
    /// 2xx — carries the response body when present.
    Ok(Option<Value>),
    /// HTTP 401.
    Unauthorized,
    /// Any other status.
    Failed(u16),
}

/// Typed outcome of the time-records-by-date read.
#[derive(Debug)]
pub enum TimeRecordsOutcome {
    /// 200 — the parsed records with their related projects and tasks.
    Ok(TimeRecordsReport),
    /// HTTP 401.
    Unauthorized,
    /// Any other status.
    Failed(u16),
}

/// One of a project's open task lists: the workflow column a task sits in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskList {
    pub id: i64,
    pub name: String,
}

/// Typed outcome of the project task-lists read.
#[derive(Debug)]
pub enum TaskListsOutcome {
    /// 200 — the lists in server order.
    Ok(Vec<TaskList>),
    /// HTTP 401.
    Unauthorized,
    /// Any other status.
    Failed(u16),
}

/// A task-lists entry as the server sends it; entries missing a field are
/// dropped when converted to `TaskList`.
#[derive(serde::Deserialize)]
struct RawTaskList {
    id: Option<i64>,
    name: Option<String>,
}

/// Typed outcome of one file upload.
#[derive(Debug, PartialEq, Eq)]
pub enum UploadOutcome {
    /// 2xx carrying the code that a comment or task write attaches.
    Uploaded(String),
    /// 2xx whose body holds no upload code.
    NoCode,
    /// HTTP 401.
    Unauthorized,
    /// Any other status.
    Failed(u16),
}

/// An upload reply entry; only the code matters to the caller.
#[derive(serde::Deserialize)]
struct RawUploadedFile {
    code: Option<String>,
}

fn classify_upload(status: u16, raw: &[u8]) -> UploadOutcome {
    match classify_write_status(status) {
        WriteStatus::Ok => serde_json::from_slice::<Vec<RawUploadedFile>>(raw)
            .ok()
            .and_then(|files| files.into_iter().find_map(|f| f.code))
            .filter(|code| !code.is_empty())
            .map_or(UploadOutcome::NoCode, UploadOutcome::Uploaded),
        WriteStatus::Unauthorized => UploadOutcome::Unauthorized,
        WriteStatus::Failed(status) => UploadOutcome::Failed(status),
    }
}

/// An upload has no size limit on this side, so it may outlast the default
/// request timeout by far.
const UPLOAD_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(600);

/// The three buckets every write response falls into, shared by every
/// per-endpoint `classify_*_write` function so the (200..=299)/401/else
/// logic lives in one place.
enum WriteStatus {
    Ok,
    Unauthorized,
    Failed(u16),
}

fn classify_write_status(status: u16) -> WriteStatus {
    if (200..=299).contains(&status) {
        return WriteStatus::Ok;
    }
    if status == HTTP_UNAUTHORIZED {
        return WriteStatus::Unauthorized;
    }
    WriteStatus::Failed(status)
}

/// Classify a comment-write response status/body into a `CommentWriteOutcome`:
/// (200..=299) -> Ok(body), HTTP_UNAUTHORIZED -> Unauthorized, else -> Failed(status).
fn classify_comment_write(status: u16, body: Option<Value>) -> CommentWriteOutcome {
    match classify_write_status(status) {
        WriteStatus::Ok => CommentWriteOutcome::Ok(body),
        WriteStatus::Unauthorized => CommentWriteOutcome::Unauthorized,
        WriteStatus::Failed(status) => CommentWriteOutcome::Failed(status),
    }
}

/// Classify a time-record-write response status/body into a `TimeWriteOutcome`:
/// (200..=299) -> Ok(body), HTTP_UNAUTHORIZED -> Unauthorized, else -> Failed(status).
fn classify_time_write(status: u16, body: Option<Value>) -> TimeWriteOutcome {
    match classify_write_status(status) {
        WriteStatus::Ok => TimeWriteOutcome::Ok(body),
        WriteStatus::Unauthorized => TimeWriteOutcome::Unauthorized,
        WriteStatus::Failed(status) => TimeWriteOutcome::Failed(status),
    }
}

/// Typed outcome of a task-field write call (completion or field update),
/// classified the same way as `CommentWriteOutcome`.
#[derive(Debug)]
pub enum TaskWriteOutcome {
    /// 2xx — carries the response body when present.
    Ok(Option<Value>),
    /// HTTP 401.
    Unauthorized,
    /// Any other status.
    Failed(u16),
}

/// Classify a task-write response status/body into a `TaskWriteOutcome`:
/// (200..=299) -> Ok(body), HTTP_UNAUTHORIZED -> Unauthorized, else -> Failed(status).
fn classify_task_write(status: u16, body: Option<Value>) -> TaskWriteOutcome {
    match classify_write_status(status) {
        WriteStatus::Ok => TaskWriteOutcome::Ok(body),
        WriteStatus::Unauthorized => TaskWriteOutcome::Unauthorized,
        WriteStatus::Failed(status) => TaskWriteOutcome::Failed(status),
    }
}

/// Return the id of the instance's default job type, falling back to the
/// first entry when none is flagged default. ActiveCollab requires a
/// `job_type_id` on every time record, so a caller with no explicit
/// preference needs one resolved from the instance's job-types list.
pub fn pick_default_job_type(job_types: &[JobType]) -> Option<i64> {
    job_types
        .iter()
        .find(|job_type| job_type.is_default)
        .or_else(|| job_types.first())
        .map(|job_type| job_type.id)
}

/// How a caller-supplied comment or task body is prepared before it is posted.
/// `Text` runs it through `encode_comment_body`; `Html` sends it unchanged,
/// so the caller who asks for raw HTML is responsible for its markup.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BodyFormat {
    Text,
    Html,
}

/// Encodes a plain-text comment or task body as the HTML ActiveCollab expects: text is
/// escaped, blank-line-separated paragraphs become `<p>...</p>` blocks, and a
/// single in-paragraph newline becomes `<br>` — newlines carry no meaning in
/// the rendered HTML, so without this the server flattens every paragraph
/// break the user typed.
fn encode_comment_body(body: &str) -> String {
    let escaped = html_escape::encode_text(body).into_owned();
    let mut paragraphs: Vec<String> = Vec::new();
    let mut current_lines: Vec<&str> = Vec::new();
    for line in escaped.split('\n') {
        if line.trim().is_empty() {
            if !current_lines.is_empty() {
                paragraphs.push(current_lines.join("<br>"));
                current_lines.clear();
            }
        } else {
            current_lines.push(line);
        }
    }
    if !current_lines.is_empty() {
        paragraphs.push(current_lines.join("<br>"));
    }
    paragraphs
        .into_iter()
        .map(|paragraph| format!("<p>{}</p>", paragraph))
        .collect::<Vec<_>>()
        .join("")
}

/// `body` as the API takes it in the given `format`.
fn prepare_body(body: &str, format: BodyFormat) -> String {
    match format {
        BodyFormat::Text => encode_comment_body(body),
        BodyFormat::Html => body.to_string(),
    }
}

/// The fields of a task to create; each `None` is left out of the request.
pub struct NewTask<'a> {
    pub name: &'a str,
    pub body: Option<&'a str>,
    pub format: BodyFormat,
    pub assignee_id: Option<i64>,
    pub estimate: Option<f64>,
    /// The job type the estimate is in; the API wants one with an estimate.
    pub job_type_id: Option<i64>,
    pub task_list_id: Option<i64>,
}

#[derive(Clone)]
pub struct ActiveCollabClient {
    instance: Instance,
    http: Http,
}

impl ActiveCollabClient {
    pub fn new(instance: Instance, http: Http) -> Self {
        ActiveCollabClient { instance, http }
    }

    /// POST to issue-token. Returns (Some(token), data) on 200+is_ok,
    /// (None, data) when 200 but !is_ok, (None, empty) on non-200.
    /// No token header is attached — this is a pre-auth call.
    pub async fn exchange_token(
        &self,
        base_url: &str,
        email: &str,
        password: &str,
    ) -> Result<(Option<String>, Value)> {
        let url = format!("{}/api/v1/issue-token", base_url.trim_end_matches('/'));
        let body = serde_json::json!({
            "username": email,
            "password": password,
            "client_name": "active-collab-skill",
            "client_vendor": "klock"
        });
        let (status, raw) = self.http.post_json(&url, &body).await?;
        if status != 200 {
            return Ok((None, serde_json::Value::Object(serde_json::Map::new())));
        }
        let data: Value = serde_json::from_slice(&raw).unwrap_or(Value::Null);
        if !data.get("is_ok").and_then(|v| v.as_bool()).unwrap_or(false) {
            return Ok((None, data));
        }
        let token = data
            .get("token")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string());
        Ok((token, data))
    }

    /// GET /api/v1/users with the provided token and return the id whose email
    /// matches case-insensitively, else None.
    pub async fn resolve_user_id(
        &self,
        base_url: &str,
        token: &str,
        email: &str,
    ) -> Result<Option<i64>> {
        let url = format!("{}/api/v1/users", base_url.trim_end_matches('/'));
        let (status, body) = self.http.authed_get(&url, base_url, token).await?;
        if status != 200 {
            return Ok(None);
        }
        let data: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
        let users = match data.as_array() {
            Some(arr) => arr,
            None => return Ok(None),
        };
        let email_lower = email.to_lowercase();
        for user in users {
            let user_email = user
                .get("email")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_lowercase();
            if user_email == email_lower {
                return Ok(user.get("id").and_then(|v| v.as_i64()));
            }
        }
        Ok(None)
    }

    /// Return {user_id: display_name}. Returns empty map on any failure.
    pub async fn fetch_user_map(&self) -> Result<std::collections::HashMap<i64, String>> {
        let base = self.instance.base_url.trim_end_matches('/');
        let url = format!("{}/api/v1/users", base);
        let (status, body) = self
            .http
            .authed_get(&url, &self.instance.base_url, &self.instance.token)
            .await?;
        if status != 200 {
            return Ok(std::collections::HashMap::new());
        }
        let data: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
        let users = match data.as_array() {
            Some(arr) => arr,
            None => return Ok(std::collections::HashMap::new()),
        };
        let mut result = std::collections::HashMap::new();
        for user in users {
            let uid = match user.get("id").and_then(|v| v.as_i64()) {
                Some(id) => id,
                None => continue,
            };
            let name = resolve_display_name(user);
            result.insert(uid, name);
        }
        Ok(result)
    }

    /// GET /api/v1/projects/{project_id}/task-lists. 200 -> the lists in
    /// server order (entries without an id or name are skipped; a body that
    /// is not an array is an error, never an empty list), 401 ->
    /// Unauthorized, else -> Failed(status).
    pub async fn fetch_task_lists(&self, project_id: i64) -> Result<TaskListsOutcome> {
        let base = self.instance.base_url.trim_end_matches('/');
        let url = format!("{}/api/v1/projects/{}/task-lists", base, project_id);
        let (status, body) = self
            .http
            .authed_get(&url, &self.instance.base_url, &self.instance.token)
            .await?;
        match status {
            200 => {
                let raw: Vec<RawTaskList> = serde_json::from_slice(&body)?;
                let lists = raw
                    .into_iter()
                    .filter_map(|entry| {
                        Some(TaskList {
                            id: entry.id?,
                            name: entry.name?,
                        })
                    })
                    .collect();
                Ok(TaskListsOutcome::Ok(lists))
            }
            HTTP_UNAUTHORIZED => Ok(TaskListsOutcome::Unauthorized),
            other => Ok(TaskListsOutcome::Failed(other)),
        }
    }

    /// GET /api/v1/job-types. Returns an empty list on any non-200 response.
    pub async fn fetch_job_types(&self) -> Result<Vec<JobType>> {
        let base = self.instance.base_url.trim_end_matches('/');
        let url = format!("{}/api/v1/job-types", base);
        let (status, body) = self
            .http
            .authed_get(&url, &self.instance.base_url, &self.instance.token)
            .await?;
        if status != 200 {
            return Ok(vec![]);
        }
        Ok(serde_json::from_slice(&body).unwrap_or_default())
    }

    /// GET /api/v1/users/{user_id}/time-records/filtered-by-date?from&to
    /// (both `YYYY-MM-DD`, `to` inclusive). 200 -> parsed records (a body
    /// that does not parse is an error, never an empty report), 401 ->
    /// Unauthorized, else -> Failed(status).
    pub async fn fetch_time_records_by_date(
        &self,
        user_id: i64,
        from: &str,
        to: &str,
    ) -> Result<TimeRecordsOutcome> {
        let base = self.instance.base_url.trim_end_matches('/');
        let url = format!(
            "{}/api/v1/users/{}/time-records/filtered-by-date?from={}&to={}",
            base, user_id, from, to
        );
        let (status, body) = self
            .http
            .authed_get(&url, &self.instance.base_url, &self.instance.token)
            .await?;
        match status {
            200 => Ok(TimeRecordsOutcome::Ok(serde_json::from_slice(&body)?)),
            HTTP_UNAUTHORIZED => Ok(TimeRecordsOutcome::Unauthorized),
            other => Ok(TimeRecordsOutcome::Failed(other)),
        }
    }

    /// GET /api/v1/projects/{pid}/tasks/{tid}.
    /// Returns (200, Some(payload)) on 200, (status, None) otherwise.
    pub async fn fetch_task(&self, project_id: i64, task_id: i64) -> Result<(u16, Option<Value>)> {
        let base = self.instance.base_url.trim_end_matches('/');
        let url = format!("{}/api/v1/projects/{}/tasks/{}", base, project_id, task_id);
        let (status, body) = self
            .http
            .authed_get(&url, &self.instance.base_url, &self.instance.token)
            .await?;
        if status == 200 {
            let payload = serde_json::from_slice(&body).ok();
            return Ok((status, payload));
        }
        Ok((status, None))
    }

    /// GET /api/v1/dependencies/tasks/{task_id}: the `{parents, children}`
    /// task arrays. Returns (200, Some(payload)) on 200 with a JSON body,
    /// (status, None) otherwise.
    pub async fn fetch_task_dependencies(&self, task_id: i64) -> Result<(u16, Option<Value>)> {
        let base = self.instance.base_url.trim_end_matches('/');
        let url = format!("{}/api/v1/dependencies/tasks/{}", base, task_id);
        let (status, body) = self
            .http
            .authed_get(&url, &self.instance.base_url, &self.instance.token)
            .await?;
        if status == 200 {
            return Ok((status, serde_json::from_slice(&body).ok()));
        }
        Ok((status, None))
    }

    /// Fetch open tasks assigned to this user. Returns empty on missing user_id
    /// or non-200 response. Excludes is_completed and is_trashed tasks, and
    /// entries without an integer id or project_id.
    pub async fn fetch_open_tasks(&self) -> Result<Vec<MineTask>> {
        let user_id = match self.instance.user_id {
            Some(uid) if uid != 0 => uid,
            _ => return Ok(vec![]),
        };
        let base = self.instance.base_url.trim_end_matches('/');
        let url = format!("{}/api/v1/users/{}/tasks", base, user_id);
        let (status, body) = self
            .http
            .authed_get(&url, &self.instance.base_url, &self.instance.token)
            .await?;
        if status == HTTP_UNAUTHORIZED {
            return Err(Unauthorized.into());
        }
        if status != 200 {
            return Ok(vec![]);
        }
        let data: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
        let raw_tasks = data
            .as_object()
            .and_then(|obj| obj.get("tasks"))
            .and_then(|v| v.as_array())
            .map(|a| a.as_slice())
            .unwrap_or(&[]);

        let tasks = raw_tasks
            .iter()
            .filter(|t| {
                !t.get("is_completed")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false)
                    && !t
                        .get("is_trashed")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false)
            })
            .filter_map(|t| MineTask::from_api(t, &self.instance.name))
            .map(|mut task| {
                task.task_list = task.task_list_id.and_then(|id| {
                    crate::models::related_task_list_name(
                        data.get("related").unwrap_or(&Value::Null),
                        id,
                    )
                });
                task
            })
            .collect();
        Ok(tasks)
    }

    /// GET /api/v1/projects/{project_id}.
    /// ActiveCollab wraps single-object GET-by-id responses in a `single` object,
    /// so `name` is read from there first, with a flat top-level fallback for
    /// robustness. Returns `Some(name)` on a 200 with a non-empty resolved `name`,
    /// `None` otherwise (non-200, unparseable body, or missing/empty `name`).
    pub async fn fetch_project_name(&self, project_id: i64) -> Result<Option<String>> {
        let base = self.instance.base_url.trim_end_matches('/');
        let url = format!("{}/api/v1/projects/{}", base, project_id);
        let (status, body) = self
            .http
            .authed_get(&url, &self.instance.base_url, &self.instance.token)
            .await?;
        if status != 200 {
            return Ok(None);
        }
        let data: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
        let name = data
            .get("single")
            .and_then(|s| s.get("name"))
            .or_else(|| data.get("name"))
            .and_then(|v| v.as_str())
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string());
        Ok(name)
    }

    /// GET /api/v1/projects. Used by connectivity checks.
    pub async fn list_projects(&self) -> Result<(u16, bytes::Bytes)> {
        let base = self.instance.base_url.trim_end_matches('/');
        let url = format!("{}/api/v1/projects", base);
        self.http
            .authed_get(&url, &self.instance.base_url, &self.instance.token)
            .await
    }

    /// Alias for list_projects — used by setup test / setup add.
    pub async fn test_connectivity(&self) -> Result<(u16, bytes::Bytes)> {
        self.list_projects().await
    }

    /// POST `payload` as JSON over the authenticated instance seam and parse
    /// the body as JSON when the status is 2xx. Shared tail for every
    /// POST-based write (create_comment, create_time_record, create_task) so the
    /// authed_post + status-gated parse logic lives in one place.
    async fn post_json_write(&self, url: &str, payload: &Value) -> Result<(u16, Option<Value>)> {
        let (status, raw) = self
            .http
            .authed_post(url, &self.instance.base_url, &self.instance.token, payload)
            .await?;
        let body = if (200..=299).contains(&status) {
            serde_json::from_slice(&raw).ok()
        } else {
            None
        };
        Ok((status, body))
    }

    /// PUT `payload` as JSON over the authenticated instance seam and parse
    /// the body as JSON when the status is 2xx. Shared tail for every
    /// PUT-based write (update_comment).
    async fn put_json_write(&self, url: &str, payload: &Value) -> Result<(u16, Option<Value>)> {
        let (status, raw) = self
            .http
            .authed_put(url, &self.instance.base_url, &self.instance.token, payload)
            .await?;
        let body = if (200..=299).contains(&status) {
            serde_json::from_slice(&raw).ok()
        } else {
            None
        };
        Ok((status, body))
    }

    /// POST /api/v1/upload-files with one file. The returned code is what
    /// `attach_uploaded_files` takes on a comment or task write.
    pub async fn upload_file(&self, path: &std::path::Path) -> Result<UploadOutcome> {
        let base = self.instance.base_url.trim_end_matches('/');
        let url = format!("{}/api/v1/upload-files", base);
        let (status, raw) = self
            .http
            .authed_post_file(
                &url,
                &self.instance.base_url,
                &self.instance.token,
                "attachment_1",
                path,
                UPLOAD_TIMEOUT,
            )
            .await?;
        Ok(classify_upload(status, &raw))
    }

    /// PUT /api/v1/projects/{project_id}/tasks/{task_id} carrying only
    /// `attach_uploaded_files`, which adds the uploaded files to the task.
    pub async fn attach_to_task(
        &self,
        project_id: i64,
        task_id: i64,
        uploaded: &[String],
    ) -> Result<TaskWriteOutcome> {
        let base = self.instance.base_url.trim_end_matches('/');
        let url = format!("{}/api/v1/projects/{}/tasks/{}", base, project_id, task_id);
        let payload = serde_json::json!({ "attach_uploaded_files": uploaded });
        let (status, body) = self.put_json_write(&url, &payload).await?;
        Ok(classify_task_write(status, body))
    }

    /// POST /api/v1/comments/task/{task_id}. `format` controls whether `body`
    /// is run through `encode_comment_body` (`BodyFormat::Text`) or sent
    /// unchanged (`BodyFormat::Html`). Classifies the response
    /// into a `CommentWriteOutcome`: (200..=299) -> Ok(Some(comment)), 401 ->
    /// Unauthorized, else -> Failed(status).
    pub async fn create_comment(
        &self,
        task_id: i64,
        body: &str,
        format: BodyFormat,
        uploaded: &[String],
    ) -> Result<CommentWriteOutcome> {
        let base = self.instance.base_url.trim_end_matches('/');
        let url = format!("{}/api/v1/comments/task/{}", base, task_id);
        let mut payload = serde_json::json!({ "body": prepare_body(body, format) });
        if !uploaded.is_empty() {
            payload["attach_uploaded_files"] = Value::from(uploaded.to_vec());
        }
        let (status, body) = self.post_json_write(&url, &payload).await?;
        Ok(classify_comment_write(status, body))
    }

    /// POST /api/v1/projects/{project_id}/time-records. Classifies the
    /// response into a `TimeWriteOutcome`: (200..=299) -> Ok(Some(record)),
    /// 401 -> Unauthorized, else -> Failed(status). `summary` is included
    /// in the body only when `Some`.
    pub async fn create_time_record(
        &self,
        project_id: i64,
        task_id: i64,
        value_hours: f64,
        record_date: &str,
        job_type_id: i64,
        summary: Option<&str>,
    ) -> Result<TimeWriteOutcome> {
        let base = self.instance.base_url.trim_end_matches('/');
        let url = format!("{}/api/v1/projects/{}/time-records", base, project_id);
        let mut payload = serde_json::json!({
            "task_id": task_id,
            "value": value_hours,
            "record_date": record_date,
            "job_type_id": job_type_id,
        });
        if let Some(summary) = summary {
            payload["summary"] = Value::String(summary.to_string());
        }
        let (status, body) = self.post_json_write(&url, &payload).await?;
        Ok(classify_time_write(status, body))
    }

    /// PUT /api/v1/complete/task/{task_id} when `completed`, else
    /// /api/v1/open/task/{task_id}. Classifies the response into a
    /// `TaskWriteOutcome`: (200..=299) -> Ok(Some(task)), 401 ->
    /// Unauthorized, else -> Failed(status).
    pub async fn set_task_completion(
        &self,
        task_id: i64,
        completed: bool,
    ) -> Result<TaskWriteOutcome> {
        let base = self.instance.base_url.trim_end_matches('/');
        let action = if completed { "complete" } else { "open" };
        let url = format!("{}/api/v1/{}/task/{}", base, action, task_id);
        let payload = serde_json::json!({});
        let (status, body) = self.put_json_write(&url, &payload).await?;
        Ok(classify_task_write(status, body))
    }

    /// POST /api/v1/projects/{project_id}/tasks. Sends `name` plus only the
    /// given fields, so the server applies its own default to every other one.
    /// Classifies the response into a `TaskWriteOutcome`: (200..=299) ->
    /// Ok(Some(reply)), 401 -> Unauthorized, else -> Failed(status).
    pub async fn create_task(
        &self,
        project_id: i64,
        task: &NewTask<'_>,
    ) -> Result<TaskWriteOutcome> {
        let base = self.instance.base_url.trim_end_matches('/');
        let url = format!("{}/api/v1/projects/{}/tasks", base, project_id);
        let mut payload = serde_json::json!({ "name": task.name });
        if let Some(body) = task.body {
            payload["body"] = Value::from(prepare_body(body, task.format));
        }
        if let Some(assignee_id) = task.assignee_id {
            payload["assignee_id"] = Value::from(assignee_id);
        }
        if let Some(estimate) = task.estimate {
            payload["estimate"] = Value::from(estimate);
        }
        if let Some(job_type_id) = task.job_type_id {
            payload["job_type_id"] = Value::from(job_type_id);
        }
        if let Some(task_list_id) = task.task_list_id {
            payload["task_list_id"] = Value::from(task_list_id);
        }
        let (status, body) = self.post_json_write(&url, &payload).await?;
        Ok(classify_task_write(status, body))
    }

    /// PUT /api/v1/projects/{project_id}/tasks/{task_id}. Serializes only the
    /// provided fields: `assignee_id`, `estimate` and/or `task_list_id`, each
    /// omitted when `None`. Classifies the response into a `TaskWriteOutcome`: (200..=299)
    /// -> Ok(Some(task)), 401 -> Unauthorized, else -> Failed(status).
    pub async fn update_task(
        &self,
        project_id: i64,
        task_id: i64,
        assignee_id: Option<i64>,
        estimate: Option<f64>,
        task_list_id: Option<i64>,
    ) -> Result<TaskWriteOutcome> {
        let base = self.instance.base_url.trim_end_matches('/');
        let url = format!("{}/api/v1/projects/{}/tasks/{}", base, project_id, task_id);
        let mut payload = serde_json::Map::new();
        if let Some(assignee_id) = assignee_id {
            payload.insert("assignee_id".to_string(), Value::from(assignee_id));
        }
        if let Some(estimate) = estimate {
            payload.insert("estimate".to_string(), Value::from(estimate));
        }
        if let Some(task_list_id) = task_list_id {
            payload.insert("task_list_id".to_string(), Value::from(task_list_id));
        }
        let (status, body) = self.put_json_write(&url, &Value::Object(payload)).await?;
        Ok(classify_task_write(status, body))
    }

    /// PUT /api/v1/comments/{comment_id}. Classifies the response into a
    /// `CommentWriteOutcome`: (200..=299) -> Ok(Some(comment)), 401 ->
    /// Unauthorized, else -> Failed(status).
    pub async fn update_comment(&self, comment_id: i64, body: &str) -> Result<CommentWriteOutcome> {
        let base = self.instance.base_url.trim_end_matches('/');
        let url = format!("{}/api/v1/comments/{}", base, comment_id);
        let payload = serde_json::json!({ "body": encode_comment_body(body) });
        let (status, body) = self.put_json_write(&url, &payload).await?;
        Ok(classify_comment_write(status, body))
    }

    /// DELETE /api/v1/comments/{comment_id}. Classifies the response into a
    /// `CommentWriteOutcome`: (200..=299) -> Ok(None) (no response body),
    /// 401 -> Unauthorized, else -> Failed(status).
    pub async fn delete_comment(&self, comment_id: i64) -> Result<CommentWriteOutcome> {
        let base = self.instance.base_url.trim_end_matches('/');
        let url = format!("{}/api/v1/comments/{}", base, comment_id);
        let (status, _) = self
            .http
            .authed_delete(&url, &self.instance.base_url, &self.instance.token)
            .await?;
        Ok(classify_comment_write(status, None))
    }

    /// GET a task asset (attachment or inline image) URL. Thin wrapper over
    /// `Http::authed_get` reusing the existing host-gated token attach/omit
    /// behavior — the token is attached only when `url`'s host matches the
    /// instance host. Returns Ok((status, body)) for any HTTP response; only
    /// transport failures are Err. A host-less `url` (as embedded in task
    /// bodies) is resolved against the instance base URL first, so the token
    /// gate sees the instance host; an unparsable base is an Err.
    pub async fn fetch_asset_bytes(&self, url: &str) -> Result<(u16, bytes::Bytes)> {
        let resolved = match url::Url::parse(url) {
            Ok(_) => url.to_string(),
            Err(_) => url::Url::parse(&self.instance.base_url)?
                .join(url)?
                .to_string(),
        };
        self.http
            .authed_get(&resolved, &self.instance.base_url, &self.instance.token)
            .await
    }
}

fn resolve_display_name(user: &Value) -> String {
    if let Some(name) = user.get("display_name").and_then(|v| v.as_str()) {
        if !name.is_empty() {
            return name.to_string();
        }
    }
    let first = user
        .get("first_name")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    let last = user
        .get("last_name")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    let full: String = [first, last]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    if !full.is_empty() {
        return full;
    }
    user.get("email")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string()
}

#[cfg(test)]
#[path = "../tests/unit/client.rs"]
mod tests;
