"""Reads the app's menu catalog and tool list into JSON for the manual generator.

Sources: `crates/ui-egui/src/menu_catalog.rs` (every menu item: path, label, shortcut, command id),
`crates/engine/src/shell_commands.rs` (shell items such as Help links) and
`crates/ui-egui/src/state/tool.rs` (tool names, labels and shortcut keys).
"""
import json
import re
import sys
from pathlib import Path

root = Path(__file__).resolve().parents[3]
out = Path(sys.argv[1]) if len(sys.argv) > 1 else root / "target" / "manual" / "catalog.json"


def strings(s):
    return re.findall(r'"((?:[^"\\]|\\.)*)"', s)


catalog = []
text = (root / "crates/ui-egui/src/menu_catalog.rs").read_text(encoding="utf-8")
row = re.compile(r'^\s*\(&\[(?P<path>[^\]]*)\],\s*"(?P<label>(?:[^"\\]|\\.)*)",\s*(?P<short>None|Some\("(?:[^"\\]|\\.)*"\)),\s*"(?P<id>[^"]*)"\),', re.M)
for m in row.finditer(text):
    short = m.group("short")
    catalog.append({
        "path": strings(m.group("path")),
        "label": m.group("label").replace('\\"', '"'),
        "shortcut": None if short == "None" else strings(short)[0],
        "id": m.group("id"),
    })

shell = []
stext = (root / "crates/engine/src/shell_commands.rs").read_text(encoding="utf-8")
for m in re.finditer(r'\("(?P<id>[a-zA-Z.]+)",\s*"(?P<label>(?:[^"\\]|\\.)*)",\s*&\[(?P<path>[^\]]*)\],\s*(?P<short>None|Some\("[^"]*"\))\)', stext):
    short = m.group("short")
    shell.append({"path": strings(m.group("path")), "label": m.group("label"), "shortcut": None if short == "None" else strings(short)[0], "id": m.group("id")})

ttext = (root / "crates/ui-egui/src/state/tool.rs").read_text(encoding="utf-8", errors="ignore")
labels = dict(re.findall(r'Tool::(\w+) => "([^"]+ Tool)"', ttext))
keys = {}
for names, key in re.findall(r"((?:Tool::\w+\s*\|?\s*)+)=> '(.)'", ttext):
    for n in re.findall(r"Tool::(\w+)", names):
        keys[n] = key.strip("\\0").strip()
order = re.findall(r"Tool::(\w+),", ttext[ttext.find("pub const ALL"):ttext.find("pub fn label")])
tools = [{"name": n, "label": labels.get(n, n), "key": keys.get(n, "")} for n in order]

out.parent.mkdir(parents=True, exist_ok=True)
out.write_text(json.dumps({"menus": catalog, "shell": shell, "tools": tools}, indent=1), encoding="utf-8")
print(f"{len(catalog)} menu items, {len(shell)} shell items, {len(tools)} tools -> {out}")
