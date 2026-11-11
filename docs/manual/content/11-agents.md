# AI agents (MCP)

Any MCP-capable AI agent (Claude Code, Claude Desktop, Cursor and others) can drive the open app: search assets, apply Dither Studio stacks, edit layers and take screenshots to check its work.

1. Install with agent control: `./packaging/windows/dithershop-install.ps1 -AgentControl -ReadRoot <folder> -WriteRoot <folder>`.
2. Open Dithershop from the Start menu.
3. Add the server to your agent. A ready entry is in `%APPDATA%\Dithershop\mcp.json`. For Claude Code:

```
claude mcp add dithershop -- "%LOCALAPPDATA%\Programs\Dithershop\dithershop-cli.exe" mcp --bridge 127.0.0.1:7878 --control-token-file "%APPDATA%\Dithershop\agent-control.token"
```

4. Ask, for example: *find a CC0 concrete texture, place it, and give it a blue Bayer dither with a glow*.

Dithershop is registered in Claude Code, Claude Desktop, ChatGPT/Codex and Antigravity. Open Dithershop from the Start menu first; the agents connect to the running app.

## What agents can do

| Tool | What it does |
| --- | --- |
| `files_list` | Lists the allowed folders and the save folder, or a folder's contents (`recursive`, `images_only`) |
| `doc_open`, `doc_place` | Open a file (including Sony .ARW raw files), or place one into the poster as a Smart Object |
| `doc_new`, `doc_save`, `doc_export`, `doc_export_layers` | Create, save and export documents |
| `command_run`, `command_batch`, `command_list` | Run any of the app's 1,036 commands: every filter, adjustment, layer and selection command, Dither Studio (`filter.ditherStudio`), Asset Search (`assets.search`, `assets.place`), timeline and more |
| `ui_menu_invoke`, `ui_set`, `ui_pointer`, `control_call` | Drive menus, tools and the mouse in the open window |
| `ui_screenshot`, `doc_render_preview`, `doc_inspect` | See the window or the image, and read the layer tree |
| `jobs_list`, `jobs_cancel` | Follow or stop long jobs |

A good poster prompt: *list my photos in D:\CannonEDITED, pick a moody one, make a 1080×1350 poster, place it, find a CC0 paper texture with Asset Search for the background, add a blue Bayer dither with a glow, and show me a screenshot*.

## Safety

- The control channel listens only on this computer and needs the token in `%APPDATA%\Dithershop\agent-control.token`.
- Agents can open files only from the read folders (here `D:\CannonEDITED` and `D:\CannonRAW`, with all subfolders, which includes the `Dithershop\Resources` asset library).
- Everything an agent saves or exports goes into one folder, `D:\CannonEDITED\Dithershop\Active`; a save anywhere else is refused, so neither your edits nor your raw originals can be overwritten. `files_list` with no path names this folder (role `write`).
- Commands that take a raw file path (Dither Studio's GIF/MP4 and SVG exports, batch, Open Video, the asset library source) stay off-limits to agents; they save with `doc_save` and `doc_export` instead.
- Agents cannot change the FFmpeg location or your Asset Search library folders.

## Kept assets

Asset Search can keep a copy of every online asset you or an agent place. Choose the folder with **Keep in…** in the Asset Search panel (here `D:\CannonEDITED\Dithershop\Resources`). Each file lands in a subfolder named after its source (`commons`, `openverse`, `polyhaven`), its credit is added to `CREDITS.txt` there, and the folder becomes part of the Library source, so kept assets show up in later searches. Agents can't change this folder.
