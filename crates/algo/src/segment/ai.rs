//! Object-aware Select Subject and Object Selection through a learned saliency model.
//!
//! The classical Select Subject ([`super::subject`]) reads colour contrast, so it finds "the
//! region that looks different", not "the object". A salient-object network (U²-Net, IS-Net)
//! answers the second question. This crate has no inference runtime: the app installs one with
//! [`set_subject_model`] (the engine's `subject_ai`, native builds only), and the selection
//! commands use it when present, falling back to the classical method otherwise.
//!
//! The model's probability map seeds a GrabCut trimap: confident pixels are fixed, the uncertain
//! band between them is left to the colour cut, so edges follow the image while the decision of
//! what the subject *is* stays with the model. The result is then re-cut at full resolution like
//! the classical path.

use std::sync::{Arc, PoisonError, RwLock};

use photocraft_geom::Rect;
use photocraft_raster::{Cancelled, Interrupt};

use super::grabcut::{self, BG, FG, PR_BG, PR_FG};
use super::{Region, RgbImage, Sampler};

/// A salient-object model.
pub trait SubjectModel: Send + Sync {
    /// About how many pixels the model looks at; the image passed to [`Self::predict`] is
    /// sampled at about this size.
    fn input_px(&self) -> usize;
    /// Foreground probability (`0..=1`) for every pixel of `img`, row-major, same size. `None`
    /// when the model cannot run (failed to load, out of memory); callers then fall back.
    fn predict(&self, img: &RgbImage) -> Option<Vec<f32>>;
}

static MODEL: RwLock<Option<Arc<dyn SubjectModel>>> = RwLock::new(None);

/// Installs (or with `None` removes) the model Select Subject and Object Selection use.
pub fn set_subject_model(model: Option<Arc<dyn SubjectModel>>) {
    *MODEL.write().unwrap_or_else(PoisonError::into_inner) = model;
}

/// The installed model, if any.
pub fn subject_model() -> Option<Arc<dyn SubjectModel>> {
    MODEL.read().unwrap_or_else(PoisonError::into_inner).clone()
}

/// Above this probability a pixel is fixed foreground; below [`SURE_BG`] fixed background.
const SURE_FG: f32 = 0.9;
const SURE_BG: f32 = 0.1;
/// Most pixels the GrabCut refinement works on.
const WORK_PX: usize = 140_000;

/// Bilinear resample of a `sw` × `sh` map to `dw` × `dh` (pixel centres aligned).
pub fn resample(src: &[f32], sw: usize, sh: usize, dw: usize, dh: usize) -> Vec<f32> {
    let mut out = vec![0.0f32; dw * dh];
    if sw == 0 || sh == 0 || src.len() < sw * sh {
        return out;
    }
    let at = |x: usize, y: usize| src.get(y * sw + x).copied().unwrap_or(0.0);
    for y in 0..dh {
        let fy = ((y as f32 + 0.5) * sh as f32 / dh.max(1) as f32 - 0.5).clamp(0.0, (sh - 1) as f32);
        let (y0, ty) = (fy.floor() as usize, fy.fract());
        let y1 = (y0 + 1).min(sh - 1);
        for x in 0..dw {
            let fx = ((x as f32 + 0.5) * sw as f32 / dw.max(1) as f32 - 0.5).clamp(0.0, (sw - 1) as f32);
            let (x0, tx) = (fx.floor() as usize, fx.fract());
            let x1 = (x0 + 1).min(sw - 1);
            let top = at(x0, y0) * (1.0 - tx) + at(x1, y0) * tx;
            let bot = at(x0, y1) * (1.0 - tx) + at(x1, y1) * tx;
            if let Some(o) = out.get_mut(y * dw + x) {
                *o = top * (1.0 - ty) + bot * ty;
            }
        }
    }
    out
}

/// The model's probability over `window`, at the working resolution `step` (`w` × `h`).
fn probability(model: &dyn SubjectModel, sampler: &dyn Sampler, window: Rect, w: usize, h: usize) -> Option<Vec<f32>> {
    let step = super::scale_for(window, model.input_px().max(1));
    let img = sampler.rgb_scaled(window, step);
    let p = model.predict(&img)?;
    (p.len() == img.w * img.h).then(|| resample(&p, img.w, img.h, w, h))
}

/// Select Subject with `model`: `Ok(None)` when the model finds nothing (or cannot run), so the
/// caller can fall back to the classical method.
pub fn select_subject(model: &dyn SubjectModel, sampler: &dyn Sampler, canvas: Rect, ctl: &Interrupt) -> Result<Option<Region>, Cancelled> {
    if canvas.width() < 4 || canvas.height() < 4 {
        return Ok(None);
    }
    let step = super::scale_for(canvas, WORK_PX);
    let img = sampler.rgb_scaled(canvas, step);
    let (w, h) = (img.w, img.h);
    let Some(prob) = probability(model, sampler, canvas, w, h) else { return Ok(None) };
    ctl.check()?;
    let trimap: Vec<u8> = prob.iter().map(|p| trimap_label(*p)).collect();
    cut(sampler, canvas, step, &img, trimap, ctl)
}

/// Object Selection (rectangle mode) with `model`: the model looks at `rect` (grown by a margin
/// for context); outside the rectangle is background. `Ok(None)` when it finds nothing there.
pub fn object_select(model: &dyn SubjectModel, sampler: &dyn Sampler, canvas: Rect, rect: Rect, ctl: &Interrupt) -> Result<Option<Region>, Cancelled> {
    let rect = rect.intersect(&canvas);
    if rect.width() < 4 || rect.height() < 4 {
        return Ok(None);
    }
    let margin = ((rect.width().max(rect.height()) as f32 * 0.15).ceil() as i32).max(8);
    let window = rect.inflate(margin).intersect(&canvas);
    let step = super::scale_for(window, WORK_PX);
    let img = sampler.rgb_scaled(window, step);
    let (w, h) = (img.w, img.h);
    // The rectangle in working pixels, offset into the window. The model sees the rectangle
    // itself, so the object fills its view.
    let (rx0, ry0) = (((rect.x0 - window.x0).max(0) as usize) / step, ((rect.y0 - window.y0).max(0) as usize) / step);
    let (rw, rh) = ((rect.width() as usize).div_ceil(step).max(1), (rect.height() as usize).div_ceil(step).max(1));
    let Some(inner) = probability(model, sampler, rect, rw, rh) else { return Ok(None) };
    ctl.check()?;
    let mut trimap = vec![BG; w * h];
    for y in 0..rh {
        for x in 0..rw {
            let (wx, wy) = (rx0 + x, ry0 + y);
            if wx < w
                && wy < h
                && let (Some(t), Some(v)) = (trimap.get_mut(wy * w + wx), inner.get(y * rw + x))
            {
                *t = trimap_label(*v);
            }
        }
    }
    cut(sampler, window, step, &img, trimap, ctl)
}

/// The model's foreground probability over a canvas at a working resolution, computed once and
/// reused for every object picked from it (hover, click, Select Objects).
#[derive(Clone, Debug)]
pub struct ProbMap {
    pub canvas: Rect,
    pub step: usize,
    pub w: usize,
    pub h: usize,
    pub p: Vec<f32>,
    /// Connected salient regions (`p >= 0.5`): label per working pixel (0 = none) and, per
    /// label, its pixel count.
    labels: Vec<u32>,
    sizes: Vec<usize>,
}

/// One salient object of a [`ProbMap`], as [`objects`] lists them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ObjectInfo {
    /// Its label in the map.
    pub label: u32,
    /// Document-space bounds.
    pub bounds: Rect,
    /// Share of the canvas it covers, `0..=1`.
    pub area: f32,
    /// Mean model confidence over it, `0..=1`.
    pub confidence: f32,
}

/// The probability map of `canvas`, or `None` when the model cannot run.
pub fn prob_map(model: &dyn SubjectModel, sampler: &dyn Sampler, canvas: Rect) -> Option<ProbMap> {
    if canvas.width() < 4 || canvas.height() < 4 {
        return None;
    }
    let step = super::scale_for(canvas, WORK_PX);
    let (w, h) = ((canvas.width() as usize).div_ceil(step), (canvas.height() as usize).div_ceil(step));
    let p = probability(model, sampler, canvas, w, h)?;
    let on: Vec<bool> = p.iter().map(|v| *v >= 0.5).collect();
    let (labels, sizes) = super::components(&on, w, h);
    Some(ProbMap { canvas, step, w, h, p, labels, sizes })
}

/// The salient objects of `map`, largest first, leaving out specks under 1% of the largest.
pub fn objects(map: &ProbMap) -> Vec<ObjectInfo> {
    let largest = map.sizes.iter().skip(1).copied().max().unwrap_or(0);
    if largest == 0 {
        return Vec::new();
    }
    let n = map.sizes.len();
    let (mut x0, mut y0, mut x1, mut y1) = (vec![usize::MAX; n], vec![usize::MAX; n], vec![0usize; n], vec![0usize; n]);
    let mut sum = vec![0.0f32; n];
    for (i, l) in map.labels.iter().enumerate() {
        let l = *l as usize;
        if l == 0 || l >= n {
            continue;
        }
        let (x, y) = (i % map.w, i / map.w);
        x0[l] = x0[l].min(x);
        y0[l] = y0[l].min(y);
        x1[l] = x1[l].max(x + 1);
        y1[l] = y1[l].max(y + 1);
        sum[l] += map.p.get(i).copied().unwrap_or(0.0);
    }
    let total = (map.w * map.h).max(1) as f32;
    let s = map.step as i32;
    let mut out: Vec<ObjectInfo> = (1..n)
        .filter(|l| map.sizes[*l] * 100 >= largest && x0[*l] != usize::MAX)
        .map(|l| {
            let c = map.canvas;
            let bounds = Rect::new(c.x0 + x0[l] as i32 * s, c.y0 + y0[l] as i32 * s, (c.x0 + x1[l] as i32 * s).min(c.x1), (c.y0 + y1[l] as i32 * s).min(c.y1));
            ObjectInfo { label: l as u32, bounds, area: map.sizes[l] as f32 / total, confidence: sum[l] / map.sizes[l].max(1) as f32 }
        })
        .collect();
    out.sort_by(|a, b| b.area.total_cmp(&a.area));
    out
}

/// The salient object of `map` under document point `(x, y)`; `Ok(None)` when the point is not
/// on one (the caller then falls back to the colour-based finder).
pub fn object_at(map: &ProbMap, sampler: &dyn Sampler, x: f32, y: f32, ctl: &Interrupt) -> Result<Option<Region>, Cancelled> {
    if !x.is_finite() || !y.is_finite() {
        return Ok(None);
    }
    let (px, py) = (x.floor() as i32, y.floor() as i32);
    if !map.canvas.contains(px, py) {
        return Ok(None);
    }
    let (sx, sy) = (((px - map.canvas.x0) as usize) / map.step, ((py - map.canvas.y0) as usize) / map.step);
    let label = map.labels.get(sy * map.w + sx).copied().unwrap_or(0);
    if label == 0 {
        return Ok(None);
    }
    object_by_label(map, sampler, label, ctl)
}

/// One salient object of `map` (a label from [`objects`]), cut out at full resolution.
pub fn object_by_label(map: &ProbMap, sampler: &dyn Sampler, label: u32, ctl: &Interrupt) -> Result<Option<Region>, Cancelled> {
    let (w, h) = (map.w, map.h);
    let comp: Vec<bool> = map.labels.iter().map(|l| *l == label && label != 0).collect();
    if !comp.iter().any(|v| *v) {
        return Ok(None);
    }
    // The object's box, grown so the colour cut can settle its edge.
    let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0usize, 0usize);
    for (i, on) in comp.iter().enumerate() {
        if *on {
            let (x, y) = (i % w, i / w);
            (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x + 1), y1.max(y + 1));
        }
    }
    let pad = ((x1 - x0).max(y1 - y0) / 8).max(2);
    let (bx0, by0, bx1, by1) = (x0.saturating_sub(pad), y0.saturating_sub(pad), (x1 + pad).min(w), (y1 + pad).min(h));
    let img = sampler.rgb_scaled(map.canvas, map.step);
    if img.w != w || img.h != h {
        return Ok(None);
    }
    ctl.check()?;
    let mut trimap: Vec<u8> = (0..w * h)
        .map(|i| {
            let (x, y) = (i % w, i / w);
            let p = map.p.get(i).copied().unwrap_or(0.0);
            if comp[i] {
                if p >= SURE_FG { FG } else { PR_FG }
            } else if (bx0..bx1).contains(&x) && (by0..by1).contains(&y) && map.labels.get(i).copied().unwrap_or(0) == 0 {
                if p <= SURE_BG { BG } else { PR_BG }
            } else {
                // Outside the box, and other objects: background.
                BG
            }
        })
        .collect();
    let models = grabcut::grabcut_with(&img, &mut trimap, 3, ctl)?;
    let low: Vec<bool> = trimap.iter().map(|t| *t == FG || *t == PR_FG).collect();
    let low = super::keep_seeded(&low, &comp, w, h);
    if !low.iter().any(|v| *v) {
        return Ok(None);
    }
    let low = match &models {
        Some((fg, bg)) => super::fill_holes_by_model(&low, &img, fg, bg, 0.002, 0.05),
        None => low,
    };
    super::finish_region_with(sampler, map.canvas, map.step, &low, w, h, models.as_ref().map(|(f, b)| (f, b)), ctl)
}

fn trimap_label(p: f32) -> u8 {
    if p >= SURE_FG {
        FG
    } else if p <= SURE_BG {
        BG
    } else if p >= 0.5 {
        PR_FG
    } else {
        PR_BG
    }
}

/// GrabCut over the uncertain band, cleanup, and the full-resolution re-cut.
fn cut(sampler: &dyn Sampler, window: Rect, step: usize, img: &RgbImage, mut trimap: Vec<u8>, ctl: &Interrupt) -> Result<Option<Region>, Cancelled> {
    let (w, h) = (img.w, img.h);
    if !trimap.iter().any(|t| *t == FG || *t == PR_FG) {
        return Ok(None);
    }
    let models = if trimap.iter().any(|t| *t == BG || *t == PR_BG) { grabcut::grabcut_with(img, &mut trimap, 3, ctl)? } else { None };
    let low: Vec<bool> = trimap.iter().map(|t| *t == FG || *t == PR_FG).collect();
    // Several subjects (a row of ducks) are all kept; specks of a hundredth of the largest go.
    let low = super::clean_mask(&low, w, h, 0.01, 0.002);
    if !low.iter().any(|v| *v) {
        return Ok(None);
    }
    let low = match &models {
        Some((fg, bg)) => super::fill_holes_by_model(&low, img, fg, bg, 0.002, 0.05),
        None => low,
    };
    ctl.check()?;
    super::finish_region_with(sampler, window, step, &low, w, h, models.as_ref().map(|(f, b)| (f, b)), ctl)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::segment::ImageSampler;

    /// A stand-in model that "knows" the subject is the bright square, whatever its colour
    /// contrast: probability 1 inside `[0.3, 0.7]` of the frame, 0 outside.
    struct Square;
    impl SubjectModel for Square {
        fn input_px(&self) -> usize {
            64 * 64
        }
        fn predict(&self, img: &RgbImage) -> Option<Vec<f32>> {
            Some(
                (0..img.w * img.h)
                    .map(|i| {
                        let (x, y) = ((i % img.w) as f32 / img.w as f32, (i / img.w) as f32 / img.h as f32);
                        if (0.3..0.7).contains(&x) && (0.3..0.7).contains(&y) { 1.0 } else { 0.0 }
                    })
                    .collect(),
            )
        }
    }

    struct Broken;
    impl SubjectModel for Broken {
        fn input_px(&self) -> usize {
            0
        }
        fn predict(&self, _: &RgbImage) -> Option<Vec<f32>> {
            Some(vec![1.0; 3])
        }
    }

    fn picture() -> RgbImage {
        // Low colour contrast: the "subject" differs only slightly from the backdrop.
        RgbImage::from_fn(200, 160, |x, y| {
            let inside = (60..140).contains(&x) && (48..112).contains(&y);
            if inside { [0.52, 0.5, 0.5] } else { [0.5, 0.5, 0.5] }
        })
    }

    #[test]
    fn the_model_decides_what_the_subject_is() {
        let img = picture();
        let smp = ImageSampler { img: &img, origin: (0, 0) };
        let r = select_subject(&Square, &smp, Rect::new(0, 0, 200, 160), &Interrupt::NONE).unwrap().expect("a subject");
        let at = |x: i32, y: i32| r.mask[((y - r.bbox.y0) as usize) * r.bbox.width() as usize + (x - r.bbox.x0) as usize];
        assert!(r.bbox.x0 >= 50 && r.bbox.x1 <= 150, "{:?}", r.bbox);
        assert_eq!(at(100, 80), 255);
    }

    #[test]
    fn object_select_keeps_to_the_rectangle() {
        let img = picture();
        let smp = ImageSampler { img: &img, origin: (0, 0) };
        let r = object_select(&Square, &smp, Rect::new(0, 0, 200, 160), Rect::new(40, 30, 160, 130), &Interrupt::NONE).unwrap().expect("an object");
        assert!(r.bbox.x0 >= 40 && r.bbox.x1 <= 160 && r.bbox.y0 >= 30 && r.bbox.y1 <= 130, "{:?}", r.bbox);
    }

    #[test]
    fn a_model_returning_the_wrong_size_is_ignored() {
        let img = picture();
        let smp = ImageSampler { img: &img, origin: (0, 0) };
        assert!(select_subject(&Broken, &smp, Rect::new(0, 0, 200, 160), &Interrupt::NONE).unwrap().is_none());
        assert!(select_subject(&Square, &smp, Rect::new(0, 0, 2, 2), &Interrupt::NONE).unwrap().is_none());
    }

    /// Two subjects: a big square on the left, a small one on the right.
    struct Two;
    impl SubjectModel for Two {
        fn input_px(&self) -> usize {
            64 * 64
        }
        fn predict(&self, img: &RgbImage) -> Option<Vec<f32>> {
            Some(
                (0..img.w * img.h)
                    .map(|i| {
                        let (x, y) = ((i % img.w) as f32 / img.w as f32, (i / img.w) as f32 / img.h as f32);
                        let big = (0.1..0.45).contains(&x) && (0.2..0.8).contains(&y);
                        let small = (0.65..0.85).contains(&x) && (0.4..0.6).contains(&y);
                        if big || small { 1.0 } else { 0.0 }
                    })
                    .collect(),
            )
        }
    }

    #[test]
    fn objects_are_listed_and_picked_one_at_a_time() {
        let img = RgbImage::from_fn(200, 160, |x, y| {
            let big = (20..90).contains(&x) && (32..128).contains(&y);
            let small = (130..170).contains(&x) && (64..96).contains(&y);
            if big || small { [0.6, 0.3, 0.3] } else { [0.5, 0.5, 0.5] }
        });
        let smp = ImageSampler { img: &img, origin: (0, 0) };
        let map = prob_map(&Two, &smp, Rect::new(0, 0, 200, 160)).expect("a map");
        let list = objects(&map);
        assert_eq!(list.len(), 2, "{list:?}");
        assert!(list[0].area > list[1].area, "largest first");
        assert!(list[1].bounds.x0 >= 120, "{:?}", list[1].bounds);
        let small = object_by_label(&map, &smp, list[1].label, &Interrupt::NONE).unwrap().expect("the small one");
        assert!(small.bbox.x0 >= 120, "only the small object: {:?}", small.bbox);
        let big = object_at(&map, &smp, 50.0, 80.0, &Interrupt::NONE).unwrap().expect("the big one");
        assert!(big.bbox.x1 <= 110, "only the big object: {:?}", big.bbox);
        assert!(object_at(&map, &smp, 110.0, 10.0, &Interrupt::NONE).unwrap().is_none(), "background");
        assert!(object_at(&map, &smp, f32::NAN, 10.0, &Interrupt::NONE).unwrap().is_none());
        assert!(object_at(&map, &smp, -5.0, 1e9, &Interrupt::NONE).unwrap().is_none());
        assert!(object_by_label(&map, &smp, 999, &Interrupt::NONE).unwrap().is_none());
    }

    #[test]
    fn resample_handles_degenerate_sizes() {
        assert_eq!(resample(&[], 0, 0, 3, 2), vec![0.0; 6]);
        assert_eq!(resample(&[1.0], 1, 1, 2, 2), vec![1.0; 4]);
        assert!(resample(&[0.0, 1.0], 2, 1, 0, 0).is_empty());
    }
}
