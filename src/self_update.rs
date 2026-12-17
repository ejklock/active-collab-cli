//! `ac self-update`: replace the running binary with the latest GitHub Release.
//!
//! The release lookup (`latest_release`) stands apart from the download and the
//! swap, so a caller that only needs to know whether a newer version exists can
//! use it alone. The download is trusted only through the SHA-256 digest GitHub
//! reports for the asset, and nothing reaches the install path before it matches.

use crate::agent_json::json_line;
use crate::cli::SelfUpdateArgs;
use anyhow::{anyhow, bail, Context, Result};
use reqwest::header::ACCEPT;
use reqwest::Client;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Where the releases API lives unless `AC_SELF_UPDATE_URL` says otherwise.
const DEFAULT_BASE_URL: &str = "https://api.github.com/repos/ejklock/active-collab-cli";

/// Environment variable that replaces the releases API base URL.
const BASE_URL_ENV: &str = "AC_SELF_UPDATE_URL";

const DIGEST_PREFIX: &str = "sha256:";
const SHA256_HEX_LEN: usize = 64;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(120);

/// A `MAJOR.MINOR.PATCH` version; the derived order compares the numbers in that order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version {
    pub major: u64,
    pub minor: u64,
    pub patch: u64,
}

impl Version {
    /// Parse `MAJOR.MINOR.PATCH` with an optional leading `v`.
    ///
    /// # Arguments
    /// * `text` - A release tag or a crate version.
    ///
    /// # Returns
    /// The version, or `None` for anything else: fewer or more than three
    /// numbers, a non-digit, a pre-release or build suffix, a number too large.
    pub fn parse(text: &str) -> Option<Version> {
        let mut parts = text.strip_prefix('v').unwrap_or(text).split('.');
        let version = Version {
            major: number(parts.next()?)?,
            minor: number(parts.next()?)?,
            patch: number(parts.next()?)?,
        };
        parts.next().is_none().then_some(version)
    }
}

fn number(part: &str) -> Option<u64> {
    if part.is_empty() || !part.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    part.parse().ok()
}

impl std::fmt::Display for Version {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

/// What `ac self-update --json` prints.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct SelfUpdateOutput {
    /// The version of the running binary.
    current: String,
    /// The version of the latest release.
    latest: String,
    /// Whether this run replaced the binary.
    updated: bool,
}

/// One downloadable file of a release.
#[derive(Debug, Clone, Deserialize)]
pub struct ReleaseAsset {
    name: String,
    #[serde(rename = "browser_download_url")]
    url: String,
    /// `sha256:<hex>` as GitHub reports it; absent or null on old assets.
    #[serde(default)]
    digest: Option<String>,
}

#[derive(Debug, Deserialize)]
struct LatestDocument {
    tag_name: String,
    #[serde(default)]
    assets: Vec<ReleaseAsset>,
}

/// The latest published release.
#[derive(Debug)]
pub struct Release {
    pub version: Version,
    assets: Vec<ReleaseAsset>,
}

impl Release {
    /// The asset whose name is exactly `name`; no other field picks an asset.
    pub fn asset(&self, name: &str) -> Option<&ReleaseAsset> {
        self.assets.iter().find(|asset| asset.name == name)
    }
}

/// The HTTP client of the update: rustls, a timeout, the default redirect
/// policy (the download answers with a redirect to a CDN host), a `User-Agent`
/// that GitHub's API requires, and no instance token.
///
/// # Errors
/// When the client cannot be built.
pub fn http_client() -> Result<Client> {
    Client::builder()
        .use_rustls_tls()
        .connect_timeout(CONNECT_TIMEOUT)
        .timeout(REQUEST_TIMEOUT)
        .user_agent(format!("ac/{}", env!("CARGO_PKG_VERSION")))
        .build()
        .context("cannot build the HTTP client")
}

/// Fetch the latest release of the repository.
///
/// # Arguments
/// * `client` - A client from `http_client`.
/// * `base` - The releases API base URL, without a trailing `/releases/latest`.
///
/// # Returns
/// The release's version and assets.
///
/// # Errors
/// When the API is unreachable, answers a non-success status or a body that is
/// not a release, or the tag is not `MAJOR.MINOR.PATCH`.
pub async fn latest_release(client: &Client, base: &str) -> Result<Release> {
    let url = format!("{}/releases/latest", base.trim_end_matches('/'));
    let response = client
        .get(&url)
        .header(ACCEPT, "application/vnd.github+json")
        .send()
        .await
        .with_context(|| format!("cannot reach {url}"))?;
    let status = response.status();
    if !status.is_success() {
        bail!("the latest release lookup at {url} answered {status}");
    }
    let document: LatestDocument = response
        .json()
        .await
        .context("cannot read the latest release: the answer is not a release document")?;
    let version = Version::parse(&document.tag_name).ok_or_else(|| {
        anyhow!(
            "the latest release tag {:?} is not MAJOR.MINOR.PATCH",
            document.tag_name
        )
    })?;
    Ok(Release {
        version,
        assets: document.assets,
    })
}

/// The name `release.yml` publishes the binary under for a platform.
///
/// # Arguments
/// * `os` - `std::env::consts::OS`.
/// * `arch` - `std::env::consts::ARCH`.
///
/// # Returns
/// The asset name, or `None` for a platform no release is built for.
pub fn platform_asset_name(os: &str, arch: &str) -> Option<&'static str> {
    match (os, arch) {
        ("linux", "x86_64") => Some("active-collab-linux-x86_64"),
        ("linux", "aarch64") => Some("active-collab-linux-arm64"),
        ("macos", "x86_64") => Some("active-collab-macos-x86_64"),
        ("macos", "aarch64") => Some("active-collab-macos-arm64"),
        ("windows", "x86_64") => Some("active-collab-windows-x86_64.exe"),
        _ => None,
    }
}

/// Everything one update run needs, apart from the swap.
pub struct UpdateRequest<'a> {
    /// Releases API base URL.
    pub base: &'a str,
    /// Version of the running binary.
    pub current: Version,
    /// Name of the release asset for this platform.
    pub asset_name: &'a str,
    /// The real path of the running binary.
    pub target: &'a Path,
    /// Report only; never download or replace.
    pub check: bool,
    /// Print the typed result as one JSON line.
    pub json: bool,
}

/// Puts the verified bytes at the install path.
pub type Swap<'a> = &'a dyn Fn(&Path, &[u8]) -> std::io::Result<()>;

/// How a run ended.
enum State {
    UpToDate,
    Available,
    Installed,
}

struct Outcome {
    latest: Version,
    state: State,
}

/// The hex SHA-256 the release declares for an asset.
fn expected_sha256(asset: &ReleaseAsset) -> Result<String> {
    let name = &asset.name;
    let digest = asset.digest.as_deref().ok_or_else(|| {
        anyhow!("GitHub reports no digest for {name}, so the download cannot be verified")
    })?;
    let hex = digest.strip_prefix(DIGEST_PREFIX).ok_or_else(|| {
        anyhow!("unsupported digest {digest:?} for {name}: only sha256 is accepted")
    })?;
    if hex.len() != SHA256_HEX_LEN || !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        bail!("malformed digest {digest:?} for {name}");
    }
    Ok(hex.to_ascii_lowercase())
}

fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

async fn download(client: &Client, url: &str) -> Result<Vec<u8>> {
    let response = client
        .get(url)
        .send()
        .await
        .with_context(|| format!("cannot download {url}"))?;
    let status = response.status();
    if !status.is_success() {
        bail!("downloading the release asset answered {status}");
    }
    let bytes = response
        .bytes()
        .await
        .context("the download was interrupted")?;
    Ok(bytes.to_vec())
}

fn swap_error(target: &Path, error: &std::io::Error) -> anyhow::Error {
    let path = target.display();
    if error.kind() == std::io::ErrorKind::PermissionDenied {
        anyhow!(
            "cannot replace {path}: permission denied. Re-run with the rights needed to write \
             there (for example with sudo), or reinstall with the installer (install.sh)"
        )
    } else {
        anyhow!("cannot replace {path}: {error}")
    }
}

async fn update(request: &UpdateRequest<'_>, swap: Swap<'_>) -> Result<Outcome> {
    let client = http_client()?;
    let release = latest_release(&client, request.base).await?;
    let latest = release.version;
    if latest <= request.current {
        return Ok(Outcome {
            latest,
            state: State::UpToDate,
        });
    }
    if request.check {
        return Ok(Outcome {
            latest,
            state: State::Available,
        });
    }
    let asset = release.asset(request.asset_name).ok_or_else(|| {
        anyhow!(
            "release {latest} has no asset named {} for this platform",
            request.asset_name
        )
    })?;
    let expected = expected_sha256(asset)?;
    let bytes = download(&client, &asset.url).await?;
    if sha256_hex(&bytes) != expected {
        bail!(
            "the downloaded {} does not match the digest GitHub reports; nothing was replaced",
            asset.name
        );
    }
    swap(request.target, &bytes).map_err(|error| swap_error(request.target, &error))?;
    Ok(Outcome {
        latest,
        state: State::Installed,
    })
}

fn describe(request: &UpdateRequest<'_>, outcome: &Outcome) -> String {
    let (current, latest) = (request.current, outcome.latest);
    match outcome.state {
        State::UpToDate => format!("ac {current} is up to date (latest release {latest})."),
        State::Available => format!(
            "ac {current} is installed; the latest release is {latest}. \
             Run `ac self-update` to install it."
        ),
        State::Installed => format!(
            "Updated ac from {current} to {latest} at {}.",
            request.target.display()
        ),
    }
}

/// Run one update: look up the latest release and, unless `check` is set and
/// the release is newer, download, verify and install it.
///
/// # Arguments
/// * `request` - The running version, the platform asset, the install path and the flags.
/// * `swap` - Puts the verified bytes at the install path.
/// * `out` - Receives the result: text, or one JSON line with `json`.
/// * `err` - Receives the error message.
///
/// # Returns
/// The exit code: 0 when the install is current, a newer release was reported
/// or the binary was replaced; 1 on any failure, with nothing replaced and
/// nothing written to `out`.
pub async fn self_update_core(
    request: &UpdateRequest<'_>,
    swap: Swap<'_>,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    match update(request, swap).await {
        Ok(outcome) => {
            let line = if request.json {
                json_line(&SelfUpdateOutput {
                    current: request.current.to_string(),
                    latest: outcome.latest.to_string(),
                    updated: matches!(outcome.state, State::Installed),
                })
            } else {
                describe(request, &outcome)
            };
            writeln!(out, "{line}").ok();
            0
        }
        Err(error) => {
            writeln!(err, "Error: {error:#}").ok();
            1
        }
    }
}

/// A file holding the verified bytes next to the install path, removed when dropped.
struct StagedFile(PathBuf);

impl StagedFile {
    fn write(target: &Path, bytes: &[u8]) -> std::io::Result<StagedFile> {
        let (Some(dir), Some(name)) = (target.parent(), target.file_name()) else {
            return Err(std::io::Error::other(
                "the install path has no parent directory",
            ));
        };
        let path = dir.join(format!(
            ".{}.update-{}",
            name.to_string_lossy(),
            std::process::id()
        ));
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o700);
        let mut file = options.open(&path)?;
        let staged = StagedFile(path);
        file.write_all(bytes)?;
        file.sync_all()?;
        Ok(staged)
    }
}

impl Drop for StagedFile {
    fn drop(&mut self) {
        std::fs::remove_file(&self.0).ok();
    }
}

/// Replace the running binary with `bytes`, keeping its permissions.
///
/// The bytes are staged beside `target` and renamed over it, an atomic swap
/// within one directory that replaces the file `target` names and never a
/// link that points at it.
///
/// # Arguments
/// * `target` - The canonical path of the running binary.
/// * `bytes` - The verified release asset.
///
/// # Errors
/// An I/O error when the bytes cannot be staged beside `target`, `target`
/// cannot be read, or the rename fails; `target` is left unchanged and the
/// staged file is removed.
#[cfg(unix)]
pub fn replace_running_binary(target: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let staged = StagedFile::write(target, bytes)?;
    std::fs::set_permissions(&staged.0, std::fs::metadata(target)?.permissions())?;
    std::fs::rename(&staged.0, target)
}

/// Replace the running binary with `bytes`.
///
/// A running `.exe` can be neither overwritten nor renamed over, so the staged
/// file is handed to `self_replace`, which moves the old executable aside.
///
/// # Arguments
/// * `target` - The canonical path of the running binary; the bytes are staged beside it.
/// * `bytes` - The verified release asset.
///
/// # Errors
/// An I/O error when the bytes cannot be staged beside `target` or swapped in;
/// the staged file is removed either way.
#[cfg(windows)]
pub fn replace_running_binary(target: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let staged = StagedFile::write(target, bytes)?;
    self_replace::self_replace(&staged.0)
}

/// The command `ac self-update`.
///
/// # Arguments
/// * `args` - `--check` and `--json`.
///
/// # Returns
/// The exit code.
pub async fn run(args: &SelfUpdateArgs) -> i32 {
    let (mut out, mut err) = (std::io::stdout(), std::io::stderr());
    let (os, arch) = (std::env::consts::OS, std::env::consts::ARCH);
    let Some(asset_name) = platform_asset_name(os, arch) else {
        writeln!(
            err,
            "Error: no release is built for this platform ({os}/{arch})"
        )
        .ok();
        return 1;
    };
    let target = match std::env::current_exe().and_then(|exe| exe.canonicalize()) {
        Ok(path) => path,
        Err(error) => {
            writeln!(err, "Error: cannot locate the running binary: {error}").ok();
            return 1;
        }
    };
    let Some(current) = Version::parse(env!("CARGO_PKG_VERSION")) else {
        writeln!(err, "Error: the running version is not MAJOR.MINOR.PATCH").ok();
        return 1;
    };
    let base = std::env::var(BASE_URL_ENV)
        .ok()
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| DEFAULT_BASE_URL.to_owned());
    let request = UpdateRequest {
        base: &base,
        current,
        asset_name,
        target: &target,
        check: args.check,
        json: args.json,
    };
    self_update_core(&request, &replace_running_binary, &mut out, &mut err).await
}

#[cfg(test)]
#[path = "../tests/unit/self_update.rs"]
mod tests;
