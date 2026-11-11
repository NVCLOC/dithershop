#!/usr/bin/env bash
# Dithershop installer for Linux: Arch-based (Arch, Manjaro, EndeavourOS) and Debian-based
# (Debian, Ubuntu, Mint, Pop!_OS) systems.
#
# Builds Dithershop from this source tree (or installs prebuilt binaries with --prebuilt DIR)
# for the current user: no root needed except to install the build packages. Installs to
# ~/.local/opt/dithershop, links `dithershop` and `dithershop-cli` into ~/.local/bin, and adds a
# desktop entry and icon so Dithershop shows in the application menu.
#
# Optional MCP setup (--mcp, or answer yes when asked) lets AI agents drive the open app:
# agent control starts with every launch, agents may read only the --read-root folders and save
# only into --write-root, and the server is registered with the agent apps it finds (Claude Code,
# Claude Desktop, Codex, Antigravity).
#
# Usage:
#   ./packaging/linux/dithershop-install.sh                     # build and install, asks about MCP
#   ./packaging/linux/dithershop-install.sh --mcp --read-root ~/Pictures --write-root ~/Pictures/Dithershop/Active
#   ./packaging/linux/dithershop-install.sh --prebuilt ./Dithershop-linux-x64 --no-mcp
#   ./packaging/linux/dithershop-install.sh --uninstall
#
# Options:
#   --yes               Answer yes to every question (installs packages and Rust without asking)
#   --no-deps           Don't install system packages (you have them already)
#   --prebuilt DIR      Install dithershop, dithershop-cli and manual/ from DIR instead of building
#   --mcp | --no-mcp    Set up agent control (default: ask)
#   --read-root DIR     A folder agents may open files from (repeat for more)
#   --write-root DIR    The one folder agents save and export into
#   --guide FILE        A Markdown guide for agents (sent to every agent on connect)
#   --port N            Agent control port (default 7878)
#   --prefix DIR        Install root (default ~/.local)
#   --uninstall         Remove Dithershop (settings in ~/.config/dithershop are kept)

set -euo pipefail

APP=dithershop
PREFIX="${HOME}/.local"
YES=0
DEPS=1
PREBUILT=""
MCP=ask
PORT=7878
GUIDE=""
UNINSTALL=0
READ_ROOTS=()
WRITE_ROOT=""

say() { printf '\033[1;36m==>\033[0m %s\n' "$*"; }
warn() { printf '\033[1;33mwarning:\033[0m %s\n' "$*" >&2; }
die() { printf '\033[1;31merror:\033[0m %s\n' "$*" >&2; exit 1; }
ask() {
    # ask "Question?" default(y|n) -> 0 for yes
    local q=$1 def=${2:-n} reply
    if [[ $YES == 1 ]]; then return 0; fi
    if [[ ! -t 0 ]]; then [[ $def == y ]]; return; fi
    read -r -p "$q [$( [[ $def == y ]] && echo Y/n || echo y/N )] " reply || true
    reply=${reply:-$def}
    [[ $reply =~ ^[Yy] ]]
}

while [[ $# -gt 0 ]]; do
    case $1 in
        --yes|-y) YES=1 ;;
        --no-deps) DEPS=0 ;;
        --prebuilt) PREBUILT=${2:?--prebuilt needs a folder}; shift ;;
        --mcp) MCP=yes ;;
        --no-mcp) MCP=no ;;
        --read-root) READ_ROOTS+=("${2:?--read-root needs a folder}"); shift ;;
        --write-root) WRITE_ROOT=${2:?--write-root needs a folder}; shift ;;
        --guide) GUIDE=${2:?--guide needs a file}; shift ;;
        --port) PORT=${2:?--port needs a number}; shift ;;
        --prefix) PREFIX=${2:?--prefix needs a folder}; shift ;;
        --uninstall) UNINSTALL=1 ;;
        -h|--help) sed -n '2,34p' "$0"; exit 0 ;;
        *) die "unknown option $1 (see --help)" ;;
    esac
    shift
done

[[ $(uname -s) == Linux ]] || die "this script is for Linux; on Windows use packaging/windows/dithershop-install.ps1"
[[ $PORT =~ ^[0-9]+$ ]] && (( PORT >= 1024 && PORT <= 65535 )) || die "--port must be 1024-65535"

OPT="$PREFIX/opt/$APP"
BIN="$PREFIX/bin"
APPS="$PREFIX/share/applications"
ICONS="$PREFIX/share/icons/hicolor"
CONFIG="${XDG_CONFIG_HOME:-$HOME/.config}/$APP"
# The window's app id (Wayland) and class (X11) are `local.dithershop`: the desktop entry and
# icon carry the same name, so docks match the window to them.
DESKTOP="$APPS/local.dithershop.desktop"
REPO=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)

if [[ $UNINSTALL == 1 ]]; then
    if pgrep -u "$USER" -f "$OPT/dithershop( |$)" >/dev/null 2>&1; then die "Dithershop is running; close it first"; fi
    rm -rf "$OPT"
    rm -f "$BIN/dithershop" "$BIN/dithershop-cli" "$DESKTOP"
    find "$ICONS" -name 'local.dithershop.png' -delete 2>/dev/null || true
    command -v update-desktop-database >/dev/null && update-desktop-database "$APPS" >/dev/null 2>&1 || true
    say "Dithershop removed. Your settings in $CONFIG were kept."
    exit 0
fi

# --- distro and packages --------------------------------------------------------------------

family=unknown
if [[ -r /etc/os-release ]]; then
    # shellcheck disable=SC1091
    . /etc/os-release
    case " ${ID:-} ${ID_LIKE:-} " in
        *" arch "*|*" manjaro "*|*" endeavouros "*) family=arch ;;
        *" debian "*|*" ubuntu "*) family=debian ;;
    esac
fi
[[ -f /etc/arch-release ]] && family=arch

install_packages() {
    local sudo="" confirm_pacman="" confirm_apt=""
    [[ $EUID -ne 0 ]] && sudo=sudo
    if [[ $YES == 1 ]]; then confirm_pacman=--noconfirm; confirm_apt=-y; fi
    case $family in
        arch)
            say "Installing build packages with pacman"
            $sudo pacman -S --needed $confirm_pacman base-devel pkgconf git python libxkbcommon wayland libx11 libxrandr libxi libxcursor mesa vulkan-icd-loader gtk3
            ;;
        debian)
            say "Installing build packages with apt"
            $sudo apt-get update
            $sudo apt-get install $confirm_apt build-essential pkg-config git curl python3 \
                libxkbcommon-dev libwayland-dev libx11-dev libxrandr-dev libxi-dev libxcursor-dev libgl1-mesa-dev libgtk-3-dev libvulkan1 mesa-vulkan-drivers
            ;;
        *)
            warn "unrecognised distribution: install the equivalents of libxkbcommon, wayland, libx11, libxrandr, libxi, mesa and gtk3 development packages yourself"
            ;;
    esac
}

if [[ -z $PREBUILT ]]; then
    if [[ $DEPS == 1 ]]; then
        if ask "Install the build packages for ${PRETTY_NAME:-this system} (needs sudo)?" y; then install_packages; fi
    fi
    if ! command -v cargo >/dev/null; then
        [[ -x $HOME/.cargo/bin/cargo ]] && export PATH="$HOME/.cargo/bin:$PATH"
    fi
    if ! command -v cargo >/dev/null; then
        ask "Rust isn't installed. Install it with rustup (https://rustup.rs) for your user?" y || die "Dithershop needs Rust to build; install it and run this again"
        curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal
        export PATH="$HOME/.cargo/bin:$PATH"
    fi
    [[ -f $REPO/Cargo.toml ]] || die "run this from a Dithershop source checkout, or pass --prebuilt DIR"
    say "Building Dithershop (release); the first build takes a while"
    ( cd "$REPO" && cargo build --locked --release -p photocraft -p photocraft-cli )
    SRC_APP="$REPO/target/release/photocraft"
    SRC_CLI="$REPO/target/release/photocraft-cli"
    SRC_MANUAL="$REPO/dist/manual"
    if [[ ! -f $SRC_MANUAL/index.html ]] && command -v python3 >/dev/null; then
        say "Building the manual"
        ( cd "$REPO" && python3 docs/manual/tools/build.py docs/manual/catalog.json docs/manual/shortcuts.json docs/manual/images dist/manual ) || warn "the manual didn't build; Help > Dithershop Manual will say so"
    fi
    SRC_ICON="$REPO/assets/app-icon/dithershop/dithershop-256.png"
else
    SRC_APP="$PREBUILT/dithershop"
    SRC_CLI="$PREBUILT/dithershop-cli"
    SRC_MANUAL="$PREBUILT/manual"
    SRC_ICON="$PREBUILT/dithershop.png"
fi
[[ -x $SRC_APP ]] || die "no Dithershop binary at $SRC_APP"

# --- install --------------------------------------------------------------------------------

if pgrep -u "$USER" -f "$OPT/dithershop( |$)" >/dev/null 2>&1; then die "Dithershop is running from $OPT; close it and run this again"; fi
say "Installing to $OPT"
mkdir -p "$OPT" "$BIN" "$APPS" "$ICONS/256x256/apps"
install -m 755 "$SRC_APP" "$OPT/dithershop"
[[ -x $SRC_CLI ]] && install -m 755 "$SRC_CLI" "$OPT/dithershop-cli"
if [[ -f $SRC_MANUAL/index.html ]]; then rm -rf "$OPT/manual"; cp -r "$SRC_MANUAL" "$OPT/manual"; fi
[[ -f $SRC_ICON ]] && install -m 644 "$SRC_ICON" "$ICONS/256x256/apps/local.dithershop.png"
for f in LICENSE-MIT LICENSE-APACHE NOTICE; do [[ -f $REPO/$f ]] && install -m 644 "$REPO/$f" "$OPT/$f"; done
ln -sf "$OPT/dithershop" "$BIN/dithershop"
[[ -x $OPT/dithershop-cli ]] && ln -sf "$OPT/dithershop-cli" "$BIN/dithershop-cli"

cat >"$DESKTOP" <<EOF
[Desktop Entry]
Type=Application
Name=Dithershop
GenericName=Image Editor
Comment=Image editor with a dithering studio
Exec=$OPT/dithershop %F
Icon=local.dithershop
Terminal=false
Categories=Graphics;2DGraphics;RasterGraphics;
MimeType=image/png;image/jpeg;image/webp;image/gif;image/tiff;image/bmp;image/vnd.adobe.photoshop;
StartupWMClass=local.dithershop
EOF
command -v update-desktop-database >/dev/null && update-desktop-database "$APPS" >/dev/null 2>&1 || true
command -v gtk-update-icon-cache >/dev/null && gtk-update-icon-cache -q -t "$ICONS" >/dev/null 2>&1 || true

case ":$PATH:" in *":$BIN:"*) ;; *) warn "$BIN isn't on your PATH; add it to run dithershop from a terminal" ;; esac

# --- optional MCP / agent control -------------------------------------------------------------

if [[ $MCP == ask ]]; then
    if ask "Set up agent control so AI agents (Claude, Codex, ...) can drive Dithershop through MCP?" n; then MCP=yes; else MCP=no; fi
fi

if [[ $MCP == yes ]]; then
    [[ -x $OPT/dithershop-cli ]] || die "agent control needs dithershop-cli"
    command -v python3 >/dev/null || die "the MCP setup needs python3 to write its settings"
    if [[ ${#READ_ROOTS[@]} -eq 0 ]]; then
        def="$HOME/Pictures"
        if [[ -t 0 && $YES == 0 ]]; then read -r -p "Folder agents may open files from [$def]: " r || true; READ_ROOTS=("${r:-$def}"); else READ_ROOTS=("$def"); fi
    fi
    if [[ -z $WRITE_ROOT ]]; then
        def="${READ_ROOTS[0]}/Dithershop/Active"
        if [[ -t 0 && $YES == 0 ]]; then read -r -p "The one folder agents save into [$def]: " WRITE_ROOT || true; fi
        WRITE_ROOT=${WRITE_ROOT:-$def}
    fi
    mkdir -p "$WRITE_ROOT" "$CONFIG"
    roots=()
    for r in "${READ_ROOTS[@]}"; do [[ -d $r ]] || die "read root $r isn't a folder"; roots+=("$(cd "$r" && pwd)"); done
    WRITE_ROOT=$(cd "$WRITE_ROOT" && pwd)
    if [[ -n $GUIDE ]]; then [[ -f $GUIDE ]] || die "guide $GUIDE not found"; install -m 644 "$GUIDE" "$CONFIG/agent-guide.md"; fi
    say "Writing agent control settings to $CONFIG"
    python3 - "$CONFIG" "$OPT/dithershop-cli" "$PORT" "$WRITE_ROOT" "${roots[@]}" <<'PY'
import json, os, re, shutil, sys, time
config, cli, port, write, *reads = sys.argv[1:]
token = os.path.join(config, "agent-control.token")
guide = os.path.join(config, "agent-guide.md")
with open(os.path.join(config, "agent-control.json"), "w", encoding="utf-8") as f:
    json.dump({"port": int(port), "tokenFile": token, "readRoots": reads, "writeRoot": write}, f, indent=2)
args = ["mcp", "--bridge", f"127.0.0.1:{port}", "--control-token-file", token]
if os.path.isfile(guide):
    args += ["--guide-file", guide]
entry = {"command": cli, "args": args}
with open(os.path.join(config, "mcp.json"), "w", encoding="utf-8") as f:
    json.dump({"mcpServers": {"dithershop": entry}}, f, indent=2)
stamp = time.strftime("%Y%m%d-%H%M%S")
home = os.path.expanduser("~")
xdg = os.environ.get("XDG_CONFIG_HOME", os.path.join(home, ".config"))
def backup(p):
    shutil.copy2(p, f"{p}.bak-{stamp}")
# JSON clients that keep an mcpServers map: register only where the app is installed.
for p in [os.path.join(xdg, "Claude", "claude_desktop_config.json"), os.path.join(home, ".gemini", "config", "mcp_config.json")]:
    if not os.path.isdir(os.path.dirname(p)):
        continue
    data = {}
    if os.path.isfile(p):
        backup(p)
        with open(p, encoding="utf-8-sig") as f:
            text = f.read()
        data = json.loads(text) if text.strip() else {}
    data.setdefault("mcpServers", {})["dithershop"] = entry
    with open(p, "w", encoding="utf-8") as f:
        json.dump(data, f, indent=2)
    print(f"registered with {p}")
codex = os.path.join(home, ".codex", "config.toml")
if os.path.isdir(os.path.dirname(codex)):
    q = lambda s: '"' + s.replace("\\", "\\\\").replace('"', '\\"') + '"'
    block = "[mcp_servers.dithershop]\ncommand = " + q(cli) + "\nargs = [" + ", ".join(q(a) for a in args) + "]\nstartup_timeout_sec = 60\n"
    text = open(codex, encoding="utf-8").read() if os.path.isfile(codex) else ""
    if text:
        backup(codex)
    new, n = re.subn(r"\[mcp_servers\.dithershop\]\n(?:(?!\[).*\n?)*", lambda m: block + "\n", text)
    if n == 0:
        new = (text.rstrip("\n") + "\n\n" if text else "") + block
    open(codex, "w", encoding="utf-8").write(new)
    print(f"registered with {codex}")
PY
    if command -v claude >/dev/null; then
        claude mcp remove dithershop --scope user >/dev/null 2>&1 || true
        mapfile -t cmd < <(python3 -c 'import json,sys;e=json.load(open(sys.argv[1]))["mcpServers"]["dithershop"];print(e["command"]);[print(a) for a in e["args"]]' "$CONFIG/mcp.json")
        claude mcp add dithershop --scope user -- "${cmd[@]}" >/dev/null && say "registered with Claude Code"
    fi
    say "Agents may read: ${roots[*]}"
    say "Agents save into: $WRITE_ROOT"
    say "MCP entry for other clients: $CONFIG/mcp.json"
fi

say "Done. Start Dithershop from your application menu, or run: dithershop"
