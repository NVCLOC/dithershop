//! Original signal and print treatments for Dither Studio.

use super::{F, GalleryEffect, Interrupt, Px, Win, blur1, blur3, gs, hash01, lum, mix, unsharp};

pub(super) fn reach(effect: &GalleryEffect) -> Option<i32> {
    Some(match effect.filter {
        F::BlockCompression => 7,
        F::Bloom | F::CharacterGlow | F::SoftFocus | F::DetailBoost | F::InkBleed => gs(effect.get("radius")),
        // The widest octave blurs at radius × 2^(octaves − 1).
        F::Glow => gs(effect.get("radius") * 2f32.powi(effect.get("octaves").round().clamp(1.0, 3.0) as i32 - 1)),
        F::LightOrbs => orb_reach(effect).ceil() as i32 + 1,
        F::SignalTear => effect.get("distance").ceil() as i32 + 1,
        _ => return None,
    })
}

pub(super) fn apply(effect: &GalleryEffect, win: &mut Win, ctl: &Interrupt) -> bool {
    if win.w == 0 || win.h == 0 {
        return reach(effect).is_some();
    }
    let radius = effect.get("radius");
    let strength = effect.get("strength") / 100.0;
    match effect.filter {
        F::BlockCompression => block_compression(win, strength, ctl),
        F::Glow => glow(effect, win),
        F::LightOrbs => light_orbs(effect, win, ctl),
        F::SoftFocus => blur3(&mut win.c, win.w, win.h, radius),
        F::DetailBoost => unsharp(win, radius, strength),
        F::CharacterGlow => {
            let mut glow = win.opacity.clone().unwrap_or_else(|| win.lum());
            blur1(&mut glow, win.w, win.h, radius);
            let ink = effect.foreground;
            for (index, (pixel, glow)) in win.c.iter_mut().zip(glow).enumerate() {
                let intensity = (glow * strength).clamp(0.0, 1.0);
                if let Some(alpha) = win.opacity.as_mut().and_then(|opacity| opacity.get_mut(index)) {
                    let halo = (1.0 - *alpha) * intensity;
                    let combined = *alpha + halo;
                    if combined > 0.0 {
                        *pixel = mix(*pixel, [ink[0], ink[1], ink[2]], halo / combined);
                    }
                    *alpha = combined;
                } else {
                    *pixel = mix(*pixel, [ink[0], ink[1], ink[2]], intensity);
                }
            }
        }
        F::Bloom => {
            let cutoff = effect.get("threshold") / 100.0;
            let mut light: Vec<Px> = (0..win.c.len()).map(|i| premultiplied(win, i).map(|v| (v - cutoff).max(0.0))).collect();
            blur3(&mut light, win.w, win.h, radius);
            for l in &mut light {
                *l = l.map(|v| v * strength);
            }
            add_light(win, &light, false);
        }
        F::InkBleed => {
            let ink = effect.filter == F::InkBleed;
            let cutoff = effect.get("threshold") / 100.0;
            let mut mask: Vec<_> = win.c.iter().map(|rgb| if ink { rgb.map(|v| (cutoff - v).max(0.0)) } else { rgb.map(|v| (v - cutoff).max(0.0)) }).collect();
            blur3(&mut mask, win.w, win.h, radius);
            for (pixel, blur) in win.c.iter_mut().zip(mask) {
                for (v, b) in pixel.iter_mut().zip(blur) {
                    *v = if ink { *v * (1.0 - b * strength) } else { *v + (1.0 - *v) * b * strength };
                }
            }
        }
        F::SignalTear => {
            let spacing = effect.get("spacing").round().max(1.0) as i32;
            let seed = effect.get("seed").round() as u32;
            let distance = effect.get("distance");
            win.c = win
                .c
                .iter()
                .enumerate()
                .map(|(i, &pixel)| {
                    let (x, y) = win.xy(i);
                    let band = y.div_euclid(spacing);
                    let shift = (hash01(0, band, 0, seed) * 2.0 - 1.0) * distance;
                    mix(pixel, win.sample(x as f32 + 0.5 + shift, y as f32 + 0.5), strength)
                })
                .collect();
        }
        _ => return false,
    }
    true
}

fn block_compression(win: &mut Win, amount: f32, ctl: &Interrupt) {
    if amount <= 0.0 || win.w == 0 || win.h == 0 {
        return;
    }
    // Separable 8×8 cosine transform. Quantize progressively more at high frequencies.
    let basis: [[f32; 8]; 8] = std::array::from_fn(|u| {
        std::array::from_fn(|x| {
            let scale = if u == 0 { 1.0 / 8.0f32.sqrt() } else { 0.5 };
            scale * (std::f32::consts::PI * (2 * x + 1) as f32 * u as f32 / 16.0).cos()
        })
    });
    let (left, top) = (win.r.x0, win.r.y0);
    for by in (top.div_euclid(8) * 8..win.r.y1).step_by(8) {
        if ctl.cancelled() {
            return;
        }
        for bx in (left.div_euclid(8) * 8..win.r.x1).step_by(8) {
            let source: [[f32; 8]; 8] = std::array::from_fn(|y| std::array::from_fn(|x| lum(&win.at(bx + x as i32, by + y as i32))));
            let horizontal: [[f32; 8]; 8] = std::array::from_fn(|y| std::array::from_fn(|u| source[y].iter().zip(basis[u]).map(|(v, b)| v * b).sum()));
            let coefficients: [[f32; 8]; 8] = std::array::from_fn(|v| {
                std::array::from_fn(|u| {
                    let value: f32 = horizontal.iter().zip(basis[v]).map(|(row, b)| row[u] * b).sum();
                    let step = amount * (0.04 + 0.035 * (u + v) as f32);
                    (value / step).round() * step
                })
            });
            let vertical: [[f32; 8]; 8] = std::array::from_fn(|y| std::array::from_fn(|u| coefficients.iter().zip(basis).map(|(row, b)| row[u] * b[y]).sum()));
            for (y, row) in vertical.iter().enumerate() {
                for x in 0..8 {
                    let (sx, sy) = (bx + x as i32, by + y as i32);
                    if sx < left || sy < top || sx >= win.r.x1 || sy >= win.r.y1 {
                        continue;
                    }
                    let decoded: f32 = row.iter().zip(basis).map(|(v, b)| v * b[x]).sum();
                    let i = (sy - top) as usize * win.w + (sx - left) as usize;
                    if let Some(pixel) = win.c.get_mut(i) {
                        *pixel = pixel.map(|value| (value + decoded - source[y][x]).clamp(0.0, 1.0));
                    }
                }
            }
        }
    }
}

/// A fully saturated colour at `hue` degrees.
fn hue_rgb(hue: f32) -> Px {
    let h = hue.rem_euclid(360.0) / 60.0;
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

/// Glow: the bright parts, softly thresholded, blurred at one to three octaves (each twice as wide
/// and half as strong, the stacked halo of a camera bloom), tinted, then screened or added back.
fn glow(e: &GalleryEffect, win: &mut Win) {
    let threshold = (e.get("threshold") / 100.0).clamp(0.0, 0.99);
    let radius = e.get("radius").max(0.5);
    let strength = e.get("strength") / 100.0;
    let octaves = e.get("octaves").round().clamp(1.0, 3.0) as i32;
    let tint = (e.get("tint") / 100.0).clamp(0.0, 1.0);
    let colour = hue_rgb(e.get("hue"));
    let add = e.choice("blend") == "add";
    let bright: Vec<Px> = (0..win.c.len())
        .map(|i| premultiplied(win, i))
        .map(|p| {
            let l = lum(&p);
            let t = ((l - threshold) / (1.0 - threshold)).clamp(0.0, 1.0);
            let w = t * t * (3.0 - 2.0 * t);
            mix(p, colour.map(|c| c * l.max(0.35)), tint).map(|v| v.max(0.0) * w)
        })
        .collect();
    let mut light = vec![[0.0f32; 3]; bright.len()];
    let mut total = 0.0;
    for octave in 0..octaves {
        let weight = 0.5f32.powi(octave);
        let mut layer = bright.clone();
        blur3(&mut layer, win.w, win.h, radius * 2f32.powi(octave));
        for (acc, b) in light.iter_mut().zip(layer) {
            for (a, v) in acc.iter_mut().zip(b) {
                *a += v * weight;
            }
        }
        total += weight;
    }
    for l in &mut light {
        *l = l.map(|g| (g / total * strength).max(0.0));
    }
    add_light(win, &light, add);
}

/// Pixel `i` as light it gives off: its colour times its coverage on a layer with transparency.
fn premultiplied(win: &Win, i: usize) -> Px {
    let c = win.c.get(i).copied().unwrap_or_default();
    match win.opacity.as_ref().and_then(|o| o.get(i)) {
        Some(a) => c.map(|v| v * a.clamp(0.0, 1.0)),
        None => c,
    }
}

/// Lays `light` over the window: screened (or added) onto the colour. On a layer with
/// transparency the light also raises coverage, so a glow shows over empty pixels; on an opaque
/// pixel this is exactly the plain screen or add.
pub(super) fn add_light(win: &mut Win, light: &[Px], add: bool) {
    let blend = |base: f32, l: f32| if add { base + l } else { 1.0 - (1.0 - base) * (1.0 - l.min(1.0)) };
    match win.opacity.as_mut() {
        None => {
            for (pixel, l) in win.c.iter_mut().zip(light) {
                for (v, g) in pixel.iter_mut().zip(l) {
                    *v = blend(*v, *g);
                }
            }
        }
        Some(opacity) => {
            for ((pixel, l), alpha) in win.c.iter_mut().zip(light).zip(opacity.iter_mut()) {
                let a = alpha.clamp(0.0, 1.0);
                let la = l.iter().fold(0.0f32, |m, v| m.max(*v)).clamp(0.0, 1.0);
                let out = a + (1.0 - a) * la;
                if out <= 0.0 {
                    continue;
                }
                for (v, g) in pixel.iter_mut().zip(l) {
                    *v = blend(*v * a, *g) / out;
                }
                *alpha = out;
            }
        }
    }
}

/// How far one Light Orb reaches: its largest core plus the visible part of its halo.
fn orb_reach(e: &GalleryEffect) -> f32 {
    let size = e.get("size").clamp(1.0, 80.0);
    size + size * e.get("spread").clamp(1.0, 8.0) * 2.5
}

/// Light Orbs: glowing orbs scattered over the image on a seeded grid. An orb appears where its
/// grid cell rolls under the density and the image is brighter than the threshold there, takes
/// that spot's colour (pulled toward the tint) and is screened over the image. Orb positions are
/// in document coordinates, so tiles agree.
fn light_orbs(e: &GalleryEffect, win: &mut Win, ctl: &Interrupt) {
    let density = (e.get("density") / 100.0).clamp(0.0, 1.0);
    let spacing = e.get("spacing").clamp(16.0, 400.0);
    let size = e.get("size").clamp(1.0, 80.0);
    let variation = (e.get("variation") / 100.0).clamp(0.0, 1.0);
    let glow = e.get("glow") / 100.0;
    let spread = e.get("spread").clamp(1.0, 8.0);
    let threshold = e.get("threshold") / 100.0;
    let tint = (e.get("tint") / 100.0).clamp(0.0, 1.0);
    let colour = hue_rgb(e.get("hue"));
    let seed = e.get("seed").round().clamp(0.0, 65535.0) as u32;
    if density <= 0.0 {
        return;
    }
    let reach = orb_reach(e);
    let (x0, y0) = (win.r.x0 as f32 - reach, win.r.y0 as f32 - reach);
    let (x1, y1) = (win.r.x1 as f32 + reach, win.r.y1 as f32 + reach);
    let (cx0, cx1) = ((x0 / spacing).floor() as i32, (x1 / spacing).ceil() as i32);
    let (cy0, cy1) = ((y0 / spacing).floor() as i32, (y1 / spacing).ceil() as i32);
    // A 40-megapixel image at the smallest spacing is under 160,000 cells.
    if i64::from(cx1 - cx0).saturating_mul(i64::from(cy1 - cy0)) > 400_000 {
        return;
    }
    let mut light = vec![[0.0f32; 3]; win.c.len()];
    for cy in cy0..cy1 {
        if ctl.cancelled() {
            return;
        }
        for cx in cx0..cx1 {
            if hash01(cx, cy, 1, seed) >= density {
                continue;
            }
            let px = (cx as f32 + 0.15 + 0.7 * hash01(cx, cy, 2, seed)) * spacing;
            let py = (cy as f32 + 0.15 + 0.7 * hash01(cx, cy, 3, seed)) * spacing;
            // Only orbs centred inside the window are drawn: the window's margin covers every orb
            // that can reach it, so each tile sees the same orbs.
            let (ix, iy) = (px.floor() as i32 - win.r.x0, py.floor() as i32 - win.r.y0);
            if ix < 0 || iy < 0 || ix as usize >= win.w || iy as usize >= win.h {
                continue;
            }
            let index = iy as usize * win.w + ix as usize;
            if index >= win.c.len() {
                continue;
            }
            let under = premultiplied(win, index);
            if lum(&under) < threshold {
                continue;
            }
            let r = size * (1.0 - 0.7 * variation * hash01(cx, cy, 4, seed));
            let halo = r * spread;
            let bright = under.map(|v| (v * 1.6 + 0.25).min(1.0));
            let ink = mix(bright, colour, tint);
            let extent = r + halo * 2.5;
            let (lx0, lx1) = (((px - extent).floor() as i32 - win.r.x0).max(0), ((px + extent).ceil() as i32 - win.r.x0).min(win.w as i32));
            let (ly0, ly1) = (((py - extent).floor() as i32 - win.r.y0).max(0), ((py + extent).ceil() as i32 - win.r.y0).min(win.h as i32));
            for ly in ly0..ly1 {
                for lx in lx0..lx1 {
                    let (dx, dy) = ((lx + win.r.x0) as f32 + 0.5 - px, (ly + win.r.y0) as f32 + 0.5 - py);
                    let d = (dx * dx + dy * dy).sqrt();
                    let core = ((r - d) / (r * 0.45).max(0.5) + 0.5).clamp(0.0, 1.0);
                    let soft = glow * 0.55 * (-(d / halo).powi(2)).exp();
                    let amount = core + soft;
                    if amount <= 0.001 {
                        continue;
                    }
                    if let Some(acc) = light.get_mut(ly as usize * win.w + lx as usize) {
                        for (a, c) in acc.iter_mut().zip(ink) {
                            *a += c * amount;
                        }
                    }
                }
            }
        }
    }
    add_light(win, &light, false);
}

#[cfg(test)]
mod glow_tests {
    use super::*;
    use crate::artistic_fx::Win;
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

    #[test]
    fn glow_spreads_light_from_highlights_into_the_dark() {
        // One bright square in the dark: the glow lifts its surroundings, more near than far.
        let mut win = window(64, 64, 0, |x, y| if (28..36).contains(&x) && (28..36).contains(&y) { 1.0 } else { 0.0 });
        apply(&effect(F::Glow, &[("radius", 6.0)]), &mut win, &Interrupt::NONE);
        let at = |x: usize, y: usize| win.c[y * 64 + x][0];
        assert!(at(40, 32) > at(50, 32) && at(50, 32) > 0.0, "near {} far {}", at(40, 32), at(50, 32));
        assert_eq!(at(31, 31), 1.0, "highlights stay white");
        // A tint pulls the halo toward the hue (blue at 240°).
        let mut tinted = window(64, 64, 0, |x, y| if (28..36).contains(&x) && (28..36).contains(&y) { 1.0 } else { 0.0 });
        apply(&effect(F::Glow, &[("radius", 6.0), ("tint", 100.0), ("hue", 240.0)]), &mut tinted, &Interrupt::NONE);
        let halo = tinted.c[32 * 64 + 42];
        assert!(halo[2] > halo[0] * 2.0, "{halo:?}");
    }

    #[test]
    fn light_orbs_appear_on_bright_areas_and_agree_across_tiles() {
        let bright = |_x: i32, _y: i32| 0.6;
        let e = effect(F::LightOrbs, &[("density", 100.0), ("spacing", 32.0), ("size", 5.0)]);
        let mut whole = window(256, 64, 0, bright);
        apply(&e, &mut whole, &Interrupt::NONE);
        assert!(whole.c.iter().any(|p| p[2] > 0.9), "orbs light the image");
        // The right half rendered alone (with the effect's reach as margin) matches the whole.
        let reach = super::reach(&e).unwrap_or(0);
        let mut half = window(128 + reach as usize, 64, 128 - reach, bright);
        apply(&e, &mut half, &Interrupt::NONE);
        for y in 0..64 {
            for x in 128..256 {
                let a = whole.c[y * 256 + x];
                let b = half.c[y * half.w + (x - (128 - reach as usize))];
                assert!((a[0] - b[0]).abs() < 1e-5, "({x},{y}) {a:?} vs {b:?}");
            }
        }
        // Too dark for the threshold: no orbs.
        let mut dark = window(128, 64, 0, |_, _| 0.05);
        apply(&e, &mut dark, &Interrupt::NONE);
        assert!(dark.c.iter().all(|p| p.iter().all(|v| *v < 0.06)));
    }

    #[test]
    fn glows_light_up_empty_pixels_on_transparent_layers() {
        for (filter, values) in [
            (F::Glow, vec![("radius", 4.0)]),
            (F::Bloom, vec![("radius", 4.0), ("threshold", 20.0)]),
            (F::LightOrbs, vec![("density", 100.0), ("spacing", 16.0), ("threshold", 10.0)]),
        ] {
            // A white vertical band on an otherwise empty layer.
            let mut win = window(48, 32, 0, |x, _| if (20..28).contains(&x) { 1.0 } else { 0.0 });
            win.opacity = Some((0..48 * 32).map(|i| if (20..28).contains(&(i % 48)) { 1.0 } else { 0.0 }).collect());
            apply(&effect(filter, &values), &mut win, &Interrupt::NONE);
            let alpha = win.opacity.as_ref().unwrap();
            assert_eq!(alpha[16 * 48 + 24], 1.0, "{filter:?}: the line stays opaque");
            assert!(alpha.iter().filter(|a| **a > 0.02 && **a < 1.0).count() > 20, "{filter:?}: the glow covers empty pixels");
        }
        // Fully opaque pixels see exactly the plain screen.
        let mut opaque = window(16, 16, 0, |x, _| x as f32 / 16.0);
        let mut plain = window(16, 16, 0, |x, _| x as f32 / 16.0);
        opaque.opacity = Some(vec![1.0; 256]);
        let e = effect(F::Glow, &[("radius", 2.0)]);
        apply(&e, &mut opaque, &Interrupt::NONE);
        apply(&e, &mut plain, &Interrupt::NONE);
        for (a, b) in opaque.c.iter().zip(&plain.c) {
            assert!((a[0] - b[0]).abs() < 1e-5);
        }
    }
}
