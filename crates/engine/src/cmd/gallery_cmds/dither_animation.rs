//! Dither Studio animation output: render a stack over time from a still layer (a loop) or a
//! video layer (a clip), to an animated GIF, a PNG sequence or an MP4, or bake it onto the
//! document timeline as a video layer. Every frame goes through the same stack renderer as Apply.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use photocraft_doc::{Document, Layer, LayerContent, LayerId, Timeline, VideoData, VideoSource};
use photocraft_geom::Rect;
use photocraft_raster::Surface;
use serde_json::{Value, json};

use super::dither_motion::{Motion, at_frame};
use crate::commands::CommandSpec;
use crate::jobs::JobCtx;
use crate::{EngineError, Result, Session};

/// Most frames one render may produce.
const MAX_RENDER_FRAMES: usize = 10_000;

fn bad(cmd: &str, msg: impl Into<String>) -> EngineError {
    EngineError::BadParams { cmd: cmd.into(), msg: msg.into() }
}

/// What a render reads: the source frames, their timing and the document they belong to.
struct Source {
    doc: Arc<Document>,
    frames: Vec<Surface>,
    fps: f32,
    count: usize,
    audio: Option<PathBuf>,
    video: bool,
    layer: LayerId,
}

impl Source {
    fn frame(&self, f: usize) -> Option<&Surface> {
        self.frames.get(f.min(self.frames.len().saturating_sub(1)))
    }
}

fn source(s: &Session, cmd: &str, p: &Value) -> Result<Source> {
    let stack = p.get("stack").filter(|v| v.is_object()).ok_or_else(|| bad(cmd, "need a `stack` object"))?;
    super::effects_from_json(stack).map_err(|m| bad(cmd, m))?;
    let st = s.active().ok_or(EngineError::NoDocument)?;
    let id = match p.get("layer").and_then(Value::as_u64) {
        Some(id) => LayerId(id),
        None => st.active_layer.ok_or_else(|| bad(cmd, "select a layer"))?,
    };
    let layer = st.doc.layer(id).ok_or(EngineError::NoLayer(id))?;
    let motion = Motion::from_stack(stack);
    let (frames, fps, audio) = match &layer.video {
        Some(v) if !v.frames.is_empty() => {
            let audio = match &v.source {
                VideoSource::File { path } if cfg!(not(target_arch = "wasm32")) && is_video(Path::new(path)) => Some(PathBuf::from(path)),
                _ => None,
            };
            (v.frames.clone(), v.fps, audio)
        }
        _ => {
            let still = match &layer.content {
                LayerContent::Smart(sm) => sm.cache.clone(),
                _ => layer.surface().cloned(),
            };
            (vec![still.ok_or_else(|| bad(cmd, "the layer has no pixels to dither"))?], motion.fps, None)
        }
    };
    let video = layer.video.is_some();
    let default_count = if video { frames.len() } else { motion.duration };
    let count = match p.get("frames").filter(|v| !v.is_null()) {
        None => default_count,
        Some(v) => v
            .as_u64()
            .and_then(|n| usize::try_from(n).ok())
            .filter(|n| (1..=MAX_RENDER_FRAMES).contains(n))
            .ok_or_else(|| bad(cmd, format!("`frames` must be a whole number from 1 to {MAX_RENDER_FRAMES}")))?,
    };
    if count > MAX_RENDER_FRAMES {
        return Err(bad(cmd, format!("the animation is {count} frames; renders are limited to {MAX_RENDER_FRAMES}")));
    }
    let fps = match crate::timeline_cmds::fps_param(cmd, p)? {
        Some(f) => f,
        None => fps,
    };
    let fps = if fps.is_finite() && fps > 0.0 { fps } else { 12.0 };
    Ok(Source { doc: st.doc.clone(), frames, fps, count, audio, video, layer: id })
}

fn is_video(path: &Path) -> bool {
    #[cfg(not(target_arch = "wasm32"))]
    {
        crate::ffmpeg::is_video_path(path)
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = path;
        false
    }
}

/// One frame of the stack on `src`, with the stack's keys and pattern at `frame`.
fn render_frame(src: &Surface, stack: &Value, frame: usize, canvas: Rect, ctx: &JobCtx) -> Result<Surface> {
    let params = at_frame(stack, frame);
    crate::filters::apply_filter_to_surface_in("filter.filterGallery", &params, src, canvas, None, canvas, ctx)?
        .ok_or_else(|| EngineError::Other(format!("frame {frame} could not be rendered")))
}

/// A single-layer document showing `px`, so encoders see the document's colour settings.
fn frame_doc(base: &Document, px: Surface) -> Document {
    let mut doc = base.clone();
    let mut layer = Layer::raster("Frame", px.format());
    layer.content = LayerContent::Raster(px);
    doc.layers = vec![layer];
    doc.timeline = None;
    doc.selection = None;
    doc
}

/// Straight RGBA, 8 bits per channel, for the GIF and MP4 encoders.
fn rgba8(doc: &Document) -> (Vec<[f32; 4]>, Vec<u8>) {
    let bounds = doc.bounds();
    let flat = crate::file_cmds::flattened(doc, doc.pixel_format());
    let mut px = vec![[0.0f32; 4]; bounds.width() as usize * bounds.height() as usize];
    flat.read_rgba_into(bounds, &mut px);
    let bytes = px.iter().flat_map(|p| p.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8)).collect();
    (px, bytes)
}

#[cfg(not(target_arch = "wasm32"))]
fn render_animation(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "file.dither.renderAnimation";
    let src = source(s, cmd, p)?;
    let stack = p.get("stack").cloned().unwrap_or_default();
    let format = p.get("format").and_then(Value::as_str).unwrap_or("gif").to_ascii_lowercase();
    let output = p.get("output").and_then(Value::as_str).filter(|o| !o.is_empty()).map(PathBuf::from).ok_or_else(|| bad(cmd, "need `output`"))?;
    let with_audio = p.get("audio").and_then(Value::as_bool).unwrap_or(true);
    let canvas = src.doc.bounds();
    let (w, h) = (u64::from(canvas.width()), u64::from(canvas.height()));
    match format.as_str() {
        "gif" => crate::video_cmds::check_gif_budget(w, h, src.count as u64).map_err(EngineError::Other)?,
        "png" => {
            if !output.is_dir() {
                return Err(bad(cmd, "a PNG sequence needs an existing output folder"));
            }
        }
        "mp4" => {
            crate::ffmpeg::adopt_prefs(s);
            crate::ffmpeg::locate()
                .ok_or_else(|| EngineError::Other("MP4 export needs FFmpeg: install it, or choose ffmpeg.exe in Dither Studio › Motion".into()))?;
        }
        _ => return Err(bad(cmd, "`format` must be gif, png or mp4")),
    }
    if w.saturating_mul(h) > 40_000_000 {
        return Err(bad(cmd, "Dither animation supports canvases up to 40 megapixels"));
    }
    let audio = if with_audio && format == "mp4" { src.audio.clone() } else { None };
    crate::jobs::run(
        s,
        "Dither Animation",
        false,
        move |ctx| {
            let stem = output.file_stem().and_then(|s| s.to_str()).unwrap_or("dither").to_string();
            let mut gif = Vec::new();
            let mut mp4 = match format.as_str() {
                "mp4" => {
                    let ff = crate::ffmpeg::locate().ok_or_else(|| EngineError::Other("FFmpeg was not found".into()))?;
                    Some(crate::ffmpeg::Encoder::start(&ff, &output, canvas.width(), canvas.height(), src.fps, audio.as_deref())?)
                }
                _ => None,
            };
            let count_f = src.count as f32;
            let delay = (100.0 / src.fps).round().clamp(1.0, 65535.0) as u16;
            let mut files = Vec::new();
            for f in 0..src.count {
                ctx.check()?;
                ctx.progress(f as f32 / src.count as f32, &format!("Frame {} of {}", f + 1, src.count));
                let input = src.frame(f).ok_or_else(|| EngineError::Other("the source has no frames".into()))?;
                let doc = frame_doc(&src.doc, render_frame(input, &stack, f, canvas, &ctx.subprogress(f as f32 / count_f, (f + 1) as f32 / count_f))?);
                match format.as_str() {
                    "gif" => gif.push(crate::video_cmds::gif_frame(rgba8(&doc).0, canvas.width() as usize, delay)?),
                    "mp4" => {
                        if let Some(enc) = &mut mp4 {
                            enc.write_frame(&rgba8(&doc).1)?;
                        }
                    }
                    _ => {
                        let bytes = photocraft_io::export(&doc, "png", &photocraft_io::ExportOptions::default())
                            .map_err(|e| EngineError::Other(format!("frame {f}: {e}")))?
                            .bytes;
                        let path = output.join(format!("{stem}_{f:04}.png"));
                        crate::file_cmds::write_file(&path.to_string_lossy(), &bytes)?;
                        files.push(path);
                    }
                }
            }
            ctx.check()?;
            ctx.progress(1.0, "Finishing");
            let file = match format.as_str() {
                "gif" => {
                    let bytes = photocraft_codecs::web::encode_gif_animated(canvas.width(), canvas.height(), &gif, true)
                        .map_err(|e| EngineError::Other(e.to_string()))?;
                    crate::file_cmds::write_file(&output.to_string_lossy(), &bytes)?;
                    Some(output.clone())
                }
                "mp4" => match mp4 {
                    Some(enc) => Some(enc.finish()?),
                    None => None,
                },
                _ => None,
            };
            Ok(json!({"frames": src.count, "fps": src.fps, "format": format, "file": file, "files": files, "audio": audio.is_some()}))
        },
        |_, result| Ok(result),
    )
}

/// Layer › Dither › Bake Animation: the rendered frames become a video layer (the source layer is
/// kept, hidden) and the document timeline grows to hold them, so the ordinary timeline, Render
/// Video and `.pcraft` saving all work on the result.
fn bake_animation(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "layer.dither.bakeAnimation";
    let src = source(s, cmd, p)?;
    let stack = p.get("stack").cloned().unwrap_or_default();
    let canvas = src.doc.bounds();
    let tile = u64::from(photocraft_geom::TILE_SIZE.unsigned_abs()).pow(2);
    let estimate = u64::from(canvas.width())
        .saturating_mul(u64::from(canvas.height()))
        .saturating_add(tile)
        .saturating_mul(src.doc.pixel_format().bytes_per_pixel() as u64)
        .saturating_mul(src.count as u64);
    if estimate > 2 << 30 {
        return Err(bad(cmd, format!("{} frames of this canvas need more than 2 GiB; shorten the animation", src.count)));
    }
    let (count, fps, layer, video) = (src.count, src.fps, src.layer, src.video);
    let source_path = src.audio.clone();
    crate::jobs::run(
        s,
        "Bake Dither Animation",
        true,
        move |ctx| {
            let count_f = count as f32;
            let mut frames = Vec::with_capacity(count);
            for f in 0..count {
                ctx.check()?;
                ctx.progress(f as f32 / count as f32, &format!("Frame {} of {count}", f + 1));
                let input = src.frame(f).ok_or_else(|| EngineError::Other("the source has no frames".into()))?;
                frames.push(render_frame(input, &stack, f, canvas, &ctx.subprogress(f as f32 / count_f, (f + 1) as f32 / count_f))?);
            }
            Ok(frames)
        },
        move |s, frames: Vec<Surface>| {
            let id = s.edit("Bake Dither Animation", |doc, active| {
                crate::video_cmds::store(doc);
                let fmt = doc.pixel_format();
                let name = doc.next_layer_name("Dither Animation");
                let mut l = Layer::raster(name, fmt);
                let mut v = VideoData::new(frames, fps);
                if let Some(path) = &source_path {
                    v.source = VideoSource::File { path: path.to_string_lossy().into_owned() };
                }
                if let (Some(first), LayerContent::Raster(surf)) = (v.frames.first(), &mut l.content) {
                    *surf = first.clone();
                }
                l.video = Some(v);
                match &mut doc.timeline {
                    Some(t) => {
                        if t.duration < count {
                            t.duration = count;
                            t.work_end = t.work_end.max(count - 1);
                        }
                    }
                    None => doc.timeline = Some(Timeline::new(count, fps)),
                }
                if let Some(source) = doc.layer_mut(layer) {
                    source.visible = false;
                }
                let id = crate::layer_place::insert_new(doc, Some(layer), l, crate::layer_place::Place::AutoEditable);
                *active = Some(id);
                crate::video_cmds::sync(doc);
                Ok(id)
            })?;
            Ok(json!({"layer": id.0, "frames": count, "fps": fps, "replacedVideo": video}))
        },
    )
}

pub fn specs() -> Vec<CommandSpec> {
    vec![
        #[cfg(not(target_arch = "wasm32"))]
        CommandSpec {
            id: "file.dither.renderAnimation",
            label: "Render Dither Animation",
            menu: &[],
            shortcut: None,
            params: r#"{"stack":json,"layer":int,"format":"gif|png|mp4","output":str,"frames":1..10000=24,"fps":num,"audio":bool}"#,
            enabled: crate::filters::has_filterable_layer,
            run: render_animation,
            journal: false,
        },
        CommandSpec {
            id: "layer.dither.bakeAnimation",
            label: "Bake Dither Animation",
            menu: &[],
            shortcut: None,
            params: r#"{"stack":json,"layer":int,"frames":1..10000=24,"fps":num}"#,
            enabled: crate::filters::has_filterable_layer,
            run: bake_animation,
            journal: true,
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session() -> Session {
        let mut s = Session::new();
        s.execute("file.new", json!({"width": 24, "height": 16})).unwrap();
        s.execute("layer.new.layer", json!({})).unwrap();
        s.edit("ramp", |doc, active| {
            let surf = doc.layer_mut(active.unwrap()).unwrap().surface_mut().unwrap();
            let n = surf.channels();
            for y in 0..16 {
                for x in 0..24 {
                    let mut px = vec![x as f32 / 23.0; n];
                    px[n - 1] = 1.0;
                    surf.write_pixel(x, y, &px);
                }
            }
            Ok(())
        })
        .unwrap();
        s
    }

    fn stack(motion: Value) -> Value {
        json!({"ditherStudio": true, "motion": motion, "effects": [{"filter": "paletteDither", "params": {
            "algorithm": "bayer8",
            "keyframes": {"threshold": [{"frame": 0, "value": 20, "ease": "linear"}, {"frame": 5, "value": 80}]}
        }}]})
    }

    fn layer_pixels(s: &Session, id: LayerId) -> Vec<f32> {
        s.active().unwrap().doc.layer(id).unwrap().surface().unwrap().read_region(Rect::new(0, 0, 24, 16))
    }

    #[test]
    fn bake_makes_a_video_layer_whose_frames_follow_the_keys() {
        let mut s = session();
        let r = s.execute("layer.dither.bakeAnimation", json!({"stack": stack(json!({"duration": 6, "fps": 8}))})).unwrap();
        let id = LayerId(r["layer"].as_u64().unwrap());
        let doc = &s.active().unwrap().doc;
        let video = doc.layer(id).unwrap().video.as_ref().unwrap();
        assert_eq!((video.frames.len(), video.fps), (6, 8.0));
        assert_eq!(doc.timeline.as_ref().map(|t| (t.duration, t.fps)), Some((6, 8.0)));
        let read = |f: usize| video.frames[f].read_region(Rect::new(0, 0, 24, 16));
        assert_ne!(read(0), read(5), "the threshold keys change the frames");
        let first = layer_pixels(&s, id);
        s.execute("timeline.setFrame", json!({"frame": 5})).unwrap();
        assert_ne!(layer_pixels(&s, id), first, "the timeline shows the baked frames");
        s.execute("edit.undo", json!({})).unwrap();
        assert!(s.active().unwrap().doc.layer(id).is_none());
    }

    #[test]
    fn animated_smart_filters_follow_the_timeline() {
        let mut s = session();
        s.execute("layer.smartObjects.convertToSmartObject", json!({})).unwrap();
        let id = s.active().unwrap().active_layer.unwrap();
        s.execute("filter.ditherStudio", stack(json!({"duration": 6}))).unwrap();
        s.execute("timeline.create", json!({"duration": 6, "fps": 6})).unwrap();
        let cache = |s: &Session| match &s.active().unwrap().doc.layer(id).unwrap().content {
            LayerContent::Smart(sm) => sm.cache.as_ref().unwrap().read_region(Rect::new(0, 0, 24, 16)),
            _ => panic!("not smart"),
        };
        let at0 = cache(&s);
        s.execute("timeline.setFrame", json!({"frame": 5})).unwrap();
        let at5 = cache(&s);
        assert_ne!(at0, at5);
        s.execute("timeline.setFrame", json!({"frame": 0})).unwrap();
        assert_eq!(cache(&s), at0, "frames are deterministic");
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn renders_gif_and_png_sequence_and_refuses_bad_params() {
        let temp = tempfile::tempdir().unwrap();
        let mut s = session();
        let gif = temp.path().join("loop.gif");
        let r = s
            .execute("file.dither.renderAnimation", json!({"stack": stack(json!({"duration": 4, "pattern": "drift"})), "format": "gif", "output": gif}))
            .unwrap();
        assert_eq!(r["frames"], 4);
        let bytes = std::fs::read(&gif).unwrap();
        assert!(bytes.starts_with(b"GIF89a"));
        let r = s.execute("file.dither.renderAnimation", json!({"stack": stack(json!({})), "format": "png", "output": temp.path(), "frames": 3})).unwrap();
        assert_eq!(r["files"].as_array().unwrap().len(), 3);
        for bad in [
            json!({"format": "gif", "output": gif}),
            json!({"stack": stack(json!({})), "format": "avi", "output": gif}),
            json!({"stack": stack(json!({})), "format": "gif"}),
            json!({"stack": stack(json!({})), "format": "gif", "output": gif, "frames": 0}),
            json!({"stack": stack(json!({})), "format": "gif", "output": gif, "fps": -1}),
            json!({"stack": stack(json!({})), "format": "png", "output": gif}),
            json!({"stack": {"effects": "x"}, "format": "gif", "output": gif, "layer": 99999}),
        ] {
            assert!(s.execute("file.dither.renderAnimation", bad.clone()).is_err(), "{bad}");
        }
        assert!(s.execute("layer.dither.bakeAnimation", json!({"stack": stack(json!({})), "frames": 1_000_000})).is_err());
    }

    /// The first frame whose mean is near white: the clip's timing cue.
    #[cfg(not(target_arch = "wasm32"))]
    fn flash_frame(s: &Session) -> Option<usize> {
        let d = s.active()?;
        let v = d.doc.layers.iter().find_map(|l| l.video.as_ref())?;
        let b = d.doc.bounds();
        v.frames.iter().position(|f| {
            let px = f.read_region(b);
            px.iter().sum::<f32>() / px.len() as f32 > 0.9
        })
    }

    /// When the first beep in `path` starts, in seconds, from FFmpeg's silence detector.
    #[cfg(not(target_arch = "wasm32"))]
    fn beep_seconds(ff: &Path, path: &Path) -> f64 {
        let out = std::process::Command::new(ff)
            .args(["-hide_banner", "-nostdin", "-i"])
            .arg(path)
            .args(["-vn", "-af", "silencedetect=n=-30dB:d=0.2", "-f", "null", "-"])
            .output()
            .unwrap();
        let text = String::from_utf8_lossy(&out.stderr);
        let end = text.lines().find_map(|l| l.split("silence_end: ").nth(1)).expect("a beep after silence");
        end.split_whitespace().next().unwrap().parse().unwrap()
    }

    /// Acceptance: a clip with a known cue (white flash and beep at exactly 1 s) opens as a video
    /// layer and exports through the stack to MP4 with its audio still on the cue. Needs FFmpeg.
    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn mp4_round_trip_keeps_frames_rate_and_audio_sync() {
        let Some(ff) = crate::ffmpeg::locate() else {
            eprintln!("skipped: FFmpeg not found");
            return;
        };
        let temp = tempfile::tempdir().unwrap();
        let clip = temp.path().join("cue.mp4");
        let made = std::process::Command::new(&ff)
            .args(["-hide_banner", "-v", "error", "-y", "-f", "lavfi", "-i", "color=c=0x202020:s=64x48:r=24:d=2", "-f", "lavfi", "-i"])
            .arg(r"aevalsrc=if(gte(t\,1)*lt(t\,1.5)\,0.8*sin(2*PI*880*t)\,0):s=48000:d=2")
            .args(["-vf", "drawbox=c=white:t=fill:enable='between(n,24,29)'", "-c:v", "libx264", "-pix_fmt", "yuv420p", "-c:a", "aac", "-shortest"])
            .arg(&clip)
            .status()
            .unwrap();
        assert!(made.success());
        assert!((beep_seconds(&ff, &clip) - 1.0).abs() < 0.03);
        let mut s = Session::new();
        let opened = s.execute("file.video.open", json!({"path": clip})).unwrap();
        assert_eq!((opened["width"].as_u64(), opened["audio"].as_bool()), (Some(64), Some(true)));
        assert_eq!(flash_frame(&s), Some(24));
        let out = temp.path().join("dithered.mp4");
        let stack = json!({"ditherStudio": true, "effects": [{"filter": "paletteDither", "params": {"algorithm": "bayer4"}}]});
        let r = s.execute("file.dither.renderAnimation", json!({"stack": stack, "format": "mp4", "output": out})).unwrap();
        assert_eq!((r["frames"].as_u64(), r["audio"].as_bool()), (Some(48), Some(true)));
        assert!(!temp.path().join(".dithered.mp4.partial.mp4").exists());
        let info = crate::ffmpeg::probe(&ff, &out).unwrap();
        assert!(info.audio && (info.fps - 24.0).abs() < 0.01 && (info.seconds - 2.0).abs() < 0.1, "{info:?}");
        let mut check = Session::new();
        check.execute("file.video.open", json!({"path": out})).unwrap();
        let flash = flash_frame(&check).expect("the cue survives dithering") as f64 / 24.0;
        let beep = beep_seconds(&ff, &out);
        assert!((flash - beep).abs() <= 1.0 / 24.0 + 0.03, "video cue {flash}s vs audio cue {beep}s");
    }
}
