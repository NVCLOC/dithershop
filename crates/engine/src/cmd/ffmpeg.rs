//! Local MP4 import and export through a separately installed FFmpeg executable.
//!
//! Dithershop does not bundle or link FFmpeg. It runs the `ffmpeg` the user installed: the one
//! chosen with `video.ffmpeg.setPath`, else `DITHERSHOP_FFMPEG`, else the first on `PATH`.
//! Decoding writes a temporary PNG sequence that the ordinary footage loader reads, so colour
//! management and the footage memory limit apply unchanged. Encoding pipes RGBA frames into the
//! process and writes beside the destination; the file is renamed into place only when FFmpeg
//! succeeds, so a cancelled or failed export leaves no partial video.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::{Mutex, PoisonError};

use serde_json::{Value, json};

use crate::commands::CommandSpec;
use crate::{EngineError, Result, Session};

/// Container extensions handed to FFmpeg rather than the image codecs.
pub const VIDEO_EXTENSIONS: &[&str] = &["mp4", "m4v", "mov", "webm", "mkv", "avi"];

static CONFIGURED: Mutex<Option<PathBuf>> = Mutex::new(None);

pub fn is_video_path(path: &Path) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| VIDEO_EXTENSIONS.iter().any(|v| e.eq_ignore_ascii_case(v)))
}

fn err(msg: impl Into<String>) -> EngineError {
    EngineError::Other(msg.into())
}

/// Only an executable named `ffmpeg` is ever run, whatever path a caller supplies.
fn is_ffmpeg_name(path: &Path) -> bool {
    path.file_stem().and_then(|s| s.to_str()).is_some_and(|s| s.eq_ignore_ascii_case("ffmpeg"))
}

/// Adopts the location saved in Preferences › Plug-ins (an empty one means search `PATH`).
/// Commands that run FFmpeg call this first, so the saved choice applies after a restart.
pub fn adopt_prefs(s: &Session) {
    let saved = s.prefs().plug_ins.ffmpeg_path.trim();
    *CONFIGURED.lock().unwrap_or_else(PoisonError::into_inner) = (!saved.is_empty()).then(|| PathBuf::from(saved));
}

/// The FFmpeg to run, if one is configured or on `PATH`.
pub fn locate() -> Option<PathBuf> {
    let configured = CONFIGURED.lock().unwrap_or_else(PoisonError::into_inner).clone();
    let env = std::env::var_os("DITHERSHOP_FFMPEG").map(PathBuf::from);
    if let Some(p) = configured.into_iter().chain(env).find(|p| p.is_file() && is_ffmpeg_name(p)) {
        return Some(p);
    }
    let names: &[&str] = if cfg!(windows) { &["ffmpeg.exe"] } else { &["ffmpeg"] };
    std::env::split_paths(&std::env::var_os("PATH")?).flat_map(|dir| names.iter().map(move |n| dir.join(n))).find(|p| p.is_file())
}

fn command(ff: &Path) -> Command {
    let mut c = Command::new(ff);
    c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::piped());
    // FFmpeg is a console program: without this, every run from the GUI flashes a console window.
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_0000);
    c
}

fn require() -> Result<PathBuf> {
    locate().ok_or_else(|| err("FFmpeg was not found. Install FFmpeg, then add it to PATH or choose ffmpeg.exe in Dither Studio › Motion › FFmpeg"))
}

/// Runs FFmpeg to completion and returns its stderr text.
fn run_capture(mut c: Command) -> Result<(bool, String)> {
    let out = c.output().map_err(|e| err(format!("could not run FFmpeg: {e}")))?;
    // Keep only the tail: a broken file can make FFmpeg print a lot.
    let text = String::from_utf8_lossy(&out.stderr);
    let tail: String = text.chars().rev().take(64 * 1024).collect::<Vec<_>>().into_iter().rev().collect();
    Ok((out.status.success(), tail))
}

pub fn version(ff: &Path) -> Result<String> {
    let mut c = command(ff);
    c.arg("-hide_banner").arg("-version").stdout(Stdio::piped());
    let out = c.output().map_err(|e| err(format!("could not run FFmpeg: {e}")))?;
    let text = String::from_utf8_lossy(&out.stdout);
    Ok(text.lines().next().unwrap_or("ffmpeg").chars().take(200).collect())
}

/// What `ffmpeg -i` reports about a file's first video stream.
#[derive(Clone, Debug, PartialEq)]
pub struct Probe {
    pub width: u32,
    pub height: u32,
    pub fps: f32,
    pub seconds: f64,
    pub audio: bool,
}

impl Probe {
    /// Upper estimate of the frames FFmpeg will decode.
    pub fn frames(&self) -> u64 {
        (self.seconds * f64::from(self.fps)).ceil().max(1.0) as u64 + 1
    }
}

/// Parses `ffmpeg -i` stderr. Pure, so it is tested on fixed text.
pub fn parse_probe(text: &str) -> Option<Probe> {
    let mut seconds = 0.0;
    let mut video = None;
    let mut audio = false;
    for line in text.lines() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("Duration: ") {
            let stamp = rest.split(',').next().unwrap_or("");
            let parts: Vec<f64> = stamp.split(':').filter_map(|p| p.trim().parse().ok()).collect();
            if let [h, m, s] = parts[..] {
                seconds = h * 3600.0 + m * 60.0 + s;
            }
        }
        if !line.starts_with("Stream #") {
            continue;
        }
        if line.contains(": Audio:") {
            audio = true;
        } else if line.contains(": Video:") && video.is_none() {
            let size = line.split([',', ' ']).find_map(|t| {
                let (w, h) = t.split_once('x')?;
                Some((w.parse::<u32>().ok()?, h.parse::<u32>().ok()?))
            });
            let rate = |unit: &str| {
                let at = line.find(unit)?;
                line.get(..at)?.trim_end().rsplit([' ', ',']).next()?.parse::<f32>().ok()
            };
            let fps = rate(" fps").or_else(|| rate(" tbr")).filter(|f| f.is_finite() && *f > 0.0);
            if let (Some((w, h)), Some(fps)) = (size.filter(|(w, h)| *w > 0 && *h > 0), fps) {
                video = Some((w, h, fps));
            }
        }
    }
    let (width, height, fps) = video?;
    Some(Probe { width, height, fps, seconds: if seconds.is_finite() { seconds.max(0.0) } else { 0.0 }, audio })
}

pub fn probe(ff: &Path, input: &Path) -> Result<Probe> {
    let mut c = command(ff);
    c.arg("-hide_banner").arg("-i").arg(input);
    // `ffmpeg -i` with no output exits with an error by design; the stream report is what we read.
    let (_, text) = run_capture(c)?;
    parse_probe(&text).ok_or_else(|| err(format!("`{}` has no video stream FFmpeg can read", input.display())))
}

/// Decodes every frame of `input` into `dir` as `frame_000000.png`… after checking the raw
/// size against `max_bytes`.
pub fn decode_to_pngs(ff: &Path, input: &Path, dir: &Path, max_bytes: u64) -> Result<Probe> {
    let info = probe(ff, input)?;
    let raw = u64::from(info.width).saturating_mul(u64::from(info.height)).saturating_mul(4).saturating_mul(info.frames());
    if raw > max_bytes {
        return Err(err(format!(
            "`{}` is about {} MiB of frames ({}×{}, {:.1} s at {} fps); footage is limited to {} MiB",
            input.display(),
            raw >> 20,
            info.width,
            info.height,
            info.seconds,
            info.fps,
            max_bytes >> 20
        )));
    }
    let mut c = command(ff);
    c.args(["-hide_banner", "-v", "error", "-nostdin", "-i"]).arg(input).args(["-map", "0:v:0", "-start_number", "0"]).arg(dir.join("frame_%06d.png"));
    let (ok, text) = run_capture(c)?;
    if !ok {
        return Err(err(format!("FFmpeg could not decode `{}`: {}", input.display(), text.trim())));
    }
    Ok(info)
}

/// The best MP4 video encoder this FFmpeg has.
fn video_encoder(ff: &Path) -> &'static str {
    let mut c = command(ff);
    c.args(["-hide_banner", "-encoders"]).stdout(Stdio::piped());
    let list = c.output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
    ["libx264", "libopenh264", "h264_mf"].into_iter().find(|e| list.contains(&format!(" {e} "))).unwrap_or("mpeg4")
}

/// An MP4 being written by FFmpeg from piped RGBA frames.
pub struct Encoder {
    child: Option<Child>,
    stdin: Option<ChildStdin>,
    stderr: Option<std::thread::JoinHandle<String>>,
    temp: PathBuf,
    dest: PathBuf,
    frame_bytes: usize,
}

impl Encoder {
    /// Starts FFmpeg writing `dest` (through a temporary file beside it). `audio` names a file
    /// whose first audio track is copied in from its start, so frame 0 lines up with time 0.
    pub fn start(ff: &Path, dest: &Path, width: u32, height: u32, fps: f32, audio: Option<&Path>) -> Result<Encoder> {
        if width == 0 || height == 0 || !fps.is_finite() || fps <= 0.0 {
            return Err(err("MP4 export needs a non-empty canvas and a positive frame rate"));
        }
        let frame_bytes = (width as usize).checked_mul(height as usize).and_then(|n| n.checked_mul(4)).ok_or_else(|| err("the canvas is too large for MP4"))?;
        let name = dest.file_name().and_then(|n| n.to_str()).unwrap_or("video.mp4");
        let temp = dest.with_file_name(format!(".{name}.partial.mp4"));
        let encoder = video_encoder(ff);
        let mut c = command(ff);
        c.args(["-hide_banner", "-y", "-v", "error", "-f", "rawvideo", "-pix_fmt", "rgba", "-s"]);
        c.arg(format!("{width}x{height}")).arg("-framerate").arg(format!("{fps}")).args(["-i", "-"]);
        if let Some(a) = audio {
            c.arg("-i").arg(a).args(["-map", "0:v:0", "-map", "1:a:0?", "-c:a", "aac", "-b:a", "192k", "-shortest"]);
        }
        // H.264 in 4:2:0 needs even sides: pad by one pixel rather than resample the dither.
        c.args(["-vf", "pad=ceil(iw/2)*2:ceil(ih/2)*2", "-c:v", encoder, "-pix_fmt", "yuv420p"]);
        if encoder == "libx264" {
            c.args(["-crf", "16", "-preset", "medium"]);
        } else {
            c.args(["-b:v", "12M"]);
        }
        c.args(["-movflags", "+faststart", "-f", "mp4"]).arg(&temp);
        c.stdin(Stdio::piped());
        let mut child = c.spawn().map_err(|e| err(format!("could not run FFmpeg: {e}")))?;
        let stdin = child.stdin.take();
        let stderr = child.stderr.take().and_then(|mut pipe| {
            std::thread::Builder::new()
                .name("ffmpeg-stderr".into())
                .spawn(move || {
                    let mut text = String::new();
                    let _ = pipe.read_to_string(&mut text);
                    text
                })
                .ok()
        });
        Ok(Encoder { child: Some(child), stdin, stderr, temp, dest: dest.to_path_buf(), frame_bytes })
    }

    pub fn write_frame(&mut self, rgba: &[u8]) -> Result<()> {
        if rgba.len() != self.frame_bytes {
            return Err(err("MP4 frame size changed during export"));
        }
        let stdin = self.stdin.as_mut().ok_or_else(|| err("FFmpeg has already finished"))?;
        if stdin.write_all(rgba).is_err() {
            let why = self.stop();
            return Err(err(format!("FFmpeg stopped while encoding: {why}")));
        }
        Ok(())
    }

    /// Waits for FFmpeg and moves the finished file into place.
    pub fn finish(mut self) -> Result<PathBuf> {
        drop(self.stdin.take());
        let status = self.child.take().map(|mut c| c.wait());
        let text = self.stderr.take().and_then(|t| t.join().ok()).unwrap_or_default();
        match status {
            Some(Ok(s)) if s.success() => {}
            _ => {
                let _ = std::fs::remove_file(&self.temp);
                return Err(err(format!("FFmpeg could not write the MP4: {}", text.trim())));
            }
        }
        let _ = std::fs::remove_file(&self.dest);
        std::fs::rename(&self.temp, &self.dest).map_err(|e| err(format!("could not move the MP4 into place: {e}")))?;
        Ok(self.dest.clone())
    }

    /// Stops FFmpeg and deletes the partial file; returns what FFmpeg printed.
    fn stop(&mut self) -> String {
        drop(self.stdin.take());
        if let Some(mut c) = self.child.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
        let text = self.stderr.take().and_then(|t| t.join().ok()).unwrap_or_default();
        let _ = std::fs::remove_file(&self.temp);
        text.trim().to_string()
    }
}

impl Drop for Encoder {
    /// A cancelled or failed export never leaves a partial MP4 behind.
    fn drop(&mut self) {
        if self.child.is_some() {
            self.stop();
        }
    }
}

fn status(s: &mut Session, _: &Value) -> Result<Value> {
    adopt_prefs(s);
    Ok(match locate() {
        Some(path) => json!({"found": true, "path": path, "version": version(&path).unwrap_or_default()}),
        None => json!({"found": false}),
    })
}

fn set_path(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "video.ffmpeg.setPath";
    // Choosing which program Dithershop runs is the person's decision. A restricted (automation)
    // session must not point it at another executable.
    if s.authorize.is_some() {
        return Err(EngineError::BadParams { cmd: cmd.into(), msg: "the FFmpeg location can only be changed in the app".into() });
    }
    let path = match p.get("path") {
        None | Some(Value::Null) => None,
        Some(Value::String(path)) => Some(PathBuf::from(path)),
        Some(_) => return Err(EngineError::BadParams { cmd: cmd.into(), msg: "`path` must be a string or null".into() }),
    };
    if let Some(path) = &path
        && !(path.is_file() && is_ffmpeg_name(path))
    {
        return Err(EngineError::BadParams { cmd: cmd.into(), msg: format!("`{}` is not an ffmpeg executable", path.display()) });
    }
    let saved = path.as_ref().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
    s.edit_prefs(|prefs| prefs.plug_ins.ffmpeg_path = saved);
    status(s, p)
}

/// File › Open Video: a new document the size of the clip with the clip as a video layer.
fn open_video(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "file.video.open";
    let path = p.get("path").and_then(Value::as_str).ok_or_else(|| EngineError::BadParams { cmd: cmd.into(), msg: "need `path`".into() })?;
    adopt_prefs(s);
    let info = probe(&require()?, Path::new(path))?;
    let name = Path::new(path).file_stem().and_then(|n| n.to_str()).unwrap_or("Video");
    s.execute("file.new", json!({"width": info.width, "height": info.height, "background": "transparent", "name": name}))?;
    let r = s.execute("layer.videoLayers.newVideoLayerFromFile", json!({"path": path, "fps": info.fps}))?;
    Ok(json!({"width": info.width, "height": info.height, "fps": info.fps, "audio": info.audio, "layer": r}))
}

/// Video footage for the video-layer loader: decoded through FFmpeg into a temporary sequence.
pub(crate) fn load_video(
    path: &Path,
    max_bytes: u64,
    load_dir: impl FnOnce(&str) -> Result<Vec<photocraft_raster::Surface>>,
) -> Result<(Vec<photocraft_raster::Surface>, f32)> {
    let ff = require()?;
    let dir = tempfile::Builder::new().prefix("dithershop-video-").tempdir().map_err(|e| err(format!("temporary folder: {e}")))?;
    let info = decode_to_pngs(&ff, path, dir.path(), max_bytes)?;
    let frames = load_dir(&dir.path().to_string_lossy())?;
    Ok((frames, info.fps))
}

pub fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec {
            id: "video.ffmpeg.status",
            label: "FFmpeg Status",
            menu: &[],
            shortcut: None,
            params: "{}",
            enabled: |_| Ok(()),
            run: status,
            journal: false,
        },
        CommandSpec {
            id: "video.ffmpeg.setPath",
            label: "Locate FFmpeg",
            menu: &[],
            shortcut: None,
            params: r#"{"path":str}"#,
            enabled: |_| Ok(()),
            run: set_path,
            journal: false,
        },
        CommandSpec {
            id: "file.video.open",
            label: "Open Video",
            menu: &[],
            shortcut: None,
            params: r#"{"path":str}"#,
            enabled: |_| Ok(()),
            run: open_video,
            journal: false,
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    const REPORT: &str = "Input #0, mov,mp4,m4a,3gp,3g2,mj2, from 'clip.mp4':\n  Duration: 00:00:02.50, start: 0.000000, bitrate: 512 kb/s\n  Stream #0:0[0x1](und): Video: h264 (High) (avc1 / 0x31637661), yuv420p(progressive), 320x240 [SAR 1:1 DAR 4:3], 400 kb/s, 23.98 fps, 23.98 tbr, 12k tbn (default)\n  Stream #0:1[0x2](und): Audio: aac (LC) (mp4a / 0x6134706D), 44100 Hz, mono, fltp, 69 kb/s (default)\nAt least one output file must be specified\n";

    #[test]
    fn probe_reads_size_rate_duration_and_audio() {
        let p = parse_probe(REPORT).unwrap();
        assert_eq!((p.width, p.height, p.audio), (320, 240, true));
        assert!((p.fps - 23.98).abs() < 1e-3 && (p.seconds - 2.5).abs() < 1e-9);
        assert_eq!(p.frames(), 61);
    }

    #[test]
    fn probe_rejects_reports_without_video_and_hostile_text() {
        assert!(parse_probe("Stream #0:0: Audio: mp3, 44100 Hz").is_none());
        for junk in
            ["", "Duration: x:y:z", "Stream #0:0: Video: 0x0, 0 fps", "Stream #0:0: Video: 99999999999x1, nan fps", "Duration: 99999999999999999999:00:00"]
        {
            let _ = parse_probe(junk);
        }
        assert!(parse_probe("Stream #0:0: Video: 0x0, 30 fps").is_none());
    }

    #[test]
    fn only_executables_named_ffmpeg_are_accepted() {
        assert!(is_ffmpeg_name(Path::new("C:/tools/ffmpeg.exe")) && is_ffmpeg_name(Path::new("/usr/bin/ffmpeg")));
        assert!(!is_ffmpeg_name(Path::new("C:/Windows/System32/cmd.exe")));
        let mut s = Session::new();
        assert!(s.execute("video.ffmpeg.setPath", json!({"path": "C:/Windows/System32/cmd.exe"})).is_err());
        assert!(s.execute("video.ffmpeg.setPath", json!({"path": 5})).is_err());
        assert!(is_video_path(Path::new("a.MP4")) && !is_video_path(Path::new("a.png")));
    }

    #[test]
    fn a_dropped_encoder_leaves_no_partial_or_final_file() {
        let Some(ff) = locate() else {
            eprintln!("skipped: FFmpeg not found");
            return;
        };
        let temp = tempfile::tempdir().unwrap();
        let dest = temp.path().join("cancelled.mp4");
        let mut enc = Encoder::start(&ff, &dest, 8, 6, 12.0, None).unwrap();
        enc.write_frame(&[128; 8 * 6 * 4]).unwrap();
        assert!(enc.write_frame(&[0; 3]).is_err(), "a wrong-sized frame is refused");
        drop(enc);
        let left: Vec<_> = std::fs::read_dir(temp.path()).unwrap().collect();
        assert!(left.is_empty(), "{left:?}");
    }
}
