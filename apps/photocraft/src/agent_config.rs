//! Agent control for every launch. The Windows installer (`-AgentControl`) writes
//! `agent-control.json` beside the preferences: the control port, token file and automation
//! folders. When Dithershop starts without control flags (opened from a file, the taskbar or a
//! shortcut without arguments), it reads them from there, so MCP agents always connect to the
//! window the person already has open instead of needing a separate launch.
//!
//! Command-line flags win: any control, token or root flag means the file is not read at all, so a
//! scripted launch never mixes its own settings with the installed ones.

use std::path::{Path, PathBuf};

use photocraft_automation::args::{AutomationArgs, ControlArgs};

pub const FILE_NAME: &str = "agent-control.json";
/// A settings file larger than this is not a settings file.
const MAX_BYTES: u64 = 64 * 1024;
const MAX_READ_ROOTS: usize = 32;

#[derive(Debug, Default, PartialEq, serde::Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct AgentConfig {
    pub port: Option<u16>,
    pub token_file: Option<PathBuf>,
    pub read_roots: Vec<PathBuf>,
    pub write_root: Option<PathBuf>,
}

/// The installed agent settings in `dir`, if there are usable ones. A missing, oversized or
/// malformed file is no settings (with a log line for the latter two), never a failed launch.
pub fn load(dir: Option<&Path>) -> Option<AgentConfig> {
    let path = dir?.join(FILE_NAME);
    let len = std::fs::metadata(&path).ok()?.len();
    if len > MAX_BYTES {
        log::warn!("{}: larger than {MAX_BYTES} bytes, ignored", path.display());
        return None;
    }
    let text = std::fs::read_to_string(&path).ok()?;
    match serde_json::from_str::<AgentConfig>(text.trim_start_matches('\u{feff}')) {
        Ok(config) if config.port.is_some_and(|p| p != 0) => Some(config),
        Ok(_) => None,
        Err(e) => {
            log::warn!("{}: {e}; agent control stays off for this launch", path.display());
            None
        }
    }
}

/// Fills the control port, token file and roots from `config` when the launch named none of
/// them. Returns whether it did (the port then came from the file, not the command line).
pub fn apply(config: Option<AgentConfig>, port: &mut Option<u16>, auth: &mut ControlArgs, automation: &mut AutomationArgs) -> bool {
    let flagged = port.is_some()
        || auth.control_token.is_some()
        || auth.control_token_file.is_some()
        || !automation.automation_read_root.is_empty()
        || automation.automation_write_root.is_some();
    let Some(config) = config.filter(|_| !flagged) else { return false };
    *port = config.port;
    auth.control_token_file = config.token_file;
    automation.automation_read_root = config.read_roots.into_iter().filter(|r| !r.as_os_str().is_empty()).take(MAX_READ_ROOTS).collect();
    automation.automation_write_root = config.write_root.filter(|r| !r.as_os_str().is_empty());
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn empty() -> (Option<u16>, ControlArgs, AutomationArgs) {
        (None, ControlArgs { control_token: None, control_token_file: None }, AutomationArgs { automation_read_root: vec![], automation_write_root: None })
    }

    fn write(dir: &Path, text: &str) {
        std::fs::write(dir.join(FILE_NAME), text).unwrap();
    }

    #[test]
    fn a_plain_launch_takes_the_installed_settings() {
        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), "\u{feff}{\"port\":7878,\"tokenFile\":\"C:/t.token\",\"readRoots\":[\"D:/A\",\"\",\"D:/B\"],\"writeRoot\":\"D:/A/Active\"}");
        let (mut port, mut auth, mut automation) = empty();
        assert!(apply(load(Some(dir.path())), &mut port, &mut auth, &mut automation));
        assert_eq!(port, Some(7878));
        assert_eq!(auth.control_token_file, Some(PathBuf::from("C:/t.token")));
        assert_eq!(automation.automation_read_root, [PathBuf::from("D:/A"), PathBuf::from("D:/B")]);
        assert_eq!(automation.automation_write_root, Some(PathBuf::from("D:/A/Active")));
    }

    #[test]
    fn any_control_flag_keeps_the_file_out() {
        let config = AgentConfig { port: Some(7878), token_file: None, read_roots: vec!["D:/A".into()], write_root: None };
        let (_, mut auth, mut automation) = empty();
        let mut port = Some(9000);
        assert!(!apply(Some(config), &mut port, &mut auth, &mut automation));
        assert_eq!(port, Some(9000));
        assert!(automation.automation_read_root.is_empty(), "flags are never mixed with the file");
    }

    #[test]
    fn missing_malformed_or_portless_files_leave_control_off() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(load(Some(dir.path())), None, "no file");
        assert_eq!(load(None), None, "no settings folder");
        write(dir.path(), "{not json");
        assert_eq!(load(Some(dir.path())), None);
        write(dir.path(), "{\"port\":0}");
        assert_eq!(load(Some(dir.path())), None);
        write(dir.path(), "{\"port\":70000}");
        assert_eq!(load(Some(dir.path())), None, "out-of-range port");
        write(dir.path(), &" ".repeat(70_000));
        assert_eq!(load(Some(dir.path())), None, "oversized");
    }
}
