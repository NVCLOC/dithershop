# Files, export and installing

## New documents

**File › New…** (Ctrl+N) opens the New Document dialog: pick a category tab and a preset, or type a width and height.

![New Document](images/dialog-file.new.jpg)

The **Instagram** tab has presets at exactly 1080 px wide, so Instagram never resamples (and blurs) your dots:

| Preset | Size |
| --- | --- |
| Portrait 3:4 | 1080 × 1440 |
| Portrait 4:5 | 1080 × 1350 |
| Square 1:1 | 1080 × 1080 |
| Landscape 1.91:1 | 1080 × 566 |
| Story / Reel 9:16 | 1080 × 1920 (keep text out of the top and bottom 250 px) |
| Profile Picture | 320 × 320 |

![Instagram presets](images/dialog-new-instagram.jpg)

## Opening and placing

- **File › Open…** (Ctrl+O) opens images (PNG, JPEG, WebP, TIFF, GIF, PSD/PSB, `.pcraft` and more).
- **File › Place Embedded…** adds an image as a new layer in the current document instead of opening a new one. Dropping a file on the canvas does the same.
- **File › Open Video…** opens a clip as a video document.

## Saving and exporting

| Command | Use it for |
| --- | --- |
| File › Save (Ctrl+S) / Save As… | Keep everything editable as `.pcraft` (or PSD) |
| File › Export › Export As… | A finished PNG, JPEG, WebP or GIF |
| File › Export › Render Video | Every timeline frame as images or a GIF |
| Dither Studio › Motion | Animated GIF, PNG frames or MP4 of a dither |

![The File menu](images/menu-File.jpg)

## Preferences

**Edit › Preferences** (Ctrl+K) holds interface, performance, file handling, cursors, units and plug-in settings (including the FFmpeg location and Asset Search library folders).

![Preferences](images/dialog-edit.preferences.general.jpg)

## Installing { #installing }

**Windows, MSI:** run `Dithershop-<version>-x64.msi`. It installs for your account (no administrator rights) to `%LOCALAPPDATA%\Programs\Dithershop`, adds a Start menu entry, and uninstalls from Settings › Apps. Running a newer MSI upgrades in place.

**Windows, zip:** unzip the release and run `./dithershop-install.ps1` in PowerShell from that folder. Run it again to upgrade, or with `-Uninstall` to remove it. Use either the MSI or the zip, not both.

**Linux (Arch- and Debian-based):** from a source checkout, run `./packaging/linux/dithershop-install.sh`. It installs the build packages (after asking), builds a release and installs to `~/.local/opt/dithershop`, with `dithershop` on your PATH and an entry in the application menu. Use `--uninstall` to remove it, and `--help` for every option.

**Agent control (optional):**

- **Windows:** add `-AgentControl -ReadRoot <folder> -WriteRoot <folder>` to the script. After an MSI install, run `"$env:LOCALAPPDATA\Programs\Dithershop\dithershop-install.ps1" -AgentsOnly -ReadRoot <folder> -WriteRoot <folder>`.
- **Linux:** pass `--mcp --read-root <folder> --write-root <folder>`, or answer yes when the script asks.

See [AI agents](agents.html) for what this allows.

Settings live in `%APPDATA%\Dithershop` on Windows and `~/.config/dithershop` on Linux.
