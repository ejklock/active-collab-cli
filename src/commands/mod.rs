mod attach;
mod comment;
mod context;
mod hours_report;
mod mine;
mod presenter;
mod resolve;
mod setup;
mod skill;
mod task;
mod task_create;
pub(crate) mod time;

pub(crate) use attach::{task_attach_core, upload_files, UploadFailure, UploadReporter};
pub(crate) use comment::comment_core;
pub(crate) use context::{
    current_git_branch, open_store, open_store_and_http, setup_instance_client, InstanceContext,
};
pub(crate) use hours_report::{
    export_hours_report, resolve_period, time_report_core, validate_range, ExportError,
    ExportedReport, OwnedReportPeriod, PeriodPreset, ReportFormat, ReportPeriod, ReportRequest,
};
pub(crate) use mine::{
    collect_mine_hours, collect_mine_task_lists, mine_core, mine_rows_of, MineFilter, MineHours,
    MineOutcome,
};
pub(crate) use resolve::*;
pub(crate) use setup::{
    setup_add, setup_board, setup_language, setup_list, setup_remove, setup_test, setup_theme,
    BoardAction, SetupAddFields,
};
pub(crate) use skill::{skill_output, SKILLS};
pub(crate) use task::{current_core, get_core, task_set_core, DisplayFlags};
#[cfg(test)]
pub(crate) use task::{do_get_task, load_task};
use task::{resolve_assignee_arg, resolve_task_list};
pub(crate) use task_create::{task_create_core, TaskCreateRequest};
pub(crate) use time::time_log_core;

#[cfg(test)]
use crate::client::ActiveCollabClient;
#[cfg(test)]
use crate::http::Http;
#[cfg(test)]
use crate::i18n::SUPPORTED;
#[cfg(test)]
use crate::store::cache::TaskCache;
#[cfg(test)]
use crate::store::instances::{Instance, InstanceRepository};
#[cfg(test)]
use crate::store::settings::SettingsRepository;

#[cfg(test)]
#[path = "../../tests/unit/commands.rs"]
mod tests;
