//! Luminance-driven shape and character screens.

use serde::{Deserialize, Serialize};

use super::{F, GalleryEffect, Image, Interrupt, Px, Win, hash01, lum};

pub const SHAPE_KINDS: &[&str] = &[
    "Circle",
    "Square",
    "Diamond",
    "Cross",
    "Triangle",
    "Ring",
    "Star",
    "Spark",
    "Heart",
    "Hexagon",
    "Octagon",
    "Half Moon",
    "Bar",
    "Slash",
    "Plus",
    "Imported",
];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ShapeBand {
    pub shape: String,
    pub size: f32,
    pub rotation: f32,
    pub weight: f32,
    pub jitter: f32,
    pub color: [u8; 3],
    pub mask: Option<[u16; 16]>,
}

impl Default for ShapeBand {
    fn default() -> Self {
        Self { shape: "Circle".into(), size: 80.0, rotation: 0.0, weight: 1.0, jitter: 0.0, color: [18, 20, 32], mask: None }
    }
}

pub fn default_bands() -> Vec<ShapeBand> {
    vec![
        ShapeBand { size: 100.0, ..ShapeBand::default() },
        ShapeBand { shape: "Diamond".into(), size: 75.0, color: [55, 67, 103], ..ShapeBand::default() },
        ShapeBand { size: 35.0, color: [113, 132, 157], ..ShapeBand::default() },
    ]
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Glyph {
    pub character: char,
    pub mask: [u16; 16],
}

pub const CHARACTER_SETS: &[(&str, &str)] = &[
    ("Classic", " .:-=+*#%@"),
    ("Dot to block", " ·•●◉■"),
    ("Terminal", " .:;oxOX#@"),
    ("Sparse", " .+x#"),
    ("Soft ink", " ·°oO0@"),
    ("Steel", " -~≡#▓█"),
    ("ASCII tall", " .|!IHTM"),
    ("ASCII curves", " .cCoOQ@"),
    ("Digits", " .1274356890"),
    ("Roman capitals", " IVXLCDM"),
    ("Roman lowercase", " ivxlcdm"),
    ("Code marks", " ._+*%&@"),
    ("Arithmetic", " .−+×÷=≠∑"),
    ("Relations", " .<≥≠≈≡"),
    ("Brackets", " .()[]{}"),
    ("Circuit", " .┄─┼╋■"),
    ("Light boxes", " .╴─┌┬┼▣"),
    ("Heavy boxes", " .╸━┏┳╋■"),
    ("Double boxes", " .═╔╦╬■"),
    ("Corners", " .⌟└┘⌑▣"),
    ("Blocks", " ░▒▓█"),
    ("Lower fills", " ▁▂▃▄▅▆▇█"),
    ("Left fills", " ▏▎▍▌▋▊▉█"),
    ("Quadrants", " ▖▘▚▟█"),
    ("Braille rise", " ⠁⠉⠋⠛⠟⠿⡿⣿"),
    ("Braille fall", " ⡀⣀⣄⣤⣦⣶⣷⣿"),
    ("Braille diagonal", " ⠁⠑⠕⠵⡵⣵⣷⣿"),
    ("Braille grid", " ⠂⠒⠶⡶⣶⣿"),
    ("Circle forms", " .◦○◌◍●"),
    ("Square forms", " .▫□▧▦■"),
    ("Triangles", " .▵▴△▲"),
    ("Diamonds", " .⋄◇◈◆"),
    ("Stars", " .⋆✦✧★✶"),
    ("Arrows", " .›→⇒➔"),
    ("Cards", " .♢♡♠♣"),
    ("Suits", " .♦♥♣♠"),
    ("Greek capitals", " .ΙΓΛΔΦΩ"),
    ("Greek lowercase", " .ιγλδφω"),
    ("Cyrillic", " .іГЛФЖШ"),
    ("Runic strokes", " .ᛁᚾᚠᚱᛟ"),
    ("Kana", " .ノニハアホ無"),
    ("Han strokes", " .一二三川田森"),
    ("Hangul", " .ㅡㅣㄱㅁ한"),
    ("Hebrew", " .יווזחם"),
    ("Music", " .♩♪♫♬"),
    ("Weather", " .·☼☀☁"),
    ("Chess", " .♙♘♖♛"),
    ("Technical", " .⌁⌇⌘⌗▦"),
];

fn alpha(src: &Image, win: &Win, i: usize, has_alpha: bool) -> f32 {
    if !has_alpha {
        return 1.0;
    }
    win.opacity.as_ref().and_then(|a| a.get(i)).copied().or_else(|| src.data.get(i * src.ch + src.ch.saturating_sub(1)).copied()).unwrap_or(0.0).clamp(0.0, 1.0)
}

fn in_mask(mask: &[u16; 16], x: f32, y: f32) -> bool {
    if x.abs() >= 0.5 || y.abs() >= 0.5 {
        return false;
    }
    let x = ((x + 0.5) * 16.0) as u32;
    let y = ((y + 0.5) * 16.0) as usize;
    mask.get(y).is_some_and(|row| row & (1 << x.min(15)) != 0)
}

fn shape_hit(band: &ShapeBand, x: f32, y: f32) -> bool {
    let (a, b) = (x.abs(), y.abs());
    match band.shape.as_str() {
        "Square" => a.max(b) <= 0.5,
        "Diamond" => a + b <= 0.5,
        "Cross" => a.min(b) <= 0.14 && a.max(b) <= 0.5,
        "Triangle" => (-0.5..=0.5).contains(&y) && a <= (y + 0.5) * 0.5,
        "Ring" => (0.3 * 0.3..=0.25).contains(&(x * x + y * y)),
        // Five points: inside when the radius is under the star's outline at that angle.
        "Star" => {
            let r = (x * x + y * y).sqrt();
            let t = (y.atan2(x) + std::f32::consts::FRAC_PI_2).rem_euclid(std::f32::consts::TAU / 5.0) / (std::f32::consts::TAU / 5.0);
            // `t` is 0 and 1 at a point, 0.5 between two: the outline runs from 0.5 down to 0.2.
            r <= 0.2 + 0.3 * (2.0 * (t - 0.5).abs()).powf(1.6)
        }
        // Four thin points, a sparkle.
        "Spark" => a.sqrt() + b.sqrt() <= 0.62,
        "Heart" => {
            // The classic implicit heart, scaled into the cell (y up).
            let (u, v) = (x * 2.4, -y * 2.4 + 0.25);
            let q = u * u + v * v - 1.0;
            q * q * q - u * u * v * v * v <= 0.0
        }
        "Hexagon" => b <= 0.433 && a * 0.866 + b * 0.5 <= 0.433,
        "Octagon" => a.max(b) <= 0.45 && a + b <= 0.64,
        "Half Moon" => x * x + y * y <= 0.25 && (x + 0.18) * (x + 0.18) + y * y > 0.16,
        "Bar" => b <= 0.16 && a <= 0.5,
        "Slash" => (x - y).abs() <= 0.16 && a <= 0.5 && b <= 0.5,
        "Plus" => a.min(b) <= 0.22 && a.max(b) <= 0.45,
        "Imported" => band.mask.as_ref().is_some_and(|mask| in_mask(mask, x, y)),
        _ => x * x + y * y <= 0.25,
    }
}

pub fn glyph_index(luma: f32, count: usize, depth: usize, offset: i32) -> usize {
    let count = count.max(1);
    let depth = depth.clamp(1, count);
    let slot = ((1.0 - luma.clamp(0.0, 1.0)) * (depth - 1) as f32).round() as usize;
    let spread = slot * (count - 1) / (depth - 1).max(1);
    (spread as i32 + offset).rem_euclid(count as i32) as usize
}

pub(super) fn apply(e: &GalleryEffect, win: &mut Win, src: &Image, has_alpha: bool, ctl: &Interrupt, mut grid: Option<(&mut String, photocraft_geom::Rect)>) {
    if win.w == 0 || win.h == 0 {
        return;
    }
    let size = e.get("cellSize").round().clamp(4.0, 64.0) as usize;
    let transparent = e.flag("transparentBackground") && has_alpha;
    let mut opacity = transparent.then(|| vec![0.0; win.c.len()]);
    let ink = e.foreground;
    let paper = e.background;
    let seed = e.get("seed") as u32;
    let default = default_bands();
    let bands = if e.bands.is_empty() { &default[..] } else { e.bands.get(..e.bands.len().min(8)).unwrap_or(&default) };
    let band_total: f32 = bands.iter().map(|b| b.weight.clamp(0.05, 20.0)).sum();
    let fallback = [
        Glyph { character: ' ', mask: [0; 16] },
        Glyph { character: '·', mask: [0, 0, 0, 0, 0, 0, 384, 960, 960, 384, 0, 0, 0, 0, 0, 0] },
        Glyph { character: '█', mask: [u16::MAX; 16] },
    ];
    let glyphs = if e.glyphs.is_empty() { &fallback[..] } else { e.glyphs.get(..e.glyphs.len().min(128)).unwrap_or(&fallback) };
    let depth = e.get("depth").round().clamp(2.0, 128.0) as usize;
    let offset = e.get("offset").round() as i32;
    // Reveal: only part of the cells show, in a random, reading or centre-out order; Motion's
    // Reveal pattern runs it from none to all, an ASCII "typing in" effect.
    // Invert: bright areas take the dense characters and the darkest band's shape, for light
    // ink on dark paper.
    let invert = e.flag("invert");
    let tone = |l: f32| if invert { 1.0 - l.clamp(0.0, 1.0) } else { l.clamp(0.0, 1.0) };
    let reveal = (e.get("reveal") / 100.0).clamp(0.0, 1.0);
    let order = e.choice("revealOrder");
    let (cols, rows) = (win.w.div_ceil(size).max(1), win.h.div_ceil(size).max(1));
    let shown = |col: usize, row: usize| {
        if reveal >= 1.0 {
            return true;
        }
        let rank = match order {
            "rows" => (row * cols + col) as f32 / (rows * cols) as f32,
            "center" => {
                let (u, v) = ((col as f32 + 0.5) / cols as f32 - 0.5, (row as f32 + 0.5) / rows as f32 - 0.5);
                (u * u + v * v).sqrt() / std::f32::consts::FRAC_1_SQRT_2
            }
            _ => hash01(col as i32, row as i32, 91, seed),
        };
        rank < reveal
    };
    for cy in (0..win.h).step_by(size) {
        if ctl.cancelled() {
            return;
        }
        let bottom = (cy + size).min(win.h);
        let row_visible = grid.as_ref().is_some_and(|(_, rect)| win.r.y0 + (bottom as i32) > rect.y0 && win.r.y0 + (cy as i32) < rect.y1);
        for cx in (0..win.w).step_by(size) {
            let right = (cx + size).min(win.w);
            let hidden = !shown(cx / size, cy / size);
            let mut sums: Px = [0.0; 3];
            let mut weight = 0.0;
            for y in cy..bottom {
                for x in cx..right {
                    let i = y * win.w + x;
                    let a = alpha(src, win, i, has_alpha);
                    if let Some(color) = win.c.get(i) {
                        for (v, c) in sums.iter_mut().zip(color) {
                            *v += c * a;
                        }
                        weight += a;
                    }
                }
            }
            if let Some((text, rect)) = grid.as_mut() {
                if row_visible && win.r.x0 + (right as i32) > rect.x0 && win.r.x0 + (cx as i32) < rect.x1 {
                    let character = if weight > 0.0 && !hidden {
                        let light = tone(lum(&sums.map(|v| v / weight)));
                        glyphs.get(glyph_index(light, glyphs.len(), depth, offset)).map_or(' ', |glyph| glyph.character)
                    } else {
                        ' '
                    };
                    text.push(character);
                }
                continue;
            }
            if weight <= 0.0 {
                continue;
            }
            let average = sums.map(|v| v / weight);
            let light = tone(lum(&average));
            let mut position = light * band_total;
            let band = bands
                .iter()
                .find(|b| {
                    position -= b.weight.clamp(0.05, 20.0);
                    position < 0.0
                })
                .or_else(|| bands.last());
            let glyph = glyphs.get(glyph_index(light, glyphs.len(), depth, offset));
            let (color, rotation, scale, shift) = match (e.filter, band) {
                (F::ShapeScreen, Some(b)) => {
                    let noise = |n| (hash01(cx as i32, cy as i32, n, seed) - 0.5) * b.jitter.clamp(0.0, 100.0) / 100.0;
                    (b.color.map(|v| f32::from(v) / 255.0), b.rotation.to_radians().sin_cos(), (b.size / 100.0).clamp(0.05, 2.0), [noise(0), noise(1)])
                }
                _ => {
                    let color = if e.flag("useSourceColor") && !e.palette.is_empty() {
                        e.palette
                            .iter()
                            .map(|rgb| rgb.map(|v| f32::from(v) / 255.0))
                            .min_by(|a, b| (lum(a) - light).abs().total_cmp(&(lum(b) - light).abs()))
                            .unwrap_or(average)
                    } else if e.flag("useSourceColor") {
                        average
                    } else {
                        [ink[0], ink[1], ink[2]]
                    };
                    (color, (0.0, 1.0), 1.0, [0.0, 0.0])
                }
            };
            let (sin, cos) = rotation;
            for y in cy..bottom {
                for x in cx..right {
                    let dx = (x - cx) as f32 / size as f32 + 0.5 / size as f32 - 0.5 - shift[0];
                    let dy = (y - cy) as f32 / size as f32 + 0.5 / size as f32 - 0.5 - shift[1];
                    let (u, v) = ((dx * cos + dy * sin) / scale, (dy * cos - dx * sin) / scale);
                    let hit = !hidden
                        && if e.filter == F::ShapeScreen { band.is_some_and(|b| shape_hit(b, u, v)) } else { glyph.is_some_and(|g| in_mask(&g.mask, u, v)) };
                    let i = y * win.w + x;
                    if let Some(new_alpha) = opacity.as_mut().and_then(|a| a.get_mut(i)) {
                        *new_alpha = if hit { alpha(src, win, i, has_alpha) } else { 0.0 };
                    }
                    if let Some(pixel) = win.c.get_mut(i) {
                        *pixel = if hit { color } else { [paper[0], paper[1], paper[2]] };
                    }
                }
            }
        }
        if row_visible && let Some((text, _)) = grid.as_mut() {
            text.push('\n');
        }
    }
    if opacity.is_some() {
        win.opacity = opacity;
    }
}
