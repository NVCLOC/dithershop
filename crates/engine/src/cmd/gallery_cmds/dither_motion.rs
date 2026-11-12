//! Dither Studio motion: keyframed effect settings, a loop range and temporal patterns.
//!
//! Motion rides inside the ordinary stack JSON, so every path that already carries a stack (Apply,
//! smart filters, `.pcraft`, presets, batch) keeps it without a format change:
//!
//! - an effect's `params.keyframes` maps a setting key to keys `[{frame, value, ease}]`; the keys
//!   live in the effect itself, so they follow it when the stack is reordered;
//! - the stack's `motion` holds `{fps, duration, loopStart, loopEnd, loop, pattern, speed, amount}`;
//! - the stack's `frame` picks the frame to render (0 when absent).
//!
//! A stack without keys or a pattern evaluates to itself, so stills render exactly as before.
//! Patterns are original equivalents of the publicly described temporal variations: each is a
//! whole number of cycles over the loop range, so a loop's last frame leads back into its first.

use std::borrow::Cow;

use photocraft_algo::{GalleryFilter as F, GalleryParamKind};
use photocraft_doc::{Document, Layer, LayerContent};
use serde_json::{Map, Value, json};

/// Longest timeline a stack may describe; matches the document timeline limit.
pub const MAX_FRAMES: usize = crate::timeline_cmds::MAX_DURATION;
/// Keys kept per setting. More are ignored (stored stacks decode tolerantly).
const MAX_KEYS: usize = 4096;

/// Temporal patterns as `(id, label)`, `none` first.
pub const PATTERNS: &[(&str, &str)] = &[
    ("none", "None"),
    ("drift", "Drift"),
    ("scan", "Scan"),
    ("orbit", "Orbit"),
    ("sway", "Sway"),
    ("pulse", "Pulse"),
    ("breathe", "Breathe"),
    ("flicker", "Flicker"),
    ("shimmer", "Shimmer"),
    ("ripple", "Ripple"),
    ("reveal", "Reveal"),
];

/// Interpolations from a key to the next, `hold` first.
pub const EASES: &[(&str, &str)] = &[("hold", "Hold"), ("linear", "Linear"), ("easeIn", "Ease in"), ("easeOut", "Ease out"), ("easeInOut", "Ease in-out")];

/// The stack's `motion` settings, clamped to usable values.
#[derive(Clone, Debug, PartialEq)]
pub struct Motion {
    pub fps: f32,
    pub duration: usize,
    pub loop_start: usize,
    pub loop_end: usize,
    pub looping: bool,
    pub pattern: &'static str,
    pub speed: u32,
    pub amount: f32,
}

impl Default for Motion {
    fn default() -> Self {
        Motion { fps: 12.0, duration: 24, loop_start: 0, loop_end: 23, looping: true, pattern: "none", speed: 1, amount: 50.0 }
    }
}

impl Motion {
    pub fn from_stack(stack: &Value) -> Self {
        let m = stack.get("motion");
        let num = |key: &str| m.and_then(|m| m.get(key)).and_then(Value::as_f64);
        let d = Motion::default();
        let duration = num("duration").filter(|v| v.is_finite()).map_or(d.duration, |v| v.round().clamp(1.0, MAX_FRAMES as f64) as usize);
        let last = duration - 1;
        let loop_start = num("loopStart").filter(|v| v.is_finite()).map_or(0, |v| v.round().clamp(0.0, last as f64) as usize);
        let loop_end = num("loopEnd").filter(|v| v.is_finite()).map_or(last, |v| v.round().clamp(0.0, last as f64) as usize).max(loop_start);
        let pattern_id = m.and_then(|m| m.get("pattern")).and_then(Value::as_str).unwrap_or("none");
        Motion {
            fps: num("fps").filter(|v| v.is_finite() && *v > 0.0).map_or(d.fps, |v| v.clamp(1.0, 120.0) as f32),
            duration,
            loop_start,
            loop_end,
            looping: m.and_then(|m| m.get("loop")).and_then(Value::as_bool).unwrap_or(true),
            pattern: PATTERNS.iter().find(|(id, _)| *id == pattern_id).map_or("none", |(id, _)| id),
            speed: num("speed").filter(|v| v.is_finite()).map_or(1, |v| v.round().clamp(1.0, 4.0) as u32),
            amount: num("amount").filter(|v| v.is_finite()).map_or(d.amount, |v| v.clamp(0.0, 100.0) as f32),
        }
    }

    pub fn to_json(&self) -> Value {
        json!({
            "fps": self.fps, "duration": self.duration, "loopStart": self.loop_start, "loopEnd": self.loop_end,
            "loop": self.looping, "pattern": self.pattern, "speed": self.speed, "amount": self.amount,
        })
    }

    /// The frame on the motion clock: past the loop end it wraps back to the loop start.
    pub fn local(&self, frame: usize) -> usize {
        if self.looping && frame > self.loop_end {
            let len = self.loop_end - self.loop_start + 1;
            self.loop_start + (frame - self.loop_start) % len
        } else {
            frame
        }
    }

    /// Position in the loop range, `0.0..1.0`, for the patterns.
    fn cycle(&self, local: usize) -> f32 {
        let len = (self.loop_end - self.loop_start + 1) as f32;
        (local.saturating_sub(self.loop_start) as f32 / len).fract()
    }
}

/// The frame a stack asks to render.
pub fn frame_of(stack: &Value) -> usize {
    stack.get("frame").and_then(Value::as_u64).map_or(0, |f| usize::try_from(f).unwrap_or(MAX_FRAMES).min(MAX_FRAMES))
}

/// `stack` with its `frame` set.
pub fn at_frame(stack: &Value, frame: usize) -> Value {
    let mut out = stack.clone();
    if let Some(o) = out.as_object_mut() {
        o.insert("frame".into(), json!(frame));
    }
    out
}

fn keyframes(params: &Value) -> Option<&Map<String, Value>> {
    params.get("keyframes").and_then(Value::as_object).filter(|k| !k.is_empty())
}

/// Does the stack change over time (keys on any effect, or a pattern)?
pub fn is_animated(stack: &Value) -> bool {
    Motion::from_stack(stack).pattern != "none"
        || stack
            .get("effects")
            .and_then(Value::as_array)
            .is_some_and(|effects| effects.iter().any(|e| keyframes(e.get("params").filter(|p| p.is_object()).unwrap_or(e)).is_some()))
}

fn ease(kind: &str, t: f32) -> f32 {
    match kind {
        "hold" => 0.0,
        "easeIn" => t * t,
        "easeOut" => 1.0 - (1.0 - t) * (1.0 - t),
        "easeInOut" => t * t * (3.0 - 2.0 * t),
        _ => t,
    }
}

/// One setting's value at `frame` from its keys (sorted here; numbers interpolate, anything else
/// holds). `None` when there are no usable keys.
pub fn sample_keys(keys: &Value, frame: usize) -> Option<Value> {
    let mut keys: Vec<(usize, &Value, &str)> = keys
        .as_array()?
        .iter()
        .take(MAX_KEYS)
        .filter_map(|k| {
            let at = usize::try_from(k.get("frame")?.as_u64()?).ok()?.min(MAX_FRAMES);
            Some((at, k.get("value")?, k.get("ease").and_then(Value::as_str).unwrap_or("linear")))
        })
        .collect();
    keys.sort_by_key(|k| k.0);
    let after = keys.iter().position(|k| k.0 > frame);
    let (a, b) = match after {
        None => return keys.last().map(|k| k.1.clone()),
        Some(0) => return keys.first().map(|k| k.1.clone()),
        Some(i) => (keys.get(i - 1)?, keys.get(i)?),
    };
    match (a.1.as_f64(), b.1.as_f64()) {
        (Some(v0), Some(v1)) if v0.is_finite() && v1.is_finite() => {
            let t = (frame - a.0) as f32 / (b.0 - a.0) as f32;
            Some(json!(v0 + (v1 - v0) * f64::from(ease(a.2, t))))
        }
        _ => Some(a.1.clone()),
    }
}

/// Insert or replace the key of `key` at `frame` in an effect's params.
pub fn set_key(params: &mut Map<String, Value>, key: &str, frame: usize, value: Value, ease: Option<&str>) {
    let all = params.entry("keyframes").or_insert_with(|| json!({}));
    if !all.is_object() {
        *all = json!({});
    }
    let Some(all) = all.as_object_mut() else { return };
    let list = all.entry(key).or_insert_with(|| json!([]));
    if !list.is_array() {
        *list = json!([]);
    }
    let Some(list) = list.as_array_mut() else { return };
    let previous = list.iter().position(|k| k.get("frame").and_then(Value::as_u64) == Some(frame as u64));
    let ease =
        ease.map(str::to_owned).or_else(|| previous.and_then(|i| list.get(i)?.get("ease")?.as_str().map(str::to_owned))).unwrap_or_else(|| "linear".into());
    let entry = json!({"frame": frame, "value": value, "ease": ease});
    match previous {
        Some(i) => {
            if let Some(slot) = list.get_mut(i) {
                *slot = entry;
            }
        }
        None if list.len() < MAX_KEYS => list.push(entry),
        None => {}
    }
    list.sort_by_key(|k| k.get("frame").and_then(Value::as_u64).unwrap_or(0));
}

/// Remove the key of `key` at `frame`; drops the setting's track when it was the last key.
pub fn remove_key(params: &mut Map<String, Value>, key: &str, frame: usize) {
    let Some(all) = params.get_mut("keyframes").and_then(Value::as_object_mut) else { return };
    if let Some(list) = all.get_mut(key).and_then(Value::as_array_mut) {
        list.retain(|k| k.get("frame").and_then(Value::as_u64) != Some(frame as u64));
        if list.is_empty() {
            all.remove(key);
        }
    }
    if all.is_empty() {
        params.remove("keyframes");
    }
}

fn default_of(filter: F, key: &str) -> f64 {
    filter
        .params()
        .into_iter()
        .find_map(|p| match p.kind {
            GalleryParamKind::Range { default, .. } if p.key == key => Some(f64::from(default)),
            _ => None,
        })
        .unwrap_or(0.0)
}

fn add(params: &mut Map<String, Value>, filter: F, key: &str, delta: f64) {
    let base = params.get(key).and_then(Value::as_f64).unwrap_or_else(|| default_of(filter, key));
    params.insert(key.into(), json!(base + delta));
}

/// A stable pseudo-random `-1.0..1.0` per frame for the flicker pattern.
fn flick(frame: usize) -> f64 {
    let mut h = (frame as u32).wrapping_mul(0x9e37_79b9) ^ 0x5bd1_e995;
    h ^= h >> 15;
    h = h.wrapping_mul(0x2c1b_3c6d);
    h ^= h >> 12;
    f64::from(h) / f64::from(u32::MAX) * 2.0 - 1.0
}

/// A setting's value (or default) moved by `delta` and wrapped into `0..360`, for angles and phases.
fn turn(params: &mut Map<String, Value>, filter: F, key: &str, delta: f64) {
    let base = params.get(key).and_then(Value::as_f64).unwrap_or_else(|| default_of(filter, key));
    params.insert(key.into(), json!((base + delta).rem_euclid(360.0)));
}

fn apply_pattern(m: &Motion, local: usize, filter: F, params: &mut Map<String, Value>) {
    let amount = f64::from(m.amount) / 100.0;
    let cycle = f64::from(m.cycle(local));
    let theta = std::f64::consts::TAU * f64::from(m.speed) * cycle;
    let speed = f64::from(m.speed);
    let num = |params: &Map<String, Value>, key: &str| params.get(key).and_then(Value::as_f64).unwrap_or_else(|| default_of(filter, key));
    match (filter, m.pattern) {
        // Particles: the field moves a whole grid cell per cycle, so the loop is seamless.
        (F::Particles, "drift") => add(params, filter, "offsetX", num(params, "spacing") * speed * cycle),
        (F::Particles, "scan") => add(params, filter, "offsetY", num(params, "spacing") * speed * cycle),
        (F::Particles, "orbit") => {
            let r = num(params, "spacing") * 0.5 * amount;
            add(params, filter, "offsetX", r * theta.cos());
            add(params, filter, "offsetY", r * theta.sin());
        }
        (F::Particles, "sway") => {
            add(params, filter, "offsetX", num(params, "spacing") * 0.5 * amount * theta.sin());
            add(params, filter, "offsetY", num(params, "spacing") * speed * cycle);
        }
        (F::Particles | F::LensFlare, "pulse" | "breathe") => add(params, filter, "brightness", 60.0 * amount * theta.sin()),
        (F::Particles | F::LensFlare, "flicker") => add(params, filter, "brightness", 40.0 * amount * flick(local)),
        (F::Particles, "shimmer") => {
            params.insert("seed".into(), json!(local % 65_536));
        }
        // Lens flare: the light circles, sways, or its rays turn.
        (F::LensFlare, "orbit") => {
            add(params, filter, "x", 12.0 * amount * theta.cos());
            add(params, filter, "y", 12.0 * amount * theta.sin());
        }
        (F::LensFlare, "sway") => add(params, filter, "x", 15.0 * amount * theta.sin()),
        (F::LensFlare, "drift" | "scan") => {
            let rays = num(params, "rays").round().max(1.0);
            turn(params, filter, "rotation", 360.0 / rays * speed * cycle);
        }
        (F::LensFlare | F::Sky, "ripple") => add(
            params,
            filter,
            if filter == F::Sky { "sunSize" } else { "size" },
            0.2 * amount * num(params, if filter == F::Sky { "sunSize" } else { "size" }) * theta.sin(),
        ),
        (F::Sky, "pulse" | "breathe") => add(params, filter, "haze", 30.0 * amount * theta.sin()),
        // Aurora and waves: the phase runs a whole turn per cycle.
        (F::Aurora | F::WaveDisplace, "drift" | "scan" | "ripple" | "sway") => turn(params, filter, "phase", 360.0 * speed * cycle),
        (F::Aurora, "pulse" | "breathe") => add(params, filter, "intensity", 50.0 * amount * theta.sin()),
        (F::Aurora, "flicker") => add(params, filter, "intensity", 30.0 * amount * flick(local)),
        // Reveal: the screen's cells appear over the first 80% of the loop, then hold.
        (F::ShapeScreen | F::CharacterScreen, "reveal") => {
            params.insert("reveal".into(), json!((cycle / 0.8).min(1.0) * 100.0));
        }
        // Ordered screens repeat every 2-16 cells: drifting 16 cells per cycle loops seamlessly.
        (F::PaletteDither, "drift") => add(params, filter, "phaseX", (16.0 * f64::from(m.speed) * cycle).floor()),
        (F::PaletteDither, "scan") => add(params, filter, "phaseY", (16.0 * f64::from(m.speed) * cycle).floor()),
        (F::PaletteDither, "orbit") => {
            add(params, filter, "phaseX", (6.0 * amount * theta.cos()).round());
            add(params, filter, "phaseY", (6.0 * amount * theta.sin()).round());
        }
        (F::PaletteDither, "sway") => add(params, filter, "phaseX", (6.0 * amount * theta.sin()).round()),
        (F::PaletteDither, "pulse") => add(params, filter, "threshold", 20.0 * amount * theta.sin()),
        (F::PaletteDither, "breathe") => add(params, filter, "contrast", 50.0 * amount * theta.sin()),
        (F::PaletteDither, "flicker") => add(params, filter, "brightness", 20.0 * amount * flick(local)),
        (F::PaletteDither, "ripple") => add(params, filter, "midtones", 40.0 * amount * theta.sin()),
        (F::PaletteDither, "shimmer") => {
            add(params, filter, "noise", 60.0 * amount);
            params.insert("noiseSeed".into(), json!(local % 65_536));
        }
        (F::CharacterScreen, "pulse" | "breathe" | "ripple") => add(params, filter, "offset", 32.0 * amount * theta.sin()),
        (F::CharacterScreen, "flicker") => add(params, filter, "offset", 16.0 * amount * flick(local)),
        (F::ShapeScreen | F::CharacterScreen, "shimmer") => {
            params.insert("seed".into(), json!(local % 65_536));
        }
        _ => {}
    }
}

/// An effect's params at the stack's frame: its keyed settings sampled and the stack's pattern
/// applied. Borrows the params unchanged when nothing animates.
pub fn evaluate_effect<'a>(stack: &Value, filter: F, params: &'a Value) -> Cow<'a, Value> {
    let motion = Motion::from_stack(stack);
    let keys = keyframes(params);
    if keys.is_none() && motion.pattern == "none" {
        return Cow::Borrowed(params);
    }
    let local = motion.local(frame_of(stack));
    let mut out = params.as_object().cloned().unwrap_or_default();
    for (key, track) in keys.into_iter().flatten() {
        if let Some(value) = sample_keys(track, local) {
            out.insert(key.clone(), value);
        }
    }
    apply_pattern(&motion, local, filter, &mut out);
    out.remove("keyframes");
    Cow::Owned(Value::Object(out))
}

/// Re-render smart objects whose Dither Studio stack animates, at the timeline playhead. Called
/// after every playhead move or re-sync; a stack already rendered at that frame is left alone, so
/// documents without animated stacks pay nothing.
pub fn sync_smart_filters(doc: &mut Document) {
    let Some(frame) = doc.timeline.as_ref().map(|t| t.current) else { return };
    let mut stale = Vec::new();
    collect_stale(&doc.layers, frame, &mut stale);
    if stale.is_empty() {
        return;
    }
    for id in stale {
        let Some(mut layer) = doc.layer(id).cloned() else { continue };
        if let LayerContent::Smart(sm) = &mut layer.content {
            for f in &mut sm.smart_filters {
                if f.command == "filter.filterGallery" && is_animated(&f.params) {
                    f.params = at_frame(&f.params, frame);
                }
            }
        }
        // A failed render keeps the previous frame's pixels; the stack is retried on the next move.
        if crate::smart_cmds::refresh_layer(doc, &mut layer).unwrap_or(false)
            && let Some(dst) = doc.layer_mut(id)
        {
            dst.content = layer.content;
        }
    }
}

fn collect_stale(layers: &[Layer], frame: usize, out: &mut Vec<photocraft_doc::LayerId>) {
    for l in layers {
        if let LayerContent::Smart(sm) = &l.content
            && sm.smart_filters.iter().any(|f| f.command == "filter.filterGallery" && is_animated(&f.params) && frame_of(&f.params) != frame)
        {
            out.push(l.id);
        }
        if let Some(children) = l.children() {
            collect_stale(children, frame, out);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stack(motion: Value, keys: Value, frame: usize) -> Value {
        json!({"effects":[{"filter":"paletteDither","params":{"threshold":50,"keyframes":keys}}],"motion":motion,"frame":frame})
    }

    fn threshold(stack: &Value) -> f64 {
        let params = &stack["effects"][0]["params"];
        evaluate_effect(stack, F::PaletteDither, params)["threshold"].as_f64().unwrap()
    }

    #[test]
    fn keys_interpolate_with_each_ease_and_hold_outside() {
        let keys = |ease: &str| json!({"threshold":[{"frame":10,"value":20,"ease":ease},{"frame":20,"value":80}]});
        let at = |ease: &str, f| threshold(&stack(json!({"duration":40,"loop":false}), keys(ease), f));
        assert_eq!(at("linear", 0), 20.0);
        assert_eq!(at("linear", 15), 50.0);
        assert_eq!(at("linear", 39), 80.0);
        assert_eq!(at("hold", 19), 20.0);
        assert!(at("easeIn", 15) < 50.0 && at("easeOut", 15) > 50.0);
        assert_eq!(at("easeInOut", 15), 50.0);
    }

    #[test]
    fn loops_wrap_and_patterns_return_to_their_start() {
        let m = Motion::from_stack(&json!({"motion":{"duration":30,"loopStart":4,"loopEnd":13}}));
        assert_eq!((m.local(13), m.local(14), m.local(24)), (13, 4, 4));
        for (pattern, _) in &PATTERNS[1..] {
            let s = |f| json!({"effects":[{"filter":"paletteDither","params":{}}],"motion":{"duration":10,"pattern":pattern,"speed":2},"frame":f});
            let first = evaluate_effect(&s(0), F::PaletteDither, &json!({})).into_owned();
            let wrapped = evaluate_effect(&s(10), F::PaletteDither, &json!({})).into_owned();
            assert_eq!(first, wrapped, "{pattern} must loop");
        }
    }

    #[test]
    fn stills_and_hostile_keys_are_harmless() {
        let still = json!({"threshold": 50});
        assert!(matches!(evaluate_effect(&json!({"effects":[]}), F::PaletteDither, &still), Cow::Borrowed(_)));
        for keys in [json!(5), json!({"threshold": "x"}), json!({"threshold": [{"frame": -1, "value": 3}, {"value": 9}, {"frame": 1e30, "value": "a"}]})] {
            let s = stack(json!({"duration": 1e300, "fps": f64::NAN.to_string(), "loopEnd": -5}), keys, usize::MAX);
            let _ = evaluate_effect(&s, F::PaletteDither, &s["effects"][0]["params"]);
        }
    }

    #[test]
    fn set_and_remove_keys_keep_tracks_sorted() {
        let mut p = Map::new();
        set_key(&mut p, "threshold", 8, json!(30), Some("hold"));
        set_key(&mut p, "threshold", 2, json!(10), None);
        set_key(&mut p, "threshold", 8, json!(40), None);
        let track = &p["keyframes"]["threshold"];
        assert_eq!(track[0]["frame"], 2);
        assert_eq!((track[1]["value"].as_f64(), track[1]["ease"].as_str()), (Some(40.0), Some("hold")));
        remove_key(&mut p, "threshold", 2);
        remove_key(&mut p, "threshold", 8);
        assert!(p.get("keyframes").is_none());
    }
}
