use super::*;
use serde_json::json;
use std::cell::RefCell;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const ASSET: &str = "active-collab-test-platform";
const NEW_BYTES: &[u8] = b"new binary";

/// SHA-256 of `NEW_BYTES`, from `sha256sum`.
const NEW_DIGEST: &str = "sha256:2f17c9ffb972a6c5da72c2b3df01f7e2ccf52dad2c0059dac631232a15126d2e";

const INSTALL_PATH: &str = "/opt/ac/active-collab";

fn version(text: &str) -> Version {
    Version::parse(text).unwrap_or_else(|| panic!("{text:?} did not parse"))
}

#[test]
fn self_update_version_parse_accepts_three_numbers_with_an_optional_v() {
    for (text, expected) in [
        ("0.12.11", (0, 12, 11)),
        ("v0.12.11", (0, 12, 11)),
        ("1.0.0", (1, 0, 0)),
        ("v10.200.3000", (10, 200, 3000)),
    ] {
        let parsed = version(text);
        assert_eq!(
            (parsed.major, parsed.minor, parsed.patch),
            expected,
            "{text}"
        );
    }
}

#[test]
fn self_update_version_parse_rejects_anything_else() {
    for text in [
        "",
        "v",
        "nightly",
        "1.2",
        "v1.2",
        "1.2.3.4",
        "v1.2.x",
        "1..3",
        "+1.2.3",
        "1.-2.3",
        " 1.2.3",
        "1.2.3 ",
        "vv1.2.3",
        "V1.2.3",
        "1.2.3-rc.1",
        "1.2.3+build",
        "99999999999999999999.0.0",
    ] {
        assert!(Version::parse(text).is_none(), "{text:?} parsed");
    }
}

#[test]
fn self_update_version_orders_by_number_and_prints_without_the_prefix() {
    assert!(version("1.0.0") > version("0.99.99"));
    assert!(version("0.10.0") > version("0.9.0"));
    assert!(version("0.12.12") > version("0.12.11"));
    assert!(version("0.13.0") > version("0.12.99"));
    assert_eq!(version("v1.2.3"), version("1.2.3"));
    assert_eq!(version("v1.2.3").to_string(), "1.2.3");
}

#[test]
fn self_update_platform_names_the_asset_the_release_publishes() {
    for (os, arch, expected) in [
        ("linux", "x86_64", "active-collab-linux-x86_64"),
        ("linux", "aarch64", "active-collab-linux-arm64"),
        ("macos", "x86_64", "active-collab-macos-x86_64"),
        ("macos", "aarch64", "active-collab-macos-arm64"),
        ("windows", "x86_64", "active-collab-windows-x86_64.exe"),
    ] {
        assert_eq!(platform_asset_name(os, arch), Some(expected), "{os} {arch}");
    }
    for (os, arch) in [
        ("windows", "aarch64"),
        ("freebsd", "x86_64"),
        ("linux", "riscv64"),
        ("macos", "powerpc64"),
    ] {
        assert_eq!(platform_asset_name(os, arch), None, "{os} {arch}");
    }
}

struct Run {
    code: i32,
    out: String,
    err: String,
    swapped: Vec<Vec<u8>>,
    asset_requests: usize,
}

async fn run_against(
    server: &MockServer,
    current: &str,
    check: bool,
    swap: Swap<'_>,
) -> (i32, String, String) {
    let base = server.uri();
    let request = UpdateRequest {
        base: &base,
        current: version(current),
        asset_name: ASSET,
        target: std::path::Path::new(INSTALL_PATH),
        check,
        json: false,
    };
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = self_update_core(&request, swap, &mut out, &mut err).await;
    (
        code,
        String::from_utf8(out).unwrap(),
        String::from_utf8(err).unwrap(),
    )
}

async fn mount_release(server: &MockServer, tag: &str) {
    let body = json!({
        "tag_name": tag,
        "assets": [{
            "name": ASSET,
            "browser_download_url": format!("{}/download", server.uri()),
            "digest": NEW_DIGEST,
        }],
    });
    Mock::given(method("GET"))
        .and(path("/releases/latest"))
        .respond_with(ResponseTemplate::new(200).set_body_json(body))
        .mount(server)
        .await;
    Mock::given(method("GET"))
        .and(path("/download"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(NEW_BYTES.to_vec()))
        .mount(server)
        .await;
}

async fn update(current: &str, tag: &str, check: bool) -> Run {
    let server = MockServer::start().await;
    mount_release(&server, tag).await;
    let swapped = RefCell::new(Vec::new());
    let swap = |_: &std::path::Path, bytes: &[u8]| {
        swapped.borrow_mut().push(bytes.to_vec());
        Ok(())
    };
    let (code, out, err) = run_against(&server, current, check, &swap).await;
    let asset_requests = server
        .received_requests()
        .await
        .unwrap()
        .iter()
        .filter(|request| request.url.path() == "/download")
        .count();
    Run {
        code,
        out,
        err,
        swapped: swapped.into_inner(),
        asset_requests,
    }
}

#[tokio::test]
async fn self_update_version_replaces_only_when_the_release_is_greater_than_the_running_version() {
    for (current, tag, replaces) in [
        ("0.12.11", "v0.12.11", false),
        ("0.12.11", "0.12.11", false),
        ("0.12.11", "0.12.12", true),
        ("0.12.11", "v0.13.0", true),
        ("0.12.11", "v1.0.0", true),
        ("0.99.99", "v1.0.0", true),
        ("0.12.11", "v0.12.10", false),
        ("1.0.0", "v0.99.99", false),
    ] {
        let run = update(current, tag, false).await;
        assert_eq!(run.code, 0, "{current} vs {tag}: {}", run.err);
        assert_eq!(
            run.swapped,
            if replaces {
                vec![NEW_BYTES.to_vec()]
            } else {
                vec![]
            },
            "{current} vs {tag}"
        );
        assert_eq!(
            run.asset_requests,
            usize::from(replaces),
            "{current} vs {tag}"
        );
    }
}

#[tokio::test]
async fn self_update_version_reports_an_equal_version_as_up_to_date() {
    let run = update("0.12.11", "v0.12.11", false).await;
    assert!(
        format!("{}{}", run.out, run.err).contains("up to date"),
        "{} {}",
        run.out,
        run.err
    );
}

#[tokio::test]
async fn self_update_version_refuses_a_malformed_tag_and_replaces_nothing() {
    for tag in ["nightly", "v1.2", "1.2.3.4", "v1.2.x", ""] {
        let run = update("0.12.11", tag, false).await;
        assert_eq!(run.code, 1, "{tag:?}");
        assert!(run.err.contains("tag"), "{tag:?}: {}", run.err);
        assert_eq!(run.out, "", "{tag:?}");
        assert!(run.swapped.is_empty(), "{tag:?}");
        assert_eq!(run.asset_requests, 0, "{tag:?}");
    }
}

#[tokio::test]
async fn self_update_check_reports_both_versions_and_never_swaps() {
    let run = update("0.12.11", "v0.13.0", true).await;
    assert_eq!(run.code, 0, "{}", run.err);
    assert!(
        run.out.contains("0.12.11") && run.out.contains("0.13.0"),
        "{}",
        run.out
    );
    assert!(run.swapped.is_empty());
    assert_eq!(run.asset_requests, 0);
}

#[tokio::test]
async fn self_update_swap_names_the_install_path_when_permission_is_denied() {
    let server = MockServer::start().await;
    mount_release(&server, "v0.13.0").await;
    let deny = |_: &std::path::Path, _: &[u8]| {
        Err(std::io::Error::from(std::io::ErrorKind::PermissionDenied))
    };

    let (code, out, err) = run_against(&server, "0.12.11", false, &deny).await;

    assert_eq!(code, 1, "{err}");
    assert_eq!(out, "");
    assert!(err.contains(INSTALL_PATH), "{err}");
    assert!(err.contains("installer"), "{err}");
}

#[tokio::test]
async fn self_update_swap_reports_any_other_failure_with_the_path_and_the_cause() {
    let server = MockServer::start().await;
    mount_release(&server, "v0.13.0").await;
    let fail = |_: &std::path::Path, _: &[u8]| Err(std::io::Error::other("disk is full"));

    let (code, out, err) = run_against(&server, "0.12.11", false, &fail).await;

    assert_eq!(code, 1, "{err}");
    assert_eq!(out, "");
    assert!(
        err.contains(INSTALL_PATH) && err.contains("disk is full"),
        "{err}"
    );
}

#[cfg(unix)]
fn names_in(dir: &std::path::Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

#[cfg(unix)]
#[test]
fn self_update_replaces_a_target_with_the_new_bytes_and_keeps_its_mode() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::TempDir::new().unwrap();
    let target = dir.path().join("active-collab");
    std::fs::write(&target, b"old binary").unwrap();
    std::fs::set_permissions(&target, std::fs::Permissions::from_mode(0o755)).unwrap();

    replace_running_binary(&target, NEW_BYTES).unwrap();

    assert_eq!(std::fs::read(&target).unwrap(), NEW_BYTES);
    let mode = std::fs::metadata(&target).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o755);
    assert_eq!(names_in(dir.path()), ["active-collab"]);
}

#[cfg(unix)]
#[test]
fn self_update_swap_leaves_the_target_and_the_directory_intact_when_the_rename_fails() {
    let dir = tempfile::TempDir::new().unwrap();
    let target = dir.path().join("active-collab");
    std::fs::create_dir(&target).unwrap();
    std::fs::write(target.join("inner"), b"kept").unwrap();

    let result = replace_running_binary(&target, NEW_BYTES);

    assert!(result.is_err());
    assert!(target.is_dir());
    assert_eq!(names_in(&target), ["inner"]);
    assert_eq!(std::fs::read(target.join("inner")).unwrap(), b"kept");
    assert_eq!(names_in(dir.path()), ["active-collab"]);
}

const NOW: u64 = 1_800_000_000;
const DAY: u64 = 86_400;

#[test]
fn update_check_is_due_when_nothing_is_stored() {
    assert!(daily_is_due(None, NOW));
}

#[test]
fn update_check_is_due_only_from_one_full_day_after_the_stored_time() {
    for (age, due) in [
        (0, false),
        (1, false),
        (DAY - 1, false),
        (DAY, true),
        (DAY + 1, true),
        (10 * DAY, true),
    ] {
        let stored = (NOW - age).to_string();
        assert_eq!(daily_is_due(Some(&stored), NOW), due, "age {age} s");
    }
}

#[test]
fn update_check_is_due_when_the_stored_time_is_in_the_future() {
    for ahead in [1, 10, DAY, 100 * DAY] {
        let stored = (NOW + ahead).to_string();
        assert!(daily_is_due(Some(&stored), NOW), "{ahead} s ahead");
    }
}

#[test]
fn update_check_is_due_when_the_stored_value_is_not_an_integer() {
    for stored in [
        "",
        "yesterday",
        "1.5",
        "-5",
        " 1800000000",
        "1800000000 ",
        "0x10",
        "1e9",
    ] {
        assert!(daily_is_due(Some(stored), NOW), "{stored:?}");
    }
}

static NOTICE_LANGUAGE: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn notice_in(language: &str, latest: Option<&str>, current: &str) -> Option<String> {
    let _guard = NOTICE_LANGUAGE.lock().unwrap_or_else(|e| e.into_inner());
    crate::i18n::set_language(language);
    let notice = update_notice_text(latest, version(current));
    crate::i18n::set_language("en");
    notice
}

#[test]
fn update_notice_text_names_both_versions_and_the_update_command() {
    assert_eq!(
        notice_in("en", Some("0.13.0"), "0.12.11").as_deref(),
        Some(
            "A new version of ac is available: 0.13.0 (installed: 0.12.11). \
             Run \"ac self-update\" to update."
        )
    );
}

#[test]
fn update_notice_text_is_absent_unless_the_stored_latest_is_newer() {
    for (latest, current) in [
        (Some("0.12.11"), "0.12.11"),
        (Some("0.12.10"), "0.12.11"),
        (Some("0.9.0"), "0.12.11"),
        (Some("v0.12.11"), "0.12.11"),
        (Some(""), "0.12.11"),
        (Some("latest"), "0.12.11"),
        (Some("0.13"), "0.12.11"),
        (Some("0.13.0-rc.1"), "0.12.11"),
        (None, "0.12.11"),
    ] {
        assert_eq!(notice_in("en", latest, current), None, "{latest:?}");
    }
}

#[test]
fn update_notice_text_follows_the_active_language() {
    assert_eq!(
        notice_in("pt_BR", Some("0.13.0"), "0.12.11").as_deref(),
        Some(
            "Há uma nova versão do ac disponível: 0.13.0 (instalada: 0.12.11). \
             Execute \"ac self-update\" para atualizar."
        )
    );
}

fn parsed(line: &str) -> Command {
    use clap::Parser;
    let argv = std::iter::once("ac").chain(line.split_whitespace());
    crate::cli::Cli::try_parse_from(argv)
        .unwrap_or_else(|e| panic!("{line:?} did not parse: {e}"))
        .command
        .unwrap_or_else(|| panic!("{line:?} parsed to no command"))
}

#[test]
fn update_notice_eligible_for_a_person_at_a_terminal_running_a_plain_command() {
    for line in [
        "setup list",
        "setup language",
        "get 10/101",
        "current",
        "mine",
        "browse",
        "comment 10/101 -m hello",
        "time log 10/101 --hours 1",
        "time report --period month",
        "task create --project 10 --name n",
        "task set 10/101 --status open",
        "task attach 10/101 --attach f.txt",
    ] {
        assert!(update_notice_eligible(&parsed(line), true, None), "{line}");
    }
}

#[test]
fn update_notice_eligible_never_when_stderr_is_not_a_terminal() {
    for line in ["setup list", "get 10/101", "mine", "browse"] {
        assert!(
            !update_notice_eligible(&parsed(line), false, None),
            "{line}"
        );
    }
}

#[test]
fn update_notice_eligible_never_with_a_json_flag() {
    for line in [
        "get 10/101 --json",
        "current --json",
        "mine --json",
        "browse --json",
        "comment 10/101 -m hello --json",
        "time log 10/101 --hours 1 --json",
        "task create --project 10 --name n --json",
        "task set 10/101 --status open --json",
        "task attach 10/101 --attach f.txt --json",
    ] {
        assert!(!update_notice_eligible(&parsed(line), true, None), "{line}");
    }
}

#[test]
fn update_notice_eligible_never_for_the_standalone_commands() {
    for line in [
        "mcp",
        "schema",
        "skill",
        "skill list",
        "self-update",
        "self-update --check",
        "self-update --json",
    ] {
        assert!(!update_notice_eligible(&parsed(line), true, None), "{line}");
    }
}

#[test]
fn update_notice_eligible_honours_the_opt_out_variable() {
    let command = parsed("setup list");
    for (opt_out, eligible) in [
        (None, true),
        (Some(""), true),
        (Some("0"), true),
        (Some("1"), false),
        (Some("true"), false),
        (Some("yes"), false),
    ] {
        assert_eq!(
            update_notice_eligible(&command, true, opt_out),
            eligible,
            "{opt_out:?}"
        );
    }
}
