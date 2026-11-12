//! Dither Studio's built-in presets: palettes (grouped), single swatches, named hues and whole
//! "looks" (complete effect stacks). The studio's menus and agents (`dither.presets.list`) read
//! the same lists. All colors and names here are original choices; a few palettes follow the
//! publicly documented colors of old display hardware and are named by what they look like.

use serde_json::{Value, json};

use crate::commands::CommandSpec;
use crate::{Result, Session};

type Palette = (&'static str, &'static [&'static str]);

/// Palette presets by group, darkest color first. Every palette has 2–16 colors.
pub const PALETTE_GROUPS: &[(&str, &[Palette])] = &[
    (
        "Two-ink",
        &[
            ("Newsprint", &["#11141d", "#f4efda"]),
            ("Ink & Paper", &["#1a1712", "#f1e9d8"]),
            ("Blueprint Mono", &["#0f2350", "#e6eefc"]),
            ("Phosphor", &["#10251e", "#75f39e"]),
            ("Amber Terminal", &["#1a0f00", "#ffb000"]),
            ("Cyan Terminal", &["#001418", "#5ff4ff"]),
            ("Crimson Mono", &["#1a0205", "#e01a3c"]),
            ("Coffee & Cream", &["#2b1b12", "#f3e6cf"]),
            ("Mint Mono", &["#0e1f1a", "#b8ffe0"]),
            ("Lilac Mono", &["#1d1530", "#e3d4ff"]),
            ("Navy & Cream", &["#1b2340", "#f2ead8"]),
            ("Forest & Pink", &["#0f3d2e", "#ffb3c7"]),
            ("One Bit", &["#000000", "#ffffff"]),
        ],
    ),
    (
        "Retro screens",
        &[
            ("Pocket LCD", &["#192d26", "#355843", "#709253", "#b8c477"]),
            ("Pocket Mint", &["#0f380f", "#306230", "#8bac0f", "#9bbc0f"]),
            ("Cyan & Magenta", &["#000000", "#55ffff", "#ff55ff", "#ffffff"]),
            ("Green, Red & Yellow", &["#000000", "#55ff55", "#ff5555", "#ffff55"]),
            ("Teletext", &["#000000", "#ff0000", "#00ff00", "#ffff00", "#0000ff", "#ff00ff", "#00ffff", "#ffffff"]),
            (
                "Fantasy Console 16",
                &[
                    "#000000", "#1d2b53", "#7e2553", "#008751", "#ab5236", "#5f574f", "#c2c3c7", "#fff1e8", "#ff004d", "#ffa300", "#ffec27", "#00e436",
                    "#29adff", "#83769c", "#ff77a8", "#ffccaa",
                ],
            ),
            ("Green CRT", &["#020a04", "#0b3d17", "#1f8a3a", "#7dff9c"]),
            ("Amber CRT", &["#0d0700", "#4a2600", "#b36b00", "#ffc24a"]),
        ],
    ),
    (
        "Neon & synth",
        &[
            ("Dusk Violet", &["#191629", "#4b3768", "#ba5c85", "#f4bca0"]),
            ("Synthwave", &["#12071f", "#3d0f5c", "#ff2a6d", "#ff9e3d", "#05d9e8"]),
            ("Vaporwave", &["#1b1036", "#6c2bd9", "#ff71ce", "#01cdfe", "#b9f6ca"]),
            ("Cyber Night", &["#0b0b16", "#2b0f54", "#ab1f65", "#ff4f69", "#fff36d"]),
            ("Miami", &["#120a24", "#ff3c8e", "#35e0ff", "#fdf2ff"]),
            ("Acid", &["#0a0a0a", "#3b3b98", "#c6ff00", "#ff00e5"]),
            ("Laser Grid", &["#050014", "#4d00b3", "#ff00a0", "#00f0ff", "#ffffff"]),
        ],
    ),
    (
        "Y2K & aero",
        &[
            ("Frutiger Aero", &["#062a3a", "#0e6e8c", "#3fb8e0", "#a8f0ff", "#f2fff8"]),
            ("Ice Blue", &["#05070c", "#1b2f4d", "#9cc6ef", "#c8d8f0", "#ffffff"]),
            ("Pale Lime", &["#04161a", "#0d3b2e", "#2e8f6a", "#8fe07a", "#d8ff9a", "#f4ffe8"]),
            ("Bubble Glass", &["#0a2440", "#2a7fd4", "#7fd8ff", "#e6fbff"]),
            ("Chrome", &["#0c0f14", "#3a4350", "#8a96a8", "#d7dee8", "#ffffff"]),
            ("Translucent Mint", &["#0d2b26", "#2aa38a", "#9fffe0", "#f0fff9"]),
            ("Y2K Pink", &["#2a0a26", "#d6339f", "#ff9be0", "#fff0fb"]),
        ],
    ),
    (
        "Warm & film",
        &[
            ("Hot Metal", &["#271a21", "#9c352a", "#e07a38", "#fce2ad"]),
            ("Amber Glow", &["#070504", "#3b1f0c", "#b8641d", "#ffc56b", "#fff4dc"]),
            ("Sepia", &["#1e140c", "#5a3d24", "#a7825a", "#e9d6b4"]),
            ("Golden Hour Film", &["#1c140a", "#7a4a12", "#d99a2b", "#ffd88a", "#fff6e0"]),
            ("Sunset", &["#1a0b2e", "#6b1d5c", "#e2475b", "#ff9a3c", "#ffe08a"]),
            ("Ember", &["#120403", "#5c1208", "#d23c12", "#ff9a3c", "#ffe5b0"]),
            ("Faded Instant", &["#2b2a33", "#6f6577", "#c59a86", "#efd9c2", "#f8f1e6"]),
            ("Desert", &["#2a1a12", "#8c4a2f", "#d98c5f", "#f2c38b", "#fbe9cf"]),
        ],
    ),
    (
        "Cool & night",
        &[
            ("Blueprint", &["#141d36", "#314b86", "#78c4e8", "#f5efd8"]),
            ("Electric Night", &["#02030a", "#0a1a6b", "#2f6bff", "#9cc4ff", "#eaf3ff"]),
            ("Midnight", &["#050816", "#111d4a", "#2c4fa3", "#6f9cff"]),
            ("Deep Sea", &["#021018", "#063a4f", "#0f7c8c", "#5fd3c6", "#d6fff7"]),
            ("Arctic", &["#0b1a24", "#3d6b85", "#9cc9dd", "#e8f6fb"]),
            ("Storm", &["#0d1117", "#2d3748", "#718096", "#cbd5e0"]),
            ("Moonlight", &["#0a0e1f", "#3b4a7a", "#a3b5e8", "#f2f5ff"]),
        ],
    ),
    (
        "Reds & pinks",
        &[
            ("Crimson Glass", &["#120306", "#7a0a1a", "#c8102e", "#ff6b81", "#f3d9dc"]),
            ("Rose", &["#2a0f1a", "#8c2f4f", "#e57a9a", "#ffd6e2"]),
            ("Bubblegum", &["#2b0b3f", "#ff4fa3", "#ffb3d9", "#fff0f7"]),
            ("Blood Moon", &["#0a0000", "#4a0000", "#a30000", "#ff3b1f"]),
            ("Fireworks", &["#030208", "#1b0b2e", "#6b1d5c", "#ff3d6e", "#ffb347", "#fff2d6"]),
        ],
    ),
    (
        "Nature",
        &[
            ("Forest", &["#0b1a10", "#1f4d2b", "#4f8a3c", "#a8cf6b", "#eef7d6"]),
            ("Moss", &["#1c2414", "#4b5d2a", "#8a9a4b", "#d2d8a7"]),
            ("Ocean", &["#03141f", "#0a4d6e", "#1a8fb3", "#7fd4e6", "#e8fbff"]),
            ("Autumn", &["#1f0f08", "#6b2e12", "#c2621f", "#e8a13a", "#f7dca0"]),
            ("Lavender Field", &["#1e1633", "#4b3b7a", "#8f7ccf", "#cfc2f2", "#f6f2ff"]),
            ("Cherry Blossom", &["#2b1a22", "#a04f6e", "#f2a7c0", "#fde6ef", "#ffffff"]),
            ("Dusk Sky", &["#0b0e1a", "#27304f", "#5c6f9c", "#a7b6d6", "#ffd6a0", "#ff7a59"]),
        ],
    ),
    (
        "Print & riso",
        &[
            ("Riso Blue & Pink", &["#1a1a1a", "#0078bf", "#ff48b0", "#f4efe6"]),
            ("Riso Teal & Orange", &["#20201f", "#00838a", "#ff6c2f", "#f6f0e4"]),
            ("Riso Yellow & Purple", &["#1d1b24", "#765ba7", "#ffe800", "#f7f3e8"]),
            ("Process Inks", &["#000000", "#00aeef", "#ec008c", "#fff200", "#ffffff"]),
            ("Comic", &["#000000", "#0057b8", "#e4002b", "#ffd100", "#ffffff"]),
            ("Zine Photocopy", &["#121212", "#6b6b6b", "#eeeeea"]),
        ],
    ),
    (
        "Greys",
        &[
            ("Greys 4", &["#000000", "#555555", "#aaaaaa", "#ffffff"]),
            ("Greys 8", &["#000000", "#242424", "#494949", "#6d6d6d", "#929292", "#b6b6b6", "#dbdbdb", "#ffffff"]),
            ("Warm Charcoal", &["#161412", "#4a4540", "#8c857c", "#d6cfc4", "#faf6ef"]),
            ("Cool Charcoal", &["#101418", "#3e4650", "#848e9a", "#cfd6de", "#f5f8fb"]),
        ],
    ),
];

/// Single colors for ink, glow and background pickers.
pub const SWATCHES: &[(&str, &str)] = &[
    ("Black", "#000000"),
    ("Ink", "#11141d"),
    ("Midnight", "#050816"),
    ("Navy", "#1b2340"),
    ("Charcoal", "#2d3748"),
    ("Grey", "#929292"),
    ("Silver", "#d7dee8"),
    ("Paper", "#f1e9d8"),
    ("Cream", "#fff4dc"),
    ("White", "#ffffff"),
    ("Crimson", "#c8102e"),
    ("Red", "#e01a3c"),
    ("Hot Pink", "#ff2a6d"),
    ("Rose", "#e57a9a"),
    ("Pastel Pink", "#ffd6e2"),
    ("Magenta", "#ff00e5"),
    ("Violet", "#8f5cff"),
    ("Lavender", "#cfc2f2"),
    ("Electric Blue", "#2f6bff"),
    ("Sky", "#9cc4ff"),
    ("Ice", "#c8d8f0"),
    ("Aqua", "#3fb8e0"),
    ("Cyan", "#05d9e8"),
    ("Teal", "#2aa38a"),
    ("Mint", "#9fffe0"),
    ("Phosphor", "#75f39e"),
    ("Green", "#00e436"),
    ("Forest", "#1f4d2b"),
    ("Lime", "#c6ff00"),
    ("Pale Lime", "#d8ff9a"),
    ("Neon Yellow", "#ffec27"),
    ("Gold", "#ffd100"),
    ("Amber", "#ffb000"),
    ("Orange", "#ff9a3c"),
    ("Ember", "#d23c12"),
    ("Sepia", "#a7825a"),
];

/// Named hues (degrees) for the Glow and Light Orbs hue sliders.
pub const HUES: &[(&str, u16)] = &[
    ("Red", 355),
    ("Orange", 25),
    ("Amber", 35),
    ("Gold", 45),
    ("Yellow", 55),
    ("Lime", 85),
    ("Green", 120),
    ("Mint", 150),
    ("Teal", 170),
    ("Cyan", 185),
    ("Ice", 200),
    ("Sky", 210),
    ("Blue", 220),
    ("Indigo", 240),
    ("Violet", 265),
    ("Purple", 285),
    ("Magenta", 300),
    ("Pink", 325),
    ("Rose", 340),
];

/// One complete stack the studio can load in one click.
pub struct Look {
    pub group: &'static str,
    pub name: &'static str,
    /// `{"effects": [{filter, params, visible}]}`, the shape saved stack presets use.
    pub stack: Value,
    /// Added on top of the current stack instead of replacing it (the flare library).
    pub adds: bool,
}

/// A palette preset's colors as a JSON array (empty when the name is unknown, which a test rules out).
pub fn palette(name: &str) -> Value {
    PALETTE_GROUPS.iter().flat_map(|(_, list)| list.iter()).find(|(n, _)| *n == name).map_or_else(|| json!([]), |(_, colors)| json!(colors))
}

fn screen(algorithm: &str, cell: u32, depth: u32, contrast: u32, palette_name: &str) -> Value {
    json!({"filter": "paletteDither", "visible": true, "params": {
        "algorithm": algorithm, "cellSize": cell, "colorDepth": depth, "contrast": contrast, "palette": palette(palette_name)}})
}

fn fx(filter: &str, params: Value) -> Value {
    json!({"filter": filter, "visible": true, "params": params})
}

fn look(group: &'static str, name: &'static str, effects: Vec<Value>) -> Look {
    Look { group, name, stack: json!({"effects": effects}), adds: false }
}

/// A look that moves: its stack loops 48 frames (4 s at 12 fps) with a Motion pattern.
fn moving(pattern: &str, name: &'static str, effects: Vec<Value>) -> Look {
    Look {
        group: "Motion",
        name,
        stack: json!({"effects": effects, "motion": {"fps": 12, "duration": 48, "loop": true, "pattern": pattern, "speed": 1, "amount": 50}}),
        adds: false,
    }
}

/// A single light layer for the flare library: loading it adds it to the current stack.
fn flare(name: &'static str, params: Value) -> Look {
    Look { group: "Flare library", name, stack: json!({"effects": [fx("lensFlare", params)]}), adds: true }
}

/// The flare library: lens flares to add over any stack, each tuned to a common look.
fn flare_library() -> Vec<Look> {
    vec![
        flare(
            "Classic Sun",
            json!({"x": 75, "y": 20, "size": 200, "brightness": 110, "rays": 12, "rayLength": 80, "streak": 40, "ghosts": 6, "halo": 70, "chroma": 40, "tint": 40, "hue": 40}),
        ),
        flare(
            "Anamorphic Blue",
            json!({"x": 50, "y": 45, "size": 150, "brightness": 120, "rays": 0, "streak": 200, "ghosts": 3, "halo": 30, "chroma": 70, "tint": 80, "hue": 210}),
        ),
        flare(
            "Golden Ghosts",
            json!({"x": 20, "y": 25, "size": 160, "brightness": 90, "rays": 6, "rayLength": 50, "streak": 20, "ghosts": 10, "ghostSpread": 140, "halo": 50, "chroma": 60, "tint": 75, "hue": 35}),
        ),
        flare(
            "Starburst",
            json!({"x": 60, "y": 35, "size": 120, "brightness": 140, "rays": 24, "rayLength": 160, "streak": 0, "ghosts": 2, "halo": 20, "chroma": 30, "tint": 20, "hue": 50}),
        ),
        flare(
            "Halo Ring",
            json!({"x": 50, "y": 50, "size": 260, "brightness": 90, "rays": 0, "streak": 0, "ghosts": 4, "halo": 200, "chroma": 100, "tint": 30, "hue": 190}),
        ),
        flare(
            "Neon Pink",
            json!({"x": 30, "y": 70, "size": 140, "brightness": 130, "rays": 8, "rayLength": 70, "streak": 120, "ghosts": 5, "halo": 60, "chroma": 50, "tint": 90, "hue": 320}),
        ),
        flare(
            "Sci-fi Streak",
            json!({"x": 50, "y": 50, "size": 90, "brightness": 160, "rays": 4, "rayLength": 40, "streak": 200, "ghosts": 0, "halo": 0, "tint": 85, "hue": 195}),
        ),
        flare(
            "Soft Window Light",
            json!({"x": 85, "y": 15, "size": 380, "brightness": 70, "rays": 0, "streak": 10, "ghosts": 3, "halo": 40, "chroma": 20, "tint": 50, "hue": 30}),
        ),
        flare(
            "Emerald Glint",
            json!({"x": 40, "y": 30, "size": 70, "brightness": 150, "rays": 16, "rayLength": 110, "streak": 50, "ghosts": 4, "halo": 30, "chroma": 40, "tint": 80, "hue": 140}),
        ),
        flare(
            "Red Dwarf",
            json!({"x": 65, "y": 60, "size": 220, "brightness": 100, "rays": 10, "rayLength": 60, "streak": 30, "ghosts": 7, "halo": 90, "chroma": 60, "tint": 90, "hue": 8}),
        ),
        flare(
            "Twin Suns",
            json!({"x": 30, "y": 30, "size": 120, "brightness": 110, "rays": 12, "rayLength": 90, "streak": 60, "ghosts": 12, "ghostSpread": 200, "halo": 60, "chroma": 50, "tint": 60, "hue": 25}),
        ),
        flare(
            "Ice Spark",
            json!({"x": 55, "y": 40, "size": 60, "brightness": 180, "rays": 32, "rayLength": 200, "streak": 80, "ghosts": 0, "halo": 10, "tint": 60, "hue": 200}),
        ),
    ]
}

/// The built-in looks, grouped as the Looks menu shows them.
pub fn looks() -> Vec<Look> {
    let sine = json!([[0.0, 0.0], [0.25, 0.8], [0.5, 0.0], [0.75, -0.8], [1.0, 0.0]]);
    let mut wave_bend = screen("waveVertical", 3, 5, 150, "Electric Night");
    wave_bend["params"]["bendAmount"] = json!(16);
    wave_bend["params"]["bendRepeat"] = json!(2);
    wave_bend["params"]["bend"] = sine.clone();
    let mut horizon = screen("waveHorizontal", 3, 4, 140, "Sunset");
    horizon["params"]["bendAmount"] = json!(24);
    horizon["params"]["bend"] = sine;
    vec![
        look(
            "Showcase",
            "Blue Wave Glow",
            vec![
                wave_bend,
                fx("glow", json!({"threshold": 55, "radius": 30, "strength": 150, "tint": 60, "hue": 220})),
                fx("lightOrbs", json!({"density": 40, "spacing": 70, "size": 6, "glow": 140, "tint": 80, "hue": 215})),
            ],
        ),
        look(
            "Showcase",
            "Amber Bayer Glow",
            vec![
                screen("bayer8", 2, 5, 135, "Amber Glow"),
                fx("glow", json!({"threshold": 55, "radius": 40, "strength": 260, "tint": 70, "hue": 35})),
                fx("signalLines", json!({"spacing": 4, "strength": 22})),
            ],
        ),
        look("Showcase", "Ice Halftone", vec![screen("clusterDot", 6, 3, 140, "Ice Blue")]),
        look(
            "Showcase",
            "Crimson Bayer",
            vec![screen("bayer4", 2, 5, 130, "Crimson Glass"), fx("phosphorBloom", json!({"threshold": 70, "radius": 6, "strength": 90}))],
        ),
        look(
            "Showcase",
            "Inner Glow",
            vec![fx("glow", json!({"threshold": 45, "radius": 60, "strength": 220, "tint": 60, "hue": 95})), fx("softFocus", json!({"radius": 3}))],
        ),
        look(
            "Showcase",
            "Stipple Fireworks",
            vec![
                screen("stipple", 2, 6, 150, "Fireworks"),
                fx("glow", json!({"threshold": 35, "radius": 60, "strength": 420, "tint": 40, "hue": 340})),
                fx("lightOrbs", json!({"density": 55, "spacing": 54, "size": 8, "glow": 160, "tint": 70, "hue": 330})),
                fx("channelSplit", json!({"distance": 4, "angle": 0, "strength": 70})),
            ],
        ),
        look(
            "Showcase",
            "Dusk Bayer",
            vec![screen("bayer4", 2, 6, 120, "Dusk Sky"), fx("glow", json!({"threshold": 50, "radius": 26, "strength": 140, "tint": 20, "hue": 25}))],
        ),
        look("Print", "Newsprint Halftone", vec![screen("clusterDot", 4, 2, 130, "Newsprint")]),
        look("Print", "Two-Ink Print", vec![screen("atkinson", 2, 2, 135, "Ink & Paper")]),
        look(
            "Print",
            "Riso Blue & Pink",
            vec![screen("clusterDot", 3, 4, 120, "Riso Blue & Pink"), fx("inkBleed", json!({"threshold": 48, "radius": 2, "strength": 40}))],
        ),
        look(
            "Print",
            "Zine Photocopy",
            vec![screen("floydSteinberg", 2, 3, 170, "Zine Photocopy"), fx("inkBleed", json!({"threshold": 40, "radius": 3, "strength": 60}))],
        ),
        look("Print", "Comic Dots", vec![screen("clusterDot", 5, 5, 125, "Comic")]),
        look("Retro screen", "Pocket Handheld", vec![screen("bayer4", 3, 4, 120, "Pocket Mint")]),
        look("Retro screen", "Cyan & Magenta", vec![screen("bayer2", 3, 4, 130, "Cyan & Magenta")]),
        look("Retro screen", "Fantasy Console", vec![screen("bayer4", 2, 16, 110, "Fantasy Console 16")]),
        look(
            "Retro screen",
            "Green Terminal",
            vec![
                fx("characterScreen", json!({"cellSize": 8, "depth": 64, "useSourceColor": false, "foreground": "#7dff9c", "background": "#020a04"})),
                fx("characterGlow", json!({"radius": 4, "strength": 110})),
            ],
        ),
        look(
            "Retro screen",
            "Amber CRT",
            vec![
                screen("bayer8", 2, 4, 130, "Amber CRT"),
                fx("signalLines", json!({"spacing": 3, "strength": 35})),
                fx("phosphorBloom", json!({"threshold": 55, "radius": 6, "strength": 130})),
            ],
        ),
        look(
            "Glitch",
            "VHS Tape",
            vec![
                screen("bayer4", 2, 8, 115, "Synthwave"),
                fx("channelSplit", json!({"distance": 5, "angle": 0, "strength": 80})),
                fx("signalLines", json!({"spacing": 3, "strength": 28})),
                fx("signalTear", json!({"spacing": 12, "distance": 14, "strength": 60, "seed": 7})),
            ],
        ),
        look(
            "Glitch",
            "Broken JPEG",
            vec![fx("blockCompression", json!({"strength": 80})), fx("channelSplit", json!({"distance": 3, "angle": 90, "strength": 70}))],
        ),
        look(
            "Glitch",
            "Acid Signal",
            vec![screen("rippleScreen", 3, 4, 150, "Acid"), fx("signalTear", json!({"spacing": 8, "distance": 20, "strength": 80, "seed": 3}))],
        ),
        look(
            "Glow",
            "Neon Night",
            vec![screen("bayer8", 2, 5, 140, "Cyber Night"), fx("glow", json!({"threshold": 50, "radius": 40, "strength": 300, "tint": 50, "hue": 320}))],
        ),
        look(
            "Glow",
            "Dreamy Orbs",
            vec![
                fx("softFocus", json!({"radius": 6})),
                fx("lightOrbs", json!({"density": 60, "spacing": 50, "size": 10, "glow": 170, "tint": 60, "hue": 200})),
            ],
        ),
        look(
            "Glow",
            "Frutiger Aero",
            vec![screen("atkinson", 2, 5, 115, "Frutiger Aero"), fx("glow", json!({"threshold": 50, "radius": 36, "strength": 180, "tint": 50, "hue": 190}))],
        ),
        look(
            "Flare & sky",
            "Sunburst Flare",
            vec![
                fx(
                    "lensFlare",
                    json!({"x": 72, "y": 22, "size": 230, "brightness": 120, "rays": 14, "rayLength": 70, "streak": 40, "ghosts": 6, "halo": 80, "chroma": 50, "tint": 55, "hue": 40}),
                ),
                fx("glow", json!({"threshold": 70, "radius": 30, "strength": 120, "tint": 30, "hue": 40})),
            ],
        ),
        look(
            "Flare & sky",
            "Anamorphic Night",
            vec![
                fx(
                    "lensFlare",
                    json!({"x": 50, "y": 40, "size": 160, "brightness": 110, "rays": 4, "rayLength": 60, "streak": 190, "ghosts": 3, "halo": 40, "chroma": 70, "tint": 70, "hue": 210}),
                ),
                fx("phosphorBloom", json!({"threshold": 60, "radius": 8, "strength": 110})),
            ],
        ),
        look(
            "Flare & sky",
            "Golden Hour",
            vec![
                fx(
                    "sky",
                    json!({"blend": "screen", "amount": 55, "horizon": 70, "haze": 60, "sunX": 70, "sunY": 60, "sunSize": 50, "palette": palette("Golden Hour Film")}),
                ),
                fx("lensFlare", json!({"x": 70, "y": 60, "size": 140, "brightness": 90, "rays": 10, "ghosts": 5, "tint": 70, "hue": 35})),
                fx("particles", json!({"kind": "dust", "density": 45, "spacing": 24, "size": 3, "brightness": 90, "tint": 60, "hue": 40})),
            ],
        ),
        look(
            "Flare & sky",
            "Northern Lights",
            vec![
                fx("sky", json!({"blend": "normal", "amount": 45, "horizon": 85, "haze": 20, "sunSize": 0, "palette": palette("Midnight")})),
                fx("aurora", json!({"height": 55, "spread": 40, "waves": 5, "intensity": 140, "rays": 70, "hue": 140, "hue2": 285})),
                fx("particles", json!({"kind": "stars", "density": 55, "spacing": 22, "size": 2, "brightness": 110, "tint": 20, "hue": 210})),
            ],
        ),
        look(
            "Flare & sky",
            "Retro Sun",
            vec![
                screen("waveHorizontal", 3, 5, 130, "Sunset"),
                fx(
                    "sky",
                    json!({"blend": "screen", "amount": 45, "horizon": 62, "haze": 50, "sunX": 50, "sunY": 55, "sunSize": 110, "palette": palette("Sunset")}),
                ),
            ],
        ),
        look(
            "Flare & sky",
            "Starfield",
            vec![
                fx("particles", json!({"kind": "stars", "density": 75, "spacing": 18, "size": 3, "brightness": 220, "tint": 30, "hue": 215})),
                fx("glow", json!({"threshold": 60, "radius": 12, "strength": 120, "tint": 40, "hue": 215})),
            ],
        ),
        look(
            "Flare & sky",
            "Bokeh Dream",
            vec![
                fx("softFocus", json!({"radius": 5})),
                fx("particles", json!({"kind": "bokeh", "density": 40, "spacing": 70, "size": 22, "variation": 80, "brightness": 80, "tint": 60, "hue": 320})),
            ],
        ),
        look(
            "Flare & sky",
            "Snowfall",
            vec![fx("particles", json!({"kind": "snow", "density": 55, "spacing": 28, "size": 4, "variation": 80, "brightness": 90, "tint": 10}))],
        ),
        look(
            "Flare & sky",
            "Sparkle Pop",
            vec![
                fx("particles", json!({"kind": "sparkle", "density": 25, "spacing": 90, "size": 7, "brightness": 130, "tint": 50, "hue": 190})),
                fx("glow", json!({"threshold": 55, "radius": 20, "strength": 140, "tint": 40, "hue": 190})),
            ],
        ),
        look(
            "Glitch",
            "Pixel Sort Melt",
            vec![
                fx("pixelSort", json!({"threshold": 30, "length": 320, "direction": "vertical", "order": "bright", "strength": 100})),
                fx("channelSplit", json!({"distance": 3, "angle": 0, "strength": 60})),
            ],
        ),
        look(
            "Glitch",
            "Datamosh",
            vec![
                fx("pixelate", json!({"cellSize": 16, "mix": 55})),
                fx("blockCompression", json!({"strength": 75})),
                fx("waveDisplace", json!({"amplitude": 10, "wavelength": 60, "split": 4})),
            ],
        ),
        look("Glitch", "Cheap Lens", vec![fx("chromaticAberration", json!({"amount": 12, "falloff": 70})), fx("softFocus", json!({"radius": 2}))]),
        look(
            "Glitch",
            "Signal Wobble",
            vec![
                screen("bayer4", 2, 6, 120, "Vaporwave"),
                fx("waveDisplace", json!({"amplitude": 14, "wavelength": 90, "split": 6})),
                fx("signalLines", json!({"spacing": 3, "strength": 25})),
            ],
        ),
        look("Retro screen", "8-bit Mosaic", vec![fx("pixelate", json!({"cellSize": 14, "mix": 100})), screen("bayer4", 1, 16, 110, "Fantasy Console 16")]),
        look("Print", "Posterized Pop", vec![fx("posterize", json!({"levels": 4, "strength": 100})), screen("clusterDot", 3, 5, 120, "Comic")]),
        look("Waves", "Sunset Horizon", vec![horizon, fx("glow", json!({"threshold": 60, "radius": 24, "strength": 140}))]),
        look("Waves", "Spiral Signal", vec![screen("waveSpiral", 3, 4, 140, "Vaporwave")]),
        moving(
            "reveal",
            "Typing ASCII",
            vec![
                fx("characterScreen", json!({"cellSize": 10, "depth": 64, "revealOrder": "rows", "invert": true, "useSourceColor": false, "foreground": "#7dff9c", "background": "#020a04"})),
                fx("glow", json!({"threshold": 55, "radius": 14, "strength": 110, "tint": 60, "hue": 140})),
            ],
        ),
        moving(
            "scan",
            "Falling Snow",
            vec![fx("particles", json!({"kind": "snow", "density": 60, "spacing": 30, "size": 4, "variation": 80, "brightness": 100, "tint": 10}))],
        ),
        moving(
            "drift",
            "Drifting Stars",
            vec![
                fx("particles", json!({"kind": "stars", "density": 70, "spacing": 20, "size": 3, "brightness": 200, "tint": 30, "hue": 215})),
                fx("glow", json!({"threshold": 60, "radius": 12, "strength": 110, "tint": 40, "hue": 215})),
            ],
        ),
        look(
            "Waves",
            "Radial Pulse",
            vec![screen("waveRadial", 3, 4, 140, "Deep Sea"), fx("glow", json!({"threshold": 55, "radius": 30, "strength": 160, "hue": 185, "tint": 50}))],
        ),
    ]
    .into_iter()
    .chain(flare_library())
    .collect()
}

/// `dither.presets.list`: every built-in palette, look, swatch and hue, for agents and scripts.
fn list(_: &mut Session, _: &Value) -> Result<Value> {
    let palettes: Vec<Value> = PALETTE_GROUPS
        .iter()
        .flat_map(|(group, list)| list.iter().map(move |(name, colors)| json!({"group": group, "name": name, "colors": colors})))
        .collect();
    let looks: Vec<Value> = looks().into_iter().map(|l| json!({"group": l.group, "name": l.name, "stack": l.stack, "adds": l.adds})).collect();
    Ok(json!({
        "palettes": palettes,
        "looks": looks,
        "swatches": SWATCHES.iter().map(|(name, hex)| json!({"name": name, "color": hex})).collect::<Vec<_>>(),
        "hues": HUES.iter().map(|(name, hue)| json!({"name": name, "hue": hue})).collect::<Vec<_>>(),
    }))
}

pub fn specs() -> Vec<CommandSpec> {
    vec![CommandSpec {
        id: "dither.presets.list",
        label: "Dither Studio Presets",
        menu: &[],
        shortcut: None,
        params: "{} (returns {palettes:[{group,name,colors}], looks:[{group,name,stack,adds}], swatches:[{name,color}], hues:[{name,hue}]}; pass a look's stack as filter.ditherStudio's effects)",
        enabled: |_| Ok(()),
        run: list,
        journal: false,
    }]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex_ok(h: &str) -> bool {
        h.len() == 7 && h.starts_with('#') && h[1..].chars().all(|c| c.is_ascii_hexdigit())
    }

    #[test]
    fn palettes_swatches_and_hues_are_well_formed() {
        let mut names = std::collections::HashSet::new();
        let mut count = 0;
        for (group, list) in PALETTE_GROUPS {
            assert!(!list.is_empty(), "{group}");
            for (name, colors) in *list {
                assert!(names.insert(*name), "duplicate palette {name}");
                assert!((2..=16).contains(&colors.len()), "{name}");
                assert!(colors.iter().all(|c| hex_ok(c)), "{name}");
                count += 1;
            }
        }
        assert!(count >= 70, "{count} palettes");
        assert!(SWATCHES.iter().all(|(_, c)| hex_ok(c)));
        assert!(HUES.iter().all(|(_, h)| *h < 360));
    }

    #[test]
    fn every_look_uses_real_filters_screens_and_palettes() {
        let screens: Vec<&str> = photocraft_algo::DITHER_SCREENS.iter().map(|s| s.id).collect();
        let all = looks();
        assert!(all.len() >= 25);
        for l in &all {
            let effects = l.stack["effects"].as_array().expect("effects");
            assert!(!effects.is_empty(), "{}", l.name);
            for e in effects {
                let key = e["filter"].as_str().expect("filter");
                assert!(photocraft_algo::GalleryFilter::from_key(key).is_some(), "{}: {key}", l.name);
                if key == "paletteDither" {
                    assert!(screens.contains(&e["params"]["algorithm"].as_str().unwrap_or("")), "{}", l.name);
                    assert!(e["params"]["palette"].as_array().is_some_and(|p| p.len() >= 2), "{}: unknown palette", l.name);
                }
            }
            assert!(super::super::effects_from_json(&l.stack).is_ok_and(|fx| fx.len() == effects.len()), "{}", l.name);
        }
    }

    #[test]
    fn every_look_renders_through_dither_studio() {
        for l in looks() {
            let mut s = Session::new();
            s.execute("file.new", json!({"width": 48, "height": 48, "background": "white"})).unwrap();
            let mut p = l.stack.clone();
            p["target"] = json!("pixels");
            p["ditherStudio"] = json!(true);
            s.execute("filter.ditherStudio", p).unwrap_or_else(|e| panic!("{}: {e}", l.name));
        }
    }

    #[test]
    fn agents_can_list_them() {
        let mut s = Session::new();
        let v = s.execute("dither.presets.list", json!({})).unwrap();
        assert!(v["palettes"].as_array().is_some_and(|a| a.len() >= 70));
        assert!(v["looks"].as_array().is_some_and(|a| a.len() >= 25));
        assert_eq!(palette("no such palette"), json!([]));
    }
}
