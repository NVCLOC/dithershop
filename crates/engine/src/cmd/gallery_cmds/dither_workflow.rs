//! Portable Dither Studio presets and palette operations.

use photocraft_algo::{
    GalleryFilter, GalleryParamKind,
    quantize::{Forced, PaletteKind, build_palette},
};
use photocraft_geom::Rect;
use photocraft_raster::Surface;
use serde_json::{Map, Value, json};

use crate::commands::CommandSpec;
use crate::{EngineError, Result, Session};

pub fn sample_palette(surface: &Surface, bounds: Rect, count: usize) -> Result<Value> {
    if bounds.is_empty() {
        return Err(EngineError::Other("There are no pixels to sample".into()));
    }
    let width = bounds.width() as usize;
    if width > 100_000 {
        return Err(EngineError::Other("The layer is too wide to sample".into()));
    }
    let height = bounds.height() as usize;
    let (cols, rows) = (width.min(256), height.min(256));
    let mut samples = Vec::with_capacity(cols * rows);
    let mut row = vec![[0.0; 4]; width];
    for j in 0..rows {
        let y = bounds.y0 + ((2 * j + 1) * height / (2 * rows)) as i32;
        surface.read_rgba_into(Rect::new(bounds.x0, y, bounds.x1, y + 1), &mut row);
        samples.extend((0..cols).filter_map(|i| row.get((2 * i + 1) * width / (2 * cols)).copied()).filter(|rgba| rgba[3] > 0.0));
    }
    if samples.is_empty() {
        return Err(EngineError::Other("There are no visible pixels to sample".into()));
    }
    let palette = build_palette(&samples, PaletteKind::Adaptive, count.clamp(2, 16), Forced::None).map_err(EngineError::Other)?;
    Ok(json!(palette.into_iter().map(hex).collect::<Vec<_>>()))
}

fn hex([r, g, b]: [u8; 3]) -> String {
    format!("#{r:02x}{g:02x}{b:02x}")
}

fn extract(s: &mut Session, p: &Value) -> Result<Value> {
    let layer = crate::commands::layer_param(s, p)?;
    let doc = &s.active().ok_or(EngineError::NoDocument)?.doc;
    let surface = crate::channel_cmds::read_target_surface(doc, Some(layer), &json!({"target":"pixels"}))?;
    sample_palette(surface, doc.bounds(), p["count"].as_u64().unwrap_or(6).clamp(2, 16) as usize)
}

fn shuffle(_: &mut Session, p: &Value) -> Result<Value> {
    let filter = p["filter"].as_str().and_then(GalleryFilter::from_key).ok_or_else(|| EngineError::Other("Unknown dither effect".into()))?;
    let params = p["params"].as_object().cloned().unwrap_or_default();
    super::check_choices(filter, &Value::Object(params.clone())).map_err(EngineError::Other)?;
    let mut params = params;
    let seed = p["seed"].as_u64().unwrap_or(1);
    let locked = |key: &str| p["locks"].as_array().is_some_and(|keys| keys.iter().any(|value| value.as_str() == Some(key)));
    let mut state = seed;
    let mut next = || {
        state = state.wrapping_add(0x9e3779b97f4a7c15);
        let z = (state ^ (state >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        let z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
        z ^ (z >> 31)
    };
    for param in filter.params() {
        if locked(param.key) {
            continue;
        }
        if let GalleryParamKind::Range { min, max, .. } = param.kind {
            let span = (max - min).round().max(0.0) as u64 + 1;
            params.insert(param.key.into(), json!(min + (next() % span) as f32));
        }
    }
    if matches!(filter, GalleryFilter::PaletteDither | GalleryFilter::CharacterScreen) {
        let mut colors = params.get("palette").and_then(Value::as_array).cloned().unwrap_or_else(|| vec![json!("#11141d"), json!("#f4efda")]);
        for (i, color) in colors.iter_mut().enumerate() {
            if !locked(&format!("swatch:{i}")) {
                let n = next().to_le_bytes();
                *color = json!(hex([n[0], n[1], n[2]]));
            }
        }
        params.insert("palette".into(), json!(colors));
    }
    Ok(Value::Object(params))
}

fn preset(_: &mut Session, p: &Value) -> Result<Value> {
    let doc = p["preset"].as_object().ok_or_else(|| EngineError::Other("Expected a Dithershop preset object".into()))?;
    let name = doc
        .get("name")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|v| !v.is_empty() && v.len() <= 120)
        .ok_or_else(|| EngineError::Other("Preset name must be 1 to 120 bytes".into()))?;
    if doc.get("version").and_then(Value::as_u64) != Some(1) {
        return Err(EngineError::Other("Unsupported Dithershop preset version".into()));
    }
    match doc.get("kind").and_then(Value::as_str) {
        Some("palette") => {
            let palette = doc.get("palette").filter(|p| p.is_array()).ok_or_else(|| EngineError::Other("Missing palette colors".into()))?;
            super::check_choices(GalleryFilter::PaletteDither, &json!({"palette":palette})).map_err(EngineError::Other)?;
            Ok(json!({"version":1,"kind":"palette","name":name,"palette":palette}))
        }
        Some("stack") => {
            let mut stack: Map<String, Value> =
                doc.get("stack").and_then(Value::as_object).cloned().ok_or_else(|| EngineError::Other("Missing effect stack".into()))?;
            let effects = stack
                .get("effects")
                .and_then(Value::as_array)
                .filter(|a| (1..=32).contains(&a.len()))
                .ok_or_else(|| EngineError::Other("A stack needs 1 to 32 effects".into()))?;
            for effect in effects {
                let key = effect["filter"].as_str().ok_or_else(|| EngineError::Other("Missing effect ID".into()))?;
                let filter = GalleryFilter::from_key(key).ok_or_else(|| EngineError::Other(format!("Unknown effect {key}")))?;
                if !effect["params"].is_object() {
                    return Err(EngineError::Other(format!("Expected parameters for {key}")));
                }
                super::check_choices(filter, &effect["params"]).map_err(EngineError::Other)?;
            }
            stack.retain(|key, _| matches!(key.as_str(), "effects" | "foreground" | "background"));
            stack.insert("ditherStudio".into(), json!(true));
            Ok(json!({"version":1,"kind":"stack","name":name,"stack":stack}))
        }
        _ => Err(EngineError::Other("Unknown Dithershop preset kind".into())),
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn batch(s: &mut Session, p: &Value) -> Result<Value> {
    use std::io::Write;
    use std::path::PathBuf;

    let preset = preset(s, p)?;
    let stack = preset.get("stack").cloned().ok_or_else(|| EngineError::Other("Choose an effect stack preset".into()))?;
    let paths =
        p["files"].as_array().filter(|files| (1..=1000).contains(&files.len())).ok_or_else(|| EngineError::Other("Choose between 1 and 1000 images".into()))?;
    let paths: Vec<_> = paths
        .iter()
        .map(|value| value.as_str().filter(|v| !v.is_empty()).map(str::to_owned).ok_or_else(|| EngineError::Other("Every input needs a file path".into())))
        .collect::<Result<_>>()?;
    let output = p["output"]
        .as_str()
        .filter(|path| !path.is_empty())
        .map(PathBuf::from)
        .filter(|path| path.is_dir())
        .ok_or_else(|| EngineError::Other("Choose an existing output folder".into()))?;
    let format = match p["format"].as_str() {
        None | Some("png") => "png",
        Some("jpeg" | "jpg") => "jpg",
        _ => return Err(EngineError::Other("Batch output supports PNG and JPEG".into())),
    };
    crate::jobs::run(
        s,
        "Dither Batch",
        false,
        move |ctx| {
            let mut written = Vec::new();
            let mut skipped = Vec::new();
            let mut errors = Vec::new();
            for (i, source) in paths.iter().enumerate() {
                if ctx.cancelled() {
                    break;
                }
                let stem = crate::file_cmds::stem(source);
                let dest = output.join(format!("{stem}-dither.{format}"));
                let start = i as f32 / paths.len() as f32;
                let end = (i + 1) as f32 / paths.len() as f32;
                ctx.progress(start, source);
                if dest.exists() {
                    skipped.push(dest);
                    continue;
                }
                let process = || -> Result<bool> {
                    let mut scratch = Session::new();
                    let decoded = start + (end - start) * 0.25;
                    let rendered = start + (end - start) * 0.85;
                    scratch.set_inline_job_ctx(Some(ctx.subprogress(start, decoded)));
                    scratch.execute("file.openAs", json!({"path":source}))?;
                    scratch.edit("Prepare Dither Batch image", |doc, active| {
                        let native = doc.pixel_format();
                        let format = photocraft_color::PixelFormat::new(native.mode, native.sample, true);
                        let rendered = crate::file_cmds::flattened_checked(doc, format, "file.dither.batch")?;
                        let mut layer = photocraft_doc::Layer::raster("Dither Batch", format);
                        *crate::pixels_mut(&mut layer)? = rendered;
                        *active = Some(layer.id);
                        doc.layers = vec![layer];
                        Ok(())
                    })?;
                    scratch.set_inline_job_ctx(Some(ctx.subprogress(decoded, rendered)));
                    scratch.execute("filter.ditherStudio", stack.clone())?;
                    ctx.check()?;
                    let doc = &scratch.active().ok_or(EngineError::NoDocument)?.doc;
                    let (bytes, _) = crate::file_cmds::encode(doc, format, crate::file_cmds::SaveOpts::default())?;
                    let io = |error: std::io::Error| EngineError::Other(error.to_string());
                    let mut temp = tempfile::NamedTempFile::new_in(&output).map_err(io)?;
                    temp.write_all(&bytes).map_err(io)?;
                    temp.as_file().sync_all().map_err(io)?;
                    ctx.check()?;
                    match temp.persist_noclobber(&dest) {
                        Ok(_) => Ok(true),
                        Err(error) if error.error.kind() == std::io::ErrorKind::AlreadyExists => Ok(false),
                        Err(error) => Err(io(error.error)),
                    }
                };
                match process() {
                    Ok(true) => written.push(dest),
                    Ok(false) => skipped.push(dest),
                    Err(EngineError::Cancelled) => break,
                    Err(error) => errors.push(json!({"file":source,"error":error.to_string()})),
                }
            }
            Ok(json!({"files":written,"skipped":skipped,"errors":errors,"cancelled":ctx.cancelled()}))
        },
        |_, result| Ok(result),
    )
}

#[cfg(target_arch = "wasm32")]
fn batch(_: &mut Session, _: &Value) -> Result<Value> {
    Err(EngineError::Other("Dither Batch requires the desktop app".into()))
}

pub(super) fn specs() -> [CommandSpec; 4] {
    [
        CommandSpec {
            id: "dither.palette.extract",
            label: "Extract Dither Palette",
            menu: &[],
            shortcut: None,
            params: r#"{"layer":int,"count":2..16=6}"#,
            enabled: crate::filters::has_filterable_layer,
            run: extract,
            journal: false,
        },
        CommandSpec {
            id: "dither.shuffle",
            label: "Shuffle Dither Settings",
            menu: &[],
            shortcut: None,
            params: r#"{"filter":str,"params":json,"seed":int,"locks":json}"#,
            enabled: |_| Ok(()),
            run: shuffle,
            journal: false,
        },
        CommandSpec {
            id: "dither.preset.validate",
            label: "Validate Dither Preset",
            menu: &[],
            shortcut: None,
            params: r#"{"preset":json}"#,
            enabled: |_| Ok(()),
            run: preset,
            journal: false,
        },
        CommandSpec {
            id: "file.dither.batch",
            label: "Dither Batch",
            menu: &[],
            shortcut: None,
            params: r#"{"files":json,"output":str,"format":"png|jpeg","preset":json}"#,
            enabled: |_| Ok(()),
            run: batch,
            journal: false,
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shuffle_preserves_locks_and_repeats_with_seed() {
        let mut session = Session::new();
        let p = json!({"filter":"paletteDither","params":{"threshold":23,"palette":["#123456","#abcdef"]},"seed":4,"locks":["threshold","swatch:0"]});
        let result = shuffle(&mut session, &p).unwrap();
        assert_eq!(result["threshold"], 23);
        assert_eq!(result["palette"][0], "#123456");
        assert_ne!(result["palette"][1], "#abcdef");
        assert_eq!(result, shuffle(&mut session, &p).unwrap());
    }

    #[test]
    fn portable_files_reject_unknown_versions_and_palette_entries() {
        let mut session = Session::new();
        let mut p = json!({"preset":{"version":1,"kind":"palette","name":"Test","palette":["#012345","#abcdef"]}});
        assert_eq!(preset(&mut session, &p).unwrap()["palette"], p["preset"]["palette"]);
        p["preset"]["palette"][1] = json!("#nope");
        assert!(preset(&mut session, &p).is_err());
        p["preset"]["version"] = json!(2);
        assert!(preset(&mut session, &p).is_err());
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn batch_keeps_dimensions_and_skips_existing_output() {
        let temp = tempfile::tempdir().unwrap();
        let mut files = Vec::new();
        for (index, (w, h)) in [(17, 11), (9, 15)].into_iter().enumerate() {
            let input = temp.path().join(format!("input-{index}.png"));
            let mut fixture = Session::new();
            fixture.execute("file.new", json!({"width":w,"height":h})).unwrap();
            fixture.execute("file.saveACopy", json!({"path":input})).unwrap();
            files.push(input);
        }
        let params = json!({"files":files,"output":temp.path(),"preset":{"version":1,"kind":"stack","name":"Test","stack":{
            "effects":[{"filter":"paletteDither","params":{"algorithm":"jarvis"},"visible":true}]
        }}});
        let mut session = Session::new();
        let result = batch(&mut session, &params).unwrap();
        assert_eq!(result["errors"], json!([]));
        assert_eq!(result["files"].as_array().unwrap().len(), 2);
        for (file, (w, h)) in result["files"].as_array().unwrap().iter().zip([(17, 11), (9, 15)]) {
            let mut check = Session::new();
            check.execute("file.openAs", json!({"path":file})).unwrap();
            let bounds = check.active().unwrap().doc.bounds();
            assert_eq!((bounds.width(), bounds.height()), (w, h));
        }
        let retry = batch(&mut session, &params).unwrap();
        assert_eq!(retry["files"], json!([]));
        assert_eq!(retry["skipped"], result["files"]);
    }
}
