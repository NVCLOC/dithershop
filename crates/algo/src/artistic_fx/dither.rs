//! Palette dithering and display effects for the Dithershop workspace.

use super::{F, GalleryEffect, Image, Interrupt, Px, Win, hash01, lum};
use crate::DITHER_SCREENS;
use crate::quantize::bayer8;

const DEFAULT: [[u8; 3]; 2] = [[17, 20, 29], [244, 239, 218]];

pub(super) fn apply(e: &GalleryEffect, win: &mut Win, src: &Image, alpha: bool, ctl: &Interrupt) -> bool {
    if win.w == 0 || win.h == 0 {
        return matches!(e.filter, F::PaletteDither | F::SignalLines | F::ChannelSplit);
    }
    match e.filter {
        F::PaletteDither => quantize(e, win, src, alpha, ctl),
        F::SignalLines => {
            let spacing = e.get("spacing").round().clamp(2.0, 32.0) as i32;
            let gain = 1.0 - e.get("strength") / 100.0;
            for (y, row) in win.c.chunks_exact_mut(win.w).enumerate() {
                if (win.r.y0 + y as i32).rem_euclid(spacing) == 0 {
                    for px in row {
                        *px = px.map(|v| v * gain);
                    }
                }
            }
        }
        F::ChannelSplit => {
            let (s, c) = e.get("angle").to_radians().sin_cos();
            let (dx, dy) = (c * e.get("distance"), s * e.get("distance"));
            let mix = e.get("strength") / 100.0;
            win.c = (0..win.c.len())
                .map(|i| {
                    let (x, y) = win.xy(i);
                    let (x, y) = (x as f32 + 0.5, y as f32 + 0.5);
                    let [r, g, b] = win.c[i];
                    let red = win.sample(x - dx, y - dy)[0];
                    let blue = win.sample(x + dx, y + dy)[2];
                    [r + (red - r) * mix, g, b + (blue - b) * mix]
                })
                .collect();
        }
        _ => return false,
    }
    true
}

fn quantize(e: &GalleryEffect, win: &mut Win, src: &Image, alpha: bool, ctl: &Interrupt) {
    let raw = if e.palette.len() >= 2 { e.palette.get(..e.palette.len().min(16)).unwrap_or(&DEFAULT) } else { &DEFAULT };
    let mut palette: Vec<Px> = raw.iter().map(|c| c.map(|v| f32::from(v) / 255.0)).collect();
    palette.sort_by(|a, b| lum(a).total_cmp(&lum(b)));
    let depth = e.get("colorDepth").round().clamp(2.0, 16.0) as usize;
    if palette.len() > depth {
        palette = (0..depth).filter_map(|i| palette.get(i * (palette.len() - 1) / (depth - 1)).copied()).collect();
    }
    let two_color = palette.len() == 2;
    let mode = e.choice("algorithm");
    let size = e.get("cellSize").round().clamp(1.0, 32.0) as usize;
    let hive_spacing = e.get("hiveSpacing").max(2.0);
    let contrast = e.get("contrast") / 100.0;
    let threshold = e.get("threshold") / 100.0;
    let strength = e.get("strength") / 100.0;
    let kernel = DITHER_SCREENS.iter().find(|screen| screen.id == mode).map_or(&[][..], |screen| screen.kernel);
    let brightness = e.get("brightness") / 100.0;
    let saturation = e.get("saturation") / 100.0;
    let midtones = e.get("midtones") / 100.0;
    let highlights = e.get("highlights") / 100.0;
    // Motion inputs (all 0 for a still): the screen's origin in cells and seeded per-cell noise.
    let phase_x = e.get("phaseX").round().clamp(-64.0, 64.0) as i64;
    let phase_y = e.get("phaseY").round().clamp(-64.0, 64.0) as i64;
    let noise = e.get("noise").clamp(0.0, 100.0) / 100.0;
    let noise_seed = e.get("noiseSeed").round().clamp(0.0, 65535.0) as u32;
    // Shift by a multiple of every screen period (2..16) so negative phases stay in range.
    let shift = |v: usize, phase: i64| (v as i64 + phase).rem_euclid(1 << 20) as usize;
    let bend = Bend::new(e, mode, size);
    let columns = win.w.div_ceil(size);
    let rows = win.h.div_ceil(size);
    let lookahead = kernel.iter().map(|&(_, row, _)| row).max().unwrap_or(0);
    let mut errors = vec![vec![[0.0; 3]; columns]; lookahead + 1];
    for row in 0..rows {
        if ctl.cancelled() {
            return;
        }
        let y = row * size;
        let end_y = (y + size).min(win.h);
        let backwards = row % 2 == 1 && !kernel.is_empty();
        for n in 0..columns {
            let col = if backwards { columns - 1 - n } else { n };
            let x = col * size;
            let end_x = (x + size).min(win.w);
            let mut sum = [0.0; 3];
            let mut weight = 0.0;
            for sy in y..end_y {
                for sx in x..end_x {
                    let i = sy * win.w + sx;
                    let Some(rgb) = win.c.get(i) else { continue };
                    let a = if alpha {
                        win.opacity
                            .as_ref()
                            .and_then(|values| values.get(i))
                            .copied()
                            .or_else(|| src.data.get(i * src.ch + src.ch.saturating_sub(1)).copied())
                            .unwrap_or(0.0)
                            .clamp(0.0, 1.0)
                    } else {
                        1.0
                    };
                    if a > 0.0 {
                        weight += a;
                        for (total, sample) in sum.iter_mut().zip(rgb) {
                            *total += sample * a;
                        }
                    }
                }
            }
            if weight <= 0.0 {
                continue;
            }
            let rgb = sum.map(|v| v / weight);
            let luminance = lum(&rgb);
            let tone = luminance.clamp(0.0, 1.0);
            let lift = brightness + midtones * 4.0 * tone * (1.0 - tone) + highlights * tone.powi(3);
            let rgb = if two_color {
                [luminance + lift; 3]
            } else if saturation == 1.0 && lift == 0.0 {
                rgb
            } else {
                rgb.map(|channel| luminance + (channel - luminance) * saturation + lift)
            };
            let (bend_x, bend_y) = bend.offset(col, row, columns, rows);
            let (sx, sy) = (shift(col, phase_x + bend_x), shift(row, phase_y + bend_y));
            let screen = if mode == "honeycomb" { honeycomb(sx, sy, hive_spacing) } else { ordered(mode, sx, sy) };
            let jitter = if noise > 0.0 { (hash01(sx as i32, sy as i32, 7, noise_seed) - 0.5) * noise } else { 0.0 };
            let pattern = (screen + jitter) * strength * if two_color { 1.0 } else { 0.65 };
            let error = errors.first().and_then(|r| r.get(col)).copied().unwrap_or_default();
            let target: Px = std::array::from_fn(|i| ((rgb[i] - 0.5) * contrast + 1.0 - threshold + pattern + error[i]).clamp(0.0, 1.0));
            let chosen = if two_color { usize::from(target[0] >= 0.5) } else { closest(target, &palette) };
            let Some(&ink) = palette.get(chosen) else { continue };
            let quantized = if two_color { [chosen as f32; 3] } else { ink };
            for &(dx, dy, amount) in kernel {
                let dx = if backwards { -dx } else { dx };
                if let Some(err) = col.checked_add_signed(dx as isize).and_then(|x| errors.get_mut(dy)?.get_mut(x)) {
                    for (i, e) in err.iter_mut().enumerate() {
                        *e += (target[i] - quantized[i]) * amount * strength;
                    }
                }
            }
            for sy in y..end_y {
                if let Some(dst) = win.c.get_mut(sy * win.w + x..sy * win.w + end_x) {
                    dst.fill(ink);
                }
            }
        }
        if !kernel.is_empty() {
            errors.rotate_left(1);
            if let Some(last) = errors.last_mut() {
                last.fill([0.0; 3]);
            }
        }
    }
}

fn closest(color: Px, palette: &[Px]) -> usize {
    let distance = |p: &Px| {
        let [r, g, b] = std::array::from_fn(|i| (p[i] - color[i]).powi(2));
        0.25 * r + 0.55 * g + 0.20 * b
    };
    palette.iter().enumerate().min_by(|(_, a), (_, b)| distance(a).total_cmp(&distance(b))).map_or(0, |(i, _)| i)
}

/// Bend: the screen's lines follow the drawn curve. Screens with vertical lines move sideways down
/// the image; the rest move up and down across it. Offsets are whole cells.
struct Bend<'a> {
    points: &'a [[f32; 2]],
    cells: f32,
    repeat: f32,
    vertical: bool,
}

impl<'a> Bend<'a> {
    fn new(e: &'a GalleryEffect, mode: &str, size: usize) -> Self {
        let cells = if e.bend.len() >= 2 { e.get("bendAmount").clamp(0.0, 400.0) / size.max(1) as f32 } else { 0.0 };
        let vertical = matches!(mode, "waveVertical" | "uniformStripeY" | "verticalDiffusion");
        Bend { points: &e.bend, cells, repeat: e.get("bendRepeat").round().clamp(1.0, 20.0), vertical }
    }

    /// The screen offset `(x, y)` for the cell at `col`, `row` of `columns` × `rows`.
    fn offset(&self, col: usize, row: usize, columns: usize, rows: usize) -> (i64, i64) {
        if self.cells <= 0.0 {
            return (0, 0);
        }
        let (t, n) = if self.vertical { (row as f32, rows as f32) } else { (col as f32, columns as f32) };
        let offset = (self.cells * bend_at(self.points, (t + 0.5) / n.max(1.0) * self.repeat)).round() as i64;
        if self.vertical { (offset, 0) } else { (0, offset) }
    }
}

/// The bend curve's height at `t` (wrapping every 1.0), straight between its points.
pub(crate) fn bend_at(points: &[[f32; 2]], t: f32) -> f32 {
    let t = t.rem_euclid(1.0);
    let (Some(first), Some(last)) = (points.first(), points.last()) else { return 0.0 };
    if t <= first[0] {
        return first[1];
    }
    for pair in points.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        if t <= b[0] {
            let span = (b[0] - a[0]).max(1e-6);
            return a[1] + (b[1] - a[1]) * ((t - a[0]) / span);
        }
    }
    last[1]
}

fn honeycomb(x: usize, y: usize, spacing: f32) -> f32 {
    let u = x as f32 / spacing;
    let v = y as f32 / (spacing * 0.866_025_4);
    let band = v.floor() as i32;
    let nearest = |row: i32| {
        let center_x = u - 0.5 * row.rem_euclid(2) as f32;
        let dx = center_x - center_x.round();
        let dy = (v - row as f32) * 0.866_025_4;
        dx * dx + dy * dy
    };
    let dot = (nearest(band).min(nearest(band + 1)) * 3.0 - 0.5).clamp(-0.5, 0.5);
    dot * 0.7 + bayer8(x, y) * 0.3
}

fn ordered(mode: &str, x: usize, y: usize) -> f32 {
    let periodic = |v: usize, period: usize| (v % period) as f32 / (period - 1) as f32 - 0.5;
    let dx = periodic(x, 8).abs();
    let dy = periodic(y, 8).abs();
    let (xf, yf) = (x as f32, y as f32);
    let wave = |phase: f32| 0.5 * phase.sin();
    match mode {
        "bayer8" => bayer8(x, y),
        "bayer4" => (bayer8((x % 4) * 2, (y % 4) * 2) + 0.5) * 4.0 - 0.5,
        "bayer2" => (bayer8((x % 2) * 4, (y % 2) * 4) + 0.5) * 16.0 - 0.5,
        "stipple" => hash01(x as i32, y as i32, 0, 47) - 0.5,
        "woven" => bayer8(x.wrapping_add(y * 3), y) * 0.55 + ((x.wrapping_add(y) % 4) as f32 - 1.5) * 0.14,
        "bayer16" => ordered("bayer2", x, y) + bayer8(x / 2, y / 2) / 4.0,
        "clusterDot" => ((dx * dx + dy * dy) * 4.0 - 0.5).clamp(-0.5, 0.5),
        "diagonalScreen" => periodic(x.wrapping_add(y), 6),
        "checkerScreen" => {
            if (x / 2 + y / 2).is_multiple_of(2) {
                -0.4
            } else {
                0.4
            }
        }
        "crossScreen" => 2.0 * dx.min(dy) - 0.5,
        "diamondScreen" => dx + dy - 0.5,
        "brickScreen" => periodic(x.wrapping_add(3 * (y / 2 % 2)), 6) * 0.6 + periodic(y, 4) * 0.4,
        "rippleScreen" => wave((dx * dx + dy * dy).sqrt() * 16.0),
        "waveHorizontal" => wave(yf * 0.66),
        "waveVertical" => wave(xf * 0.66),
        "waveRadial" => wave(xf.hypot(yf) * 0.64),
        "waveInterference" => (wave(xf * 0.71 + yf * 0.26) + wave(yf * 0.61 - xf * 0.39)) * 0.5,
        "waveSpiral" => wave(xf.hypot(yf) * 0.42 + 8.0 * yf.atan2(xf)),
        "modulatedFeedbackX" => 0.55 * wave(xf * 0.71 + wave(yf * 0.29) * 2.4),
        "uniformStripeX" => (hash01(0, y as i32, 0, 29) - 0.5) * 0.82 + 0.18 * wave(xf * 0.45),
        "uniformStripeY" => (hash01(0, x as i32, 0, 29) - 0.5) * 0.82 + 0.18 * wave(yf * 0.45),
        _ => more_screens(mode, x, y),
    }
}

/// The screens added in Dithershop 1.0.2. Each returns a threshold offset in −0.5..0.5.
fn more_screens(mode: &str, x: usize, y: usize) -> f32 {
    let (xf, yf) = (x as f32, y as f32);
    let frac = |v: f32| v - v.floor();
    // Distance to the middle of an 8-pixel cell along one axis, 0 at the centre, 0.5 at the edge.
    let cell = |v: f32, period: f32| (frac(v / period) - 0.5).abs();
    let wave = |phase: f32| 0.5 * phase.sin();
    match mode {
        "bayer3" => {
            const M: [u8; 9] = [0, 7, 3, 6, 5, 2, 4, 1, 8];
            (f32::from(M[(y % 3) * 3 + x % 3]) + 0.5) / 9.0 - 0.5
        }
        "halftone45" => {
            let (u, v) = ((xf + yf) * std::f32::consts::FRAC_1_SQRT_2, (xf - yf) * std::f32::consts::FRAC_1_SQRT_2);
            let (du, dv) = (cell(u, 6.0), cell(v + 64.0, 6.0));
            ((du * du + dv * dv) * 4.0 - 0.5).clamp(-0.5, 0.5)
        }
        "squareDot" => cell(xf, 8.0).max(cell(yf, 8.0)) * 2.0 - 0.5,
        "hexDot" => {
            let s = 8.0f32;
            let row = (yf / (s * 0.866)).floor();
            let u = xf / s - 0.5 * (row.rem_euclid(2.0));
            let dx = u - u.round();
            let dy = yf / (s * 0.866) - row - 0.5;
            ((dx * dx + dy * dy * 0.75) * 3.2 - 0.5).clamp(-0.5, 0.5)
        }
        "organicDot" => {
            // A clustered dot whose centre wanders a little from cell to cell.
            let (cx, cy) = ((xf / 8.0).floor() as i32, (yf / 8.0).floor() as i32);
            let ox = (hash01(cx, cy, 1, 91) - 0.5) * 0.35;
            let oy = (hash01(cx, cy, 2, 91) - 0.5) * 0.35;
            let (dx, dy) = (frac(xf / 8.0) - 0.5 - ox, frac(yf / 8.0) - 0.5 - oy);
            ((dx * dx + dy * dy) * 3.6 - 0.5).clamp(-0.5, 0.5)
        }
        // Jimenez's interleaved gradient noise: a cheap, even, blue-noise-like screen.
        "interleavedGradient" => frac(52.982_918 * frac(0.067_110_56 * xf + 0.005_837_15 * yf)) - 0.5,
        // Roberts' R2 low-discrepancy sequence.
        "r2Sequence" => frac(0.754_877_7 * xf + 0.569_840_3 * yf) - 0.5,
        "grainScreen" => (hash01(x as i32, y as i32, 3, 53) - 0.5) * 0.6 + bayer8(x, y) * 0.4,
        "lineScreenH" => cell(yf, 6.0) * 2.0 - 0.5,
        "lineScreenV" => cell(xf, 6.0) * 2.0 - 0.5,
        "crossHatch" => cell(xf + yf, 8.0).min(cell(xf - yf + 512.0, 8.0)) * 2.0 - 0.5,
        "concentric" => cell(xf.hypot(yf), 7.0) * 2.0 - 0.5,
        "triangleGrid" => {
            let v = yf / 8.0;
            let u = xf / 8.0 + 0.5 * (v.floor().rem_euclid(2.0));
            let (fu, fv) = (frac(u), frac(v));
            // Distance to the nearest edge of the up and down triangles in each cell.
            let edge = (fv).min((fu * 2.0 - fv).abs().min(((1.0 - fu) * 2.0 - fv).abs()) * 0.5);
            0.5 - (edge * 2.0).clamp(0.0, 1.0)
        }
        "zigzag" => {
            let tri = ((xf / 6.0).rem_euclid(2.0) - 1.0).abs() * 6.0;
            cell(yf + tri, 6.0) * 2.0 - 0.5
        }
        "scales" => {
            // Overlapping half-circles in staggered rows, like fish scales.
            let s = 10.0f32;
            let row = (yf / (s * 0.5)).floor();
            let u = xf / s + 0.5 * row.rem_euclid(2.0);
            let dx = (frac(u) - 0.5) * s;
            let dy = yf - (row + 1.0) * s * 0.5;
            cell(dx.hypot(dy), s * 0.5) * 2.0 - 0.5
        }
        "starScreen" => {
            let (dx, dy) = (cell(xf, 8.0) * 2.0, cell(yf, 8.0) * 2.0);
            (dx.sqrt() + dy.sqrt()) * 0.5 - 0.5
        }
        "rayScreen" => wave(yf.atan2(xf + 1.0) * 48.0),
        "plaidWave" => (wave(xf * 0.66) + wave(yf * 0.66)) * 0.5,
        "warpedWave" => wave(yf * 0.6 + 3.0 * (xf * 0.05).sin()),
        "diagonalWave" => wave((xf + yf) * 0.47),
        _ => 0.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ordered_screens_are_centered_and_unique() {
        for (mode, size) in [("bayer2", 2), ("bayer4", 4), ("bayer8", 8), ("bayer16", 16)] {
            let mut thresholds: Vec<_> = (0..size * size).map(|i| ordered(mode, i % size, i / size)).collect();
            assert!(thresholds.iter().sum::<f32>().abs() < 1e-6);
            thresholds.sort_by(f32::total_cmp);
            thresholds.dedup();
            assert_eq!(thresholds.len(), size * size);
        }
    }

    #[test]
    fn new_screens_stay_in_range_and_differ() {
        let added = &DITHER_SCREENS[38..];
        assert_eq!(DITHER_SCREENS.len(), 63);
        let mut seen = Vec::new();
        for screen in added.iter().filter(|s| s.kernel.is_empty()) {
            let values: Vec<f32> = (0..32 * 32).map(|i| ordered(screen.id, i % 32, i / 32)).collect();
            assert!(values.iter().all(|v| v.is_finite() && (-0.5..=0.5).contains(v)), "{} out of range", screen.id);
            let spread = values.iter().fold(f32::MIN, |m, v| m.max(*v)) - values.iter().fold(f32::MAX, |m, v| m.min(*v));
            assert!(spread > 0.5, "{} is nearly flat ({spread})", screen.id);
            assert!(!seen.contains(&values), "{} duplicates another screen", screen.id);
            seen.push(values);
        }
        // Far from the origin nothing overflows or turns NaN.
        for screen in added {
            assert!(ordered(screen.id, usize::MAX / 4, 3).is_finite(), "{}", screen.id);
        }
    }

    #[test]
    fn specialty_screens_vary_with_spacing_and_orientation() {
        assert_ne!(honeycomb(7, 4, 9.0), honeycomb(7, 4, 15.0));
        assert_ne!(ordered("uniformStripeX", 4, 9), ordered("uniformStripeY", 4, 9));
        assert_eq!(ordered("uniformStripeX", 4, 9), ordered("uniformStripeY", 9, 4));
    }

    #[test]
    fn studio_catalog_resolves_every_screen_without_changing_legacy_indices() {
        let mut effect = GalleryEffect::new(F::PaletteDither);
        let legacy = ["bayer8", "bayer4", "bayer2", "floydSteinberg", "atkinson", "stipple", "woven", "threshold"];
        for (i, id) in legacy.into_iter().enumerate() {
            effect.set("algorithm", i as f32);
            assert_eq!(effect.choice("algorithm"), id);
        }
        let mut ids = std::collections::HashSet::new();
        for screen in DITHER_SCREENS {
            assert!(ids.insert(screen.id));
            assert!(effect.set_choice("algorithm", screen.id));
            assert_eq!(effect.choice("algorithm"), screen.id);
            assert!(screen.kernel.iter().map(|tap| tap.2).sum::<f32>() <= 1.0 + f32::EPSILON);
        }
        assert!(DITHER_SCREENS.len() + F::DITHER_EFFECTS.len() >= 63);
    }

    #[test]
    fn bend_curves_lines_along_the_drawn_shape() {
        assert_eq!(bend_at(&[], 0.3), 0.0);
        let ramp = [[0.0, -1.0], [1.0, 1.0]];
        assert!((bend_at(&ramp, 0.5)).abs() < 1e-6 && (bend_at(&ramp, 0.75) - 0.5).abs() < 1e-6);
        assert!((bend_at(&ramp, 1.25) + 0.5).abs() < 1e-6, "repeats every 1.0");
        // Horizontal wave lines on a flat grey: bending changes which rows are ink, column by column.
        let render = |bend: Vec<[f32; 2]>, amount: f32| {
            let mut e = GalleryEffect::new(F::PaletteDither);
            e.values.insert("algorithm".into(), DITHER_SCREENS.iter().position(|s| s.id == "waveHorizontal").unwrap() as f32);
            e.values.insert("cellSize".into(), 1.0);
            e.values.insert("bendAmount".into(), amount);
            e.bend = bend;
            let r = photocraft_geom::Rect::new(0, 0, 64, 48);
            let mut win = Win { r, w: 64, h: 48, c: vec![[0.5; 3]; 64 * 48], opacity: None };
            let src = Image { rect: r, ch: 3, data: vec![0.5; 64 * 48 * 3] };
            quantize(&e, &mut win, &src, false, &Interrupt::NONE);
            win.c
        };
        let flat = render(vec![], 0.0);
        assert_eq!(flat, render(vec![[0.0, 1.0], [1.0, 1.0]], 0.0), "no amount, no change");
        let bent = render(vec![[0.0, -1.0], [0.5, 1.0], [1.0, -1.0]], 8.0);
        assert_ne!(flat, bent);
        let column = |c: &[Px], x: usize| (0..48).map(|y| c[y * 64 + x][0]).collect::<Vec<_>>();
        assert_ne!(column(&bent, 2), column(&bent, 32), "lines sit at different heights across the image");
    }
}
