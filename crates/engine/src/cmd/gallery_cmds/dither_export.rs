//! Full-resolution Dither Studio production exports.

use std::fmt::Write;

use photocraft_color::{ColorMode, PixelFormat, SampleType};
use photocraft_geom::Rect;
use photocraft_raster::Surface;
use serde_json::{Value, json};

use crate::commands::CommandSpec;
use crate::{EngineError, Result, Session};

const MAX_PIXELS: u64 = 40_000_000;
const MAX_PATH_BYTES: usize = 64 * 1024 * 1024;

fn check_canvas(bounds: Rect) -> Result<()> {
    if bounds.is_empty() || bounds.size().area() > MAX_PIXELS {
        return Err(EngineError::Other("Dither export needs a nonempty image of at most 40 megapixels".into()));
    }
    Ok(())
}

pub fn svg_paths(surface: &Surface, bounds: Rect, threshold: f32) -> Result<String> {
    check_canvas(bounds)?;
    let threshold = if threshold.is_finite() { threshold.clamp(0.0, 1.0) } else { 0.5 };
    let mut out = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{}\" height=\"{}\" viewBox=\"0 0 {} {}\"><path fill=\"#000000\" d=\"",
        bounds.width(),
        bounds.height(),
        bounds.width(),
        bounds.height()
    );
    let mut row = vec![[0.0; 4]; bounds.width() as usize];
    for y in bounds.y0..bounds.y1 {
        surface.read_rgba_into(Rect::new(bounds.x0, y, bounds.x1, y + 1), &mut row);
        let ink = |[r, g, b, a]: [f32; 4]| {
            let light = r * 0.2126 + g * 0.7152 + b * 0.0722;
            a > 0.0 && light * a + (1.0 - a) <= threshold
        };
        let mut start = None;
        for (x, solid) in row.iter().copied().map(ink).chain(std::iter::once(false)).enumerate() {
            if solid {
                start.get_or_insert(x);
            } else if let Some(left) = start.take() {
                let width = x - left;
                write!(out, "M{left} {}h{width}v1h-{width}z", y - bounds.y0).map_err(|e| EngineError::Other(e.to_string()))?;
            }
        }
        if out.len() > MAX_PATH_BYTES {
            return Err(EngineError::Other("Vector output exceeds 64 MiB. Try a larger dither cell.".into()));
        }
    }
    out.push_str("\"/></svg>\n");
    Ok(out)
}

fn export_svg(s: &mut Session, p: &Value) -> Result<Value> {
    let path = p["path"].as_str().filter(|p| !p.is_empty()).ok_or_else(|| EngineError::Other("Choose an SVG output path".into()))?.to_owned();
    let doc = s.active().ok_or(EngineError::NoDocument)?.doc.clone();
    let threshold = p["threshold"].as_f64().unwrap_or(50.0) as f32 / 100.0;
    let bounds = doc.bounds();
    check_canvas(bounds)?;
    crate::jobs::run(
        s,
        "Export Dither SVG",
        false,
        move |ctx| {
            ctx.check()?;
            let fmt = PixelFormat::new(ColorMode::Rgb, SampleType::F32, true);
            let surface = crate::file_cmds::flattened_checked(&doc, fmt, "file.dither.exportSvg")?;
            let svg = svg_paths(&surface, bounds, threshold)?;
            ctx.check()?;
            crate::file_cmds::write_file(&path, svg.as_bytes())?;
            Ok(path)
        },
        |_, path| Ok(json!({"path":path})),
    )
}

pub(super) fn specs() -> [CommandSpec; 2] {
    [
        CommandSpec {
            id: "file.dither.exportSvg",
            label: "Export Dither SVG",
            menu: &[],
            shortcut: None,
            params: r#"{"path":str,"threshold":0..100=50}"#,
            enabled: |s| s.active().map(|_| ()).ok_or_else(|| "No active document".into()),
            run: export_svg,
            journal: false,
        },
        CommandSpec {
            id: "file.dither.exportPlate",
            label: "Export Dither CMYK Plate",
            menu: &[],
            shortcut: None,
            params: r#"{"path":str,"plate":"cyan|magenta|yellow|black|composite","settings":json}"#,
            enabled: |s| s.active().map(|_| ()).ok_or_else(|| "No active document".into()),
            run: export_plate,
            journal: false,
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn svg_exports_exact_ink_runs_at_document_size() {
        let bounds = Rect::new(-1, 1, 2, 3);
        let mut surface = Surface::new(PixelFormat::new(ColorMode::Rgb, SampleType::F32, true));
        surface.write_pixel(-1, 1, &[0.0, 0.0, 0.0, 1.0]);
        surface.write_pixel(0, 1, &[0.0, 0.0, 0.0, 1.0]);
        surface.write_pixel(1, 2, &[0.0, 0.0, 0.0, 0.1]);
        let svg = svg_paths(&surface, bounds, 0.5).unwrap();
        assert!(svg.contains("viewBox=\"0 0 3 2\""));
        assert!(svg.contains("d=\"M0 0h2v1h-2z\""));
        assert!(!svg.contains("<image"));
    }

    #[test]
    fn cmyk_plates_separate_native_inks_at_document_size() {
        let size = photocraft_geom::Size::new(24, 16);
        let doc = photocraft_doc::Document::new("Plates", size, ColorMode::Cmyk, SampleType::U16);
        let bounds = doc.bounds();
        let mut image = Surface::new(PixelFormat::new(ColorMode::Cmyk, SampleType::U16, true));
        image.write_region(bounds, &[1.0, 0.0, 0.0, 0.0, 1.0].repeat(size.area() as usize));
        let cyan = cmyk_proof(&image, &doc, PlateSettings::default(), Some(0), || false).unwrap();
        let magenta = cmyk_proof(&image, &doc, PlateSettings::default(), Some(1), || false).unwrap();
        assert_eq!(cyan.pixel(1, 1), vec![0.0; 3]);
        assert_eq!(magenta.pixel(1, 1), vec![1.0; 3]);
        assert!(matches!(cmyk_proof(&image, &doc, PlateSettings::default(), None, || true), Err(EngineError::Cancelled)));
    }
}

pub const PLATES: [&str; 4] = ["Cyan", "Magenta", "Yellow", "Black"];

#[derive(Clone, Copy, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct PlateSettings {
    pub lpi: f32,
    pub angles: [f32; 4],
    pub visible: [bool; 4],
}

impl Default for PlateSettings {
    fn default() -> Self {
        Self { lpi: 45.0, angles: [15.0, 75.0, 0.0, 45.0], visible: [true; 4] }
    }
}

fn export_plate(s: &mut Session, p: &Value) -> Result<Value> {
    let path = p["path"].as_str().filter(|p| !p.is_empty()).ok_or_else(|| EngineError::Other("Choose a plate output path".into()))?.to_owned();
    let plate = match p["plate"].as_str().unwrap_or("composite") {
        "composite" => None,
        "cyan" => Some(0),
        "magenta" => Some(1),
        "yellow" => Some(2),
        "black" => Some(3),
        _ => return Err(EngineError::Other("Unknown CMYK plate".into())),
    };
    let settings = if p["settings"].is_null() {
        PlateSettings::default()
    } else {
        serde_json::from_value(p["settings"].clone()).map_err(|error| EngineError::Other(error.to_string()))?
    };
    let doc = s.active().ok_or(EngineError::NoDocument)?.doc.clone();
    let bounds = doc.bounds();
    check_canvas(bounds)?;
    crate::jobs::run(
        s,
        "Export Dither CMYK",
        false,
        move |ctx| {
            ctx.check()?;
            let format = PixelFormat::new(doc.mode, doc.depth, true);
            let source = crate::file_cmds::flattened_checked(&doc, format, "file.dither.exportPlate")?;
            let proof = cmyk_proof(&source, &doc, settings, plate, || ctx.check().is_err())?;
            let mut output = photocraft_doc::Document::new("Dither plate", bounds.size(), ColorMode::Rgb, SampleType::U8);
            output.resolution_dpi = doc.resolution_dpi;
            let mut layer = photocraft_doc::Layer::raster("Dither plate", proof.format());
            *crate::pixels_mut(&mut layer)? = proof;
            output.layers = vec![layer];
            let (png, _) = crate::file_cmds::encode(&output, "png", crate::file_cmds::SaveOpts::default())?;
            ctx.check()?;
            crate::file_cmds::write_file(&path, &png)?;
            Ok(path)
        },
        |_, path| Ok(json!({"path":path})),
    )
}

pub fn cmyk_proof(
    source: &Surface,
    doc: &photocraft_doc::Document,
    settings: PlateSettings,
    plate: Option<usize>,
    cancelled: impl Fn() -> bool,
) -> Result<Surface> {
    use photocraft_cms::{Intent, Transform};

    let bounds = doc.bounds();
    check_canvas(bounds)?;
    if plate.is_some_and(|i| i >= PLATES.len()) {
        return Err(EngineError::Other("Unknown CMYK plate".into()));
    }
    let native = source.format();
    let fmt = PixelFormat::new(ColorMode::Cmyk, native.sample, native.alpha);
    let profile = crate::color_cmds::document_profile(doc);
    let cmyk = if doc.mode == ColorMode::Cmyk { profile.clone() } else { crate::color_cmds::working_profile(ColorMode::Cmyk) };
    let working = if native.mode == doc.mode { profile } else { crate::color_cmds::working_profile(native.mode) };
    let transform = |src, dst| Transform::new(src, dst, Intent::RelativeColorimetric, true).map_err(|error| EngineError::Other(error.to_string()));
    let ink_source = if native.mode == ColorMode::Cmyk {
        source.clone()
    } else {
        crate::color_cmds::convert_surface(source, native.mode, fmt, &transform(&working, &cmyk)?)
    };
    let display = transform(&cmyk, &crate::color_cmds::working_profile(ColorMode::Rgb))?;
    let out_format = PixelFormat::new(ColorMode::Rgb, SampleType::U8, false);
    let mut result = Surface::new(out_format);
    let period = (doc.resolution_dpi.max(1.0) / settings.lpi.clamp(1.0, 300.0)).max(2.0);
    let rotation = settings.angles.map(|angle| angle.to_radians().sin_cos());
    let mut in_row = Vec::new();
    let mut screened = vec![0.0; bounds.width() as usize * 4];
    let mut rgb = vec![0.0; bounds.width() as usize * 3];
    for y in bounds.y0..bounds.y1 {
        if cancelled() {
            return Err(EngineError::Cancelled);
        }
        let rect = Rect::new(bounds.x0, y, bounds.x1, y + 1);
        ink_source.read_region_into(rect, &mut in_row);
        for (x, (ink, dst)) in in_row.chunks_exact(fmt.channels()).zip(screened.as_chunks_mut::<4>().0).enumerate() {
            let alpha = ink.get(4).copied().unwrap_or(1.0).clamp(0.0, 1.0);
            let u = x as f32 + 0.5;
            let v = (y - bounds.y0) as f32 + 0.5;
            for (channel, (((output, input), (sin, cos)), visible)) in dst.iter_mut().zip(ink).zip(rotation).zip(settings.visible).enumerate() {
                let coverage = (input * alpha).clamp(0.0, 1.0);
                let sx = (u * cos + v * sin) / period;
                let sy = (v * cos - u * sin) / period;
                let (sx, sy) = (sx.rem_euclid(1.0), sy.rem_euclid(1.0));
                let spot = if coverage <= 0.5 {
                    std::f32::consts::PI * ((sx - 0.5).powi(2) + (sy - 0.5).powi(2)) < coverage
                } else {
                    std::f32::consts::PI * (sx.min(1.0 - sx).powi(2) + sy.min(1.0 - sy).powi(2)) >= 1.0 - coverage
                };
                *output = f32::from(spot && (visible || plate == Some(channel)));
            }
        }
        if let Some(i) = plate {
            for (src, dst) in screened.as_chunks::<4>().0.iter().zip(rgb.as_chunks_mut::<3>().0) {
                dst.fill(1.0 - src.get(i).copied().unwrap_or(0.0));
            }
        } else {
            display.convert_f32(&screened, 4, &mut rgb, 3, false);
        }
        result.write_region(rect, &rgb);
    }
    Ok(result)
}
