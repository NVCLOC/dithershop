//! Light, sky and glitch generators for Dither Studio, all original.
//!
//! Lens Flare, Sky, Aurora and Particles generate light the way a flare tool's render layers do,
//! as stack effects, so they key, loop, take palettes and export like every other stage. Pixel
//! Sort, Pixelate, Posterize, Chromatic Aberration and Wave Displace add glitch and tone
//! variety. Positions are canvas fractions (`ctx.bounds`) or document coordinates, so tiles
//! agree; effects that read neighbours declare their reach.

use super::dither_effects::add_light;
use super::{F, GalleryEffect, Interrupt, Px, Win, hash01, lum, mix};
use crate::Ctx;

/// The filters this module owns.
pub(super) const FILTERS: &[F] =
    &[F::LensFlare, F::Sky, F::Aurora, F::Particles, F::PixelSort, F::Pixelate, F::Posterize, F::ChromaticAberration, F::WaveDisplace];

/// Light layers: they add light, so on a layer with transparency they raise its coverage, as
/// Glow does. Sky paints over (normal blend) or adds light.
pub(super) const LIGHTS: &[F] = &[F::LensFlare, F::Sky, F::Aurora, F::Particles];

const TAU: f32 = std::f32::consts::TAU;

pub(super) fn reach(e: &GalleryEffect) -> Option<i32> {
    Some(match e.filter {
        F::LensFlare | F::Sky | F::Aurora | F::Posterize => 0,
        F::Particles => particle_extent(e).ceil() as i32 + 1,
        F::PixelSort => e.get("length").clamp(4.0, 512.0) as i32 + 1,
        F::Pixelate => e.get("cellSize").clamp(2.0, 128.0) as i32 + 1,
        F::ChromaticAberration => e.get("amount").clamp(0.0, 40.0).ceil() as i32 + 1,
        F::WaveDisplace => (e.get("amplitude").clamp(0.0, 200.0) + e.get("split").clamp(0.0, 20.0)).ceil() as i32 + 1,
        _ => return None,
    })
}

pub(super) fn apply(e: &GalleryEffect, win: &mut Win, ctx: &Ctx, ctl: &Interrupt) -> bool {
    if !FILTERS.contains(&e.filter) {
        return false;
    }
    if win.w == 0 || win.h == 0 || win.c.len() < win.w * win.h {
        return true;
    }
    match e.filter {
        F::LensFlare => lens_flare(e, win, ctx, ctl),
        F::Sky => sky(e, win, ctx),
        F::Aurora => aurora(e, win, ctx, ctl),
        F::Particles => particles(e, win, ctl),
        F::PixelSort => pixel_sort(e, win),
        F::Pixelate => pixelate(e, win),
        F::Posterize => posterize(e, win),
        F::ChromaticAberration => chromatic(e, win, ctx),
        F::WaveDisplace => wave_displace(e, win),
        _ => {}
    }
    true
}

/// The reference area in document pixels: the selection or canvas, else the window.
fn canvas(win: &Win, ctx: &Ctx) -> (f32, f32, f32, f32) {
    let b = if ctx.bounds.is_empty() { win.r } else { ctx.bounds };
    (b.x0 as f32, b.y0 as f32, (b.width().max(1)) as f32, (b.height().max(1)) as f32)
}

/// A fully saturated colour for `hue` degrees.
fn hue(h: f32) -> Px {
    let h = h.rem_euclid(360.0) / 60.0;
    let x = 1.0 - (h % 2.0 - 1.0).abs();
    match h as u32 {
        0 => [1.0, x, 0.0],
        1 => [x, 1.0, 0.0],
        2 => [0.0, 1.0, x],
        3 => [0.0, x, 1.0],
        4 => [x, 0.0, 1.0],
        _ => [1.0, 0.0, x],
    }
}

/// Hue, saturation (0..1) and lightness (0..1) to RGB.
fn hsl(h: f32, s: f32, l: f32) -> Px {
    let pure = hue(h);
    let grey = [0.5, 0.5, 0.5];
    let c = mix(grey, pure, s.clamp(0.0, 1.0));
    let l = l.clamp(0.0, 1.0);
    if l < 0.5 { c.map(|v| v * l * 2.0) } else { mix(c, [1.0, 1.0, 1.0], (l - 0.5) * 2.0) }
}

fn palette_color(e: &GalleryEffect, i: usize) -> Option<Px> {
    let n = e.palette.len();
    (n > 0).then(|| e.palette[i % n].map(|v| f32::from(v) / 255.0))
}

/// A colour along the effect's palette at `t` (0..1), blended between neighbours.
fn palette_ramp(e: &GalleryEffect, t: f32) -> Option<Px> {
    let n = e.palette.len();
    if n < 2 {
        return None;
    }
    let x = t.clamp(0.0, 1.0) * (n - 1) as f32;
    let i = (x.floor() as usize).min(n - 2);
    let a = e.palette[i].map(|v| f32::from(v) / 255.0);
    let b = e.palette[i + 1].map(|v| f32::from(v) / 255.0);
    Some(mix(a, b, x - i as f32))
}

fn add(acc: &mut Px, c: Px, k: f32) {
    for (a, v) in acc.iter_mut().zip(c) {
        *a += v * k;
    }
}

/// Runs `f` over the rows of `c` (in parallel on native targets), with the matching row of
/// `opacity` when the window has one.
fn rows_with_alpha(c: &mut [Px], opacity: &mut Option<Vec<f32>>, w: usize, f: impl Fn(usize, &mut [Px], Option<&mut [f32]>) + Sync + Send) {
    match opacity {
        Some(o) => crate::photo_util::par_rows2(c, o, w, |y, row, alpha| f(y, row, Some(alpha))),
        None => crate::photo_util::par_rows(c, w, 1, |y, row| f(y, row, None)),
    }
}

// ---------------------------------------------------------------------------------------------
// Lens flare

struct Ghost {
    x: f32,
    y: f32,
    r: f32,
    color: Px,
    opacity: f32,
}

/// Lens Flare: a bright core, a soft bloom, a starburst of rays, an anamorphic streak, a
/// chromatic halo ring and a chain of ghosts on the line from the light through the canvas
/// centre, as real lenses reflect it. Screened over the image.
fn lens_flare(e: &GalleryEffect, win: &mut Win, ctx: &Ctx, ctl: &Interrupt) {
    let (bx, by, bw, bh) = canvas(win, ctx);
    let (cx, cy) = (bx + bw * e.get("x") / 100.0, by + bh * e.get("y") / 100.0);
    let size = e.get("size").clamp(10.0, 800.0);
    let bright = (e.get("brightness") / 100.0).max(0.0);
    let rays = e.get("rays").round().clamp(0.0, 32.0);
    let ray_len = size * e.get("rayLength").clamp(0.0, 200.0) / 100.0 * 1.6;
    let rotation = e.get("rotation").to_radians();
    let streak = e.get("streak").clamp(0.0, 200.0) / 100.0;
    let ghosts = e.get("ghosts").round().clamp(0.0, 12.0) as usize;
    let spread = e.get("ghostSpread").clamp(0.0, 200.0) / 100.0;
    let halo = e.get("halo").clamp(0.0, 200.0) / 100.0;
    let chroma = e.get("chroma").clamp(0.0, 100.0) / 100.0;
    let seed = e.get("seed").round().clamp(0.0, 65535.0) as u32;
    let base = mix([1.0, 1.0, 1.0], palette_color(e, 0).unwrap_or_else(|| hue(e.get("hue"))), (e.get("tint") / 100.0).clamp(0.0, 1.0));
    let (ox, oy) = (bx + bw / 2.0, by + bh / 2.0);
    let list: Vec<Ghost> = (0..ghosts)
        .map(|k| {
            let ki = k as i32;
            // Positions along the axis through the canvas centre: before, between and beyond it.
            let s = (-0.45 + 2.6 * (k as f32 + 0.5) / ghosts.max(1) as f32 + 0.25 * (hash01(ki, 0, 11, seed) - 0.5)) * spread;
            let color = palette_color(e, k + 1).unwrap_or_else(|| mix(base, hue(e.get("hue") + 40.0 * k as f32 + 90.0 * hash01(ki, 1, 12, seed)), 0.6));
            Ghost {
                x: cx + (ox - cx) * (1.0 + s),
                y: cy + (oy - cy) * (1.0 + s),
                r: size * (0.04 + 0.22 * hash01(ki, 2, 13, seed)),
                color,
                opacity: 0.08 + 0.16 * hash01(ki, 3, 14, seed),
            }
        })
        .collect();
    let mut light = vec![[0.0f32; 3]; win.c.len()];
    // Each term is skipped where it has faded below about 1e-5 (Gaussians beyond 3.5 widths, the
    // rays' exponential beyond 11.5 lengths), which is invisible even at 8× brightness and is
    // most of a large image.
    const GAUSS: f32 = 3.5;
    let core_w = size * 0.08;
    let bloom_w = size * 0.45;
    let streak_w = size * 0.012 + 0.6;
    let halo_w = size * 0.05 + 1.0;
    let halo_r = size * 1.1;
    let halo_reach = halo_r * chroma * 0.06 + halo_w * GAUSS;
    let ray_tint = mix([1.0, 1.0, 1.0], base, 0.35);
    let streak_tint = mix(base, [0.55, 0.75, 1.0], 0.6);
    let half_pi_per_ray = std::f32::consts::FRAC_PI_2 / rays.max(1.0);
    let (x0, y0, w) = (win.r.x0, win.r.y0, win.w);
    crate::photo_util::par_rows(&mut light, w, 1, |iy, row| {
        if ctl.cancelled() {
            return;
        }
        let py = (iy as i32 + y0) as f32 + 0.5;
        let dy = py - cy;
        for (ix, out) in row.iter_mut().enumerate() {
            let px = (ix as i32 + x0) as f32 + 0.5;
            let dx = px - cx;
            let d = (dx * dx + dy * dy).sqrt();
            let mut l = [0.0f32; 3];
            // Core and bloom.
            if d < core_w * GAUSS {
                add(&mut l, [1.0, 1.0, 1.0], (-(d / core_w).powi(2)).exp() * 1.2);
            }
            if d < bloom_w * GAUSS {
                add(&mut l, base, (-(d / bloom_w).powi(2)).exp() * 0.5);
            }
            // Starburst: thin rays, a second fainter set between them.
            if rays > 0.0 && ray_len > 0.0 && d < ray_len * 11.5 {
                let theta = dy.atan2(dx) + rotation;
                let main = (theta * rays / 2.0).cos().abs().powi(80);
                let minor = (theta * rays / 2.0 + half_pi_per_ray).cos().abs().powi(160) * 0.4;
                let fall = (-d / ray_len).exp() * (1.0 - (-(d / (size * 0.03 + 1.0)).powi(2)).exp() * 0.5);
                add(&mut l, ray_tint, (main + minor) * fall * 0.9);
            }
            // Anamorphic streak.
            if streak > 0.0 && dy.abs() < streak_w * GAUSS {
                let s = (-(dy / streak_w).powi(2)).exp() * (-dx.abs() / (size * streak * 3.0)).exp();
                add(&mut l, streak_tint, s * 0.9);
            }
            // Halo ring, each channel at a slightly different radius.
            if halo > 0.0 && (d - halo_r).abs() < halo_reach {
                for (ch, v) in l.iter_mut().enumerate() {
                    let r = halo_r * (1.0 + (ch as f32 - 1.0) * chroma * 0.06);
                    *v += (-((d - r) / halo_w).powi(2)).exp() * 0.22 * halo * base[ch].max(0.35);
                }
            }
            for g in &list {
                let (gx, gy) = (px - g.x, py - g.y);
                let gd = (gx * gx + gy * gy).sqrt();
                if gd > g.r * 1.6 + 4.0 {
                    continue;
                }
                for (ch, v) in l.iter_mut().enumerate() {
                    let r = g.r * (1.0 + (ch as f32 - 1.0) * chroma * 0.08);
                    let disc = ((r - gd) / (r * 0.18).max(1.0) + 0.5).clamp(0.0, 1.0);
                    let rim = (-((gd - r) / (r * 0.07 + 0.8)).powi(2)).exp();
                    *v += (disc * 0.6 + rim * 0.5) * g.opacity * g.color[ch];
                }
            }
            *out = l.map(|v| (v * bright).max(0.0));
        }
    });
    if ctl.cancelled() {
        return;
    }
    add_light(win, &light, false);
}

// ---------------------------------------------------------------------------------------------
// Sky

/// Sky: a gradient sky with a horizon haze, ground shade and sun, painted over the image (normal,
/// with Amount as opacity), screened, or multiplied. A palette, when given, is the gradient from
/// top to horizon.
fn sky(e: &GalleryEffect, win: &mut Win, ctx: &Ctx) {
    let (bx, by, bw, bh) = canvas(win, ctx);
    let horizon = (e.get("horizon") / 100.0).clamp(0.0, 1.0);
    let sat = (e.get("saturation") / 100.0).clamp(0.0, 1.0);
    let (top_h, bottom_h) = (e.get("topHue"), e.get("bottomHue"));
    let (sun_x, sun_y) = (bx + bw * e.get("sunX") / 100.0, by + bh * e.get("sunY") / 100.0);
    let sun = e.get("sunSize").clamp(0.0, 400.0);
    let haze = (e.get("haze") / 100.0).clamp(0.0, 1.0);
    let amount = (e.get("amount") / 100.0).clamp(0.0, 1.0);
    let blend = e.choice("blend");
    let top = hsl(top_h, sat, 0.18);
    let mid = hsl((top_h + bottom_h) / 2.0, sat * 0.8, 0.5);
    let low = hsl(bottom_h, sat, 0.76);
    let (x0, y0, w) = (win.r.x0, win.r.y0, win.w);
    let glow = hsl(bottom_h, 0.9, 0.65);
    rows_with_alpha(&mut win.c, &mut win.opacity, w, |iy, row, mut alpha| {
        let y = (iy as i32 + y0) as f32 + 0.5;
        let v = ((y - by) / bh).clamp(0.0, 1.0);
        let base = if v <= horizon {
            let t = if horizon > 0.0 { v / horizon } else { 1.0 };
            palette_ramp(e, t).unwrap_or_else(|| if t < 0.6 { mix(top, mid, t / 0.6) } else { mix(mid, low, (t - 0.6) / 0.4) })
        } else {
            let ground = palette_ramp(e, 1.0).unwrap_or(low).map(|c| c * 0.35);
            mix(palette_ramp(e, 1.0).unwrap_or(low), ground, ((v - horizon) / (1.0 - horizon).max(0.01) * 3.0).min(1.0))
        };
        let haze_k = haze * 0.45 * (-((v - horizon) / 0.07).powi(2)).exp();
        for (ix, pixel) in row.iter_mut().enumerate() {
            let px = (ix as i32 + x0) as f32 + 0.5;
            let mut c = base;
            add(&mut c, [1.0, 0.96, 0.9], haze_k);
            if sun > 0.0 {
                let d = ((px - sun_x).powi(2) + (y - sun_y).powi(2)).sqrt();
                let disc = ((sun - d) / (sun * 0.06).max(1.0) + 0.5).clamp(0.0, 1.0);
                add(&mut c, [1.0, 0.95, 0.8], disc);
                add(&mut c, glow, (-(d / (sun * 4.0)).powi(2)).exp() * 0.55);
            }
            let c = c.map(|x| x.clamp(0.0, 1.0));
            match blend {
                "screen" => *pixel = std::array::from_fn(|k| 1.0 - (1.0 - pixel[k]) * (1.0 - c[k] * amount)),
                "multiply" => *pixel = std::array::from_fn(|k| pixel[k] * (1.0 - amount + amount * c[k])),
                _ => {
                    let slot = alpha.as_deref_mut().and_then(|o| o.get_mut(ix));
                    let a = slot.as_deref().copied().unwrap_or(1.0);
                    // On a layer with transparency the sky paints under nothing: it fills empty
                    // pixels at Amount and mixes over painted ones.
                    let out = a + (1.0 - a) * amount;
                    if out > 0.0 {
                        let over = amount * a + (1.0 - a) * amount;
                        *pixel = mix(*pixel, c, (over / out).clamp(0.0, 1.0));
                    }
                    if let Some(alpha) = slot {
                        *alpha = out;
                    }
                }
            }
        }
    });
}

// ---------------------------------------------------------------------------------------------
// Aurora

/// Aurora: glowing curtains whose lower edge waves across the canvas, rising and fading upward
/// with vertical striations, coloured from one hue to another (or along the palette). Screened.
fn aurora(e: &GalleryEffect, win: &mut Win, ctx: &Ctx, ctl: &Interrupt) {
    let (bx, by, bw, bh) = canvas(win, ctx);
    let base = by + bh * e.get("height").clamp(0.0, 100.0) / 100.0;
    let rise = (bh * e.get("spread").clamp(1.0, 100.0) / 100.0).max(1.0);
    let waves = e.get("waves").round().clamp(1.0, 12.0) as i32;
    let phase = e.get("phase").to_radians();
    let intensity = e.get("intensity").max(0.0) / 100.0;
    let striation = (e.get("rays") / 100.0).clamp(0.0, 1.0);
    let seed = e.get("seed").round().clamp(0.0, 65535.0) as u32;
    let (c1, c2) = (hsl(e.get("hue"), 0.95, 0.55), hsl(e.get("hue2"), 0.9, 0.6));
    // The curtain's lower edge and striation per column, then the rows in parallel.
    let columns: Vec<(f32, f32)> = (0..win.w)
        .map(|ix| {
            let x = (ix as i32 + win.r.x0) as f32 + 0.5;
            let u = (x - bx) / bw;
            let mut edge = base;
            for i in 1..=waves {
                let f = i as f32;
                edge += bh * 0.07 / f * (u * TAU * (0.6 + 0.7 * f) + phase * (1.0 + 0.3 * f) + TAU * hash01(i, 0, 21, seed)).sin();
            }
            let stripes =
                1.0 - striation * (0.5 - 0.5 * (x * 0.09 + 3.0 * (x * 0.013 + phase).sin()).sin()) * (0.6 + 0.4 * hash01((x / 3.0) as i32, 0, 22, seed));
            (edge, stripes)
        })
        .collect();
    let mut light = vec![[0.0f32; 3]; win.c.len()];
    let y0 = win.r.y0;
    let below = bh * 0.008 + 2.0;
    crate::photo_util::par_rows(&mut light, win.w, 1, |iy, row| {
        if ctl.cancelled() {
            return;
        }
        let y = (iy as i32 + y0) as f32 + 0.5;
        for (out, (edge, stripes)) in row.iter_mut().zip(&columns) {
            let (v, t) = if y <= *edge {
                let t = (edge - y) / rise;
                ((-t * 3.0).exp(), t)
            } else {
                ((-((y - edge) / below).powi(2)).exp(), 0.0)
            };
            let color = palette_ramp(e, (t * 1.2).min(1.0)).unwrap_or_else(|| mix(c1, c2, (t * 1.2).min(1.0)));
            *out = color.map(|c| c * v * stripes * intensity * 0.7);
        }
    });
    if ctl.cancelled() {
        return;
    }
    add_light(win, &light, false);
}

// ---------------------------------------------------------------------------------------------
// Particles

fn particle_extent(e: &GalleryEffect) -> f32 {
    let size = e.get("size").clamp(1.0, 60.0);
    match e.choice("kind") {
        "sparkle" | "stars" => size * 6.0 + 2.0,
        _ => size * 1.8 + 2.0,
    }
}

/// How much light a particle of radius `r` gives at offset (dx, dy).
fn particle_shape(kind: &str, dx: f32, dy: f32, r: f32, star: bool) -> f32 {
    let d = (dx * dx + dy * dy).sqrt();
    let arms = |w: f32| ((-dx.abs() / (r * 2.5)).exp() * (-(dy / w).powi(2)).exp()) + ((-dy.abs() / (r * 2.5)).exp() * (-(dx / w).powi(2)).exp());
    match kind {
        "sparkle" => (-(d / (r * 0.6)).powi(2)).exp() + arms(r * 0.12 + 0.3) * 0.8,
        "bokeh" => ((r - d) / (r * 0.12).max(0.7) + 0.5).clamp(0.0, 1.0) * 0.35 + (-((d - r * 0.9) / (r * 0.1 + 0.5)).powi(2)).exp() * 0.45,
        "snow" => (-(d / r).powi(2)).exp() * 0.8,
        "dust" => (-(d / (r * 0.5)).powi(2)).exp() * 0.35,
        // Stars: points, a few with small crosses.
        _ => (-(d / (r * 0.35)).powi(2)).exp() + if star { arms(r * 0.08 + 0.25) * 0.5 } else { 0.0 },
    }
}

/// Particles: seeded sparkles, bokeh, snow, dust or stars on a document-space grid (so tiles
/// agree), independent of the image. Screened.
fn particles(e: &GalleryEffect, win: &mut Win, ctl: &Interrupt) {
    let kind = e.choice("kind");
    let density = (e.get("density") / 100.0).clamp(0.0, 1.0);
    let spacing = e.get("spacing").clamp(8.0, 200.0);
    let size = e.get("size").clamp(1.0, 60.0);
    let variation = (e.get("variation") / 100.0).clamp(0.0, 1.0);
    let bright = e.get("brightness").max(0.0) / 100.0;
    let tint = (e.get("tint") / 100.0).clamp(0.0, 1.0);
    let seed = e.get("seed").round().clamp(0.0, 65535.0) as u32;
    if density <= 0.0 {
        return;
    }
    let extent = particle_extent(e);
    // The whole field shifted (Motion's drift moves it a whole cell per loop, so loops are seamless).
    let (ox, oy) = (e.get("offsetX").clamp(-2000.0, 2000.0), e.get("offsetY").clamp(-2000.0, 2000.0));
    let (cx0, cx1) = (((win.r.x0 as f32 - ox - extent) / spacing).floor() as i32, ((win.r.x1 as f32 - ox + extent) / spacing).ceil() as i32);
    let (cy0, cy1) = (((win.r.y0 as f32 - oy - extent) / spacing).floor() as i32, ((win.r.y1 as f32 - oy + extent) / spacing).ceil() as i32);
    if i64::from(cx1 - cx0).saturating_mul(i64::from(cy1 - cy0)) > 2_000_000 {
        return;
    }
    let mut light = vec![[0.0f32; 3]; win.c.len()];
    for cy in cy0..cy1 {
        if ctl.cancelled() {
            return;
        }
        for cx in cx0..cx1 {
            if hash01(cx, cy, 31, seed) >= density {
                continue;
            }
            let px = (cx as f32 + hash01(cx, cy, 32, seed)) * spacing + ox;
            let py = (cy as f32 + hash01(cx, cy, 33, seed)) * spacing + oy;
            let r = size * (1.0 - 0.75 * variation * hash01(cx, cy, 34, seed));
            let star = hash01(cx, cy, 35, seed) > 0.85;
            let ink = palette_color(e, (hash01(cx, cy, 36, seed) * 16.0) as usize)
                .unwrap_or_else(|| mix([1.0, 1.0, 1.0], hue(e.get("hue") + 30.0 * (hash01(cx, cy, 37, seed) - 0.5)), tint));
            let k = bright * (0.5 + 0.5 * hash01(cx, cy, 38, seed));
            let reach = if matches!(kind, "sparkle" | "stars") { r * 6.0 + 2.0 } else { r * 1.8 + 2.0 };
            let (lx0, lx1) = (((px - reach).floor() as i32 - win.r.x0).max(0), ((px + reach).ceil() as i32 - win.r.x0).min(win.w as i32));
            let (ly0, ly1) = (((py - reach).floor() as i32 - win.r.y0).max(0), ((py + reach).ceil() as i32 - win.r.y0).min(win.h as i32));
            for ly in ly0..ly1 {
                for lx in lx0..lx1 {
                    let (dx, dy) = ((lx + win.r.x0) as f32 + 0.5 - px, (ly + win.r.y0) as f32 + 0.5 - py);
                    let amount = particle_shape(kind, dx, dy, r, star) * k;
                    if amount <= 0.002 {
                        continue;
                    }
                    if let Some(acc) = light.get_mut(ly as usize * win.w + lx as usize) {
                        add(acc, ink, amount);
                    }
                }
            }
        }
    }
    add_light(win, &light, false);
}

// ---------------------------------------------------------------------------------------------
// Glitch and tone

/// Pixel Sort: inside document-aligned segments along rows (or columns), runs of pixels past the
/// threshold are sorted by brightness. Segments wholly inside the window are sorted; the margin
/// (the reach) holds every segment that touches the output.
fn pixel_sort(e: &GalleryEffect, win: &mut Win) {
    let threshold = (e.get("threshold") / 100.0).clamp(0.0, 1.0);
    let length = e.get("length").clamp(4.0, 512.0) as i32;
    let vertical = e.choice("direction") == "vertical";
    let dark = e.choice("order") == "dark";
    let strength = (e.get("strength") / 100.0).clamp(0.0, 1.0);
    let (w, h) = (win.w, win.h);
    let original = win.c.clone();
    let (lines, along, origin) = if vertical { (w, h, win.r.y0) } else { (h, w, win.r.x0) };
    let index = |line: usize, pos: usize| if vertical { pos * w + line } else { line * w + pos };
    for line in 0..lines {
        // First segment start at or after the window's start, in document coordinates.
        let first = (origin.div_euclid(length) + i32::from(origin.rem_euclid(length) != 0)) * length - origin;
        let mut start = first.max(0) as usize;
        while start + length as usize <= along {
            let end = start + length as usize;
            let mut pos = start;
            while pos < end {
                let keep = |p: usize| {
                    let l = lum(&original[index(line, p)]);
                    if dark { l <= threshold } else { l >= threshold }
                };
                if !keep(pos) {
                    pos += 1;
                    continue;
                }
                let run_start = pos;
                while pos < end && keep(pos) {
                    pos += 1;
                }
                let mut run: Vec<(Px, Option<f32>)> =
                    (run_start..pos).map(|p| (original[index(line, p)], win.opacity.as_ref().and_then(|o| o.get(index(line, p)).copied()))).collect();
                run.sort_by(|a, b| lum(&a.0).total_cmp(&lum(&b.0)));
                for (k, (c, a)) in run.into_iter().enumerate() {
                    let i = index(line, run_start + k);
                    if let Some(px) = win.c.get_mut(i) {
                        *px = mix(original[i], c, strength);
                    }
                    if let (Some(a), Some(o)) = (a, win.opacity.as_mut().and_then(|o| o.get_mut(i))) {
                        *o = *o + (a - *o) * strength;
                    }
                }
            }
            start = end;
        }
    }
}

/// Pixelate: every document-aligned square cell takes its average colour (and coverage).
fn pixelate(e: &GalleryEffect, win: &mut Win) {
    let cell = e.get("cellSize").clamp(2.0, 128.0) as i32;
    let amount = (e.get("mix") / 100.0).clamp(0.0, 1.0);
    let (w, h) = (win.w as i32, win.h as i32);
    let first = |o: i32| (o.div_euclid(cell) + i32::from(o.rem_euclid(cell) != 0)) * cell - o;
    let mut y = first(win.r.y0).max(0);
    while y + cell <= h {
        let mut x = first(win.r.x0).max(0);
        while x + cell <= w {
            let mut sum = [0.0f32; 3];
            let mut alpha = 0.0f32;
            let n = (cell * cell) as f32;
            for yy in y..y + cell {
                for xx in x..x + cell {
                    let i = (yy * w + xx) as usize;
                    add(&mut sum, win.c[i], 1.0);
                    alpha += win.opacity.as_ref().and_then(|o| o.get(i)).copied().unwrap_or(1.0);
                }
            }
            let avg = sum.map(|v| v / n);
            for yy in y..y + cell {
                for xx in x..x + cell {
                    let i = (yy * w + xx) as usize;
                    win.c[i] = mix(win.c[i], avg, amount);
                    if let Some(o) = win.opacity.as_mut().and_then(|o| o.get_mut(i)) {
                        *o += (alpha / n - *o) * amount;
                    }
                }
            }
            x += cell;
        }
        y += cell;
    }
}

/// Posterize: each channel rounded to a few levels.
fn posterize(e: &GalleryEffect, win: &mut Win) {
    let levels = e.get("levels").round().clamp(2.0, 32.0) - 1.0;
    let strength = (e.get("strength") / 100.0).clamp(0.0, 1.0);
    crate::photo_util::par_rows(&mut win.c, win.w, 1, |_, row| {
        for px in row {
            let p = px.map(|v| (v.clamp(0.0, 1.0) * levels).round() / levels);
            *px = mix(*px, p, strength);
        }
    });
}

fn sample(src: &[Px], w: usize, h: usize, x: f32, y: f32) -> Px {
    let xi = (x.round() as i64).clamp(0, w as i64 - 1) as usize;
    let yi = (y.round() as i64).clamp(0, h as i64 - 1) as usize;
    src.get(yi * w + xi).copied().unwrap_or_default()
}

/// Chromatic Aberration: red pushed outward and blue inward from a centre, growing toward the
/// edges, as a cheap lens does.
fn chromatic(e: &GalleryEffect, win: &mut Win, ctx: &Ctx) {
    let (bx, by, bw, bh) = canvas(win, ctx);
    let amount = e.get("amount").clamp(0.0, 40.0);
    let falloff = 1.0 + e.get("falloff").clamp(0.0, 100.0) / 50.0;
    let (cx, cy) = (bx + bw * e.get("x") / 100.0, by + bh * e.get("y") / 100.0);
    let rmax = (bw * bw + bh * bh).sqrt() / 2.0;
    let original = win.c.clone();
    let (x0, y0, w, h) = (win.r.x0, win.r.y0, win.w, win.h);
    crate::photo_util::par_rows(&mut win.c, w, 1, |iy, row| {
        let py = (iy as i32 + y0) as f32 + 0.5 - cy;
        for (ix, out) in row.iter_mut().enumerate() {
            let px = (ix as i32 + x0) as f32 + 0.5 - cx;
            let d = (px * px + py * py).sqrt();
            if d <= 0.0 {
                continue;
            }
            let shift = amount * (d / rmax).min(1.5).powf(falloff);
            let (ux, uy) = (px / d * shift, py / d * shift);
            out[0] = sample(&original, w, h, ix as f32 + ux, iy as f32 + uy)[0];
            out[2] = sample(&original, w, h, ix as f32 - ux, iy as f32 - uy)[2];
        }
    });
}

/// Wave Displace: rows (or columns) shifted along a sine wave, with an optional per-channel
/// split for a broken-signal look.
fn wave_displace(e: &GalleryEffect, win: &mut Win) {
    let amp = e.get("amplitude").clamp(0.0, 200.0);
    let wavelength = e.get("wavelength").clamp(4.0, 800.0);
    let phase = e.get("phase").to_radians();
    let split = e.get("split").clamp(0.0, 20.0);
    let vertical = e.choice("direction") == "vertical";
    let original = win.c.clone();
    let alpha = win.opacity.clone();
    let (x0, y0, w, h) = (win.r.x0, win.r.y0, win.w, win.h);
    rows_with_alpha(&mut win.c, &mut win.opacity, w, |iy, row, mut coverage| {
        for (ix, out) in row.iter_mut().enumerate() {
            let t = if vertical { (ix as i32 + x0) as f32 } else { (iy as i32 + y0) as f32 };
            let s = amp * (t / wavelength * TAU + phase).sin();
            let at = |o: f32| if vertical { (ix as f32, iy as f32 - s - o) } else { (ix as f32 - s - o, iy as f32) };
            let (gx, gy) = at(0.0);
            let g = sample(&original, w, h, gx, gy);
            let (rx, ry) = at(split);
            let (qx, qy) = at(-split);
            *out = [sample(&original, w, h, rx, ry)[0], g[1], sample(&original, w, h, qx, qy)[2]];
            if let (Some(a), Some(o)) = (alpha.as_ref(), coverage.as_deref_mut()) {
                let xi = (gx.round() as i64).clamp(0, w as i64 - 1) as usize;
                let yi = (gy.round() as i64).clamp(0, h as i64 - 1) as usize;
                if let (Some(src), Some(dst)) = (a.get(yi * w + xi), o.get_mut(ix)) {
                    *dst = *src;
                }
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use photocraft_geom::Rect;

    fn window(w: usize, h: usize, x0: i32, f: impl Fn(i32, i32) -> f32) -> Win {
        let r = Rect::new(x0, 0, x0 + w as i32, h as i32);
        let c = (0..w * h).map(|i| [f(x0 + (i % w) as i32, (i / w) as i32); 3]).collect();
        Win { r, w, h, c, opacity: None }
    }

    fn effect(f: F, values: &[(&str, f32)]) -> GalleryEffect {
        let mut e = GalleryEffect::new(f);
        for (k, v) in values {
            e.values.insert((*k).to_string(), *v);
        }
        e
    }

    fn ctx(w: i32, h: i32) -> Ctx {
        Ctx { bounds: Rect::new(0, 0, w, h), mode: photocraft_color::ColorMode::Rgb, alpha: false }
    }

    /// A busy test image: neighbouring pixels jump around, so a sort always moves something.
    fn gradient(x: i32, y: i32) -> f32 {
        ((x * 53 + y * 17).rem_euclid(29)) as f32 / 28.0
    }

    /// Timing on a 24 MP image, one window on one thread (the app splits it into tiles across
    /// threads): `cargo test --release -p photocraft-algo --lib light_fx::tests::timing_24mp -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn timing_24mp() {
        let (w, h) = (6000usize, 4000usize);
        let c = ctx(w as i32, h as i32);
        for f in FILTERS {
            let e = GalleryEffect::new(*f);
            let mut win = window(w, h, 0, gradient);
            let t = std::time::Instant::now();
            apply(&e, &mut win, &c, &Interrupt::NONE);
            println!("{f:?}: {} ms", t.elapsed().as_millis());
        }
    }

    #[test]
    fn every_new_effect_agrees_across_tiles() {
        let (w, h) = (192usize, 48usize);
        for f in FILTERS {
            let e = effect(*f, &[("x", 40.0), ("y", 50.0), ("size", 40.0), ("length", 24.0), ("cellSize", 8.0), ("spacing", 16.0), ("density", 80.0)]);
            let c = ctx(w as i32, h as i32);
            let mut whole = window(w, h, 0, gradient);
            assert!(apply(&e, &mut whole, &c, &Interrupt::NONE), "{f:?} is handled here");
            // The right half alone, with the reach as margin, matches the whole image.
            let reach = reach(&e).unwrap_or(0).max(0) as usize;
            let start = 96 - reach.min(96);
            let mut half = window(w - start, h, start as i32, gradient);
            apply(&e, &mut half, &c, &Interrupt::NONE);
            for y in 0..h {
                for x in 96..w {
                    let a = whole.c[y * w + x];
                    let b = half.c[y * half.w + (x - start)];
                    assert!(a.iter().zip(b).all(|(p, q)| (p - q).abs() < 1e-4), "{f:?} ({x},{y}): {a:?} vs {b:?}");
                }
            }
        }
    }

    #[test]
    fn lights_brighten_and_glitches_change_the_image() {
        let c = ctx(96, 48);
        for f in FILTERS {
            let mut win = window(96, 48, 0, gradient);
            let before = win.c.clone();
            apply(
                &effect(
                    *f,
                    &[
                        ("x", 50.0),
                        ("y", 50.0),
                        ("cellSize", 8.0),
                        ("amount", 12.0),
                        ("amplitude", 10.0),
                        ("density", 100.0),
                        ("spacing", 12.0),
                        ("length", 24.0),
                    ],
                ),
                &mut win,
                &c,
                &Interrupt::NONE,
            );
            assert!(win.c != before, "{f:?} did nothing");
            assert!(win.c.iter().flatten().all(|v| v.is_finite()), "{f:?}");
        }
        // The flare's core is bright white where the light sits.
        let mut dark = window(96, 48, 0, |_, _| 0.0);
        apply(&effect(F::LensFlare, &[("x", 50.0), ("y", 50.0), ("size", 40.0)]), &mut dark, &c, &Interrupt::NONE);
        assert!(dark.c[24 * 96 + 48].iter().all(|v| *v > 0.9));
    }

    #[test]
    fn lights_cover_empty_pixels_and_extreme_values_stay_safe() {
        let c = ctx(64, 32);
        for f in LIGHTS {
            let mut win = window(64, 32, 0, |_, _| 0.0);
            win.opacity = Some(vec![0.0; 64 * 32]);
            apply(&effect(*f, &[("x", 50.0), ("y", 50.0), ("density", 100.0), ("spacing", 8.0)]), &mut win, &c, &Interrupt::NONE);
            assert!(win.opacity.as_ref().is_some_and(|o| o.iter().any(|a| *a > 0.05)), "{f:?} shows on a transparent layer");
        }
        for f in FILTERS {
            for v in [f32::NAN, f32::INFINITY, -1e9, 1e9] {
                let mut e = GalleryEffect::new(*f);
                for p in f.params() {
                    e.values.insert(p.key.to_string(), v);
                }
                let e = e.clamped();
                let mut win = window(32, 16, 0, gradient);
                apply(&e, &mut win, &ctx(32, 16), &Interrupt::NONE);
                let _ = reach(&e);
            }
        }
        // An empty window and an empty canvas are no-ops, not crashes.
        let mut empty = Win { r: Rect::new(0, 0, 0, 0), w: 0, h: 0, c: vec![], opacity: None };
        assert!(apply(&GalleryEffect::new(F::LensFlare), &mut empty, &ctx(0, 0), &Interrupt::NONE));
        let mut win = window(16, 16, 0, gradient);
        apply(&GalleryEffect::new(F::Sky), &mut win, &ctx(0, 0), &Interrupt::NONE);
    }
}
