//! Validate and prepare portable shape masks and Unicode glyphs for the gallery.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use photocraft_algo::{CHARACTER_SETS, GalleryEffect, GalleryFilter as F, Glyph, SHAPE_KINDS, ShapeBand};
use photocraft_color::{ColorMode, PixelFormat, SampleType};
use photocraft_geom::Rect;
use photocraft_raster::Surface;
use serde_json::Value;

use crate::{EngineError, Result};

const MASK_SIZE: usize = 16;

pub(super) fn validate(filter: F, p: &Value) -> std::result::Result<(), String> {
    if filter == F::ShapeScreen
        && let Some(data) = p.get("bands")
    {
        if data.as_array().is_none_or(|bands| !(1..=8).contains(&bands.len())) {
            return Err("Shape Screen needs 1 to 8 bands".into());
        }
        let bands: Vec<ShapeBand> = serde_json::from_value(data.clone()).map_err(|e| e.to_string())?;
        for band in bands {
            if !SHAPE_KINDS.contains(&band.shape.as_str()) || (band.shape == "Imported" && band.mask.is_none()) {
                return Err("Select a built-in shape or import an SVG mask".into());
            }
            if !(5.0..=200.0).contains(&band.size)
                || !(-360.0..=360.0).contains(&band.rotation)
                || !(0.05..=20.0).contains(&band.weight)
                || !(0.0..=100.0).contains(&band.jitter)
            {
                return Err("Shape band controls are outside their supported range".into());
            }
        }
    }
    if filter == F::CharacterScreen {
        for (key, min, max) in [("characters", 2, 118), ("extraCharacters", 0, 10)] {
            if let Some(value) = p.get(key) {
                let valid = value.as_str().is_some_and(|text| (min..=max).contains(&text.chars().count()) && !text.chars().any(char::is_control));
                if !valid {
                    return Err(format!("{key} must contain {min} to {max} printable characters"));
                }
            }
        }
    }
    Ok(())
}

fn chars(p: &Value) -> Vec<char> {
    let base = p["characters"].as_str().unwrap_or(CHARACTER_SETS[0].1);
    base.chars().take(118).chain(p["extraCharacters"].as_str().unwrap_or_default().chars().take(10)).filter(|c| !c.is_control()).collect()
}

pub(super) fn prepare(effect: &mut GalleryEffect, p: &Value) {
    match effect.filter {
        F::ShapeScreen => {
            if let Some(bands) = p["bands"].as_array().filter(|bands| (1..=8).contains(&bands.len())) {
                effect.bands = bands.iter().filter_map(|band| serde_json::from_value(band.clone()).ok()).collect();
            }
        }
        F::CharacterScreen => {
            let chars = chars(p);
            let cache = GLYPHS.get_or_init(Default::default);
            let mut glyphs = cache.lock().unwrap_or_else(|poison| poison.into_inner());
            if glyphs.len() > 512 {
                glyphs.clear();
            }
            for character in chars {
                let mask = *glyphs.entry(character).or_insert_with(|| raster_glyph(character));
                effect.glyphs.push(Glyph { character, mask });
            }
        }
        _ => {}
    }
}

static GLYPHS: OnceLock<Mutex<HashMap<char, [u16; MASK_SIZE]>>> = OnceLock::new();

fn raster_glyph(character: char) -> [u16; MASK_SIZE] {
    if character.is_whitespace() {
        return [0; MASK_SIZE];
    }
    let font = photocraft_doc::TextLayer { text: character.to_string(), size_pt: 36.0, ..Default::default() };
    let format = PixelFormat::new(ColorMode::Rgb, SampleType::U8, true);
    let (_, rendered) = photocraft_text::shared().lock().unwrap_or_else(|poison| poison.into_inner()).render(&font, 72.0, format);
    mask(&rendered.surface, rendered.rect, 36)
}

fn mask(surface: &Surface, rect: Rect, minimum_extent: u32) -> [u16; MASK_SIZE] {
    if rect.is_empty() {
        return [0; MASK_SIZE];
    }
    let extent = rect.width().max(rect.height()).max(minimum_extent) as f32;
    let middle_x = rect.x0 as f32 + rect.width() as f32 * 0.5;
    let middle_y = rect.y0 as f32 + rect.height() as f32 * 0.5;
    let coord = |center: f32, index| (center + ((index as f32 + 0.5) / MASK_SIZE as f32 - 0.5) * extent).floor() as i32;
    std::array::from_fn(|y| {
        let mut bits = 0;
        for x in 0..MASK_SIZE {
            let (sx, sy) = (coord(middle_x, x), coord(middle_y, y));
            if rect.contains(sx, sy) && surface.pixel(sx, sy).last().is_some_and(|alpha| *alpha >= 0.3) {
                bits |= 1 << x;
            }
        }
        bits
    })
}

pub fn svg_mask(bytes: &[u8]) -> Result<[u16; MASK_SIZE]> {
    if bytes.len() > 256 * 1024 {
        return Err(EngineError::Other("Shape SVG exceeds 256 KiB".into()));
    }
    let (import, _) = photocraft_io::svg::import_svg_preview_with_work("Shape.svg", bytes, 2_000_000).map_err(|e| EngineError::Other(e.to_string()))?;
    let doc = import.document;
    let format = PixelFormat::new(ColorMode::Rgb, SampleType::U8, true);
    let image = crate::file_cmds::flattened_checked(&doc, format, "dither.shape.import")?;
    let bitmap = mask(&image, doc.bounds(), 0);
    if bitmap.iter().all(|row| *row == 0) {
        return Err(EngineError::Other("SVG contains no visible shape at screen size".into()));
    }
    Ok(bitmap)
}

pub fn character_grid(surface: &Surface, bounds: Rect, stack: &Value, index: usize) -> Result<String> {
    let mut prefix = stack.clone();
    let entries = prefix["effects"].as_array_mut().ok_or_else(|| EngineError::Other("Expected a stack".into()))?;
    let stage = entries
        .get(index)
        .cloned()
        .filter(|stage| stage["filter"] == F::CharacterScreen.key() && stage["visible"].as_bool() != Some(false))
        .ok_or_else(|| EngineError::Other("Select a visible Character Screen stage".into()))?;
    let params = stage.get("params").unwrap_or(&stage);
    super::check_choices(F::CharacterScreen, params).map_err(EngineError::Other)?;
    entries.truncate(index);
    let effect = super::effect_from_json(F::CharacterScreen, params, stack);
    let prefix = super::effects_from_json(&prefix).map_err(EngineError::Other)?;
    photocraft_algo::character_grid(surface, bounds, &prefix, &effect)
        .ok_or_else(|| EngineError::Other("Character export needs a nonempty image up to 40 megapixels".into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn character_grid_uses_luminance_alpha_and_unicode() {
        let format = PixelFormat::new(ColorMode::Rgb, SampleType::U16, true);
        let mut image = Surface::new(format);
        let bounds = Rect::new(0, 0, 12, 4);
        image.write_region(Rect::new(0, 0, 4, 4), &[0.0, 0.0, 0.0, 1.0].repeat(16));
        image.write_region(Rect::new(4, 0, 8, 4), &[1.0, 1.0, 1.0, 1.0].repeat(16));
        let stack = serde_json::json!({"effects":[{"filter":"characterScreen","params":{"cellSize":4,"characters":"○▓","depth":2}}]});
        assert_eq!(character_grid(&image, bounds, &stack, 0).unwrap(), "▓○ \n");
        assert_eq!(CHARACTER_SETS.len(), 48);
    }

    #[test]
    fn imported_path_produces_an_embedded_shape_mask() {
        let bytes = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16"><path d="M0 0H16L0 16Z"/></svg>"#;
        let mask = svg_mask(bytes).unwrap();
        assert!(mask[0].count_ones() > mask[15].count_ones());
        let band = ShapeBand { shape: "Imported".into(), mask: Some(mask), ..ShapeBand::default() };
        let params = serde_json::json!({"bands":[band]});
        validate(F::ShapeScreen, &params).unwrap();
        let effect = super::super::effect_from_json(F::ShapeScreen, &params, &Value::Null);
        assert_eq!(effect.bands, vec![band]);
    }
}
