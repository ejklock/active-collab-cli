use super::{presenter, resolve_assignee_arg, resolve_task_list};
use crate::agent_json::{self, CreatedTask};
use crate::client::{
    pick_default_job_type, ActiveCollabClient, BodyFormat, NewTask, TaskList, TaskWriteOutcome,
};
use crate::i18n::{fill, t};
use crate::store::instances::Instance;
use std::io::Write;

/// The task an `ac task create` or MCP `create_task` call asked for, as given.
pub(crate) struct TaskCreateRequest<'a> {
    pub(crate) project_id: i64,
    pub(crate) name: &'a str,
    /// A blank body creates the task without a description.
    pub(crate) body: &'a str,
    pub(crate) html: bool,
    pub(crate) list: Option<&'a str>,
    pub(crate) assignee: Option<&'a str>,
    pub(crate) estimate: Option<f64>,
}

/// Non-interactive task creation.
///
/// Checks the request and resolves the task list, the assignee and the job type
/// of an estimate before the single POST, so a refused request creates nothing, then writes the result
/// to the injected writers. Returns an exit code: 0 success, 2 usage error,
/// 1 runtime failure.
pub(crate) async fn task_create_core(
    request: &TaskCreateRequest<'_>,
    instance: &Instance,
    client: &ActiveCollabClient,
    json: bool,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    if let Err(message) = check_request(request) {
        writeln!(err, "{message}").ok();
        return 2;
    }
    let project_id = request.project_id;
    let ResolvedFields {
        task_list,
        assignee_id,
        job_type_id,
    } = match resolve_fields(request, client, json, out, err).await {
        Ok(fields) => fields,
        Err(code) => return code,
    };
    let name = request.name.trim();
    let task = NewTask {
        name,
        body: Some(request.body).filter(|body| !body.trim().is_empty()),
        format: if request.html {
            BodyFormat::Html
        } else {
            BodyFormat::Text
        },
        assignee_id,
        estimate: request.estimate,
        job_type_id,
        task_list_id: task_list.as_ref().map(|list| list.id),
    };
    match created_task_id(client.create_task(project_id, &task).await, project_id) {
        Ok(task_id) => {
            let created = CreatedTask {
                task_id,
                project_id,
                name,
                assignee_id,
                estimate: request.estimate,
                task_list: task_list.as_ref(),
            };
            write_success(&created, &instance.base_url, json, out);
            0
        }
        Err(reason) => {
            presenter::write_comment_failure(&reason, json, out, err);
            1
        }
    }
}

fn check_request(request: &TaskCreateRequest<'_>) -> Result<(), String> {
    if request.project_id <= 0 {
        return Err(t("Error: the project id must be a positive number."));
    }
    if request.name.trim().is_empty() {
        return Err(t("Error: the task name must not be empty."));
    }
    if request
        .estimate
        .is_some_and(|hours| !hours.is_finite() || hours < 0.0)
    {
        return Err(t("Error: estimate must be zero or a positive number."));
    }
    Ok(())
}

/// What the request's names and defaults stand for on the instance.
struct ResolvedFields {
    task_list: Option<TaskList>,
    assignee_id: Option<i64>,
    /// Set only with a positive estimate: the instance's default job type.
    job_type_id: Option<i64>,
}

async fn resolve_fields(
    request: &TaskCreateRequest<'_>,
    client: &ActiveCollabClient,
    json: bool,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Result<ResolvedFields, i32> {
    let task_list = match request.list {
        Some(arg) => {
            Some(resolve_task_list(arg, request.project_id, client, json, out, err).await?)
        }
        None => None,
    };
    let assignee_id = match request.assignee {
        Some(arg) => Some(resolve_assignee_arg(arg, client, err).await?),
        None => None,
    };
    let job_type_id = match request.estimate {
        Some(hours) if hours > 0.0 => match default_job_type(client).await {
            Ok(id) => Some(id),
            Err(reason) => {
                presenter::write_comment_failure(&reason, json, out, err);
                return Err(1);
            }
        },
        _ => None,
    };
    Ok(ResolvedFields {
        task_list,
        assignee_id,
        job_type_id,
    })
}

async fn default_job_type(client: &ActiveCollabClient) -> Result<i64, String> {
    let job_types = client.fetch_job_types().await.map_err(|e| e.to_string())?;
    pick_default_job_type(&job_types).ok_or_else(|| {
        t("no job type available for the estimate; configure job types on this instance or leave the estimate out")
    })
}

/// The new task's id, or why there is none. A 2xx reply without an id is a
/// failure that says the task may exist, so a caller does not create it twice.
fn created_task_id(
    outcome: anyhow::Result<TaskWriteOutcome>,
    project_id: i64,
) -> Result<i64, String> {
    let project = project_id.to_string();
    match outcome {
        Ok(TaskWriteOutcome::Ok(reply)) => {
            reply.as_ref().and_then(reply_task_id).ok_or_else(|| {
                fill(
                    &t("the reply carried no task id; check project {project_id} before retrying, the task may exist"),
                    &[("{project_id}", &project)],
                )
            })
        }
        Ok(TaskWriteOutcome::Unauthorized) => Err(presenter::reauth_message()),
        Ok(TaskWriteOutcome::Failed(status)) => Err(fill(
            &t("HTTP {status} creating a task in project {project_id}"),
            &[
                ("{status}", &status.to_string()),
                ("{project_id}", &project),
            ],
        )),
        Err(e) => Err(e.to_string()),
    }
}

/// ActiveCollab wraps a single object in `single`; a flat object is accepted too.
fn reply_task_id(reply: &serde_json::Value) -> Option<i64> {
    reply.get("single").unwrap_or(reply).get("id")?.as_i64()
}

fn write_success(task: &CreatedTask<'_>, base_url: &str, json: bool, out: &mut dyn Write) {
    if json {
        writeln!(out, "{}", agent_json::task_create_result(task, base_url)).ok();
        return;
    }
    writeln!(
        out,
        "{}",
        fill(
            &t("Task created (task {project_id}/{task_id}): {url}"),
            &[
                ("{project_id}", &task.project_id.to_string()),
                ("{task_id}", &task.task_id.to_string()),
                (
                    "{url}",
                    &agent_json::build_task_url(base_url, task.project_id, task.task_id)
                ),
            ],
        )
    )
    .ok();
}

#[cfg(test)]
#[path = "../../tests/unit/task_create.rs"]
mod tests;
