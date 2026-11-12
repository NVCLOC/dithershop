<p align="center">
  <img src="assets/app-icon/dithershop/dithershop-256.png" width="128" height="128" alt="Dithershop icon">
</p>

<h1 align="center">Dithershop</h1>

<p align="center">
  <b>A native image editor with a dithering studio built in.</b><br>
  Layers, masks, type, selections and PSD files, plus 63 dither screens, lens flares, skies and glow,<br>
  keyframed motion with GIF/MP4 export, an asset search engine, and an MCP server for AI agents.
</p>

<p align="center">
  <img alt="Windows and Linux" src="https://img.shields.io/badge/Windows%20%C2%B7%20Linux-x64-2f7bf5?style=flat-square">
  <img alt="100% Rust" src="https://img.shields.io/badge/100%25-Rust-b7410e?style=flat-square&logo=rust">
  <img alt="MCP" src="https://img.shields.io/badge/MCP-agent%20ready-6b4bff?style=flat-square">
  <img alt="License: MIT OR Apache-2.0" src="https://img.shields.io/badge/code-MIT%20%2F%20Apache--2.0-3a3a3a?style=flat-square">
</p>

<p align="center">
  <img src="docs/images/posters/night-signal.jpg" width="32%" alt="Poster: a power pylon at night in blue vertical wave lines with glow and light orbs">
  <img src="docs/images/posters/after-hours.jpg" width="32%" alt="Poster: a foggy tower at night in an amber Bayer dither with glow">
  <img src="docs/images/posters/afterglow.jpg" width="32%" alt="Poster: fireworks over a bay in a stippled pink and gold dither with glow and RGB split">
  <br>
  <img src="docs/images/posters/small-world.jpg" width="32%" alt="Poster: a cat in a green character screen with a globe and bubbles">
  <img src="docs/images/posters/migration.jpg" width="32%" alt="Poster: ducks and a flock of geese in a two-ink Atkinson print">
  <img src="docs/images/posters/sky-fair.jpg" width="32%" alt="Poster: hot air balloons over a city skyline in a Bayer dither">
</p>

<p align="center"><sub>Example posters, each built entirely inside Dithershop. <a href="#how-the-example-posters-were-made">How they were made</a>.</sub></p>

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
| **A full layered editor** | Layers, groups, masks, adjustment layers, smart objects and smart filters, type, vector shapes, brushes, selections (Select Subject and Object Selection use a built-in object-aware AI model, with an optional HQ model download), PSD import and export, and its own `.pcraft` project format. It is built on [PhotoCraft](docs/PHOTOCRAFT-README.md), an open-source Rust editor. |
| **Dither Studio** | **Filter › Dither Studio** opens a workspace with a live preview. Choose from 63 screens: error diffusion (Floyd–Steinberg, Atkinson, Jarvis, Stucki, Sierra, Pigeon…), ordered (Bayer 2–16, clustered, 45° halftone, hex and organic dots, blue-noise-like screens), patterns (lines, hatch, rings, scales, stars…) and waves. Stack up to 44 more effects, edit palettes or sample them from the image, and shuffle with locks. |
| **Looks and presets** | 56 one-click **Looks**, each a complete stack (showcase, flare & sky, print, retro screen, glitch, glow, waves, motion), a **flare library** of 12 flares that drop on top of any stack, your own **My Looks** collections, plus 72 palettes in ten groups, preset swatches on every color control, and named hues. |
| **Flare & sky** | **Lens Flare** (core, starburst, anamorphic streak, chromatic halo, ghost chain), **Sky**, **Aurora** and **Particles** (sparkle, bokeh, snow, dust, stars) render as stack effects. They take palettes, animate under Motion and export to GIF/MP4, and they also work on an empty layer as a standalone light layer. |
| **Glow and light** | **Glow** is a camera-style bloom with up to 160 px radius, one to three octaves and a hue tint. **Light Orbs** scatters glowing orbs over bright areas. Glows also work on transparent layers, so thin lines glow too. |
| **Glitch & tone** | Pixel Sort, Pixelate, Chromatic Aberration, Wave Displace, Posterize, RGB Split, Signal Tear, Block Compression and Scanlines. |
| **Bend lines** | Draw a curve, or start from Sine, Zigzag or Ramp, and line screens follow it as a wave across the image. |
| **Motion** | Key any numeric setting with easing, set a loop range, or pick one of ten temporal patterns (Drift, Scan, Orbit, Sway, Pulse, Breathe, Flicker, Shimmer, Ripple, Reveal): particles drift and fall seamlessly, flares orbit and pulse, ASCII and shape screens type themselves in. Preview playback, then export a GIF, a PNG sequence or an MP4 with the source audio, or bake the animation to the timeline. |
| **Asset Search** | **Window › Asset Search** takes plain-word searches ("tall neon city photo", "seamless rusty metal texture") across Wikimedia Commons, Openverse, Poly Haven and your own folders. It only offers licences that allow reuse, skips images marked as AI-generated, places the result as a Smart Object and gives you the credit line. |
| **AI agents** | A built-in MCP server lets Claude, ChatGPT/Codex, Cursor or any MCP client drive the open app: list your photos, place them, run any of the app's commands, search assets and take screenshots to check its work. Agents can read only the folders you allow and save into only one folder. |
| **Social presets** | **File › New** has an Instagram tab: portrait 4:5 (1080×1350) and 3:4 (1080×1440), square, landscape, story and profile sizes. |
| **Manual** | **Help › Dithershop Manual** (F1) opens a full offline manual with screenshots of every tool, panel and menu. |

<p align="center">
  <img src="docs/manual/images/studio-overview.jpg" width="49%" alt="Dither Studio workspace">
  <img src="docs/manual/images/studio-glow.jpg" width="49%" alt="Glow and light effects in Dither Studio">
  <br>
  <img src="docs/manual/images/studio-motion.jpg" width="49%" alt="Motion panel with keyframes and temporal patterns">
  <img src="docs/manual/images/panel-assets.jpg" width="49%" alt="Asset Search panel">
</p>

## Install

Dithershop installs for your user account. Only installing build packages on Linux needs administrator rights.

### Windows

- **Installer (MSI):** download `Dithershop-<version>-x64.msi` from **Releases** and run it. It installs for your user, adds a Start menu entry, and uninstalls from **Settings › Apps**.
- **Zip:** download `Dithershop-<version>-windows-x64.zip`, unzip it, and in PowerShell from that folder run:

  ```powershell
  ./dithershop-install.ps1
  ```

  It installs to `%LOCALAPPDATA%\Programs\Dithershop` and adds Dithershop to the Start menu. Run it again to upgrade, or with `-Uninstall` to remove it.

### Linux (Arch- and Debian-based)

From a source checkout (Arch, Manjaro, EndeavourOS, Debian, Ubuntu, Mint, Pop!_OS):

```bash
git clone <this repository> dithershop && cd dithershop
./packaging/linux/dithershop-install.sh
```

The script installs the build packages with `pacman` or `apt` (after asking), installs Rust with rustup if needed, builds a release, and installs to `~/.local/opt/dithershop`. It links `dithershop` and `dithershop-cli` into `~/.local/bin` and adds a desktop entry and icon. It then asks whether to set up agent control (see [AI agents](#ai-agents-mcp)). With a prebuilt Linux download, run `./dithershop-install.sh --prebuilt .` from the unzipped folder instead. `--uninstall` removes Dithershop and keeps your settings. Run it with `--help` for every option.

### FFmpeg (optional, all platforms)

MP4 export and video import use an FFmpeg you install yourself ([ffmpeg.org](https://ffmpeg.org/download.html), or your package manager). Dithershop finds it on `PATH`, or you can choose it in Dither Studio with **Locate FFmpeg…**.

## Dither Studio in two minutes

1. Open a photo, or start a canvas and use **File › Place Embedded** to bring the photo in as its own layer.
2. Select the layer and choose **Filter › Dither Studio**.
3. Try a **Look** from the menu at the top, or pick a screen on the left. **Cell Size** sets the pattern scale, **Threshold** and **Contrast** move tones between palette colours, and **Strength** blends the dither.
4. Choose a palette from **Presets**, edit swatches (right-click a swatch for preset colors), or use **Sample layer**.
5. **+ Effect** adds stages such as Lens Flare, Glow, Particles, Scanlines and Pixel Sort. Drag stages to reorder them.
6. Choose **Apply stack**. To keep the stack editable, first convert the layer to a Smart Object (**Layer › Smart Objects › Convert to Smart Object**). The stack becomes a smart filter that you can double-click to reopen.
7. To animate, open **Motion**, set frames and fps, key a setting or pick a pattern, then export with **GIF…**, **PNGs…** or **MP4…**.

The [manual's Dither Studio chapter](docs/manual/content/07-dither-studio.md) covers every control.

## Asset Search

Type what you need in plain words. Kind words (*photo, illustration, texture, HDRI*) and shape words (*tall, wide, square*) become filters, and the rest is the search.

| Source | What it has | Licences |
| --- | --- | --- |
| Wikimedia Commons | Photos and illustrations | CC0, public domain, CC BY, CC BY-SA |
| Openverse | More photos and illustrations | Only licences that allow commercial use and modification |
| Poly Haven | Textures and HDRIs | CC0 |
| Library | Your own folders, matched by file and folder names | Yours |

**Keep in…** chooses a folder where every online asset you place is also saved, in a subfolder per source, with its credit in `CREDITS.txt`. That folder joins the Library, so kept assets show up in later searches. Results marked as AI-generated (by Commons category, Openverse tag or a title naming an image generator) are dropped and can't be placed.

## AI agents (MCP)

Agent control is optional and off until you turn it on at install:

- **Windows:**

  ```powershell
  ./dithershop-install.ps1 -AgentControl -ReadRoot "$HOME\Pictures" -WriteRoot "$HOME\Pictures\Dithershop" -AgentGuide .\my-agent-rules.md
  ```

- **Linux:**

  ```bash
  ./packaging/linux/dithershop-install.sh --mcp --read-root ~/Pictures --write-root ~/Pictures/Dithershop --guide ./my-agent-rules.md
  ```

Every launch of Dithershop then starts a local control channel (`127.0.0.1:7878`, protected by a token file), so agents attach to the window that is already open. `dithershop-cli mcp --bridge` turns that channel into an MCP server. The installers write a ready MCP entry (`mcp.json` in Dithershop's settings folder). They also register Dithershop with the agent apps they find: Claude Code, Claude Desktop, Codex and Antigravity.

| Tool | What it does |
| --- | --- |
| `workspace_guide` | Returns your rules for agents (the `-AgentGuide` / `--guide` file), which every agent also receives on connect |
| `files_list` | The folders agents may read (role `read`), the save folder (role `write`), or any folder's contents |
| `doc_open`, `doc_place` | Open a file (camera raw files included), or place one into the open document |
| `doc_new`, `doc_save`, `doc_export`, `doc_export_layers` | Create, save and export, always into the save folder |
| `command_run`, `command_batch`, `command_list` | Any of the app's commands: filters, adjustments, layers, selections, `filter.ditherStudio`, `dither.presets.list`, `assets.search`, `assets.place`, timeline… |
| `ui_menu_invoke`, `ui_set`, `ui_pointer` | Menus, tools and the mouse in the open window |
| `ui_screenshot`, `doc_render_preview`, `doc_inspect` | See the window or the image, and read the layer tree |
| `jobs_list`, `jobs_cancel` | Follow or stop long jobs |

**What agents may touch:**

- **Read:** only the read folders you chose, with their subfolders.
- **Write:** only the one save folder. A save or export anywhere else is refused, so your originals can't be overwritten.
- **Can't change:** the FFmpeg location, the Asset Search folders or the asset save folder. Commands that take a raw file path stay off-limits, so agents save with `doc_save` and `doc_export`.

**Your rules:** the guide file is plain Markdown. Use it to tell agents where your projects and resources live, what to use first, and what's not allowed, for example "use only real photos and assets, never AI image generation".

## Documentation

| Document | What's in it |
| --- | --- |
| **Help › Dithershop Manual** (installed) | The full illustrated manual: every tool, panel, menu and shortcut, plus chapters on layers, selections, Dither Studio, motion and video, Asset Search, files and agents |
| [`docs/manual/content/`](docs/manual/content/) | The manual's chapter sources (Markdown) |
| [`DITHERSHOP.md`](DITHERSHOP.md) | Feature checklist, implementation notes and research |
| [`docs/development.md`](docs/development.md) | Building, testing and driving the editor (from PhotoCraft) |
| [`docs/control-protocol.md`](docs/control-protocol.md) | The JSON control channel agents and scripts use |
| [`docs/PHOTOCRAFT-README.md`](docs/PHOTOCRAFT-README.md) | The upstream PhotoCraft README |

## Build from source

- **Linux:** `./packaging/linux/dithershop-install.sh` builds and installs in one step. To build only, run `cargo build --locked --release -p photocraft -p photocraft-cli`, after installing the packages listed in [`docs/development.md`](docs/development.md).
- **Windows:** Rust stable with either the MSVC toolchain (Visual Studio Build Tools) or the GNU toolchain plus MinGW-w64:

  ```powershell
  cargo build --locked --release -p photocraft -p photocraft-cli
  python docs/manual/tools/build.py docs/manual/catalog.json docs/manual/shortcuts.json docs/manual/images dist/manual
  ```

  The Cargo packages keep their upstream names: copy `target/release/photocraft.exe` to `dist/Dithershop.exe` and `target/release/photocraft-cli.exe` to `dist/dithershop-cli.exe` for the installers. `packaging/windows/msi/build-msi.ps1` builds the MSI from `dist/`.

Tests and lints follow [AGENTS.md](AGENTS.md) § 5: `cargo test -p <crate>`, `cargo clippy -p <crate> --all-targets -- -D warnings` and `cargo xtask layers`.

## How the example posters were made

[`docs/images/posters/make_posters.py`](docs/images/posters/make_posters.py) starts a private Dithershop instance with agent control and builds each poster through the same commands an agent uses:

1. `file.new` 1080×1350, then `app.place` a photo scaled to cover the canvas.
2. `filter.ditherStudio` with a stack, for example *Wave Vertical (bend: sine) → Glow → Light Orbs*.
3. `app.place` cut-out elements (flares, clouds, globes, bubbles, birds, balloons), mostly in Screen mode, and dither some of them too.
4. Place a title, then `app.save` the `.pcraft` project and a PNG.

Point it at your own folders with `--photos`, `--elements`, `--font` and `--out` to build posters from your own images.

## Credits and licences

- **Code:** Dithershop is a fork of [PhotoCraft](https://github.com/storytold/photocraft) (MIT OR Apache-2.0); see [`LICENSE-MIT`](LICENSE-MIT), [`LICENSE-APACHE`](LICENSE-APACHE), [`NOTICE`](NOTICE) and [`ATTRIBUTION.md`](ATTRIBUTION.md). Dither Studio's screens and effects are independent implementations based on public descriptions of the techniques.
- **Example posters** in `docs/images/posters/` are not covered by the code licence and may not be reused outside this repository.
- **Manual screenshots** use Hokusai's *The Great Wave off Kanagawa* (public domain).
