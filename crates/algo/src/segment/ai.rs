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

    #[test]
    fn resample_handles_degenerate_sizes() {
        assert_eq!(resample(&[], 0, 0, 3, 2), vec![0.0; 6]);
        assert_eq!(resample(&[1.0], 1, 1, 2, 2), vec![1.0; 4]);
        assert!(resample(&[0.0, 1.0], 2, 1, 0, 0).is_empty());
    }
}
