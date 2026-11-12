//! "My Looks": Dither Studio stacks the user keeps, in named collections (My Looks, My Flares,
//! My Skies, or any name), listed in the studio's Looks menu beside the built-in ones.
//!
//! Each look is one small JSON file, `<looks folder>/<collection>/<name>.json`, holding
//! `{"version":1,"kind":"look","collection","name","stack"}`, so collections can be copied or
//! shared as folders. The desktop sets the folder ([`set_dir`]); without one (the web build,
//! tests) nothing is saved and the list is empty.

use std::path::PathBuf;
use std::sync::{Mutex, OnceLock, PoisonError};

use serde_json::{Value, json};

use crate::commands::CommandSpec;
use crate::{EngineError, Result, Session};

/// A saved look.
#[derive(Clone, Debug, PartialEq)]
pub struct UserLook {
    pub collection: String,
    pub name: String,
    pub stack: Value,
}

/// The collection a look goes into when none is named.
pub const DEFAULT_COLLECTION: &str = "My Looks";
/// Most looks kept (and listed); more files are ignored.
const MAX_LOOKS: usize = 1000;
/// Largest look file read.
const MAX_BYTES: u64 = 4 << 20;

static DIR: OnceLock<PathBuf> = OnceLock::new();
static CACHE: Mutex<Option<Vec<UserLook>>> = Mutex::new(None);

/// Sets the folder looks are kept in (the desktop's settings folder + `looks`).
pub fn set_dir(dir: PathBuf) {
    let _ = DIR.set(dir);
    *CACHE.lock().unwrap_or_else(PoisonError::into_inner) = None;
}

/// Whether `name` can be a collection or look name: 1–60 characters, letters, digits, spaces and
/// `-_.,'&()+!#`, not starting with a dot or space (so it is a plain file name everywhere).
pub fn valid_name(name: &str) -> bool {
    let n = name.chars().count();
    (1..=60).contains(&n)
        && !name.starts_with(['.', ' '])
        && !name.ends_with([' ', '.'])
        && name.chars().all(|c| c.is_alphanumeric() || " -_.,'&()+!#".contains(c))
        && !reserved(name)
}

/// Windows device names, which can't be file names there whatever the extension.
fn reserved(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or(name).trim().to_ascii_uppercase();
    matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (stem.len() == 4 && (stem.starts_with("COM") || stem.starts_with("LPT")) && stem.ends_with(|c: char| c.is_ascii_digit()))
}

/// Every saved look, collections and names sorted.
pub fn list() -> Vec<UserLook> {
    let mut cache = CACHE.lock().unwrap_or_else(PoisonError::into_inner);
    if cache.is_none() {
        *cache = Some(load());
    }
    cache.clone().unwrap_or_default()
}

#[cfg(not(target_arch = "wasm32"))]
fn load() -> Vec<UserLook> {
    let Some(dir) = DIR.get() else { return Vec::new() };
    let mut out = Vec::new();
    let Ok(collections) = std::fs::read_dir(dir) else { return out };
    for c in collections.flatten().filter(|e| e.file_type().is_ok_and(|t| t.is_dir())) {
        let collection = c.file_name().to_string_lossy().into_owned();
        if !valid_name(&collection) {
            continue;
        }
        let Ok(files) = std::fs::read_dir(c.path()) else { continue };
        for f in files.flatten() {
            if out.len() >= MAX_LOOKS {
                break;
            }
            let path = f.path();
            if path.extension().and_then(|e| e.to_str()) != Some("json") || f.metadata().map_or(true, |m| m.len() > MAX_BYTES) {
                continue;
            }
            let Some(name) = path.file_stem().map(|s| s.to_string_lossy().into_owned()).filter(|n| valid_name(n)) else { continue };
            let Some(stack) = std::fs::read(&path).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()).and_then(|v| v.get("stack").cloned()) else {
                continue;
            };
            if super::effects_from_json(&stack).is_ok_and(|fx| !fx.is_empty()) {
                out.push(UserLook { collection: collection.clone(), name, stack });
            }
        }
    }
    out.sort_by_key(|l| (l.collection.to_lowercase(), l.name.to_lowercase()));
    out
}

#[cfg(target_arch = "wasm32")]
fn load() -> Vec<UserLook> {
    Vec::new()
}

fn bad(cmd: &str, msg: impl Into<String>) -> EngineError {
    EngineError::BadParams { cmd: cmd.into(), msg: msg.into() }
}

fn names(cmd: &str, p: &Value) -> Result<(String, String)> {
    let collection = match p.get("collection") {
        None | Some(Value::Null) => DEFAULT_COLLECTION.to_string(),
        Some(v) => v.as_str().map(str::trim).ok_or_else(|| bad(cmd, "`collection` must be a string"))?.to_string(),
    };
    let name = p.get("name").and_then(Value::as_str).map(str::trim).ok_or_else(|| bad(cmd, "need a `name`"))?.to_string();
    for n in [&collection, &name] {
        if !valid_name(n) {
            return Err(bad(cmd, format!("{n:?} can't be used as a name: 1-60 letters, digits, spaces or -_.,'&()+!#")));
        }
    }
    Ok((collection, name))
}

#[cfg(not(target_arch = "wasm32"))]
fn save(_: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "dither.looks.save";
    let (collection, name) = names(CMD, p)?;
    let mut stack = p.get("stack").filter(|v| v.is_object()).cloned().ok_or_else(|| bad(CMD, "need a `stack` object (filter.ditherStudio's params)"))?;
    if let Some(o) = stack.as_object_mut() {
        o.remove("frame");
    }
    let effects = super::effects_from_json(&stack).map_err(|m| bad(CMD, m))?;
    if effects.is_empty() {
        return Err(bad(CMD, "the stack has no effects"));
    }
    let dir = DIR.get().ok_or_else(|| EngineError::Other("there is no settings folder to keep looks in".into()))?.join(&collection);
    if list().len() >= MAX_LOOKS {
        return Err(EngineError::Other(format!("at most {MAX_LOOKS} looks can be kept; delete some first")));
    }
    std::fs::create_dir_all(&dir).map_err(|e| EngineError::Other(format!("could not create {}: {e}", dir.display())))?;
    let file = dir.join(format!("{name}.json"));
    let body = json!({"version": 1, "kind": "look", "collection": collection, "name": name, "stack": stack});
    let bytes = serde_json::to_vec_pretty(&body).map_err(|e| EngineError::Other(e.to_string()))?;
    std::fs::write(&file, bytes).map_err(|e| EngineError::Other(format!("could not save {}: {e}", file.display())))?;
    *CACHE.lock().unwrap_or_else(PoisonError::into_inner) = None;
    Ok(json!({"collection": collection, "name": name, "path": file.display().to_string()}))
}

#[cfg(not(target_arch = "wasm32"))]
fn delete(_: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "dither.looks.delete";
    let (collection, name) = names(CMD, p)?;
    let dir = DIR.get().ok_or_else(|| EngineError::Other("no looks are kept here".into()))?.join(&collection);
    let file = dir.join(format!("{name}.json"));
    if !file.is_file() {
        return Err(bad(CMD, format!("there is no look {name:?} in {collection:?}")));
    }
    std::fs::remove_file(&file).map_err(|e| EngineError::Other(format!("could not delete {}: {e}", file.display())))?;
    // An emptied collection folder goes too (fails harmlessly when something else is in it).
    let _ = std::fs::remove_dir(&dir);
    *CACHE.lock().unwrap_or_else(PoisonError::into_inner) = None;
    Ok(json!({"deleted": true, "collection": collection, "name": name}))
}

#[cfg(target_arch = "wasm32")]
fn save(_: &mut Session, _: &Value) -> Result<Value> {
    Err(EngineError::Other("saved looks need the desktop app".into()))
}

#[cfg(target_arch = "wasm32")]
fn delete(_: &mut Session, _: &Value) -> Result<Value> {
    Err(EngineError::Other("saved looks need the desktop app".into()))
}

fn list_cmd(_: &mut Session, _: &Value) -> Result<Value> {
    Ok(json!({"looks": list().into_iter().map(|l| json!({"collection": l.collection, "name": l.name, "stack": l.stack})).collect::<Vec<_>>()}))
}

pub fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec {
            id: "dither.looks.save",
            label: "Save Dither Look",
            menu: &[],
            shortcut: None,
            params: r#"{"name":str,"collection":str="My Looks","stack":json} → {collection,name,path} (keeps a Dither Studio stack in a named collection of the Looks menu; same name replaces)"#,
            enabled: |_| Ok(()),
            run: save,
            journal: false,
        },
        CommandSpec {
            id: "dither.looks.list",
            label: "Saved Dither Looks",
            menu: &[],
            shortcut: None,
            params: "{} → {looks:[{collection,name,stack}]}",
            enabled: |_| Ok(()),
            run: list_cmd,
            journal: false,
        },
        CommandSpec {
            id: "dither.looks.delete",
            label: "Delete Dither Look",
            menu: &[],
            shortcut: None,
            params: r#"{"name":str,"collection":str="My Looks"} → {deleted}"#,
            enabled: |_| Ok(()),
            run: delete,
            journal: false,
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_plain_file_names() {
        for ok in ["My Looks", "Flares #2", "Rock 'n' Roll", "a"] {
            assert!(valid_name(ok), "{ok}");
        }
        for bad in ["", ".hidden", "a/b", "a\\b", "..", " lead", "trail ", "con:", "CON", "lpt1", &"x".repeat(61), "tab\t"] {
            assert!(!valid_name(bad), "{bad:?}");
        }
    }

    #[test]
    fn bad_params_are_errors_not_panics() {
        let mut s = Session::new();
        for p in [json!({}), json!({"name": 3}), json!({"name": "../x"}), json!({"name": "ok", "collection": 5}), json!({"name": "ok", "stack": "no"})] {
            assert!(s.execute("dither.looks.save", p.clone()).is_err(), "{p}");
            assert!(s.execute("dither.looks.delete", p.clone()).is_err(), "{p}");
        }
        assert!(s.execute("dither.looks.list", json!({})).is_ok());
    }
}
