use super::*;
use crate::config::Config;
use crate::i18n::set_language;
use crate::render;
use crate::store::Store;
use std::sync::Mutex;
use tempfile::TempDir;
use wiremock::matchers::{body_json, header, method, path, path_regex};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn mine_outcome_code(outcome: MineOutcome) -> i32 {
    match outcome {
        MineOutcome::Done(code) => code,
        MineOutcome::TuiLaunch { .. } => panic!("expected Done, got TuiLaunch"),
    }
}

static LANG_MUTEX: Mutex<()> = Mutex::new(());

fn make_store() -> (TempDir, Store) {
    let dir = TempDir::new().unwrap();
    let db_path = dir.path().join("test.db");
    let config = Config {
        db_path,
        task_cache_ttl_hours: 24,
    };
    let store = Store::open(&config).unwrap();
    (dir, store)
}

fn make_http() -> Http {
    Http::new().unwrap()
}

fn sample_instance(store: &Store, name: &str) -> Instance {
    let inst = Instance {
        name: name.to_owned(),
        base_url: format!("https://{name}.example.com"),
        email: format!("{name}@example.com"),
        token: format!("tok-{name}"),
        user_id: Some(42),
    };
    InstanceRepository::new(store.conn()).save(&inst).unwrap();
    inst
}

fn output_str(buf: &[u8]) -> &str {
    std::str::from_utf8(buf).unwrap()
}

#[test]
fn setup_list_empty_prints_no_instances_message() {
    let (_dir, store) = make_store();
    let repo = InstanceRepository::new(store.conn());
    let mut out = Vec::new();
    let code = setup_list(&repo, &mut out);
    assert_eq!(code, 0);
    assert!(
        output_str(&out).contains("No instances configured"),
        "got: {}",
        output_str(&out)
    );
    assert!(output_str(&out).contains("ac setup add"));
}

#[test]
fn setup_list_nonempty_prints_header_separator_and_rows() {
    let (_dir, store) = make_store();
    sample_instance(&store, "work");
    let repo = InstanceRepository::new(store.conn());
    let mut out = Vec::new();
    let code = setup_list(&repo, &mut out);
    assert_eq!(code, 0);
    let s = output_str(&out);
    assert!(s.contains("NAME"), "header missing NAME: {s}");
    assert!(s.contains("URL"), "header missing URL: {s}");
    assert!(s.contains("EMAIL"), "header missing EMAIL: {s}");
    assert!(s.contains("USER_ID"), "header missing USER_ID: {s}");
    assert!(
        s.contains(&"-".repeat(100)),
        "100-char separator missing: {s}"
    );
    assert!(s.contains("work"), "instance row missing: {s}");
}

#[test]
fn setup_list_row_formatting_matches_widths() {
    let (_dir, store) = make_store();
    sample_instance(&store, "myinst");
    let repo = InstanceRepository::new(store.conn());
    let mut out = Vec::new();
    setup_list(&repo, &mut out);
    let s = output_str(&out);
    let lines: Vec<&str> = s.lines().collect();
    // header line is the first non-empty line
    let header = lines[0];
    assert_eq!(&header[..4], "NAME");
    // NAME column is 20 wide; URL starts at position 21
    assert!(header.len() >= 21, "header too short: {header}");
}

#[test]
fn setup_remove_existing_instance_returns_0_and_prints_removed() {
    let (_dir, store) = make_store();
    sample_instance(&store, "gone");
    let repo = InstanceRepository::new(store.conn());
    let cache = TaskCache::new(store.conn());
    let mut out = Vec::new();
    let mut err = Vec::new();
    let code = setup_remove(&repo, &cache, "gone", &mut out, &mut err);
    assert_eq!(code, 0);
    assert!(
        output_str(&out).contains("removed"),
        "got: {}",
        output_str(&out)
    );
    // verify it's actually gone
    let all = repo.load_all().unwrap();
    assert!(all.is_empty());
}

#[test]
fn setup_remove_nonexistent_returns_exit2_and_error_message() {
    let (_dir, store) = make_store();
    let repo = InstanceRepository::new(store.conn());
    let cache = TaskCache::new(store.conn());
    let mut out = Vec::new();
    let mut err = Vec::new();
    let code = setup_remove(&repo, &cache, "nosuchname", &mut out, &mut err);
    assert_eq!(code, 2);
    assert!(
        output_str(&err).contains("not found"),
        "err: {}",
        output_str(&err)
    );
    assert!(
        output_str(&err).contains("nosuchname"),
        "err: {}",
        output_str(&err)
    );
}

#[test]
fn setup_remove_deletes_task_cache_for_instance() {
    let (_dir, store) = make_store();
    sample_instance(&store, "cached");
    // write a cache entry
    let cache = TaskCache::new(store.conn());
    cache
        .write(
            "cached",
            1,
            1,
            &serde_json::json!({"id": 1}),
            &serde_json::json!([]),
        )
        .unwrap();
    assert!(cache.read("cached", 1, 1).unwrap().is_some());

    let repo = InstanceRepository::new(store.conn());
    let mut out = Vec::new();
    let mut err = Vec::new();
    setup_remove(&repo, &cache, "cached", &mut out, &mut err);
    assert!(cache.read("cached", 1, 1).unwrap().is_none());
}

#[test]
fn setup_language_none_shows_default_en() {
    let (_dir, store) = make_store();
    let settings = SettingsRepository::new(store.conn());
    let mut out = Vec::new();
    let mut err = Vec::new();
    let code = setup_language(&settings, None, &mut out, &mut err);
    assert_eq!(code, 0);
    assert!(
        output_str(&out).contains("Current language: en"),
        "got: {}",
        output_str(&out)
    );
}

#[test]
fn setup_language_none_shows_previously_set_language() {
    let (_dir, store) = make_store();
    let settings = SettingsRepository::new(store.conn());
    settings.set("language", "pt_BR").unwrap();
    let mut out = Vec::new();
    let mut err = Vec::new();
    let code = setup_language(&settings, None, &mut out, &mut err);
    assert_eq!(code, 0);
    assert!(
        output_str(&out).contains("pt_BR"),
        "got: {}",
        output_str(&out)
    );
}

#[test]
fn setup_language_set_supported_persists_and_returns_0() {
    let (_dir, store) = make_store();
    let settings = SettingsRepository::new(store.conn());
    let mut out = Vec::new();
    let mut err = Vec::new();
    let code = setup_language(&settings, Some("pt_BR"), &mut out, &mut err);
    assert_eq!(code, 0);
    assert!(
        output_str(&out).contains("pt_BR"),
        "got: {}",
        output_str(&out)
    );
    // verify persisted
    let stored = settings.get("language", None).unwrap();
    assert_eq!(stored, Some("pt_BR".to_owned()));
}

#[test]
fn setup_language_unsupported_returns_exit2_with_error() {
    let (_dir, store) = make_store();
    let settings = SettingsRepository::new(store.conn());
    let mut out = Vec::new();
    let mut err = Vec::new();
    let code = setup_language(&settings, Some("zz_ZZ"), &mut out, &mut err);
    assert_eq!(code, 2);
    assert!(
        output_str(&err).contains("unsupported language"),
        "err: {}",
        output_str(&err)
    );
    assert!(
        output_str(&err).contains("zz_ZZ"),
        "err: {}",
        output_str(&err)
    );
}

#[test]
fn setup_language_unsupported_shows_supported_list() {
    let (_dir, store) = make_store();
    let settings = SettingsRepository::new(store.conn());
    let mut out = Vec::new();
    let mut err = Vec::new();
    setup_language(&settings, Some("de"), &mut out, &mut err);
    let e = output_str(&err);
    for lang in SUPPORTED {
        assert!(e.contains(lang), "missing {lang} in: {e}");
    }
}

#[test]
fn setup_theme_none_shows_default_angie() {
    let (_dir, store) = make_store();
    let settings = SettingsRepository::new(store.conn());
    let mut out = Vec::new();
    let mut err = Vec::new();
    let code = setup_theme(&settings, None, &mut out, &mut err);
    assert_eq!(code, 0);
    assert!(
        output_str(&out).contains("Current theme: angie"),
        "got: {}",
        output_str(&out)
    );
}

#[test]
fn setup_theme_none_shows_previously_set_theme() {
    let (_dir, store) = make_store();
    let settings = SettingsRepository::new(store.conn());
    settings.set("theme", "nord").unwrap();
    let mut out = Vec::new();
    let mut err = Vec::new();
    let code = setup_theme(&settings, None, &mut out, &mut err);
    assert_eq!(code, 0);
    assert!(
        output_str(&out).contains("nord"),
        "got: {}",
        output_str(&out)
    );
}

#[test]
fn setup_theme_set_valid_persists_and_returns_0() {
    let (_dir, store) = make_store();
    let settings = SettingsRepository::new(store.conn());
    let mut out = Vec::new();
    let mut err = Vec::new();
    let code = setup_theme(&settings, Some("slate"), &mut out, &mut err);
    assert_eq!(code, 0);
    assert!(
        output_str(&out).contains("slate"),
        "got: {}",
        output_str(&out)
    );
    let stored = settings.get("theme", None).unwrap();
    assert_eq!(stored, Some("slate".to_owned()));
}

#[test]
fn setup_theme_set_uppercase_is_lowercased_and_persisted() {
    let (_dir, store) = make_store();
    let settings = SettingsRepository::new(store.conn());
    let mut out = Vec::new();
    let mut err = Vec::new();
    let code = setup_theme(&settings, Some("NORD"), &mut out, &mut err);
    assert_eq!(code, 0);
    let stored = settings.get("theme", None).unwrap();
    assert_eq!(stored, Some("nord".to_owned()));
}

#[test]
fn setup_theme_unsupported_returns_exit2_with_error_and_does_not_persist() {
    let (_dir, store) = make_store();
    let settings = SettingsRepository::new(store.conn());
    let mut out = Vec::new();
    let mut err = Vec::new();
    let code = setup_theme(&settings, Some("neon"), &mut out, &mut err);
    assert_eq!(code, 2);
    assert!(
        output_str(&err).contains("unsupported theme"),
        "err: {}",
        output_str(&err)
    );
    assert!(
        output_str(&err).contains("neon"),
        "err: {}",
        output_str(&err)
    );
    let stored = settings.get("theme", None).unwrap();
    assert_eq!(stored, None, "unsupported theme must not be persisted");
}

#[test]
fn setup_theme_unsupported_shows_supported_list() {
    let (_dir, store) = make_store();
    let settings = SettingsRepository::new(store.conn());
    let mut out = Vec::new();
    let mut err = Vec::new();
    setup_theme(&settings, Some("bogus"), &mut out, &mut err);
    let e = output_str(&err);
    for theme in ["angie", "slate", "nord"] {
        assert!(e.contains(theme), "missing {theme} in: {e}");
    }
}

#[test]
fn setup_theme_uses_theme_settings_key() {
    let (_dir, store) = make_store();
    let settings = SettingsRepository::new(store.conn());
    let mut out = Vec::new();
    let mut err = Vec::new();
    setup_theme(&settings, Some("slate"), &mut out, &mut err);
    assert_eq!(
        settings.get("theme", None).unwrap(),
        Some("slate".to_owned()),
        "setup_theme must persist under the 'theme' settings key"
    );
}

#[tokio::test]
async fn setup_test_named_missing_returns_exit2() {
    let (_dir, store) = make_store();
    let repo = InstanceRepository::new(store.conn());
    let mut out = Vec::new();
    let mut err = Vec::new();
    let code = setup_test(&repo, Some("nosuch"), make_http(), &mut out, &mut err).await;
    assert_eq!(code, 2);
    assert!(
        output_str(&err).contains("not found"),
        "err: {}",
        output_str(&err)
    );
}

#[tokio::test]
async fn setup_test_200_prints_ok_exit0() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v1/projects"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!([])))
        .mount(&server)
        .await;

    let (_dir, store) = make_store();
    // insert a real instance pointing to the mock server
    let inst = Instance {
        name: "testinst".to_owned(),
        base_url: server.uri(),
        email: "x@x.com".to_owned(),
        token: "tok".to_owned(),
        user_id: None,
    };
    InstanceRepository::new(store.conn()).save(&inst).unwrap();

    let repo = InstanceRepository::new(store.conn());
    let mut out = Vec::new();
    let mut err = Vec::new();
    let code = setup_test(&repo, None, make_http(), &mut out, &mut err).await;
    assert_eq!(code, 0);
    let s = output_str(&out);
    assert!(s.contains("testinst"), "missing instance name: {s}");
    assert!(s.contains("OK"), "missing OK: {s}");
    assert!(s.contains("200"), "missing status: {s}");
}

#[tokio::test]
async fn setup_test_non_200_prints_failed_exit1() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v1/projects"))
        .respond_with(ResponseTemplate::new(403).set_body_string("forbidden"))
        .mount(&server)
        .await;

    let (_dir, store) = make_store();
    let inst = Instance {
        name: "badauth".to_owned(),
        base_url: server.uri(),
        email: "x@x.com".to_owned(),
        token: "tok".to_owned(),
        user_id: None,
    };
    InstanceRepository::new(store.conn()).save(&inst).unwrap();

    let repo = InstanceRepository::new(store.conn());
    let mut out = Vec::new();
    let mut err = Vec::new();
    let code = setup_test(&repo, None, make_http(), &mut out, &mut err).await;
    assert_eq!(code, 1);
    let s = output_str(&out);
    assert!(s.contains("FAILED"), "missing FAILED: {s}");
    assert!(s.contains("403"), "missing status: {s}");
}

#[tokio::test]
async fn setup_test_transport_error_prints_failed_exc_exit1() {
    // Point to a port that refuses connections (transport error).
    let (_dir, store) = make_store();
    let inst = Instance {
        name: "unreachable".to_owned(),
        base_url: "http://127.0.0.1:1".to_owned(),
        email: String::new(),
        token: "tok".to_owned(),
        user_id: None,
    };
    InstanceRepository::new(store.conn()).save(&inst).unwrap();

    let repo = InstanceRepository::new(store.conn());
    let mut out = Vec::new();
    let mut err = Vec::new();
    let code = setup_test(&repo, None, make_http(), &mut out, &mut err).await;
    assert_eq!(code, 1);
    let s = output_str(&out);
    assert!(s.contains("FAILED"), "missing FAILED: {s}");
}

#[test]
fn setup_add_missing_name_returns_exit2() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (_dir, store) = make_store();
    let repo = InstanceRepository::new(store.conn());
    let mut out = Vec::new();
    let mut err = Vec::new();
    let code = rt.block_on(setup_add(
        SetupAddFields {
            name: None,
            url: Some("https://x.com".to_owned()),
            email: Some("a@b.com".to_owned()),
        },
        Some("pass".to_owned()),
        &repo,
        make_http(),
        false,
        &mut out,
        &mut err,
    ));
    assert_eq!(code, 2);
    assert!(
        output_str(&err).contains("required"),
        "err: {}",
        output_str(&err)
    );
}

#[test]
fn setup_add_missing_url_returns_exit2() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (_dir, store) = make_store();
    let repo = InstanceRepository::new(store.conn());
    let mut out = Vec::new();
    let mut err = Vec::new();
    let code = rt.block_on(setup_add(
        SetupAddFields {
            name: Some("work".to_owned()),
            url: None,
            email: Some("a@b.com".to_owned()),
        },
        Some("pass".to_owned()),
        &repo,
        make_http(),
        false,
        &mut out,
        &mut err,
    ));
    assert_eq!(code, 2);
    assert!(
        output_str(&err).contains("required"),
        "err: {}",
        output_str(&err)
    );
}

#[test]
fn setup_add_missing_email_returns_exit2() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (_dir, store) = make_store();
    let repo = InstanceRepository::new(store.conn());
    let mut out = Vec::new();
    let mut err = Vec::new();
    let code = rt.block_on(setup_add(
        SetupAddFields {
            name: Some("work".to_owned()),
            url: Some("https://x.com".to_owned()),
            email: None,
        },
        Some("pass".to_owned()),
        &repo,
        make_http(),
        false,
        &mut out,
        &mut err,
    ));
    assert_eq!(code, 2);
    assert!(
        output_str(&err).contains("required"),
        "err: {}",
        output_str(&err)
    );
}

#[test]
fn setup_add_empty_password_returns_exit2() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (_dir, store) = make_store();
    let repo = InstanceRepository::new(store.conn());
    let mut out = Vec::new();
    let mut err = Vec::new();
    let code = rt.block_on(setup_add(
        SetupAddFields {
            name: Some("work".to_owned()),
            url: Some("https://x.com".to_owned()),
            email: Some("a@b.com".to_owned()),
        },
        Some(String::new()),
        &repo,
        make_http(),
        false,
        &mut out,
        &mut err,
    ));
    assert_eq!(code, 2);
    assert!(
        output_str(&err).contains("password is required"),
        "err: {}",
        output_str(&err)
    );
}

#[test]
fn setup_add_none_password_returns_exit2() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (_dir, store) = make_store();
    let repo = InstanceRepository::new(store.conn());
    let mut out = Vec::new();
    let mut err = Vec::new();
    let code = rt.block_on(setup_add(
        SetupAddFields {
            name: Some("work".to_owned()),
            url: Some("https://x.com".to_owned()),
            email: Some("a@b.com".to_owned()),
        },
        None,
        &repo,
        make_http(),
        false,
        &mut out,
        &mut err,
    ));
    assert_eq!(code, 2);
    assert!(
        output_str(&err).contains("password is required"),
        "err: {}",
        output_str(&err)
    );
}

#[tokio::test]
async fn setup_add_happy_path_saves_instance_and_prints_saved() {
    let server = MockServer::start().await;

    // Token exchange endpoint
    Mock::given(method("POST"))
        .and(path("/api/v1/issue-token"))
        .and(body_json(serde_json::json!({
            "username": "user@example.com",
            "password": "secret123",
            "client_name": "active-collab-skill",
            "client_vendor": "klock"
        })))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "is_ok": true,
            "token": "test-tok-abc"
        })))
        .mount(&server)
        .await;

    // Resolve user_id endpoint
    Mock::given(method("GET"))
        .and(path("/api/v1/users"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!([
            { "id": 99, "email": "user@example.com" }
        ])))
        .mount(&server)
        .await;

    let (_dir, store) = make_store();
    let repo = InstanceRepository::new(store.conn());
    let mut out = Vec::new();
    let mut err = Vec::new();
    let code = setup_add(
        SetupAddFields {
            name: Some("mywork".to_owned()),
            url: Some(format!("{}/", server.uri())), // trailing slash — should be trimmed
            email: Some("user@example.com".to_owned()),
        },
        Some("secret123".to_owned()),
        &repo,
        make_http(),
        false,
        &mut out,
        &mut err,
    )
    .await;

    assert_eq!(code, 0, "err: {}", output_str(&err));
    let s = output_str(&out);
    assert!(s.contains("saved"), "missing 'saved': {s}");
    assert!(s.contains("mywork"), "missing name: {s}");

    // verify persisted instance
    let all = repo.load_all().unwrap();
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].name, "mywork");
    assert_eq!(all[0].email, "user@example.com");
    assert_eq!(all[0].token, "test-tok-abc");
    assert_eq!(all[0].user_id, Some(99));
    // trailing slash trimmed
    assert!(
        !all[0].base_url.ends_with('/'),
        "trailing slash not trimmed: {}",
        all[0].base_url
    );
}

#[tokio::test]
async fn setup_add_with_check_connectivity_prints_connectivity_line() {
    let server = MockServer::start().await;

    Mock::given(method("POST"))
        .and(path("/api/v1/issue-token"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "is_ok": true,
            "token": "tok-xyz"
        })))
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/api/v1/users"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!([])))
        .mount(&server)
        .await;

    // Connectivity check hits /api/v1/projects
    Mock::given(method("GET"))
        .and(path("/api/v1/projects"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!([])))
        .mount(&server)
        .await;

    let (_dir, store) = make_store();
    let repo = InstanceRepository::new(store.conn());
    let mut out = Vec::new();
    let mut err = Vec::new();
    let code = setup_add(
        SetupAddFields {
            name: Some("conn-inst".to_owned()),
            url: Some(server.uri()),
            email: Some("u@u.com".to_owned()),
        },
        Some("pw".to_owned()),
        &repo,
        make_http(),
        true, // check_connectivity
        &mut out,
        &mut err,
    )
    .await;

    assert_eq!(code, 0, "err: {}", output_str(&err));
    let s = output_str(&out);
    assert!(
        s.contains("Connectivity:"),
        "missing connectivity line: {s}"
    );
}

#[tokio::test]
async fn setup_add_token_failure_returns_exit1_with_detail() {
    let server = MockServer::start().await;

    Mock::given(method("POST"))
        .and(path("/api/v1/issue-token"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "is_ok": false,
            "message": "Invalid credentials"
        })))
        .mount(&server)
        .await;

    let (_dir, store) = make_store();
    let repo = InstanceRepository::new(store.conn());
    let mut out = Vec::new();
    let mut err = Vec::new();
    let code = setup_add(
        SetupAddFields {
            name: Some("fail-inst".to_owned()),
            url: Some(server.uri()),
            email: Some("u@u.com".to_owned()),
        },
        Some("wrongpass".to_owned()),
        &repo,
        make_http(),
        false,
        &mut out,
        &mut err,
    )
    .await;

    assert_eq!(code, 1);
    let e = output_str(&err);
    assert!(e.contains("Invalid credentials"), "err: {e}");
}

#[tokio::test]
async fn setup_add_token_failure_no_message_shows_generic_detail() {
    let server = MockServer::start().await;

    Mock::given(method("POST"))
        .and(path("/api/v1/issue-token"))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(serde_json::json!({ "is_ok": false })),
        )
        .mount(&server)
        .await;

    let (_dir, store) = make_store();
    let repo = InstanceRepository::new(store.conn());
    let mut out = Vec::new();
    let mut err = Vec::new();
    let code = setup_add(
        SetupAddFields {
            name: Some("fail2".to_owned()),
            url: Some(server.uri()),
            email: Some("u@u.com".to_owned()),
        },
        Some("pw".to_owned()),
        &repo,
        make_http(),
        false,
        &mut out,
        &mut err,
    )
    .await;

    assert_eq!(code, 1);
    let e = output_str(&err);
    assert!(e.contains("token exchange failed"), "err: {e}");
}

#[test]
fn pick_instance_empty_list_returns_exit2() {
    let mut err = Vec::new();
    let result = pick_instance(&[], None, &mut err);
    assert_eq!(result, Err(2));
    assert!(
        output_str(&err).contains("no instances configured"),
        "err: {}",
        output_str(&err)
    );
}

#[test]
fn pick_instance_single_no_name_returns_it() {
    let instances = vec![Instance {
        name: "solo".to_owned(),
        base_url: "https://x.com".to_owned(),
        email: "a@b.com".to_owned(),
        token: "tok".to_owned(),
        user_id: None,
    }];
    let mut err = Vec::new();
    let result = pick_instance(&instances, None, &mut err);
    assert_eq!(result, Ok(0));
}

#[test]
fn pick_instance_multiple_no_name_returns_exit2() {
    let instances = vec![
        Instance {
            name: "a".to_owned(),
            base_url: "https://a.com".to_owned(),
            email: "a@a.com".to_owned(),
            token: "tok".to_owned(),
            user_id: None,
        },
        Instance {
            name: "b".to_owned(),
            base_url: "https://b.com".to_owned(),
            email: "b@b.com".to_owned(),
            token: "tok".to_owned(),
            user_id: None,
        },
    ];
    let mut err = Vec::new();
    let result = pick_instance(&instances, None, &mut err);
    assert_eq!(result, Err(2));
    let e = output_str(&err);
    assert!(e.contains("multiple instances"), "err: {e}");
    assert!(e.contains("--instance NAME"), "err: {e}");
}

#[test]
fn pick_instance_named_found_returns_index() {
    let instances = vec![
        Instance {
            name: "alpha".to_owned(),
            base_url: "https://a.com".to_owned(),
            email: "a@a.com".to_owned(),
            token: "tok".to_owned(),
            user_id: None,
        },
        Instance {
            name: "beta".to_owned(),
            base_url: "https://b.com".to_owned(),
            email: "b@b.com".to_owned(),
            token: "tok".to_owned(),
            user_id: None,
        },
    ];
    let mut err = Vec::new();
    let result = pick_instance(&instances, Some("beta"), &mut err);
    assert_eq!(result, Ok(1));
}

#[test]
fn pick_instance_named_not_found_returns_exit2_with_known() {
    let instances = vec![Instance {
        name: "alpha".to_owned(),
        base_url: "https://a.com".to_owned(),
        email: "a@a.com".to_owned(),
        token: "tok".to_owned(),
        user_id: None,
    }];
    let mut err = Vec::new();
    let result = pick_instance(&instances, Some("missing"), &mut err);
    assert_eq!(result, Err(2));
    let e = output_str(&err);
    assert!(e.contains("not found"), "err: {e}");
    assert!(e.contains("alpha"), "known list missing: {e}");
}

#[test]
fn parse_task_ref_url_form() {
    let mut err = Vec::new();
    let result = parse_task_ref("https://example.com/projects/665/tasks/75159", &mut err);
    assert_eq!(result, Ok((665, 75159)));
    assert!(output_str(&err).is_empty());
}

#[test]
fn parse_task_ref_pt_form() {
    let mut err = Vec::new();
    let result = parse_task_ref("665/75159", &mut err);
    assert_eq!(result, Ok((665, 75159)));
}

#[test]
fn parse_task_ref_bad_input_returns_exit2_with_message() {
    let mut err = Vec::new();
    let result = parse_task_ref("not-a-ref", &mut err);
    assert_eq!(result, Err(2));
    let e = output_str(&err);
    assert!(e.contains("cannot parse task ref"), "err: {e}");
    assert!(e.contains("not-a-ref"), "err: {e}");
    assert!(e.contains("665/75159"), "err: {e}");
}

#[test]
fn parse_task_ref_text_slash_text_returns_exit2() {
    let mut err = Vec::new();
    let result = parse_task_ref("abc/def", &mut err);
    assert_eq!(result, Err(2));
}

#[test]
fn parse_task_ref_overflowing_digit_run_returns_exit2_without_panic() {
    let mut err = Vec::new();
    let overflowing_id = "9".repeat(30);
    let ref_ = format!("https://example.com/projects/{overflowing_id}/tasks/{overflowing_id}");
    let result = parse_task_ref(&ref_, &mut err);
    assert_eq!(result, Err(2));
    let e = output_str(&err);
    assert!(e.contains("cannot parse task ref"), "err: {e}");
}

#[test]
fn parse_task_ref_url_embedded_in_longer_text() {
    let mut err = Vec::new();
    let result = parse_task_ref(
        "see https://app.example.com/projects/10/tasks/20 for details",
        &mut err,
    );
    assert_eq!(result, Ok((10, 20)));
}

#[test]
fn parse_branch_ref_feature_matches() {
    assert_eq!(parse_branch_ref("feature/665-75159"), Some((665, 75159)));
}

#[test]
fn parse_branch_ref_hotfix_matches() {
    assert_eq!(parse_branch_ref("hotfix/1-2"), Some((1, 2)));
}

#[test]
fn parse_branch_ref_fix_matches() {
    assert_eq!(parse_branch_ref("fix/99-1000"), Some((99, 1000)));
}

#[test]
fn parse_branch_ref_wrong_prefix_returns_none() {
    assert_eq!(parse_branch_ref("chore/665-75159"), None);
    assert_eq!(parse_branch_ref("main"), None);
}

#[test]
fn parse_branch_ref_non_digit_ids_returns_none() {
    assert_eq!(parse_branch_ref("feature/abc-def"), None);
}

#[tokio::test]
async fn load_task_cache_hit_returns_data_without_network() {
    let (_dir, store) = make_store();
    let cache = TaskCache::new(store.conn());

    let task = serde_json::json!({ "id": 1, "name": "Cached task" });
    let comments = serde_json::json!([{ "body_plain_text": "A comment" }]);
    cache.write("inst", 10, 99, &task, &comments).unwrap();

    // Client points to a non-existent server — if network is hit, it will error
    let inst = Instance {
        name: "inst".to_owned(),
        base_url: "http://127.0.0.1:1".to_owned(),
        email: "x@x.com".to_owned(),
        token: "tok".to_owned(),
        user_id: None,
    };
    let client = ActiveCollabClient::new(inst.clone(), make_http());
    let flags_refresh = false;

    let result = load_task(
        &cache,
        &client,
        "inst",
        10,
        99,
        flags_refresh,
        false,
        &mut Vec::new(),
    )
    .await;
    assert!(result.is_some(), "expected cache hit");
    let (returned_task, returned_comments) = result.unwrap();
    assert_eq!(returned_task["name"], "Cached task");
    assert_eq!(returned_comments.len(), 1);
    // comments must NOT appear inside task anymore
    assert!(returned_task.get("comments").is_none());
}

#[tokio::test]
async fn load_task_cache_miss_fetches_and_writes_cache() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v1/projects/10/tasks/99"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "single": { "id": 99, "name": "Fetched task" },
            "tracked_time": 3.5,
            "comments": [{ "body_plain_text": "hi" }]
        })))
        .expect(1)
        .mount(&server)
        .await;

    let (_dir, store) = make_store();
    let cache = TaskCache::new(store.conn());
    let inst = Instance {
        name: "inst".to_owned(),
        base_url: server.uri(),
        email: "x@x.com".to_owned(),
        token: "tok".to_owned(),
        user_id: None,
    };
    let client = ActiveCollabClient::new(inst.clone(), make_http());

    let result = load_task(
        &cache,
        &client,
        "inst",
        10,
        99,
        false,
        false,
        &mut Vec::new(),
    )
    .await;
    server.verify().await;
    assert!(result.is_some());
    let (task, comments) = result.unwrap();
    assert_eq!(task["name"], "Fetched task");
    assert_eq!(task["tracked_time"], 3.5);
    assert_eq!(comments.len(), 1);

    // verify written to cache
    let cached = cache.read("inst", 10, 99).unwrap();
    assert!(cached.is_some(), "should be in cache after fetch");
}

#[tokio::test]
async fn load_task_non_200_returns_none() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v1/projects/10/tasks/99"))
        .respond_with(ResponseTemplate::new(404).set_body_string("not found"))
        .expect(1)
        .mount(&server)
        .await;

    let (_dir, store) = make_store();
    let cache = TaskCache::new(store.conn());
    let inst = Instance {
        name: "inst".to_owned(),
        base_url: server.uri(),
        email: "x@x.com".to_owned(),
        token: "tok".to_owned(),
        user_id: None,
    };
    let client = ActiveCollabClient::new(inst, make_http());

    let result = load_task(
        &cache,
        &client,
        "inst",
        10,
        99,
        false,
        false,
        &mut Vec::new(),
    )
    .await;
    assert!(result.is_none());
}

#[tokio::test]
async fn load_task_refresh_bypasses_cache() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v1/projects/10/tasks/99"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "single": { "id": 99, "name": "Fresh task" },
            "tracked_time": null,
            "comments": []
        })))
        .expect(1)
        .mount(&server)
        .await;

    let (_dir, store) = make_store();
    let cache = TaskCache::new(store.conn());
    // Put stale data in cache
    cache
        .write(
            "inst",
            10,
            99,
            &serde_json::json!({ "id": 99, "name": "Stale" }),
            &serde_json::json!([]),
        )
        .unwrap();

    let inst = Instance {
        name: "inst".to_owned(),
        base_url: server.uri(),
        email: "x@x.com".to_owned(),
        token: "tok".to_owned(),
        user_id: None,
    };
    let client = ActiveCollabClient::new(inst, make_http());

    let result = load_task(
        &cache,
        &client,
        "inst",
        10,
        99,
        true,
        false,
        &mut Vec::new(),
    )
    .await;
    server.verify().await;
    let (task, _) = result.unwrap();
    assert_eq!(task["name"], "Fresh task");
}

#[tokio::test]
async fn load_task_no_comments_flag_returns_empty_comments() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v1/projects/10/tasks/99"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "single": { "id": 99, "name": "Task" },
            "tracked_time": null,
            "comments": [{ "body_plain_text": "should be skipped" }]
        })))
        .expect(1)
        .mount(&server)
        .await;

    let (_dir, store) = make_store();
    let cache = TaskCache::new(store.conn());
    let inst = Instance {
        name: "inst".to_owned(),
        base_url: server.uri(),
        email: "x@x.com".to_owned(),
        token: "tok".to_owned(),
        user_id: None,
    };
    let client = ActiveCollabClient::new(inst, make_http());

    let result = load_task(
        &cache,
        &client,
        "inst",
        10,
        99,
        false,
        true,
        &mut Vec::new(),
    )
    .await;
    let (_, comments) = result.unwrap();
    assert!(comments.is_empty(), "no_comments should suppress comments");
}

fn make_inst(base_url: &str) -> Instance {
    Instance {
        name: "testinst".to_owned(),
        base_url: base_url.to_owned(),
        email: "x@x.com".to_owned(),
        token: "tok".to_owned(),
        user_id: Some(1),
    }
}

fn default_flags() -> DisplayFlags {
    DisplayFlags {
        json: false,
        short: false,
        refresh: false,
        no_comments: false,
        download_attachments: false,
        attachments_dir: None,
        no_dependencies: false,
    }
}

#[tokio::test]
async fn do_get_task_json_mode_prints_minified_curated_contract_and_returns_0() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v1/projects/5/tasks/10"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "single": {
                "id": 10,
                "project_id": 5,
                "project_name": "My Project",
                "name": "Test task",
                "is_completed": false,
                "assignee_id": serde_json::Value::Null,
                "estimate": 0,
                "tracked_time": 0,
                "body": ""
            },
            "comments": [],
            "tracked_time": 0
        })))
        .mount(&server)
        .await;

    let (_dir, store) = make_store();
    let cache = TaskCache::new(store.conn());
    let inst = make_inst(&server.uri());
    let client = ActiveCollabClient::new(inst.clone(), make_http());
    let mut out = Vec::new();
    let mut err = Vec::new();
    let flags = DisplayFlags {
        json: true,
        ..default_flags()
    };

    let code = do_get_task(&inst, &cache, &client, 5, 10, &flags, &mut out, &mut err).await;
    assert_eq!(code, 0, "exit code must be 0");
    let s = output_str(&out);
    let trimmed = s.trim_end_matches('\n');
    assert!(
        !trimmed.contains('\n'),
        "output must be a single minified line (no embedded newlines): {s:?}"
    );
    assert!(
        !trimmed.contains("  "),
        "output must not have 2-space indent (must be minified): {s:?}"
    );
    let obj: serde_json::Value = serde_json::from_str(trimmed).expect("output must be valid JSON");
    assert_eq!(obj["ref"], "5/10", "ref must be project_id/task_id");
    assert_eq!(obj["status"], "open", "status must be literal 'open'");
    assert_eq!(obj["name"], "Test task", "name must match");
    assert!(
        obj.get("assignee").is_some(),
        "assignee key must be present"
    );
    assert!(
        obj.get("project_id").is_some(),
        "project_id key must be present"
    );
}

#[tokio::test]
async fn do_get_task_json_mode_http_error_returns_1() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v1/projects/5/tasks/10"))
        .respond_with(ResponseTemplate::new(404).set_body_string("not found"))
        .mount(&server)
        .await;

    let (_dir, store) = make_store();
    let cache = TaskCache::new(store.conn());
    let inst = make_inst(&server.uri());
    let client = ActiveCollabClient::new(inst.clone(), make_http());
    let mut out = Vec::new();
    let mut err = Vec::new();
    let flags = DisplayFlags {
        json: true,
        ..default_flags()
    };

    let code = do_get_task(&inst, &cache, &client, 5, 10, &flags, &mut out, &mut err).await;
    assert_eq!(code, 1, "HTTP 404 on task fetch must return exit code 1");
}

#[tokio::test]
async fn do_get_task_short_mode_prints_pid_tid_tab_name_and_returns_0() {
    let server = MockServer::start().await;
    // For short mode: load_task is called (not json path)
    Mock::given(method("GET"))
        .and(path("/api/v1/projects/5/tasks/10"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "single": { "id": 10, "name": "My Task" },
            "tracked_time": null,
            "comments": []
        })))
        .expect(1)
        .mount(&server)
        .await;

    let (_dir, store) = make_store();
    let cache = TaskCache::new(store.conn());
    let inst = make_inst(&server.uri());
    let client = ActiveCollabClient::new(inst.clone(), make_http());
    let mut out = Vec::new();
    let mut err = Vec::new();
    let flags = DisplayFlags {
        short: true,
        ..default_flags()
    };

    let code = do_get_task(&inst, &cache, &client, 5, 10, &flags, &mut out, &mut err).await;
    assert_eq!(code, 0);
    let s = output_str(&out);
    assert!(s.contains("5/10\t"), "got: {s}");
    assert!(s.contains("My Task"), "got: {s}");
}

#[tokio::test]
async fn do_get_task_normal_mode_renders_task_and_returns_0() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v1/projects/5/tasks/10"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "single": { "id": 10, "task_number": 3, "name": "Full Task", "is_completed": false },
            "tracked_time": null,
            "comments": []
        })))
        .expect(1)
        .mount(&server)
        .await;

    // Users endpoint for user_map
    Mock::given(method("GET"))
        .and(path("/api/v1/users"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!([])))
        .mount(&server)
        .await;

    let (_dir, store) = make_store();
    let cache = TaskCache::new(store.conn());
    let inst = make_inst(&server.uri());
    let client = ActiveCollabClient::new(inst.clone(), make_http());
    let mut out = Vec::new();
    let mut err = Vec::new();

    let code = do_get_task(
        &inst,
        &cache,
        &client,
        5,
        10,
        &default_flags(),
        &mut out,
        &mut err,
    )
    .await;
    assert_eq!(code, 0);
    let s = output_str(&out);
    assert!(s.contains("Task:"), "got: {s}");
    assert!(s.contains("Full Task"), "got: {s}");
    assert!(s.contains("Open"), "got: {s}");
}

#[tokio::test]
async fn do_get_task_load_failure_returns_1() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v1/projects/5/tasks/10"))
        .respond_with(ResponseTemplate::new(500).set_body_string("error"))
        .expect(1)
        .mount(&server)
        .await;

    let (_dir, store) = make_store();
    let cache = TaskCache::new(store.conn());
    let inst = make_inst(&server.uri());
    let client = ActiveCollabClient::new(inst.clone(), make_http());
    let mut out = Vec::new();
    let mut err = Vec::new();

    let code = do_get_task(
        &inst,
        &cache,
        &client,
        5,
        10,
        &default_flags(),
        &mut out,
        &mut err,
    )
    .await;
    assert_eq!(code, 1);
}

fn task_with_attachment(tid: i64, name: &str, attachment_url: &str) -> serde_json::Value {
    serde_json::json!({
        "id": tid,
        "name": name,
        "is_completed": false,
        "assignee_id": serde_json::Value::Null,
        "estimate": 0,
        "tracked_time": 0,
        "body": "",
        "attachments": [{"name": "note.txt", "url": attachment_url}],
    })
}

#[tokio::test]
async fn do_get_task_json_mode_includes_downloaded_attachments_when_flag_set() {
    let server = MockServer::start().await;
    let attachment_url = format!("{}/note.txt", server.uri());
    Mock::given(method("GET"))
        .and(path("/api/v1/projects/5/tasks/10"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "single": task_with_attachment(10, "Attachment task", &attachment_url),
            "tracked_time": 0,
            "comments": []
        })))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/note.txt"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(b"hello".to_vec()))
        .mount(&server)
        .await;

    let (_dir, store) = make_store();
    let cache = TaskCache::new(store.conn());
    let inst = make_inst(&server.uri());
    let client = ActiveCollabClient::new(inst.clone(), make_http());
    let mut out = Vec::new();
    let mut err = Vec::new();
    let dest = TempDir::new().unwrap();
    let flags = DisplayFlags {
        json: true,
        download_attachments: true,
        attachments_dir: Some(dest.path().to_string_lossy().to_string()),
        ..default_flags()
    };

    let code = do_get_task(&inst, &cache, &client, 5, 10, &flags, &mut out, &mut err).await;
    assert_eq!(code, 0);
    let obj: serde_json::Value = serde_json::from_str(output_str(&out).trim_end()).unwrap();
    let downloaded = obj["downloaded_attachments"]
        .as_array()
        .expect("downloaded_attachments must be an array when the flag is set");
    assert_eq!(downloaded.len(), 1);
    assert_eq!(downloaded[0]["name"], "note.txt");
    assert_eq!(downloaded[0]["url"], attachment_url);
    assert!(
        downloaded[0]["path"].as_str().is_some(),
        "successful download must carry a path: {downloaded:?}"
    );
    assert!(downloaded[0]["error"].is_null());
}

async fn get_task_json_with_comment_attachment(
    comment_status: u16,
) -> (serde_json::Value, TempDir, String) {
    let server = MockServer::start().await;
    let task_url = format!("{}/task-note.txt", server.uri());
    let comment_url = format!("{}/comment-note.txt", server.uri());
    Mock::given(method("GET"))
        .and(path("/api/v1/projects/5/tasks/10"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "single": task_with_attachment(10, "Attachment task", &task_url),
            "tracked_time": 0,
            "comments": [{
                "id": 1,
                "body": "see file",
                "created_by_id": 1,
                "created_on": 1700000000,
                "attachments": [{
                    "name": "comment-note.txt",
                    "download_url": comment_url,
                    "mime_type": "text/plain",
                    "size": 7
                }]
            }]
        })))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/task-note.txt"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(b"task-bytes".to_vec()))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/comment-note.txt"))
        .respond_with(
            ResponseTemplate::new(comment_status).set_body_bytes(b"comment-bytes".to_vec()),
        )
        .mount(&server)
        .await;

    let (_dir, store) = make_store();
    let cache = TaskCache::new(store.conn());
    let inst = make_inst(&server.uri());
    let client = ActiveCollabClient::new(inst.clone(), make_http());
    let mut out = Vec::new();
    let mut err = Vec::new();
    let dest = TempDir::new().unwrap();
    let flags = DisplayFlags {
        json: true,
        download_attachments: true,
        attachments_dir: Some(dest.path().to_string_lossy().to_string()),
        ..default_flags()
    };

    let code = do_get_task(&inst, &cache, &client, 5, 10, &flags, &mut out, &mut err).await;
    assert_eq!(code, 0);
    let obj: serde_json::Value = serde_json::from_str(output_str(&out).trim_end()).unwrap();
    (obj, dest, comment_url)
}

#[tokio::test]
async fn comment_attachments_are_downloaded_next_to_task_attachments() {
    let (obj, dest, comment_url) = get_task_json_with_comment_attachment(200).await;
    let downloaded = obj["downloaded_attachments"].as_array().unwrap();
    assert_eq!(downloaded.len(), 2, "{downloaded:?}");
    assert_eq!(downloaded[0]["name"], "note.txt");
    assert_eq!(downloaded[1]["url"], comment_url);
    let expected = [b"task-bytes".to_vec(), b"comment-bytes".to_vec()];
    for (entry, bytes) in downloaded.iter().zip(expected) {
        let file = std::path::PathBuf::from(entry["path"].as_str().unwrap());
        assert!(file.starts_with(dest.path()), "{file:?}");
        assert_eq!(std::fs::read(&file).unwrap(), bytes);
    }
}

#[tokio::test]
async fn comment_attachments_download_failure_keeps_task_attachment() {
    let (obj, dest, _) = get_task_json_with_comment_attachment(404).await;
    let downloaded = obj["downloaded_attachments"].as_array().unwrap();
    assert_eq!(downloaded.len(), 2, "{downloaded:?}");
    let task_file = std::path::PathBuf::from(downloaded[0]["path"].as_str().unwrap());
    assert!(task_file.starts_with(dest.path()));
    assert_eq!(std::fs::read(&task_file).unwrap(), b"task-bytes");
    assert!(downloaded[1]["path"].is_null(), "{downloaded:?}");
    assert!(downloaded[1]["error"].as_str().is_some(), "{downloaded:?}");
}

struct CommentedTaskServer {
    server: MockServer,
    comment_url: String,
}

async fn commented_task_server(
    comments: serde_json::Value,
    task_requests: u64,
) -> CommentedTaskServer {
    let server = MockServer::start().await;
    let task_url = format!("{}/task-note.txt", server.uri());
    let comment_url = format!("{}/comment-note.txt", server.uri());
    let comments = if comments.is_null() {
        serde_json::json!([{
            "id": 1,
            "body": "see the attached file",
            "created_by_id": 1,
            "created_on": 1700000000,
            "attachments": [{
                "name": "comment-note.txt",
                "download_url": comment_url,
                "mime_type": "text/plain",
                "size": 7
            }]
        }])
    } else {
        comments
    };
    Mock::given(method("GET"))
        .and(path("/api/v1/projects/5/tasks/10"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "single": task_with_attachment(10, "Attachment task", &task_url),
            "tracked_time": 0,
            "comments": comments
        })))
        .expect(task_requests)
        .mount(&server)
        .await;
    for (route, bytes) in [
        ("/task-note.txt", "task-bytes"),
        ("/comment-note.txt", "comment-bytes"),
    ] {
        Mock::given(method("GET"))
            .and(path(route))
            .respond_with(ResponseTemplate::new(200).set_body_bytes(bytes.as_bytes().to_vec()))
            .mount(&server)
            .await;
    }
    CommentedTaskServer {
        server,
        comment_url,
    }
}

async fn read_task(
    server: &MockServer,
    cache: &TaskCache<'_>,
    flags: &DisplayFlags,
) -> (String, String) {
    let inst = make_inst(&server.uri());
    let client = ActiveCollabClient::new(inst.clone(), make_http());
    let mut out = Vec::new();
    let mut err = Vec::new();
    let code = do_get_task(&inst, cache, &client, 5, 10, flags, &mut out, &mut err).await;
    assert_eq!(code, 0, "{}", output_str(&err));
    (output_str(&out).to_owned(), output_str(&err).to_owned())
}

fn download_flags(dest: &TempDir, no_comments: bool) -> DisplayFlags {
    DisplayFlags {
        no_comments,
        download_attachments: true,
        attachments_dir: Some(dest.path().to_string_lossy().to_string()),
        ..default_flags()
    }
}

#[tokio::test]
async fn full_read_after_no_comments_read_prints_the_comment_from_the_cache() {
    let fixture = commented_task_server(serde_json::Value::Null, 1).await;
    let (_dir, store) = make_store();
    let cache = TaskCache::new(store.conn());
    let no_comments = DisplayFlags {
        no_comments: true,
        ..default_flags()
    };

    let (first, _) = read_task(&fixture.server, &cache, &no_comments).await;
    let (second, _) = read_task(&fixture.server, &cache, &default_flags()).await;

    assert!(!first.contains("see the attached file"), "{first}");
    assert!(second.contains("see the attached file"), "{second}");
    fixture.server.verify().await;
}

#[tokio::test]
async fn download_after_no_comments_read_fetches_the_comment_attachment_from_the_cache() {
    let fixture = commented_task_server(serde_json::Value::Null, 1).await;
    let (_dir, store) = make_store();
    let cache = TaskCache::new(store.conn());
    let no_comments = DisplayFlags {
        no_comments: true,
        ..default_flags()
    };
    read_task(&fixture.server, &cache, &no_comments).await;

    let dest = TempDir::new().unwrap();
    let (second, _) = read_task(&fixture.server, &cache, &download_flags(&dest, false)).await;

    assert!(
        second.contains("Downloaded 2 of 2 attachment(s)"),
        "{second}"
    );
    assert_eq!(
        std::fs::read(dest.path().join("comment-note.txt")).unwrap(),
        b"comment-bytes",
        "{}",
        fixture.comment_url
    );
    fixture.server.verify().await;
}

#[tokio::test]
async fn full_read_after_no_comments_read_of_a_task_without_comments_prints_none() {
    let fixture = commented_task_server(serde_json::json!([]), 1).await;
    let (_dir, store) = make_store();
    let cache = TaskCache::new(store.conn());
    let no_comments = DisplayFlags {
        no_comments: true,
        ..default_flags()
    };
    read_task(&fixture.server, &cache, &no_comments).await;

    let (second, err) = read_task(&fixture.server, &cache, &default_flags()).await;

    assert!(second.contains("Attachment task"), "{second}");
    assert!(!second.contains("see the attached file"), "{second}");
    assert!(err.is_empty(), "{err}");
    fixture.server.verify().await;
}

#[tokio::test]
async fn a_comments_value_that_is_not_a_list_reads_as_no_comments_and_is_cached() {
    let fixture = commented_task_server(serde_json::json!("unexpected"), 1).await;
    let (_dir, store) = make_store();
    let cache = TaskCache::new(store.conn());

    let (first, first_err) = read_task(&fixture.server, &cache, &default_flags()).await;
    let (second, _) = read_task(&fixture.server, &cache, &default_flags()).await;

    assert!(first.contains("Attachment task"), "{first}");
    assert!(!first.contains("unexpected"), "{first}");
    assert!(first_err.is_empty(), "{first_err}");
    assert_eq!(first, second);
    fixture.server.verify().await;
}

#[tokio::test]
async fn no_comments_download_skips_comment_attachments_on_a_miss_and_on_a_hit() {
    let fixture = commented_task_server(serde_json::Value::Null, 1).await;
    let (_dir, store) = make_store();
    let cache = TaskCache::new(store.conn());

    let miss_dest = TempDir::new().unwrap();
    let (miss, _) = read_task(&fixture.server, &cache, &download_flags(&miss_dest, true)).await;
    let hit_dest = TempDir::new().unwrap();
    let (hit, _) = read_task(&fixture.server, &cache, &download_flags(&hit_dest, true)).await;

    for (output, dest) in [(&miss, &miss_dest), (&hit, &hit_dest)] {
        assert!(
            output.contains("Downloaded 1 of 1 attachment(s)"),
            "{output}"
        );
        assert!(dest.path().join("note.txt").exists());
        assert!(!dest.path().join("comment-note.txt").exists());
    }
    fixture.server.verify().await;
}

#[tokio::test]
async fn no_comments_read_after_a_full_read_prints_no_comment_text() {
    let fixture = commented_task_server(serde_json::Value::Null, 1).await;
    let (_dir, store) = make_store();
    let cache = TaskCache::new(store.conn());
    let full = read_task(&fixture.server, &cache, &default_flags()).await.0;
    assert!(full.contains("see the attached file"), "{full}");

    let plain = DisplayFlags {
        no_comments: true,
        ..default_flags()
    };
    let (plain_out, _) = read_task(&fixture.server, &cache, &plain).await;
    let json = DisplayFlags {
        json: true,
        no_comments: true,
        ..default_flags()
    };
    let (json_out, _) = read_task(&fixture.server, &cache, &json).await;

    assert!(!plain_out.contains("see the attached file"), "{plain_out}");
    assert!(!json_out.contains("see the attached file"), "{json_out}");
    let obj: serde_json::Value = serde_json::from_str(json_out.trim_end()).unwrap();
    assert_eq!(obj["comments"], serde_json::json!([]));
    fixture.server.verify().await;
}

#[tokio::test]
async fn cache_entry_in_the_old_shape_is_fetched_once_then_served_from_the_cache() {
    let fixture = commented_task_server(serde_json::Value::Null, 1).await;
    let (_dir, store) = make_store();
    store
        .conn()
        .execute(
            "INSERT INTO ticket_cache (instance, project_id, task_id, fields_json, fetched_at) \
             VALUES ('testinst', 5, 10, ?1, '2026-01-01T00:00:00Z')",
            rusqlite::params![r#"{"id":10,"name":"Stale","comments":[]}"#],
        )
        .unwrap();
    let cache = TaskCache::new(store.conn());

    let (first, _) = read_task(&fixture.server, &cache, &default_flags()).await;
    let (second, _) = read_task(&fixture.server, &cache, &default_flags()).await;

    assert!(first.contains("see the attached file"), "{first}");
    assert!(first.contains("Attachment task"), "{first}");
    assert!(second.contains("see the attached file"), "{second}");
    fixture.server.verify().await;
}

#[tokio::test]
async fn do_get_task_json_mode_omits_downloaded_attachments_when_flag_absent() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v1/projects/5/tasks/10"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "single": { "id": 10, "name": "No download", "is_completed": false, "estimate": 0, "tracked_time": 0, "body": "" },
            "tracked_time": 0,
            "comments": []
        })))
        .mount(&server)
        .await;

    let (_dir, store) = make_store();
    let cache = TaskCache::new(store.conn());
    let inst = make_inst(&server.uri());
    let client = ActiveCollabClient::new(inst.clone(), make_http());
    let mut out = Vec::new();
    let mut err = Vec::new();
    let flags = DisplayFlags {
        json: true,
        ..default_flags()
    };

    let code = do_get_task(&inst, &cache, &client, 5, 10, &flags, &mut out, &mut err).await;
    assert_eq!(code, 0);
    let obj: serde_json::Value = serde_json::from_str(output_str(&out).trim_end()).unwrap();
    assert!(
        obj.get("downloaded_attachments").is_none(),
        "downloaded_attachments must be absent when --download-attachments was not passed: {obj}"
    );
}

#[tokio::test]
async fn do_get_task_normal_mode_prints_download_summary_line() {
    let server = MockServer::start().await;
    let attachment_url = format!("{}/note.txt", server.uri());
    Mock::given(method("GET"))
        .and(path("/api/v1/projects/5/tasks/10"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "single": task_with_attachment(10, "Attachment task", &attachment_url),
            "tracked_time": 0,
            "comments": []
        })))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/note.txt"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(b"hello".to_vec()))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/api/v1/users"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!([])))
        .mount(&server)
        .await;

    let (_dir, store) = make_store();
    let cache = TaskCache::new(store.conn());
    let inst = make_inst(&server.uri());
    let client = ActiveCollabClient::new(inst.clone(), make_http());
    let mut out = Vec::new();
    let mut err = Vec::new();
    let dest = TempDir::new().unwrap();
    let dest_path = dest.path().to_string_lossy().to_string();
    let flags = DisplayFlags {
        download_attachments: true,
        attachments_dir: Some(dest_path.clone()),
        ..default_flags()
    };

    let code = do_get_task(&inst, &cache, &client, 5, 10, &flags, &mut out, &mut err).await;
    assert_eq!(code, 0);
    let s = output_str(&out);
    assert!(
        s.contains("Downloaded 1 of 1 attachment(s)"),
        "missing summary counts: {s}"
    );
    assert!(s.contains(&dest_path), "missing destination dir: {s}");
}

#[tokio::test]
async fn do_get_task_normal_mode_download_summary_reports_failures() {
    let server = MockServer::start().await;
    let attachment_url = format!("{}/missing.txt", server.uri());
    Mock::given(method("GET"))
        .and(path("/api/v1/projects/5/tasks/10"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "single": task_with_attachment(10, "Attachment task", &attachment_url),
            "tracked_time": 0,
            "comments": []
        })))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/missing.txt"))
        .respond_with(ResponseTemplate::new(404).set_body_string("not found"))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/api/v1/users"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!([])))
        .mount(&server)
        .await;

    let (_dir, store) = make_store();
    let cache = TaskCache::new(store.conn());
    let inst = make_inst(&server.uri());
    let client = ActiveCollabClient::new(inst.clone(), make_http());
    let mut out = Vec::new();
    let mut err = Vec::new();
    let dest = TempDir::new().unwrap();
    let flags = DisplayFlags {
        download_attachments: true,
        attachments_dir: Some(dest.path().to_string_lossy().to_string()),
        ..default_flags()
    };

    let code = do_get_task(&inst, &cache, &client, 5, 10, &flags, &mut out, &mut err).await;
    assert_eq!(code, 0);
    let s = output_str(&out);
    assert!(
        s.contains("Downloaded 0 of 1 attachment(s)"),
        "missing failure counts: {s}"
    );
    assert!(s.contains("failed:"), "missing failure reason: {s}");
    assert!(s.contains("note.txt"), "missing failed asset name: {s}");
}

#[tokio::test]
async fn do_get_task_short_mode_runs_download_but_prints_only_the_short_line() {
    let server = MockServer::start().await;
    let attachment_url = format!("{}/note.txt", server.uri());
    Mock::given(method("GET"))
        .and(path("/api/v1/projects/5/tasks/10"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "single": task_with_attachment(10, "Short mode task", &attachment_url),
            "tracked_time": 0,
            "comments": []
        })))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/note.txt"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(b"hello".to_vec()))
        .mount(&server)
        .await;

    let (_dir, store) = make_store();
    let cache = TaskCache::new(store.conn());
    let inst = make_inst(&server.uri());
    let client = ActiveCollabClient::new(inst.clone(), make_http());
    let mut out = Vec::new();
    let mut err = Vec::new();
    let dest = TempDir::new().unwrap();
    let flags = DisplayFlags {
        short: true,
        download_attachments: true,
        attachments_dir: Some(dest.path().to_string_lossy().to_string()),
        ..default_flags()
    };

    let code = do_get_task(&inst, &cache, &client, 5, 10, &flags, &mut out, &mut err).await;
    assert_eq!(code, 0);
    let s = output_str(&out);
    assert_eq!(
        s, "5/10\tShort mode task\n",
        "short output must stay byte-for-byte unchanged"
    );
    assert!(
        dest.path().join("note.txt").exists(),
        "download must still run as a side effect in short mode"
    );
}

#[tokio::test]
async fn do_get_task_download_attachments_defaults_to_controller_default_dir() {
    let server = MockServer::start().await;
    let pid = 900_555_i64;
    let tid = 900_666_i64;
    let attachment_url = format!("{}/note.txt", server.uri());
    Mock::given(method("GET"))
        .and(path(format!("/api/v1/projects/{pid}/tasks/{tid}")))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "single": task_with_attachment(tid, "Default dir task", &attachment_url),
            "tracked_time": 0,
            "comments": []
        })))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/note.txt"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(b"hello".to_vec()))
        .mount(&server)
        .await;

    let (_dir, store) = make_store();
    let cache = TaskCache::new(store.conn());
    let inst = make_inst(&server.uri());
    let client = ActiveCollabClient::new(inst.clone(), make_http());
    let mut out = Vec::new();
    let mut err = Vec::new();
    let flags = DisplayFlags {
        json: true,
        download_attachments: true,
        ..default_flags()
    };

    let expected_dir = crate::controller::default_attachments_dir(pid, tid);
    std::fs::remove_dir_all(&expected_dir).ok();

    let code = do_get_task(&inst, &cache, &client, pid, tid, &flags, &mut out, &mut err).await;
    assert_eq!(code, 0);
    assert!(
        expected_dir.join("note.txt").exists(),
        "file must be written under controller::default_attachments_dir when --attachments-dir is omitted"
    );

    std::fs::remove_dir_all(&expected_dir).ok();
}

#[tokio::test]
async fn current_core_none_branch_returns_exit2_with_message() {
    let (_dir, store) = make_store();
    let cache = TaskCache::new(store.conn());
    let inst = make_inst("http://127.0.0.1:1");
    let client = ActiveCollabClient::new(inst.clone(), make_http());
    let mut out = Vec::new();
    let mut err = Vec::new();

    let code = current_core(
        None,
        &inst,
        &cache,
        &client,
        &default_flags(),
        &mut out,
        &mut err,
    )
    .await;
    assert_eq!(code, 2);
    let e = output_str(&err);
    assert!(e.contains("not in a git repository"), "err: {e}");
}

#[tokio::test]
async fn current_core_non_matching_branch_returns_exit2() {
    let (_dir, store) = make_store();
    let cache = TaskCache::new(store.conn());
    let inst = make_inst("http://127.0.0.1:1");
    let client = ActiveCollabClient::new(inst.clone(), make_http());
    let mut out = Vec::new();
    let mut err = Vec::new();

    let code = current_core(
        Some("main"),
        &inst,
        &cache,
        &client,
        &default_flags(),
        &mut out,
        &mut err,
    )
    .await;
    assert_eq!(code, 2);
    let e = output_str(&err);
    assert!(e.contains("does not match expected pattern"), "err: {e}");
    assert!(e.contains("main"), "err: {e}");
}

#[tokio::test]
async fn current_core_matching_branch_renders_task() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v1/projects/665/tasks/75159"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "single": { "id": 75159, "task_number": 100, "name": "Branch Task", "is_completed": false },
            "tracked_time": null,
            "comments": []
        })))
        .expect(1)
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/api/v1/users"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!([])))
        .mount(&server)
        .await;

    let (_dir, store) = make_store();
    let cache = TaskCache::new(store.conn());
    let inst = make_inst(&server.uri());
    let client = ActiveCollabClient::new(inst.clone(), make_http());
    let mut out = Vec::new();
    let mut err = Vec::new();

    let code = current_core(
        Some("feature/665-75159"),
        &inst,
        &cache,
        &client,
        &default_flags(),
        &mut out,
        &mut err,
    )
    .await;
    assert_eq!(code, 0);
    let s = output_str(&out);
    assert!(s.contains("Branch Task"), "got: {s}");
    assert!(s.contains("Open"), "got: {s}");
}

#[tokio::test]
async fn get_core_bad_ref_returns_exit2() {
    let (_dir, store) = make_store();
    let cache = TaskCache::new(store.conn());
    let inst = make_inst("http://127.0.0.1:1");
    let client = ActiveCollabClient::new(inst.clone(), make_http());
    let mut out = Vec::new();
    let mut err = Vec::new();

    let code = get_core(
        "not-a-ref",
        &inst,
        &cache,
        &client,
        &default_flags(),
        &mut out,
        &mut err,
    )
    .await;
    assert_eq!(code, 2);
    let e = output_str(&err);
    assert!(e.contains("cannot parse task ref"), "err: {e}");
}

#[tokio::test]
async fn get_core_valid_ref_renders_task() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v1/projects/5/tasks/10"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "single": { "id": 10, "task_number": 5, "name": "Get Task" },
            "tracked_time": null,
            "comments": []
        })))
        .expect(1)
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/api/v1/users"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!([])))
        .mount(&server)
        .await;

    let (_dir, store) = make_store();
    let cache = TaskCache::new(store.conn());
    let inst = make_inst(&server.uri());
    let client = ActiveCollabClient::new(inst.clone(), make_http());
    let mut out = Vec::new();
    let mut err = Vec::new();

    let code = get_core(
        "5/10",
        &inst,
        &cache,
        &client,
        &default_flags(),
        &mut out,
        &mut err,
    )
    .await;
    assert_eq!(code, 0);
    let s = output_str(&out);
    assert!(s.contains("Get Task"), "got: {s}");
}

fn tasks_response(tasks: serde_json::Value) -> serde_json::Value {
    serde_json::json!({ "tasks": tasks })
}

#[tokio::test]
async fn collect_mine_rows_aggregates_across_two_instances() {
    let server_a = MockServer::start().await;
    let server_b = MockServer::start().await;

    Mock::given(method("GET"))
        .and(path("/api/v1/users/42/tasks"))
        .respond_with(ResponseTemplate::new(200).set_body_json(tasks_response(serde_json::json!([
            { "id": 10, "task_number": 5, "name": "Alpha task", "is_completed": false, "is_trashed": false, "project_id": 1 }
        ]))))
        .mount(&server_a)
        .await;

    Mock::given(method("GET"))
        .and(path("/api/v1/users/42/tasks"))
        .respond_with(ResponseTemplate::new(200).set_body_json(tasks_response(serde_json::json!([
            { "id": 20, "task_number": 8, "name": "Beta task", "is_completed": false, "is_trashed": false, "project_id": 2 }
        ]))))
        .mount(&server_b)
        .await;

    let inst_a = Instance {
        name: "alpha".to_owned(),
        base_url: server_a.uri(),
        email: "a@a.com".to_owned(),
        token: "tok-a".to_owned(),
        user_id: Some(42),
    };
    let inst_b = Instance {
        name: "beta".to_owned(),
        base_url: server_b.uri(),
        email: "b@b.com".to_owned(),
        token: "tok-b".to_owned(),
        user_id: Some(42),
    };

    let http = make_http();
    let rows = mine_rows_of(
        &collect_mine_task_lists(&[inst_a, inst_b], &http).await,
        &crate::board::BoardMapping::default(),
    );

    assert_eq!(rows.len(), 2, "should aggregate both instances");
    assert_eq!(rows[0].instance, "alpha");
    assert_eq!(rows[0].task_number, 5);
    assert_eq!(rows[0].task_id, 10);
    assert_eq!(rows[0].name, "Alpha task");
    assert_eq!(rows[1].instance, "beta");
    assert_eq!(rows[1].task_number, 8);
    assert_eq!(rows[1].task_id, 20);
    assert_eq!(rows[1].name, "Beta task");
}

// S5.3 tests: concurrent mine task lists

#[tokio::test]
async fn collect_mine_rows_concurrent_aggregates_all_instances() {
    let server_a = MockServer::start().await;
    let server_b = MockServer::start().await;

    Mock::given(method("GET"))
        .and(path("/api/v1/users/1/tasks"))
        .respond_with(ResponseTemplate::new(200).set_body_json(tasks_response(serde_json::json!([
            { "id": 1, "task_number": 10, "name": "Concurrent A", "is_completed": false, "is_trashed": false, "project_id": 1 }
        ]))))
        .mount(&server_a)
        .await;

    Mock::given(method("GET"))
        .and(path("/api/v1/users/2/tasks"))
        .respond_with(ResponseTemplate::new(200).set_body_json(tasks_response(serde_json::json!([
            { "id": 2, "task_number": 20, "name": "Concurrent B", "is_completed": false, "is_trashed": false, "project_id": 2 }
        ]))))
        .mount(&server_b)
        .await;

    let inst_a = Instance {
        name: "conc-a".to_owned(),
        base_url: server_a.uri(),
        email: "a@a.com".to_owned(),
        token: "tok-a".to_owned(),
        user_id: Some(1),
    };
    let inst_b = Instance {
        name: "conc-b".to_owned(),
        base_url: server_b.uri(),
        email: "b@b.com".to_owned(),
        token: "tok-b".to_owned(),
        user_id: Some(2),
    };

    let rows = mine_rows_of(
        &collect_mine_task_lists(&[inst_a, inst_b], &make_http()).await,
        &crate::board::BoardMapping::default(),
    );

    assert_eq!(rows.len(), 2, "must aggregate from both instances");
    let names: Vec<&str> = rows.iter().map(|r| r.name.as_str()).collect();
    assert!(
        names.contains(&"Concurrent A"),
        "missing Concurrent A: {names:?}"
    );
    assert!(
        names.contains(&"Concurrent B"),
        "missing Concurrent B: {names:?}"
    );
}

#[tokio::test]
async fn collect_mine_rows_preserves_instance_order() {
    let server_first = MockServer::start().await;
    let server_second = MockServer::start().await;

    Mock::given(method("GET"))
        .and(path("/api/v1/users/1/tasks"))
        .respond_with(ResponseTemplate::new(200).set_body_json(tasks_response(serde_json::json!([
            { "id": 100, "task_number": 1, "name": "First Instance Task", "is_completed": false, "is_trashed": false, "project_id": 1 }
        ]))))
        .mount(&server_first)
        .await;

    Mock::given(method("GET"))
        .and(path("/api/v1/users/2/tasks"))
        .respond_with(ResponseTemplate::new(200).set_body_json(tasks_response(serde_json::json!([
            { "id": 200, "task_number": 2, "name": "Second Instance Task", "is_completed": false, "is_trashed": false, "project_id": 2 }
        ]))))
        .mount(&server_second)
        .await;

    let inst_first = Instance {
        name: "first".to_owned(),
        base_url: server_first.uri(),
        email: "f@f.com".to_owned(),
        token: "tok-f".to_owned(),
        user_id: Some(1),
    };
    let inst_second = Instance {
        name: "second".to_owned(),
        base_url: server_second.uri(),
        email: "s@s.com".to_owned(),
        token: "tok-s".to_owned(),
        user_id: Some(2),
    };

    let rows = mine_rows_of(
        &collect_mine_task_lists(&[inst_first, inst_second], &make_http()).await,
        &crate::board::BoardMapping::default(),
    );

    assert_eq!(rows.len(), 2);
    assert_eq!(
        rows[0].instance, "first",
        "instance[0] rows must come first"
    );
    assert_eq!(rows[0].name, "First Instance Task");
    assert_eq!(rows[1].instance, "second", "instance[1] rows must follow");
    assert_eq!(rows[1].name, "Second Instance Task");
}

#[tokio::test]
async fn collect_mine_task_lists_puts_the_first_instance_first() {
    let first = MockServer::start().await;
    let second = MockServer::start().await;
    for (server, id, name) in [(&first, 1, "One"), (&second, 2, "Two")] {
        Mock::given(method("GET"))
            .and(path("/api/v1/users/42/tasks"))
            .respond_with(ResponseTemplate::new(200).set_body_json(tasks_response(
                serde_json::json!([{ "id": id, "task_number": id, "name": name, "project_id": 1 }]),
            )))
            .mount(server)
            .await;
    }
    let targets = [
        mine_hours_instance(&first),
        Instance {
            name: "second".to_owned(),
            ..mine_hours_instance(&second)
        },
    ];

    let lists = collect_mine_task_lists(&targets, &make_http()).await;

    let order: Vec<&str> = lists.iter().map(|(inst, _)| inst.name.as_str()).collect();
    assert_eq!(order, vec!["hours", "second"]);
    assert_eq!(
        mine_rows_of(&lists, &crate::board::BoardMapping::default())[0].name,
        "One"
    );
}

#[tokio::test]
async fn collect_mine_rows_failing_instance_yields_no_rows_for_it() {
    let server_ok = MockServer::start().await;
    let server_err = MockServer::start().await;

    Mock::given(method("GET"))
        .and(path("/api/v1/users/1/tasks"))
        .respond_with(ResponseTemplate::new(200).set_body_json(tasks_response(serde_json::json!([
            { "id": 77, "task_number": 3, "name": "Healthy Task", "is_completed": false, "is_trashed": false, "project_id": 5 }
        ]))))
        .mount(&server_ok)
        .await;

    Mock::given(method("GET"))
        .and(path("/api/v1/users/2/tasks"))
        .respond_with(ResponseTemplate::new(500).set_body_string("internal error"))
        .mount(&server_err)
        .await;

    let inst_ok = Instance {
        name: "healthy".to_owned(),
        base_url: server_ok.uri(),
        email: "h@h.com".to_owned(),
        token: "tok-h".to_owned(),
        user_id: Some(1),
    };
    let inst_err = Instance {
        name: "broken".to_owned(),
        base_url: server_err.uri(),
        email: "b@b.com".to_owned(),
        token: "tok-b".to_owned(),
        user_id: Some(2),
    };

    let rows = mine_rows_of(
        &collect_mine_task_lists(&[inst_ok, inst_err], &make_http()).await,
        &crate::board::BoardMapping::default(),
    );

    assert_eq!(rows.len(), 1, "failing instance must yield no rows");
    assert_eq!(rows[0].name, "Healthy Task");
    assert_eq!(rows[0].instance, "healthy");
}

#[tokio::test]
async fn collect_mine_rows_falls_back_task_number_to_id_when_absent() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v1/users/42/tasks"))
        .respond_with(ResponseTemplate::new(200).set_body_json(tasks_response(serde_json::json!([
            { "id": 55, "task_number": null, "name": "No number task", "is_completed": false, "is_trashed": false, "project_id": 3 },
            { "id": 66, "task_number": 0,    "name": "Zero number",    "is_completed": false, "is_trashed": false, "project_id": 3 }
        ]))))
        .mount(&server)
        .await;

    let inst = Instance {
        name: "inst".to_owned(),
        base_url: server.uri(),
        email: "x@x.com".to_owned(),
        token: "tok".to_owned(),
        user_id: Some(42),
    };
    let rows = mine_rows_of(
        &collect_mine_task_lists(&[inst], &make_http()).await,
        &crate::board::BoardMapping::default(),
    );
    assert_eq!(rows.len(), 2);
    assert_eq!(
        rows[0].task_number, 55,
        "null task_number should fall back to id"
    );
    assert_eq!(
        rows[1].task_number, 66,
        "zero task_number should fall back to id"
    );
}

#[tokio::test]
async fn mine_core_empty_instances_returns_exit2_with_message() {
    let (_dir, store) = make_store();
    let repo = InstanceRepository::new(store.conn());
    let mut out = Vec::new();
    let mut err = Vec::new();

    let outcome = mine_core(
        &repo,
        &make_http(),
        None,
        &no_filter(),
        false,
        false,
        &mut out,
        &mut err,
    )
    .await;
    let code = mine_outcome_code(outcome);

    assert_eq!(code, 2);
    let e = output_str(&err);
    assert!(e.contains("no instances configured"), "err: {e}");
    assert!(e.contains("ac setup add"), "err: {e}");
}

#[tokio::test]
async fn mine_core_instance_filter_not_found_returns_exit2_with_known() {
    let (_dir, store) = make_store();
    sample_instance(&store, "work");
    sample_instance(&store, "personal");
    let repo = InstanceRepository::new(store.conn());
    let mut out = Vec::new();
    let mut err = Vec::new();

    let outcome = mine_core(
        &repo,
        &make_http(),
        Some("nosuch"),
        &no_filter(),
        false,
        false,
        &mut out,
        &mut err,
    )
    .await;
    let code = mine_outcome_code(outcome);

    assert_eq!(code, 2);
    let e = output_str(&err);
    assert!(e.contains("not found"), "err: {e}");
    assert!(e.contains("nosuch"), "err: {e}");
    assert!(e.contains("work"), "known list missing 'work': {e}");
    assert!(e.contains("personal"), "known list missing 'personal': {e}");
}

#[tokio::test]
async fn mine_core_instance_filter_limits_to_matching_instance() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v1/users/42/tasks"))
        .respond_with(ResponseTemplate::new(200).set_body_json(tasks_response(serde_json::json!([
            { "id": 1, "task_number": 1, "name": "Only from work", "is_completed": false, "is_trashed": false, "project_id": 1 }
        ]))))
        .mount(&server)
        .await;

    let (_dir, store) = make_store();
    let inst = Instance {
        name: "work".to_owned(),
        base_url: server.uri(),
        email: "x@x.com".to_owned(),
        token: "tok".to_owned(),
        user_id: Some(42),
    };
    InstanceRepository::new(store.conn()).save(&inst).unwrap();
    sample_instance(&store, "personal");

    let repo = InstanceRepository::new(store.conn());
    let mut out = Vec::new();
    let mut err = Vec::new();

    let outcome = mine_core(
        &repo,
        &make_http(),
        Some("work"),
        &no_filter(),
        false,
        false,
        &mut out,
        &mut err,
    )
    .await;
    let code = mine_outcome_code(outcome);

    assert_eq!(code, 0);
    let s = output_str(&out);
    assert!(s.contains("Only from work"), "missing task: {s}");
    assert!(
        !s.contains("personal"),
        "personal instance should be excluded: {s}"
    );
}

#[tokio::test]
async fn mine_core_non_tty_with_rows_writes_table_and_returns_0() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v1/users/42/tasks"))
        .respond_with(ResponseTemplate::new(200).set_body_json(tasks_response(serde_json::json!([
            { "id": 99, "task_number": 3, "name": "My task", "is_completed": false, "is_trashed": false, "project_id": 7 }
        ]))))
        .mount(&server)
        .await;

    let (_dir, store) = make_store();
    let inst = Instance {
        name: "myinst".to_owned(),
        base_url: server.uri(),
        email: "x@x.com".to_owned(),
        token: "tok".to_owned(),
        user_id: Some(42),
    };
    InstanceRepository::new(store.conn()).save(&inst).unwrap();

    let repo = InstanceRepository::new(store.conn());
    let mut out = Vec::new();
    let mut err = Vec::new();

    let outcome = mine_core(
        &repo,
        &make_http(),
        None,
        &no_filter(),
        false,
        false,
        &mut out,
        &mut err,
    )
    .await;
    let code = mine_outcome_code(outcome);

    assert_eq!(code, 0);
    let s = output_str(&out);
    assert!(s.contains("INSTANCE"), "table header missing: {s}");
    assert!(s.contains("My task"), "task name missing: {s}");
    assert!(s.contains("myinst"), "instance missing: {s}");
    assert!(s.contains(&"-".repeat(80)), "separator missing: {s}");
}

#[tokio::test]
async fn mine_core_non_tty_no_rows_writes_no_tasks_message_and_returns_0() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v1/users/42/tasks"))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(tasks_response(serde_json::json!([]))),
        )
        .mount(&server)
        .await;

    let (_dir, store) = make_store();
    let inst = Instance {
        name: "empty".to_owned(),
        base_url: server.uri(),
        email: "x@x.com".to_owned(),
        token: "tok".to_owned(),
        user_id: Some(42),
    };
    InstanceRepository::new(store.conn()).save(&inst).unwrap();

    let repo = InstanceRepository::new(store.conn());
    let mut out = Vec::new();
    let mut err = Vec::new();

    let outcome = mine_core(
        &repo,
        &make_http(),
        None,
        &no_filter(),
        false,
        false,
        &mut out,
        &mut err,
    )
    .await;
    let code = mine_outcome_code(outcome);

    assert_eq!(code, 0);
    let s = output_str(&out);
    assert!(
        s.contains("No open tasks assigned to you"),
        "missing message: {s}"
    );
}

// S8c-A4: TTY interactive path returns TuiLaunch (no row pre-fetch, no table output).
// The network is NOT hit — rows are fetched lazily inside the TUI via Cmd::LoadMineTasks.
#[tokio::test]
async fn mine_core_tty_returns_tui_launch_without_fetching_rows() {
    let (_dir, store) = make_store();
    let inst = Instance {
        name: "tui-inst".to_owned(),
        base_url: "http://127.0.0.1:1".to_owned(),
        email: "x@x.com".to_owned(),
        token: "tok".to_owned(),
        user_id: Some(42),
    };
    InstanceRepository::new(store.conn()).save(&inst).unwrap();

    let repo = InstanceRepository::new(store.conn());
    let mut out = Vec::new();
    let mut err = Vec::new();

    let outcome = mine_core(
        &repo,
        &make_http(),
        None,
        &no_filter(),
        false,
        true,
        &mut out,
        &mut err,
    )
    .await;

    match outcome {
        MineOutcome::TuiLaunch { targets } => {
            assert_eq!(targets.len(), 1, "must carry the resolved instance");
            assert_eq!(targets[0].name, "tui-inst");
        }
        MineOutcome::Done(code) => {
            panic!("expected TuiLaunch for TTY path, got Done({code})");
        }
    }
    let s = output_str(&out);
    assert!(
        !s.contains("INSTANCE"),
        "table must NOT be printed on TTY path: {s}"
    );
}

// S3-A3: Non-TTY mine path writes render_mine_table byte-for-byte; returns Done (no TuiLaunch).
#[tokio::test]
async fn mine_core_non_tty_writes_render_mine_table_exactly_and_returns_done() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v1/users/42/tasks"))
        .respond_with(ResponseTemplate::new(200).set_body_json(tasks_response(serde_json::json!([
            { "id": 77, "task_number": 4, "name": "Table row task", "is_completed": false, "is_trashed": false, "project_id": 9 }
        ]))))
        .mount(&server)
        .await;

    let (_dir, store) = make_store();
    let inst = Instance {
        name: "s3inst".to_owned(),
        base_url: server.uri(),
        email: "x@x.com".to_owned(),
        token: "tok".to_owned(),
        user_id: Some(42),
    };
    InstanceRepository::new(store.conn()).save(&inst).unwrap();

    let repo = InstanceRepository::new(store.conn());
    let mut out = Vec::new();
    let mut err = Vec::new();

    let outcome = mine_core(
        &repo,
        &make_http(),
        None,
        &no_filter(),
        false,
        false,
        &mut out,
        &mut err,
    )
    .await;

    match &outcome {
        MineOutcome::TuiLaunch { .. } => panic!("non-TTY path must NOT return TuiLaunch"),
        MineOutcome::Done(_) => {}
    }
    let code = mine_outcome_code(outcome);
    assert_eq!(code, 0);

    let expected = render::render_mine_table(&[render::MineTableRow {
        instance: "s3inst".to_owned(),
        project_id: 9,
        task_number: 4,
        task_id: 77,
        name: "Table row task".to_owned(),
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
    }]);
    let s = output_str(&out);
    assert!(
        s.trim() == expected.trim(),
        "non-TTY output must match render_mine_table exactly.\nexpected:\n{expected}\ngot:\n{s}"
    );
}

#[test]
fn setup_list_empty_emits_pt_br_message_when_language_is_pt_br() {
    let (_dir, store) = make_store();
    let repo = InstanceRepository::new(store.conn());
    let mut out = Vec::new();

    let _guard = LANG_MUTEX.lock().unwrap();
    set_language("pt_BR");
    let code = setup_list(&repo, &mut out);
    set_language("en");
    drop(_guard);

    assert_eq!(code, 0);
    let s = output_str(&out);
    assert!(
        s.contains("Nenhuma instância configurada"),
        "expected pt-BR message, got: {s}"
    );
    assert!(
        s.contains("Execute: ac setup add"),
        "expected pt-BR command hint, got: {s}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn browse_async_inside_active_runtime_returns_i32_without_panic() {
    let dir = TempDir::new().unwrap();
    let db_path = dir.path().join("test.db");
    let http = make_http();
    let code = crate::tui::browse(vec![], http, db_path).await;
    assert_eq!(
        code, 1,
        "no-TTY path must return exit code 1 (terminal setup fails)"
    );
}

#[tokio::test]
async fn mine_core_json_mode_prints_minified_line_and_never_calls_launch() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v1/users/42/tasks"))
        .respond_with(ResponseTemplate::new(200).set_body_json(tasks_response(serde_json::json!([
            { "id": 55, "task_number": 7, "name": "JSON task", "is_completed": false, "is_trashed": false, "project_id": 99 }
        ]))))
        .mount(&server)
        .await;

    let (_dir, store) = make_store();
    let inst = Instance {
        name: "jsoninst".to_owned(),
        base_url: server.uri(),
        email: "x@x.com".to_owned(),
        token: "tok".to_owned(),
        user_id: Some(42),
    };
    InstanceRepository::new(store.conn()).save(&inst).unwrap();

    let repo = InstanceRepository::new(store.conn());
    let mut out = Vec::new();
    let mut err = Vec::new();

    let outcome = mine_core(
        &repo,
        &make_http(),
        None,
        &no_filter(),
        true,
        true, // is_tty=true: json must still suppress TUI
        &mut out,
        &mut err,
    )
    .await;
    let code = mine_outcome_code(outcome);

    assert_eq!(code, 0, "json mode must always return 0");

    let s = output_str(&out);
    let trimmed = s.trim_end_matches('\n');
    assert!(
        !trimmed.contains('\n'),
        "output must be a single minified line: {s:?}"
    );
    assert!(
        !trimmed.contains("  "),
        "output must not have 2-space indent (must be minified): {s:?}"
    );

    let obj: serde_json::Value = serde_json::from_str(trimmed).expect("output must be valid JSON");
    assert_eq!(obj["count"], 1, "count must match number of tasks");

    let tasks = obj["tasks"].as_array().expect("tasks must be an array");
    assert_eq!(tasks.len(), 1, "tasks array must have 1 entry");
    assert_eq!(tasks[0]["ref"], "99/55", "ref must be project_id/task_id");
    assert_eq!(tasks[0]["instance"], "jsoninst");
    assert_eq!(tasks[0]["project_id"], 99);
    assert_eq!(tasks[0]["task_number"], 7);
    assert_eq!(tasks[0]["task_id"], 55);
    assert_eq!(tasks[0]["name"], "JSON task");
}

async fn mine_json_tasks_for(body: serde_json::Value) -> Vec<serde_json::Value> {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v1/users/42/tasks"))
        .respond_with(ResponseTemplate::new(200).set_body_json(body))
        .mount(&server)
        .await;
    let (_dir, store) = make_store();
    let inst = Instance {
        name: "jsoninst".to_owned(),
        base_url: server.uri(),
        email: "x@x.com".to_owned(),
        token: "tok".to_owned(),
        user_id: Some(42),
    };
    InstanceRepository::new(store.conn()).save(&inst).unwrap();
    let repo = InstanceRepository::new(store.conn());
    let mut out = Vec::new();
    let mut err = Vec::new();
    let outcome = mine_core(
        &repo,
        &make_http(),
        None,
        &no_filter(),
        true,
        false,
        &mut out,
        &mut err,
    )
    .await;
    assert_eq!(mine_outcome_code(outcome), 0);
    let obj: serde_json::Value = serde_json::from_str(output_str(&out).trim_end()).unwrap();
    obj["tasks"].as_array().unwrap().clone()
}

#[tokio::test]
async fn mine_json_task_list_name_comes_from_the_related_task_list_object() {
    let tasks = mine_json_tasks_for(serde_json::json!({
        "tasks": [
            { "id": 1, "project_id": 3, "task_list_id": 6023 },
            { "id": 2, "project_id": 3, "task_list_id": 999 },
            { "id": 3, "project_id": 3 }
        ],
        "related": { "TaskList": { "6023": { "id": 6023, "name": "Alocação Clube Duratex" } } }
    }))
    .await;
    assert_eq!(tasks.len(), 3);
    assert_eq!(tasks[0]["task_list_id"], 6023);
    assert_eq!(tasks[0]["task_list"], "Alocação Clube Duratex");
    assert_eq!(tasks[1]["task_list_id"], 999);
    assert!(tasks[1]["task_list"].is_null());
    assert!(tasks[2]["task_list_id"].is_null());
    assert!(tasks[2]["task_list"].is_null());
}

#[tokio::test]
async fn mine_json_tasks_stay_listed_when_related_is_an_empty_map_or_missing() {
    let shapes = [
        serde_json::json!({ "related": [] }),
        serde_json::json!({ "related": { "TaskList": [] } }),
        serde_json::json!({}),
    ];
    for shape in shapes {
        let mut body = shape.clone();
        body["tasks"] = serde_json::json!([{ "id": 1, "project_id": 3, "task_list_id": 6023 }]);
        let tasks = mine_json_tasks_for(body).await;
        assert_eq!(tasks.len(), 1, "shape {shape}");
        assert_eq!(tasks[0]["task_list_id"], 6023, "shape {shape}");
        assert!(tasks[0]["task_list"].is_null(), "shape {shape}");
    }
}

#[tokio::test]
async fn mine_json_labels_are_id_and_name_objects_in_payload_order() {
    let tasks = mine_json_tasks_for(serde_json::json!({
        "tasks": [
            { "id": 1, "project_id": 3, "labels": [
                {"id": 707, "name": "STATUS:GO LIVE", "color": "#FBBB75"},
                {"id": "7", "name": "string id"},
                {"id": 8},
                {"id": 9, "name": ""},
                {"id": 3, "name": "ROTINA MENSAL"}
            ] },
            { "id": 2, "project_id": 3, "labels": [] },
            { "id": 4, "project_id": 3, "labels": null },
            { "id": 5, "project_id": 3 }
        ]
    }))
    .await;
    assert_eq!(
        tasks[0]["labels"],
        serde_json::json!([
            {"id": 707, "name": "STATUS:GO LIVE"},
            {"id": 3, "name": "ROTINA MENSAL"}
        ])
    );
    for task in &tasks[1..] {
        assert_eq!(task["labels"], serde_json::json!([]));
    }
}

#[tokio::test]
async fn mine_core_json_mode_empty_rows_yields_count_zero_exit_0() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v1/users/42/tasks"))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(tasks_response(serde_json::json!([]))),
        )
        .mount(&server)
        .await;

    let (_dir, store) = make_store();
    let inst = Instance {
        name: "emptyinst".to_owned(),
        base_url: server.uri(),
        email: "x@x.com".to_owned(),
        token: "tok".to_owned(),
        user_id: Some(42),
    };
    InstanceRepository::new(store.conn()).save(&inst).unwrap();

    let repo = InstanceRepository::new(store.conn());
    let mut out = Vec::new();
    let mut err = Vec::new();

    let outcome = mine_core(
        &repo,
        &make_http(),
        None,
        &no_filter(),
        true,
        false,
        &mut out,
        &mut err,
    )
    .await;
    let code = mine_outcome_code(outcome);

    assert_eq!(code, 0, "json mode must return 0 even with empty rows");
    let s = output_str(&out);
    let trimmed = s.trim_end_matches('\n');
    let obj: serde_json::Value = serde_json::from_str(trimmed).expect("output must be valid JSON");
    assert_eq!(obj["count"], 0, "empty rows must yield count 0");
    let tasks = obj["tasks"].as_array().expect("tasks must be an array");
    assert!(tasks.is_empty(), "tasks array must be empty");
}

fn comment_inst(base_url: &str) -> Instance {
    Instance {
        name: "testinst".to_owned(),
        base_url: base_url.to_owned(),
        email: "user@example.com".to_owned(),
        token: "tok-comment".to_owned(),
        user_id: Some(1),
    }
}

fn comment_response(comment_id: i64) -> serde_json::Value {
    serde_json::json!({ "id": comment_id, "body": "some body" })
}

#[tokio::test]
async fn comment_core_flag_body_explicit_ref_calls_create_comment_and_returns_0() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/v1/comments/task/75346"))
        .and(body_json(
            serde_json::json!({ "body": "<p>Deploy em homolog.</p>" }),
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(comment_response(101)))
        .expect(1)
        .mount(&server)
        .await;

    let inst = comment_inst(&server.uri());
    let client = ActiveCollabClient::new(inst.clone(), make_http());
    let mut out = Vec::new();
    let mut err = Vec::new();

    let code = comment_core(
        Some("524/75346"),
        None,
        "Deploy em homolog.",
        false,
        &[],
        &UploadReporter::silent(),
        &inst,
        &client,
        false,
        &mut out,
        &mut err,
    )
    .await;

    server.verify().await;
    assert_eq!(code, 0, "err: {}", output_str(&err));
    let s = output_str(&out);
    assert!(
        s.contains("101"),
        "confirmation must contain comment_id: {s}"
    );
    assert!(
        s.contains("75346"),
        "confirmation must contain task_id: {s}"
    );
    assert!(
        s.contains("524"),
        "confirmation must contain project_id: {s}"
    );
}

#[tokio::test]
async fn comment_core_multiline_stdin_body_encoded_as_br() {
    let server = MockServer::start().await;
    let multiline = "Linha 1\nLinha 2\nLinha 3";
    Mock::given(method("POST"))
        .and(path("/api/v1/comments/task/75346"))
        .and(body_json(
            serde_json::json!({ "body": "<p>Linha 1<br>Linha 2<br>Linha 3</p>" }),
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(comment_response(202)))
        .expect(1)
        .mount(&server)
        .await;

    let inst = comment_inst(&server.uri());
    let client = ActiveCollabClient::new(inst.clone(), make_http());
    let mut out = Vec::new();
    let mut err = Vec::new();

    let code = comment_core(
        Some("524/75346"),
        None,
        multiline,
        false,
        &[],
        &UploadReporter::silent(),
        &inst,
        &client,
        false,
        &mut out,
        &mut err,
    )
    .await;

    server.verify().await;
    assert_eq!(code, 0, "err: {}", output_str(&err));
}

#[tokio::test]
async fn comment_core_json_flag_stdout_is_exact_minified_result_line() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/v1/comments/task/75346"))
        .respond_with(ResponseTemplate::new(200).set_body_json(comment_response(123)))
        .mount(&server)
        .await;

    let inst = comment_inst(&server.uri());
    let client = ActiveCollabClient::new(inst.clone(), make_http());
    let mut out = Vec::new();
    let mut err = Vec::new();

    let code = comment_core(
        Some("524/75346"),
        None,
        "ok",
        false,
        &[],
        &UploadReporter::silent(),
        &inst,
        &client,
        true,
        &mut out,
        &mut err,
    )
    .await;

    assert_eq!(code, 0, "err: {}", output_str(&err));
    let s = output_str(&out);
    let trimmed = s.trim_end_matches('\n');
    assert!(
        !trimmed.contains('\n'),
        "json output must be a single line: {s:?}"
    );
    let obj: serde_json::Value = serde_json::from_str(trimmed).expect("stdout must be valid JSON");
    assert_eq!(obj["ok"], true, "ok must be true");
    assert_eq!(obj["comment_id"], 123);
    assert_eq!(obj["task_id"], 75346);
    assert_eq!(obj["project_id"], 524);
    assert!(
        output_str(&err).is_empty(),
        "stderr must be empty on success"
    );
}

#[tokio::test]
async fn comment_core_empty_body_returns_exit2_and_no_create_comment_call() {
    let server = MockServer::start().await;
    // No mock set up — any POST to create_comment would fail the test via unexpected request.

    let inst = comment_inst(&server.uri());
    let client = ActiveCollabClient::new(inst.clone(), make_http());
    let mut out = Vec::new();
    let mut err = Vec::new();

    let code = comment_core(
        Some("524/75346"),
        None,
        "",
        false,
        &[],
        &UploadReporter::silent(),
        &inst,
        &client,
        false,
        &mut out,
        &mut err,
    )
    .await;

    assert_eq!(code, 2, "empty body must return exit code 2");
    let e = output_str(&err);
    assert!(
        e.contains("no comment body"),
        "error must mention 'no comment body': {e}"
    );
    assert!(
        output_str(&out).is_empty(),
        "stdout must be empty when body is missing"
    );
}

#[tokio::test]
async fn comment_core_whitespace_only_body_returns_exit2() {
    let inst = comment_inst("http://127.0.0.1:1");
    let client = ActiveCollabClient::new(inst.clone(), make_http());
    let mut out = Vec::new();
    let mut err = Vec::new();

    let code = comment_core(
        Some("524/75346"),
        None,
        "   \n  ",
        false,
        &[],
        &UploadReporter::silent(),
        &inst,
        &client,
        false,
        &mut out,
        &mut err,
    )
    .await;

    assert_eq!(code, 2, "whitespace-only body must return exit code 2");
    assert!(output_str(&err).contains("no comment body"));
}

#[tokio::test]
async fn comment_core_branch_resolved_task_posts_to_branch_task() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/v1/comments/task/75159"))
        .and(body_json(
            serde_json::json!({ "body": "<p>branch comment</p>" }),
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(comment_response(50)))
        .expect(1)
        .mount(&server)
        .await;

    let inst = comment_inst(&server.uri());
    let client = ActiveCollabClient::new(inst.clone(), make_http());
    let mut out = Vec::new();
    let mut err = Vec::new();

    let code = comment_core(
        None,
        Some("feature/665-75159"),
        "branch comment",
        false,
        &[],
        &UploadReporter::silent(),
        &inst,
        &client,
        false,
        &mut out,
        &mut err,
    )
    .await;

    server.verify().await;
    assert_eq!(code, 0, "branch-resolved task must return 0");
    let s = output_str(&out);
    assert!(
        s.contains("75159"),
        "confirmation must contain task_id: {s}"
    );
}

#[tokio::test]
async fn comment_core_no_ref_and_no_branch_returns_exit2_without_write() {
    let server = MockServer::start().await;

    let inst = comment_inst(&server.uri());
    let client = ActiveCollabClient::new(inst.clone(), make_http());
    let mut out = Vec::new();
    let mut err = Vec::new();

    let code = comment_core(
        None,
        None,
        "some body",
        false,
        &[],
        &UploadReporter::silent(),
        &inst,
        &client,
        false,
        &mut out,
        &mut err,
    )
    .await;

    assert_eq!(code, 2, "no task ref should return exit 2");
    assert!(
        !output_str(&out).contains("posted"),
        "must not print success when task not found"
    );
}

#[tokio::test]
async fn mine_core_401_prints_reauth_message_and_returns_exit1() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v1/users/42/tasks"))
        .respond_with(ResponseTemplate::new(401).set_body_string("unauthorized"))
        .expect(1)
        .mount(&server)
        .await;

    let (_dir, store) = make_store();
    let inst = Instance {
        name: "revoked".to_owned(),
        base_url: server.uri(),
        email: "x@x.com".to_owned(),
        token: "bad-token".to_owned(),
        user_id: Some(42),
    };
    InstanceRepository::new(store.conn()).save(&inst).unwrap();

    let repo = InstanceRepository::new(store.conn());
    let mut out = Vec::new();
    let mut err = Vec::new();

    let outcome = mine_core(
        &repo,
        &make_http(),
        None,
        &no_filter(),
        false,
        false,
        &mut out,
        &mut err,
    )
    .await;
    let code = mine_outcome_code(outcome);

    assert_eq!(code, 1, "401 must yield non-zero exit");
    let e = output_str(&err);
    assert!(
        e.contains("Token invalid or revoked"),
        "re-auth message must appear in stderr: {e}"
    );
    assert!(
        e.contains("ac setup add"),
        "re-auth guidance must name the command: {e}"
    );
    assert!(
        !output_str(&out).contains("INSTANCE"),
        "table header must NOT be printed on 401: {}",
        output_str(&out)
    );
    assert!(
        !output_str(&out).contains("No open tasks"),
        "empty-table message must NOT be printed on 401: {}",
        output_str(&out)
    );
}

#[tokio::test]
async fn mine_core_401_json_mode_prints_reauth_message_and_returns_exit1() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v1/users/42/tasks"))
        .respond_with(ResponseTemplate::new(401).set_body_string("unauthorized"))
        .expect(1)
        .mount(&server)
        .await;

    let (_dir, store) = make_store();
    let inst = Instance {
        name: "revoked-json".to_owned(),
        base_url: server.uri(),
        email: "x@x.com".to_owned(),
        token: "bad-token".to_owned(),
        user_id: Some(42),
    };
    InstanceRepository::new(store.conn()).save(&inst).unwrap();

    let repo = InstanceRepository::new(store.conn());
    let mut out = Vec::new();
    let mut err = Vec::new();

    let outcome = mine_core(
        &repo,
        &make_http(),
        None,
        &no_filter(),
        true,
        false,
        &mut out,
        &mut err,
    )
    .await;
    let code = mine_outcome_code(outcome);

    assert_eq!(code, 1, "401 in json mode must yield non-zero exit");
    let e = output_str(&err);
    assert!(
        e.contains("Token invalid or revoked"),
        "re-auth message must appear on 401 json mode: {e}"
    );
    assert!(
        output_str(&out).is_empty(),
        "stdout must be empty on 401: {}",
        output_str(&out)
    );
}

#[tokio::test]
async fn collect_mine_rows_401_returns_empty_via_unwrap_or_default_seam() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v1/users/42/tasks"))
        .respond_with(ResponseTemplate::new(401).set_body_string("unauthorized"))
        .expect(1)
        .mount(&server)
        .await;

    let inst = Instance {
        name: "tui-401".to_owned(),
        base_url: server.uri(),
        email: "x@x.com".to_owned(),
        token: "bad-token".to_owned(),
        user_id: Some(42),
    };
    let rows = mine_rows_of(
        &collect_mine_task_lists(&[inst], &make_http()).await,
        &crate::board::BoardMapping::default(),
    );

    assert!(
        rows.is_empty(),
        "a 401 task list must yield empty rows (TUI non-breaking seam)"
    );
}

#[tokio::test]
async fn comment_core_unresolvable_branch_returns_exit2_without_write() {
    let server = MockServer::start().await;

    let inst = comment_inst(&server.uri());
    let client = ActiveCollabClient::new(inst.clone(), make_http());
    let mut out = Vec::new();
    let mut err = Vec::new();

    let code = comment_core(
        None,
        Some("main"),
        "some body",
        false,
        &[],
        &UploadReporter::silent(),
        &inst,
        &client,
        false,
        &mut out,
        &mut err,
    )
    .await;

    assert_eq!(code, 2, "non-task branch must return exit 2");
    let e = output_str(&err);
    assert!(
        e.contains("main"),
        "error must mention the branch name: {e}"
    );
    assert!(
        output_str(&out).is_empty(),
        "stdout must be empty when branch unresolvable"
    );
}

#[tokio::test]
async fn comment_core_http_4xx_returns_nonzero_without_success_line() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/v1/comments/task/75346"))
        .respond_with(ResponseTemplate::new(403).set_body_string("forbidden"))
        .expect(1)
        .mount(&server)
        .await;

    let inst = comment_inst(&server.uri());
    let client = ActiveCollabClient::new(inst.clone(), make_http());
    let mut out = Vec::new();
    let mut err = Vec::new();

    let code = comment_core(
        Some("524/75346"),
        None,
        "body text",
        false,
        &[],
        &UploadReporter::silent(),
        &inst,
        &client,
        false,
        &mut out,
        &mut err,
    )
    .await;

    server.verify().await;
    assert_ne!(code, 0, "HTTP 4xx must not return exit 0");
    assert!(
        !output_str(&out).contains("posted"),
        "success line must not appear on HTTP error"
    );
    assert!(
        output_str(&err).contains("403"),
        "stderr must mention the HTTP status: {}",
        output_str(&err)
    );
}

#[tokio::test]
async fn comment_core_http_failure_with_json_flag_emits_error_object() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/v1/comments/task/75346"))
        .respond_with(ResponseTemplate::new(500).set_body_string("server error"))
        .expect(1)
        .mount(&server)
        .await;

    let inst = comment_inst(&server.uri());
    let client = ActiveCollabClient::new(inst.clone(), make_http());
    let mut out = Vec::new();
    let mut err = Vec::new();

    let code = comment_core(
        Some("524/75346"),
        None,
        "body text",
        false,
        &[],
        &UploadReporter::silent(),
        &inst,
        &client,
        true,
        &mut out,
        &mut err,
    )
    .await;

    server.verify().await;
    assert_ne!(code, 0, "HTTP 5xx with --json must not return exit 0");
    let s = output_str(&out);
    let trimmed = s.trim_end_matches('\n');
    let obj: serde_json::Value =
        serde_json::from_str(trimmed).expect("stdout must be valid JSON on --json failure");
    assert_eq!(obj["ok"], false, "ok must be false on failure");
    assert!(
        obj.get("error").is_some(),
        "error field must be present: {obj}"
    );
}

// get/current 401 → re-auth message, non-zero exit, no "task not found"
#[tokio::test]
async fn do_get_task_401_prints_reauth_message_and_returns_nonzero() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v1/projects/5/tasks/10"))
        .respond_with(ResponseTemplate::new(401).set_body_string("unauthorized"))
        .expect(1)
        .mount(&server)
        .await;

    let (_dir, store) = make_store();
    let cache = TaskCache::new(store.conn());
    let inst = make_inst(&server.uri());
    let client = ActiveCollabClient::new(inst.clone(), make_http());
    let mut out = Vec::new();
    let mut err = Vec::new();

    let code = do_get_task(
        &inst,
        &cache,
        &client,
        5,
        10,
        &default_flags(),
        &mut out,
        &mut err,
    )
    .await;

    server.verify().await;
    assert_ne!(code, 0, "HTTP 401 must return a non-zero exit code");
    let e = output_str(&err);
    assert!(
        e.contains("ac setup add"),
        "re-auth message must mention 'ac setup add': {e}"
    );
    assert!(
        !e.contains("task not found"),
        "must NOT print 'task not found' for 401: {e}"
    );
}

// load_task 401 writes re-auth message to the err writer
#[tokio::test]
async fn load_task_401_writes_reauth_to_err_and_returns_none() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v1/projects/10/tasks/99"))
        .respond_with(ResponseTemplate::new(401).set_body_string("unauthorized"))
        .expect(1)
        .mount(&server)
        .await;

    let (_dir, store) = make_store();
    let cache = TaskCache::new(store.conn());
    let inst = Instance {
        name: "inst".to_owned(),
        base_url: server.uri(),
        email: "x@x.com".to_owned(),
        token: "tok".to_owned(),
        user_id: None,
    };
    let client = ActiveCollabClient::new(inst, make_http());
    let mut err = Vec::new();

    let result = load_task(&cache, &client, "inst", 10, 99, false, false, &mut err).await;

    server.verify().await;
    assert!(result.is_none(), "401 must return None");
    let e = output_str(&err);
    assert!(
        e.contains("ac setup add"),
        "re-auth message must mention 'ac setup add': {e}"
    );
    assert!(
        !e.contains("task not found"),
        "must NOT print 'task not found' for 401: {e}"
    );
}

// comment 401 → re-auth message, non-zero exit
#[tokio::test]
async fn comment_core_401_prints_reauth_message_and_returns_nonzero() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/v1/comments/task/75346"))
        .respond_with(ResponseTemplate::new(401).set_body_string("unauthorized"))
        .expect(1)
        .mount(&server)
        .await;

    let inst = comment_inst(&server.uri());
    let client = ActiveCollabClient::new(inst.clone(), make_http());
    let mut out = Vec::new();
    let mut err = Vec::new();

    let code = comment_core(
        Some("524/75346"),
        None,
        "some body",
        false,
        &[],
        &UploadReporter::silent(),
        &inst,
        &client,
        false,
        &mut out,
        &mut err,
    )
    .await;

    server.verify().await;
    assert_ne!(code, 0, "HTTP 401 must return non-zero exit");
    let e = output_str(&err);
    assert!(
        e.contains("ac setup add"),
        "re-auth message must mention 'ac setup add': {e}"
    );
    assert!(
        !output_str(&out).contains("ok"),
        "success marker must not appear on 401: {}",
        output_str(&out)
    );
}

// comment 401 with --json → failure shape (no "ok": true)
#[tokio::test]
async fn comment_core_401_json_emits_failure_shape_without_ok_true() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/v1/comments/task/75346"))
        .respond_with(ResponseTemplate::new(401).set_body_string("unauthorized"))
        .expect(1)
        .mount(&server)
        .await;

    let inst = comment_inst(&server.uri());
    let client = ActiveCollabClient::new(inst.clone(), make_http());
    let mut out = Vec::new();
    let mut err = Vec::new();

    let code = comment_core(
        Some("524/75346"),
        None,
        "some body",
        false,
        &[],
        &UploadReporter::silent(),
        &inst,
        &client,
        true,
        &mut out,
        &mut err,
    )
    .await;

    server.verify().await;
    assert_ne!(code, 0, "HTTP 401 with --json must return non-zero");
    let s = output_str(&out);
    let trimmed = s.trim_end_matches('\n');
    let obj: serde_json::Value =
        serde_json::from_str(trimmed).expect("stdout must be valid JSON with --json");
    assert_eq!(obj["ok"], false, "ok must be false on 401");
    assert!(
        obj.get("error").is_some(),
        "error field must be present: {obj}"
    );
    let error_str = obj["error"].as_str().unwrap_or("");
    assert!(
        error_str.contains("ac setup add"),
        "error message must contain re-auth hint: {error_str}"
    );
}

// non-401 errors (404/500) keep existing output, no re-auth message
#[tokio::test]
async fn do_get_task_404_prints_not_found_without_reauth_message() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v1/projects/5/tasks/10"))
        .respond_with(ResponseTemplate::new(404).set_body_string("not found"))
        .expect(1)
        .mount(&server)
        .await;

    let (_dir, store) = make_store();
    let cache = TaskCache::new(store.conn());
    let inst = make_inst(&server.uri());
    let client = ActiveCollabClient::new(inst.clone(), make_http());
    let mut out = Vec::new();
    let mut err = Vec::new();

    let code = do_get_task(
        &inst,
        &cache,
        &client,
        5,
        10,
        &default_flags(),
        &mut out,
        &mut err,
    )
    .await;

    server.verify().await;
    assert_ne!(code, 0, "HTTP 404 must return non-zero");
    let e = output_str(&err);
    assert!(
        e.contains("404"),
        "existing 404 message must still appear: {e}"
    );
    assert!(
        !e.contains("ac setup add"),
        "re-auth message must NOT appear for 404: {e}"
    );
}

#[tokio::test]
async fn comment_core_404_keeps_existing_output_without_reauth_message() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/v1/comments/task/75346"))
        .respond_with(ResponseTemplate::new(404).set_body_string("not found"))
        .expect(1)
        .mount(&server)
        .await;

    let inst = comment_inst(&server.uri());
    let client = ActiveCollabClient::new(inst.clone(), make_http());
    let mut out = Vec::new();
    let mut err = Vec::new();

    let code = comment_core(
        Some("524/75346"),
        None,
        "some body",
        false,
        &[],
        &UploadReporter::silent(),
        &inst,
        &client,
        false,
        &mut out,
        &mut err,
    )
    .await;

    server.verify().await;
    assert_ne!(code, 0, "HTTP 404 must return non-zero");
    let e = output_str(&err);
    assert!(
        e.contains("404"),
        "existing HTTP status must still appear: {e}"
    );
    assert!(
        !e.contains("ac setup add"),
        "re-auth message must NOT appear for 404: {e}"
    );
}

// With --html, the posted body equals the caller's input
// byte for byte — no escaping, no paragraph wrapping — reaching the server
// through the same client.create_comment seam the TUI uses.
#[tokio::test]
async fn comment_core_html_flag_posts_body_verbatim() {
    let cases = [
        "<p><strong>H</strong></p><p>&nbsp;</p>",
        "line one\nline two",
        "<p>unclosed",
        "a < b & c",
        "<hr>",
        "<script>x</script>",
    ];

    for (i, body) in cases.iter().enumerate() {
        let server = MockServer::start().await;
        let task_id = 75346 + i as i64;
        Mock::given(method("POST"))
            .and(path(format!("/api/v1/comments/task/{task_id}")))
            .and(body_json(serde_json::json!({ "body": body })))
            .and(header("x-angie-authapitoken", "tok-comment"))
            .respond_with(ResponseTemplate::new(200).set_body_json(comment_response(1)))
            .expect(1)
            .mount(&server)
            .await;

        let inst = comment_inst(&server.uri());
        let client = ActiveCollabClient::new(inst.clone(), make_http());
        let mut out = Vec::new();
        let mut err = Vec::new();

        let code = comment_core(
            Some(&format!("524/{task_id}")),
            None,
            body,
            true,
            &[],
            &UploadReporter::silent(),
            &inst,
            &client,
            false,
            &mut out,
            &mut err,
        )
        .await;

        server.verify().await;
        assert_eq!(code, 0, "case {i} ({body:?}) err: {}", output_str(&err));
    }
}

// An empty or whitespace-only body under --html still exits
// 2 with the existing message and sends no request — the html flag changes
// encoding, never the empty-body guard.
#[tokio::test]
async fn comment_core_html_flag_whitespace_only_body_returns_exit2() {
    let bodies = ["", "   ", "\n\n", "\u{00A0}"];

    for body in bodies {
        let server = MockServer::start().await;
        // No mock mounted — any POST would fail the test via unexpected request.

        let inst = comment_inst(&server.uri());
        let client = ActiveCollabClient::new(inst.clone(), make_http());
        let mut out = Vec::new();
        let mut err = Vec::new();

        let code = comment_core(
            Some("524/75346"),
            None,
            body,
            true,
            &[],
            &UploadReporter::silent(),
            &inst,
            &client,
            false,
            &mut out,
            &mut err,
        )
        .await;

        assert_eq!(code, 2, "body {body:?} must return exit code 2");
        assert!(output_str(&err).contains("no comment body"));
        assert!(
            server.received_requests().await.unwrap().is_empty(),
            "body {body:?} must send no request"
        );
    }
}

// A markup-only body such as `<p></p>` is accepted under --html
// (owner decision) — the empty-body guard stays `str::trim`, which does not
// treat markup as blank.
#[tokio::test]
async fn comment_core_html_flag_markup_only_body_is_posted() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/v1/comments/task/75346"))
        .and(body_json(serde_json::json!({ "body": "<p></p>" })))
        .respond_with(ResponseTemplate::new(200).set_body_json(comment_response(1)))
        .expect(1)
        .mount(&server)
        .await;

    let inst = comment_inst(&server.uri());
    let client = ActiveCollabClient::new(inst.clone(), make_http());
    let mut out = Vec::new();
    let mut err = Vec::new();

    let code = comment_core(
        Some("524/75346"),
        None,
        "<p></p>",
        true,
        &[],
        &UploadReporter::silent(),
        &inst,
        &client,
        false,
        &mut out,
        &mut err,
    )
    .await;

    server.verify().await;
    assert_eq!(code, 0, "err: {}", output_str(&err));
}

// --html changes only the posted body, never the --json
// output shape, the HTTP-4xx failure path or the 401 re-auth message.
#[tokio::test]
async fn comment_core_html_flag_json_output_is_unchanged() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/v1/comments/task/75346"))
        .respond_with(ResponseTemplate::new(200).set_body_json(comment_response(123)))
        .mount(&server)
        .await;

    let inst = comment_inst(&server.uri());
    let client = ActiveCollabClient::new(inst.clone(), make_http());
    let mut out = Vec::new();
    let mut err = Vec::new();

    let code = comment_core(
        Some("524/75346"),
        None,
        "<p>ok</p>",
        true,
        &[],
        &UploadReporter::silent(),
        &inst,
        &client,
        true,
        &mut out,
        &mut err,
    )
    .await;

    assert_eq!(code, 0, "err: {}", output_str(&err));
    let s = output_str(&out);
    let trimmed = s.trim_end_matches('\n');
    assert!(
        !trimmed.contains('\n'),
        "json output must be a single line: {s:?}"
    );
    let obj: serde_json::Value = serde_json::from_str(trimmed).expect("stdout must be valid JSON");
    assert_eq!(obj["ok"], true, "ok must be true");
    assert_eq!(obj["comment_id"], 123);
    assert_eq!(obj["task_id"], 75346);
    assert_eq!(obj["project_id"], 524);
}

#[tokio::test]
async fn comment_core_html_flag_http_4xx_returns_nonzero() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/v1/comments/task/75346"))
        .respond_with(ResponseTemplate::new(403).set_body_string("forbidden"))
        .expect(1)
        .mount(&server)
        .await;

    let inst = comment_inst(&server.uri());
    let client = ActiveCollabClient::new(inst.clone(), make_http());
    let mut out = Vec::new();
    let mut err = Vec::new();

    let code = comment_core(
        Some("524/75346"),
        None,
        "<p>body</p>",
        true,
        &[],
        &UploadReporter::silent(),
        &inst,
        &client,
        false,
        &mut out,
        &mut err,
    )
    .await;

    server.verify().await;
    assert_ne!(code, 0, "HTTP 4xx must not return exit 0");
    assert!(
        !output_str(&out).contains("posted"),
        "success line must not appear on HTTP error"
    );
}

#[tokio::test]
async fn comment_core_html_flag_401_prints_reauth_message() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/v1/comments/task/75346"))
        .respond_with(ResponseTemplate::new(401).set_body_string("unauthorized"))
        .expect(1)
        .mount(&server)
        .await;

    let inst = comment_inst(&server.uri());
    let client = ActiveCollabClient::new(inst.clone(), make_http());
    let mut out = Vec::new();
    let mut err = Vec::new();

    let code = comment_core(
        Some("524/75346"),
        None,
        "<p>body</p>",
        true,
        &[],
        &UploadReporter::silent(),
        &inst,
        &client,
        false,
        &mut out,
        &mut err,
    )
    .await;

    server.verify().await;
    assert_ne!(code, 0, "HTTP 401 must return non-zero exit");
    let e = output_str(&err);
    assert!(
        e.contains("ac setup add"),
        "re-auth message must mention 'ac setup add': {e}"
    );
    assert!(
        !output_str(&out).contains("ok"),
        "success marker must not appear on 401: {}",
        output_str(&out)
    );
}

// i18n — message resolves through t(); pt-BR maps to translated string
#[test]
fn reauth_message_resolves_in_pt_br() {
    let _guard = LANG_MUTEX.lock().unwrap();
    set_language("pt_BR");
    let msg = crate::i18n::t("Token invalid or revoked — run `ac setup add` to re-authenticate.");
    set_language("en");
    drop(_guard);

    assert!(
        msg.contains("reautenticar"),
        "pt-BR translation must contain 'reautenticar': {msg}"
    );
    assert!(
        msg.contains("inválido"),
        "pt-BR translation must contain 'inválido': {msg}"
    );
}

#[test]
fn reauth_message_english_key_is_identity() {
    let _guard = LANG_MUTEX.lock().unwrap();
    set_language("en");
    let msg = crate::i18n::t("Token invalid or revoked — run `ac setup add` to re-authenticate.");
    drop(_guard);

    assert_eq!(
        msg, "Token invalid or revoked — run `ac setup add` to re-authenticate.",
        "English key must be returned as-is (identity)"
    );
}

fn job_type_response(id: i64, name: &str, is_default: bool) -> serde_json::Value {
    serde_json::json!({ "id": id, "name": name, "is_default": is_default })
}

fn time_record_response(id: i64) -> serde_json::Value {
    serde_json::json!({ "id": id })
}

async fn mount_job_types(server: &MockServer, types: serde_json::Value) {
    Mock::given(method("GET"))
        .and(path("/api/v1/job-types"))
        .respond_with(ResponseTemplate::new(200).set_body_json(types))
        .mount(server)
        .await;
}

#[tokio::test]
async fn time_log_core_explicit_date_and_default_job_type_posts_and_returns_0() {
    let server = MockServer::start().await;
    mount_job_types(
        &server,
        serde_json::json!([job_type_response(7, "Development", true)]),
    )
    .await;
    Mock::given(method("POST"))
        .and(path("/api/v1/projects/524/time-records"))
        .and(body_json(serde_json::json!({
            "task_id": 75346,
            "value": 1.5,
            "record_date": "2026-01-15",
            "job_type_id": 7,
        })))
        .respond_with(ResponseTemplate::new(200).set_body_json(time_record_response(901)))
        .expect(1)
        .mount(&server)
        .await;

    let inst = comment_inst(&server.uri());
    let client = ActiveCollabClient::new(inst.clone(), make_http());
    let mut out = Vec::new();
    let mut err = Vec::new();

    let code = time_log_core(
        Some("524/75346"),
        None,
        1.5,
        Some("2026-01-15"),
        None,
        None,
        &client,
        false,
        &mut out,
        &mut err,
    )
    .await;

    server.verify().await;
    assert_eq!(code, 0, "err: {}", output_str(&err));
    let s = output_str(&out);
    assert!(
        s.contains("901"),
        "confirmation must contain record id: {s}"
    );
    assert!(
        s.contains("75346"),
        "confirmation must contain task_id: {s}"
    );
    assert!(
        s.contains("524"),
        "confirmation must contain project_id: {s}"
    );
}

#[tokio::test]
async fn time_log_core_summary_is_included_in_posted_body() {
    let server = MockServer::start().await;
    mount_job_types(
        &server,
        serde_json::json!([job_type_response(7, "Development", true)]),
    )
    .await;
    Mock::given(method("POST"))
        .and(path("/api/v1/projects/524/time-records"))
        .and(body_json(serde_json::json!({
            "task_id": 75346,
            "value": 2.0,
            "record_date": "2026-01-15",
            "job_type_id": 7,
            "summary": "Deploy em homolog.",
        })))
        .respond_with(ResponseTemplate::new(200).set_body_json(time_record_response(902)))
        .expect(1)
        .mount(&server)
        .await;

    let inst = comment_inst(&server.uri());
    let client = ActiveCollabClient::new(inst.clone(), make_http());
    let mut out = Vec::new();
    let mut err = Vec::new();

    let code = time_log_core(
        Some("524/75346"),
        None,
        2.0,
        Some("2026-01-15"),
        Some("Deploy em homolog."),
        None,
        &client,
        false,
        &mut out,
        &mut err,
    )
    .await;

    server.verify().await;
    assert_eq!(code, 0, "err: {}", output_str(&err));
}

#[tokio::test]
async fn time_log_core_job_type_override_matched_by_name_case_insensitive() {
    let server = MockServer::start().await;
    mount_job_types(
        &server,
        serde_json::json!([
            job_type_response(7, "Development", true),
            job_type_response(9, "Design", false),
        ]),
    )
    .await;
    Mock::given(method("POST"))
        .and(path("/api/v1/projects/524/time-records"))
        .and(body_json(serde_json::json!({
            "task_id": 75346,
            "value": 1.0,
            "record_date": "2026-01-15",
            "job_type_id": 9,
        })))
        .respond_with(ResponseTemplate::new(200).set_body_json(time_record_response(903)))
        .expect(1)
        .mount(&server)
        .await;

    let inst = comment_inst(&server.uri());
    let client = ActiveCollabClient::new(inst.clone(), make_http());
    let mut out = Vec::new();
    let mut err = Vec::new();

    let code = time_log_core(
        Some("524/75346"),
        None,
        1.0,
        Some("2026-01-15"),
        None,
        Some("design"),
        &client,
        false,
        &mut out,
        &mut err,
    )
    .await;

    server.verify().await;
    assert_eq!(code, 0, "err: {}", output_str(&err));
}

#[tokio::test]
async fn time_log_core_job_type_override_matched_by_id() {
    let server = MockServer::start().await;
    mount_job_types(
        &server,
        serde_json::json!([
            job_type_response(7, "Development", true),
            job_type_response(9, "Design", false),
        ]),
    )
    .await;
    Mock::given(method("POST"))
        .and(path("/api/v1/projects/524/time-records"))
        .and(body_json(serde_json::json!({
            "task_id": 75346,
            "value": 1.0,
            "record_date": "2026-01-15",
            "job_type_id": 9,
        })))
        .respond_with(ResponseTemplate::new(200).set_body_json(time_record_response(904)))
        .expect(1)
        .mount(&server)
        .await;

    let inst = comment_inst(&server.uri());
    let client = ActiveCollabClient::new(inst.clone(), make_http());
    let mut out = Vec::new();
    let mut err = Vec::new();

    let code = time_log_core(
        Some("524/75346"),
        None,
        1.0,
        Some("2026-01-15"),
        None,
        Some("9"),
        &client,
        false,
        &mut out,
        &mut err,
    )
    .await;

    server.verify().await;
    assert_eq!(code, 0, "err: {}", output_str(&err));
}

#[tokio::test]
async fn time_log_core_no_job_types_available_errors_without_posting_time_record() {
    let server = MockServer::start().await;
    mount_job_types(&server, serde_json::json!([])).await;
    // No POST mock — a create_time_record call would fail the test via an unexpected request.

    let inst = comment_inst(&server.uri());
    let client = ActiveCollabClient::new(inst.clone(), make_http());
    let mut out = Vec::new();
    let mut err = Vec::new();

    let code = time_log_core(
        Some("524/75346"),
        None,
        1.0,
        Some("2026-01-15"),
        None,
        None,
        &client,
        false,
        &mut out,
        &mut err,
    )
    .await;

    assert_ne!(code, 0, "no resolvable job type must not return exit 0");
    assert!(
        output_str(&err).contains("job type"),
        "error must mention job type: {}",
        output_str(&err)
    );
}

#[tokio::test]
async fn time_log_core_nonpositive_hours_returns_exit2_without_network_call() {
    // No mocks configured at all — any HTTP call fails the test via connection refused
    // to an unreachable address, but the point is time_log_core must never attempt one.
    let inst = comment_inst("http://127.0.0.1:1");
    let client = ActiveCollabClient::new(inst.clone(), make_http());
    let mut out = Vec::new();
    let mut err = Vec::new();

    let code = time_log_core(
        Some("524/75346"),
        None,
        0.0,
        None,
        None,
        None,
        &client,
        false,
        &mut out,
        &mut err,
    )
    .await;

    assert_eq!(code, 2, "non-positive hours must return exit code 2");
    assert!(output_str(&err).contains("positive"));
    assert!(output_str(&out).is_empty());
}

#[tokio::test]
async fn time_log_core_json_flag_stdout_is_exact_minified_result_line() {
    let server = MockServer::start().await;
    mount_job_types(
        &server,
        serde_json::json!([job_type_response(7, "Development", true)]),
    )
    .await;
    Mock::given(method("POST"))
        .and(path("/api/v1/projects/524/time-records"))
        .respond_with(ResponseTemplate::new(200).set_body_json(time_record_response(905)))
        .mount(&server)
        .await;

    let inst = comment_inst(&server.uri());
    let client = ActiveCollabClient::new(inst.clone(), make_http());
    let mut out = Vec::new();
    let mut err = Vec::new();

    let code = time_log_core(
        Some("524/75346"),
        None,
        1.5,
        Some("2026-01-15"),
        None,
        None,
        &client,
        true,
        &mut out,
        &mut err,
    )
    .await;

    assert_eq!(code, 0, "err: {}", output_str(&err));
    let s = output_str(&out);
    let trimmed = s.trim_end_matches('\n');
    assert!(
        !trimmed.contains('\n'),
        "json output must be a single line: {s:?}"
    );
    let obj: serde_json::Value = serde_json::from_str(trimmed).expect("stdout must be valid JSON");
    assert_eq!(obj["ok"], true);
    assert_eq!(obj["time_record_id"], 905);
    assert_eq!(obj["task_id"], 75346);
    assert_eq!(obj["project_id"], 524);
    assert_eq!(obj["hours"], 1.5);
}

#[tokio::test]
async fn time_log_core_401_prints_reauth_message_and_returns_nonzero() {
    let server = MockServer::start().await;
    mount_job_types(
        &server,
        serde_json::json!([job_type_response(7, "Development", true)]),
    )
    .await;
    Mock::given(method("POST"))
        .and(path("/api/v1/projects/524/time-records"))
        .respond_with(ResponseTemplate::new(401))
        .expect(1)
        .mount(&server)
        .await;

    let inst = comment_inst(&server.uri());
    let client = ActiveCollabClient::new(inst.clone(), make_http());
    let mut out = Vec::new();
    let mut err = Vec::new();

    let code = time_log_core(
        Some("524/75346"),
        None,
        1.0,
        Some("2026-01-15"),
        None,
        None,
        &client,
        false,
        &mut out,
        &mut err,
    )
    .await;

    server.verify().await;
    assert_ne!(code, 0);
    assert!(output_str(&err).contains("ac setup add"));
}

#[tokio::test]
async fn time_log_core_http_failure_with_json_flag_emits_error_object() {
    let server = MockServer::start().await;
    mount_job_types(
        &server,
        serde_json::json!([job_type_response(7, "Development", true)]),
    )
    .await;
    Mock::given(method("POST"))
        .and(path("/api/v1/projects/524/time-records"))
        .respond_with(ResponseTemplate::new(500).set_body_string("server error"))
        .expect(1)
        .mount(&server)
        .await;

    let inst = comment_inst(&server.uri());
    let client = ActiveCollabClient::new(inst.clone(), make_http());
    let mut out = Vec::new();
    let mut err = Vec::new();

    let code = time_log_core(
        Some("524/75346"),
        None,
        1.0,
        Some("2026-01-15"),
        None,
        None,
        &client,
        true,
        &mut out,
        &mut err,
    )
    .await;

    server.verify().await;
    assert_ne!(code, 0);
    let s = output_str(&out);
    let trimmed = s.trim_end_matches('\n');
    let obj: serde_json::Value =
        serde_json::from_str(trimmed).expect("stdout must be valid JSON on --json failure");
    assert_eq!(obj["ok"], false);
    assert!(obj.get("error").is_some());
}

fn task_write_response(id: i64) -> serde_json::Value {
    serde_json::json!({ "id": id })
}

fn user_directory_response(id: i64, display_name: &str) -> serde_json::Value {
    serde_json::json!({
        "id": id,
        "display_name": display_name,
        "first_name": null,
        "last_name": null,
        "email": format!("user{id}@example.com"),
    })
}

#[tokio::test]
async fn task_set_core_status_done_puts_to_complete_endpoint() {
    let server = MockServer::start().await;
    Mock::given(method("PUT"))
        .and(path("/api/v1/complete/task/75346"))
        .respond_with(ResponseTemplate::new(200).set_body_json(task_write_response(75346)))
        .expect(1)
        .mount(&server)
        .await;

    let inst = comment_inst(&server.uri());
    let client = ActiveCollabClient::new(inst.clone(), make_http());
    let mut out = Vec::new();
    let mut err = Vec::new();

    let code = task_set_core(
        Some("524/75346"),
        None,
        Some("done"),
        None,
        None,
        None,
        &client,
        false,
        &mut out,
        &mut err,
    )
    .await;

    server.verify().await;
    assert_eq!(code, 0, "err: {}", output_str(&err));
}

#[tokio::test]
async fn task_set_core_status_open_puts_to_open_endpoint() {
    let server = MockServer::start().await;
    Mock::given(method("PUT"))
        .and(path("/api/v1/open/task/75346"))
        .respond_with(ResponseTemplate::new(200).set_body_json(task_write_response(75346)))
        .expect(1)
        .mount(&server)
        .await;

    let inst = comment_inst(&server.uri());
    let client = ActiveCollabClient::new(inst.clone(), make_http());
    let mut out = Vec::new();
    let mut err = Vec::new();

    let code = task_set_core(
        Some("524/75346"),
        None,
        Some("open"),
        None,
        None,
        None,
        &client,
        false,
        &mut out,
        &mut err,
    )
    .await;

    server.verify().await;
    assert_eq!(code, 0, "err: {}", output_str(&err));
}

#[tokio::test]
async fn task_set_core_numeric_assignee_updates_task_without_directory_fetch() {
    let server = MockServer::start().await;
    // No /api/v1/users mock — an all-digits assignee must never fetch the directory.
    Mock::given(method("PUT"))
        .and(path("/api/v1/projects/524/tasks/75346"))
        .and(body_json(serde_json::json!({ "assignee_id": 9 })))
        .respond_with(ResponseTemplate::new(200).set_body_json(task_write_response(75346)))
        .expect(1)
        .mount(&server)
        .await;

    let inst = comment_inst(&server.uri());
    let client = ActiveCollabClient::new(inst.clone(), make_http());
    let mut out = Vec::new();
    let mut err = Vec::new();

    let code = task_set_core(
        Some("524/75346"),
        None,
        None,
        Some("9"),
        None,
        None,
        &client,
        false,
        &mut out,
        &mut err,
    )
    .await;

    server.verify().await;
    assert_eq!(code, 0, "err: {}", output_str(&err));
}

#[tokio::test]
async fn task_set_core_named_assignee_resolves_via_user_directory() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v1/users"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!([
            user_directory_response(9, "Alice Smith"),
            user_directory_response(10, "Bob Jones"),
        ])))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("PUT"))
        .and(path("/api/v1/projects/524/tasks/75346"))
        .and(body_json(serde_json::json!({ "assignee_id": 9 })))
        .respond_with(ResponseTemplate::new(200).set_body_json(task_write_response(75346)))
        .expect(1)
        .mount(&server)
        .await;

    let inst = comment_inst(&server.uri());
    let client = ActiveCollabClient::new(inst.clone(), make_http());
    let mut out = Vec::new();
    let mut err = Vec::new();

    let code = task_set_core(
        Some("524/75346"),
        None,
        None,
        Some("alice smith"),
        None,
        None,
        &client,
        false,
        &mut out,
        &mut err,
    )
    .await;

    server.verify().await;
    assert_eq!(code, 0, "err: {}", output_str(&err));
}

#[tokio::test]
async fn task_set_core_estimate_only_updates_task_with_estimate_body() {
    let server = MockServer::start().await;
    Mock::given(method("PUT"))
        .and(path("/api/v1/projects/524/tasks/75346"))
        .and(body_json(serde_json::json!({ "estimate": 8.0 })))
        .respond_with(ResponseTemplate::new(200).set_body_json(task_write_response(75346)))
        .expect(1)
        .mount(&server)
        .await;

    let inst = comment_inst(&server.uri());
    let client = ActiveCollabClient::new(inst.clone(), make_http());
    let mut out = Vec::new();
    let mut err = Vec::new();

    let code = task_set_core(
        Some("524/75346"),
        None,
        None,
        None,
        Some(8.0),
        None,
        &client,
        false,
        &mut out,
        &mut err,
    )
    .await;

    server.verify().await;
    assert_eq!(code, 0, "err: {}", output_str(&err));
}

#[tokio::test]
async fn task_set_core_combined_fields_issues_both_writes() {
    let server = MockServer::start().await;
    Mock::given(method("PUT"))
        .and(path("/api/v1/complete/task/75346"))
        .respond_with(ResponseTemplate::new(200).set_body_json(task_write_response(75346)))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("PUT"))
        .and(path("/api/v1/projects/524/tasks/75346"))
        .and(body_json(
            serde_json::json!({ "assignee_id": 9, "estimate": 8.0 }),
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(task_write_response(75346)))
        .expect(1)
        .mount(&server)
        .await;

    let inst = comment_inst(&server.uri());
    let client = ActiveCollabClient::new(inst.clone(), make_http());
    let mut out = Vec::new();
    let mut err = Vec::new();

    let code = task_set_core(
        Some("524/75346"),
        None,
        Some("completed"),
        Some("9"),
        Some(8.0),
        None,
        &client,
        true,
        &mut out,
        &mut err,
    )
    .await;

    server.verify().await;
    assert_eq!(code, 0, "err: {}", output_str(&err));
    let s = output_str(&out);
    let trimmed = s.trim_end_matches('\n');
    let obj: serde_json::Value = serde_json::from_str(trimmed).expect("stdout must be valid JSON");
    assert_eq!(obj["ok"], true);
    assert_eq!(obj["status"], "completed");
    assert_eq!(obj["assignee_id"], 9);
    assert_eq!(obj["estimate"], 8.0);
}

#[tokio::test]
async fn task_set_core_no_field_given_returns_exit2_without_network_call() {
    let inst = comment_inst("http://127.0.0.1:1");
    let client = ActiveCollabClient::new(inst.clone(), make_http());
    let mut out = Vec::new();
    let mut err = Vec::new();

    let code = task_set_core(
        Some("524/75346"),
        None,
        None,
        None,
        None,
        None,
        &client,
        false,
        &mut out,
        &mut err,
    )
    .await;

    assert_eq!(code, 2, "no field given must return exit code 2");
    assert!(output_str(&err).contains("--status"));
    assert!(output_str(&err).contains("--list"));
    assert!(output_str(&out).is_empty());
}

#[tokio::test]
async fn task_set_core_invalid_status_returns_exit2_without_network_call() {
    let inst = comment_inst("http://127.0.0.1:1");
    let client = ActiveCollabClient::new(inst.clone(), make_http());
    let mut out = Vec::new();
    let mut err = Vec::new();

    let code = task_set_core(
        Some("524/75346"),
        None,
        Some("frozen"),
        None,
        None,
        None,
        &client,
        false,
        &mut out,
        &mut err,
    )
    .await;

    assert_eq!(code, 2, "invalid --status must return exit code 2");
    assert!(output_str(&err).contains("--status"));
}

#[tokio::test]
async fn task_set_core_unknown_assignee_name_returns_exit2_without_update() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v1/users"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!([
            user_directory_response(9, "Alice Smith"),
        ])))
        .mount(&server)
        .await;
    // No PUT mock — an unresolved assignee must never reach update_task.

    let inst = comment_inst(&server.uri());
    let client = ActiveCollabClient::new(inst.clone(), make_http());
    let mut out = Vec::new();
    let mut err = Vec::new();

    let code = task_set_core(
        Some("524/75346"),
        None,
        None,
        Some("nobody"),
        None,
        None,
        &client,
        false,
        &mut out,
        &mut err,
    )
    .await;

    assert_eq!(code, 2, "unresolved assignee name must return exit code 2");
    assert!(output_str(&err).contains("nobody"));
}

#[tokio::test]
async fn task_set_core_negative_estimate_returns_exit2_without_network_call() {
    let inst = comment_inst("http://127.0.0.1:1");
    let client = ActiveCollabClient::new(inst.clone(), make_http());
    let mut out = Vec::new();
    let mut err = Vec::new();

    let code = task_set_core(
        Some("524/75346"),
        None,
        None,
        None,
        Some(-1.0),
        None,
        &client,
        false,
        &mut out,
        &mut err,
    )
    .await;

    assert_eq!(code, 2, "negative estimate must return exit code 2");
}

struct CoreRun {
    code: i32,
    out: String,
    err: String,
    requests: usize,
}

/// Runs `f` to completion in English: the lock keeps tests that switch language
/// from interleaving, and the guard lives outside the async body.
fn run_in_english<F: std::future::Future<Output = CoreRun>>(f: F) -> CoreRun {
    let _guard = LANG_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
    set_language("en");
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(f)
}

async fn run_time_log_against_mock(hours: f64, json: bool) -> CoreRun {
    let server = MockServer::start().await;
    mount_job_types(
        &server,
        serde_json::json!([job_type_response(7, "Development", true)]),
    )
    .await;
    Mock::given(method("POST"))
        .and(path("/api/v1/projects/524/time-records"))
        .respond_with(ResponseTemplate::new(200).set_body_json(time_record_response(901)))
        .mount(&server)
        .await;
    let client = ActiveCollabClient::new(comment_inst(&server.uri()), make_http());
    let mut out = Vec::new();
    let mut err = Vec::new();

    let code = time_log_core(
        Some("524/75346"),
        None,
        hours,
        Some("2026-01-15"),
        None,
        None,
        &client,
        json,
        &mut out,
        &mut err,
    )
    .await;

    CoreRun {
        code,
        out: output_str(&out).to_owned(),
        err: output_str(&err).to_owned(),
        requests: server.received_requests().await.unwrap().len(),
    }
}

async fn run_task_set_estimate_against_mock(estimate: f64, json: bool) -> CoreRun {
    let server = MockServer::start().await;
    Mock::given(method("PUT"))
        .and(path("/api/v1/projects/524/tasks/75346"))
        .respond_with(ResponseTemplate::new(200).set_body_json(task_write_response(75346)))
        .mount(&server)
        .await;
    let client = ActiveCollabClient::new(comment_inst(&server.uri()), make_http());
    let mut out = Vec::new();
    let mut err = Vec::new();

    let code = task_set_core(
        Some("524/75346"),
        None,
        None,
        None,
        Some(estimate),
        None,
        &client,
        json,
        &mut out,
        &mut err,
    )
    .await;

    CoreRun {
        code,
        out: output_str(&out).to_owned(),
        err: output_str(&err).to_owned(),
        requests: server.received_requests().await.unwrap().len(),
    }
}

#[test]
fn time_log_core_non_finite_hours_exit_2_without_request_or_stdout() {
    for hours in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        for json in [false, true] {
            let run = run_in_english(run_time_log_against_mock(hours, json));
            assert_eq!(run.code, 2, "hours {hours} json {json}");
            assert_eq!(
                run.err, "hours must be a positive number\n",
                "hours {hours} json {json}"
            );
            assert_eq!(run.out, "", "hours {hours} json {json}");
            assert_eq!(run.requests, 0, "hours {hours} json {json}");
        }
    }
}

#[test]
fn time_log_core_non_finite_boundary_keeps_finite_hours_posting() {
    for hours in [0.25, f64::MAX] {
        let run = run_in_english(run_time_log_against_mock(hours, false));
        assert_eq!(run.code, 0, "hours {hours}: {}", run.err);
        assert_eq!(run.requests, 2, "hours {hours}: job types then the record");
    }
}

#[test]
fn time_log_core_non_finite_boundary_keeps_zero_hours_rejected() {
    let run = run_in_english(run_time_log_against_mock(0.0, false));
    assert_eq!(run.code, 2);
    assert_eq!(run.err, "hours must be a positive number\n");
    assert_eq!(run.requests, 0);
}

#[test]
fn task_set_core_non_finite_estimate_exit_2_without_request_or_stdout() {
    for estimate in [f64::NAN, f64::INFINITY] {
        for json in [false, true] {
            let run = run_in_english(run_task_set_estimate_against_mock(estimate, json));
            assert_eq!(run.code, 2, "estimate {estimate} json {json}");
            assert_eq!(
                run.err, "Error: estimate must be zero or a positive number.\n",
                "estimate {estimate} json {json}"
            );
            assert_eq!(run.out, "", "estimate {estimate} json {json}");
            assert_eq!(run.requests, 0, "estimate {estimate} json {json}");
        }
    }
}

#[test]
fn task_set_core_non_finite_boundary_keeps_zero_estimate_sending_and_negative_rejected() {
    let zero = run_in_english(run_task_set_estimate_against_mock(0.0, false));
    assert_eq!(zero.code, 0, "{}", zero.err);
    assert_eq!(zero.requests, 1);

    let negative = run_in_english(run_task_set_estimate_against_mock(-0.5, false));
    assert_eq!(negative.code, 2);
    assert_eq!(negative.requests, 0);
}

#[tokio::test]
async fn task_set_core_401_prints_reauth_message_and_returns_nonzero() {
    let server = MockServer::start().await;
    Mock::given(method("PUT"))
        .and(path("/api/v1/complete/task/75346"))
        .respond_with(ResponseTemplate::new(401))
        .expect(1)
        .mount(&server)
        .await;

    let inst = comment_inst(&server.uri());
    let client = ActiveCollabClient::new(inst.clone(), make_http());
    let mut out = Vec::new();
    let mut err = Vec::new();

    let code = task_set_core(
        Some("524/75346"),
        None,
        Some("completed"),
        None,
        None,
        None,
        &client,
        false,
        &mut out,
        &mut err,
    )
    .await;

    server.verify().await;
    assert_ne!(code, 0);
    assert!(output_str(&err).contains("ac setup add"));
}

#[tokio::test]
async fn task_set_core_http_failure_with_json_flag_emits_error_object() {
    let server = MockServer::start().await;
    Mock::given(method("PUT"))
        .and(path("/api/v1/complete/task/75346"))
        .respond_with(ResponseTemplate::new(500).set_body_string("server error"))
        .expect(1)
        .mount(&server)
        .await;

    let inst = comment_inst(&server.uri());
    let client = ActiveCollabClient::new(inst.clone(), make_http());
    let mut out = Vec::new();
    let mut err = Vec::new();

    let code = task_set_core(
        Some("524/75346"),
        None,
        Some("completed"),
        None,
        None,
        None,
        &client,
        true,
        &mut out,
        &mut err,
    )
    .await;

    server.verify().await;
    assert_ne!(code, 0);
    let s = output_str(&out);
    let trimmed = s.trim_end_matches('\n');
    let obj: serde_json::Value =
        serde_json::from_str(trimmed).expect("stdout must be valid JSON on --json failure");
    assert_eq!(obj["ok"], false);
    assert!(obj.get("error").is_some());
}

#[tokio::test]
async fn task_set_core_second_write_failure_stops_after_first_write() {
    let server = MockServer::start().await;
    Mock::given(method("PUT"))
        .and(path("/api/v1/complete/task/75346"))
        .respond_with(ResponseTemplate::new(200).set_body_json(task_write_response(75346)))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("PUT"))
        .and(path("/api/v1/projects/524/tasks/75346"))
        .respond_with(ResponseTemplate::new(500).set_body_string("server error"))
        .expect(1)
        .mount(&server)
        .await;

    let inst = comment_inst(&server.uri());
    let client = ActiveCollabClient::new(inst.clone(), make_http());
    let mut out = Vec::new();
    let mut err = Vec::new();

    let code = task_set_core(
        Some("524/75346"),
        None,
        Some("completed"),
        Some("9"),
        None,
        None,
        &client,
        false,
        &mut out,
        &mut err,
    )
    .await;

    server.verify().await;
    assert_ne!(
        code, 0,
        "the second write's failure must surface as a non-zero exit"
    );
}

async fn mount_task_lists(server: &MockServer, status: u16, body: serde_json::Value) {
    Mock::given(method("GET"))
        .and(path("/api/v1/projects/524/task-lists"))
        .respond_with(ResponseTemplate::new(status).set_body_json(body))
        .expect(1)
        .mount(server)
        .await;
}

fn project_task_lists() -> serde_json::Value {
    serde_json::json!([
        { "id": 12, "name": "In progress" },
        { "id": 11, "name": "Revisão" },
        { "id": 13, "name": "Done" }
    ])
}

async fn mount_task_put(server: &MockServer, route: &str) {
    Mock::given(method("PUT"))
        .and(path(route))
        .respond_with(ResponseTemplate::new(200).set_body_json(task_write_response(75346)))
        .mount(server)
        .await;
}

async fn put_requests(server: &MockServer) -> Vec<(String, serde_json::Value)> {
    server
        .received_requests()
        .await
        .unwrap()
        .into_iter()
        .filter(|r| r.method.as_str() == "PUT")
        .map(|r| {
            let body = serde_json::from_slice(&r.body).unwrap();
            (r.url.path().to_string(), body)
        })
        .collect()
}

struct TaskSetRun {
    code: i32,
    out: String,
    err: String,
}

async fn run_task_set(
    server: &MockServer,
    status: Option<&str>,
    assignee: Option<&str>,
    estimate: Option<f64>,
    list: Option<&str>,
    json: bool,
) -> TaskSetRun {
    let inst = comment_inst(&server.uri());
    let client = ActiveCollabClient::new(inst, make_http());
    let mut out = Vec::new();
    let mut err = Vec::new();
    let code = task_set_core(
        Some("524/75346"),
        None,
        status,
        assignee,
        estimate,
        list,
        &client,
        json,
        &mut out,
        &mut err,
    )
    .await;
    TaskSetRun {
        code,
        out: output_str(&out).to_string(),
        err: output_str(&err).to_string(),
    }
}

async fn assert_list_resolves_to(list: &str, expected_id: i64) {
    let server = MockServer::start().await;
    mount_task_lists(&server, 200, project_task_lists()).await;
    mount_task_put(&server, "/api/v1/projects/524/tasks/75346").await;

    let run = run_task_set(&server, None, None, None, Some(list), false).await;

    assert_eq!(run.code, 0, "list {list:?}: {}", run.err);
    assert_eq!(
        put_requests(&server).await,
        vec![(
            "/api/v1/projects/524/tasks/75346".to_string(),
            serde_json::json!({ "task_list_id": expected_id })
        )],
        "list {list:?}"
    );
    server.verify().await;
}

async fn assert_list_refused(list: &str, candidates: &[&str], absent: &[&str]) {
    let server = MockServer::start().await;
    mount_task_lists(&server, 200, project_task_lists()).await;

    let run = run_task_set(&server, None, None, None, Some(list), false).await;

    assert_eq!(run.code, 2, "list {list:?}: {}", run.err);
    for candidate in candidates {
        assert!(
            run.err.contains(candidate),
            "{candidate:?} in {:?}",
            run.err
        );
    }
    for other in absent {
        assert!(!run.err.contains(other), "{other:?} in {:?}", run.err);
    }
    assert!(put_requests(&server).await.is_empty(), "list {list:?}");
    server.verify().await;
}

#[tokio::test]
async fn task_set_core_list_id_of_a_project_list_moves_the_task() {
    assert_list_resolves_to("12", 12).await;
}

#[tokio::test]
async fn task_set_core_list_id_outside_the_project_is_refused_with_candidates() {
    assert_list_refused("99", &["12 In progress", "11 Revisão", "13 Done"], &[]).await;
}

#[tokio::test]
async fn task_set_core_list_name_matches_case_insensitively_with_non_ascii_letters() {
    assert_list_resolves_to("revisão", 11).await;
    assert_list_resolves_to("REVISÃO", 11).await;
    assert_list_resolves_to("  in PROGRESS \t", 12).await;
}

#[tokio::test]
async fn task_set_core_list_partial_name_matches_nothing() {
    assert_list_refused("prog", &["12 In progress"], &[]).await;
}

#[tokio::test]
async fn task_set_core_list_unknown_name_lists_every_candidate() {
    assert_list_refused(
        "Backlog",
        &["Backlog", "12 In progress", "11 Revisão", "13 Done"],
        &[],
    )
    .await;
}

#[tokio::test]
async fn task_set_core_list_name_shared_by_two_lists_is_ambiguous() {
    let server = MockServer::start().await;
    mount_task_lists(
        &server,
        200,
        serde_json::json!([
            { "id": 1, "name": "Review" },
            { "id": 2, "name": "review" },
            { "id": 3, "name": "Done" }
        ]),
    )
    .await;

    let run = run_task_set(&server, None, None, None, Some("REVIEW"), false).await;

    assert_eq!(run.code, 2, "{}", run.err);
    assert!(run.err.contains("1 Review"), "{}", run.err);
    assert!(run.err.contains("2 review"), "{}", run.err);
    assert!(!run.err.contains("3 Done"), "{}", run.err);
    assert!(put_requests(&server).await.is_empty());
}

#[tokio::test]
async fn task_set_core_list_read_unauthorized_prints_reauth_and_sends_no_write() {
    let server = MockServer::start().await;
    mount_task_lists(&server, 401, serde_json::json!({})).await;

    let run = run_task_set(&server, None, None, None, Some("12"), false).await;

    assert_eq!(run.code, 1, "{}", run.err);
    assert!(run.err.contains("ac setup add"), "{}", run.err);
    assert!(put_requests(&server).await.is_empty());
}

#[tokio::test]
async fn task_set_core_list_read_server_error_fails_and_sends_no_write() {
    let server = MockServer::start().await;
    mount_task_lists(&server, 500, serde_json::json!({})).await;

    let run = run_task_set(&server, None, None, None, Some("12"), false).await;

    assert_eq!(run.code, 1, "{}", run.err);
    assert!(run.err.contains("500"), "{}", run.err);
    assert!(put_requests(&server).await.is_empty());
}

async fn assert_list_read_failure_is_json_error(
    status: u16,
    body: serde_json::Value,
    reason_fragments: &[&str],
) {
    let server = MockServer::start().await;
    mount_task_lists(&server, status, body).await;

    let run = run_task_set(&server, None, None, None, Some("12"), true).await;

    assert_eq!(run.code, 1, "{}", run.err);
    let obj: serde_json::Value = serde_json::from_str(run.out.trim_end()).unwrap();
    assert_eq!(obj["ok"], false, "{}", run.out);
    let reason = obj["error"].to_string();
    for fragment in reason_fragments {
        assert!(reason.contains(fragment), "{fragment:?} in {reason}");
    }
    assert!(run.err.is_empty(), "{}", run.err);
    assert!(put_requests(&server).await.is_empty());
}

#[tokio::test]
async fn task_set_core_list_read_unauthorized_with_json_flag_emits_error_object() {
    assert_list_read_failure_is_json_error(401, serde_json::json!({}), &["ac setup add"]).await;
}

#[tokio::test]
async fn task_set_core_list_read_server_error_with_json_flag_emits_error_object() {
    assert_list_read_failure_is_json_error(500, serde_json::json!({}), &["HTTP 500", "524"]).await;
}

#[tokio::test]
async fn task_set_core_list_read_malformed_body_with_json_flag_emits_error_object() {
    assert_list_read_failure_is_json_error(200, serde_json::json!({ "task_lists": [] }), &[]).await;
}

#[tokio::test]
async fn task_set_core_list_read_malformed_body_fails_instead_of_matching_nothing() {
    let server = MockServer::start().await;
    mount_task_lists(&server, 200, serde_json::json!({ "task_lists": [] })).await;

    let run = run_task_set(&server, None, None, None, Some("Review"), false).await;

    assert_eq!(run.code, 1, "{}", run.err);
    assert!(!run.err.contains("no task list matches"), "{}", run.err);
    assert!(put_requests(&server).await.is_empty());
}

#[tokio::test]
async fn task_set_core_status_and_list_send_completion_then_one_task_put() {
    let server = MockServer::start().await;
    mount_task_lists(&server, 200, project_task_lists()).await;
    mount_task_put(&server, "/api/v1/complete/task/75346").await;
    mount_task_put(&server, "/api/v1/projects/524/tasks/75346").await;

    let run = run_task_set(&server, Some("done"), None, None, Some("Revisão"), false).await;

    assert_eq!(run.code, 0, "{}", run.err);
    assert_eq!(
        put_requests(&server).await,
        vec![
            (
                "/api/v1/complete/task/75346".to_string(),
                serde_json::json!({})
            ),
            (
                "/api/v1/projects/524/tasks/75346".to_string(),
                serde_json::json!({ "task_list_id": 11 })
            ),
        ]
    );
}

#[tokio::test]
async fn task_set_core_assignee_estimate_and_list_share_one_put() {
    let server = MockServer::start().await;
    mount_task_lists(&server, 200, project_task_lists()).await;
    mount_task_put(&server, "/api/v1/projects/524/tasks/75346").await;

    let run = run_task_set(&server, None, Some("9"), Some(2.0), Some("13"), false).await;

    assert_eq!(run.code, 0, "{}", run.err);
    assert_eq!(
        put_requests(&server).await,
        vec![(
            "/api/v1/projects/524/tasks/75346".to_string(),
            serde_json::json!({ "assignee_id": 9, "estimate": 2.0, "task_list_id": 13 })
        )]
    );
}

#[tokio::test]
async fn task_set_core_unresolved_list_blocks_the_completion_write_too() {
    let server = MockServer::start().await;
    mount_task_lists(&server, 200, project_task_lists()).await;
    mount_task_put(&server, "/api/v1/complete/task/75346").await;

    let run = run_task_set(&server, Some("done"), None, None, Some("Backlog"), false).await;

    assert_eq!(run.code, 2, "{}", run.err);
    assert!(put_requests(&server).await.is_empty());
}

#[tokio::test]
async fn task_set_core_list_move_is_reported_in_json_and_human_output() {
    let server = MockServer::start().await;
    mount_task_lists(&server, 200, project_task_lists()).await;
    mount_task_put(&server, "/api/v1/projects/524/tasks/75346").await;
    let run = run_task_set(&server, None, None, None, Some("12"), true).await;
    assert_eq!(run.code, 0, "{}", run.err);
    let obj: serde_json::Value = serde_json::from_str(run.out.trim_end()).unwrap();
    assert_eq!(obj["task_list_id"], 12);
    assert_eq!(obj["task_list"], "In progress");

    let server = MockServer::start().await;
    mount_task_lists(&server, 200, project_task_lists()).await;
    mount_task_put(&server, "/api/v1/projects/524/tasks/75346").await;
    let run = run_task_set(&server, None, None, None, Some("12"), false).await;
    assert_eq!(run.code, 0, "{}", run.err);
    assert!(run.out.contains("list=In progress"), "{}", run.out);
}

#[tokio::test]
async fn task_set_core_without_list_never_reads_the_task_lists() {
    let server = MockServer::start().await;
    mount_task_put(&server, "/api/v1/projects/524/tasks/75346").await;

    let run = run_task_set(&server, None, Some("9"), None, None, true).await;

    assert_eq!(run.code, 0, "{}", run.err);
    assert!(!run.out.contains("task_list"), "{}", run.out);
    let gets = server
        .received_requests()
        .await
        .unwrap()
        .into_iter()
        .filter(|r| r.method.as_str() == "GET")
        .count();
    assert_eq!(gets, 0);
}

const REPORT_BOM: &str = "\u{FEFF}";
const DAY_ONE: i64 = 1785715200;
const DAY_TWO: i64 = 1785801600;

fn hours_report_fixture(value: serde_json::Value) -> crate::models::TimeRecordsReport {
    serde_json::from_value(value).unwrap()
}

fn hours_report_lines(csv: &str) -> Vec<String> {
    csv.trim_start_matches('\u{FEFF}')
        .split('\n')
        .map(|l| l.to_string())
        .collect()
}

fn single_task_record(value: f64) -> serde_json::Value {
    serde_json::json!({
        "time_records": [
            {"id": 1, "value": value, "record_date": DAY_ONE, "summary": "", "parent_type": "Task", "parent_id": 10}
        ],
        "related": {
            "Project": {"5": {"id": 5, "name": "Projeto Ação"}},
            "Task": {"10": {"id": 10, "project_id": 5, "name": "Tarefa única"}}
        }
    })
}

#[test]
fn hours_report_csv_total_sums_all_values() {
    let report = hours_report_fixture(serde_json::json!({
        "time_records": [
            {"id": 1, "value": 1.0, "record_date": DAY_ONE, "parent_type": "Project", "parent_id": 5},
            {"id": 2, "value": 2.0, "record_date": DAY_ONE, "parent_type": "Project", "parent_id": 5},
            {"id": 3, "value": 1.5, "record_date": DAY_ONE, "parent_type": "Project", "parent_id": 5},
            {"id": 4, "value": 5.42, "record_date": DAY_ONE, "parent_type": "Project", "parent_id": 5},
            {"id": 5, "value": 1.58, "record_date": DAY_ONE, "parent_type": "Project", "parent_id": 5}
        ],
        "related": {"Project": {"5": {"id": 5, "name": "P"}}}
    }));
    let lines = hours_report_lines(&hours_report::render_hours_report_csv(&report));
    assert_eq!(lines[0], "Total hours for the period;11,5");
}

#[test]
fn hours_report_csv_integral_total_has_no_decimal_comma() {
    let report = hours_report_fixture(serde_json::json!({
        "time_records": [
            {"id": 1, "value": 39.5, "record_date": DAY_ONE, "parent_type": "Project", "parent_id": 5},
            {"id": 2, "value": 39.5, "record_date": DAY_ONE, "parent_type": "Project", "parent_id": 5}
        ],
        "related": {"Project": {"5": {"id": 5, "name": "P"}}}
    }));
    let lines = hours_report_lines(&hours_report::render_hours_report_csv(&report));
    assert_eq!(lines[0], "Total hours for the period;79");
}

#[test]
fn hours_report_csv_formats_hours_with_decimal_comma_and_trimmed_zeros() {
    for (value, expected) in [
        (1.0, "1"),
        (1.5, "1,5"),
        (5.42, "5,42"),
        (0.25, "0,25"),
        (1.50, "1,5"),
    ] {
        let csv =
            hours_report::render_hours_report_csv(&hours_report_fixture(single_task_record(value)));
        let lines = hours_report_lines(&csv);
        assert_eq!(
            lines[3],
            format!("Projeto Ação;Tarefa única;{expected};03/08/26"),
            "value {value}"
        );
    }
}

#[test]
fn hours_report_csv_sorts_by_date_then_project_then_id() {
    let report = hours_report_fixture(serde_json::json!({
        "time_records": [
            {"id": 3, "value": 1.0, "record_date": DAY_TWO, "parent_type": "Task", "parent_id": 20},
            {"id": 1, "value": 1.0, "record_date": DAY_ONE, "parent_type": "Task", "parent_id": 21},
            {"id": 9, "value": 1.0, "record_date": DAY_ONE, "parent_type": "Task", "parent_id": 22},
            {"id": 4, "value": 1.0, "record_date": DAY_ONE, "parent_type": "Task", "parent_id": 22}
        ],
        "related": {
            "Project": {
                "1": {"id": 1, "name": "[Manutenção] Zeta"},
                "2": {"id": 2, "name": "[X][BASE] Alfa"},
                "3": {"id": 3, "name": "[X] Demandas"}
            },
            "Task": {
                "20": {"id": 20, "project_id": 1, "name": "t20"},
                "21": {"id": 21, "project_id": 2, "name": "t21"},
                "22": {"id": 22, "project_id": 3, "name": "t22"}
            }
        }
    }));
    let lines = hours_report_lines(&hours_report::render_hours_report_csv(&report));
    assert_eq!(
        &lines[3..],
        [
            "[X] Demandas;t22;1;03/08/26",
            "[X] Demandas;t22;1;03/08/26",
            "[X][BASE] Alfa;t21;1;03/08/26",
            "[Manutenção] Zeta;t20;1;04/08/26",
        ]
    );
}

#[test]
fn hours_report_csv_breaks_ties_by_record_id() {
    let report = hours_report_fixture(serde_json::json!({
        "time_records": [
            {"id": 9, "value": 1.0, "record_date": DAY_ONE, "parent_type": "Task", "parent_id": 22},
            {"id": 4, "value": 2.0, "record_date": DAY_ONE, "parent_type": "Task", "parent_id": 22}
        ],
        "related": {
            "Project": {"3": {"id": 3, "name": "P"}},
            "Task": {"22": {"id": 22, "project_id": 3, "name": "t"}}
        }
    }));
    let lines = hours_report_lines(&hours_report::render_hours_report_csv(&report));
    assert_eq!(lines[3], "P;t;2;03/08/26");
    assert_eq!(lines[4], "P;t;1;03/08/26");
}

#[test]
fn hours_report_csv_project_record_uses_summary_as_activity() {
    let report = hours_report_fixture(serde_json::json!({
        "time_records": [
            {"id": 1, "value": 1.0, "record_date": DAY_ONE, "summary": "Reunião", "parent_type": "Project", "parent_id": 5},
            {"id": 2, "value": 1.0, "record_date": DAY_ONE, "summary": "", "parent_type": "Project", "parent_id": 5},
            {"id": 3, "value": 1.0, "record_date": DAY_ONE, "summary": null, "parent_type": "Project", "parent_id": 5}
        ],
        "related": {"Project": {"5": {"id": 5, "name": "Projeto"}}}
    }));
    let lines = hours_report_lines(&hours_report::render_hours_report_csv(&report));
    assert_eq!(lines[3], "Projeto;Reunião;1;03/08/26");
    assert_eq!(lines[4], "Projeto;;1;03/08/26");
    assert_eq!(lines[5], "Projeto;;1;03/08/26");
}

#[test]
fn hours_report_csv_missing_related_renders_empty_cells() {
    let report = hours_report_fixture(serde_json::json!({
        "time_records": [
            {"id": 1, "value": 1.0, "record_date": DAY_ONE, "parent_type": "Task", "parent_id": 99},
            {"id": 2, "value": 1.0, "record_date": DAY_ONE, "parent_type": "Project", "parent_id": 98}
        ],
        "related": {}
    }));
    let lines = hours_report_lines(&hours_report::render_hours_report_csv(&report));
    assert_eq!(lines[3], ";;1;03/08/26");
    assert_eq!(lines[4], ";;1;03/08/26");
}

#[test]
fn hours_report_csv_task_with_unknown_project_keeps_task_name() {
    let report = hours_report_fixture(serde_json::json!({
        "time_records": [
            {"id": 1, "value": 1.0, "record_date": DAY_ONE, "parent_type": "Task", "parent_id": 10}
        ],
        "related": {"Task": {"10": {"id": 10, "project_id": 77, "name": "Só a tarefa"}}}
    }));
    let lines = hours_report_lines(&hours_report::render_hours_report_csv(&report));
    assert_eq!(lines[3], ";Só a tarefa;1;03/08/26");
}

#[test]
fn hours_report_csv_reads_the_record_date_in_utc() {
    let csv = hours_report::render_hours_report_csv(&hours_report_fixture(single_task_record(1.0)));
    assert!(
        hours_report_lines(&csv)[3].ends_with(";03/08/26"),
        "got: {csv}"
    );
}

#[test]
fn hours_report_csv_quotes_fields_holding_separator_or_quote() {
    let report = hours_report_fixture(serde_json::json!({
        "time_records": [
            {"id": 1, "value": 1.0, "record_date": DAY_ONE, "parent_type": "Task", "parent_id": 10},
            {"id": 2, "value": 1.0, "record_date": DAY_ONE, "parent_type": "Task", "parent_id": 11}
        ],
        "related": {
            "Project": {"5": {"id": 5, "name": "a;b"}},
            "Task": {
                "10": {"id": 10, "project_id": 5, "name": "say \"hi\""},
                "11": {"id": 11, "project_id": 5, "name": "linha\ndupla"}
            }
        }
    }));
    let csv = hours_report::render_hours_report_csv(&report);
    assert!(
        csv.contains("\"a;b\";\"say \"\"hi\"\"\";1;03/08/26"),
        "got: {csv}"
    );
    assert!(
        csv.contains("\"a;b\";\"linha\ndupla\";1;03/08/26"),
        "got: {csv}"
    );
}

#[test]
fn hours_report_csv_starts_with_bom_and_exact_header() {
    let csv = hours_report::render_hours_report_csv(&hours_report_fixture(single_task_record(1.0)));
    assert!(csv.starts_with(REPORT_BOM));
    let lines = hours_report_lines(&csv);
    assert_eq!(lines[1], "");
    assert_eq!(lines[2], "Project;Activity;Hours;Date");
}

#[test]
fn hours_report_csv_empty_response_has_zero_total_and_header_only() {
    let csv = hours_report::render_hours_report_csv(&hours_report_fixture(serde_json::json!({
        "time_records": [],
        "related": []
    })));
    assert_eq!(
        csv,
        format!("{REPORT_BOM}Total hours for the period;0\n\nProject;Activity;Hours;Date")
    );
}

fn report_response() -> serde_json::Value {
    serde_json::json!({
        "time_records": [
            {"id": 1, "value": 1.0, "record_date": DAY_ONE, "summary": "", "parent_type": "Task", "parent_id": 10},
            {"id": 2, "value": 0.5, "record_date": DAY_TWO, "summary": "", "parent_type": "Task", "parent_id": 10}
        ],
        "related": {
            "Project": {"5": {"id": 5, "name": "Projeto Ação"}},
            "Task": {"10": {"id": 10, "project_id": 5, "name": "Tarefa"}}
        }
    })
}

async fn mount_report(server: &MockServer, response: ResponseTemplate, expected_calls: u64) {
    mount_report_range(server, "2026-08-01", "2026-08-30", response, expected_calls).await;
}

async fn mount_report_range(
    server: &MockServer,
    from: &str,
    to: &str,
    response: ResponseTemplate,
    expected_calls: u64,
) {
    Mock::given(method("GET"))
        .and(path("/api/v1/users/1/time-records/filtered-by-date"))
        .and(wiremock::matchers::query_param("from", from))
        .and(wiremock::matchers::query_param("to", to))
        .respond_with(response)
        .expect(expected_calls)
        .mount(server)
        .await;
}

struct ReportRun {
    code: i32,
    out: String,
    err: String,
}

fn report_today() -> chrono::NaiveDate {
    chrono::NaiveDate::from_ymd_opt(2026, 10, 30).unwrap()
}

async fn run_time_report(
    server: &MockServer,
    dir: &std::path::Path,
    start: &str,
    end: &str,
    user_id: Option<i64>,
) -> ReportRun {
    run_time_report_as(
        server,
        dir,
        hours_report::ReportPeriod::Range { start, end },
        hours_report::ReportFormat::Csv,
        user_id,
    )
    .await
}

async fn run_time_report_as(
    server: &MockServer,
    dir: &std::path::Path,
    period: hours_report::ReportPeriod<'_>,
    format: hours_report::ReportFormat,
    user_id: Option<i64>,
) -> ReportRun {
    let client = ActiveCollabClient::new(comment_inst(&server.uri()), make_http());
    let mut out = Vec::new();
    let mut err = Vec::new();
    let request = hours_report::ReportRequest {
        period,
        format,
        today: report_today(),
        user_id,
        out_dir: dir,
    };
    let code = time_report_core(&request, &client, &mut out, &mut err).await;
    ReportRun {
        code,
        out: output_str(&out).to_string(),
        err: output_str(&err).to_string(),
    }
}

fn dir_is_empty(dir: &std::path::Path) -> bool {
    std::fs::read_dir(dir).unwrap().next().is_none()
}

#[tokio::test]
async fn time_report_writes_the_named_file_and_prints_path_and_total() {
    let server = MockServer::start().await;
    mount_report(
        &server,
        ResponseTemplate::new(200).set_body_json(report_response()),
        1,
    )
    .await;
    let dir = TempDir::new().unwrap();

    let run = run_time_report(&server, dir.path(), "01-08-2026", "30-08-2026", Some(1)).await;

    server.verify().await;
    assert_eq!(run.code, 0, "err: {}", run.err);
    let file = dir.path().join("hours-report-01-08-2026-30-08-2026.csv");
    let content = std::fs::read_to_string(&file).unwrap();
    assert_eq!(
        content,
        format!(
            "{REPORT_BOM}Total hours for the period;1,5\n\nProject;Activity;Hours;Date\nProjeto Ação;Tarefa;1;03/08/26\nProjeto Ação;Tarefa;0,5;04/08/26"
        )
    );
    assert_eq!(
        run.out,
        format!(
            "Hours report written to {} (total hours: 1,5)\n",
            file.display()
        )
    );
}

#[tokio::test]
async fn time_report_accepts_start_equal_to_end() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v1/users/1/time-records/filtered-by-date"))
        .and(wiremock::matchers::query_param("from", "2026-08-03"))
        .and(wiremock::matchers::query_param("to", "2026-08-03"))
        .respond_with(ResponseTemplate::new(200).set_body_json(report_response()))
        .expect(1)
        .mount(&server)
        .await;
    let dir = TempDir::new().unwrap();

    let run = run_time_report(&server, dir.path(), "03-08-2026", "03-08-2026", Some(1)).await;

    server.verify().await;
    assert_eq!(run.code, 0, "err: {}", run.err);
    assert!(dir
        .path()
        .join("hours-report-03-08-2026-03-08-2026.csv")
        .exists());
}

#[tokio::test]
async fn time_report_start_after_end_is_usage_error_without_request_or_file() {
    let server = MockServer::start().await;
    mount_report(&server, ResponseTemplate::new(200), 0).await;
    let dir = TempDir::new().unwrap();

    let run = run_time_report(&server, dir.path(), "30-08-2026", "01-08-2026", Some(1)).await;

    server.verify().await;
    assert_eq!(run.code, 2);
    assert!(run.err.contains("after"), "{}", run.err);
    assert!(dir_is_empty(dir.path()));
}

#[tokio::test]
async fn time_report_malformed_or_impossible_dates_are_usage_errors_without_request() {
    for (start, end) in [
        ("2026-08-01", "30-08-2026"),
        ("01-08-2026", "2026-08-30"),
        ("1-8-2026", "30-08-2026"),
        ("aa-bb-cccc", "30-08-2026"),
        ("01-08-2026", "31-02-2026"),
    ] {
        let server = MockServer::start().await;
        mount_report(&server, ResponseTemplate::new(200), 0).await;
        let dir = TempDir::new().unwrap();

        let run = run_time_report(&server, dir.path(), start, end, Some(1)).await;

        server.verify().await;
        assert_eq!(run.code, 2, "{start} {end}");
        assert!(run.err.contains("DD-MM-YYYY"), "{start} {end}: {}", run.err);
        assert!(dir_is_empty(dir.path()), "{start} {end}");
    }
}

#[tokio::test]
async fn time_report_without_stored_user_id_fails_with_setup_hint_and_no_request() {
    let server = MockServer::start().await;
    mount_report(&server, ResponseTemplate::new(200), 0).await;
    let dir = TempDir::new().unwrap();

    let run = run_time_report(&server, dir.path(), "01-08-2026", "30-08-2026", None).await;

    server.verify().await;
    assert_ne!(run.code, 0);
    assert!(run.err.contains("ac setup add"), "{}", run.err);
    assert!(dir_is_empty(dir.path()));
}

#[tokio::test]
async fn time_report_unauthorized_shows_reauth_message_and_writes_no_file() {
    let server = MockServer::start().await;
    mount_report(&server, ResponseTemplate::new(401), 1).await;
    let dir = TempDir::new().unwrap();

    let run = run_time_report(&server, dir.path(), "01-08-2026", "30-08-2026", Some(1)).await;

    server.verify().await;
    assert_ne!(run.code, 0);
    assert!(
        run.err.contains(&presenter::reauth_message()),
        "{}",
        run.err
    );
    assert!(dir_is_empty(dir.path()));
}

#[tokio::test]
async fn time_report_server_error_names_the_status_and_writes_no_file() {
    let server = MockServer::start().await;
    mount_report(&server, ResponseTemplate::new(500), 1).await;
    let dir = TempDir::new().unwrap();

    let run = run_time_report(&server, dir.path(), "01-08-2026", "30-08-2026", Some(1)).await;

    server.verify().await;
    assert_ne!(run.code, 0);
    assert!(
        run.err
            .contains("hours report request failed with HTTP 500"),
        "{}",
        run.err
    );
    assert!(dir_is_empty(dir.path()));
}

#[tokio::test]
async fn time_report_overwrites_an_existing_file() {
    let server = MockServer::start().await;
    mount_report(
        &server,
        ResponseTemplate::new(200).set_body_json(report_response()),
        1,
    )
    .await;
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("hours-report-01-08-2026-30-08-2026.csv");
    std::fs::write(&file, "stale content that is much longer than the new report ........................................................................................................................").unwrap();

    let run = run_time_report(&server, dir.path(), "01-08-2026", "30-08-2026", Some(1)).await;

    assert_eq!(run.code, 0, "err: {}", run.err);
    let content = std::fs::read_to_string(&file).unwrap();
    assert!(content.starts_with(REPORT_BOM), "{content}");
    assert!(!content.contains("stale"));
}

#[test]
fn hours_report_csv_parses_related_keyed_by_id_with_only_projects() {
    let report: crate::models::TimeRecordsReport = serde_json::from_str(
        r#"{"time_records":[{"id":1,"value":2.0,"record_date":1785715200,"summary":null,"parent_type":"Project","parent_id":694}],
            "related":{"Project":{"694":{"id":694,"name":"Keyed"}}}}"#,
    )
    .unwrap();
    assert_eq!(report.related.projects.len(), 1);
    assert!(report.related.tasks.is_empty());
    let lines = hours_report_lines(&hours_report::render_hours_report_csv(&report));
    assert_eq!(lines[3], "Keyed;;2;03/08/26");
}

#[test]
fn hours_report_csv_parses_task_keyed_by_its_id() {
    let report: crate::models::TimeRecordsReport = serde_json::from_str(
        r#"{"time_records":[{"id":1,"value":1.0,"record_date":1785715200,"summary":"","parent_type":"Task","parent_id":31525}],
            "related":{"Project":{"459":{"id":459,"name":"Proj"}},"Task":{"31525":{"id":31525,"project_id":459,"name":"Keyed task"}}}}"#,
    )
    .unwrap();
    let lines = hours_report_lines(&hours_report::render_hours_report_csv(&report));
    assert_eq!(lines[3], "Proj;Keyed task;1;03/08/26");
}

#[test]
fn hours_report_csv_record_missing_a_required_field_is_a_parse_error() {
    for body in [
        r#"{"time_records":[{"id":1,"record_date":1785715200,"parent_type":"Project","parent_id":5}],"related":{}}"#,
        r#"{"time_records":[{"id":1,"value":1.0,"parent_type":"Project","parent_id":5}],"related":{}}"#,
        r#"{"time_records":[{"id":1,"value":1.0,"record_date":1785715200,"parent_id":5}],"related":{}}"#,
        r#"{"time_records":[{"id":1,"value":1.0,"record_date":1785715200,"parent_type":"Project"}],"related":{}}"#,
        r#"{"time_records":[{"value":1.0,"record_date":1785715200,"parent_type":"Project","parent_id":5}],"related":{}}"#,
        r#"{"time_records":[],"related":{"Task":{"1":{"id":1,"name":"x"}}}}"#,
    ] {
        assert!(
            serde_json::from_str::<crate::models::TimeRecordsReport>(body).is_err(),
            "{body}"
        );
    }
}

#[test]
fn hours_report_csv_related_as_empty_array_parses_as_empty() {
    let report = hours_report_fixture(serde_json::json!({
        "time_records": [
            {"id": 1, "value": 2.0, "record_date": DAY_ONE, "parent_type": "Project", "parent_id": 5}
        ],
        "related": []
    }));
    assert!(report.related.projects.is_empty());
    assert!(report.related.tasks.is_empty());
    let lines = hours_report_lines(&hours_report::render_hours_report_csv(&report));
    assert_eq!(lines[3], ";;2;03/08/26");
}

fn hours_report_xlsx_range(
    report: &crate::models::TimeRecordsReport,
) -> calamine::Range<calamine::Data> {
    use calamine::Reader;
    let bytes = hours_report::render_hours_report_xlsx(report).unwrap();
    let mut workbook: calamine::Xlsx<_> =
        calamine::open_workbook_from_rs(std::io::Cursor::new(bytes)).unwrap();
    assert_eq!(workbook.sheet_names(), vec!["Hours".to_string()]);
    workbook.worksheet_range("Hours").unwrap()
}

fn xlsx_text(range: &calamine::Range<calamine::Data>, row: u32, col: u32) -> String {
    match range.get_value((row, col)) {
        Some(calamine::Data::String(s)) => s.clone(),
        Some(calamine::Data::Empty) | None => String::new(),
        other => panic!("cell ({row},{col}) is not text: {other:?}"),
    }
}

fn xlsx_number(range: &calamine::Range<calamine::Data>, row: u32, col: u32) -> f64 {
    match range.get_value((row, col)) {
        Some(calamine::Data::Float(f)) => *f,
        Some(calamine::Data::Int(i)) => *i as f64,
        other => panic!("cell ({row},{col}) is not a number: {other:?}"),
    }
}

fn xlsx_date(range: &calamine::Range<calamine::Data>, row: u32, col: u32) -> chrono::NaiveDateTime {
    use calamine::DataType;
    match range.get_value((row, col)) {
        Some(cell @ calamine::Data::DateTime(_)) => cell.as_datetime().unwrap(),
        other => panic!("cell ({row},{col}) is not a date: {other:?}"),
    }
}

fn xlsx_fixture() -> crate::models::TimeRecordsReport {
    hours_report_fixture(serde_json::json!({
        "time_records": [
            {"id": 1, "value": 1.0, "record_date": DAY_ONE, "summary": "", "parent_type": "Task", "parent_id": 10},
            {"id": 2, "value": 2.0, "record_date": DAY_ONE, "summary": "Plan; \"phase\" 1", "parent_type": "Project", "parent_id": 6},
            {"id": 3, "value": 1.5, "record_date": DAY_TWO, "summary": "", "parent_type": "Task", "parent_id": 10},
            {"id": 4, "value": 5.42, "record_date": DAY_TWO, "summary": "Revisão", "parent_type": "Project", "parent_id": 5},
            {"id": 5, "value": 1.58, "record_date": DAY_TWO, "summary": "", "parent_type": "Project", "parent_id": 5}
        ],
        "related": {
            "Project": {
                "5": {"id": 5, "name": "Projeto Ação"},
                "6": {"id": 6, "name": "Semi; \"Quote\""}
            },
            "Task": {"10": {"id": 10, "project_id": 5, "name": "Tarefa única"}}
        }
    }))
}

#[test]
fn hours_report_xlsx_has_total_header_and_typed_rows_in_csv_order() {
    let range = hours_report_xlsx_range(&xlsx_fixture());

    assert_eq!(xlsx_text(&range, 0, 0), "Total hours for the period");
    assert!((xlsx_number(&range, 0, 1) - 11.5).abs() < 1e-9);
    assert_eq!(xlsx_text(&range, 1, 0), "");
    assert_eq!(xlsx_text(&range, 1, 1), "");
    let header: Vec<String> = (0..4).map(|c| xlsx_text(&range, 2, c)).collect();
    assert_eq!(header, ["Project", "Activity", "Hours", "Date"]);

    let expected = [
        ("Projeto Ação", "Tarefa única", 1.0, (2026, 8, 3)),
        ("Semi; \"Quote\"", "Plan; \"phase\" 1", 2.0, (2026, 8, 3)),
        ("Projeto Ação", "Tarefa única", 1.5, (2026, 8, 4)),
        ("Projeto Ação", "Revisão", 5.42, (2026, 8, 4)),
        ("Projeto Ação", "", 1.58, (2026, 8, 4)),
    ];
    assert_eq!(range.height(), 3 + expected.len());
    for (i, (project, activity, hours, (y, m, d))) in expected.iter().enumerate() {
        let row = 3 + i as u32;
        assert_eq!(xlsx_text(&range, row, 0), *project, "row {row}");
        assert_eq!(xlsx_text(&range, row, 1), *activity, "row {row}");
        assert!(
            (xlsx_number(&range, row, 2) - hours).abs() < 1e-9,
            "row {row}"
        );
        assert_eq!(
            xlsx_date(&range, row, 3),
            chrono::NaiveDate::from_ymd_opt(*y, *m, *d)
                .unwrap()
                .and_hms_opt(0, 0, 0)
                .unwrap(),
            "row {row}"
        );
    }
}

#[test]
fn hours_report_xlsx_rows_follow_the_csv_row_order() {
    let report = xlsx_fixture();
    let range = hours_report_xlsx_range(&report);
    let csv = hours_report::render_hours_report_csv(&report);
    let csv_hours: Vec<String> = hours_report_lines(&csv)[3..]
        .iter()
        .map(|line| line.rsplit(';').nth(1).unwrap().replace(',', "."))
        .collect();
    let xlsx_hours: Vec<String> = (3..range.height() as u32)
        .map(|row| xlsx_number(&range, row, 2).to_string())
        .collect();
    assert_eq!(xlsx_hours, csv_hours);
}

#[test]
fn hours_report_xlsx_empty_report_has_zero_total_and_header_only() {
    let range = hours_report_xlsx_range(&hours_report_fixture(serde_json::json!({
        "time_records": [],
        "related": {}
    })));
    assert_eq!(xlsx_text(&range, 0, 0), "Total hours for the period");
    assert_eq!(xlsx_number(&range, 0, 1), 0.0);
    assert_eq!(xlsx_text(&range, 2, 0), "Project");
    assert_eq!(xlsx_text(&range, 2, 3), "Date");
    assert_eq!(range.height(), 3);
}

const REPORT_FORMATS: [hours_report::ReportFormat; 2] = [
    hours_report::ReportFormat::Xlsx,
    hours_report::ReportFormat::Csv,
];

fn report_file_names(dir: &std::path::Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

#[tokio::test]
async fn time_report_xlsx_writes_only_the_xlsx_file_with_typed_cells() {
    let server = MockServer::start().await;
    mount_report(
        &server,
        ResponseTemplate::new(200).set_body_json(report_response()),
        1,
    )
    .await;
    let dir = TempDir::new().unwrap();

    let run = run_time_report_as(
        &server,
        dir.path(),
        hours_report::ReportPeriod::Range {
            start: "01-08-2026",
            end: "30-08-2026",
        },
        hours_report::ReportFormat::Xlsx,
        Some(1),
    )
    .await;

    assert_eq!(run.code, 0, "err: {}", run.err);
    assert_eq!(
        report_file_names(dir.path()),
        ["hours-report-01-08-2026-30-08-2026.xlsx"]
    );
    assert!(
        run.out.contains("hours-report-01-08-2026-30-08-2026.xlsx"),
        "{}",
        run.out
    );
    let bytes = std::fs::read(dir.path().join("hours-report-01-08-2026-30-08-2026.xlsx")).unwrap();
    let mut workbook: calamine::Xlsx<_> =
        calamine::open_workbook_from_rs(std::io::Cursor::new(bytes)).unwrap();
    let range = calamine::Reader::worksheet_range(&mut workbook, "Hours").unwrap();
    assert!((xlsx_number(&range, 0, 1) - 1.5).abs() < 1e-9);
}

#[tokio::test]
async fn time_report_presets_request_the_resolved_dates_and_name_the_file() {
    for (preset, from, to, file) in [
        (
            hours_report::PeriodPreset::Month,
            "2026-10-01",
            "2026-10-31",
            "hours-report-01-10-2026-31-10-2026.xlsx",
        ),
        (
            hours_report::PeriodPreset::Fortnight,
            "2026-10-16",
            "2026-10-31",
            "hours-report-16-10-2026-31-10-2026.xlsx",
        ),
        (
            hours_report::PeriodPreset::Week,
            "2026-10-26",
            "2026-11-01",
            "hours-report-26-10-2026-01-11-2026.xlsx",
        ),
    ] {
        let server = MockServer::start().await;
        mount_report_range(
            &server,
            from,
            to,
            ResponseTemplate::new(200).set_body_json(report_response()),
            1,
        )
        .await;
        let dir = TempDir::new().unwrap();

        let run = run_time_report_as(
            &server,
            dir.path(),
            hours_report::ReportPeriod::Preset(preset),
            hours_report::ReportFormat::Xlsx,
            Some(1),
        )
        .await;

        server.verify().await;
        assert_eq!(run.code, 0, "{preset:?} err: {}", run.err);
        assert_eq!(report_file_names(dir.path()), [file], "{preset:?}");
    }
}

#[tokio::test]
async fn time_report_failures_write_no_file_in_either_format() {
    for format in REPORT_FORMATS {
        let dir = TempDir::new().unwrap();
        let server = MockServer::start().await;
        let range = hours_report::ReportPeriod::Range {
            start: "01-08-2026",
            end: "30-08-2026",
        };

        let bad_dates = run_time_report_as(
            &server,
            dir.path(),
            hours_report::ReportPeriod::Range {
                start: "30-08-2026",
                end: "01-08-2026",
            },
            format,
            Some(1),
        )
        .await;
        assert_eq!(bad_dates.code, 2, "{format:?}");

        let no_user = run_time_report_as(&server, dir.path(), range, format, None).await;
        assert_eq!(no_user.code, 1, "{format:?}");

        for (status, needle) in [(401, ""), (500, "500")] {
            let server = MockServer::start().await;
            mount_report(&server, ResponseTemplate::new(status), 1).await;
            let run = run_time_report_as(&server, dir.path(), range, format, Some(1)).await;
            assert_eq!(run.code, 1, "{format:?} {status}");
            assert!(run.err.contains(needle), "{format:?} {status}: {}", run.err);
        }
        assert!(dir_is_empty(dir.path()), "{format:?}");
    }
}

#[tokio::test]
async fn time_report_overwrites_an_existing_xlsx_file() {
    let server = MockServer::start().await;
    mount_report(
        &server,
        ResponseTemplate::new(200).set_body_json(report_response()),
        1,
    )
    .await;
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("hours-report-01-08-2026-30-08-2026.xlsx");
    std::fs::write(&file, "stale").unwrap();

    let run = run_time_report_as(
        &server,
        dir.path(),
        hours_report::ReportPeriod::Range {
            start: "01-08-2026",
            end: "30-08-2026",
        },
        hours_report::ReportFormat::Xlsx,
        Some(1),
    )
    .await;

    assert_eq!(run.code, 0, "err: {}", run.err);
    assert!(std::fs::read(&file).unwrap().starts_with(b"PK"));
}

#[tokio::test]
async fn time_report_xlsx_render_failure_creates_no_file() {
    let server = MockServer::start().await;
    let mut response = report_response();
    response["time_records"][0]["parent_type"] = "Project".into();
    response["time_records"][0]["parent_id"] = 5.into();
    response["time_records"][0]["summary"] = "x".repeat(40_000).into();
    mount_report(
        &server,
        ResponseTemplate::new(200).set_body_json(response),
        1,
    )
    .await;
    let dir = TempDir::new().unwrap();

    let run = run_time_report_as(
        &server,
        dir.path(),
        hours_report::ReportPeriod::Range {
            start: "01-08-2026",
            end: "30-08-2026",
        },
        hours_report::ReportFormat::Xlsx,
        Some(1),
    )
    .await;

    assert_eq!(run.code, 1);
    assert!(run.err.contains("Error:"), "{}", run.err);
    assert!(dir_is_empty(dir.path()));
}

async fn run_export(
    server: &MockServer,
    dir: &std::path::Path,
    period: hours_report::ReportPeriod<'_>,
    format: hours_report::ReportFormat,
    user_id: Option<i64>,
) -> Result<hours_report::ExportedReport, hours_report::ExportError> {
    let client = ActiveCollabClient::new(comment_inst(&server.uri()), make_http());
    let request = hours_report::ReportRequest {
        period,
        format,
        today: report_today(),
        user_id,
        out_dir: dir,
    };
    hours_report::export_hours_report(&request, &client).await
}

#[tokio::test]
async fn hours_report_export_preset_requests_the_resolved_dates_and_returns_path_and_total() {
    let server = MockServer::start().await;
    mount_report_range(
        &server,
        "2026-10-01",
        "2026-10-31",
        ResponseTemplate::new(200).set_body_json(report_response()),
        1,
    )
    .await;
    let dir = TempDir::new().unwrap();

    let exported = run_export(
        &server,
        dir.path(),
        hours_report::ReportPeriod::Preset(hours_report::PeriodPreset::Month),
        hours_report::ReportFormat::Xlsx,
        Some(1),
    )
    .await
    .expect("export must succeed");

    server.verify().await;
    assert_eq!(
        exported.path,
        dir.path().join("hours-report-01-10-2026-31-10-2026.xlsx")
    );
    assert_eq!(exported.total, "1,5");
    assert!(exported.path.exists());
}

#[tokio::test]
async fn hours_report_export_csv_is_byte_identical_to_the_cli_file() {
    let server = MockServer::start().await;
    mount_report(
        &server,
        ResponseTemplate::new(200).set_body_json(report_response()),
        2,
    )
    .await;
    let cli_dir = TempDir::new().unwrap();
    let export_dir = TempDir::new().unwrap();
    let range = hours_report::ReportPeriod::Range {
        start: "01-08-2026",
        end: "30-08-2026",
    };

    let run = run_time_report(&server, cli_dir.path(), "01-08-2026", "30-08-2026", Some(1)).await;
    let exported = run_export(
        &server,
        export_dir.path(),
        range,
        hours_report::ReportFormat::Csv,
        Some(1),
    )
    .await
    .expect("export must succeed");

    assert_eq!(run.code, 0, "err: {}", run.err);
    let cli_bytes = std::fs::read(
        cli_dir
            .path()
            .join("hours-report-01-08-2026-30-08-2026.csv"),
    )
    .unwrap();
    assert_eq!(std::fs::read(&exported.path).unwrap(), cli_bytes);
}

#[tokio::test]
async fn hours_report_export_unauthorized_fails_without_a_file() {
    let server = MockServer::start().await;
    mount_report(&server, ResponseTemplate::new(401), 1).await;
    let dir = TempDir::new().unwrap();

    let result = run_export(
        &server,
        dir.path(),
        hours_report::ReportPeriod::Range {
            start: "01-08-2026",
            end: "30-08-2026",
        },
        hours_report::ReportFormat::Xlsx,
        Some(1),
    )
    .await;

    server.verify().await;
    assert_eq!(result, Err(hours_report::ExportError::Unauthorized));
    assert!(dir_is_empty(dir.path()));
}

#[tokio::test]
async fn hours_report_export_server_error_names_the_status_without_a_file() {
    let server = MockServer::start().await;
    mount_report(&server, ResponseTemplate::new(500), 1).await;
    let dir = TempDir::new().unwrap();

    let result = run_export(
        &server,
        dir.path(),
        hours_report::ReportPeriod::Range {
            start: "01-08-2026",
            end: "30-08-2026",
        },
        hours_report::ReportFormat::Xlsx,
        Some(1),
    )
    .await;

    server.verify().await;
    assert_eq!(result, Err(hours_report::ExportError::Http(500)));
    assert!(result.unwrap_err().to_string().contains("500"));
    assert!(dir_is_empty(dir.path()));
}

#[tokio::test]
async fn hours_report_export_without_a_user_id_fails_before_any_request() {
    let server = MockServer::start().await;
    mount_report(
        &server,
        ResponseTemplate::new(200).set_body_json(report_response()),
        0,
    )
    .await;
    let dir = TempDir::new().unwrap();

    let result = run_export(
        &server,
        dir.path(),
        hours_report::ReportPeriod::Range {
            start: "01-08-2026",
            end: "30-08-2026",
        },
        hours_report::ReportFormat::Csv,
        None,
    )
    .await;

    server.verify().await;
    assert_eq!(result, Err(hours_report::ExportError::MissingUserId));
    assert!(dir_is_empty(dir.path()));
}

#[tokio::test]
async fn hours_report_export_bad_range_is_a_usage_failure_before_any_request() {
    let server = MockServer::start().await;
    mount_report(
        &server,
        ResponseTemplate::new(200).set_body_json(report_response()),
        0,
    )
    .await;
    let dir = TempDir::new().unwrap();

    let result = run_export(
        &server,
        dir.path(),
        hours_report::ReportPeriod::Range {
            start: "30-08-2026",
            end: "01-08-2026",
        },
        hours_report::ReportFormat::Csv,
        Some(1),
    )
    .await;

    server.verify().await;
    assert!(
        matches!(result, Err(hours_report::ExportError::Usage(_))),
        "{result:?}"
    );
    assert!(dir_is_empty(dir.path()));
}

const ZONE_CHILD_MARKER: &str = "AC_HOURS_REPORT_ZONE_CHILD";

/// Re-runs itself in a child process whose zone is UTC+5 so the test process's
/// own environment is never mutated; the child performs the assertions.
#[test]
fn hours_report_hardening_reads_the_record_date_in_utc_whatever_the_zone() {
    if std::env::var_os(ZONE_CHILD_MARKER).is_some() {
        record_date_is_read_in_utc();
        return;
    }
    let test_name = format!(
        "{}::hours_report_hardening_reads_the_record_date_in_utc_whatever_the_zone",
        module_path!().split_once("::").map_or("", |(_, rest)| rest)
    );
    let output = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", &test_name, "--test-threads=1"])
        .env("TZ", "UTC-5")
        .env(ZONE_CHILD_MARKER, "1")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "child run failed:\n{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        String::from_utf8_lossy(&output.stdout).contains("1 passed"),
        "the child must actually run the test"
    );
}

fn record_date_is_read_in_utc() {
    let report = hours_report_fixture(serde_json::json!({
        "time_records": [
            {"id": 1, "value": 1.0, "record_date": DAY_ONE + 86_399, "summary": "", "parent_type": "Project", "parent_id": 5}
        ],
        "related": {}
    }));
    let csv = hours_report::render_hours_report_csv(&report);
    let xlsx_day = xlsx_date(&hours_report_xlsx_range(&report), 3, 3).date();

    assert!(hours_report_lines(&csv)[3].ends_with(";03/08/26"), "{csv}");
    assert_eq!(
        xlsx_day,
        chrono::NaiveDate::from_ymd_opt(2026, 8, 3).unwrap()
    );
}

fn xlsx_part(bytes: &[u8], name: &str) -> String {
    use std::io::Read;
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut text = String::new();
    archive
        .by_name(name)
        .unwrap()
        .read_to_string(&mut text)
        .unwrap();
    text
}

fn xml_attr(tag: &str, name: &str) -> Option<String> {
    let pattern = regex::Regex::new(&format!(r#"\b{name}="([^"]*)""#)).unwrap();
    pattern.captures(tag).map(|c| c[1].to_string())
}

/// Style index (`s`) of every cell in the sheet, keyed by its reference.
fn xlsx_cell_styles(sheet: &str) -> Vec<(String, usize)> {
    let cell = regex::Regex::new(r"<c [^>]*>").unwrap();
    cell.find_iter(sheet)
        .map(|m| {
            let tag = m.as_str();
            (
                xml_attr(tag, "r").unwrap(),
                xml_attr(tag, "s").map_or(0, |s| s.parse().unwrap()),
            )
        })
        .collect()
}

/// `(numFmtId, fontId)` of every cell format, in style-index order.
fn xlsx_cell_formats(styles: &str) -> Vec<(u32, usize)> {
    let block = regex::Regex::new(r"(?s)<cellXfs[^>]*>(.*?)</cellXfs>").unwrap();
    let xf = regex::Regex::new(r"<xf [^>]*>").unwrap();
    let inner = &block.captures(styles).unwrap()[1];
    xf.find_iter(inner)
        .map(|m| {
            (
                xml_attr(m.as_str(), "numFmtId").unwrap().parse().unwrap(),
                xml_attr(m.as_str(), "fontId").unwrap().parse().unwrap(),
            )
        })
        .collect()
}

fn xlsx_font_is_bold(styles: &str, font_id: usize) -> bool {
    let block = regex::Regex::new(r"(?s)<fonts[^>]*>(.*?)</fonts>").unwrap();
    let font = regex::Regex::new(r"(?s)<font>(.*?)</font>|<font/>").unwrap();
    let inner = &block.captures(styles).unwrap()[1];
    let bold = font
        .find_iter(inner)
        .nth(font_id)
        .is_some_and(|m| m.as_str().contains("<b/>"));
    bold
}

fn xlsx_format_code(styles: &str, num_fmt_id: u32) -> Option<String> {
    let fmt = regex::Regex::new(r"<numFmt [^>]*>").unwrap();
    let code = fmt
        .find_iter(styles)
        .find(|m| xml_attr(m.as_str(), "numFmtId") == Some(num_fmt_id.to_string()))
        .and_then(|m| xml_attr(m.as_str(), "formatCode"));
    code
}

#[test]
fn hours_report_xlsx_style_dates_use_the_short_format_and_the_header_is_bold() {
    let bytes = hours_report::render_hours_report_xlsx(&xlsx_fixture()).unwrap();
    let styles = xlsx_part(&bytes, "xl/styles.xml");
    let sheet = xlsx_part(&bytes, "xl/worksheets/sheet1.xml");
    let formats = xlsx_cell_formats(&styles);
    let cells = xlsx_cell_styles(&sheet);

    let date_cells: Vec<_> = cells
        .iter()
        .filter(|(r, _)| r.starts_with('D') && r != "D3")
        .collect();
    assert!(!date_cells.is_empty(), "the fixture must have date cells");
    for (reference, style) in date_cells {
        let (num_fmt, _) = formats[*style];
        assert_eq!(
            xlsx_format_code(&styles, num_fmt).as_deref(),
            Some("dd/mm/yy"),
            "{reference} must use the short date format"
        );
    }
    for (reference, style) in cells
        .iter()
        .filter(|(r, _)| r.trim_start_matches(|c: char| c.is_ascii_alphabetic()) == "3")
    {
        let (_, font) = formats[*style];
        assert!(
            xlsx_font_is_bold(&styles, font),
            "header cell {reference} must be bold"
        );
    }
}

fn atomic_report_run_dir() -> (TempDir, std::path::PathBuf) {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("hours-report-01-08-2026-30-08-2026.csv");
    (dir, file)
}

#[tokio::test]
async fn hours_report_hardening_failed_write_keeps_the_existing_report_and_leaves_no_temp_file() {
    let server = MockServer::start().await;
    mount_report(
        &server,
        ResponseTemplate::new(200).set_body_json(report_response()),
        1,
    )
    .await;
    let (dir, file) = atomic_report_run_dir();
    std::fs::write(&file, "previous report").unwrap();
    std::fs::create_dir(
        dir.path()
            .join("hours-report-01-08-2026-30-08-2026.csv.tmp"),
    )
    .unwrap();

    let run = run_time_report(&server, dir.path(), "01-08-2026", "30-08-2026", Some(1)).await;

    assert_eq!(run.code, 1);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "previous report");
}

#[tokio::test]
async fn hours_report_hardening_failed_rename_cleans_the_temp_file() {
    let server = MockServer::start().await;
    mount_report(
        &server,
        ResponseTemplate::new(200).set_body_json(report_response()),
        1,
    )
    .await;
    let (dir, file) = atomic_report_run_dir();
    std::fs::create_dir(&file).unwrap();
    std::fs::write(file.join("keep"), "x").unwrap();

    let run = run_time_report(&server, dir.path(), "01-08-2026", "30-08-2026", Some(1)).await;

    assert_eq!(run.code, 1);
    assert_eq!(
        report_file_names(dir.path()),
        ["hours-report-01-08-2026-30-08-2026.csv"]
    );
}

#[tokio::test]
async fn hours_report_hardening_success_leaves_only_the_report() {
    let server = MockServer::start().await;
    mount_report(
        &server,
        ResponseTemplate::new(200).set_body_json(report_response()),
        1,
    )
    .await;
    let (dir, _file) = atomic_report_run_dir();

    let run = run_time_report(&server, dir.path(), "01-08-2026", "30-08-2026", Some(1)).await;

    assert_eq!(run.code, 0, "err: {}", run.err);
    assert_eq!(
        report_file_names(dir.path()),
        ["hours-report-01-08-2026-30-08-2026.csv"]
    );
}

#[test]
fn hours_report_hardening_related_key_as_array_or_null_parses_as_empty() {
    for empty in ["[]", "null"] {
        for key in ["Project", "Task"] {
            let other = if key == "Project" { "Task" } else { "Project" };
            let body = format!(
                r#"{{"time_records":[{{"id":1,"value":1.0,"record_date":1785715200,"summary":"","parent_type":"Project","parent_id":5}}],
                    "related":{{"{other}":{{}},"{key}":{empty}}}}}"#
            );
            let report: crate::models::TimeRecordsReport = serde_json::from_str(&body).unwrap();
            assert!(report.related.projects.is_empty() && report.related.tasks.is_empty());
        }
    }
    let report = hours_report_fixture(serde_json::json!({
        "time_records": [
            {"id": 1, "value": 1.0, "record_date": DAY_ONE, "summary": "", "parent_type": "Project", "parent_id": 5}
        ],
        "related": {"Project": {"5": {"id": 5, "name": "P"}}, "Task": []}
    }));
    let lines = hours_report_lines(&hours_report::render_hours_report_csv(&report));
    assert_eq!(lines[3], "P;;1;03/08/26");
}

#[test]
fn hours_report_hardening_non_empty_array_or_entity_without_id_is_a_parse_error() {
    for related in [
        r#"{"Project":[{"id":5,"name":"P"}]}"#,
        r#"{"Task":[{"id":1,"project_id":5,"name":"T"}]}"#,
        r#"{"Project":{"5":{"name":"P"}}}"#,
        r#"{"Task":{"1":{"project_id":5,"name":"T"}}}"#,
    ] {
        let body = format!(r#"{{"time_records":[],"related":{related}}}"#);
        assert!(
            serde_json::from_str::<crate::models::TimeRecordsReport>(&body).is_err(),
            "{body}"
        );
    }
}

fn resolved_period(preset: hours_report::PeriodPreset, today: (i32, u32, u32)) -> (String, String) {
    let today = chrono::NaiveDate::from_ymd_opt(today.0, today.1, today.2).unwrap();
    let (from, to) = hours_report::resolve_period(preset, today);
    (
        from.format("%d-%m-%Y").to_string(),
        to.format("%d-%m-%Y").to_string(),
    )
}

#[test]
fn hours_report_period_month_spans_the_whole_month() {
    use hours_report::PeriodPreset::Month;
    for (today, from, to) in [
        ((2026, 10, 30), "01-10-2026", "31-10-2026"),
        ((2026, 2, 10), "01-02-2026", "28-02-2026"),
        ((2028, 2, 10), "01-02-2028", "29-02-2028"),
        ((2026, 12, 31), "01-12-2026", "31-12-2026"),
        ((2026, 9, 1), "01-09-2026", "30-09-2026"),
    ] {
        assert_eq!(
            resolved_period(Month, today),
            (from.to_string(), to.to_string()),
            "today {today:?}"
        );
    }
}

#[test]
fn hours_report_period_fortnight_splits_at_the_fifteenth() {
    use hours_report::PeriodPreset::Fortnight;
    for (today, from, to) in [
        ((2026, 10, 1), "01-10-2026", "15-10-2026"),
        ((2026, 10, 15), "01-10-2026", "15-10-2026"),
        ((2026, 10, 16), "16-10-2026", "31-10-2026"),
        ((2026, 9, 20), "16-09-2026", "30-09-2026"),
        ((2026, 2, 28), "16-02-2026", "28-02-2026"),
        ((2026, 12, 31), "16-12-2026", "31-12-2026"),
    ] {
        assert_eq!(
            resolved_period(Fortnight, today),
            (from.to_string(), to.to_string()),
            "today {today:?}"
        );
    }
}

#[test]
fn hours_report_period_week_runs_monday_to_sunday() {
    use hours_report::PeriodPreset::Week;
    for (today, from, to) in [
        ((2026, 10, 26), "26-10-2026", "01-11-2026"),
        ((2026, 11, 1), "26-10-2026", "01-11-2026"),
        ((2026, 10, 30), "26-10-2026", "01-11-2026"),
        ((2026, 12, 31), "28-12-2026", "03-01-2027"),
    ] {
        assert_eq!(
            resolved_period(Week, today),
            (from.to_string(), to.to_string()),
            "today {today:?}"
        );
    }
}

fn mine_hours_instance(server: &MockServer) -> Instance {
    Instance {
        name: "hours".to_owned(),
        base_url: server.uri(),
        email: "x@x.com".to_owned(),
        token: "tok".to_owned(),
        user_id: Some(42),
    }
}

async fn mount_mine_tasks(server: &MockServer, tasks: serde_json::Value) {
    Mock::given(method("GET"))
        .and(path("/api/v1/users/42/tasks"))
        .respond_with(ResponseTemplate::new(200).set_body_json(tasks_response(tasks)))
        .mount(server)
        .await;
}

async fn mount_mine_records(server: &MockServer, response: ResponseTemplate) {
    Mock::given(method("GET"))
        .and(path("/api/v1/users/42/time-records/filtered-by-date"))
        .respond_with(response)
        .mount(server)
        .await;
}

async fn mount_mine_total(
    server: &MockServer,
    project: i64,
    task: i64,
    response: ResponseTemplate,
) {
    Mock::given(method("GET"))
        .and(path(format!("/api/v1/projects/{project}/tasks/{task}")))
        .respond_with(response)
        .mount(server)
        .await;
}

async fn mine_json_run(server: &MockServer) -> (i32, serde_json::Value) {
    let (_dir, store) = make_store();
    InstanceRepository::new(store.conn())
        .save(&mine_hours_instance(server))
        .unwrap();
    let repo = InstanceRepository::new(store.conn());
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let outcome = mine_core(
        &repo,
        &make_http(),
        None,
        &no_filter(),
        true,
        false,
        &mut out,
        &mut err,
    )
    .await;
    let code = mine_outcome_code(outcome);
    let value = serde_json::from_str(output_str(&out).trim()).unwrap_or(serde_json::Value::Null);
    (code, value)
}

fn record(id: i64, value: f64, parent_type: &str, parent_id: i64) -> serde_json::Value {
    serde_json::json!({
        "id": id, "value": value, "record_date": 1_762_819_200,
        "summary": "", "parent_type": parent_type, "parent_id": parent_id
    })
}

fn two_open_tasks() -> serde_json::Value {
    serde_json::json!([
        { "id": 10, "task_number": 1, "name": "A", "project_id": 5, "estimate": 4.0 },
        { "id": 11, "task_number": 2, "name": "B", "project_id": 5, "estimate": 0.0 }
    ])
}

#[tokio::test]
async fn mine_week_hours_sums_the_users_task_records_of_the_task() {
    let server = MockServer::start().await;
    mount_mine_tasks(&server, two_open_tasks()).await;
    mount_mine_records(
        &server,
        ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "time_records": [
                record(1, 1.5, "Task", 10),
                record(2, 2.0, "Task", 10),
                record(3, 9.0, "Task", 99),
                record(4, 8.0, "Project", 11)
            ],
            "related": []
        })),
    )
    .await;
    let (code, v) = mine_json_run(&server).await;
    assert_eq!(code, 0);
    assert_eq!(v["tasks"][0]["logged_week_hours"], "3.5");
    assert_eq!(v["tasks"][1]["logged_week_hours"], "0");
}

#[tokio::test]
async fn mine_week_hours_is_unknown_when_the_records_request_fails() {
    for status in [500u16, 401] {
        let server = MockServer::start().await;
        mount_mine_tasks(&server, two_open_tasks()).await;
        mount_mine_records(&server, ResponseTemplate::new(status)).await;
        let (code, v) = mine_json_run(&server).await;
        assert_eq!(code, 0, "status {status}");
        assert_eq!(v["count"], 2, "status {status}: list must survive");
        for task in v["tasks"].as_array().unwrap() {
            assert!(task["logged_week_hours"].is_null(), "status {status}");
        }
    }
}

#[tokio::test]
async fn mine_week_hours_requests_this_weeks_range_once_per_instance() {
    let (from, to) = resolve_period(PeriodPreset::Week, chrono::Local::now().date_naive());
    let server = MockServer::start().await;
    mount_mine_tasks(&server, two_open_tasks()).await;
    Mock::given(method("GET"))
        .and(path("/api/v1/users/42/time-records/filtered-by-date"))
        .and(wiremock::matchers::query_param(
            "from",
            from.format("%Y-%m-%d").to_string(),
        ))
        .and(wiremock::matchers::query_param(
            "to",
            to.format("%Y-%m-%d").to_string(),
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "time_records": [record(1, 2.5, "Task", 10)],
            "related": []
        })))
        .expect(1)
        .mount(&server)
        .await;
    let (_, v) = mine_json_run(&server).await;
    assert_eq!(v["tasks"][0]["logged_week_hours"], "2.5");
    server.verify().await;
}

#[tokio::test]
async fn mine_total_hours_is_the_tracked_time_of_the_task_payload() {
    let server = MockServer::start().await;
    mount_mine_tasks(&server, two_open_tasks()).await;
    mount_mine_total(
        &server,
        5,
        10,
        ResponseTemplate::new(200).set_body_json(serde_json::json!({ "tracked_time": 7.25 })),
    )
    .await;
    mount_mine_total(
        &server,
        5,
        11,
        ResponseTemplate::new(200).set_body_json(serde_json::json!({ "tracked_time": 0 })),
    )
    .await;
    let (_, v) = mine_json_run(&server).await;
    assert_eq!(v["tasks"][0]["logged_total_hours"], "7.25");
    assert_eq!(v["tasks"][1]["logged_total_hours"], "0");
}

#[tokio::test]
async fn mine_total_hours_is_unknown_for_a_failing_task_and_filled_for_the_rest() {
    for status in [500u16, 404, 401] {
        let server = MockServer::start().await;
        mount_mine_tasks(&server, two_open_tasks()).await;
        mount_mine_total(&server, 5, 10, ResponseTemplate::new(status)).await;
        mount_mine_total(
            &server,
            5,
            11,
            ResponseTemplate::new(200).set_body_json(serde_json::json!({ "tracked_time": 3 })),
        )
        .await;
        let (code, v) = mine_json_run(&server).await;
        assert_eq!(code, 0, "status {status}");
        assert_eq!(v["count"], 2, "status {status}: list must survive");
        assert!(
            v["tasks"][0]["logged_total_hours"].is_null(),
            "status {status}"
        );
        assert_eq!(v["tasks"][1]["logged_total_hours"], "3", "status {status}");
    }
}

#[tokio::test]
async fn mine_total_hours_is_unknown_without_tracked_time_or_with_an_unreadable_payload() {
    let server = MockServer::start().await;
    mount_mine_tasks(&server, two_open_tasks()).await;
    mount_mine_total(
        &server,
        5,
        10,
        ResponseTemplate::new(200).set_body_json(serde_json::json!({ "id": 10 })),
    )
    .await;
    mount_mine_total(
        &server,
        5,
        11,
        ResponseTemplate::new(200).set_body_string("not json"),
    )
    .await;
    let (_, v) = mine_json_run(&server).await;
    assert_eq!(v["count"], 2);
    assert!(v["tasks"][0]["logged_total_hours"].is_null());
    assert!(v["tasks"][1]["logged_total_hours"].is_null());
}

#[tokio::test]
async fn mine_json_keeps_existing_keys_and_adds_the_four_hour_keys() {
    let server = MockServer::start().await;
    mount_mine_tasks(
        &server,
        serde_json::json!([
            { "id": 10, "task_number": 1, "name": "A", "project_id": 5, "estimate": 4.0, "due_on": 1_762_819_200 },
            { "id": 11, "task_number": 2, "name": "B", "project_id": 5, "estimate": 0.0 },
            { "id": 12, "task_number": 3, "name": "C", "project_id": 5 }
        ]),
    )
    .await;
    mount_mine_records(
        &server,
        ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "time_records": [record(1, 1.5, "Task", 10)], "related": []
        })),
    )
    .await;
    mount_mine_total(
        &server,
        5,
        10,
        ResponseTemplate::new(200).set_body_json(serde_json::json!({ "tracked_time": 7.25 })),
    )
    .await;
    let (code, v) = mine_json_run(&server).await;
    assert_eq!(code, 0);
    let first = v["tasks"][0].as_object().unwrap();
    let mut keys: Vec<&str> = first.keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(
        keys,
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
    assert_eq!(first["estimate_hours"], "4");
    assert_eq!(first["due_on"], "2025-11-11");
    assert_eq!(first["logged_week_hours"], "1.5");
    assert_eq!(first["logged_total_hours"], "7.25");
    for idx in [1, 2] {
        assert!(v["tasks"][idx]["estimate_hours"].is_null(), "task {idx}");
    }
    assert!(v["tasks"][1]["due_on"].is_null());
}

fn mine_date(y: i32, m: u32, d: u32) -> chrono::NaiveDate {
    chrono::NaiveDate::from_ymd_opt(y, m, d).unwrap()
}

#[tokio::test]
async fn mine_week_hours_requests_the_monday_to_sunday_range_of_the_given_day() {
    let cases = [
        ((2026, 11, 11), "2026-11-09", "2026-11-15"),
        ((2026, 11, 15), "2026-11-09", "2026-11-15"),
        ((2026, 11, 16), "2026-11-16", "2026-11-22"),
        ((2026, 12, 30), "2026-12-28", "2027-01-03"),
    ];
    for ((y, m, d), from, to) in cases {
        let server = MockServer::start().await;
        mount_mine_tasks(&server, two_open_tasks()).await;
        Mock::given(method("GET"))
            .and(path("/api/v1/users/42/time-records/filtered-by-date"))
            .and(wiremock::matchers::query_param("from", from))
            .and(wiremock::matchers::query_param("to", to))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "time_records": [record(1, 2.5, "Task", 10)],
                "related": []
            })))
            .expect(1)
            .mount(&server)
            .await;
        let rows = super::mine::fetch_mine_rows_checked_on(
            &[mine_hours_instance(&server)],
            &make_http(),
            mine_date(y, m, d),
            &no_filter(),
        )
        .await
        .unwrap();
        assert_eq!(
            rows[0].logged_week,
            Some(2.5),
            "range {from}..{to} was not requested for {y}-{m}-{d}"
        );
    }
}

#[tokio::test]
async fn mine_week_hours_is_zero_without_records_and_unknown_for_an_unreadable_body() {
    let server = MockServer::start().await;
    mount_mine_tasks(&server, two_open_tasks()).await;
    mount_mine_records(
        &server,
        ResponseTemplate::new(200)
            .set_body_json(serde_json::json!({ "time_records": [], "related": [] })),
    )
    .await;
    let (_, v) = mine_json_run(&server).await;
    assert_eq!(v["tasks"][0]["logged_week_hours"], "0");

    let broken = MockServer::start().await;
    mount_mine_tasks(&broken, two_open_tasks()).await;
    mount_mine_records(
        &broken,
        ResponseTemplate::new(200).set_body_string("<html>"),
    )
    .await;
    let (code, v) = mine_json_run(&broken).await;
    assert_eq!(code, 0);
    assert_eq!(v["count"], 2);
    assert!(v["tasks"][0]["logged_week_hours"].is_null());
}

#[tokio::test]
async fn mine_week_hours_are_rounded_to_two_decimals() {
    let cases: [(&[f64], &str); 7] = [
        (&[0.1, 0.2], "0.3"),
        (&[1.5, 2.0], "3.5"),
        (&[0.125], "0.13"),
        (&[0.124], "0.12"),
        (&[0.004], "0"),
        (&[7.333], "7.33"),
        (&[], "0"),
    ];
    for (values, want) in cases {
        let server = MockServer::start().await;
        mount_mine_tasks(&server, two_open_tasks()).await;
        let records: Vec<serde_json::Value> = values
            .iter()
            .enumerate()
            .map(|(i, v)| record(i as i64 + 1, *v, "Task", 10))
            .collect();
        mount_mine_records(
            &server,
            ResponseTemplate::new(200)
                .set_body_json(serde_json::json!({ "time_records": records, "related": [] })),
        )
        .await;
        let (_, v) = mine_json_run(&server).await;
        assert_eq!(
            v["tasks"][0]["logged_week_hours"], want,
            "records {values:?}"
        );
    }
}

#[tokio::test]
async fn mine_week_hours_are_unknown_without_a_user_id_and_the_list_is_kept() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path_regex("filtered-by-date"))
        .respond_with(ResponseTemplate::new(200))
        .expect(0)
        .mount(&server)
        .await;
    let mut inst = mine_hours_instance(&server);
    inst.user_id = None;
    let rows = super::mine::fill_task_hours(
        &inst,
        &make_http(),
        vec![crate::models::MineTask::from_api(
            &serde_json::json!({ "id": 10, "project_id": 5, "estimate": 4.0 }),
            "hours",
        )
        .unwrap()],
        mine_date(2026, 11, 11),
        &crate::board::BoardMapping::default(),
    )
    .await;
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].logged_week, None);
    server.verify().await;
}

#[tokio::test]
async fn mine_total_hours_is_unknown_when_the_server_is_unreachable() {
    let dead = Instance {
        name: "dead".to_owned(),
        base_url: "http://127.0.0.1:1".to_owned(),
        email: "x@x.com".to_owned(),
        token: "tok".to_owned(),
        user_id: Some(42),
    };
    let rows = super::mine::fill_task_hours(
        &dead,
        &make_http(),
        vec![crate::models::MineTask::from_api(
            &serde_json::json!({ "id": 10, "project_id": 5, "estimate": 4.0 }),
            "dead",
        )
        .unwrap()],
        mine_date(2026, 11, 11),
        &crate::board::BoardMapping::default(),
    )
    .await;
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].logged_total, None);
    assert_eq!(rows[0].logged_week, None);
    assert_eq!(rows[0].estimate, Some(4.0));
}

/// Switches the process-wide language to pt_BR and restores en on drop, so an
/// assertion failure cannot leak pt_BR into a later test.
struct PtBrLanguage;

impl PtBrLanguage {
    fn on() -> Self {
        set_language("pt_BR");
        PtBrLanguage
    }
}

impl Drop for PtBrLanguage {
    fn drop(&mut self) {
        set_language("en");
    }
}

type Captured = (i32, String, String);

fn captured(status: i32, out: &[u8], err: &[u8]) -> Captured {
    (
        status,
        output_str(out).to_owned(),
        output_str(err).to_owned(),
    )
}

fn run_setup_language(code: Option<&str>) -> Captured {
    let (_dir, store) = make_store();
    let settings = SettingsRepository::new(store.conn());
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let status = setup_language(&settings, code, &mut out, &mut err);
    captured(status, &out, &err)
}

fn run_setup_theme(code: Option<&str>) -> Captured {
    let (_dir, store) = make_store();
    let settings = SettingsRepository::new(store.conn());
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let status = setup_theme(&settings, code, &mut out, &mut err);
    captured(status, &out, &err)
}

fn run_setup_remove(name: &str, existing: bool) -> Captured {
    let (_dir, store) = make_store();
    if existing {
        sample_instance(&store, name);
    }
    let repo = InstanceRepository::new(store.conn());
    let cache = TaskCache::new(store.conn());
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let status = setup_remove(&repo, &cache, name, &mut out, &mut err);
    captured(status, &out, &err)
}

async fn run_setup_test_named(name: &str) -> Captured {
    let (_dir, store) = make_store();
    let repo = InstanceRepository::new(store.conn());
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let status = setup_test(&repo, Some(name), make_http(), &mut out, &mut err).await;
    captured(status, &out, &err)
}

async fn run_connectivity_rows(base_url: &str) -> String {
    let (_dir, store) = make_store();
    let inst = Instance {
        name: "inst".to_owned(),
        base_url: base_url.to_owned(),
        email: String::new(),
        token: "tok".to_owned(),
        user_id: None,
    };
    InstanceRepository::new(store.conn()).save(&inst).unwrap();
    let repo = InstanceRepository::new(store.conn());
    let (mut out, mut err) = (Vec::new(), Vec::new());
    setup_test(&repo, None, make_http(), &mut out, &mut err).await;
    output_str(&out).to_owned()
}

async fn mount_token_exchange(server: &MockServer, body: serde_json::Value) {
    Mock::given(method("POST"))
        .and(path("/api/v1/issue-token"))
        .respond_with(ResponseTemplate::new(200).set_body_json(body))
        .mount(server)
        .await;
}

async fn mount_users_and_projects(server: &MockServer, projects_status: u16) {
    Mock::given(method("GET"))
        .and(path("/api/v1/users"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!([])))
        .mount(server)
        .await;
    Mock::given(method("GET"))
        .and(path("/api/v1/projects"))
        .respond_with(ResponseTemplate::new(projects_status).set_body_json(serde_json::json!([])))
        .mount(server)
        .await;
}

async fn run_setup_add(name: &str, url: &str, check_connectivity: bool) -> Captured {
    let (_dir, store) = make_store();
    let repo = InstanceRepository::new(store.conn());
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let status = setup_add(
        SetupAddFields {
            name: Some(name.to_owned()),
            url: Some(url.to_owned()),
            email: Some("u@u.com".to_owned()),
        },
        Some("pw".to_owned()),
        &repo,
        make_http(),
        check_connectivity,
        &mut out,
        &mut err,
    )
    .await;
    captured(status, &out, &err)
}

#[tokio::test]
async fn setup_add_empty_name_url_or_email_each_return_exit2_with_required_message() {
    let cases = [
        ("", "https://x.com", "a@b.com"),
        ("work", "", "a@b.com"),
        ("work", "https://x.com", ""),
    ];
    for (name, url, email) in cases {
        let (_dir, store) = make_store();
        let repo = InstanceRepository::new(store.conn());
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let code = setup_add(
            SetupAddFields {
                name: Some(name.to_owned()),
                url: Some(url.to_owned()),
                email: Some(email.to_owned()),
            },
            Some("pw".to_owned()),
            &repo,
            make_http(),
            false,
            &mut out,
            &mut err,
        )
        .await;
        assert_eq!(code, 2, "case {name:?} {url:?} {email:?}");
        assert_eq!(
            output_str(&err),
            "Error: --name, --url and --email are required.\n",
            "case {name:?} {url:?} {email:?}"
        );
        assert_eq!(output_str(&out), "");
    }
}

#[tokio::test]
async fn setup_add_missing_password_prints_exact_message() {
    let (status, _, err) = run_setup_add_with_password("n", "https://x.com", None).await;
    assert_eq!(status, 2);
    assert_eq!(err, "Error: password is required.\n");
}

async fn run_setup_add_with_password(name: &str, url: &str, password: Option<&str>) -> Captured {
    let (_dir, store) = make_store();
    let repo = InstanceRepository::new(store.conn());
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let status = setup_add(
        SetupAddFields {
            name: Some(name.to_owned()),
            url: Some(url.to_owned()),
            email: Some("u@u.com".to_owned()),
        },
        password.map(str::to_owned),
        &repo,
        make_http(),
        false,
        &mut out,
        &mut err,
    )
    .await;
    captured(status, &out, &err)
}

const UNREACHABLE_URL: &str = "http://127.0.0.1:1";

fn client_for(base_url: &str) -> ActiveCollabClient {
    let inst = Instance {
        name: "inst".to_owned(),
        base_url: base_url.to_owned(),
        email: "u@u.com".to_owned(),
        token: "tok".to_owned(),
        user_id: None,
    };
    ActiveCollabClient::new(inst, make_http())
}

/// The Display text of the transport error the real client reports for an
/// unroutable loopback port; the expected value for every printed error line.
async fn unreachable_projects_error() -> String {
    let err = client_for(UNREACHABLE_URL).test_connectivity().await;
    err.expect_err("port 1 refuses connections").to_string()
}

async fn unreachable_exchange_error() -> String {
    let result = client_for(UNREACHABLE_URL)
        .exchange_token(UNREACHABLE_URL, "u@u.com", "pw")
        .await;
    result.expect_err("port 1 refuses connections").to_string()
}

async fn run_connectivity_check_output(base_url: &str) -> String {
    let mut out = Vec::new();
    setup::run_connectivity_check(&client_for(base_url), &mut out).await;
    output_str(&out).to_owned()
}

fn ok_token() -> serde_json::Value {
    serde_json::json!({ "is_ok": true, "token": "tok" })
}

#[test]
fn setup_remove_message_is_translated_with_value_filled() {
    let _lang = PtBrLanguage::on();
    let (status, out, _) = run_setup_remove("{code}", true);
    assert_eq!(status, 0);
    assert_eq!(out, "Instância '{code}' removida.\n");
}

#[test]
fn setup_remove_message_stays_english_under_en() {
    let (status, out, _) = run_setup_remove("work", true);
    assert_eq!(status, 0);
    assert_eq!(out, "Instance 'work' removed.\n");
}

#[test]
fn setup_remove_not_found_is_translated_and_keeps_non_ascii_name() {
    let _lang = PtBrLanguage::on();
    let (status, _, err) = run_setup_remove("ação", false);
    assert_eq!(status, 2);
    assert_eq!(err, "Erro: instância 'ação' não encontrada.\n");
}

#[test]
fn setup_remove_not_found_stays_english_under_en() {
    let (status, _, err) = run_setup_remove("ação", false);
    assert_eq!(status, 2);
    assert_eq!(err, "Error: instance 'ação' not found.\n");
}

#[test]
fn setup_language_messages_are_translated_with_values_filled() {
    let _lang = PtBrLanguage::on();
    assert_eq!(run_setup_language(None).1, "Idioma atual: en\n");
    assert_eq!(
        run_setup_language(Some("pt_BR")).1,
        "Idioma definido como 'pt_BR'.\n"
    );
}

#[test]
fn setup_language_unsupported_is_translated_and_value_is_not_refilled() {
    let _lang = PtBrLanguage::on();
    let (status, _, err) = run_setup_language(Some("{supported}"));
    assert_eq!(status, 2);
    assert_eq!(
        err,
        "Erro: idioma não suportado '{supported}'. Suportados: en, pt_BR.\n"
    );
}

#[test]
fn setup_language_unsupported_prints_placeholder_like_code_literally_under_en() {
    let (status, _, err) = run_setup_language(Some("{supported}"));
    assert_eq!(status, 2);
    assert_eq!(
        err,
        "Error: unsupported language '{supported}'. Supported: en, pt_BR.\n"
    );
}

#[test]
fn setup_theme_unsupported_prints_placeholder_like_code_literally_under_en() {
    let (status, _, err) = run_setup_theme(Some("{list}"));
    assert_eq!(status, 2);
    assert_eq!(
        err,
        "Error: unsupported theme '{list}'. Supported: angie, slate, nord.\n"
    );
}

#[test]
fn setup_language_messages_stay_english_under_en() {
    assert_eq!(run_setup_language(None).1, "Current language: en\n");
    assert_eq!(
        run_setup_language(Some("pt_BR")).1,
        "Language set to 'pt_BR'.\n"
    );
    assert_eq!(
        run_setup_language(Some("xx")).2,
        "Error: unsupported language 'xx'. Supported: en, pt_BR.\n"
    );
}

#[test]
fn setup_theme_messages_are_translated_with_values_filled() {
    let _lang = PtBrLanguage::on();
    assert_eq!(run_setup_theme(None).1, "Tema atual: angie\n");
    assert_eq!(
        run_setup_theme(Some("slate")).1,
        "Tema definido para 'slate'.\n"
    );
}

#[test]
fn setup_theme_unsupported_is_translated_and_value_is_not_refilled() {
    let _lang = PtBrLanguage::on();
    let (status, _, err) = run_setup_theme(Some("{list}"));
    assert_eq!(status, 2);
    assert_eq!(
        err,
        "Erro: tema '{list}' não suportado. Suportados: angie, slate, nord.\n"
    );
}

#[test]
fn setup_theme_messages_stay_english_under_en() {
    assert_eq!(run_setup_theme(None).1, "Current theme: angie\n");
    assert_eq!(run_setup_theme(Some("nord")).1, "Theme set to 'nord'.\n");
    assert_eq!(
        run_setup_theme(Some("neon")).2,
        "Error: unsupported theme 'neon'. Supported: angie, slate, nord.\n"
    );
}

#[tokio::test]
async fn setup_test_not_found_is_translated_with_placeholder_like_name_literal() {
    let _lang = PtBrLanguage::on();
    let (status, _, err) = run_setup_test_named("{name}").await;
    assert_eq!(status, 2);
    assert_eq!(err, "Erro: instância '{name}' não encontrada.\n");
}

#[tokio::test]
async fn setup_test_not_found_stays_english_under_en() {
    let (_, _, err) = run_setup_test_named("ação").await;
    assert_eq!(err, "Error: instance 'ação' not found.\n");
}

#[tokio::test]
async fn setup_test_results_are_translated_under_pt_br() {
    let ok = MockServer::start().await;
    mount_users_and_projects(&ok, 200).await;
    let denied = MockServer::start().await;
    mount_users_and_projects(&denied, 403).await;

    let _lang = PtBrLanguage::on();
    assert_eq!(run_connectivity_rows(&ok.uri()).await, "  inst: OK (200)\n");
    assert_eq!(
        run_connectivity_rows(&denied.uri()).await,
        "  inst: FALHOU (HTTP 403)\n"
    );
    let exc = unreachable_projects_error().await;
    assert_eq!(
        run_connectivity_rows(UNREACHABLE_URL).await,
        format!("  inst: FALHOU ({exc})\n")
    );
}

#[tokio::test]
async fn setup_test_results_stay_english_under_en() {
    let ok = MockServer::start().await;
    mount_users_and_projects(&ok, 200).await;
    let denied = MockServer::start().await;
    mount_users_and_projects(&denied, 403).await;

    assert_eq!(run_connectivity_rows(&ok.uri()).await, "  inst: OK (200)\n");
    assert_eq!(
        run_connectivity_rows(&denied.uri()).await,
        "  inst: FAILED (HTTP 403)\n"
    );
    let exc = unreachable_projects_error().await;
    assert_eq!(
        run_connectivity_rows(UNREACHABLE_URL).await,
        format!("  inst: FAILED ({exc})\n")
    );
}

#[tokio::test]
async fn setup_add_saved_message_is_translated_with_placeholder_like_name_literal() {
    let server = MockServer::start().await;
    mount_token_exchange(&server, ok_token()).await;
    mount_users_and_projects(&server, 200).await;

    let _lang = PtBrLanguage::on();
    let (status, out, _) = run_setup_add("{code}", &server.uri(), false).await;
    assert_eq!(status, 0);
    assert_eq!(out, "Instância '{code}' salva.\n");
}

#[tokio::test]
async fn setup_add_saved_message_stays_english_under_en() {
    let server = MockServer::start().await;
    mount_token_exchange(&server, ok_token()).await;
    mount_users_and_projects(&server, 200).await;

    let (status, out, _) = run_setup_add("ação", &server.uri(), false).await;
    assert_eq!(status, 0);
    assert_eq!(out, "Instance 'ação' saved.\n");
}

#[tokio::test]
async fn setup_add_token_failure_detail_is_translated_and_kept_literal() {
    let server = MockServer::start().await;
    mount_token_exchange(
        &server,
        serde_json::json!({ "is_ok": false, "message": "bad {status} ação" }),
    )
    .await;

    let _lang = PtBrLanguage::on();
    let (status, _, err) = run_setup_add("n", &server.uri(), false).await;
    assert_eq!(status, 1);
    assert_eq!(err, "Erro: bad {status} ação\n");
}

#[tokio::test]
async fn setup_add_token_failure_detail_stays_english_under_en() {
    let server = MockServer::start().await;
    mount_token_exchange(
        &server,
        serde_json::json!({ "is_ok": false, "message": "bad" }),
    )
    .await;

    let (_, _, err) = run_setup_add("n", &server.uri(), false).await;
    assert_eq!(err, "Error: bad\n");
}

#[tokio::test]
async fn setup_add_exchange_transport_error_is_translated_under_pt_br() {
    let _lang = PtBrLanguage::on();
    let (status, _, err) = run_setup_add("n", UNREACHABLE_URL, false).await;
    assert_eq!(status, 1);
    assert_eq!(
        err,
        format!("Erro: {}\n", unreachable_exchange_error().await)
    );
}

#[tokio::test]
async fn setup_add_exchange_transport_error_stays_english_under_en() {
    let (status, _, err) = run_setup_add("n", UNREACHABLE_URL, false).await;
    assert_eq!(status, 1);
    assert_eq!(
        err,
        format!("Error: {}\n", unreachable_exchange_error().await)
    );
}

#[tokio::test]
async fn setup_connectivity_check_transport_error_is_translated_under_pt_br() {
    let _lang = PtBrLanguage::on();
    let exc = unreachable_projects_error().await;
    assert_eq!(
        run_connectivity_check_output(UNREACHABLE_URL).await,
        format!("Conectividade: FALHOU ({exc})\n")
    );
}

#[tokio::test]
async fn setup_connectivity_check_transport_error_stays_english_under_en() {
    let exc = unreachable_projects_error().await;
    assert_eq!(
        run_connectivity_check_output(UNREACHABLE_URL).await,
        format!("Connectivity: FAILED ({exc})\n")
    );
}

#[tokio::test]
async fn setup_add_connectivity_failure_is_translated_under_pt_br() {
    let denied = MockServer::start().await;
    mount_token_exchange(&denied, ok_token()).await;
    mount_users_and_projects(&denied, 403).await;

    let _lang = PtBrLanguage::on();
    let (_, out, _) = run_setup_add("n", &denied.uri(), true).await;
    assert!(
        out.ends_with("Conectividade: FALHOU (HTTP 403)\n"),
        "got: {out}"
    );
}

#[tokio::test]
async fn setup_add_connectivity_failure_stays_english_under_en() {
    let denied = MockServer::start().await;
    mount_token_exchange(&denied, ok_token()).await;
    mount_users_and_projects(&denied, 403).await;

    let (_, out, _) = run_setup_add("n", &denied.uri(), true).await;
    assert!(
        out.ends_with("Connectivity: FAILED (HTTP 403)\n"),
        "got: {out}"
    );
}

fn instance_named(name: &str) -> Instance {
    Instance {
        name: name.to_owned(),
        base_url: format!("https://{name}.example.com"),
        email: "u@u.com".to_owned(),
        token: "[MASKED by secret-mask: original value hidden for security]".to_owned(),
        user_id: None,
    }
}

fn first_line(text: &str) -> &str {
    text.lines().next().unwrap_or("")
}

#[test]
fn pick_instance_unknown_name_is_translated_and_keeps_placeholder_text_literal() {
    let _lang = PtBrLanguage::on();
    let instances = vec![instance_named("alpha"), instance_named("{name}")];
    let mut err = Vec::new();
    assert_eq!(pick_instance(&instances, Some("{known}"), &mut err), Err(2));
    assert_eq!(
        output_str(&err),
        "Erro: instância '{known}' não encontrada. Conhecidas: alpha, {name}\n"
    );
}

#[test]
fn pick_instance_unknown_name_stays_english_under_en() {
    let instances = vec![instance_named("alpha"), instance_named("{name}")];
    let mut err = Vec::new();
    assert_eq!(pick_instance(&instances, Some("{known}"), &mut err), Err(2));
    assert_eq!(
        output_str(&err),
        "Error: instance '{known}' not found. Known: alpha, {name}\n"
    );
}

#[test]
fn pick_instance_multiple_without_name_is_translated_with_names_filled() {
    let _lang = PtBrLanguage::on();
    let instances = vec![instance_named("{names}"), instance_named("b")];
    let mut err = Vec::new();
    assert_eq!(pick_instance(&instances, None, &mut err), Err(2));
    assert_eq!(
        output_str(&err),
        "Erro: múltiplas instâncias configuradas ({names}, b). Use --instance NOME.\n"
    );
}

#[test]
fn pick_instance_multiple_without_name_stays_english_under_en() {
    let instances = vec![instance_named("{names}"), instance_named("b")];
    let mut err = Vec::new();
    assert_eq!(pick_instance(&instances, None, &mut err), Err(2));
    assert_eq!(
        output_str(&err),
        "Error: multiple instances configured ({names}, b). Use --instance NAME.\n"
    );
}

#[test]
fn parse_task_ref_failure_is_translated_with_ref_kept_literal() {
    let _lang = PtBrLanguage::on();
    let mut err = Vec::new();
    assert_eq!(parse_task_ref("{branch}", &mut err), Err(2));
    assert_eq!(
        output_str(&err),
        "Erro: não foi possível interpretar a referência de tarefa '{branch}'. Use URL ou PROJECT_ID/TASK_ID (ex: 665/75159).\n"
    );
}

#[test]
fn parse_task_ref_failure_stays_english_under_en() {
    let mut err = Vec::new();
    assert_eq!(parse_task_ref("ação", &mut err), Err(2));
    assert_eq!(
        output_str(&err),
        "Error: cannot parse task ref 'ação'. Use URL or PROJECT_ID/TASK_ID (e.g. 665/75159).\n"
    );
}

#[test]
fn comment_ref_from_unmatched_branch_is_translated_with_branch_kept_literal() {
    let _lang = PtBrLanguage::on();
    let mut err = Vec::new();
    assert_eq!(
        resolve_task_ref_for_comment(None, Some("{ref}"), &mut err),
        Err(2)
    );
    assert_eq!(
        output_str(&err),
        "Erro: nenhuma referência de tarefa informada e a branch '{ref}' não corresponde ao padrão esperado (feature|hotfix|fix)/PROJECT_ID-TASK_ID.\n"
    );
}

#[test]
fn comment_ref_from_unmatched_branch_stays_english_under_en() {
    let mut err = Vec::new();
    assert_eq!(
        resolve_task_ref_for_comment(None, Some("main"), &mut err),
        Err(2)
    );
    assert_eq!(
        output_str(&err),
        "Error: no task ref given and branch 'main' does not match expected pattern (feature|hotfix|fix)/PROJECT_ID-TASK_ID.\n"
    );
}

async fn run_mine_with_instance_filter(filter: &str) -> Captured {
    let (_dir, store) = make_store();
    sample_instance(&store, "work");
    sample_instance(&store, "{name}");
    let repo = InstanceRepository::new(store.conn());
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let outcome = mine_core(
        &repo,
        &make_http(),
        Some(filter),
        &no_filter(),
        false,
        false,
        &mut out,
        &mut err,
    )
    .await;
    captured(mine_outcome_code(outcome), &out, &err)
}

#[tokio::test]
async fn mine_unknown_instance_is_translated_and_keeps_placeholder_text_literal() {
    let _lang = PtBrLanguage::on();
    let (status, _, err) = run_mine_with_instance_filter("{known}").await;
    assert_eq!(status, 2);
    assert_eq!(
        err,
        "Erro: instância '{known}' não encontrada. Conhecidas: work, {name}\n"
    );
}

#[tokio::test]
async fn mine_unknown_instance_stays_english_under_en() {
    let (status, _, err) = run_mine_with_instance_filter("{known}").await;
    assert_eq!(status, 2);
    assert_eq!(
        err,
        "Error: instance '{known}' not found. Known: work, {name}\n"
    );
}

#[test]
fn instance_not_found_message_is_translated_and_keeps_placeholder_text_literal() {
    let _lang = PtBrLanguage::on();
    let instances = vec![instance_named("work"), instance_named("{name}")];
    assert_eq!(
        instance_not_found_message("{known}", &instances),
        "Erro: instância '{known}' não encontrada. Conhecidas: work, {name}"
    );
}

#[test]
fn load_targets_with_a_name_keeps_only_that_instance() {
    let (_dir, store) = make_store();
    sample_instance(&store, "work");
    sample_instance(&store, "personal");
    let repo = InstanceRepository::new(store.conn());
    let targets = load_targets(&repo, Some("work"))
        .ok()
        .expect("a configured name is a target");
    let names: Vec<&str> = targets.iter().map(|i| i.name.as_str()).collect();
    assert_eq!(names, vec!["work"]);
}

#[test]
fn load_targets_unreadable_store_exits_1_with_the_load_error() {
    let (_dir, store) = make_store();
    store.conn().execute("DROP TABLE instances", []).unwrap();
    let repo = InstanceRepository::new(store.conn());
    let failure = load_targets(&repo, None)
        .err()
        .expect("a missing instances table fails the load");
    assert_eq!(failure.code, 1);
    assert!(
        failure.message.starts_with("Error loading instances: "),
        "message: {}",
        failure.message
    );
}

#[test]
fn instance_not_found_message_stays_english_under_en() {
    let instances = vec![instance_named("work"), instance_named("{name}")];
    assert_eq!(
        instance_not_found_message("{known}", &instances),
        "Error: instance '{known}' not found. Known: work, {name}"
    );
}

#[test]
fn presenter_success_lines_are_translated_with_values_filled() {
    let _lang = PtBrLanguage::on();
    let mut out = Vec::new();
    presenter::write_comment_success(7, 75346, 524, &[], false, &mut out);
    presenter::write_time_success(8, 75346, 524, 1.5, false, &mut out);
    presenter::write_task_success(75346, 524, None, None, None, None, false, &mut out);
    assert_eq!(
        output_str(&out),
        "Comentário publicado (comment_id=7, tarefa 524/75346).\n\
         Tempo registrado (time_record_id=8, 1.5 horas, tarefa 524/75346).\n\
         Tarefa atualizada (tarefa 524/75346).\n"
    );
}

#[test]
fn presenter_success_lines_stay_english_under_en() {
    let mut out = Vec::new();
    presenter::write_comment_success(7, 75346, 524, &[], false, &mut out);
    presenter::write_time_success(8, 75346, 524, 1.5, false, &mut out);
    presenter::write_task_success(75346, 524, None, None, None, None, false, &mut out);
    assert_eq!(
        output_str(&out),
        "Comment posted (comment_id=7, task 524/75346).\n\
         Time logged (time_record_id=8, 1.5 hours, task 524/75346).\n\
         Task updated (task 524/75346).\n"
    );
}

#[test]
fn presenter_task_changes_are_filled_as_a_value_and_never_refilled() {
    let list = crate::client::TaskList {
        id: 3,
        name: "{project_id}".to_owned(),
    };
    let mut en = Vec::new();
    presenter::write_task_success(
        75346,
        524,
        Some(true),
        Some(9),
        Some(2.5),
        Some(&list),
        false,
        &mut en,
    );
    assert_eq!(
        output_str(&en),
        "Task updated (task 524/75346): status=completed, assignee_id=9, estimate=2.5, list={project_id}.\n"
    );

    let _lang = PtBrLanguage::on();
    let mut pt = Vec::new();
    presenter::write_task_success(
        75346,
        524,
        Some(true),
        Some(9),
        Some(2.5),
        Some(&list),
        false,
        &mut pt,
    );
    assert_eq!(
        output_str(&pt),
        "Tarefa atualizada (tarefa 524/75346): status=completed, assignee_id=9, estimate=2.5, list={project_id}.\n"
    );
}

async fn run_current_with_branch(branch: &str) -> Captured {
    let (_dir, store) = make_store();
    let cache = TaskCache::new(store.conn());
    let inst = make_inst("http://127.0.0.1:1");
    let client = ActiveCollabClient::new(inst.clone(), make_http());
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let status = current_core(
        Some(branch),
        &inst,
        &cache,
        &client,
        &default_flags(),
        &mut out,
        &mut err,
    )
    .await;
    captured(status, &out, &err)
}

#[tokio::test]
async fn current_unmatched_branch_is_translated_with_branch_kept_literal() {
    let _lang = PtBrLanguage::on();
    let (status, _, err) = run_current_with_branch("{ref}").await;
    assert_eq!(status, 2);
    assert_eq!(
        err,
        "Erro: branch '{ref}' não corresponde ao padrão esperado (feature|hotfix|fix)/PROJECT_ID-TASK_ID (ex: feature/665-75159).\n"
    );
}

#[tokio::test]
async fn current_unmatched_branch_stays_english_under_en() {
    let (status, _, err) = run_current_with_branch("{ref}").await;
    assert_eq!(status, 2);
    assert_eq!(
        err,
        "Error: branch '{ref}' does not match expected pattern (feature|hotfix|fix)/PROJECT_ID-TASK_ID (e.g. feature/665-75159).\n"
    );
}

async fn run_load_task_not_found() -> String {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v1/projects/10/tasks/99"))
        .respond_with(ResponseTemplate::new(404).set_body_string("missing"))
        .mount(&server)
        .await;
    let (_dir, store) = make_store();
    let cache = TaskCache::new(store.conn());
    let client = ActiveCollabClient::new(make_inst(&server.uri()), make_http());
    let mut err = Vec::new();
    let result = load_task(&cache, &client, "inst", 10, 99, false, false, &mut err).await;
    assert!(result.is_none());
    output_str(&err).to_owned()
}

#[tokio::test]
async fn load_task_not_found_is_translated_with_values_filled() {
    let _lang = PtBrLanguage::on();
    assert_eq!(
        run_load_task_not_found().await,
        "Erro: tarefa 10/99 não encontrada (HTTP 404).\n"
    );
}

#[tokio::test]
async fn load_task_not_found_stays_english_under_en() {
    assert_eq!(
        run_load_task_not_found().await,
        "Error: task 10/99 not found (HTTP 404).\n"
    );
}

async fn run_download_summary(failing: bool, dir_name: &str) -> (String, String) {
    let server = MockServer::start().await;
    let attachment_url = format!("{}/note.txt", server.uri());
    Mock::given(method("GET"))
        .and(path("/api/v1/projects/5/tasks/10"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "single": task_with_attachment(10, "Attachment task", &attachment_url),
            "tracked_time": 0,
            "comments": []
        })))
        .mount(&server)
        .await;
    let note = if failing {
        ResponseTemplate::new(404).set_body_string("not found")
    } else {
        ResponseTemplate::new(200).set_body_bytes(b"hello".to_vec())
    };
    Mock::given(method("GET"))
        .and(path("/note.txt"))
        .respond_with(note)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/api/v1/users"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!([])))
        .mount(&server)
        .await;

    let (_dir, store) = make_store();
    let cache = TaskCache::new(store.conn());
    let inst = make_inst(&server.uri());
    let client = ActiveCollabClient::new(inst.clone(), make_http());
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let dest_root = TempDir::new().unwrap();
    let dest = dest_root
        .path()
        .join(dir_name)
        .to_string_lossy()
        .to_string();
    let flags = DisplayFlags {
        download_attachments: true,
        attachments_dir: Some(dest.clone()),
        ..default_flags()
    };
    let code = do_get_task(&inst, &cache, &client, 5, 10, &flags, &mut out, &mut err).await;
    assert_eq!(code, 0);
    let line = output_str(&out)
        .lines()
        .find(|l| l.starts_with("Downloaded") || l.starts_with("Baixado"))
        .unwrap_or_default()
        .to_owned();
    (line, dest)
}

#[tokio::test]
async fn download_summary_is_translated_with_counts_and_directory_filled() {
    let _lang = PtBrLanguage::on();
    let (line, dest) = run_download_summary(false, "{failures}").await;
    assert_eq!(line, format!("Baixado(s) 1 de 1 anexo(s) para {dest}"));
}

#[tokio::test]
async fn download_summary_stays_english_under_en() {
    let (line, dest) = run_download_summary(false, "{failures}").await;
    assert_eq!(line, format!("Downloaded 1 of 1 attachment(s) to {dest}"));
}

#[tokio::test]
async fn download_summary_fills_the_failure_suffix_as_a_value() {
    let (en, dest) = run_download_summary(true, "{ok}").await;
    let suffix = en
        .strip_prefix(&format!("Downloaded 0 of 1 attachment(s) to {dest}"))
        .unwrap_or_else(|| panic!("unexpected english line: {en}"))
        .to_owned();
    assert!(suffix.starts_with(" (failed: note.txt: "), "{suffix}");

    let _lang = PtBrLanguage::on();
    let (pt, dest) = run_download_summary(true, "{ok}").await;
    assert_eq!(
        pt,
        format!("Baixado(s) 0 de 1 anexo(s) para {dest}{suffix}")
    );
}

#[tokio::test]
async fn task_set_unrecognized_status_is_translated_with_value_kept_literal() {
    let server = MockServer::start().await;
    let _lang = PtBrLanguage::on();
    let run = run_task_set(&server, Some("{list}"), None, None, None, false).await;
    assert_eq!(run.code, 2);
    assert_eq!(
        run.err,
        "Erro: valor de --status não reconhecido '{list}'. Use complete, completed, done, closed, open, reopen ou todo.\n"
    );
}

#[tokio::test]
async fn task_set_unrecognized_status_stays_english_under_en() {
    let server = MockServer::start().await;
    let run = run_task_set(&server, Some("{list}"), None, None, None, false).await;
    assert_eq!(run.code, 2);
    assert_eq!(
        run.err,
        "Error: unrecognized --status value '{list}'. Use complete, completed, done, closed, open, reopen, or todo.\n"
    );
}

#[tokio::test]
async fn task_set_unknown_list_is_translated_with_value_kept_literal() {
    let server = MockServer::start().await;
    mount_task_lists(&server, 200, project_task_lists()).await;
    let _lang = PtBrLanguage::on();
    let run = run_task_set(&server, None, None, None, Some("{status}"), false).await;
    assert_eq!(run.code, 2);
    assert_eq!(
        first_line(&run.err),
        "Erro: nenhuma lista de tarefas corresponde a '{status}'. Listas de tarefas deste projeto:"
    );
}

#[tokio::test]
async fn task_set_unknown_list_stays_english_under_en() {
    let server = MockServer::start().await;
    mount_task_lists(&server, 200, project_task_lists()).await;
    let run = run_task_set(&server, None, None, None, Some("{status}"), false).await;
    assert_eq!(run.code, 2);
    assert_eq!(
        first_line(&run.err),
        "Error: no task list matches '{status}'. Task lists of this project:"
    );
}

async fn run_task_set_with_duplicate_list_names() -> TaskSetRun {
    let server = MockServer::start().await;
    mount_task_lists(
        &server,
        200,
        serde_json::json!([
            { "id": 1, "name": "{status}" },
            { "id": 2, "name": "{STATUS}" }
        ]),
    )
    .await;
    run_task_set(&server, None, None, None, Some("{status}"), false).await
}

#[tokio::test]
async fn task_set_ambiguous_list_is_translated_with_value_kept_literal() {
    let _lang = PtBrLanguage::on();
    let run = run_task_set_with_duplicate_list_names().await;
    assert_eq!(run.code, 2);
    assert_eq!(
        first_line(&run.err),
        "Erro: a lista de tarefas '{status}' corresponde a mais de uma lista; use o id numérico:"
    );
}

#[tokio::test]
async fn task_set_ambiguous_list_stays_english_under_en() {
    let run = run_task_set_with_duplicate_list_names().await;
    assert_eq!(run.code, 2);
    assert_eq!(
        first_line(&run.err),
        "Error: task list '{status}' matches more than one list; use the numeric id instead:"
    );
}

async fn run_task_set_with_assignee_directory(users: serde_json::Value) -> TaskSetRun {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v1/users"))
        .respond_with(ResponseTemplate::new(200).set_body_json(users))
        .mount(&server)
        .await;
    run_task_set(&server, None, Some("{list}"), None, None, false).await
}

fn alice_directory() -> serde_json::Value {
    serde_json::json!([user_directory_response(9, "Alice Smith")])
}

fn duplicate_assignee_directory() -> serde_json::Value {
    serde_json::json!([
        user_directory_response(1, "{list}"),
        user_directory_response(2, "{LIST}")
    ])
}

#[tokio::test]
async fn task_set_unknown_assignee_is_translated_with_value_kept_literal() {
    let _lang = PtBrLanguage::on();
    let run = run_task_set_with_assignee_directory(alice_directory()).await;
    assert_eq!(run.code, 2);
    assert_eq!(
        run.err,
        "Erro: nenhum usuário corresponde ao responsável '{list}'.\n"
    );
}

#[tokio::test]
async fn task_set_unknown_assignee_stays_english_under_en() {
    let run = run_task_set_with_assignee_directory(alice_directory()).await;
    assert_eq!(run.code, 2);
    assert_eq!(run.err, "Error: no user matches assignee '{list}'.\n");
}

#[tokio::test]
async fn task_set_ambiguous_assignee_is_translated_with_value_kept_literal() {
    let _lang = PtBrLanguage::on();
    let run = run_task_set_with_assignee_directory(duplicate_assignee_directory()).await;
    assert_eq!(run.code, 2);
    assert_eq!(
        run.err,
        "Erro: o responsável '{list}' corresponde a mais de um usuário; use o id numérico.\n"
    );
}

#[tokio::test]
async fn task_set_ambiguous_assignee_stays_english_under_en() {
    let run = run_task_set_with_assignee_directory(duplicate_assignee_directory()).await;
    assert_eq!(run.code, 2);
    assert_eq!(
        run.err,
        "Error: assignee '{list}' matches more than one user; use the numeric id instead.\n"
    );
}

fn no_filter() -> MineFilter {
    MineFilter::default()
}

fn mine_filter_of(labels: &[&str], task_list: Option<&str>) -> MineFilter {
    let labels: Vec<String> = labels.iter().map(|l| (*l).to_owned()).collect();
    MineFilter::new(&labels, task_list)
}

fn filter_fixture_tasks() -> serde_json::Value {
    serde_json::json!({
        "tasks": [
            { "id": 1, "project_id": 3, "name": "Alpha", "task_list_id": 8852,
              "labels": [{"id": 1, "name": "STATUS:GO LIVE"}] },
            { "id": 2, "project_id": 4, "name": "Bravo", "task_list_id": 9000,
              "labels": [{"id": 2, "name": "ROTINA MENSAL"}, {"id": 1, "name": "STATUS:GO LIVE"}] },
            { "id": 3, "project_id": 3, "name": "Charlie", "task_list_id": 6000,
              "labels": [{"id": 3, "name": "STATUS:DESENVOLVIMENTO"}] },
            { "id": 4, "project_id": 5, "name": "Delta", "labels": [] }
        ],
        "related": { "TaskList": {
            "8852": { "id": 8852, "name": "Go live" },
            "9000": { "id": 9000, "name": "Go live" },
            "6000": { "id": 6000, "name": "Desenvolvimento" }
        } }
    })
}

struct FilteredMine {
    code: i32,
    out: String,
    hour_requests: Vec<String>,
}

impl FilteredMine {
    fn json(&self) -> serde_json::Value {
        serde_json::from_str(self.out.trim_end()).expect("output must be JSON")
    }

    fn task_ids(&self) -> Vec<i64> {
        let mut ids: Vec<i64> = self.json()["tasks"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["task_id"].as_i64().unwrap())
            .collect();
        ids.sort_unstable();
        ids
    }
}

async fn run_filtered_mine(
    body: serde_json::Value,
    filter: MineFilter,
    json: bool,
    is_tty: bool,
) -> FilteredMine {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v1/users/42/tasks"))
        .respond_with(ResponseTemplate::new(200).set_body_json(body))
        .mount(&server)
        .await;
    let (_dir, store) = make_store();
    InstanceRepository::new(store.conn())
        .save(&mine_hours_instance(&server))
        .unwrap();
    let repo = InstanceRepository::new(store.conn());
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let outcome = mine_core(
        &repo,
        &make_http(),
        None,
        &filter,
        json,
        is_tty,
        &mut out,
        &mut err,
    )
    .await;
    let code = mine_outcome_code(outcome);
    let hour_requests = server
        .received_requests()
        .await
        .unwrap()
        .iter()
        .map(|r| r.url.path().to_owned())
        .filter(|p| p.starts_with("/api/v1/projects/"))
        .collect();
    FilteredMine {
        code,
        out: output_str(&out).to_owned(),
        hour_requests,
    }
}

async fn filtered_task_ids(labels: &[&str], task_list: Option<&str>) -> Vec<i64> {
    let run = run_filtered_mine(
        filter_fixture_tasks(),
        mine_filter_of(labels, task_list),
        true,
        false,
    )
    .await;
    assert_eq!(run.code, 0);
    run.task_ids()
}

#[tokio::test]
async fn mine_label_filter_keeps_tasks_carrying_the_label_ignoring_case() {
    assert_eq!(filtered_task_ids(&["STATUS:GO LIVE"], None).await, [1, 2]);
    assert_eq!(filtered_task_ids(&["status:go live"], None).await, [1, 2]);
}

#[tokio::test]
async fn mine_label_filter_requires_every_given_label() {
    let ids = filtered_task_ids(&["STATUS:GO LIVE", "ROTINA MENSAL"], None).await;
    assert_eq!(ids, [2]);
}

#[tokio::test]
async fn mine_label_filter_matches_the_whole_name_without_trimming() {
    assert!(filtered_task_ids(&["STATUS:GO"], None).await.is_empty());
    assert!(filtered_task_ids(&[" STATUS:GO LIVE"], None)
        .await
        .is_empty());
}

#[tokio::test]
async fn mine_label_filter_json_counts_only_kept_tasks() {
    let run = run_filtered_mine(
        filter_fixture_tasks(),
        mine_filter_of(&["STATUS:GO"], None),
        true,
        false,
    )
    .await;
    assert_eq!(run.code, 0);
    assert_eq!(run.json()["count"], 0);
    assert_eq!(run.json()["tasks"], serde_json::json!([]));

    let run = run_filtered_mine(
        filter_fixture_tasks(),
        mine_filter_of(&["ROTINA MENSAL"], None),
        true,
        false,
    )
    .await;
    let json = run.json();
    assert_eq!(json["count"], 1);
    let bucketed: i64 = json["buckets"]
        .as_array()
        .unwrap()
        .iter()
        .map(|b| b["count"].as_i64().unwrap())
        .sum();
    assert_eq!(bucketed, 1, "buckets must count only the kept tasks");
}

#[tokio::test]
async fn mine_task_list_filter_matches_an_id() {
    assert_eq!(filtered_task_ids(&[], Some("8852")).await, [1]);
    assert!(filtered_task_ids(&[], Some("99999")).await.is_empty());
}

#[tokio::test]
async fn mine_task_list_filter_matches_a_name_in_any_project_ignoring_case() {
    assert_eq!(filtered_task_ids(&[], Some("go live")).await, [1, 2]);
    assert_eq!(filtered_task_ids(&[], Some("GO LIVE")).await, [1, 2]);
}

#[tokio::test]
async fn mine_task_list_filter_treats_digits_with_a_suffix_as_a_name() {
    assert!(filtered_task_ids(&[], Some("8852x")).await.is_empty());
}

#[tokio::test]
async fn mine_task_list_filter_never_keeps_a_task_with_an_unknown_list_name_by_name() {
    let body = serde_json::json!({
        "tasks": [{ "id": 1, "project_id": 3, "task_list_id": 7000 }]
    });
    let by_name = run_filtered_mine(
        body.clone(),
        mine_filter_of(&[], Some("go live")),
        true,
        false,
    )
    .await;
    assert!(by_name.task_ids().is_empty());
    let by_id = run_filtered_mine(body, mine_filter_of(&[], Some("7000")), true, false).await;
    assert_eq!(by_id.task_ids(), [1]);
}

#[tokio::test]
async fn mine_task_list_filter_combined_with_a_label_needs_both() {
    assert_eq!(
        filtered_task_ids(&["STATUS:GO LIVE"], Some("8852")).await,
        [1]
    );
    assert_eq!(
        filtered_task_ids(&["ROTINA MENSAL"], Some("8852")).await,
        Vec::<i64>::new()
    );
}

#[tokio::test]
async fn mine_task_list_filter_requests_hours_only_for_kept_tasks() {
    let run = run_filtered_mine(
        filter_fixture_tasks(),
        mine_filter_of(&[], Some("8852")),
        true,
        false,
    )
    .await;
    assert_eq!(run.hour_requests, ["/api/v1/projects/3/tasks/1"]);

    let none = run_filtered_mine(
        filter_fixture_tasks(),
        mine_filter_of(&[], Some("99999")),
        true,
        false,
    )
    .await;
    assert!(none.hour_requests.is_empty());
}

#[tokio::test]
async fn mine_filter_output_a_tty_with_a_filter_prints_the_filtered_table() {
    let run = run_filtered_mine(
        filter_fixture_tasks(),
        mine_filter_of(&["ROTINA MENSAL"], None),
        false,
        true,
    )
    .await;
    assert_eq!(run.code, 0);
    assert!(run.out.contains("Bravo"), "{}", run.out);
    assert!(!run.out.contains("Alpha"), "{}", run.out);
}

#[tokio::test]
async fn mine_filter_output_a_tty_without_a_filter_still_launches_the_tui() {
    let server = MockServer::start().await;
    let (_dir, store) = make_store();
    InstanceRepository::new(store.conn())
        .save(&mine_hours_instance(&server))
        .unwrap();
    let repo = InstanceRepository::new(store.conn());
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let outcome = mine_core(
        &repo,
        &make_http(),
        None,
        &no_filter(),
        false,
        true,
        &mut out,
        &mut err,
    )
    .await;
    assert!(matches!(outcome, MineOutcome::TuiLaunch { .. }));
}

#[tokio::test]
async fn mine_filter_output_an_empty_filtered_table_says_the_filter_matched_nothing() {
    let run = run_filtered_mine(
        filter_fixture_tasks(),
        mine_filter_of(&["nope"], None),
        false,
        false,
    )
    .await;
    assert_eq!(run.code, 0);
    assert_eq!(run.out, "No open tasks assigned to you match the filter.\n");
}

#[tokio::test]
async fn mine_filter_output_without_a_filter_keeps_the_plain_empty_message() {
    let run = run_filtered_mine(
        serde_json::json!({ "tasks": [] }),
        no_filter(),
        false,
        false,
    )
    .await;
    assert_eq!(run.out, "No open tasks assigned to you.\n");
}

const DEPENDENCIES_PATH: &str = "/api/v1/dependencies/tasks/10";

fn dependency_entry(
    id: i64,
    project_id: i64,
    name: &str,
    list_id: i64,
    extra: serde_json::Value,
) -> serde_json::Value {
    let mut entry = serde_json::json!({
        "id": id,
        "class": "Task",
        "project_id": project_id,
        "task_number": id % 100,
        "name": name,
        "is_completed": false,
        "is_trashed": false,
        "task_list_id": list_id,
        "labels": [{ "id": 707, "name": "STATUS:GO LIVE", "color": "#FBBB75" }],
    });
    if let (Some(base), Some(extra)) = (entry.as_object_mut(), extra.as_object()) {
        base.extend(extra.clone());
    }
    entry
}

fn task_lists_body(lists: &[(i64, &str)]) -> serde_json::Value {
    serde_json::Value::Array(
        lists
            .iter()
            .map(|(id, name)| serde_json::json!({ "id": id, "name": name }))
            .collect(),
    )
}

async fn mount_get(server: &MockServer, route: &str, response: ResponseTemplate) {
    Mock::given(method("GET"))
        .and(path(route))
        .respond_with(response)
        .mount(server)
        .await;
}

/// A server holding task 5/10 whose dependencies route answers `dependencies`.
async fn dependency_server(dependencies: ResponseTemplate) -> MockServer {
    let server = MockServer::start().await;
    mount_get(
        &server,
        "/api/v1/projects/5/tasks/10",
        ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "single": { "id": 10, "project_id": 5, "name": "Deploy", "is_completed": false },
            "comments": [],
            "tracked_time": 0
        })),
    )
    .await;
    mount_get(
        &server,
        "/api/v1/users",
        ResponseTemplate::new(200).set_body_json(serde_json::json!([])),
    )
    .await;
    mount_get(&server, DEPENDENCIES_PATH, dependencies).await;
    server
}

fn dependencies_body(
    parents: &[serde_json::Value],
    children: &[serde_json::Value],
) -> ResponseTemplate {
    ResponseTemplate::new(200)
        .set_body_json(serde_json::json!({ "parents": parents, "children": children }))
}

async fn requests_to(server: &MockServer, route: &str) -> usize {
    server
        .received_requests()
        .await
        .unwrap_or_default()
        .iter()
        .filter(|request| request.url.path() == route)
        .count()
}

async fn get_json(server: &MockServer, flags: &DisplayFlags) -> serde_json::Value {
    let (_dir, store) = make_store();
    let cache = TaskCache::new(store.conn());
    let (out, _) = read_task(server, &cache, flags).await;
    serde_json::from_str(out.trim_end()).expect("the output is one JSON object")
}

fn json_get_flags() -> DisplayFlags {
    DisplayFlags {
        json: true,
        ..default_flags()
    }
}

#[tokio::test]
async fn get_dependencies_lists_parents_in_payload_order_with_list_names_and_labels() {
    let server = dependency_server(dependencies_body(
        &[
            dependency_entry(78972, 817, "Go live task", 8852, serde_json::json!({})),
            dependency_entry(
                78973,
                817,
                "Dev task",
                8851,
                serde_json::json!({ "labels": [{ "id": 9, "name": "ROTINA MENSAL" }] }),
            ),
        ],
        &[],
    ))
    .await;
    mount_get(
        &server,
        "/api/v1/projects/817/task-lists",
        ResponseTemplate::new(200).set_body_json(task_lists_body(&[
            (8851, "Desenvolvimento"),
            (8852, "Go live"),
        ])),
    )
    .await;

    let obj = get_json(&server, &json_get_flags()).await;

    assert_eq!(
        obj["parents"],
        serde_json::json!([
            {
                "ref": "817/78972",
                "project_id": 817,
                "task_id": 78972,
                "task_number": 72,
                "name": "Go live task",
                "status": "open",
                "task_list_id": 8852,
                "task_list": "Go live",
                "labels": [{ "id": 707, "name": "STATUS:GO LIVE" }]
            },
            {
                "ref": "817/78973",
                "project_id": 817,
                "task_id": 78973,
                "task_number": 73,
                "name": "Dev task",
                "status": "open",
                "task_list_id": 8851,
                "task_list": "Desenvolvimento",
                "labels": [{ "id": 9, "name": "ROTINA MENSAL" }]
            }
        ])
    );
    assert_eq!(obj["children"], serde_json::json!([]));
}

#[tokio::test]
async fn get_dependencies_lists_children_and_marks_a_completed_parent() {
    let server = dependency_server(dependencies_body(
        &[dependency_entry(
            78972,
            817,
            "Done",
            8852,
            serde_json::json!({ "is_completed": true }),
        )],
        &[dependency_entry(
            78980,
            817,
            "Child",
            8852,
            serde_json::json!({}),
        )],
    ))
    .await;
    mount_get(
        &server,
        "/api/v1/projects/817/task-lists",
        ResponseTemplate::new(200).set_body_json(task_lists_body(&[(8852, "Go live")])),
    )
    .await;

    let obj = get_json(&server, &json_get_flags()).await;

    assert_eq!(obj["parents"][0]["status"], "completed");
    assert_eq!(obj["children"][0]["ref"], "817/78980");
    assert_eq!(obj["children"][0]["task_list"], "Go live");
}

#[tokio::test]
async fn get_dependencies_without_any_prints_empty_arrays() {
    let server = dependency_server(dependencies_body(&[], &[])).await;

    let obj = get_json(&server, &json_get_flags()).await;

    assert_eq!(obj["parents"], serde_json::json!([]));
    assert_eq!(obj["children"], serde_json::json!([]));
    assert_eq!(
        requests_to(&server, "/api/v1/projects/817/task-lists").await,
        0
    );
}

#[tokio::test]
async fn get_dependencies_leave_out_trashed_and_unreferenceable_entries() {
    let server = dependency_server(dependencies_body(
        &[
            dependency_entry(
                1,
                817,
                "Trashed",
                8852,
                serde_json::json!({ "is_trashed": true }),
            ),
            dependency_entry(2, 817, "No id", 8852, serde_json::json!({ "id": "two" })),
            dependency_entry(
                3,
                817,
                "No project",
                8852,
                serde_json::json!({ "project_id": null }),
            ),
            dependency_entry(4, 817, "Kept", 8852, serde_json::json!({})),
        ],
        &[],
    ))
    .await;
    mount_get(
        &server,
        "/api/v1/projects/817/task-lists",
        ResponseTemplate::new(200).set_body_json(task_lists_body(&[(8852, "Go live")])),
    )
    .await;

    let obj = get_json(&server, &json_get_flags()).await;

    let names: Vec<&str> = obj["parents"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|p| p["name"].as_str())
        .collect();
    assert_eq!(names, ["Kept"]);
}

#[tokio::test]
async fn get_dependencies_resolve_list_names_once_per_distinct_project() {
    let server = dependency_server(dependencies_body(
        &[
            dependency_entry(78972, 817, "A", 8852, serde_json::json!({})),
            dependency_entry(78973, 817, "B", 8851, serde_json::json!({})),
            dependency_entry(900, 42, "C", 8852, serde_json::json!({})),
        ],
        &[dependency_entry(901, 42, "D", 7, serde_json::json!({}))],
    ))
    .await;
    mount_get(
        &server,
        "/api/v1/projects/817/task-lists",
        ResponseTemplate::new(200).set_body_json(task_lists_body(&[
            (8851, "Desenvolvimento"),
            (8852, "Go live"),
        ])),
    )
    .await;
    mount_get(
        &server,
        "/api/v1/projects/42/task-lists",
        ResponseTemplate::new(200)
            .set_body_json(task_lists_body(&[(8852, "Other board"), (7, "Backlog")])),
    )
    .await;

    let obj = get_json(&server, &json_get_flags()).await;

    assert_eq!(obj["parents"][0]["task_list"], "Go live");
    assert_eq!(obj["parents"][1]["task_list"], "Desenvolvimento");
    assert_eq!(obj["parents"][2]["task_list"], "Other board");
    assert_eq!(obj["children"][0]["task_list"], "Backlog");
    assert_eq!(
        requests_to(&server, "/api/v1/projects/817/task-lists").await,
        1
    );
    assert_eq!(
        requests_to(&server, "/api/v1/projects/42/task-lists").await,
        1
    );
}

#[tokio::test]
async fn get_dependencies_are_printed_again_on_a_cache_hit() {
    let server = dependency_server(dependencies_body(
        &[dependency_entry(
            78972,
            817,
            "A",
            8852,
            serde_json::json!({}),
        )],
        &[],
    ))
    .await;
    mount_get(
        &server,
        "/api/v1/projects/817/task-lists",
        ResponseTemplate::new(200).set_body_json(task_lists_body(&[(8852, "Go live")])),
    )
    .await;
    let (_dir, store) = make_store();
    let cache = TaskCache::new(store.conn());

    let (first, _) = read_task(&server, &cache, &json_get_flags()).await;
    let (second, _) = read_task(&server, &cache, &json_get_flags()).await;

    let second: serde_json::Value = serde_json::from_str(second.trim_end()).unwrap();
    assert_eq!(second["parents"][0]["ref"], "817/78972");
    assert!(first.contains("817/78972"), "{first}");
    assert_eq!(
        requests_to(&server, "/api/v1/projects/5/tasks/10").await,
        1,
        "the second read comes from the cache"
    );
    assert_eq!(requests_to(&server, DEPENDENCIES_PATH).await, 2);
}

#[tokio::test]
async fn get_dependencies_are_not_requested_by_the_human_or_short_output() {
    let server = dependency_server(dependencies_body(&[], &[])).await;
    let (_dir, store) = make_store();
    let cache = TaskCache::new(store.conn());

    read_task(&server, &cache, &default_flags()).await;
    let short = DisplayFlags {
        short: true,
        ..default_flags()
    };
    read_task(&server, &cache, &short).await;

    assert_eq!(requests_to(&server, DEPENDENCIES_PATH).await, 0);
}

#[tokio::test]
async fn get_dependencies_failure_http_status_prints_null_and_keeps_the_task() {
    for status in [500_u16, 401, 404] {
        let server = dependency_server(ResponseTemplate::new(status).set_body_string("no")).await;

        let obj = get_json(&server, &json_get_flags()).await;

        assert!(obj["parents"].is_null(), "status {status}");
        assert!(obj["children"].is_null(), "status {status}");
        assert_eq!(obj["ref"], "5/10", "status {status}");
        assert_eq!(obj["name"], "Deploy", "status {status}");
    }
}

#[tokio::test]
async fn get_dependencies_failure_malformed_body_prints_null() {
    let bodies = [
        ResponseTemplate::new(200).set_body_string("<html>not json</html>"),
        ResponseTemplate::new(200)
            .set_body_json(serde_json::json!({ "parents": "x", "children": [] })),
        ResponseTemplate::new(200).set_body_json(serde_json::json!({ "children": [] })),
        ResponseTemplate::new(200).set_body_json(serde_json::json!([])),
    ];
    for (case, body) in bodies.into_iter().enumerate() {
        let server = dependency_server(body).await;

        let obj = get_json(&server, &json_get_flags()).await;

        assert!(obj["parents"].is_null(), "case {case}");
        assert!(obj["children"].is_null(), "case {case}");
    }
}

#[tokio::test]
async fn get_dependencies_failure_of_one_task_lists_request_keeps_the_other_names() {
    let server = dependency_server(dependencies_body(
        &[
            dependency_entry(78972, 817, "A", 8852, serde_json::json!({})),
            dependency_entry(900, 42, "B", 7, serde_json::json!({})),
        ],
        &[],
    ))
    .await;
    mount_get(
        &server,
        "/api/v1/projects/817/task-lists",
        ResponseTemplate::new(500).set_body_string("boom"),
    )
    .await;
    mount_get(
        &server,
        "/api/v1/projects/42/task-lists",
        ResponseTemplate::new(200).set_body_json(task_lists_body(&[(7, "Backlog")])),
    )
    .await;

    let obj = get_json(&server, &json_get_flags()).await;

    assert_eq!(obj["parents"][0]["task_list_id"], 8852);
    assert!(obj["parents"][0]["task_list"].is_null());
    assert_eq!(obj["parents"][1]["task_list"], "Backlog");
}

#[tokio::test]
async fn no_dependencies_flag_prints_null_and_makes_no_dependencies_request() {
    let server = dependency_server(dependencies_body(
        &[dependency_entry(
            78972,
            817,
            "A",
            8852,
            serde_json::json!({}),
        )],
        &[],
    ))
    .await;
    let flags = DisplayFlags {
        no_dependencies: true,
        ..json_get_flags()
    };

    let obj = get_json(&server, &flags).await;

    assert!(obj["parents"].is_null());
    assert!(obj["children"].is_null());
    assert_eq!(obj["ref"], "5/10");
    assert_eq!(requests_to(&server, DEPENDENCIES_PATH).await, 0);
    assert_eq!(
        requests_to(&server, "/api/v1/projects/817/task-lists").await,
        0
    );
}

fn phase_case_tasks(cases: &[(&[&str], Option<&str>)]) -> serde_json::Value {
    let mut tasks = Vec::new();
    let mut lists = serde_json::Map::new();
    for (idx, (labels, list)) in cases.iter().enumerate() {
        let id = i64::try_from(idx).unwrap() + 1;
        let labels: Vec<serde_json::Value> = labels
            .iter()
            .enumerate()
            .map(|(n, name)| serde_json::json!({ "id": 100 + n, "name": name }))
            .collect();
        let mut task = serde_json::json!({
            "id": id, "project_id": 3, "name": format!("T{id}"), "labels": labels
        });
        if let Some(list) = list {
            let list_id = 7000 + id;
            task["task_list_id"] = list_id.into();
            lists.insert(
                list_id.to_string(),
                serde_json::json!({ "id": list_id, "name": list }),
            );
        }
        tasks.push(task);
    }
    serde_json::json!({ "tasks": tasks, "related": { "TaskList": lists } })
}

#[tokio::test]
async fn mine_phase_of_each_task_follows_its_status_labels_then_its_list() {
    let cases: Vec<(&[&str], Option<&str>, &str, bool)> = vec![
        (
            &["STATUS:GO LIVE"],
            Some("Doing"),
            "ready_for_release",
            false,
        ),
        (&["STATUS: GO LIVE"], None, "ready_for_release", false),
        (&["STATUS:GOLI"], None, "ready_for_release", false),
        (
            &["STATUS:DESENVOLVIMENTO"],
            Some("To Test"),
            "in_progress",
            false,
        ),
        (
            &["STATUS:DESENVOLVIMENTO", "STATUS:GO LIVE"],
            None,
            "ready_for_release",
            false,
        ),
        (
            &["STATUS:AGUARDANDO CLIENTE"],
            Some("🔍In review"),
            "in_review",
            true,
        ),
        (
            &["STATUS:AGUARDANDO VALIDAÇÃO"],
            Some("Doing"),
            "in_review",
            true,
        ),
        (
            &["STATUS:AGUARDANDO DEPLOY PROD"],
            None,
            "ready_for_release",
            true,
        ),
        (
            &["STATUS: BLOQUEADO"],
            Some("⚙️ Doing Geral"),
            "in_progress",
            true,
        ),
        (
            &["ROTINA MENSAL"],
            Some("✅ Ready to go"),
            "ready_for_release",
            false,
        ),
        (&[], Some("📝 To do"), "to_do", false),
        (&[], Some("Acompanhamento de projeto"), "to_do", false),
        (&[], None, "to_do", false),
        (&[], Some("Done"), "ready_for_release", false),
        (&["status:estimativa"], Some("Go live"), "to_do", false),
    ];
    let input: Vec<(&[&str], Option<&str>)> = cases.iter().map(|c| (c.0, c.1)).collect();
    let run = run_filtered_mine(phase_case_tasks(&input), no_filter(), true, false).await;
    let json = run.json();
    let tasks = json["tasks"].as_array().unwrap();
    assert_eq!(tasks.len(), cases.len());
    for (idx, (labels, list, phase, flagged)) in cases.iter().enumerate() {
        let task = tasks
            .iter()
            .find(|t| t["task_id"] == i64::try_from(idx).unwrap() + 1)
            .unwrap();
        assert_eq!(task["phase"], *phase, "labels {labels:?} list {list:?}");
        assert_eq!(task["flagged"], *flagged, "labels {labels:?} list {list:?}");
    }
}

fn phases_of(json: &serde_json::Value) -> Vec<(String, i64)> {
    json["phases"]
        .as_array()
        .expect("phases must be an array")
        .iter()
        .map(|p| {
            (
                p["key"].as_str().unwrap().to_owned(),
                p["count"].as_i64().unwrap(),
            )
        })
        .collect()
}

fn phase_counts(counts: [i64; 4]) -> Vec<(String, i64)> {
    ["to_do", "in_progress", "in_review", "ready_for_release"]
        .iter()
        .zip(counts)
        .map(|(key, count)| ((*key).to_owned(), count))
        .collect()
}

#[tokio::test]
async fn mine_phases_summary_lists_all_four_keys_in_display_order() {
    let body = phase_case_tasks(&[
        (&[], Some("Backlog")),
        (&[], Some("Backlog")),
        (&["STATUS:DESENVOLVIMENTO"], None),
        (&["STATUS:GO LIVE"], None),
    ]);
    let run = run_filtered_mine(body, no_filter(), true, false).await;
    assert_eq!(phases_of(&run.json()), phase_counts([2, 1, 0, 1]));
}

#[tokio::test]
async fn mine_phases_summary_is_all_zero_without_tasks() {
    let run = run_filtered_mine(serde_json::json!({ "tasks": [] }), no_filter(), true, false).await;
    assert_eq!(phases_of(&run.json()), phase_counts([0, 0, 0, 0]));
}

#[tokio::test]
async fn mine_phases_summary_counts_only_the_tasks_a_label_filter_kept() {
    let body = phase_case_tasks(&[
        (&["ROTINA MENSAL"], Some("Backlog")),
        (&[], Some("Backlog")),
        (&["ROTINA MENSAL", "STATUS:GO LIVE"], None),
    ]);
    let run = run_filtered_mine(body, mine_filter_of(&["ROTINA MENSAL"], None), true, false).await;
    assert_eq!(phases_of(&run.json()), phase_counts([1, 0, 0, 1]));
}

#[tokio::test]
async fn mine_phases_summary_keeps_every_earlier_top_level_and_task_key() {
    let run = run_filtered_mine(filter_fixture_tasks(), no_filter(), true, false).await;
    let json = run.json();
    for key in ["count", "tasks", "buckets"] {
        assert!(json.get(key).is_some(), "missing top-level {key}");
    }
    let task = &json["tasks"][0];
    for key in [
        "due_bucket",
        "ref",
        "instance",
        "project_id",
        "task_number",
        "task_id",
        "name",
        "due_on",
        "estimate_hours",
        "logged_week_hours",
        "logged_total_hours",
        "task_list_id",
        "task_list",
        "labels",
    ] {
        assert!(task.get(key).is_some(), "missing task key {key}");
    }
    assert_eq!(task["labels"][0]["name"], "STATUS:GO LIVE");
    assert_eq!(task["task_list"], "Go live");
}

fn phase_filter_fixture() -> serde_json::Value {
    serde_json::json!({
        "tasks": [
            { "id": 1, "project_id": 3, "name": "Alpha",
              "labels": [{"id": 1, "name": "STATUS:VALIDAÇÃO"}] },
            { "id": 2, "project_id": 4, "name": "Bravo",
              "labels": [{"id": 2, "name": "ROTINA MENSAL"}, {"id": 3, "name": "STATUS:GO LIVE"}] },
            { "id": 3, "project_id": 3, "name": "Charlie",
              "labels": [{"id": 3, "name": "STATUS:GO LIVE"}] },
            { "id": 4, "project_id": 5, "name": "Delta", "labels": [] }
        ]
    })
}

fn mine_phase_filter_of(labels: &[&str], phase: crate::board::Phase) -> MineFilter {
    mine_filter_of(labels, None).with_phase(Some(phase))
}

#[tokio::test]
async fn mine_phase_filter_keeps_only_tasks_of_that_phase() {
    let run = run_filtered_mine(
        phase_filter_fixture(),
        mine_phase_filter_of(&[], crate::board::Phase::InReview),
        true,
        false,
    )
    .await;
    assert_eq!(run.code, 0);
    assert_eq!(run.task_ids(), [1]);
    assert_eq!(run.json()["count"], 1);
}

#[tokio::test]
async fn mine_phase_filter_combined_with_a_label_needs_both() {
    let run = run_filtered_mine(
        phase_filter_fixture(),
        mine_phase_filter_of(&["ROTINA MENSAL"], crate::board::Phase::ReadyForRelease),
        true,
        false,
    )
    .await;
    assert_eq!(run.task_ids(), [2]);
}

#[tokio::test]
async fn mine_phase_filter_matching_nothing_prints_zero_and_succeeds() {
    let run = run_filtered_mine(
        phase_filter_fixture(),
        mine_phase_filter_of(&[], crate::board::Phase::InProgress),
        true,
        false,
    )
    .await;
    assert_eq!(run.code, 0);
    assert_eq!(run.json()["count"], 0);
    assert_eq!(run.json()["tasks"], serde_json::json!([]));
}

#[tokio::test]
async fn mine_phase_filter_requests_hours_only_for_kept_tasks() {
    let run = run_filtered_mine(
        phase_filter_fixture(),
        mine_phase_filter_of(&[], crate::board::Phase::InReview),
        true,
        false,
    )
    .await;
    assert_eq!(run.hour_requests, ["/api/v1/projects/3/tasks/1"]);
}

#[tokio::test]
async fn mine_phase_filter_a_tty_with_a_phase_prints_the_table() {
    let run = run_filtered_mine(
        phase_filter_fixture(),
        mine_phase_filter_of(&[], crate::board::Phase::InReview),
        false,
        true,
    )
    .await;
    assert_eq!(run.code, 0);
    assert!(run.out.contains("Alpha"), "{}", run.out);
    assert!(!run.out.contains("Bravo"), "{}", run.out);
}

fn run_board(settings: &SettingsRepository<'_>, action: BoardAction<'_>) -> Captured {
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let status = setup_board(settings, action, &mut out, &mut err);
    captured(status, &out, &err)
}

fn board_set<'a>(
    column: &'a str,
    lists: Option<&'a str>,
    labels: Option<&'a str>,
) -> BoardAction<'a> {
    BoardAction::Set {
        column,
        lists,
        labels,
    }
}

const BUILT_IN_BOARD: &str = "to_do  lists: backlog, to do  labels: estimativa, nova demanda, análise, analise\n\
in_progress  lists: doing, desenvolvimento  labels: desenvolvimento\n\
in_review  lists: to test, review, com o cliente, homolog  labels: validação, validacao\n\
ready_for_release  lists: go live, ready to go, done  labels: go live, goli, deploy, publicação, publicacao, done\n\
flag  labels: aguardando, aguarndo, bloqueado, stand-by\n";

#[test]
fn setup_board_fresh_store_shows_the_built_in_keywords_of_every_column() {
    let (_dir, store) = make_store();
    let settings = SettingsRepository::new(store.conn());
    let (status, out, err) = run_board(&settings, BoardAction::Show);
    assert_eq!((status, err.as_str()), (0, ""));
    assert_eq!(out, BUILT_IN_BOARD);
}

#[test]
fn setup_board_set_lists_replaces_only_that_list_and_trims_and_drops_empties() {
    let (_dir, store) = make_store();
    let settings = SettingsRepository::new(store.conn());
    let (status, out, _) = run_board(
        &settings,
        board_set("in_review", Some("to test, homolog ,"), None),
    );
    assert_eq!(status, 0);
    assert_eq!(
        out,
        "in_review  lists: to test, homolog  labels: validação, validacao\n"
    );
    let shown = run_board(&settings, BoardAction::Show).1;
    assert_eq!(
        shown,
        BUILT_IN_BOARD.replace(
            "to test, review, com o cliente, homolog",
            "to test, homolog"
        )
    );
}

#[test]
fn setup_board_set_empty_labels_clears_the_labels_and_keeps_the_lists() {
    let (_dir, store) = make_store();
    let settings = SettingsRepository::new(store.conn());
    let (status, out, _) = run_board(&settings, board_set("in_review", None, Some("")));
    assert_eq!(status, 0);
    assert_eq!(
        out,
        "in_review  lists: to test, review, com o cliente, homolog  labels: \n"
    );
    let shown = run_board(&settings, BoardAction::Show).1;
    assert!(shown.contains("in_review  lists: to test, review, com o cliente, homolog  labels: \n"));
    assert!(shown.contains("in_progress  lists: doing, desenvolvimento  labels: desenvolvimento\n"));
}

#[test]
fn setup_board_set_flag_labels_updates_the_flag_line() {
    let (_dir, store) = make_store();
    let settings = SettingsRepository::new(store.conn());
    let (status, out, _) = run_board(&settings, board_set("flag", None, Some("aguardando")));
    assert_eq!((status, out.as_str()), (0, "flag  labels: aguardando\n"));
    assert!(run_board(&settings, BoardAction::Show)
        .1
        .ends_with("flag  labels: aguardando\n"));
}

#[test]
fn setup_board_set_flag_with_lists_exits_2_and_stores_nothing() {
    let (_dir, store) = make_store();
    let settings = SettingsRepository::new(store.conn());
    let (status, out, err) = run_board(&settings, board_set("flag", Some("x"), None));
    assert_eq!(status, 2);
    assert_eq!(out, "");
    assert!(err.contains("flag"), "{err}");
    assert_eq!(run_board(&settings, BoardAction::Show).1, BUILT_IN_BOARD);
}

#[test]
fn setup_board_set_unknown_column_exits_2_naming_the_five_valid_ones() {
    let (_dir, store) = make_store();
    let settings = SettingsRepository::new(store.conn());
    let (status, _, err) = run_board(&settings, board_set("done", Some("x"), None));
    assert_eq!(status, 2);
    assert_eq!(
        err,
        "Error: unknown board column 'done'. Valid: to_do, in_progress, in_review, ready_for_release, flag.\n"
    );
}

#[test]
fn setup_board_set_without_an_option_exits_2() {
    let (_dir, store) = make_store();
    let settings = SettingsRepository::new(store.conn());
    let (status, out, err) = run_board(&settings, board_set("to_do", None, None));
    assert_eq!(status, 2);
    assert_eq!(out, "");
    assert!(err.contains("--lists") && err.contains("--labels"), "{err}");
}

#[test]
fn setup_board_reset_restores_the_built_in_keywords() {
    let (_dir, store) = make_store();
    let settings = SettingsRepository::new(store.conn());
    run_board(&settings, board_set("to_do", Some("inbox"), Some("novo")));
    assert_ne!(run_board(&settings, BoardAction::Show).1, BUILT_IN_BOARD);
    let (status, out, _) = run_board(&settings, BoardAction::Reset);
    assert_eq!(
        (status, out.as_str()),
        (0, "Board mapping reset to the defaults.\n")
    );
    assert_eq!(run_board(&settings, BoardAction::Show).1, BUILT_IN_BOARD);
}

#[test]
fn setup_board_stored_value_that_is_not_json_shows_defaults_and_says_so() {
    let (_dir, store) = make_store();
    let settings = SettingsRepository::new(store.conn());
    settings.set("board_mapping", "not json").unwrap();
    let (status, out, err) = run_board(&settings, BoardAction::Show);
    assert_eq!((status, err.as_str()), (0, ""));
    assert_eq!(
        out,
        format!("Stored board mapping is invalid; using the defaults.\n{BUILT_IN_BOARD}")
    );
}

#[test]
fn setup_board_stored_value_missing_flag_labels_shows_that_field_default() {
    let (_dir, store) = make_store();
    let settings = SettingsRepository::new(store.conn());
    settings
        .set(
            "board_mapping",
            r#"{"to_do":{"lists":["inbox"],"labels":[]}}"#,
        )
        .unwrap();
    let shown = run_board(&settings, BoardAction::Show).1;
    assert!(
        shown.starts_with("to_do  lists: inbox  labels: \n"),
        "{shown}"
    );
    assert!(shown.ends_with("flag  labels: aguardando, aguarndo, bloqueado, stand-by\n"));
    assert!(!shown.contains("invalid"), "{shown}");
}

#[test]
fn setup_board_messages_are_translated_from_the_catalog() {
    let _lang = PtBrLanguage::on();
    let (_dir, store) = make_store();
    let settings = SettingsRepository::new(store.conn());
    let shown = run_board(&settings, BoardAction::Show).1;
    assert!(
        shown.starts_with("to_do  listas: backlog, to do  etiquetas: estimativa"),
        "{shown}"
    );
    assert_eq!(
        run_board(&settings, BoardAction::Reset).1,
        "Mapeamento do quadro restaurado para o padrão.\n"
    );
    assert_eq!(
        run_board(&settings, board_set("to_do", None, None)).2,
        "Erro: informe --lists ou --labels.\n"
    );
    settings.set("board_mapping", "not json").unwrap();
    assert_eq!(
        run_board(&settings, BoardAction::Show).1.lines().next(),
        Some("O mapeamento salvo do quadro é inválido; usando o padrão.")
    );
}

fn triagem_list_fixture() -> serde_json::Value {
    serde_json::json!({
        "tasks": [
            { "id": 1, "project_id": 3, "name": "Alpha", "task_list_id": 7, "labels": [] }
        ],
        "related": { "TaskList": { "7": { "id": 7, "name": "Triagem" } } }
    })
}

fn stored_board_mapping(value: &str) -> crate::board::BoardMapping {
    let (_dir, store) = make_store();
    let settings = SettingsRepository::new(store.conn());
    settings.set("board_mapping", value).unwrap();
    crate::board::load(&settings)
}

const TRIAGEM_IN_REVIEW: &str = r#"{"in_review":{"lists":["triagem"],"labels":[]}}"#;

async fn triagem_task_phase(filter: MineFilter) -> (i32, serde_json::Value) {
    let run = run_filtered_mine(triagem_list_fixture(), filter, true, false).await;
    (run.code, run.json())
}

#[tokio::test]
async fn mine_board_mapping_defaults_place_an_unlisted_list_task_in_to_do() {
    let (code, json) = triagem_task_phase(no_filter()).await;
    assert_eq!(code, 0);
    assert_eq!(json["tasks"][0]["phase"], "to_do");
}

#[tokio::test]
async fn mine_board_mapping_stored_keywords_move_the_task_to_the_stored_column() {
    let mapping = stored_board_mapping(TRIAGEM_IN_REVIEW);
    let (_, json) = triagem_task_phase(no_filter().with_mapping(mapping)).await;
    assert_eq!(json["tasks"][0]["phase"], "in_review");
}

#[tokio::test]
async fn mine_board_mapping_phase_filter_uses_the_stored_mapping() {
    let mapping = stored_board_mapping(TRIAGEM_IN_REVIEW);
    let keeps = no_filter()
        .with_mapping(mapping.clone())
        .with_phase(Some(crate::board::Phase::InReview));
    assert_eq!(triagem_task_phase(keeps).await.1["count"], 1);
    let drops = no_filter()
        .with_mapping(mapping)
        .with_phase(Some(crate::board::Phase::ToDo));
    assert_eq!(triagem_task_phase(drops).await.1["count"], 0);
}

#[tokio::test]
async fn mine_board_mapping_stored_value_that_is_not_json_falls_back_to_the_defaults() {
    let mapping = stored_board_mapping("not json");
    let (code, json) = triagem_task_phase(no_filter().with_mapping(mapping)).await;
    assert_eq!(code, 0);
    assert_eq!(json["tasks"][0]["phase"], "to_do");
}

#[tokio::test]
async fn mine_tui_board_mapping_rows_carry_the_phase_of_the_stored_mapping() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v1/users/42/tasks"))
        .respond_with(ResponseTemplate::new(200).set_body_json(triagem_list_fixture()))
        .mount(&server)
        .await;
    let (_dir, store) = make_store();
    let settings = SettingsRepository::new(store.conn());
    settings
        .set(
            "board_mapping",
            r#"{"ready_for_release":{"lists":["triagem"],"labels":[]}}"#,
        )
        .unwrap();
    let mapping = crate::board::load(&settings);
    let lists = collect_mine_task_lists(&[mine_hours_instance(&server)], &make_http()).await;
    let rows = mine_rows_of(&lists, &mapping);
    assert_eq!(rows[0].phase, crate::board::Phase::ReadyForRelease);
    let defaults = mine_rows_of(&lists, &crate::board::BoardMapping::default());
    assert_eq!(defaults[0].phase, crate::board::Phase::ToDo);
}

/// The raw value stored under the board settings key.
fn stored_board_json(settings: &SettingsRepository<'_>) -> String {
    settings.get("board_mapping", None).unwrap().unwrap()
}

#[test]
fn setup_board_stores_overrides_only_and_reset_stores_none() {
    let (_dir, store) = make_store();
    let settings = SettingsRepository::new(store.conn());
    run_board(&settings, board_set("in_review", Some("homolog"), None));
    assert_eq!(
        stored_board_json(&settings),
        r#"{"in_review":{"lists":["homolog"]}}"#
    );
    run_board(&settings, board_set("flag", None, Some("aguardando")));
    let both: serde_json::Value = serde_json::from_str(&stored_board_json(&settings)).unwrap();
    assert_eq!(
        both,
        serde_json::json!({
            "in_review": { "lists": ["homolog"] },
            "flag_labels": ["aguardando"]
        })
    );
    run_board(&settings, board_set("in_review", None, Some("")));
    let kept: serde_json::Value = serde_json::from_str(&stored_board_json(&settings)).unwrap();
    assert_eq!(
        kept,
        serde_json::json!({
            "in_review": { "lists": ["homolog"], "labels": [] },
            "flag_labels": ["aguardando"]
        })
    );
    let (status, _, _) = run_board(&settings, BoardAction::Reset);
    assert_eq!(status, 0);
    assert_eq!(stored_board_json(&settings), "{}");
    assert_eq!(run_board(&settings, BoardAction::Show).1, BUILT_IN_BOARD);
}
