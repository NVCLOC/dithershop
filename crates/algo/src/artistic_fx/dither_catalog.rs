//! Dither Studio screen registry. Keep the first eight IDs in project order.

type Kernel = &'static [(i32, usize, f32)];

pub struct DitherScreen {
    pub id: &'static str,
    pub name: &'static str,
    pub family: &'static str,
    pub(crate) kernel: Kernel,
}

macro_rules! screens {
    ($first:literal, $first_name:literal, $first_family:literal, $first_kernel:expr; $($id:literal, $name:literal, $family:literal, $kernel:expr;)*) => {
        pub const DITHER_SCREENS: &[DitherScreen] = &[
            DitherScreen { id: $first, name: $first_name, family: $first_family, kernel: $first_kernel },
            $(DitherScreen { id: $id, name: $name, family: $family, kernel: $kernel }),*
        ];
        pub(crate) const PALETTE_DITHER_PARAMS: &str = concat!(
            r#"{"algorithm":""#, $first, $("|", $id,)*
            r#"","cellSize":1..32=2,"hiveSpacing":2..32=9,"threshold":0..100=50,"contrast":0..200=100,"brightness":-100..100=0,"saturation":0..200=100,"midtones":-100..100=0,"highlights":-100..100=0,"strength":0..100=100,"colorDepth":2..16=16,"phaseX":-64..64=0,"phaseY":-64..64=0,"noise":0..100=0,"noiseSeed":0..65535=0,"bendAmount":0..400=0,"bendRepeat":1..20=1,"bend":json,"palette":json}"#,
        );
    };
}

screens! {
    "bayer8", "Bayer 8×8", "Ordered", &[];
    "bayer4", "Bayer 4×4", "Ordered", &[];
    "bayer2", "Bayer 2×2", "Ordered", &[];
    "floydSteinberg", "Floyd–Steinberg", "Diffusion", &[(1, 0, 7.0 / 16.0), (-1, 1, 3.0 / 16.0), (0, 1, 5.0 / 16.0), (1, 1, 1.0 / 16.0)];
    "atkinson", "Atkinson", "Diffusion", &[(1, 0, 1.0 / 8.0), (2, 0, 1.0 / 8.0), (-1, 1, 1.0 / 8.0), (0, 1, 1.0 / 8.0), (1, 1, 1.0 / 8.0), (0, 2, 1.0 / 8.0)];
    "stipple", "Stipple", "Pattern", &[];
    "woven", "Woven", "Pattern", &[];
    "threshold", "Threshold", "Pattern", &[];
    "falseFloyd", "False Floyd–Steinberg", "Diffusion", &[(1, 0, 3.0 / 8.0), (0, 1, 3.0 / 8.0), (1, 1, 2.0 / 8.0)];
    "jarvis", "Jarvis–Judice–Ninke", "Diffusion", &[(1, 0, 7.0 / 48.0), (2, 0, 5.0 / 48.0), (-2, 1, 3.0 / 48.0), (-1, 1, 5.0 / 48.0), (0, 1, 7.0 / 48.0), (1, 1, 5.0 / 48.0), (2, 1, 3.0 / 48.0), (-2, 2, 1.0 / 48.0), (-1, 2, 3.0 / 48.0), (0, 2, 5.0 / 48.0), (1, 2, 3.0 / 48.0), (2, 2, 1.0 / 48.0)];
    "stucki", "Stucki", "Diffusion", &[(1, 0, 8.0 / 42.0), (2, 0, 4.0 / 42.0), (-2, 1, 2.0 / 42.0), (-1, 1, 4.0 / 42.0), (0, 1, 8.0 / 42.0), (1, 1, 4.0 / 42.0), (2, 1, 2.0 / 42.0), (-2, 2, 1.0 / 42.0), (-1, 2, 2.0 / 42.0), (0, 2, 4.0 / 42.0), (1, 2, 2.0 / 42.0), (2, 2, 1.0 / 42.0)];
    "burkes", "Burkes", "Diffusion", &[(1, 0, 8.0 / 32.0), (2, 0, 4.0 / 32.0), (-2, 1, 2.0 / 32.0), (-1, 1, 4.0 / 32.0), (0, 1, 8.0 / 32.0), (1, 1, 4.0 / 32.0), (2, 1, 2.0 / 32.0)];
    "sierra", "Sierra", "Diffusion", &[(1, 0, 5.0 / 32.0), (2, 0, 3.0 / 32.0), (-2, 1, 2.0 / 32.0), (-1, 1, 4.0 / 32.0), (0, 1, 5.0 / 32.0), (1, 1, 4.0 / 32.0), (2, 1, 2.0 / 32.0), (-1, 2, 2.0 / 32.0), (0, 2, 3.0 / 32.0), (1, 2, 2.0 / 32.0)];
    "sierraTwo", "Two-row Sierra", "Diffusion", &[(1, 0, 4.0 / 16.0), (2, 0, 3.0 / 16.0), (-2, 1, 1.0 / 16.0), (-1, 1, 2.0 / 16.0), (0, 1, 3.0 / 16.0), (1, 1, 2.0 / 16.0), (2, 1, 1.0 / 16.0)];
    "sierraLite", "Sierra Lite", "Diffusion", &[(1, 0, 2.0 / 4.0), (-1, 1, 1.0 / 4.0), (0, 1, 1.0 / 4.0)];
    "stevenson", "Stevenson–Arce", "Diffusion", &[(2, 0, 32.0 / 200.0), (-3, 1, 12.0 / 200.0), (-1, 1, 26.0 / 200.0), (1, 1, 30.0 / 200.0), (3, 1, 16.0 / 200.0), (-2, 2, 12.0 / 200.0), (0, 2, 26.0 / 200.0), (2, 2, 12.0 / 200.0), (-3, 3, 5.0 / 200.0), (-1, 3, 12.0 / 200.0), (1, 3, 12.0 / 200.0), (3, 3, 5.0 / 200.0)];
    "fan", "Fan", "Diffusion", &[(1, 0, 7.0 / 16.0), (-2, 1, 1.0 / 16.0), (-1, 1, 3.0 / 16.0), (0, 1, 5.0 / 16.0)];
    "shiauFan", "Shiau–Fan", "Diffusion", &[(1, 0, 4.0 / 8.0), (-2, 1, 1.0 / 8.0), (-1, 1, 1.0 / 8.0), (0, 1, 2.0 / 8.0)];
    "shiauFanWide", "Wide Shiau–Fan", "Diffusion", &[(1, 0, 8.0 / 16.0), (-3, 1, 1.0 / 16.0), (-2, 1, 1.0 / 16.0), (-1, 1, 2.0 / 16.0), (0, 1, 4.0 / 16.0)];
    "horizontalDiffusion", "Horizontal feedback", "Diffusion", &[(1, 0, 3.0 / 4.0)];
    "verticalDiffusion", "Vertical feedback", "Diffusion", &[(0, 1, 3.0 / 4.0)];
    "bayer16", "Bayer 16×16", "Ordered", &[];
    "clusterDot", "Clustered dot", "Ordered", &[];
    "diagonalScreen", "Diagonal screen", "Pattern", &[];
    "checkerScreen", "Checker screen", "Pattern", &[];
    "crossScreen", "Cross screen", "Pattern", &[];
    "diamondScreen", "Diamond screen", "Pattern", &[];
    "brickScreen", "Brick screen", "Pattern", &[];
    "rippleScreen", "Ripple screen", "Pattern", &[];
    "waveHorizontal", "Horizontal wave", "Modulation", &[];
    "waveVertical", "Vertical wave", "Modulation", &[];
    "waveRadial", "Radial wave", "Modulation", &[];
    "waveInterference", "Wave interference", "Modulation", &[];
    "waveSpiral", "Spiral wave", "Modulation", &[];
    "modulatedFeedbackX", "Modulated Feedback X", "Modulation", &[(1, 0, 7.0 / 16.0), (-1, 1, 3.0 / 16.0), (0, 1, 5.0 / 16.0), (1, 1, 1.0 / 16.0)];
    "honeycomb", "Honeycomb Grid", "Ordered", &[];
    "uniformStripeX", "Uniform Stripe X", "Modulation", &[];
    "uniformStripeY", "Uniform Stripe Y", "Modulation", &[];
    // Added in Dithershop 1.0.2; appended so saved choice indices keep their meaning.
    "pigeon", "Pigeon", "Diffusion", &[(1, 0, 2.0 / 14.0), (2, 0, 1.0 / 14.0), (-2, 1, 1.0 / 14.0), (-1, 1, 2.0 / 14.0), (0, 1, 2.0 / 14.0), (1, 1, 2.0 / 14.0), (2, 1, 1.0 / 14.0), (-2, 2, 1.0 / 14.0), (0, 2, 1.0 / 14.0), (2, 2, 1.0 / 14.0)];
    "atkinsonWide", "Wide Atkinson", "Diffusion", &[(1, 0, 0.1), (2, 0, 0.1), (3, 0, 0.1), (-1, 1, 0.1), (0, 1, 0.1), (1, 1, 0.1), (0, 2, 0.1), (0, 3, 0.1)];
    "floydLight", "Light Floyd–Steinberg", "Diffusion", &[(1, 0, 7.0 / 32.0), (-1, 1, 3.0 / 32.0), (0, 1, 5.0 / 32.0), (1, 1, 1.0 / 32.0)];
    "diagonalDiffusion", "Diagonal feedback", "Diffusion", &[(1, 1, 3.0 / 4.0)];
    "crossDiffusion", "Cross diffusion", "Diffusion", &[(1, 0, 0.25), (0, 1, 0.25), (-1, 1, 0.125), (1, 1, 0.125)];
    "bayer3", "Bayer 3×3", "Ordered", &[];
    "halftone45", "45° halftone", "Ordered", &[];
    "squareDot", "Square dot", "Ordered", &[];
    "hexDot", "Hex dot", "Ordered", &[];
    "organicDot", "Organic dot", "Ordered", &[];
    "interleavedGradient", "Interleaved gradient", "Ordered", &[];
    "r2Sequence", "R2 sequence", "Ordered", &[];
    "grainScreen", "Grain screen", "Pattern", &[];
    "lineScreenH", "Horizontal lines", "Pattern", &[];
    "lineScreenV", "Vertical lines", "Pattern", &[];
    "crossHatch", "Cross hatch", "Pattern", &[];
    "concentric", "Concentric rings", "Pattern", &[];
    "triangleGrid", "Triangle grid", "Pattern", &[];
    "zigzag", "Zigzag", "Pattern", &[];
    "scales", "Scales", "Pattern", &[];
    "starScreen", "Star screen", "Pattern", &[];
    "rayScreen", "Ray screen", "Modulation", &[];
    "plaidWave", "Plaid wave", "Modulation", &[];
    "warpedWave", "Warped wave", "Modulation", &[];
    "diagonalWave", "Diagonal wave", "Modulation", &[];
}
