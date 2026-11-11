# Dither Studio

**Filter › Dither Studio…** is a full-window workspace for dithering, halftones, character art and glows. Everything you set is a **stack** of effects applied bottom first.

![Dither Studio](images/studio-overview.jpg)

## The studio at a glance

| Area | What it holds |
| --- | --- |
| Preview (left) | The stack at full resolution. Drag to pan when zoomed. |
| Zoom bar (under the preview) | Zoom, **Original** to compare with the source, **Full preview** to hide the columns, and the render time. |
| Library column | **Studio** menu, **Live**/**Refresh**, **Shuffle settings**, **Print and vector**, **MOTION**, and **TREATMENTS** (the screens) with **+ Effect**. |
| Settings column | **Apply stack**, **Cancel**, the selected effect's settings, and the **effect stack** list. |

Set the zoom to **100%** to judge dots. Untick **Live** for heavy stacks and press **Refresh** when ready. Ctrl+Z / Ctrl+Shift+Z undo stack changes.

## Screens

A **screen** is the dither pattern. Pick one under TREATMENTS; the family menu narrows the list.

| Family | Screens | Look |
| --- | --- | --- |
| Diffusion (20) | Floyd–Steinberg, Light Floyd–Steinberg, Atkinson, Wide Atkinson, Jarvis–Judice–Ninke, Stucki, Burkes, Sierra family, Stevenson–Arce, Pigeon, Fan, Shiau–Fan, Cross diffusion, Horizontal/Vertical/Diagonal feedback… | Organic grain that follows detail |
| Ordered (13) | Bayer 2×2, 3×3, 4×4, 8×8, 16×16, Clustered dot, 45° halftone, Square dot, Hex dot, Organic dot, Honeycomb Grid, Interleaved gradient, R2 sequence | Regular, retro, print-like; the last two give an even, blue-noise-like grain |
| Pattern (18) | Stipple, Grain screen, Woven, Threshold, Diagonal, Checker, Cross, Diamond, Brick, Ripple, Horizontal/Vertical lines, Cross hatch, Concentric rings, Triangle grid, Zigzag, Scales, Star screen | Textured fills |
| Modulation (12) | Horizontal/Vertical/Radial/Diagonal/Interference/Spiral wave, Plaid wave, Warped wave, Ray screen, Modulated Feedback X, Uniform Stripe X/Y | Lines and waves through the tones |

![A diffusion screen](images/studio-diffusion.jpg)

### Screen settings

| Setting | What it does |
| --- | --- |
| Cell Size | Dot size. The output keeps its pixel size; bigger cells are chunkier. |
| Threshold, Contrast | Move tones toward dark or light ink, and how hard they snap. |
| Brightness, Midtones, Highlights, Saturation | Shape the tones before dithering. |
| Strength | How much pattern and error diffusion is used. |
| Color Depth | How many palette colours are used (2–16). |
| Phase X/Y, Noise | Shift the screen and add seeded grain (mostly for animation). |
| Bend Amount, Bend Repeat, BEND LINES | Bend line screens along a curve you draw (below). |

## Palettes

Under **PALETTE**, choose from more than 70 presets in ten groups: Two-ink, Retro screens, Neon & synth, Y2K & aero, Warm & film, Cool & night, Reds & pinks, Nature, Print & riso, and Greys. Each preset shows a strip of its colours. Click a swatch to edit it, or right-click it to pick a preset colour. **+ Color** and **− Last** add and remove colours, and **Sample layer** extracts colours from the image.

Every single-colour control (ink, background, glow colour) has a **▾** menu of preset colours. The **Hue** sliders of Glow, Light Orbs, Lens Flare and Particles have **Hue presets**.

## Looks

**Looks** (top of the left column) loads a complete stack in one click. Tune it afterwards. There are 41 looks in seven groups:

| Group | Looks |
| --- | --- |
| Showcase | Blue Wave Glow, Amber Bayer Glow, Ice Halftone, Crimson Bayer, Inner Glow, Stipple Fireworks, Dusk Bayer |
| Flare & sky | Sunburst Flare, Anamorphic Night, Golden Hour, Northern Lights, Retro Sun, Starfield, Bokeh Dream, Snowfall, Sparkle Pop |
| Print | Newsprint Halftone, Two-Ink Print, Riso Blue & Pink, Zine Photocopy, Comic Dots, Posterized Pop |
| Retro screen | Pocket Handheld, Cyan & Magenta, Fantasy Console, Green Terminal, Amber CRT, 8-bit Mosaic |
| Glitch | VHS Tape, Broken JPEG, Acid Signal, Pixel Sort Melt, Datamosh, Cheap Lens, Signal Wobble |
| Glow | Neon Night, Dreamy Orbs, Frutiger Aero |
| Waves | Sunset Horizon, Spiral Signal, Radial Pulse |

Agents get the same palettes and looks from the `dither.presets.list` command.

## Bend lines

The **BEND LINES** pad makes line screens follow a curve. Pick *Horizontal wave*, *Vertical wave* or *Uniform Stripe X/Y*, drag across the pad from left to right (or press **Sine**, **Zigzag**, **Ramp**), then set **Bend Amount** (pixels) and **Bend Repeat**. Horizontal lines bend up and down; vertical lines bend sideways.

![Bent horizontal lines](images/studio-bend.jpg)

## Effects

**+ Effect** adds an effect above the selected one, grouped by look:

| Group | Effects |
| --- | --- |
| Flare & sky | **Lens Flare**, **Sky**, **Aurora**, **Particles** |
| Glow & light | **Glow**, **Light Orbs**, Phosphor Bloom, Neon Glow, Diffuse Glow, Character Glow, Glowing Edges, Soft Focus |
| Glitch & signal | Block Compression, RGB Split, Signal Tear, Scanlines, **Pixel Sort**, **Pixelate**, **Chromatic Aberration**, **Wave Displace** |
| Tone | **Posterize** |
| Specialty screens | Shape Screen, Character Screen, Halftone Pattern |
| Print & texture | Grain, Film Grain, Reticulation, Photocopy, Stamp, Spatter, Ink Bleed, Texturizer, Patchwork, Mosaic Tiles, Stained Glass, Torn Edges, Water Paper |
| Paint & sketch | Graphic Pen, Cutout, Poster Edges, Accented Edges, Detail Boost, Glass, Ocean Ripple |

The stack applies **bottom first**: put glows above the screen so they light up the dots. The arrows reorder, the eye hides an effect, the bin deletes it.

### Flare & sky

These effects generate light, so they work on an empty transparent layer too: add a new layer, open Dither Studio on it and build a flare to place over anything. Each one can take a palette (**Use a palette**); without one it colours itself from its **Hue**. Every setting can be keyed under **Motion**: animate a flare's **X**/**Y**, an aurora's **Phase** or a sky's sun, then export a GIF or MP4.

| Effect | What it makes | Main settings |
| --- | --- | --- |
| Lens Flare | Bright core, starburst rays, anamorphic streak, chromatic halo ring and a chain of ghosts through the canvas centre | **X**/**Y** (% of canvas), **Size**, **Brightness**, **Rays**, **Ray Length**, **Rotation**, **Streak**, **Ghosts**, **Ghost Spread**, **Halo**, **Chroma**, **Tint**/**Hue**, **Seed** |
| Sky | Gradient sky with horizon haze, ground shade and sun | **Top Hue**, **Bottom Hue**, **Saturation**, **Horizon**, **Haze**, **Sun X/Y/Size**, **Amount**, **Blend** (normal, screen, multiply); a palette becomes the gradient |
| Aurora | Waving curtains of light that fade upward, with striations | **Height**, **Spread**, **Waves**, **Phase**, **Intensity**, **Rays**, **Hue**, **Hue 2**, **Seed** |
| Particles | Sparkles, bokeh, snow, dust or stars | **Kind**, **Density**, **Spacing**, **Size**, **Variation**, **Brightness**, **Tint**/**Hue**, **Seed** |

### Glitch and tone

- **Pixel Sort:** sorts runs of pixels brighter (or darker) than **Threshold** by brightness, in segments of **Length**, horizontally or vertically.
- **Pixelate:** big square pixels of **Cell Size**, blended by **Mix**.
- **Chromatic Aberration:** red pushed outward and blue inward from a centre, stronger toward the edges.
- **Wave Displace:** rows or columns shifted along a sine wave, with **Split** separating the colour channels.
- **Posterize:** rounds colours to a few **Levels**.

### Glow

A camera-style bloom from the bright parts. **Threshold** chooses what glows, **Radius** (up to 160 px) how far, **Octaves** stacks one to three halos, **Tint**/**Hue** colour it, **Blend** chooses Screen or Add. On a transparent layer the glow also spreads into the empty pixels; raise **Strength** for thin lines.

![Glow on a dither](images/studio-glow.jpg)

### Light Orbs

Scatters glowing orbs over the bright areas: **Density**, **Spacing**, **Size**, **Variation**, halo **Glow** and **Spread**, **Threshold**, **Tint**/**Hue**, and **Seed** for a different scatter.

![Light Orbs](images/studio-orbs.jpg)

### Shape Screen

Draws a shape per cell for each **luminance band**. Each band has its own shape (circle, square, diamond, cross, triangle, or your own **Import SVG…**), colour, size, rotation, weight and jitter. Up to eight bands.

![Shape Screen](images/studio-shapes.jpg)

### Character Screen

Draws the image as text from 48 character sets plus up to ten characters of your own. **Depth** and **Offset** control which characters map to which tones; colour with one ink, the palette or the source colours. **Export character grid…** saves the characters as a UTF-8 text file. Add **Character Glow** above it for glowing glyphs.

![Character Screen](images/studio-characters.jpg)

## Print and vector

Under **Print and vector**: set **Lines per inch** and each CMYK plate's angle, **Proof CMYK** to preview, and **PNG** to export a plate as black on white. **Export black paths…** saves an SVG of everything darker than the **SVG threshold**, at the document's size.

## Shuffle, presets and batch

- **Shuffle settings**: set a **Seed**, lock what to keep, and **Shuffle unlocked values** for quick variations.
- **Studio › Save stack preset…** saves the whole stack (including keys and motion) as JSON; **Save palette…** saves only the palette; **Load preset or palette…** loads either.
- **Studio › Copy rendered image** copies the result to the clipboard.
- **Studio › Batch current stack…** applies the stack to up to 1,000 images, saving `<name>-dither.png` into a folder. Existing files are skipped; **Cancel** stops after the current image.

## Apply

**Apply stack** applies the stack as one undoable step. On a Smart Object it becomes an editable smart filter: double-click **Dither Studio** under the layer to reopen it with every setting.
