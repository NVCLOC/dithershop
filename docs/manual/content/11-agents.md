# AI agents (MCP)

Any MCP-capable AI agent (Claude Code, Claude Desktop, Codex, Cursor and others) can drive the open app. It can search assets, apply Dither Studio stacks, edit layers and take screenshots to check its work.

## Set it up

1. Install with agent control. Choose the folders agents may open files from and the one folder they save into:

    - **Windows:** `./dithershop-install.ps1 -AgentControl -ReadRoot "$HOME\Pictures" -WriteRoot "$HOME\Pictures\Dithershop"`
    - **Linux:** `./packaging/linux/dithershop-install.sh --mcp --read-root ~/Pictures --write-root ~/Pictures/Dithershop`

2. Open Dithershop any way you like (application menu, a file, the taskbar). Every launch starts the control channel, so agents connect to the window you already have open.
3. The installer registers Dithershop with the agent apps it finds (Claude Code, Claude Desktop, Codex, Antigravity) and writes a ready entry to `mcp.json` in Dithershop's settings folder (`%APPDATA%\Dithershop` on Windows, `~/.config/dithershop` on Linux). For other clients, copy that entry into their MCP settings.

## What agents can do

| Tool | What it does |
| --- | --- |
| `workspace_guide` | Returns your rules for agents (see below) |
| `files_list` | Lists the allowed folders and the save folder, or a folder's contents (`recursive`, `images_only`) |
| `doc_open`, `doc_place` | Open a file (camera raw files included), or place one into the document as a Smart Object |
| `doc_new`, `doc_save`, `doc_export`, `doc_export_layers` | Create, save and export documents |
| `command_run`, `command_batch`, `command_list` | Run any of the app's commands: every filter, adjustment, layer and selection command, Dither Studio (`filter.ditherStudio`, `dither.presets.list`), Asset Search (`assets.search`, `assets.place`), timeline and more |
| `ui_menu_invoke`, `ui_set`, `ui_pointer`, `control_call` | Drive menus, tools and the mouse in the open window |
| `ui_screenshot`, `doc_render_preview`, `doc_inspect` | See the window or the image, and read the layer tree |
| `jobs_list`, `jobs_cancel` | Follow or stop long jobs |

## Your rules for agents

Give agents a guide when you install: `-AgentGuide <file.md>` on Windows, `--guide <file.md>` on Linux. The MCP server sends it to every agent as soon as it connects, and agents can read it again with the `workspace_guide` tool. Use it to say where your projects, work in progress and resources live, what to use first, and what agents must not do. For example: "use only real photos and assets, never AI image generation".

Asset Search drops results marked as AI-generated (Commons categories, Openverse tags, titles that name Midjourney, Stable Diffusion, DALL·E and the like) and refuses to place them.

## Safety

- The control channel listens only on this computer and needs the token in `agent-control.token` in Dithershop's settings folder.
- Agents can open files only from the read folders, with their subfolders.
- Everything an agent saves or exports goes into the one save folder. A save anywhere else is refused, so your originals can't be overwritten. `files_list` with no path names this folder (role `write`).
- Commands that take a raw file path (Dither Studio's GIF/MP4 and SVG exports, batch, Open Video, the asset library source) stay off-limits to agents. Agents save with `doc_save` and `doc_export` instead.
- Agents can't change the FFmpeg location, your Asset Search library folders or the asset save folder.

## Kept assets

Asset Search can keep a copy of every online asset you or an agent place. Choose the folder with **Keep in…** in the Asset Search panel. Each file lands in a subfolder named after its source (`commons`, `openverse`, `polyhaven`), and its credit is added to `CREDITS.txt` there. The folder becomes part of the Library source, so kept assets show up in later searches.
