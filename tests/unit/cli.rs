use super::*;

fn argv(parts: &[&str]) -> Vec<String> {
    parts.iter().map(|s| s.to_string()).collect()
}

#[test]
fn bare_ref_prepends_get() {
    let result = normalize_argv(&argv(&["665/75159"]), None);
    assert_eq!(result, argv(&["get", "665/75159"]));
}

#[test]
fn bare_ref_with_flags_prepends_get() {
    let result = normalize_argv(&argv(&["665/75159", "--short"]), None);
    assert_eq!(result, argv(&["get", "665/75159", "--short"]));
}

#[test]
fn known_command_passes_through_unchanged() {
    for cmd in KNOWN_COMMANDS {
        let input = argv(&[cmd]);
        let result = normalize_argv(&input, None);
        assert_eq!(result, input, "command '{cmd}' should pass through");
    }
}

#[test]
fn flag_first_argv_passes_through_unchanged() {
    let input = argv(&["--help"]);
    let result = normalize_argv(&input, None);
    assert_eq!(result, input);
}

#[test]
fn empty_argv_with_matching_branch_returns_current() {
    let result = normalize_argv(&[], Some("feature/665-75159"));
    assert_eq!(result, argv(&["current"]));
}

#[test]
fn empty_argv_with_hotfix_branch_returns_current() {
    let result = normalize_argv(&[], Some("hotfix/1-2"));
    assert_eq!(result, argv(&["current"]));
}

#[test]
fn empty_argv_with_fix_branch_returns_current() {
    let result = normalize_argv(&[], Some("fix/99-1000"));
    assert_eq!(result, argv(&["current"]));
}

#[test]
fn empty_argv_with_non_matching_branch_passes_through() {
    let result = normalize_argv(&[], Some("main"));
    assert_eq!(result, argv(&[]));
}

#[test]
fn empty_argv_with_none_branch_passes_through() {
    let result = normalize_argv(&[], None);
    assert_eq!(result, argv(&[]));
}

#[test]
fn empty_argv_with_detached_head_passes_through() {
    let result = normalize_argv(&[], Some("HEAD"));
    assert_eq!(result, argv(&[]));
}

#[test]
fn branch_pattern_accepts_valid_branches() {
    assert!(branch_matches_task_pattern("feature/665-75159"));
    assert!(branch_matches_task_pattern("hotfix/1-2"));
    assert!(branch_matches_task_pattern("fix/99-1000"));
}

#[test]
fn branch_pattern_rejects_wrong_prefix() {
    assert!(!branch_matches_task_pattern("chore/665-75159"));
    assert!(!branch_matches_task_pattern("main"));
    assert!(!branch_matches_task_pattern("HEAD"));
}

#[test]
fn branch_pattern_rejects_non_digit_ids() {
    assert!(!branch_matches_task_pattern("feature/abc-def"));
    assert!(!branch_matches_task_pattern("feature/1-"));
    assert!(!branch_matches_task_pattern("feature/-2"));
}

#[test]
fn branch_pattern_rejects_missing_dash() {
    assert!(!branch_matches_task_pattern("feature/12345"));
}

#[test]
fn invoked_name_uses_the_alias_the_user_typed() {
    assert_eq!(invoked_name(Some("ac")), "ac");
    assert_eq!(invoked_name(Some("/usr/local/bin/ac")), "ac");
    assert_eq!(
        invoked_name(Some("/home/me/.local/bin/active-collab")),
        "active-collab"
    );
}

// Path components are host-shaped, so the Windows separator is not exercised
// here; the suffix is what the .exe/ac.cmd pair puts in front of the user.
#[test]
fn invoked_name_drops_the_windows_executable_suffix() {
    assert_eq!(invoked_name(Some("active-collab.exe")), "active-collab");
    assert_eq!(invoked_name(Some("ac.exe")), "ac");
}

#[test]
fn invoked_name_falls_back_when_argv0_is_absent_or_empty() {
    assert_eq!(invoked_name(None), DEFAULT_PROGRAM_NAME);
    assert_eq!(invoked_name(Some("")), DEFAULT_PROGRAM_NAME);
    assert_eq!(invoked_name(Some("/")), DEFAULT_PROGRAM_NAME);
}

#[test]
fn help_and_usage_render_under_the_invoked_name() {
    let rendered = command_as("ac").render_usage().to_string();
    assert!(
        rendered.contains("ac"),
        "usage should name the alias: {rendered}"
    );
    assert!(
        !rendered.contains("active-collab"),
        "usage should not force the long name: {rendered}"
    );
}

fn parse(args: &[&str]) -> Result<Cli, clap::Error> {
    // Insert program name at position 0 as clap expects.
    let mut all = vec!["active-collab"];
    all.extend_from_slice(args);
    Cli::try_parse_from(all)
}

#[test]
fn parse_setup_add_with_all_flags() {
    let cli = parse(&[
        "setup",
        "add",
        "--name",
        "work",
        "--url",
        "https://example.com",
        "--email",
        "a@b.com",
    ])
    .unwrap();
    let Command::Setup(opts) = cli.command.unwrap() else {
        panic!("expected Setup")
    };
    let SetupCmd::Add(add) = opts.subcommand else {
        panic!("expected Add")
    };
    assert_eq!(add.name.as_deref(), Some("work"));
    assert_eq!(add.url.as_deref(), Some("https://example.com"));
    assert_eq!(add.email.as_deref(), Some("a@b.com"));
}

#[test]
fn parse_setup_add_without_flags_is_ok() {
    let cli = parse(&["setup", "add"]).unwrap();
    let Command::Setup(opts) = cli.command.unwrap() else {
        panic!()
    };
    let SetupCmd::Add(add) = opts.subcommand else {
        panic!()
    };
    assert!(add.name.is_none());
    assert!(add.url.is_none());
    assert!(add.email.is_none());
}

#[test]
fn parse_setup_list() {
    let cli = parse(&["setup", "list"]).unwrap();
    let Command::Setup(opts) = cli.command.unwrap() else {
        panic!()
    };
    assert!(matches!(opts.subcommand, SetupCmd::List));
}

#[test]
fn parse_setup_remove_requires_name() {
    // Without --name: must fail
    let err = parse(&["setup", "remove"]);
    assert!(err.is_err());
    // With --name: must succeed
    let cli = parse(&["setup", "remove", "--name", "work"]).unwrap();
    let Command::Setup(opts) = cli.command.unwrap() else {
        panic!()
    };
    let SetupCmd::Remove(r) = opts.subcommand else {
        panic!()
    };
    assert_eq!(r.name, "work");
}

#[test]
fn parse_setup_test_optional_name() {
    let cli = parse(&["setup", "test"]).unwrap();
    let Command::Setup(opts) = cli.command.unwrap() else {
        panic!()
    };
    let SetupCmd::Test(t) = opts.subcommand else {
        panic!()
    };
    assert!(t.name.is_none());

    let cli2 = parse(&["setup", "test", "--name", "work"]).unwrap();
    let Command::Setup(opts2) = cli2.command.unwrap() else {
        panic!()
    };
    let SetupCmd::Test(t2) = opts2.subcommand else {
        panic!()
    };
    assert_eq!(t2.name.as_deref(), Some("work"));
}

#[test]
fn parse_setup_language_no_arg() {
    let cli = parse(&["setup", "language"]).unwrap();
    let Command::Setup(opts) = cli.command.unwrap() else {
        panic!()
    };
    let SetupCmd::Language(l) = opts.subcommand else {
        panic!()
    };
    assert!(l.code.is_none());
}

#[test]
fn parse_setup_language_with_code() {
    let cli = parse(&["setup", "language", "pt_BR"]).unwrap();
    let Command::Setup(opts) = cli.command.unwrap() else {
        panic!()
    };
    let SetupCmd::Language(l) = opts.subcommand else {
        panic!()
    };
    assert_eq!(l.code.as_deref(), Some("pt_BR"));
}

#[test]
fn parse_setup_theme_no_arg() {
    let cli = parse(&["setup", "theme"]).unwrap();
    let Command::Setup(opts) = cli.command.unwrap() else {
        panic!()
    };
    let SetupCmd::Theme(t) = opts.subcommand else {
        panic!()
    };
    assert!(t.code.is_none());
}

#[test]
fn parse_setup_theme_with_code() {
    let cli = parse(&["setup", "theme", "nord"]).unwrap();
    let Command::Setup(opts) = cli.command.unwrap() else {
        panic!()
    };
    let SetupCmd::Theme(t) = opts.subcommand else {
        panic!()
    };
    assert_eq!(t.code.as_deref(), Some("nord"));
}

#[test]
fn parse_get_with_ref_and_display_flags() {
    let cli = parse(&[
        "get",
        "665/75159",
        "--instance",
        "work",
        "--short",
        "--no-comments",
        "--json",
        "--refresh",
    ])
    .unwrap();
    let Command::Get(g) = cli.command.unwrap() else {
        panic!()
    };
    assert_eq!(g.ref_, "665/75159");
    assert_eq!(g.display.instance.as_deref(), Some("work"));
    assert!(g.display.short);
    assert!(g.display.no_comments);
    assert!(g.display.json);
    assert!(g.display.refresh);
}

#[test]
fn parse_get_download_attachments_defaults_to_false_and_no_dir() {
    let cli = parse(&["get", "665/75159"]).unwrap();
    let Command::Get(g) = cli.command.unwrap() else {
        panic!()
    };
    assert!(!g.display.download_attachments);
    assert!(g.display.attachments_dir.is_none());
}

#[test]
fn parse_get_with_download_attachments_and_dir() {
    let cli = parse(&[
        "get",
        "665/75159",
        "--download-attachments",
        "--attachments-dir",
        "/tmp/ac-attachments",
    ])
    .unwrap();
    let Command::Get(g) = cli.command.unwrap() else {
        panic!()
    };
    assert!(g.display.download_attachments);
    assert_eq!(
        g.display.attachments_dir.as_deref(),
        Some("/tmp/ac-attachments")
    );
}

#[test]
fn parse_current_with_display_flags() {
    let cli = parse(&["current", "--instance", "work"]).unwrap();
    let Command::Current(d) = cli.command.unwrap() else {
        panic!()
    };
    assert_eq!(d.instance.as_deref(), Some("work"));
}

#[test]
fn parse_current_download_attachments_defaults_to_false_and_no_dir() {
    let cli = parse(&["current"]).unwrap();
    let Command::Current(d) = cli.command.unwrap() else {
        panic!()
    };
    assert!(!d.download_attachments);
    assert!(d.attachments_dir.is_none());
}

#[test]
fn parse_current_with_download_attachments_and_dir() {
    let cli = parse(&[
        "current",
        "--download-attachments",
        "--attachments-dir",
        "/tmp/ac-attachments",
    ])
    .unwrap();
    let Command::Current(d) = cli.command.unwrap() else {
        panic!()
    };
    assert!(d.download_attachments);
    assert_eq!(d.attachments_dir.as_deref(), Some("/tmp/ac-attachments"));
}

#[test]
fn parse_mine_no_flags() {
    let cli = parse(&["mine"]).unwrap();
    assert!(matches!(cli.command, Some(Command::Mine(_))));
}

#[test]
fn parse_list_alias_for_mine() {
    let cli = parse(&["list"]).unwrap();
    assert!(matches!(cli.command, Some(Command::Mine(_))));
}

#[test]
fn parse_browse() {
    let cli = parse(&["browse"]).unwrap();
    assert!(matches!(cli.command, Some(Command::Browse(_))));
}

#[test]
fn parse_time_log_with_all_flags() {
    let cli = parse(&[
        "time",
        "log",
        "665/75159",
        "--hours",
        "1.5",
        "--date",
        "2026-01-15",
        "--summary",
        "Deploy",
        "--job-type",
        "Development",
        "--json",
        "--instance",
        "work",
    ])
    .unwrap();
    let Command::Time(opts) = cli.command.unwrap() else {
        panic!("expected Time")
    };
    let TimeCmd::Log(log) = opts.subcommand else {
        panic!("expected Log")
    };
    assert_eq!(log.task_ref.as_deref(), Some("665/75159"));
    assert_eq!(log.hours, 1.5);
    assert_eq!(log.date.as_deref(), Some("2026-01-15"));
    assert_eq!(log.summary.as_deref(), Some("Deploy"));
    assert_eq!(log.job_type.as_deref(), Some("Development"));
    assert!(log.json);
    assert_eq!(log.instance.as_deref(), Some("work"));
}

#[test]
fn parse_time_log_without_task_ref_defaults_to_none() {
    let cli = parse(&["time", "log", "--hours", "2"]).unwrap();
    let Command::Time(opts) = cli.command.unwrap() else {
        panic!("expected Time")
    };
    let TimeCmd::Log(log) = opts.subcommand else {
        panic!("expected Log")
    };
    assert!(log.task_ref.is_none());
    assert_eq!(log.hours, 2.0);
    assert!(log.date.is_none());
    assert!(log.summary.is_none());
    assert!(log.job_type.is_none());
}

#[test]
fn time_report_parses_start_end_and_instance() {
    let cli = parse(&[
        "time",
        "report",
        "--start",
        "01-08-2026",
        "--end",
        "30-08-2026",
        "--instance",
        "work",
    ])
    .unwrap();
    let Command::Time(opts) = cli.command.unwrap() else {
        panic!("expected Time")
    };
    let TimeCmd::Report(report) = opts.subcommand else {
        panic!("expected Report")
    };
    assert_eq!(report.start.as_deref(), Some("01-08-2026"));
    assert_eq!(report.end.as_deref(), Some("30-08-2026"));
    assert_eq!(report.instance.as_deref(), Some("work"));
}

#[test]
fn time_report_missing_start_or_end_is_usage_error() {
    assert!(parse(&["time", "report", "--end", "30-08-2026"]).is_err());
    assert!(parse(&["time", "report", "--start", "01-08-2026"]).is_err());
}

fn time_report_args(args: &[&str]) -> TimeReportArgs {
    let mut all = vec!["time", "report"];
    all.extend_from_slice(args);
    let Command::Time(opts) = parse(&all).unwrap().command.unwrap() else {
        panic!("expected Time")
    };
    let TimeCmd::Report(report) = opts.subcommand else {
        panic!("expected Report")
    };
    report
}

#[test]
fn time_report_format_defaults_to_xlsx_and_accepts_csv() {
    let default = time_report_args(&["--period", "month"]);
    assert_eq!(default.format, ReportFormatArg::Xlsx);
    let csv = time_report_args(&["--period", "month", "--format", "csv"]);
    assert_eq!(csv.format, ReportFormatArg::Csv);
}

#[test]
fn time_report_period_parses_each_preset() {
    for (raw, expected) in [
        ("month", ReportPeriodArg::Month),
        ("fortnight", ReportPeriodArg::Fortnight),
        ("week", ReportPeriodArg::Week),
    ] {
        let report = time_report_args(&["--period", raw]);
        assert_eq!(report.period, Some(expected));
        assert!(report.start.is_none() && report.end.is_none());
    }
}

#[test]
fn time_report_invalid_option_combinations_are_usage_errors() {
    for args in [
        &[
            "--period",
            "month",
            "--start",
            "01-08-2026",
            "--end",
            "30-08-2026",
        ][..],
        &["--period", "month", "--start", "01-08-2026"],
        &["--period", "month", "--end", "30-08-2026"],
        &["--start", "01-08-2026"],
        &["--end", "30-08-2026"],
        &[],
        &["--period", "year"],
        &["--period", "month", "--format", "pdf"],
    ] {
        let mut all = vec!["time", "report"];
        all.extend_from_slice(args);
        assert!(parse(&all).is_err(), "{args:?}");
    }
}

#[test]
fn parse_time_log_missing_hours_is_usage_error() {
    let err = parse(&["time", "log", "665/75159"]);
    assert!(err.is_err());
}

fn parse_task_create(args: &[&str]) -> Option<TaskCreateArgs> {
    let argv: Vec<&str> = ["task", "create"].iter().chain(args).copied().collect();
    match parse(&argv).ok()?.command? {
        Command::Task(TaskOpts {
            subcommand: TaskCmd::Create(create),
        }) => Some(create),
        other => panic!("expected task create, got {other:?}"),
    }
}

#[test]
fn parse_task_create_with_all_flags() {
    let create = parse_task_create(&[
        "--project",
        "665",
        "--name",
        "Draft the report",
        "-m",
        "-",
        "--html",
        "--list",
        "In progress",
        "--assignee",
        "Jane Doe",
        "--estimate",
        "2.5",
        "--json",
        "--instance",
        "work",
    ])
    .unwrap();
    assert_eq!(create.project, 665);
    assert_eq!(create.name, "Draft the report");
    assert_eq!(create.body.as_deref(), Some("-"));
    assert!(create.html);
    assert_eq!(create.list.as_deref(), Some("In progress"));
    assert_eq!(create.assignee.as_deref(), Some("Jane Doe"));
    assert_eq!(create.estimate, Some(2.5));
    assert!(create.json);
    assert_eq!(create.instance.as_deref(), Some("work"));
}

#[test]
fn parse_task_create_needs_a_numeric_project_and_a_name() {
    assert!(parse_task_create(&["--project", "665", "--name", "n"]).is_some());
    assert!(parse_task_create(&["--name", "n"]).is_none());
    assert!(parse_task_create(&["--project", "665"]).is_none());
    assert!(parse_task_create(&["--project", "Website", "--name", "n"]).is_none());
}

#[test]
fn parse_task_set_with_all_flags() {
    let cli = parse(&[
        "task",
        "set",
        "665/75159",
        "--status",
        "completed",
        "--assignee",
        "42",
        "--estimate",
        "8",
        "--json",
        "--instance",
        "work",
    ])
    .unwrap();
    let Command::Task(opts) = cli.command.unwrap() else {
        panic!("expected Task")
    };
    let TaskCmd::Set(set) = opts.subcommand else {
        panic!("expected task set")
    };
    assert_eq!(set.task_ref.as_deref(), Some("665/75159"));
    assert_eq!(set.status.as_deref(), Some("completed"));
    assert_eq!(set.assignee.as_deref(), Some("42"));
    assert_eq!(set.estimate, Some(8.0));
    assert!(set.json);
    assert_eq!(set.instance.as_deref(), Some("work"));
}

#[test]
fn parse_task_set_list_alone_carries_the_list_value() {
    let cli = parse(&["task", "set", "10/99", "--list", "In progress"]).unwrap();
    let Command::Task(opts) = cli.command.unwrap() else {
        panic!("expected Task")
    };
    let TaskCmd::Set(set) = opts.subcommand else {
        panic!("expected task set")
    };
    assert_eq!(set.task_ref.as_deref(), Some("10/99"));
    assert_eq!(set.list.as_deref(), Some("In progress"));
    assert!(set.status.is_none() && set.assignee.is_none() && set.estimate.is_none());
}

#[test]
fn parse_task_set_list_combines_with_status_assignee_and_estimate() {
    let cli = parse(&[
        "task",
        "set",
        "10/99",
        "--status",
        "done",
        "--assignee",
        "9",
        "--estimate",
        "2",
        "--list",
        "12",
    ])
    .unwrap();
    let Command::Task(opts) = cli.command.unwrap() else {
        panic!("expected Task")
    };
    let TaskCmd::Set(set) = opts.subcommand else {
        panic!("expected task set")
    };
    assert_eq!(set.status.as_deref(), Some("done"));
    assert_eq!(set.assignee.as_deref(), Some("9"));
    assert_eq!(set.estimate, Some(2.0));
    assert_eq!(set.list.as_deref(), Some("12"));
}

#[test]
fn parse_task_set_without_task_ref_defaults_to_none() {
    let cli = parse(&["task", "set", "--status", "open"]).unwrap();
    let Command::Task(opts) = cli.command.unwrap() else {
        panic!("expected Task")
    };
    let TaskCmd::Set(set) = opts.subcommand else {
        panic!("expected task set")
    };
    assert!(set.task_ref.is_none());
    assert_eq!(set.status.as_deref(), Some("open"));
    assert!(set.assignee.is_none());
    assert!(set.estimate.is_none());
}

#[test]
fn parse_task_set_with_no_flags_still_parses() {
    // Field presence is a runtime usage error (task_set_core), not a parse error.
    let cli = parse(&["task", "set", "665/75159"]).unwrap();
    let Command::Task(opts) = cli.command.unwrap() else {
        panic!("expected Task")
    };
    let TaskCmd::Set(set) = opts.subcommand else {
        panic!("expected task set")
    };
    assert!(set.status.is_none());
    assert!(set.assignee.is_none());
    assert!(set.estimate.is_none());
}

#[test]
fn parse_unknown_subcommand_returns_error() {
    let err = parse(&["unknown-cmd"]);
    assert!(err.is_err());
}

#[test]
fn parse_no_subcommand_yields_none_command() {
    let cli = parse(&[]).unwrap();
    assert!(cli.command.is_none());
}

#[test]
fn parse_missing_required_ref_for_get_returns_error() {
    let err = parse(&["get"]);
    assert!(err.is_err());
}

#[test]
fn bare_no_command_action_tty_yields_run_mine() {
    assert_eq!(bare_no_command_action(true), BareNoCommandAction::RunMine);
}

#[test]
fn bare_no_command_action_non_tty_yields_help_exit2() {
    assert_eq!(
        bare_no_command_action(false),
        BareNoCommandAction::HelpExit2
    );
}

// Verify normalize_argv still takes precedence: a bare ref becomes `get`,
// never reaching the no-command default.
#[test]
fn bare_ref_routes_to_get_before_no_command_default() {
    let result = normalize_argv(&argv(&["665/75159"]), None);
    assert_eq!(result.first().map(String::as_str), Some("get"));
}

// Verify task-branch normalization takes precedence over the no-command default.
#[test]
fn task_branch_routes_to_current_before_no_command_default() {
    let result = normalize_argv(&[], Some("feature/665-75159"));
    assert_eq!(result, argv(&["current"]));
}

// Empty argv with a non-task branch leaves argv empty; the TTY function governs what follows.
#[test]
fn empty_argv_non_task_branch_leaves_argv_empty_for_tty_decision() {
    let result = normalize_argv(&[], Some("main"));
    assert!(result.is_empty());
}

// Explicit subcommands parse successfully regardless of TTY state.
#[test]
fn explicit_mine_subcommand_parses_to_some_command() {
    let cli = parse(&["mine"]).unwrap();
    assert!(matches!(cli.command, Some(Command::Mine(_))));
}

#[test]
fn explicit_get_subcommand_parses_to_some_command() {
    let cli = parse(&["get", "1/2"]).unwrap();
    assert!(matches!(cli.command, Some(Command::Get(_))));
}

#[test]
fn parse_comment_html_flag_with_message() {
    let cli = parse(&["comment", "665/75159", "-m", "hi", "--html"]).unwrap();
    let Command::Comment(args) = cli.command.unwrap() else {
        panic!("expected Comment")
    };
    assert_eq!(args.task_ref.as_deref(), Some("665/75159"));
    assert_eq!(args.message.as_deref(), Some("hi"));
    assert!(args.html);
}

#[test]
fn parse_comment_html_flag_without_message() {
    let cli = parse(&["comment", "665/75159", "--html"]).unwrap();
    let Command::Comment(args) = cli.command.unwrap() else {
        panic!("expected Comment")
    };
    assert!(args.message.is_none());
    assert!(args.html);
}

#[test]
fn parse_comment_html_flag_defaults_to_false() {
    let cli = parse(&["comment", "665/75159", "-m", "hi"]).unwrap();
    let Command::Comment(args) = cli.command.unwrap() else {
        panic!("expected Comment")
    };
    assert!(!args.html);
}

#[test]
fn comment_help_lists_html_flag() {
    let help = command_as("ac")
        .find_subcommand("comment")
        .expect("comment subcommand must exist")
        .clone()
        .render_long_help()
        .to_string();
    assert!(
        help.contains("--html"),
        "comment help must list --html: {help}"
    );
}

#[test]
fn parse_mcp_subcommand_takes_no_arguments() {
    let cli = parse(&["mcp"]).unwrap();
    assert!(matches!(cli.command, Some(Command::Mcp)));
    assert!(parse(&["mcp", "extra"]).is_err());
}

#[test]
fn normalize_argv_keeps_mcp_as_a_command_not_a_task_ref() {
    assert_eq!(normalize_argv(&argv(&["mcp"]), None), argv(&["mcp"]));
}

#[test]
fn mine_filter_output_flags_collect_every_label_and_one_task_list() {
    let cli = parse(&[
        "mine",
        "--label",
        "STATUS:GO LIVE",
        "--label",
        "ROTINA MENSAL",
        "--task-list",
        "Go live",
    ])
    .expect("the filter flags must parse");
    let Some(Command::Mine(args)) = cli.command else {
        panic!("expected the mine command");
    };
    let shown = format!("{args:?}");
    assert!(
        shown.contains(r#"label: ["STATUS:GO LIVE", "ROTINA MENSAL"]"#),
        "{shown}"
    );
    assert!(shown.contains(r#"task_list: Some("Go live")"#), "{shown}");
}

#[test]
fn mine_filter_output_flags_are_absent_by_default() {
    let cli = parse(&["mine"]).unwrap();
    let Some(Command::Mine(args)) = cli.command else {
        panic!("expected the mine command");
    };
    let shown = format!("{args:?}");
    assert!(shown.contains("task_list: None"), "{shown}");
}

#[test]
fn mine_filter_output_rejects_an_empty_label_with_usage_exit_2() {
    let err = parse(&["mine", "--label", ""]).unwrap_err();
    assert_eq!(err.exit_code(), 2);
    assert_eq!(err.kind(), clap::error::ErrorKind::ValueValidation);
}

#[test]
fn mine_filter_output_rejects_an_empty_task_list_with_usage_exit_2() {
    let err = parse(&["mine", "--task-list", ""]).unwrap_err();
    assert_eq!(err.kind(), clap::error::ErrorKind::ValueValidation);
}

#[test]
fn parse_get_and_current_accept_no_dependencies() {
    let cli = parse(&["get", "665/75159", "--json", "--no-dependencies"]).unwrap();
    let Command::Get(g) = cli.command.unwrap() else {
        panic!()
    };
    assert!(g.display.no_dependencies);

    let cli = parse(&["current", "--json", "--no-dependencies"]).unwrap();
    let Command::Current(d) = cli.command.unwrap() else {
        panic!()
    };
    assert!(d.no_dependencies);
}

#[test]
fn parse_get_looks_dependencies_up_by_default() {
    let cli = parse(&["get", "665/75159", "--json"]).unwrap();
    let Command::Get(g) = cli.command.unwrap() else {
        panic!()
    };
    assert!(!g.display.no_dependencies);
}

#[test]
fn mine_phase_filter_flag_parses_each_phase_key() {
    for phase in crate::board::Phase::ALL {
        let cli = parse(&["mine", "--phase", phase.key()]).expect("a phase key must parse");
        let Some(Command::Mine(args)) = cli.command else {
            panic!("expected the mine command");
        };
        assert_eq!(args.phase, Some(phase));
    }
    let Some(Command::Mine(args)) = parse(&["mine"]).unwrap().command else {
        panic!("expected the mine command");
    };
    assert_eq!(args.phase, None);
}

#[test]
fn mine_phase_filter_flag_rejects_an_unknown_key_and_lists_the_valid_ones() {
    let err = parse(&["mine", "--phase", "done"]).unwrap_err();
    assert_eq!(err.exit_code(), 2);
    let message = err.to_string();
    for key in ["to_do", "in_progress", "in_review", "ready_for_release"] {
        assert!(message.contains(key), "{message}");
    }
}

#[test]
fn mine_phase_filter_flag_keys_are_exact() {
    let err = parse(&["mine", "--phase", "IN_REVIEW"]).unwrap_err();
    assert_eq!(err.exit_code(), 2);
}

#[test]
fn parse_setup_board_without_a_subcommand_shows() {
    let cli = parse(&["setup", "board"]).unwrap();
    let Command::Setup(opts) = cli.command.unwrap() else {
        panic!()
    };
    let SetupCmd::Board(board) = opts.subcommand else {
        panic!()
    };
    assert!(board.action.is_none());
}

#[test]
fn parse_setup_board_set_takes_a_column_and_both_keyword_options() {
    let cli = parse(&[
        "setup",
        "board",
        "set",
        "in_review",
        "--lists",
        "a, b",
        "--labels",
        "",
    ])
    .unwrap();
    let Command::Setup(opts) = cli.command.unwrap() else {
        panic!()
    };
    let SetupCmd::Board(board) = opts.subcommand else {
        panic!()
    };
    let Some(BoardCmd::Set(set)) = board.action else {
        panic!()
    };
    assert_eq!(set.column, "in_review");
    assert_eq!(set.lists.as_deref(), Some("a, b"));
    assert_eq!(set.labels.as_deref(), Some(""));
}

#[test]
fn parse_setup_board_set_without_a_column_is_rejected() {
    assert!(parse(&["setup", "board", "set", "--lists", "a"]).is_err());
}

#[test]
fn parse_setup_board_reset() {
    let cli = parse(&["setup", "board", "reset"]).unwrap();
    let Command::Setup(opts) = cli.command.unwrap() else {
        panic!()
    };
    let SetupCmd::Board(board) = opts.subcommand else {
        panic!()
    };
    assert!(matches!(board.action, Some(BoardCmd::Reset)));
}

#[test]
fn parse_comment_attach_repeats_in_order() {
    let cli = parse(&[
        "comment",
        "1/2",
        "--attach",
        "a.png",
        "--attach",
        "qa/r.html",
    ])
    .unwrap();
    let Command::Comment(args) = cli.command.unwrap() else {
        panic!("expected Comment")
    };
    assert_eq!(
        args.attach,
        vec![
            std::path::PathBuf::from("a.png"),
            std::path::PathBuf::from("qa/r.html")
        ]
    );
}

#[test]
fn parse_comment_without_attach_has_no_files() {
    let cli = parse(&["comment", "1/2", "-m", "hi"]).unwrap();
    let Command::Comment(args) = cli.command.unwrap() else {
        panic!("expected Comment")
    };
    assert!(args.attach.is_empty());
}

#[test]
fn parse_task_attach_carries_ref_files_json_and_instance() {
    let cli = parse(&[
        "task",
        "attach",
        "10/99",
        "--attach",
        "a.png",
        "--attach",
        "b.pdf",
        "--json",
        "--instance",
        "work",
    ])
    .unwrap();
    let Command::Task(opts) = cli.command.unwrap() else {
        panic!("expected Task")
    };
    let TaskCmd::Attach(attach) = opts.subcommand else {
        panic!("expected task attach")
    };
    assert_eq!(attach.task_ref.as_deref(), Some("10/99"));
    assert_eq!(attach.attach.len(), 2);
    assert!(attach.json);
    assert_eq!(attach.instance.as_deref(), Some("work"));
}

#[test]
fn parse_task_attach_without_a_file_is_refused() {
    assert!(parse(&["task", "attach", "10/99"]).is_err());
}

#[test]
fn parse_schema_subcommand_takes_no_arguments() {
    let cli = parse(&["schema"]).unwrap();
    assert!(matches!(cli.command, Some(Command::Schema)));
    assert!(parse(&["schema", "extra"]).is_err());
}

#[test]
fn normalize_argv_keeps_schema_as_a_command_not_a_task_ref() {
    assert_eq!(normalize_argv(&argv(&["schema"]), None), argv(&["schema"]));
}

fn long_help_of(program: &str, path: &[&str]) -> String {
    let mut command = command_as(program);
    for name in path {
        command = command
            .find_subcommand(name)
            .unwrap_or_else(|| panic!("no subcommand {name} in {path:?}"))
            .clone();
    }
    command.render_long_help().to_string()
}

fn example_lines(help: &str) -> Vec<String> {
    let (_, block) = help
        .split_once("Examples:\n")
        .unwrap_or_else(|| panic!("no Examples block in {help}"));
    block.lines().map(|line| line.trim().to_owned()).collect()
}

fn json_flag_help(help: &str) -> String {
    let (_, after) = help
        .split_once("--json\n")
        .unwrap_or_else(|| panic!("no --json flag in {help}"));
    after
        .lines()
        .take_while(|line| !line.trim().is_empty())
        .map(str::trim)
        .collect::<Vec<_>>()
        .join(" ")
}

#[test]
fn get_and_current_describe_json_in_the_words_of_mine() {
    let mine = json_flag_help(&long_help_of("ac", &["mine"]));
    assert_eq!(
        mine,
        "Print curated minified JSON for agent/LLM consumption; never launches the TUI"
    );
    for command in ["get", "current"] {
        let help = long_help_of("ac", &[command]);
        assert_eq!(json_flag_help(&help), mine, "{command}: {help}");
        assert!(!help.contains("raw task JSON"), "{command}: {help}");
    }
}

#[test]
fn help_lists_the_examples_of_get_with_a_json_one() {
    let help = long_help_of("ac", &["get"]);
    let examples = example_lines(&help);
    assert!(examples.contains(&"ac get 665/75159".to_owned()), "{help}");
    assert!(
        examples
            .iter()
            .any(|example| example.starts_with("ac get ") && example.contains("--json")),
        "{help}"
    );
}

#[test]
fn help_lists_the_examples_of_task_create() {
    let help = long_help_of("ac", &["task", "create"]);
    let examples = example_lines(&help);
    assert!(examples.len() >= 2, "{help}");
    assert!(
        examples
            .iter()
            .all(|example| example.starts_with("ac task create --project ")),
        "{help}"
    );
}

#[test]
fn help_lists_the_examples_of_a_nested_command_not_its_parents() {
    let help = long_help_of("ac", &["setup", "board", "set"]);
    let examples = example_lines(&help);
    assert!(
        examples
            .iter()
            .all(|example| example.starts_with("ac setup board set ")),
        "{help}"
    );
    let parent = example_lines(&long_help_of("ac", &["setup", "board"]));
    assert!(
        parent.iter().all(|example| !example.contains(" set ")),
        "{parent:?}"
    );
    assert_ne!(examples, parent);
}

#[test]
fn help_lists_the_examples_with_ac_under_the_invoked_name_active_collab() {
    let help = command_as("active-collab")
        .try_get_matches_from(["active-collab", "get", "--help"])
        .unwrap_err()
        .to_string();
    assert!(help.contains("active-collab get"), "usage line: {help}");
    let examples = example_lines(&help);
    assert!(!examples.is_empty(), "{help}");
    assert!(
        examples.iter().all(|example| example.starts_with("ac ")),
        "{help}"
    );
}

#[test]
fn help_lists_the_examples_of_every_command_exactly_as_the_contract_holds_them() {
    for path in [
        vec!["setup", "add"],
        vec!["setup", "board"],
        vec!["get"],
        vec!["current"],
        vec!["mine"],
        vec!["browse"],
        vec!["comment"],
        vec!["time", "log"],
        vec!["time", "report"],
        vec!["task", "set"],
        vec!["task", "attach"],
        vec!["skill"],
        vec!["mcp"],
        vec!["schema"],
    ] {
        let meta = crate::contract::meta(&path.join(" ")).unwrap();
        let help = long_help_of("ac", &path);
        assert_eq!(example_lines(&help), meta.examples, "{path:?}");
        assert!(help
            .trim_end()
            .ends_with(meta.examples[meta.examples.len() - 1]));
    }
}

#[test]
fn help_lists_the_examples_only_on_commands_that_run() {
    assert!(!long_help_of("ac", &["setup"]).contains("Examples:"));
    assert!(!long_help_of("ac", &["task"]).contains("Examples:"));
    assert!(!command_as("ac")
        .render_long_help()
        .to_string()
        .contains("Examples:"));
}

#[test]
fn help_lists_the_exit_codes_in_the_root_help() {
    for help in [
        command_as("ac").render_long_help().to_string(),
        command_as("ac").render_help().to_string(),
    ] {
        assert!(help.contains("Exit codes:"), "{help}");
        for line in ["0  SUCCESS", "1  ERROR", "2  INVALID_USAGE"] {
            assert!(help.contains(line), "missing {line:?} in {help}");
        }
    }
}
