//! Release-check state and commands. The desktop injects a non-blocking transport; the engine
//! owns the result so CLI, MCP and the GUI query the same state without network dependencies.

use std::sync::mpsc::{Receiver, TryRecvError};

use semver::Version;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::commands::{CommandSpec, always};
use crate::{EngineError, Result, Session};

pub const RELEASES: &str = "https://github.com/storytold/photocraft/releases";

/// Dithershop's own release channel: the GitHub repository (`owner/name`) whose releases Help ▸
/// Check for Updates reads. Off unless set, at build time with `DITHERSHOP_UPDATE_REPO` or at run
/// time with [`set_repo`] (the desktop reads `update-repo.txt` in its settings folder). The
/// repository's releases must be public: the check is anonymous.
pub const BUILD_REPO: Option<&str> = option_env!("DITHERSHOP_UPDATE_REPO");
static REPO: std::sync::OnceLock<String> = std::sync::OnceLock::new();

/// Whether `repo` looks like `owner/name` (GitHub's characters only).
pub fn valid_repo(repo: &str) -> bool {
    let mut parts = repo.split('/');
    let ok = |p: Option<&str>| {
        p.is_some_and(|p| {
            !p.is_empty() && p != "." && p != ".." && p.len() <= 100 && p.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
        })
    };
    ok(parts.next()) && ok(parts.next()) && parts.next().is_none()
}

/// Sets the release repository for this run; `false` (and nothing set) when it is not
/// `owner/name` or one was already set.
pub fn set_repo(repo: &str) -> bool {
    let repo = repo.trim();
    valid_repo(repo) && REPO.set(repo.to_string()).is_ok()
}

/// The release repository, when one is configured.
pub fn repo() -> Option<&'static str> {
    REPO.get().map(String::as_str).or(BUILD_REPO.filter(|r| valid_repo(r)))
}

/// The configured repository's releases page.
pub fn releases_url() -> Option<String> {
    repo().map(|r| format!("https://github.com/{r}/releases"))
}

/// The configured repository's latest-release API address.
pub fn latest_release_api() -> Option<String> {
    repo().map(|r| format!("https://api.github.com/repos/{r}/releases/latest"))
}
pub type CheckResult = std::result::Result<Option<Release>, String>;
/// Starts background work and returns immediately. No document or personal data is sent.
pub type CheckFn = Box<dyn FnMut() -> std::result::Result<Receiver<CheckResult>, String> + Send>;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Release {
    pub version: String,
    pub url: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "camelCase")]
pub enum Status {
    #[default]
    Idle,
    Checking,
    UpToDate,
    Available {
        release: Release,
    },
    Failed {
        message: String,
    },
}

#[derive(Default)]
pub struct Updates {
    pub check: Option<CheckFn>,
    pub status: Status,
    pending: Option<Receiver<CheckResult>>,
}

impl Updates {
    /// Consume a completed check; a disconnected worker becomes an actionable error.
    pub fn poll(&mut self) -> bool {
        let Some(rx) = &self.pending else { return false };
        let result = match rx.try_recv() {
            Ok(r) => r,
            Err(TryRecvError::Empty) => return false,
            Err(TryRecvError::Disconnected) => Err("The update check stopped before returning a result".into()),
        };
        self.pending = None;
        self.status = match result {
            Ok(Some(release)) => Status::Available { release },
            Ok(None) => Status::UpToDate,
            Err(message) => Status::Failed { message },
        };
        true
    }
}

/// Interpret GitHub's latest-release response. Never trust a remote URL: construct the release
/// page from a validated tag in our own repository. Build metadata doesn't affect precedence.
pub fn parse_release(bytes: &[u8], current: &str) -> CheckResult {
    #[derive(Deserialize)]
    struct GithubRelease {
        tag_name: String,
        draft: bool,
        prerelease: bool,
    }
    let release: GithubRelease = serde_json::from_slice(bytes).map_err(|e| format!("Invalid release response: {e}"))?;
    if release.draft || release.prerelease {
        return Ok(None);
    }
    let tag = &release.tag_name;
    if tag.len() > 128 || !tag.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'+')) {
        return Err("Invalid release tag".into());
    }
    let version = Version::parse(tag.strip_prefix('v').unwrap_or(tag)).map_err(|e| format!("Invalid release version: {e}"))?;
    let current = Version::parse(current).map_err(|e| format!("Invalid installed version: {e}"))?;
    if !version.pre.is_empty() || !version.cmp_precedence(&current).is_gt() {
        return Ok(None);
    }
    let releases = releases_url().unwrap_or_else(|| RELEASES.to_string());
    Ok(Some(Release { version: version.to_string(), url: format!("{releases}/tag/{tag}") }))
}

/// The desktop's check against [`repo`]'s latest GitHub release, on a worker thread; `None` when no
/// repository is configured (Help ▸ Check for Updates is then hidden). Sends nothing but the
/// request itself.
#[cfg(not(target_arch = "wasm32"))]
pub fn github_check() -> Option<CheckFn> {
    let api = latest_release_api()?;
    Some(Box::new(move || {
        let (tx, rx) = std::sync::mpsc::channel();
        let api = api.clone();
        std::thread::Builder::new()
            .name("dithershop-update-check".into())
            .spawn(move || {
                let agent: ureq::Agent = ureq::Agent::config_builder()
                    .timeout_global(Some(std::time::Duration::from_secs(20)))
                    .user_agent("Dithershop")
                    .tls_config(ureq::tls::TlsConfig::builder().root_certs(ureq::tls::RootCerts::PlatformVerifier).build())
                    .http_status_as_error(false)
                    .build()
                    .into();
                let result = match agent.get(&api).header("Accept", "application/vnd.github+json").call() {
                    Err(e) => Err(format!("Could not reach GitHub: {e}")),
                    Ok(reply) if reply.status().as_u16() == 404 => Err("No public release was found for Dithershop's release repository".into()),
                    Ok(reply) if reply.status().as_u16() >= 400 => Err(format!("GitHub answered HTTP {}", reply.status().as_u16())),
                    Ok(mut reply) => match reply.body_mut().with_config().limit(1 << 20).read_to_vec() {
                        Ok(bytes) => parse_release(&bytes, crate::build_info::VERSION),
                        Err(e) => Err(format!("The release information could not be read: {e}")),
                    },
                };
                let _ = tx.send(result);
            })
            .map_err(|e| format!("Could not start the update check: {e}"))?;
        Ok(rx)
    }))
}

fn empty_params(p: &Value) -> Result<()> {
    if p.as_object().is_some_and(|p| p.is_empty()) { Ok(()) } else { Err(EngineError::Other("update commands take an empty object".into())) }
}

fn enabled(s: &Session) -> std::result::Result<(), String> {
    s.updates.check.as_ref().map(|_| ()).ok_or_else(|| "Update checks are unavailable in this frontend".into())
}

fn check(s: &mut Session, p: &Value) -> Result<Value> {
    empty_params(p)?;
    // Repeated automation requests must not spawn an unbounded number of network workers.
    if s.updates.pending.is_none() {
        let start = s.updates.check.as_mut().ok_or_else(|| EngineError::Other("Update checks are unavailable in this frontend".into()))?;
        match start() {
            Ok(rx) => {
                s.updates.pending = Some(rx);
                s.updates.status = Status::Checking;
            }
            Err(message) => {
                s.updates.status = Status::Failed { message: message.clone() };
                return Err(EngineError::Other(message));
            }
        }
    }
    Ok(json!(s.updates.status))
}

pub fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec {
            id: "help.checkForUpdates",
            label: "Check for Updates…",
            menu: &["Help"],
            shortcut: None,
            params: "{}",
            enabled,
            run: check,
            journal: false,
        },
        CommandSpec {
            id: "updates.status",
            label: "Update Check Status",
            menu: &[],
            shortcut: None,
            params: "{}",
            enabled: always,
            run: |s, p| {
                empty_params(p)?;
                s.updates.poll();
                Ok(json!({"supported": s.updates.check.is_some(), "currentVersion": crate::build_info::VERSION, "result": s.updates.status}))
            },
            journal: false,
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn response(tag: &str) -> Vec<u8> {
        serde_json::to_vec(&json!({"tag_name": tag, "draft": false, "prerelease": false, "html_url": "https://untrusted.example"})).unwrap()
    }

    #[test]
    fn release_repositories_are_owner_slash_name() {
        assert!(valid_repo("someone/dithershop"));
        assert!(valid_repo("a-b/c_d.e"));
        for bad in ["", "dithershop", "a/b/c", "/b", "a/", "a b/c", "a/b?x=1", "../x"] {
            assert!(!valid_repo(bad), "{bad}");
        }
        assert!(!set_repo("not a repo"));
    }

    #[test]
    fn semantic_versions_and_trusted_links() {
        let release = parse_release(&response("v0.10.0"), "0.9.0").unwrap().unwrap();
        assert_eq!(release.version, "0.10.0");
        assert_eq!(release.url, format!("{RELEASES}/tag/v0.10.0"));
        for tag in ["v0.9.0", "v0.8.9", "v0.9.0+build.2", "v1.0.0-rc.1"] {
            assert_eq!(parse_release(&response(tag), "0.9.0").unwrap(), None, "{tag}");
        }
        assert!(parse_release(&response("0.9.0"), "0.9.0-rc.1").unwrap().is_some());
    }

    #[test]
    fn unpublished_and_hostile_responses() {
        for flag in ["draft", "prerelease"] {
            let mut v: Value = serde_json::from_slice(&response("v1.0.0")).unwrap();
            v[flag] = json!(true);
            assert_eq!(parse_release(&serde_json::to_vec(&v).unwrap(), "0.7.0").unwrap(), None);
        }
        for tag in ["", "latest", "v1.0.0/../evil", "v1.0.0?next=evil", "v1.0.0\n", "版本1.0.0", "999999999999999999999.0.0"] {
            assert!(parse_release(&response(tag), "0.7.0").is_err(), "{tag}");
        }
        for bytes in [b"not JSON".as_slice(), b"{}", b"null", b"{\"tag_name\":42}"] {
            assert!(parse_release(bytes, "0.7.0").is_err());
        }
    }

    #[test]
    fn commands_are_nonblocking_deduplicated_and_queryable_without_a_document() {
        let mut s = Session::new();
        let (tx, rx) = std::sync::mpsc::channel();
        let mut rx = Some(rx);
        s.updates.check = Some(Box::new(move || Ok(rx.take().expect("only one worker"))));
        for _ in 0..3 {
            assert_eq!(s.execute("help.checkForUpdates", json!({})).unwrap()["status"], "checking");
        }
        tx.send(Ok(Some(Release { version: "1.0.0".into(), url: format!("{RELEASES}/tag/v1.0.0") }))).unwrap();
        let status = s.execute("updates.status", json!({})).unwrap();
        assert_eq!(status["result"]["status"], "available");
        assert_eq!(status["result"]["release"]["version"], "1.0.0");
        assert!(s.journal.is_empty());
    }

    #[test]
    fn graceful_failures_and_preference_compatibility() {
        let mut s = Session::new();
        assert!(s.execute("help.checkForUpdates", json!({})).is_err());
        for p in [Value::Null, json!([]), json!({"url": "evil"}), json!("bad")] {
            assert!(s.execute("updates.status", p.clone()).is_err());
            assert!(check(&mut s, &p).is_err());
        }
        s.updates.check = Some(Box::new(|| Err("Could not start worker".into())));
        assert!(s.execute("help.checkForUpdates", json!({})).is_err());
        assert!(matches!(s.updates.status, Status::Failed { .. }));
        s.updates.check = Some(Box::new(|| {
            let (_tx, rx) = std::sync::mpsc::channel();
            Ok(rx)
        }));
        s.execute("help.checkForUpdates", json!({})).unwrap();
        assert_eq!(s.execute("updates.status", json!({})).unwrap()["result"]["status"], "failed");
        s.load_prefs_json("{}").unwrap();
        assert!(s.prefs().general.automatically_check_updates);
        s.execute("prefs.set", json!({"path": "general.automaticallyCheckUpdates", "value": false})).unwrap();
        let saved = s.prefs_to_json();
        let mut restored = Session::new();
        restored.load_prefs_json(&saved).unwrap();
        assert!(!restored.prefs().general.automatically_check_updates);
    }
}
