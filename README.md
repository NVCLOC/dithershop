<p align="center">
  <img src="assets/app-icon/dithershop/dithershop-256.png" width="128" height="128" alt="Dithershop icon">
</p>

<h1 align="center">Dithershop</h1>

<p align="center">
  <b>A native image editor with a dithering studio built in.</b><br>
  Layers, masks, type, selections and PSD files, plus 38 dither screens, glow and light effects,<br>
  bend-line waves, keyframed motion, GIF/MP4 export, an asset search engine, and an MCP server for AI agents.
</p>

<p align="center">
  <img alt="Windows x64" src="https://img.shields.io/badge/Windows-x64-2f7bf5?style=flat-square">
  <img alt="100% Rust" src="https://img.shields.io/badge/100%25-Rust-b7410e?style=flat-square&logo=rust">
  <img alt="MCP" src="https://img.shields.io/badge/MCP-agent%20ready-6b4bff?style=flat-square">
  <img alt="Private" src="https://img.shields.io/badge/repo-private-3a3a3a?style=flat-square">
</p>

<p align="center">
  <img src="docs/images/posters/night-signal.jpg" width="32%" alt="Night Signal poster: a power pylon at night in blue vertical wave lines with glow and light orbs">
  <img src="docs/images/posters/after-hours.jpg" width="32%" alt="After Hours poster: a foggy tower at night in an amber Bayer dither with glow">
  <img src="docs/images/posters/afterglow.jpg" width="32%" alt="Afterglow poster: fireworks over a bay in a stippled pink and gold dither with glow and RGB split">
  <br>
  <img src="docs/images/posters/small-world.jpg" width="32%" alt="Small World poster: a cat in a green character screen with a globe and bubbles">
  <img src="docs/images/posters/migration.jpg" width="32%" alt="Migration poster: ducks and a flock of geese in a two-ink cluster-dot print">
  <img src="docs/images/posters/sky-fair.jpg" width="32%" alt="Sky Fair poster: hot air balloons over a city skyline in a Bayer dither">
</p>

<p align="center"><sub>Every poster above was built inside Dithershop from my own photos and elements, driven over its control channel (<a href="docs/images/posters/make_posters.py"><code>make_posters.py</code></a>, recipe in <a href="#how-the-example-posters-were-made">How the posters were made</a>).</sub></p>

---

## Contents

- [What it does](#what-it-does)
- [Install](#install)
- [Dither Studio in two minutes](#dither-studio-in-two-minutes)
- [Asset Search](#asset-search)
- [AI agents (MCP)](#ai-agents-mcp)
- [Documentation](#documentation)
- [Build from source](#build-from-source)
- [How the example posters were made](#how-the-example-posters-were-made)
- [Credits and licences](#credits-and-licences)

## What it does

| | |
| --- | --- |
| **A full layered editor** | Layers, groups, masks, adjustment layers, smart objects and smart filters, type, vector shapes, brushes, selections (including Select Subject and Object Selection), PSD import and export, and its own `.pcraft` project format. It is built on [PhotoCraft](docs/PHOTOCRAFT-README.md), an open-source Rust editor. |
| **Dither Studio** | **Filter › Dither Studio** opens a workspace with a live preview. Pick from 38 screens (Floyd–Steinberg, Atkinson, Jarvis, Stucki, Sierra, Bayer 2–16, cluster dot, stipple, honeycomb, woven, wave and ripple screens…) and stack up to 35 more effects: scanlines, RGB split, signal tear, block compression, ink bleed, shape screens, character (ASCII) screens and CMYK halftone. Use editable palettes, sample palettes from the image, and shuffle with locks. |
| **Glow and light** | **Glow** is a camera-style bloom with up to 160 px radius, one to three octaves and a hue tint. **Light Orbs** scatters seeded glowing orbs over bright areas. Phosphor Bloom, Neon Glow and Character Glow also work on transparent layers, so thin lines glow too. |
| **Bend lines** | Draw a curve, or start from Sine, Zigzag or Ramp, and horizontal or vertical line screens follow it as a wave across the image. |
| **Motion** | Key any numeric setting with easing, set a loop range, or pick one of nine temporal patterns (Drift, Scan, Orbit, Sway, Pulse, Breathe, Flicker, Shimmer, Ripple). Preview playback, then export a GIF, a PNG sequence or an MP4 with the source audio, or bake the animation to the timeline. |
| **Asset Search** | **Window › Asset Search** takes plain-word searches ("tall neon city photo", "seamless rusty metal texture") across Wikimedia Commons, Openverse, Poly Haven and your own folders, using only licences that allow reuse. It places the result as a Smart Object and gives you the credit line. Every placed asset can be kept in a folder of your choice for later. |
| **AI agents** | A built-in MCP server lets Claude, ChatGPT/Codex, Antigravity, Cursor or any MCP client drive the open app: list your photos, place them, run any of the 1,036 commands, search assets and take screenshots to check its work. Agents can only read the folders you allow and only save into one folder. |
| **Social presets** | **File › New** has an Instagram tab: portrait 1080×1350 and 1080×1440, square, landscape, story and profile sizes. |
| **Manual** | **Help › Dithershop Manual** (F1) opens a full offline manual with screenshots of every tool, panel and menu. |

<p align="center">
  <img src="docs/manual/images/studio-overview.jpg" width="49%" alt="Dither Studio workspace">
  <img src="docs/manual/images/studio-glow.jpg" width="49%" alt="Glow and light effects in Dither Studio">
  <br>
  <img src="docs/manual/images/studio-motion.jpg" width="49%" alt="Motion panel with keyframes and temporal patterns">
  <img src="docs/manual/images/panel-assets.jpg" width="49%" alt="Asset Search panel">
</p>

## Install

Dithershop installs per user. It needs no administrator rights.

1. Download `Dithershop-<version>-windows-x64.zip` from this repository's **Releases** and unzip it.
2. In PowerShell, from the unzipped folder:

   ```powershell
   ./dithershop-install.ps1 -Source ./Dithershop.exe
   ```

   This copies the app and its manual to `%LOCALAPPDATA%\Programs\Dithershop`. It adds **Dithershop** to the Start menu and lists it under **Settings › Apps › Installed apps**. Run the script again to upgrade, and pass `-Uninstall` to remove it.

3. *Optional:* for MP4 export and video import, install [FFmpeg](https://ffmpeg.org/download.html) and either put it on `PATH` or choose it in Dither Studio with **Locate FFmpeg…**.

To let AI agents drive the app, add `-AgentControl` and the folders they may use (see [AI agents](#ai-agents-mcp)):

```powershell
./dithershop-install.ps1 -Source ./Dithershop.exe -Cli ./dithershop-cli.exe -AgentControl `
  -ReadRoot D:\CannonEDITED, D:\CannonRAW -WriteRoot D:\CannonEDITED\Dithershop\Active
```

## Dither Studio in two minutes

1. Open a photo, or start a canvas and use **File › Place Embedded** to bring the photo in as its own layer.
2. Select the layer and choose **Filter › Dither Studio**.
3. Pick a screen on the left. **Cell Size** sets the pattern scale, **Threshold** and **Contrast** move tones between palette colours, and **Strength** blends the dither.
4. Choose a palette preset, edit swatches, or use **Sample layer**.
5. **+ Effect** adds stages such as Glow, Light Orbs, Scanlines and RGB Split. Drag stages to reorder them.
6. Choose **Apply stack**. To keep the stack editable, first convert the layer to a Smart Object (**Layer › Smart Objects › Convert to Smart Object**). The stack then becomes a smart filter that you can double-click to reopen.
7. To animate it, open **Motion**, set frames and fps, key a setting or pick a pattern. Export with **GIF…**, **PNGs…** or **MP4…**.

The [manual's Dither Studio chapter](docs/manual/content/) covers every control.

## Asset Search

Type what you need in plain words. Kind words (*photo, illustration, texture, HDRI*) and shape words (*tall, wide, square*) become filters, and the rest is the search.

| Source | What it has | Licences |
| --- | --- | --- |
| Wikimedia Commons | Photos and illustrations | CC0, public domain, CC BY, CC BY-SA |
| Openverse | More photos and illustrations | Only licences that allow commercial use and modification |
| Poly Haven | Textures and HDRIs | CC0 |
| Library | Your own folders, matched by file and folder names | Yours |

**Keep in…** sets a folder where every online asset you place is also saved, in a subfolder per source with its credit in `CREDITS.txt`. That folder joins the Library, so kept assets show up in later searches. On this machine it is `D:\CannonEDITED\Dithershop\Resources`.

## AI agents (MCP)

With agent control installed, the Start-menu shortcut opens Dithershop with a local control channel (`127.0.0.1:7878`, token-protected). `dithershop-cli.exe mcp --bridge` turns that channel into an MCP server. The installer writes a ready entry to `%APPDATA%\Dithershop\mcp.json`. For Claude Code:

```powershell
claude mcp add dithershop -- "$env:LOCALAPPDATA\Programs\Dithershop\dithershop-cli.exe" mcp --bridge 127.0.0.1:7878 --control-token-file "$env:APPDATA\Dithershop\agent-control.token"
```

Here it is registered in Claude Code, Claude Desktop, ChatGPT/Codex (`~/.codex/config.toml`) and Antigravity (`~/.gemini/config/mcp_config.json`).

| Tool | What it does |
| --- | --- |
| `files_list` | The allowed folders (role `read`), the save folder (role `write`), or any folder's contents |
| `doc_open`, `doc_place` | Open a file (including Sony `.ARW` raw), or place one into the open poster |
| `doc_new`, `doc_save`, `doc_export`, `doc_export_layers` | Create, save and export, always into the save folder |
| `command_run`, `command_batch`, `command_list` | Any of the 1,036 commands: filters, adjustments, layers, selections, `filter.ditherStudio`, `assets.search`, `assets.place`, timeline… |
| `ui_menu_invoke`, `ui_set`, `ui_pointer` | Menus, tools and the mouse in the open window |
| `ui_screenshot`, `doc_render_preview`, `doc_inspect` | See the window or the image, and read the layer tree |
| `jobs_list`, `jobs_cancel` | Follow or stop long jobs |

**What agents may touch:**

- **Read:** `D:\CannonEDITED` (including `Dithershop\Resources`) and `D:\CannonRAW`, with all subfolders.
- **Write:** only `D:\CannonEDITED\Dithershop\Active`. A save or export anywhere else is refused, so raw originals and finished edits can't be overwritten.
- **Can't change:** the FFmpeg location, the Asset Search folders or the asset save folder. Raw-path commands (batch, Open Video, Studio's own file exports) stay off-limits; agents save with `doc_save` and `doc_export`.

A good first prompt: *"List my photos in D:\CannonEDITED, pick a moody night shot, make a 1080×1350 poster, place it, give it a blue wave-line dither with glow and light orbs, add a lens flare from Dithershop\Resources\Resources\flares in Screen mode, put the title on top, export a PNG, and show me a screenshot."*

<p align="center">
  <img src="docs/images/posters/agent-poster.jpg" width="40%" alt="A poster an agent made with the Dithershop MCP server">
  <br><sub>A poster Codex made on its own through the MCP server.</sub>
</p>

## Documentation

| Document | What's in it |
| --- | --- |
| **Help › Dithershop Manual** (installed) | The full illustrated manual: every tool, panel, menu and shortcut, plus chapters on layers, selections, Dither Studio, motion and video, Asset Search, files and agents |
| [`docs/manual/content/`](docs/manual/content/) | The manual's chapter sources (Markdown) |
| [`DITHERSHOP.md`](DITHERSHOP.md) | Dithershop's feature checklist, implementation notes and research |
| [`docs/development.md`](docs/development.md) | Building, testing and driving the editor (inherited from PhotoCraft) |
| [`docs/control-protocol.md`](docs/control-protocol.md) | The JSON control channel agents and scripts use |
| [`docs/PHOTOCRAFT-README.md`](docs/PHOTOCRAFT-README.md) | The upstream PhotoCraft README |

To rebuild the manual after changing the app, see [DITHERSHOP.md › Manual](DITHERSHOP.md#manual).

## Build from source

Builds use Rust stable with the `x86_64-pc-windows-gnu` toolchain and a MinGW-w64 toolchain (its `bin` folder on `PATH` for `dlltool` and `strip`):

```powershell
$env:Path = "<mingw64>\bin;$env:Path"
cargo +stable-x86_64-pc-windows-gnu build --locked --release -p photocraft -p photocraft-cli
python docs/manual/tools/build.py docs/manual/catalog.json docs/manual/shortcuts.json docs/manual/images dist/manual
```

The app is `target/release/photocraft.exe` and the CLI is `target/release/photocraft-cli.exe` (the Cargo packages keep their upstream names). Copy them to `dist/Dithershop.exe` and `dist/dithershop-cli.exe` for the installer. Tests and lints follow [AGENTS.md](AGENTS.md) § 5: `cargo test -p <crate>`, `cargo clippy -p <crate> --all-targets -- -D warnings`, `cargo xtask layers`.

## How the example posters were made

[`docs/images/posters/make_posters.py`](docs/images/posters/make_posters.py) starts a private Dithershop instance with agent control and builds each poster through the same commands an agent uses:

1. `file.new` 1080×1350, then `app.place` a photo from `D:\CannonEDITED` scaled to cover the canvas.
2. `filter.ditherStudio` with a stack, for example *Wave Vertical (bend: sine) → Glow → Light Orbs* for Night Signal.
3. `app.place` elements from `Dithershop\Resources` (flares, clouds, globes, bubbles, birds, balloons), mostly in Screen mode, and dither some of them too.
4. Place a title set in Orbitron, then `app.save` the `.pcraft` project and a PNG into `Active\posters`.

## Credits and licences

- **Code:** Dithershop is a fork of [PhotoCraft](https://github.com/storytold/photocraft) (MIT OR Apache-2.0); see [`LICENSE-MIT`](LICENSE-MIT), [`LICENSE-APACHE`](LICENSE-APACHE), [`NOTICE`](NOTICE) and [`ATTRIBUTION.md`](ATTRIBUTION.md). Dither Studio's screens and effects are independent implementations based on public descriptions of dithering techniques.
- **Photos** in the example posters are my own, as are the elements from my Resources library. They are not covered by the code licence and may not be reused.
- **Font:** titles use [Orbitron](https://github.com/theleagueof/orbitron) (SIL Open Font License 1.1). Font files are not in this repository.
- **Manual screenshots** use Hokusai's *The Great Wave off Kanagawa* (public domain).

This repository is private.
