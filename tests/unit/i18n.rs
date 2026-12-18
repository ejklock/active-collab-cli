use super::*;

#[test]
fn supported_contains_en_and_pt_br() {
    assert!(SUPPORTED.contains(&"en"));
    assert!(SUPPORTED.contains(&"pt_BR"));
    assert_eq!(SUPPORTED.len(), 2);
}

#[test]
fn resolve_env_wins_over_db() {
    let result = resolve_language(Some("pt_BR"), Some("en"));
    assert_eq!(result, "pt_BR");
}

#[test]
fn resolve_db_fallback_when_env_empty() {
    let result = resolve_language(Some(""), Some("pt_BR"));
    assert_eq!(result, "pt_BR");
}

#[test]
fn resolve_db_fallback_when_env_none() {
    let result = resolve_language(None, Some("pt_BR"));
    assert_eq!(result, "pt_BR");
}

#[test]
fn resolve_pt_br_utf8_normalizes_to_pt_br() {
    let result = resolve_language(Some("pt_BR.UTF-8"), None);
    assert_eq!(result, "pt_BR");
}

#[test]
fn resolve_unsupported_locale_falls_through_to_en() {
    let result = resolve_language(Some("zz"), Some("zz"));
    assert_eq!(result, "en");
}

#[test]
fn resolve_both_empty_returns_en() {
    let result = resolve_language(Some(""), Some(""));
    assert_eq!(result, "en");
}

#[test]
fn resolve_both_none_returns_en() {
    let result = resolve_language(None, None);
    assert_eq!(result, "en");
}

#[test]
fn resolve_env_en_falls_through_to_db_pt_br() {
    // Python _normalize_locale("en") returns "" (unrecognized), so a literal
    // "en" env value must fall through and let the db value win.
    let result = resolve_language(Some("en"), Some("pt_BR"));
    assert_eq!(result, "pt_BR");
}

#[test]
fn resolve_env_en_with_no_db_returns_en_terminal_fallback() {
    // "en" is unrecognized by normalize_locale; with no db value the
    // terminal fallback at the end of resolve_language returns "en".
    let result = resolve_language(Some("en"), None);
    assert_eq!(result, "en");
}

#[test]
fn set_and_current_language_round_trip() {
    set_language("pt_BR");
    assert_eq!(current_language(), "pt_BR");
    set_language("en");
    assert_eq!(current_language(), "en");
}

#[test]
fn a_language_set_by_one_test_thread_does_not_reach_another() {
    let (set_tx, set_rx) = std::sync::mpsc::channel();
    let (seen_tx, seen_rx) = std::sync::mpsc::channel::<()>();
    let setter = std::thread::spawn(move || {
        set_language("pt_BR");
        set_tx.send(()).unwrap();
        seen_rx.recv().unwrap();
        set_language("en");
    });
    set_rx.recv().unwrap();
    let seen = (current_language(), t("Title"));
    seen_tx.send(()).unwrap();
    setter.join().unwrap();
    assert_eq!(seen, ("en".to_owned(), "Title".to_owned()));
}

#[test]
fn t_returns_input_unchanged_under_en() {
    set_language("en");
    assert_eq!(t("Hello"), "Hello");
    assert_eq!(
        t("Error: no instances configured."),
        "Error: no instances configured."
    );
    assert_eq!(t(""), "");
    set_language("en");
}

#[test]
fn t_translates_known_keys_under_pt_br() {
    set_language("pt_BR");
    assert_eq!(t("Task"), "Tarefa");
    assert_eq!(t("Title"), "Título");
    assert_eq!(t("Assignee"), "Responsável");
    assert_eq!(t("Open"), "Aberto");
    assert_eq!(t("Completed"), "Concluído");
    assert_eq!(t("Comments"), "Comentários");
    assert_eq!(t("Description"), "Descrição");
    assert_eq!(t("(no description)"), "(sem descrição)");
    assert_eq!(t("(unassigned)"), "(não atribuído)");
    assert_eq!(t("(unknown)"), "(desconhecido)");
    assert_eq!(t("Projects"), "Projetos");
    assert_eq!(t("Tasks"), "Tarefas");
    assert_eq!(t("Settings"), "Configurações");
    assert_eq!(t("Error:"), "Erro:");
    assert_eq!(
        t("No open tasks assigned to you."),
        "Nenhuma tarefa aberta atribuída a você."
    );
    set_language("en");
}

#[test]
fn t_returns_identity_for_unknown_key_under_pt_br() {
    set_language("pt_BR");
    assert_eq!(t("Some unlisted key"), "Some unlisted key");
    assert_eq!(t(""), "");
    set_language("en");
}

#[test]
fn pt_br_json_parses_and_is_nonempty() {
    let catalog = pt_br_catalog();
    assert!(
        !catalog.is_empty(),
        "pt_BR.json must parse to a non-empty map"
    );
}

#[test]
fn pt_br_catalog_completeness_all_oracle_keys_present() {
    // Keys transcribed directly from src/active_collab/i18n.py _CATALOG['pt_BR'].
    // This list is the source of truth — NOT derived from the Rust catalog —
    // so the test fails if any key is dropped from pt_BR.json.
    let oracle_keys: &[&str] = &[
        "Task",
        "Title",
        "Status",
        "Assignee",
        "Start",
        "Due",
        "Estimate",
        "Logged",
        "Description",
        "(no description)",
        "(unassigned)",
        "(unknown)",
        "Comments",
        "Completed",
        "Open",
        "INSTANCE",
        "PROJECT",
        "TASK#",
        "TASK_ID",
        "NAME",
        "No instances configured. Run: ac setup add",
        "Error: no instances configured. Run: ac setup add",
        "Error: no instances configured. Run: active-collab setup add",
        "Error: instance '{name}' not found. Known: {known}",
        "Error: multiple instances configured ({names}). Use --instance NAME.",
        "Error: multiple instances ({names}). Use --instance NAME.",
        "Error: cannot parse task ref '{ref}'. Use URL or PROJECT_ID/TASK_ID (e.g. 665/75159).",
        "Error: task {p}/{t} not found (HTTP {status}).",
        "Error: --name, --url and --email are required.",
        "Error: password is required.",
        "Error: {detail}",
        "Error: instance '{name}' not found.",
        "Error: not in a git repository or HEAD is detached.",
        "Error: branch '{branch}' does not match expected pattern (feature|hotfix|fix)/PROJECT_ID-TASK_ID (e.g. feature/665-75159).",
        "No open tasks assigned to you.",
        "Connectivity: OK",
        "Connectivity: FAILED (HTTP {status})",
        "Connectivity: FAILED ({exc})",
        "Instance '{name}' saved.",
        "Instance '{name}' removed.",
        "OK ({status})",
        "FAILED (HTTP {status})",
        "FAILED ({exc})",
        "Projects",
        "Tasks",
        "My Open Tasks",
        "Assets",
        "Branch type (Enter to confirm, q cancel)",
        "Terminal too small",
        "Resize to continue",
        "Press any key...",
        "Press any key to exit...",
        "Downloaded:",
        "Error:",
        "move",
        "select",
        "quit",
        "back",
        "create branch",
        "assets",
        "scroll",
        "page",
        "open",
        "download",
        "refresh",
        "Details",
        "Artifacts",
        "Project",
        "Error: 'browse' requires an interactive terminal (TTY).",
        "Error: unsupported language '{code}'. Supported: {supported}.",
        "Language set to '{code}'.",
        "Current language: {code}",
        "Settings",
        "Language",
        "Active instance",
        "English",
        "Portuguese (Brazil)",
        "settings",
    ];

    let catalog = pt_br_catalog();
    let missing: Vec<&&str> = oracle_keys
        .iter()
        .filter(|k| !catalog.contains_key(**k))
        .collect();

    assert!(
        missing.is_empty(),
        "pt_BR catalog missing keys from Python oracle: {missing:?}"
    );
}

#[test]
fn fill_substitutes_one_placeholder() {
    assert_eq!(fill("hello {name}!", &[("{name}", "Ana")]), "hello Ana!");
}

#[test]
fn fill_substitutes_two_placeholders_in_either_order() {
    let pairs = [("{a}", "1"), ("{b}", "2")];
    assert_eq!(fill("{a} then {b}", &pairs), "1 then 2");
    assert_eq!(fill("{b} then {a}", &pairs), "2 then 1");
}

#[test]
fn fill_does_not_substitute_inside_a_value() {
    let pairs = [("{a}", "{b}"), ("{b}", "x")];
    assert_eq!(fill("{a} and {b}", &pairs), "{b} and x");
}

#[test]
fn fill_keeps_a_placeholder_not_listed() {
    assert_eq!(fill("{a} {other}", &[("{a}", "1")]), "1 {other}");
}

#[test]
fn fill_substitutes_a_repeated_placeholder_at_both_places() {
    assert_eq!(fill("{a}-{a}", &[("{a}", "z")]), "z-z");
}

#[test]
fn fill_accepts_an_empty_value() {
    assert_eq!(fill("[{a}]", &[("{a}", "")]), "[]");
}

#[test]
fn fill_handles_non_ascii_text_and_values() {
    assert_eq!(
        fill("não achei {a} — ok", &[("{a}", "ção")]),
        "não achei ção — ok"
    );
}

#[test]
fn fill_copies_an_unclosed_brace_at_the_end() {
    assert_eq!(fill("{a} tail {", &[("{a}", "1")]), "1 tail {");
}

fn help_texts(command: &clap::Command, texts: &mut Vec<String>) {
    let about = [command.get_about(), command.get_long_about()];
    let args = command
        .get_arguments()
        .flat_map(|arg| [arg.get_help(), arg.get_long_help()]);
    texts.extend(
        about
            .into_iter()
            .chain(args)
            .flatten()
            .map(|text| text.to_string()),
    );
    for sub in command.get_subcommands() {
        help_texts(sub, texts);
    }
}

#[test]
fn no_catalog_key_is_a_help_text_because_help_is_never_translated() {
    let mut texts = Vec::new();
    help_texts(&crate::cli::command_as("ac"), &mut texts);
    let placeholder = regex::Regex::new(r"\\\{[A-Za-z_]+\\\}").unwrap();
    let mut dead: Vec<&String> = pt_br_catalog()
        .keys()
        .filter(|key| {
            let escaped = regex::escape(key.trim_end_matches('.'));
            let pattern = placeholder.replace_all(&escaped, ".+");
            let key_as_help = regex::Regex::new(&format!("^{pattern}$")).unwrap();
            texts
                .iter()
                .any(|text| key_as_help.is_match(text.trim_end_matches('.')))
        })
        .collect();
    dead.sort();
    assert!(
        dead.is_empty(),
        "catalog keys that only match --help text: {dead:#?}"
    );
}
