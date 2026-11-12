//! Select Subject's learned model: which one to use, and downloading the quality model
//! (see `crate::subject_ai`). The web build has the classical method only.

use serde_json::{Value, json};

use crate::{CommandSpec, EngineError, Result, Session};

#[cfg(not(target_arch = "wasm32"))]
fn status() -> Value {
    use crate::subject_ai as ai;
    json!({
        "model": ai::choice().as_str(),
        "qualityDownloaded": ai::quality_available(),
        "qualitySizeMB": ai::QUALITY_BYTES / 1_000_000,
    })
}

#[cfg(not(target_arch = "wasm32"))]
fn choose(_: &mut Session, p: &Value) -> Result<Value> {
    use crate::subject_ai as ai;
    if let Some(m) = p.get("model") {
        let name = m.as_str().ok_or_else(|| EngineError::BadParams { cmd: "select.subjectModel".into(), msg: "model must be a string".into() })?;
        let c = ai::Choice::parse(name).ok_or_else(|| EngineError::BadParams {
            cmd: "select.subjectModel".into(),
            msg: format!("unknown model {name:?} (auto, fast, quality or classic)"),
        })?;
        if c == ai::Choice::Quality && !ai::quality_available() {
            return Err(EngineError::Other("the quality model isn't downloaded yet: run Select ▸ Download HQ Subject Model first".into()));
        }
        ai::set_choice(c);
    }
    Ok(status())
}

#[cfg(target_arch = "wasm32")]
fn choose(_: &mut Session, _: &Value) -> Result<Value> {
    Err(EngineError::Other("the learned subject models need the desktop app".into()))
}

#[cfg(not(target_arch = "wasm32"))]
fn download(s: &mut Session, _: &Value) -> Result<Value> {
    use crate::subject_ai as ai;
    if ai::quality_available() {
        return Ok(status());
    }
    if ai::models_dir().is_none() {
        return Err(EngineError::Other("there is no settings folder to keep the model in".into()));
    }
    crate::jobs::run(
        s,
        "Downloading HQ Subject Model",
        false,
        |ctx| {
            ai::download_quality(&|f| ctx.progress(f, "Downloading HQ Subject Model (179 MB)"), &|| ctx.cancelled())
                .map_err(|e| if e == "cancelled" { EngineError::Cancelled } else { EngineError::Other(e) })
        },
        |_, path| Ok(json!({ "path": path.display().to_string(), "model": crate::subject_ai::choice().as_str(), "qualityDownloaded": true })),
    )
}

#[cfg(target_arch = "wasm32")]
fn download(_: &mut Session, _: &Value) -> Result<Value> {
    Err(EngineError::Other("the learned subject models need the desktop app".into()))
}

pub fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec {
            id: "select.subjectModel",
            label: "Subject Model",
            menu: &[],
            shortcut: None,
            params: r#"{"model":"auto|fast|quality|classic"?} → {model,qualityDownloaded} (which model Select Subject and Object Selection use: auto = the quality model once downloaded, else the bundled fast one; classic = colour-based only)"#,
            enabled: |_| Ok(()),
            run: choose,
            journal: false,
        },
        CommandSpec {
            id: "select.subjectModel.download",
            label: "Download HQ Subject Model…",
            menu: &[],
            shortcut: None,
            params: r#"{} → {path,model,qualityDownloaded} (downloads the 179 MB IS-Net model once; Select Subject then uses it)"#,
            enabled: |_| Ok(()),
            run: download,
            journal: false,
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bad_params_are_errors() {
        let mut s = Session::new();
        assert!(s.execute("select.subjectModel", json!({"model": 3})).is_err());
        assert!(s.execute("select.subjectModel", json!({"model": "best"})).is_err());
        assert!(s.execute("select.subjectModel", json!({})).is_ok());
    }
}
