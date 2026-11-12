//! The learned Select Subject model (native builds): runs a salient-object network with
//! tract (pure Rust ONNX inference) and installs it in `photocraft_algo::segment::ai`.
//!
//! Two models, both trained by their authors and released under Apache-2.0:
//! - **Fast** (bundled): U²-Net-P (X. Qin et al., "U²-Net: Going Deeper with Nested U-Structure
//!   for Salient Object Detection", 2020), 4.6 MB, 320 × 320 input, about a second on a CPU.
//! - **Quality** (downloaded on request, [`download_quality`]): IS-Net general use (X. Qin et
//!   al., "Highly Accurate Dichotomous Image Segmentation", ECCV 2022), 179 MB, 1024 × 1024,
//!   a few seconds, much finer outlines. Fetched from a pinned URL and checked by SHA-256. When
//!   present it runs together with the fast model (see [`Chooser`]'s `predict`).
//!
//! Both are the ONNX exports published by the rembg project (MIT). The model is loaded lazily on
//! first use, so starting the app costs nothing.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use photocraft_algo::segment::RgbImage;
use photocraft_algo::segment::ai::{SubjectModel, set_subject_model};
use tract_onnx::prelude::*;

/// The bundled fast model.
static FAST_ONNX: &[u8] = include_bytes!("../../../assets/models/u2netp.onnx");

/// The quality model's file name in the models folder, its download and its checksum.
pub const QUALITY_FILE: &str = "isnet-general-use.onnx";
pub const QUALITY_URL: &str = "https://github.com/danielgatis/rembg/releases/download/v0.0.0/isnet-general-use.onnx";
pub const QUALITY_SHA256: &str = "60920e99c45464f2ba57bee2ad08c919a52bbf852739e96947fbb4358c0d964a";
pub const QUALITY_BYTES: u64 = 178_648_008;

/// Which model Select Subject uses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    /// Quality when it has been downloaded, else fast.
    Auto = 0,
    Fast = 1,
    Quality = 2,
    /// The colour-based method only.
    Classic = 3,
}

impl Choice {
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "auto" => Self::Auto,
            "fast" => Self::Fast,
            "quality" => Self::Quality,
            "classic" => Self::Classic,
            _ => return None,
        })
    }
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Fast => "fast",
            Self::Quality => "quality",
            Self::Classic => "classic",
        }
    }
    fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::Fast,
            2 => Self::Quality,
            3 => Self::Classic,
            _ => Self::Auto,
        }
    }
}

static CHOICE: AtomicU8 = AtomicU8::new(Choice::Auto as u8);
static MODELS_DIR: OnceLock<PathBuf> = OnceLock::new();

/// The file that remembers the choice between runs.
const CHOICE_FILE: &str = "subject-model.txt";

/// The folder downloaded models live in, when the app set one.
pub fn models_dir() -> Option<&'static Path> {
    MODELS_DIR.get().map(PathBuf::as_path)
}

pub fn choice() -> Choice {
    Choice::from_u8(CHOICE.load(Ordering::Relaxed))
}

/// Sets the choice, and remembers it in the models folder.
pub fn set_choice(c: Choice) {
    CHOICE.store(c as u8, Ordering::Relaxed);
    if let Some(dir) = models_dir() {
        let _ = std::fs::create_dir_all(dir).and_then(|_| std::fs::write(dir.join(CHOICE_FILE), c.as_str()));
    }
}

/// Where the quality model is (or would be) saved.
pub fn quality_path() -> Option<PathBuf> {
    models_dir().map(|d| d.join(QUALITY_FILE))
}

/// Whether the quality model has been downloaded (and is the expected size).
pub fn quality_available() -> bool {
    quality_path().and_then(|p| std::fs::metadata(p).ok()).is_some_and(|m| m.len() == QUALITY_BYTES)
}

/// Installs the learned Select Subject. `dir` is where downloaded models and the remembered
/// choice live (the app's settings folder + `models`); `None` gives the bundled model only.
pub fn install(dir: Option<PathBuf>) {
    if let Some(d) = dir {
        if let Some(c) = std::fs::read_to_string(d.join(CHOICE_FILE)).ok().and_then(|s| Choice::parse(s.trim())) {
            CHOICE.store(c as u8, Ordering::Relaxed);
        }
        let _ = MODELS_DIR.set(d);
    }
    set_subject_model(Some(Arc::new(Chooser)));
}

/// Picks the model per call, so a download or a changed choice takes effect at once.
struct Chooser;

static FAST: OnceLock<Option<Net>> = OnceLock::new();
static QUALITY: Mutex<Option<Arc<Net>>> = Mutex::new(None);

impl Chooser {
    fn fast(&self) -> Option<&'static Net> {
        FAST.get_or_init(|| Net::load(FAST_ONNX, Kind::Fast).ok()).as_ref()
    }
    fn quality(&self) -> Option<Arc<Net>> {
        let want = match choice() {
            Choice::Classic | Choice::Fast => false,
            Choice::Quality | Choice::Auto => quality_available(),
        };
        if !want {
            return None;
        }
        let mut q = QUALITY.lock().unwrap_or_else(PoisonError::into_inner);
        if q.is_none() {
            *q = quality_path().and_then(|p| std::fs::read(p).ok()).and_then(|b| Net::load(&b, Kind::Quality).ok()).map(Arc::new);
        }
        q.clone()
    }
}

impl SubjectModel for Chooser {
    fn input_px(&self) -> usize {
        // The quality model looks at 1024², the fast one at 320²; sampling generously costs
        // little and helps the larger one.
        if choice() != Choice::Fast && quality_available() { 1024 * 1024 } else { 640 * 640 }
    }
    /// With the quality model, the union (per-pixel maximum) of both: IS-Net draws much finer
    /// outlines and finds every one of several objects, but can drop soft or textured parts (a
    /// cat's fluffy body, a breaking wave) that U²-Net-P keeps.
    fn predict(&self, img: &RgbImage) -> Option<Vec<f32>> {
        if choice() == Choice::Classic {
            return None;
        }
        let fast = self.fast().and_then(|n| n.predict(img));
        let quality = self.quality().and_then(|n| n.predict(img));
        match (fast, quality) {
            (Some(f), Some(q)) if f.len() == q.len() => Some(f.iter().zip(&q).map(|(a, b)| a.max(*b)).collect()),
            (f, q) => q.or(f),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Fast,
    Quality,
}

impl Kind {
    fn size(self) -> usize {
        match self {
            Kind::Fast => 320,
            Kind::Quality => 1024,
        }
    }
    fn norm(self) -> ([f32; 3], [f32; 3]) {
        match self {
            Kind::Fast => ([0.485, 0.456, 0.406], [0.229, 0.224, 0.225]),
            Kind::Quality => ([0.5; 3], [1.0; 3]),
        }
    }
}

type Plan = SimplePlan<TypedFact, Box<dyn TypedOp>, Graph<TypedFact, Box<dyn TypedOp>>>;

/// A loaded network.
#[derive(Clone)]
pub struct Net {
    plan: Arc<Plan>,
    kind: Kind,
}

impl Net {
    /// Loads an ONNX salient-object network from its bytes.
    pub fn load(bytes: &[u8], kind: Kind) -> TractResult<Net> {
        let onnx = tract_onnx::onnx();
        let mut proto = onnx.proto_model_for_read(&mut std::io::Cursor::new(bytes))?;
        let size = kind.size();
        fix_resizes(&onnx, &mut proto, size)?;
        let plan = onnx
            .model_for_proto_model(&proto)?
            .with_input_fact(0, f32::fact([1, 3, size, size]).into())?
            .into_typed()?
            .into_decluttered()?
            .into_optimized()?
            .into_runnable()?;
        Ok(Net { plan: Arc::new(plan), kind })
    }

    /// The bundled fast model.
    pub fn fast() -> TractResult<Net> {
        Net::load(FAST_ONNX, Kind::Fast)
    }

    /// Foreground probability for each pixel of `img` (min-max normalised, as the models'
    /// authors do), at `img`'s size. `None` for an empty image or a failed run.
    pub fn predict(&self, img: &RgbImage) -> Option<Vec<f32>> {
        if img.w == 0 || img.h == 0 || img.px.len() != img.w * img.h {
            return None;
        }
        let size = self.kind.size();
        let (mean, std) = self.kind.norm();
        let input = resize_rgb(img, size);
        let tensor: Tensor = tract_ndarray::Array4::from_shape_fn((1, 3, size, size), |(_, c, y, x)| {
            let v = input.get(y * size + x).map_or(0.0, |p| p[c.min(2)]);
            (v - mean[c.min(2)]) / std[c.min(2)]
        })
        .into();
        let out = self.plan.run(tvec!(tensor.into())).ok()?;
        let view = out.first()?.to_array_view::<f32>().ok()?;
        let flat: Vec<f32> = view.iter().copied().collect();
        if flat.len() < size * size {
            return None;
        }
        let map = &flat[..size * size];
        let (lo, hi) = map.iter().fold((f32::MAX, f32::MIN), |(a, b), v| (a.min(*v), b.max(*v)));
        if !lo.is_finite() || !hi.is_finite() {
            return None;
        }
        let span = (hi - lo).max(1e-6);
        let norm: Vec<f32> = map.iter().map(|v| ((v - lo) / span).clamp(0.0, 1.0)).collect();
        Some(photocraft_algo::segment::ai::resample(&norm, size, size, img.w, img.h))
    }
}

/// `img` stretched to `size` × `size` (bilinear), as the networks expect.
fn resize_rgb(img: &RgbImage, size: usize) -> Vec<[f32; 3]> {
    let chans: Vec<Vec<f32>> =
        (0..3).map(|c| photocraft_algo::segment::ai::resample(&img.px.iter().map(|p| p[c]).collect::<Vec<_>>(), img.w, img.h, size, size)).collect();
    (0..size * size).map(|i| [0, 1, 2].map(|c| chans[c].get(i).copied().unwrap_or(0.0))).collect()
}

/// Makes U²-Net-style Resize nodes runnable in tract: `pytorch_half_pixel` becomes the
/// equivalent `half_pixel`, and a Resize sized by a computed `sizes` input gets a constant
/// `scales` input instead (tract skips a resize whose `scales` input is present but empty). The
/// scales come from tract's own shape analysis of the graph at the fixed input size.
fn fix_resizes(onnx: &tract_onnx::Onnx, proto: &mut tract_onnx::pb::ModelProto, size: usize) -> TractResult<()> {
    let Some(graph) = proto.graph.as_mut() else { return Ok(()) };
    for n in graph.node.iter_mut().filter(|n| n.op_type == "Resize") {
        for a in n.attribute.iter_mut().filter(|a| a.name == "coordinate_transformation_mode" && a.s == b"pytorch_half_pixel") {
            a.s = b"half_pixel".to_vec();
        }
    }
    let sized: Vec<String> =
        graph.node.iter().filter(|n| n.op_type == "Resize" && n.input.get(3).is_some_and(|s| !s.is_empty())).map(|n| n.name.clone()).collect();
    if sized.is_empty() {
        return Ok(());
    }
    let typed = onnx.model_for_proto_model(proto)?.with_input_fact(0, f32::fact([1, 3, size, size]).into())?.into_typed()?;
    let mut scales = std::collections::HashMap::new();
    for node in typed.nodes().iter().filter(|n| sized.contains(&n.name)) {
        let Some(first) = node.inputs.first() else { continue };
        let input = typed.outlet_fact(*first)?.shape.as_concrete().map(|s| s.to_vec());
        let output = node.outputs.first().and_then(|o| o.fact.shape.as_concrete().map(|s| s.to_vec()));
        if let (Some(i), Some(o)) = (input, output) {
            scales.insert(node.name.clone(), i.iter().zip(&o).map(|(a, b)| *b as f32 / (*a).max(1) as f32).collect::<Vec<f32>>());
        }
    }
    let Some(graph) = proto.graph.as_mut() else { return Ok(()) };
    for n in graph.node.iter_mut().filter(|n| sized.contains(&n.name)) {
        if let Some(sc) = scales.get(&n.name) {
            let name = format!("{}__scales", n.name);
            graph.initializer.push(tract_onnx::pb::TensorProto {
                name: name.clone(),
                dims: vec![sc.len() as i64],
                data_type: 1,
                float_data: sc.clone(),
                ..Default::default()
            });
            n.input.truncate(3);
            if let Some(slot) = n.input.get_mut(2) {
                *slot = name;
            }
        }
    }
    Ok(())
}

/// Downloads the quality model into the models folder, reporting progress (`0..=1`) through
/// `progress` and stopping when `cancelled` says so. The file is written under a temporary name
/// and kept only when its SHA-256 matches.
pub fn download_quality(progress: &dyn Fn(f32), cancelled: &dyn Fn() -> bool) -> Result<PathBuf, String> {
    use sha2::Digest;
    use std::io::{Read, Write};
    let dir = models_dir().ok_or("no settings folder to keep the model in")?;
    std::fs::create_dir_all(dir).map_err(|e| format!("could not create {}: {e}", dir.display()))?;
    let dest = dir.join(QUALITY_FILE);
    let part = dir.join(format!("{QUALITY_FILE}.part"));
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_connect(Some(std::time::Duration::from_secs(20)))
        .user_agent("Dithershop")
        .tls_config(ureq::tls::TlsConfig::builder().root_certs(ureq::tls::RootCerts::PlatformVerifier).build())
        .build()
        .into();
    let mut reply = agent.get(QUALITY_URL).call().map_err(|e| format!("could not download the model: {e}"))?;
    let mut reader = reply.body_mut().with_config().limit(QUALITY_BYTES + 1).reader();
    let mut file = std::fs::File::create(&part).map_err(|e| format!("could not write {}: {e}", part.display()))?;
    let mut hash = sha2::Sha256::new();
    let mut buf = vec![0u8; 1 << 16];
    let mut got = 0u64;
    let result = loop {
        if cancelled() {
            break Err("cancelled".to_string());
        }
        match reader.read(&mut buf) {
            Ok(0) => break Ok(()),
            Ok(n) => {
                let Some(chunk) = buf.get(..n) else { break Err("read error".into()) };
                hash.update(chunk);
                if let Err(e) = file.write_all(chunk) {
                    break Err(format!("could not write the model: {e}"));
                }
                got = got.saturating_add(n as u64);
                progress((got as f64 / QUALITY_BYTES as f64).min(1.0) as f32);
            }
            Err(e) => break Err(format!("download interrupted: {e}")),
        }
    };
    drop(file);
    let digest: String = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
    let result = result.and_then(|_| {
        if got != QUALITY_BYTES || digest != QUALITY_SHA256 {
            Err(format!("the downloaded model is not the expected file ({got} bytes); nothing was installed"))
        } else {
            std::fs::rename(&part, &dest).map_err(|e| format!("could not save the model: {e}"))
        }
    });
    if result.is_err() {
        let _ = std::fs::remove_file(&part);
    }
    result.map(|_| {
        *QUALITY.lock().unwrap_or_else(PoisonError::into_inner) = None;
        dest
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bundled_model_finds_a_centred_object() {
        let net = Net::fast().expect("bundled model loads");
        // A dark disc on a light textured backdrop.
        let img = RgbImage::from_fn(160, 120, |x, y| {
            let (dx, dy) = (x as f32 - 80.0, y as f32 - 60.0);
            if dx * dx + dy * dy < 30.0 * 30.0 { [0.8, 0.15, 0.1] } else { [0.85 + 0.05 * ((x / 7 + y / 5) % 2) as f32, 0.85, 0.8] }
        });
        let p = net.predict(&img).expect("a map");
        assert_eq!(p.len(), 160 * 120);
        let centre = p[60 * 160 + 80];
        let corner = p[5 * 160 + 5];
        assert!(centre > 0.5 && corner < 0.5, "centre {centre} corner {corner}");
    }

    #[test]
    fn bad_input_is_refused_not_a_panic() {
        let net = Net::fast().expect("bundled model loads");
        assert!(net.predict(&RgbImage { w: 0, h: 0, px: vec![] }).is_none());
        assert!(net.predict(&RgbImage { w: 4, h: 4, px: vec![[0.0; 3]; 3] }).is_none());
        assert!(net.predict(&RgbImage::new(1, 1)).is_some());
        assert!(Net::load(b"not a model", Kind::Fast).is_err());
    }

    #[test]
    fn choices_round_trip() {
        for c in [Choice::Auto, Choice::Fast, Choice::Quality, Choice::Classic] {
            assert_eq!(Choice::parse(c.as_str()), Some(c));
            assert_eq!(Choice::from_u8(c as u8), c);
        }
        assert_eq!(Choice::parse("best"), None);
    }
}
