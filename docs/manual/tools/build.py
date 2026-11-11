"""Builds the Dithershop manual: a static HTML site from the chapters in `docs/manual/content`, the
tool and panel reference, the app's menu catalog and its live keyboard shortcuts.

    python docs/manual/tools/build.py <catalog.json> <shortcuts.json> <images dir> <output dir>
"""
import html
import json
import re
import shutil
import sys
from pathlib import Path

here = Path(__file__).resolve().parent
content = here.parent / "content"
sys.path.insert(0, str(content))
import reference  # noqa: E402

catalog = json.loads(Path(sys.argv[1]).read_text(encoding="utf-8"))
shortcuts = json.loads(Path(sys.argv[2]).read_text(encoding="utf-8"))
images = Path(sys.argv[3])
out = Path(sys.argv[4])

PAGES = [
    ("01-getting-started", "index", "Getting started"),
    ("02-workspace", "workspace", "The workspace"),
    (None, "tools", "Tools"),
    (None, "panels", "Panels"),
    ("03-layers", "layers", "Layers, masks and Smart Objects"),
    ("04-selections", "selections", "Selections"),
    ("05-adjustments-filters", "adjustments", "Adjustments and filters"),
    ("06-type-shapes", "type", "Type and shapes"),
    ("07-dither-studio", "dither-studio", "Dither Studio"),
    ("08-motion-video", "motion", "Motion, animation and video"),
    ("09-assets", "assets", "Asset Search"),
    ("10-files", "files", "Files, export and installing"),
    ("11-agents", "agents", "AI agents (MCP)"),
    (None, "menus", "Menu reference"),
    (None, "shortcuts", "Keyboard shortcuts"),
    ("12-troubleshooting", "troubleshooting", "Troubleshooting and limits"),
]


def keys(s):
    """`Cmd+Shift+N` as Windows shows it."""
    if not s:
        return ""
    return s.replace("Cmd", "Ctrl")


def kbd(s):
    return "".join(f"<kbd>{html.escape(k)}</kbd>" if i == 0 else f"+<kbd>{html.escape(k)}</kbd>" for i, k in enumerate(keys(s).split("+"))) if s else ""


def inline(text):
    t = html.escape(text, quote=False)
    t = re.sub(r"`([^`]+)`", r"<code>\1</code>", t)
    t = re.sub(r"\*\*([^*]+)\*\*", r"<strong>\1</strong>", t)
    t = re.sub(r"(?<![\w*])\*([^*\s][^*]*)\*(?!\w)", r"<em>\1</em>", t)
    t = re.sub(r"\[([^\]]+)\]\(([^)\s]+)\)", lambda m: f'<a href="{m.group(2)}">{m.group(1)}</a>', t)
    return t


def slug(text):
    return re.sub(r"[^a-z0-9]+", "-", text.lower()).strip("-")


def markdown(md):
    """The subset the chapters use: headings (with optional `{ #id }`), paragraphs, lists,
    tables, fenced code and images."""
    out_lines, lines, i = [], md.replace("\r\n", "\n").split("\n"), 0
    while i < len(lines):
        line = lines[i]
        if not line.strip():
            i += 1
            continue
        if line.startswith("```"):
            j = i + 1
            while j < len(lines) and not lines[j].startswith("```"):
                j += 1
            out_lines.append("<pre><code>" + html.escape("\n".join(lines[i + 1:j])) + "</code></pre>")
            i = j + 1
            continue
        m = re.match(r"(#{1,4})\s+(.*?)(?:\s*\{\s*#([\w-]+)\s*\})?\s*$", line)
        if m:
            level, text, anchor = len(m.group(1)), m.group(2), m.group(3) or slug(m.group(2))
            out_lines.append(f'<h{level} id="{anchor}">{inline(text)}</h{level}>')
            i += 1
            continue
        img = re.match(r"!\[([^\]]*)\]\(([^)]+)\)\s*$", line)
        if img:
            figs = []
            while i < len(lines) and (m2 := re.match(r"!\[([^\]]*)\]\(([^)]+)\)\s*$", lines[i])):
                figs.append(f'<figure><a href="{m2.group(2)}"><img src="{m2.group(2)}" alt="{html.escape(m2.group(1))}" loading="lazy"></a><figcaption>{inline(m2.group(1))}</figcaption></figure>')
                i += 1
            cls = "figs" if len(figs) > 1 else "fig"
            out_lines.append(f'<div class="{cls}">' + "".join(figs) + "</div>")
            continue
        if line.startswith("|"):
            rows = []
            while i < len(lines) and lines[i].startswith("|"):
                rows.append([c.strip() for c in lines[i].strip().strip("|").split(" | ")])
                i += 1
            head, body = rows[0], [r for r in rows[1:] if not all(set(c) <= set("-: ") for c in r)]
            t = "<table><thead><tr>" + "".join(f"<th>{inline(c)}</th>" for c in head) + "</tr></thead><tbody>"
            t += "".join("<tr>" + "".join(f"<td>{inline(c)}</td>" for c in r) + "</tr>" for r in body) + "</tbody></table>"
            out_lines.append(t)
            continue
        if re.match(r"(\d+\.|-)\s", line):
            ordered = line[0].isdigit()
            items = []
            while i < len(lines) and re.match(r"(\d+\.|-)\s", lines[i]):
                items.append(inline(re.sub(r"^(\d+\.|-)\s+", "", lines[i])))
                i += 1
            tag = "ol" if ordered else "ul"
            out_lines.append(f"<{tag}>" + "".join(f"<li>{x}</li>" for x in items) + f"</{tag}>")
            continue
        para = []
        while i < len(lines) and lines[i].strip() and not re.match(r"(#{1,4}\s|\||```|!\[|\d+\.\s|-\s)", lines[i]):
            para.append(lines[i])
            i += 1
        out_lines.append("<p>" + inline(" ".join(para)) + "</p>")
    return "\n".join(out_lines)


def image(name, alt):
    return f'<figure><a href="images/{name}.jpg"><img src="images/{name}.jpg" alt="{html.escape(alt)}" loading="lazy"></a></figure>' if (images / f"{name}.jpg").exists() else ""


def tools_page():
    by = {t["name"]: t for t in catalog["tools"]}
    parts = ["<h1>Tools</h1>", "<p>Every tool in the toolbar, grouped as they appear. The picture under each name is its <strong>options bar</strong>, the settings across the top of the window while the tool is active. Press the shortcut key to choose a tool; Shift plus the key cycles through tools that share it.</p>"]
    toc = []
    for title, intro, names in reference.TOOL_GROUPS:
        sid = slug(title)
        toc.append(f'<a href="#{sid}">{html.escape(title)}</a>')
        parts.append(f'<h2 id="{sid}">{html.escape(title)}</h2><p>{inline(intro)}</p>')
        for n in names:
            t = by.get(n, {"label": n, "key": ""})
            desc, tips = reference.TOOLS.get(n, ("", []))
            key = f' <span class="key">{kbd(t["key"])}</span>' if t.get("key") else ""
            parts.append(f'<section class="tool" id="{n}"><h3>{html.escape(t["label"])}{key}</h3>{image("tool-" + n, t["label"] + " options bar")}<p>{inline(desc)}</p>')
            if tips:
                parts.append("<ul class='tips'>" + "".join(f"<li>{inline(x)}</li>" for x in tips) + "</ul>")
            parts.append("</section>")
    parts.insert(2, '<p class="toc">' + " · ".join(toc) + "</p>")
    return "\n".join(parts)


def panels_page():
    parts = ["<h1>Panels</h1>", "<p>Panels show and edit everything that isn't on the canvas. Open or close any of them from the <strong>Window</strong> menu; drag a tab to dock it elsewhere or float it.</p>"]
    order = [m["id"][13:] for m in catalog["menus"] if m["id"].startswith("window.panel.")]
    for pid in order:
        if pid not in reference.PANELS:
            continue
        title, desc = reference.PANELS[pid]
        short = next((s.get("shortcut") for s in shortcuts if s["id"] == f"window.panel.{pid}" and s.get("shortcut")), None)
        key = f' <span class="key">{kbd(short)}</span>' if short else ""
        parts.append(f'<section id="{pid}"><h2>{html.escape(title)}{key}</h2>{image("panel-" + pid, title + " panel")}<p>{inline(desc)}</p></section>')
    return "\n".join(parts)


def menus_page():
    live = {s["id"]: s.get("shortcut") for s in shortcuts}
    items = catalog["menus"] + [s for s in catalog["shell"] if s["path"] and s["path"][0] == "Help"]
    tops = []
    for m in items:
        if m["path"] and m["path"][0] not in tops:
            tops.append(m["path"][0])
    parts = ["<h1>Menu reference</h1>", "<p>Every command in the menu bar, in menu order, with its keyboard shortcut. Greyed-out commands in the app need something first, such as an open document or a selection. <strong>Edit › Search</strong> (Ctrl+F) finds any command by name.</p>",
             '<p class="toc">' + " · ".join(f'<a href="#{slug(t)}">{t}</a>' for t in tops) + "</p>"]
    for top in tops:
        parts.append(f'<h2 id="{slug(top)}">{top}</h2>{image("menu-" + top, top + " menu")}<table class="menu"><thead><tr><th>Command</th><th>Shortcut</th></tr></thead><tbody>')
        for m in items:
            if not m["path"] or m["path"][0] != top or m["label"] == "---":
                continue
            sub = " › ".join(m["path"][1:])
            label = (f'<span class="sub">{html.escape(sub)} ›</span> ' if sub else "") + html.escape(m["label"])
            short = live.get(m["id"]) or m.get("shortcut")
            parts.append(f"<tr><td>{label}</td><td>{kbd(short)}</td></tr>")
        parts.append("</tbody></table>")
    return "\n".join(parts)


def shortcuts_page():
    parts = ["<h1>Keyboard shortcuts</h1>", "<p>The shortcuts Dithershop uses by default. Change them in <strong>Edit › Keyboard Shortcuts…</strong>.</p>", "<h2 id='tools'>Tools</h2><table><thead><tr><th>Key</th><th>Tools</th></tr></thead><tbody>"]
    groups = {}
    for t in catalog["tools"]:
        if t["key"]:
            groups.setdefault(t["key"], []).append(t["label"])
    for k, labels in groups.items():
        parts.append(f"<tr><td>{kbd(k)}</td><td>{html.escape(', '.join(labels))}</td></tr>")
    parts.append("</tbody></table>")
    by_menu = {}
    for s in shortcuts:
        if s.get("shortcut") and not s["id"].startswith("tools.select."):
            menu = (s.get("menu") or ["Other"])[0] or "Other"
            by_menu.setdefault(menu, []).append(s)
    for menu, rows in by_menu.items():
        parts.append(f"<h2 id='{slug(menu)}'>{html.escape(menu)}</h2><table><thead><tr><th>Shortcut</th><th>Command</th></tr></thead><tbody>")
        for s in rows:
            alts = "".join(f" or {kbd(a)}" for a in s.get("alternates") or [])
            parts.append(f"<tr><td>{kbd(s['shortcut'])}{alts}</td><td>{html.escape(s['label'])}</td></tr>")
        parts.append("</tbody></table>")
    parts.append("<h2 id='other'>While working</h2><table><tbody>"
                 "<tr><td><kbd>Space</kbd> (hold)</td><td>Hand tool: pan the view</td></tr>"
                 "<tr><td><kbd>[</kbd> <kbd>]</kbd></td><td>Brush size smaller / larger</td></tr>"
                 "<tr><td><kbd>Shift</kbd> drag</td><td>Constrain: squares, circles, straight lines; add to a selection</td></tr>"
                 "<tr><td><kbd>Alt</kbd> drag</td><td>Subtract from a selection; with the Move tool, move a copy</td></tr>"
                 "<tr><td><kbd>Enter</kbd> / <kbd>Esc</kbd></td><td>Apply / cancel a crop or transform</td></tr>"
                 "<tr><td>Arrow keys</td><td>Nudge with the Move tool (Shift: 10 px)</td></tr></tbody></table>")
    return "\n".join(parts)


CSS = """
:root{--bg:#f6f6f4;--panel:#ffffff;--text:#1d1d22;--dim:#5b5b66;--line:#e2e2e6;--accent:#5b46d6;--code:#efeff3}
@media (prefers-color-scheme:dark){:root{--bg:#141418;--panel:#1c1c22;--text:#e8e8ee;--dim:#a3a3b0;--line:#2c2c35;--accent:#a596ff;--code:#26262e}}
*{box-sizing:border-box}body{margin:0;font:16px/1.6 "Segoe UI",system-ui,sans-serif;background:var(--bg);color:var(--text)}
nav{position:fixed;top:0;left:0;bottom:0;width:260px;overflow:auto;padding:24px 18px;background:var(--panel);border-right:1px solid var(--line)}
nav .brand{font-weight:700;font-size:18px;margin-bottom:4px}nav .sub{color:var(--dim);font-size:12px;letter-spacing:.08em;text-transform:uppercase;margin-bottom:18px}
nav a{display:block;padding:6px 10px;border-radius:6px;color:var(--text);text-decoration:none;font-size:14.5px}nav a:hover{background:var(--code)}nav a.on{background:var(--accent);color:#fff}
main{margin-left:260px;padding:40px 48px 80px;max-width:1080px}
h1{font-size:34px;margin:0 0 16px}h2{font-size:24px;margin:40px 0 10px;padding-top:8px;border-top:1px solid var(--line)}h3{font-size:19px;margin:28px 0 6px}
a{color:var(--accent)}p,li{max-width:76ch}code,kbd{font:13.5px Consolas,monospace;background:var(--code);border-radius:4px;padding:1px 5px}
kbd{border:1px solid var(--line);border-bottom-width:2px}pre{background:var(--code);padding:14px 16px;border-radius:8px;overflow:auto}pre code{background:none;padding:0}
table{border-collapse:collapse;width:100%;margin:12px 0 20px;font-size:14.5px}th,td{text-align:left;vertical-align:top;padding:7px 10px;border-bottom:1px solid var(--line)}th{color:var(--dim);font-weight:600}
table.menu td:last-child{white-space:nowrap;width:1%}.sub{color:var(--dim)}
figure{margin:14px 0}figure img{max-width:100%;border:1px solid var(--line);border-radius:6px;display:block}figcaption{color:var(--dim);font-size:13px;margin-top:4px}
.figs{display:grid;grid-template-columns:repeat(auto-fill,minmax(300px,1fr));gap:14px}
.tool{border-bottom:1px solid var(--line);padding-bottom:10px}.tool figure img{max-height:56px;object-fit:cover;object-position:left}.key{font-size:14px;margin-left:8px}
.tips{color:var(--dim)}.toc{line-height:2}.pager{display:flex;justify-content:space-between;margin-top:48px;border-top:1px solid var(--line);padding-top:16px}
@media (max-width:800px){nav{position:static;width:auto;border-right:0;border-bottom:1px solid var(--line)}main{margin-left:0;padding:24px 16px}}
"""


def page(fname, title, body):
    nav = "".join(f'<a href="{f}.html" class="{"on" if f == fname else ""}">{html.escape(t)}</a>' for _, f, t in PAGES)
    idx = [p[1] for p in PAGES].index(fname)
    prev = f'<a href="{PAGES[idx - 1][1]}.html">← {html.escape(PAGES[idx - 1][2])}</a>' if idx > 0 else "<span></span>"
    nxt = f'<a href="{PAGES[idx + 1][1]}.html">{html.escape(PAGES[idx + 1][2])} →</a>' if idx + 1 < len(PAGES) else "<span></span>"
    return f"""<!doctype html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>{html.escape(title)} – Dithershop Manual</title><link rel="stylesheet" href="style.css"></head>
<body><nav><div class="brand">Dithershop</div><div class="sub">Manual</div>{nav}</nav>
<main>{body}<div class="pager">{prev}{nxt}</div></main></body></html>"""


if out.exists():
    shutil.rmtree(out)
(out / "images").mkdir(parents=True)
for img in images.glob("*.jpg"):
    shutil.copy(img, out / "images" / img.name)
(out / "style.css").write_text(CSS, encoding="utf-8")
generated = {"tools": tools_page, "panels": panels_page, "menus": menus_page, "shortcuts": shortcuts_page}
for src, fname, title in PAGES:
    body = generated[fname]() if src is None else markdown((content / f"{src}.md").read_text(encoding="utf-8"))
    (out / f"{fname}.html").write_text(page(fname, title, body), encoding="utf-8")
print(f"{len(PAGES)} pages, {len(list((out / 'images').glob('*.jpg')))} images -> {out}")
