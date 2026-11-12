# Dithershop

Dithershop is a desktop image editor built from PhotoCraft at `de7e1eec45eddbb434df2fdd27abba12aac24949`. PhotoCraft supplies the Rust editor, layers, masks, brushes, typography, selections, PSD support, native projects, and undo history. Its MIT and Apache-2.0 licenses, attribution, and notices accompany the fork. [PhotoCraft source](https://github.com/storytold/photocraft/tree/de7e1eec45eddbb434df2fdd27abba12aac24949)

## Using Dither Studio

On Windows x64, install it as a regular app for your account:

```powershell
./packaging/windows/dithershop-install.ps1
```

This copies `dist/Dithershop-Production.exe` to `%LOCALAPPDATA%\Programs\Dithershop`, adds **Dithershop** to the Start Menu and lists it under **Settings → Apps → Installed apps**. Uninstall it there or with `-Uninstall`. Run the script again to upgrade, and pass `-Source <exe>` to install a different build. Administrator rights aren't required. You can also run `dist/Dithershop-Production.exe` directly. The desktop build stores preferences and recovery files in separate Dithershop folders under the Windows user profile. For a source build, use the Rust and Windows toolchain documented in [PhotoCraft's development guide](docs/development.md), then run `cargo build --locked -p photocraft`. The Cargo package keeps its upstream name.

1. Open an image and select a pixel layer. Choose **Filter → Dither Studio**.
2. Choose a screen on the left. **Cell Size** controls the pattern scale in document pixels. Use **Threshold** and **Contrast** to move tones between the palette colors, and **Strength** to tune the dither. Set zoom to 100% to inspect individual pixels.
3. Start with a palette preset, edit individual swatches, or use **Sample layer** to extract colors across the full layer. Add and reorder treatments in the stack. Use the **Studio** menu to save a named stack or a separate palette, load a preset, copy pixels, or process a batch.
4. Toggle **Original** to compare against the source. Choose **Apply stack** to commit. On a raster layer this is one undoable edit. For an editable stack, first use **Layer → Smart Objects → Convert to Smart Object**. Double-click the resulting Dither Studio smart filter to reopen the workspace, and save as a native `.pcraft` project to keep the stack.
5. To animate, open **Motion** in the left column. Set the frame count, frame rate and loop range, then pick a temporal pattern or key settings. Move the playhead, tick a setting under **Keys on…**, change it at another frame, and choose an ease for each key. A keyed slider shows *(keyed)* and its value at the playhead, and moving it sets a key at the playhead. **Play** keeps time and drops frames on a heavy stack. **Render** renders each frame once and then plays at full speed.
6. Export with **GIF…**, **PNGs…** or **MP4…**, or choose **Bake to timeline** to turn the animation into a video layer on the document timeline (the source layer is kept, hidden). On a video layer each frame dithers its own source frame. **File → Open Video…** (or **Open video…** in Motion) opens a clip as a document with a video layer. MP4 and video import use an FFmpeg you install yourself: Dithershop finds it on `PATH`, or choose `ffmpeg.exe` with **Locate FFmpeg…**. MP4 export copies the clip's audio from its start, so frame 0 stays on time 0. A cancelled export leaves no partial file.

The palette screen registry offers 63 screen choices, including the two orientations of Uniform Stripe, and the studio picker offers another 44 stack effects, grouped by look. The renderer averages each cell with alpha weighting and keeps the original pixel dimensions. The two-color mode maps luminance to dark and light inks. Larger palettes use weighted RGB distance. Diffusion uses alternating scan direction and a small rolling buffer for error.

## Manual

**Help → Dithershop Manual** (F1) opens the user manual: an HTML site installed beside the app in `manual\`. It covers every tool, panel and menu, with screenshots, plus chapters on layers, selections, Dither Studio, motion and video, Asset Search, files and AI agents.

The chapter text and the tool and panel descriptions are in `docs/manual/content/`. The menu reference and shortcut tables come from the app's own catalog. To rebuild the manual after changing the app:

```powershell
python docs/manual/tools/extract_catalog.py docs/manual/catalog.json
./docs/manual/tools/capture.ps1 -Exe target/debug/photocraft.exe -ImageDir <folder with "Great Wave.jpg"> -Out target/manual/shots
python docs/manual/tools/crop.py target/manual/shots docs/manual/images
python docs/manual/tools/build.py docs/manual/catalog.json docs/manual/shortcuts.json docs/manual/images dist/manual
```

`docs/manual/shortcuts.json` is the output of `edit.keyboardShortcuts {"list": true}`. The installer copies `dist/manual` into the install folder.

## Asset Search

**Window → Asset Search** finds images to bring into a project. Type what you want in plain words: "seamless rusty metal texture", "tall lighthouse photo at night", "sunset sky HDRI". Kind words (photo, illustration, texture, HDRI) and shape words (tall, portrait, wide, square) become filters. The other words are the search, and results are ranked by how many of them each title and tag list matches. The line under the search box shows how the query was read.

| Source | What it has | Licences |
| --- | --- | --- |
| Wikimedia Commons | Photos and illustrations | Free licences only (CC0, public domain, CC BY, CC BY-SA, …) |
| Openverse | More photos and illustrations | Limited to licences that allow commercial use and modification. Anonymous use allows 20 requests a minute and 200 a day |
| Poly Haven | Textures and HDRIs | CC0 |
| My library folders | Your own image files, matched by file and folder names | Yours |

Click a result to see its author, licence and source page, then choose **Place in document** (or double-click). It lands as a Smart Object layer, and the status line gives the credit line to keep with the artwork. Requests carry only your search words and a generic user agent. Placing looks the result up again by its id, so nothing downloads an arbitrary address.

## Use with AI agents (MCP)

Install with agent control to let any MCP client (Claude Code, Claude Desktop, Cursor, …) drive the open app:

```powershell
./packaging/windows/dithershop-install.ps1 -AgentControl -ReadRoot "$HOME\Pictures" -WriteRoot "$HOME\Pictures\Dithershop"
```

Every launch of Dithershop then starts its local control channel on `127.0.0.1:7878`, whether it is opened from the Start Menu, a double-clicked file or the taskbar, so agents connect to the window you already have open. It is protected by a token in `%APPDATA%\Dithershop\agent-control.token`, and the installer keeps the port, token file and folders in `%APPDATA%\Dithershop\agent-control.json`. Command-line control flags still override that file. Pass `-AgentGuide <file.md>` to give agents your rules: the MCP server sends the guide to every agent when it connects, and agents can re-read it with the `workspace_guide` tool. Asset Search drops results marked as AI-generated (Commons categories, Openverse tags, titles naming Midjourney, Stable Diffusion, DALL·E and similar) and refuses to place them. `dithershop-cli.exe` is installed beside the app. `%APPDATA%\Dithershop\mcp.json` holds a ready MCP server entry: paste its `dithershop` block into your client's MCP settings, or for Claude Code run:

```powershell
claude mcp add dithershop -- "$env:LOCALAPPDATA\Programs\Dithershop\dithershop-cli.exe" mcp --bridge 127.0.0.1:7878 --control-token-file "$env:APPDATA\Dithershop\agent-control.token"
```

The installer registers the server with the agent apps it finds: Claude Code (user scope), Claude Desktop, Codex (`~/.codex/config.toml`) and Antigravity (`~/.gemini/config/mcp_config.json`). `files_list` lets an agent browse the read folders, and `doc_place` places a file from them into the open document. With Dithershop open, an agent can list commands (`command_list` with `filter: "dither"`), run any of them (`command_run`: `filter.ditherStudio`, `dither.presets.list`, `assets.search`, `assets.place`, `file.dither.renderAnimation` …), drive Dither Studio with `ui_menu_invoke`, and look at the result with `ui_screenshot`. Agents open files only inside the read folders and save only into the write folder given at install. Assets placed from Asset Search are kept in the folder chosen with **Keep in…**. Agents cannot change the FFmpeg location, the asset library folders or the asset save folder, or read the library through Asset Search, and the token never leaves your machine. Every launch reads the port, token file and folders from `agent-control.json` in the settings folder (command-line flags override it), so agents attach to the window that is already open. Pass `-AgentGuide <file.md>` (Windows) or `--guide <file.md>` (Linux) to give agents your rules: the server sends the guide to every agent on connect, and `workspace_guide` returns it.

## Feature checklist

| Public workflow | Dithershop implementation |
| --- | --- |
| Classic error diffusion and ordered screens | Floyd–Steinberg, Atkinson, Jarvis–Judice–Ninke, Stucki, Burkes, Sierra variants, Bayer and clustered screens. The effect registry exposes their stable identifiers. [Product page](https://studioaaa.com/product/dither-boy/) |
| Pattern and modulation screens | Stipple, Woven, Cross, Diagonal, Diamond, Brick, Checker, Ripple and wave modulation. Modulated Feedback X is an original interpretation of the Modulated Diffuse X treatment shown in the product preview. [Product page](https://studioaaa.com/product/dither-boy/) |
| Honeycomb and directional modulation | Honeycomb Grid is an original Beehive equivalent with separate spacing and cell size. Uniform Stripe X/Y are original equivalents for directional Uniform Modulation. [Glitched Bitmap guide](https://studioaaa.com/glitched-bitmap-effect-guide/) · [Glitchy Cyberpunk presets](https://studioaaa.com/dreamy-cyberpunk-presets-download/) |
| Reorderable glitch, glow and mixed media | Block Compression, Phosphor Bloom, Channel Split, Signal Tear, Soft Focus, Detail Boost and Ink Bleed are original equivalents. Existing PhotoCraft paint, texture and sketch stages also work in the stack. [V3 release](https://studioaaa.com/dither-boy-v3-0/) · [V6.6.6 release](https://studioaaa.com/introducing-shape-shifter-free-in-dither-boy-v6-6-6/) |
| Glow and light | **+ Effect** opens with a GLOW & LIGHT group. **Glow** and **Phosphor Bloom** also light up transparent layers (a glow raises coverage around thin lines). **Glow** is a camera-style bloom: soft threshold, radius up to 160 px, one to three octaves of halo, source colour or a hue tint, Screen or Add. **Light Orbs** scatters glowing orbs over the bright areas on a seeded grid, with density, spacing, size, variation, halo glow and spread, threshold, tint and seed. Phosphor Bloom, Neon Glow, Diffuse Glow, Character Glow, Glowing Edges and Soft Focus sit in the same group. Glow and Light Orbs are original effects. |
| Bend lines | Palette Dither's **BEND LINES** pad: drag to draw a curve, or start from Sine, Zigzag or Ramp. Horizontal-line screens bend up and down along it across the image, and vertical-line screens bend sideways down it. **Bend Amount** (px) sets how far and **Bend Repeat** how many times it repeats. Bend Amount can be keyframed under Motion to animate the wave. |
| Tone, palette, shuffle and preview | Brightness, contrast, saturation, midtones, highlights, threshold, strength, cell size, palette depth and editable swatches. Shuffle uses a seed and individual locks. Preview supports original, live and manual refresh, zoom, pan and fullscreen. [Color controls](https://studioaaa.com/dither-boy-v4-0-5/) · [Independent walkthrough](https://digitalproduction.com/2026/03/18/dither-boy-6-0-brings-animation-and-video-polish/) |
| Presets and batch | Version 1 JSON stores a whole stack or a separate palette. Batch accepts multiple sources and a destination, with progress, cancellation and per-file errors. PNG and JPEG output preserve dimensions and skip an existing destination. [V2 release](https://studioaaa.com/dither-boy-v2-0-is-here/) |
| Shape screening | The original Shape Screen stage maps luminance bands to five built-in shapes or embedded masks imported from SVG. Bands have independent size, angle, weight, color and seeded placement variation. [Shape Shifter](https://studioaaa.com/introducing-shape-shifter-free-in-dither-boy-v6-6-6/) |
| Character screening | Character Screen provides 48 original Unicode ramps, ten additional characters, depth, offset, cell size and foreground, background or palette color. The grid exports as UTF-8 text. Character Glow is a separate original effect. [Script Slayer](https://studioaaa.com/script-slayer/) |
| Print and vector | CMYK composite proof, individual plate angles and visibility, frequency, and plate PNGs. SVG export writes thresholded black paths at document dimensions. [Product page](https://studioaaa.com/product/dither-boy/) |
| Keyframes and loops | Every numeric effect setting can be keyed with hold, linear, ease in, ease out and ease in-out interpolation. The keys live in the effect, so they follow it when the stack is reordered, and they round-trip through Apply, smart filters, presets, batch and `.pcraft` without a format change. A loop range wraps the clock. Character depth and offset key like any other setting. [Digital Production timeline walkthrough](https://digitalproduction.com/2026/03/18/dither-boy-6-0-brings-animation-and-video-polish/) |
| Temporal patterns | Nine original patterns (Drift, Scan, Orbit, Sway, Pulse, Breathe, Flicker, Shimmer, Ripple) animate the screen's origin, threshold, contrast, brightness, midtones, seeded noise, or the character offset. Each one completes whole cycles over the loop range, so a still becomes a seamless loop. [80 Level coverage](https://80.lv/articles/dither-boy-6-0-adds-animation-features-better-video-support) |
| Playback and timeline | Scrubbing, quick and rendered playback inside Dither Studio. Bake to timeline produces a video layer on PhotoCraft's existing timeline. An animated Dither Studio smart filter re-renders at the timeline playhead, so the Timeline panel and Render Video play it too. |
| Animation export and video | Animated GIF, PNG sequence and MP4 come from the same stack renderer as Apply. MP4 import and export use a separately installed FFmpeg found on `PATH` or chosen by the user. The FFmpeg location is saved in Preferences › Plug-ins. Export keeps source audio in sync, reports progress, and removes the partial file on cancellation or failure. [Animation walkthrough](https://80.lv/articles/dither-boy-6-0-adds-animation-features-better-video-support) |

The Windows acceptance run covered live and manual refresh, original preview, editable project reload, exact legacy render compatibility, mixed-size PNG batches, skip-existing and cancellation, Unicode glyph-to-text matching, path-only SVG geometry, and four distinct CMYK plate PNGs. Shape SVGs are stored as portable 16 × 16 masks in the bands. A complete visual comparison against every Dither Boy treatment is still open.

The motion acceptance run covered keyed and eased interpolation, loop wrapping, every pattern returning to its first frame, scrubbing and rendered playback in the Windows app (12 of 12 frames cached, then played), keys and motion surviving a reopen of the workspace, bake to a 12-frame 12 fps timeline, a timeline-driven smart filter that re-renders deterministically, GIF and PNG-sequence frame counts, and an FFmpeg 9 round trip. In that round trip, a generated clip with a white flash and a beep both at 1.0 s opens as 48 frames at 24 fps with the flash on frame 24, exports through the stack to MP4 with audio, and keeps the flash and beep within one frame. A dropped encoder leaves no partial file. Encoding uses libx264 when the FFmpeg build has it, else libopenh264, Media Foundation H.264 or MPEG-4 Part 2.

## Dither Boy research

### Still-image workflow

- The basic workflow is import, select a screen, tune its parameters, assign a palette, and export. The screenshot supplied with the request shows a preview-first layout with the style, scale, luminance threshold, and palette in the inspector and a timeline below. Studio AAA describes fine and coarse screening at a fixed output size and groups the current catalog into diffusion, ordered, pattern, glitch, and special effects. The public product page advertises 63 algorithms. [Product page](https://studioaaa.com/product/dither-boy/) · [Launch overview](https://studioaaa.com/introducing-dither-boy/)
- Version 4 brought palette color into the quantization stage and offered a depth control for shading. Version 6 expanded source-palette extraction and lets users edit swatches after sampling. Digital Production also reports separate locks for swatches and adjustment values during randomization and viewport update modes for slower machines. [Studio AAA color overview](https://studioaaa.com/dither-boy-v4-0-5/) · [Digital Production](https://digitalproduction.com/2026/03/18/dither-boy-6-0-brings-animation-and-video-polish/)
- V2 introduced named presets, clipboard handoff and same-size batches. V3 expanded the glitch catalog and added vector output and PNG sequences. V4.2 added print-oriented export settings. V6 includes palette and preset management in the Library. The 6.6.6 release documents project files. [V2 release](https://studioaaa.com/dither-boy-v2-0-is-here/) · [V3 release](https://studioaaa.com/dither-boy-v3-0/) · [V4.2 release](https://studioaaa.com/dither-boy-v4-2-update/) · [Library guide](https://studioaaa.com/how-to-install-dither-boy-dlc-presets-or-get-updates/) · [V6.6.6 release](https://studioaaa.com/introducing-shape-shifter-free-in-dither-boy-v6-6-6/)

### Effects and motion

- The V6 design lets users add, reorder, and combine stages including glow, chromatic aberration, JPEG-style glitch, and blur or sharpen. CMYK halftone arrived around V6. 80 Level describes nine temporal variation patterns that animate the signal before dithering. A still image can become a loop, and video can be imported, previewed, and exported. [80 Level interview and coverage](https://80.lv/articles/dither-boy-6-0-adds-animation-features-better-video-support) · [Studio AAA animation guide](https://www.youtube.com/watch?v=FG3rDk9ECV4)
- Digital Production reports that the timeline can switch between quick and pre-rendered playback. Animation layers target a property, set starting and ending values, offer easing, and lock the corresponding static control while the property is driven by the timeline. [Digital Production timeline walkthrough](https://digitalproduction.com/2026/03/18/dither-boy-6-0-brings-animation-and-video-polish/)
- Shape Shifter assigns editable symbols to luminance bands and controls their size, orientation, distribution, and visual weight. V6.6.6 also describes mixed-media stages and an ASCII glow that can move independently of the character grid. [Shape Shifter release](https://studioaaa.com/introducing-shape-shifter-free-in-dither-boy-v6-6-6/) · [ASCII animation guide](https://studioaaa.com/ascii-reveal-animation-guide-dither-boy-free-download/)

### Independent workflows and implementation

- A Photoshop artist using Dither Boy describes a layered image with a subsequent Maximum filter to enlarge bright marks. Texturelabs shows how a related monitor look depends on repeat patterns, scale, palettes and blend modes. Both inform the decision to keep the effect inside a layered editor and make its stages reorderable. [Artist workflow discussion](https://www.reddit.com/r/photoshop/comments/1ior9vp/) · [Texturelabs monitor tutorial](https://texturelabs.org/tutorials/analog-retro-futuristic-monitor-in-photoshop/)
- A TouchDesigner artist used Dither Boy as visual inspiration for an independent real-time treatment of a Kinect infrared feed. That example separates a modulation look from any specific commercial implementation and illustrates the value of stable patterns in motion. [TouchDesigner artist example](https://www.reddit.com/r/TouchDesigner/comments/1pywwno/real_time_dithering_inspiration_from_polygon1993/)
- Public dithering projects expose the same basic engineering choices of matrix screens, error diffusion, palette distance, and output cell size. The Dithershop implementation uses PhotoCraft’s existing Bayer threshold and adaptive palette builder, with its own cell sampling and effect stages. [Ditherto algorithm reference](https://github.com/vexlin/ditherto) · [Image Dither implementation reference](https://github.com/AljoschaMeyer/image-dither)

The public material describes controls and results. It leaves the exact proprietary filters, tuning curves, and file encodings unspecified. The catalog entries marked as original equivalents use independent implementations.

## Building a release

Build the Windows binaries with `packaging\windows\build-release.ps1` (add
`-Toolchain +stable-x86_64-pc-windows-gnu` for the GNU toolchain). It maps your home folder and the
checkout out of the embedded source paths, so no user name ends up in a released binary, and
refuses to finish if one still does. Then `packaging\windows\msi\build-msi.ps1 -Version <x.y.z>`
builds the installer from `dist\`.

**Update checks.** Help › Check for Updates is hidden until a release repository is set. Pass
`-UpdateRepo owner/name` to the build script (or set `DITHERSHOP_UPDATE_REPO`), or put `owner/name`
in `update-repo.txt` in Dithershop's settings folder. The repository's releases must be public: the
check is anonymous and only opens the release page, it never installs anything.
