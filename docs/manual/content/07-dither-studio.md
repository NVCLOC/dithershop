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
| Diffusion (15) | Floyd–Steinberg, Atkinson, Jarvis–Judice–Ninke, Stucki, Burkes, Sierra family, Stevenson–Arce, Fan, Shiau–Fan, Horizontal/Vertical feedback… | Organic grain that follows detail |
| Ordered (6) | Bayer 2×2, 4×4, 8×8, 16×16, Clustered dot, Honeycomb Grid | Regular, retro, print-like |
| Pattern (9) | Stipple, Woven, Threshold, Diagonal, Checker, Cross, Diamond, Brick, Ripple | Textured fills |
| Modulation (8) | Horizontal/Vertical/Radial/Interference/Spiral wave, Modulated Feedback X, Uniform Stripe X/Y | Lines and waves through the tones |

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

Under **PALETTE**: pick a preset (Newsprint, Pocket LCD, After Hours, Phosphor, Blueprint, Hot Metal), click swatches to edit, **+ Color** / **− Last**, or **Sample layer** to extract colours from the image.

## Bend lines

The **BEND LINES** pad makes line screens follow a curve. Pick *Horizontal wave*, *Vertical wave* or *Uniform Stripe X/Y*, drag across the pad from left to right (or press **Sine**, **Zigzag**, **Ramp**), then set **Bend Amount** (pixels) and **Bend Repeat**. Horizontal lines bend up and down; vertical lines bend sideways.

![Bent horizontal lines](images/studio-bend.jpg)

## Effects

**+ Effect** adds an effect above the selected one, grouped by look:

| Group | Effects |
| --- | --- |
| Glow & light | **Glow**, **Light Orbs**, Phosphor Bloom, Neon Glow, Diffuse Glow, Character Glow, Glowing Edges, Soft Focus |
| Glitch & signal | Block Compression, RGB Split, Signal Tear, Scanlines |
| Specialty screens | Shape Screen, Character Screen, Halftone Pattern |
| Print & texture | Grain, Film Grain, Reticulation, Photocopy, Stamp, Spatter, Ink Bleed, Texturizer, Patchwork, Mosaic Tiles, Stained Glass, Torn Edges, Water Paper |
| Paint & sketch | Graphic Pen, Cutout, Poster Edges, Accented Edges, Detail Boost, Glass, Ocean Ripple |

The stack applies **bottom first**: put glows above the screen so they light up the dots. The arrows reorder, the eye hides an effect, the bin deletes it.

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
