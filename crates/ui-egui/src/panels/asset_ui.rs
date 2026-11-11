//! Window › Asset Search: find openly licensed photos, textures and HDRIs (or files in your own
//! library folders) and place one into the document. Searches and downloads run on worker
//! threads; the place itself is the engine's `assets.place` command, which MCP agents use too.

use std::collections::HashMap;
use std::sync::mpsc::{Receiver, Sender, channel};

use egui::{ColorImage, RichText, TextureHandle, vec2};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::PhotocraftApp;
use crate::theme::Tokens;

const MENU_ID: &str = "window.panel.assets";
const THUMB: f32 = 104.0;
/// Thumbnails fetched at once: enough to fill the grid quickly, few enough to be polite to the
/// image servers.
const THUMB_WORKERS: usize = 4;

/// Asset Search view state kept with the UI state.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct AssetUi {
    pub open: bool,
    #[serde(default)]
    pub query: String,
    /// `online`, `openverse`, `polyhaven` or `library` (empty = online).
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub kind: String,
}

enum Event {
    Results(Result<Value, String>),
    Thumb(String, Option<ColorImage>),
    Fetched(String, String, Result<String, String>),
}

/// What the panel holds while the app runs: results, thumbnails and the worker channel.
pub struct AssetRuntime {
    results: Vec<Value>,
    understood: String,
    selected: Option<usize>,
    thumbs: HashMap<String, Option<TextureHandle>>,
    status: String,
    busy: bool,
    /// A search or place asked for through the menu command's params, started on the next frame.
    pending_search: bool,
    pending_place: Option<usize>,
    /// Thumbnail downloads running now (at most [`THUMB_WORKERS`]).
    inflight: usize,
    tx: Sender<Event>,
    rx: Receiver<Event>,
}

impl Default for AssetRuntime {
    fn default() -> Self {
        let (tx, rx) = channel();
        AssetRuntime {
            results: Vec::new(),
            understood: String::new(),
            selected: None,
            thumbs: HashMap::new(),
            status: String::new(),
            busy: false,
            pending_search: false,
            pending_place: None,
            inflight: 0,
            tx,
            rx,
        }
    }
}

pub fn checked(app: &PhotocraftApp, id: &str) -> Option<bool> {
    (id == MENU_ID).then_some(app.ui.assets.open)
}

pub fn handles(id: &str) -> bool {
    id == MENU_ID
}

/// Window › Asset Search toggles the panel. With params (the control channel and agents) it
/// stays open and sets `query`, `source` and `kind`, starts a search with `search: true`, places
/// result `place` (an index), and replies with the panel's state either way.
pub fn menu(app: &mut PhotocraftApp, id: &str, params: &Value) -> Option<Result<Value, String>> {
    if id != MENU_ID {
        return None;
    }
    let driven = params.as_object().is_some_and(|p| !p.is_empty());
    if driven {
        app.ui.assets.open = true;
        let text = |k: &str| params.get(k).and_then(Value::as_str).map(str::to_owned);
        if let Some(q) = text("query") {
            app.ui.assets.query = q.chars().take(300).collect();
        }
        if let Some(src) = text("source") {
            app.ui.assets.source = src;
        }
        if let Some(kind) = text("kind") {
            app.ui.assets.kind = kind;
        }
        app.assets.pending_search |= params.get("search").and_then(Value::as_bool) == Some(true);
        if let Some(i) = params.get("place").and_then(Value::as_u64) {
            app.assets.pending_place = usize::try_from(i).ok();
        }
    } else {
        app.ui.assets.open = !app.ui.assets.open;
    }
    let titles: Vec<&str> = app.assets.results.iter().filter_map(|r| r["title"].as_str()).collect();
    Some(Ok(json!({
        "open": app.ui.assets.open, "query": app.ui.assets.query, "busy": app.assets.busy || app.assets.pending_search,
        "status": app.assets.status, "understood": app.assets.understood, "results": titles,
        "thumbnails": app.assets.thumbs.values().filter(|t| t.is_some()).count(),
    })))
}

#[cfg(not(target_arch = "wasm32"))]
fn folders(app: &PhotocraftApp) -> Vec<std::path::PathBuf> {
    photocraft_engine::asset_cmds::library_folders(&app.session)
}

/// Shrinks decoded thumbnail pixels to fit the grid cell.
#[cfg(not(target_arch = "wasm32"))]
fn thumb_image(bytes: &[u8]) -> Option<ColorImage> {
    let opts = photocraft_codecs::DecodeOptions {
        limits: photocraft_codecs::Limits { max_width: 2048, max_height: 2048, max_pixels: 2048 * 2048, max_alloc: 2048 * 2048 * 4 },
        ..Default::default()
    };
    let img = photocraft_codecs::decode_with(bytes, &opts).ok()?.convert(photocraft_codecs::ChannelLayout::Rgba, photocraft_codecs::SampleType::U8);
    let (w, h) = (img.width() as usize, img.height() as usize);
    let data = img.data();
    if w == 0 || h == 0 || data.len() != w * h * 4 {
        return None;
    }
    let scale = (w.max(h) as f32 / 208.0).max(1.0);
    let (tw, th) = (((w as f32 / scale) as usize).max(1), ((h as f32 / scale) as usize).max(1));
    let mut out = Vec::with_capacity(tw * th * 4);
    for y in 0..th {
        for x in 0..tw {
            let (sx, sy) = (((x as f32 * scale) as usize).min(w - 1), ((y as f32 * scale) as usize).min(h - 1));
            let i = (sy * w + sx) * 4;
            out.extend_from_slice(data.get(i..i + 4)?);
        }
    }
    Some(ColorImage::from_rgba_unmultiplied([tw, th], &out))
}

#[cfg(not(target_arch = "wasm32"))]
fn start_search(app: &mut PhotocraftApp, ctx: &egui::Context) {
    let source = if app.ui.assets.source.is_empty() { "online".to_string() } else { app.ui.assets.source.clone() };
    let kind = if app.ui.assets.kind.is_empty() { "any".to_string() } else { app.ui.assets.kind.clone() };
    let params = json!({"query": app.ui.assets.query, "source": source, "kind": kind, "limit": 30});
    let (tx, repaint, folders) = (app.assets.tx.clone(), ctx.clone(), folders(app));
    app.assets.busy = true;
    app.assets.status = "Searching…".into();
    let spawned = std::thread::Builder::new().name("asset-search".into()).spawn(move || {
        let r = photocraft_engine::asset_cmds::search_with(&folders, &params).map_err(|e| e.to_string());
        let _ = tx.send(Event::Results(r));
        repaint.request_repaint();
    });
    if spawned.is_err() {
        app.assets.busy = false;
        app.assets.status = "Could not start the search".into();
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn fetch_thumbs(app: &mut PhotocraftApp, ctx: &egui::Context) {
    for r in &app.assets.results {
        if app.assets.inflight >= THUMB_WORKERS {
            return;
        }
        let Some(url) = r["thumbnail"].as_str().map(str::to_owned) else { continue };
        if app.assets.thumbs.contains_key(&url) {
            continue;
        }
        app.assets.thumbs.insert(url.clone(), None);
        app.assets.inflight += 1;
        let (tx, repaint) = (app.assets.tx.clone(), ctx.clone());
        let _ = std::thread::Builder::new().name("asset-thumb".into()).spawn(move || {
            let img = photocraft_engine::asset_cmds::thumbnail(&url).ok().and_then(|b| thumb_image(&b));
            let _ = tx.send(Event::Thumb(url, img));
            repaint.request_repaint();
        });
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn start_place(app: &mut PhotocraftApp, ctx: &egui::Context, result: &Value) {
    let (Some(source), Some(id)) = (result["source"].as_str().map(str::to_owned), result["id"].as_str().map(str::to_owned)) else { return };
    let (tx, repaint, folders) = (app.assets.tx.clone(), ctx.clone(), folders(app));
    app.assets.busy = true;
    app.assets.status = format!("Downloading {}…", result["title"].as_str().unwrap_or("asset"));
    let _ = std::thread::Builder::new().name("asset-fetch".into()).spawn(move || {
        let r = photocraft_engine::asset_cmds::prefetch(&folders, &source, &id).map_err(|e| e.to_string());
        let _ = tx.send(Event::Fetched(source, id, r));
        repaint.request_repaint();
    });
}

fn drain(app: &mut PhotocraftApp, ctx: &egui::Context) {
    while let Ok(event) = app.assets.rx.try_recv() {
        match event {
            Event::Results(Ok(v)) => {
                app.assets.busy = false;
                app.assets.results = v["results"].as_array().cloned().unwrap_or_default();
                // Thumbnails of earlier searches are kept; only a few are fetched at a time.
                app.assets.selected = None;
                let u = &v["understood"];
                let words = u["words"].as_array().map(|w| w.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(" ")).unwrap_or_default();
                let mut parts = vec![if words.is_empty() { "anything".to_string() } else { format!("\"{words}\"") }];
                if let Some(k) = u["kind"].as_str() {
                    parts.push(k.to_string());
                }
                if let Some(o) = u["orientation"].as_str() {
                    parts.push(o.to_string());
                }
                app.assets.understood = format!("Searching for {}", parts.join(" · "));
                let errors: Vec<&str> = v["errors"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
                app.assets.status = match (app.assets.results.len(), errors.is_empty()) {
                    (0, true) => "No results. Try fewer or different words.".into(),
                    (n, true) => format!("{n} results"),
                    (n, false) => format!("{n} results (a source did not answer: {})", errors.join("; ")),
                };
            }
            Event::Results(Err(e)) => {
                app.assets.busy = false;
                app.assets.status = e;
            }
            Event::Thumb(url, img) => {
                app.assets.inflight = app.assets.inflight.saturating_sub(1);
                let tex = img.map(|img| ctx.load_texture(format!("asset-{url}"), img, egui::TextureOptions::LINEAR));
                app.assets.thumbs.insert(url, tex);
            }
            Event::Fetched(source, id, Ok(credit)) => {
                app.assets.busy = false;
                // In the app the place is a background job, so the credit comes from the fetch.
                let r = app.run("assets.place", json!({"source": source, "id": id}));
                app.assets.status = match r {
                    Ok(_) if credit.is_empty() => "Placed".into(),
                    Ok(_) => format!("Placed. Credit: {credit}"),
                    Err(e) => e,
                };
                app.sync_views();
            }
            Event::Fetched(_, _, Err(e)) => {
                app.assets.busy = false;
                app.assets.status = e;
            }
        }
    }
}

/// Render the Asset Search panel.
pub fn windows(app: &mut PhotocraftApp, ctx: &egui::Context) {
    drain(app, ctx);
    if !app.ui.assets.open {
        return;
    }
    let t = Tokens::get(ctx);
    let mut close = false;
    let mut search = false;
    let mut place: Option<Value> = None;
    let mut add_folder = false;
    let mut clear_folders = false;
    let folder_list: Vec<String> = app.session.prefs().plug_ins.asset_folders.clone();
    let save_folder: String = app.session.prefs().plug_ins.asset_save_folder.clone();
    let mut choose_save = false;
    let have_doc = app.session.active().is_some();
    let busy = app.assets.busy;
    // Field edits go to a copy, written back after the window closure.
    let mut ui_state = app.ui.assets.clone();
    let results = app.assets.results.clone();
    let mut selected = app.assets.selected;
    let (understood, status) = (app.assets.understood.clone(), app.assets.status.clone());
    let thumbs: HashMap<String, Option<TextureHandle>> = app.assets.thumbs.clone();

    crate::analysis_ui::panel_window(app, ctx, "asset-search", "Asset Search", vec2(40.0, 120.0), 540.0, |ui| {
        ui.horizontal(|ui| {
            ui.label(RichText::new("Asset Search").strong().color(t.text));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if crate::icons::button(ui, "x", 20.0, false, "Close").clicked() {
                    close = true;
                }
            });
        });
        ui.separator();
        ui.horizontal(|ui| {
            let field = ui
                .add(egui::TextEdit::singleline(&mut ui_state.query).hint_text("e.g. seamless rusty metal texture, tall neon city photo").desired_width(410.0));
            let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if ui.add_enabled(!busy, egui::Button::new("Search")).clicked() || (enter && !busy) {
                search = true;
            }
        });
        ui.horizontal(|ui| {
            let sources = [
                ("online", "Everywhere online"),
                ("openverse", "Photos & art (Openverse)"),
                ("polyhaven", "Textures & HDRIs (Poly Haven)"),
                ("library", "My library folders"),
            ];
            let current = if ui_state.source.is_empty() { "online".to_string() } else { ui_state.source.clone() };
            let shown = sources.iter().find(|(id, _)| *id == current.as_str()).map_or("Everywhere online", |(_, l)| *l);
            craft_ui::ComboBox::from_id_salt("asset-source").selected_text(shown).width(230.0).show_ui(ui, |ui| {
                for (id, label) in sources {
                    if ui.selectable_label(current == id, label).clicked() {
                        ui_state.source = id.to_string();
                    }
                }
            });
            let kinds = [("any", "Any kind"), ("photo", "Photo"), ("illustration", "Illustration"), ("texture", "Texture"), ("hdri", "HDRI")];
            let kind = if ui_state.kind.is_empty() { "any".to_string() } else { ui_state.kind.clone() };
            let shown = kinds.iter().find(|(id, _)| *id == kind.as_str()).map_or("Any kind", |(_, l)| *l);
            craft_ui::ComboBox::from_id_salt("asset-kind").selected_text(shown).width(130.0).show_ui(ui, |ui| {
                for (id, label) in kinds {
                    if ui.selectable_label(kind == id, label).clicked() {
                        ui_state.kind = id.to_string();
                    }
                }
            });
        });
        if ui_state.source == "library" {
            ui.horizontal_wrapped(|ui| {
                if folder_list.is_empty() {
                    ui.weak("No library folders yet.");
                } else {
                    ui.weak(format!("Folders: {}", folder_list.join(" · ")));
                }
                add_folder |= ui.small_button("Add folder…").clicked();
                if !folder_list.is_empty() {
                    clear_folders |= ui.small_button("Clear").clicked();
                }
            });
        }
        if ui_state.source != "library" {
            ui.horizontal_wrapped(|ui| {
                if save_folder.trim().is_empty() {
                    ui.weak("Placed assets aren't kept.");
                } else {
                    ui.weak(format!("Placed assets are kept in {save_folder}"));
                }
                choose_save |= ui.small_button("Keep in…").on_hover_text("Every asset you place is also saved in this folder, for reuse").clicked();
            });
        }
        if !understood.is_empty() {
            ui.label(RichText::new(&understood).color(t.text_dim).size(11.0))
                .on_hover_text("Kind and orientation words become filters; results are ranked by how many of the remaining words they match");
        }
        ui.add_space(4.0);
        egui::ScrollArea::vertical().id_salt("asset-results").max_height(360.0).show(ui, |ui| {
            // Fixed rows of four keep the panel its own width (wrapping follows the window).
            for (row, chunk) in results.chunks(4).enumerate() {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
                    for (k, r) in chunk.iter().enumerate() {
                        let i = row * 4 + k;
                        let cell = ui.vertical(|ui| {
                            ui.set_width(THUMB + 18.0);
                            let (rect, resp) = ui.allocate_exact_size(vec2(THUMB + 18.0, THUMB), egui::Sense::click());
                            ui.painter().rect_filled(rect, 3.0, t.field);
                            let tex = r["thumbnail"].as_str().and_then(|u| thumbs.get(u)).and_then(Option::as_ref);
                            if let Some(tex) = tex {
                                let size = tex.size_vec2();
                                let s = (rect.width() / size.x).min(rect.height() / size.y);
                                let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
                                ui.painter().image(tex.id(), egui::Rect::from_center_size(rect.center(), size * s), uv, egui::Color32::WHITE);
                            } else {
                                ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, "Loading…", egui::FontId::proportional(11.0), t.text_faint);
                            }
                            let stroke = if selected == Some(i) { egui::Stroke::new(2.0, t.accent) } else { egui::Stroke::new(1.0, t.separator) };
                            ui.painter().rect_stroke(rect, 3.0, stroke, egui::StrokeKind::Outside);
                            ui.add(egui::Label::new(RichText::new(r["title"].as_str().unwrap_or("")).size(10.5).color(t.text_dim)).truncate());
                            resp
                        });
                        let resp = cell.inner.on_hover_text(format!(
                            "{}
{}",
                            r["title"].as_str().unwrap_or(""),
                            r["license"].as_str().unwrap_or("")
                        ));
                        if resp.clicked() {
                            selected = Some(i);
                        }
                        if resp.double_clicked() {
                            place = Some(r.clone());
                        }
                    }
                });
            }
        });
        if let Some(r) = selected.and_then(|i| results.get(i)) {
            ui.separator();
            ui.label(RichText::new(r["title"].as_str().unwrap_or("")).strong());
            let by = r["author"].as_str().filter(|a| !a.is_empty()).map(|a| format!("by {a} · ")).unwrap_or_default();
            ui.label(RichText::new(format!("{by}{}", r["license"].as_str().unwrap_or(""))).color(t.text_dim));
            ui.horizontal(|ui| {
                if let Some(page) = r["page"].as_str().filter(|p| p.starts_with("https://")) {
                    ui.hyperlink_to("Source page", page);
                }
                if ui.add_enabled(have_doc && !busy, egui::Button::new("Place in document")).on_disabled_hover_text("Open a document first").clicked() {
                    place = Some(r.clone());
                }
            });
        }
        if !status.is_empty() {
            ui.label(RichText::new(&status).color(t.text_faint).size(11.0));
        }
    });

    app.assets.selected = selected;
    app.ui.assets = ui_state;
    if close {
        app.ui.assets.open = false;
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let search = search || std::mem::take(&mut app.assets.pending_search);
        if let Some(i) = app.assets.pending_place.take()
            && let Some(r) = app.assets.results.get(i).cloned()
        {
            app.assets.selected = Some(i);
            place = Some(r);
        }
        if search {
            start_search(app, ctx);
        }
        if let Some(r) = place {
            start_place(app, ctx, &r);
        }
        fetch_thumbs(app, ctx);
        if add_folder {
            let mut next = folder_list.clone();
            let _ = app.ask_folder(move |app, folder| {
                next.push(folder);
                let r = app.run("assets.library.setFolders", json!({"folders": next}));
                if r.is_ok() {
                    crate::prefs_ui::save_preferences(app)?;
                }
                r
            });
        }
        if choose_save {
            let _ = app.ask_folder(move |app, folder| {
                let r = app.run("assets.library.setSaveFolder", json!({"folder": folder}));
                if r.is_ok() {
                    crate::prefs_ui::save_preferences(app)?;
                }
                r
            });
        }
        if clear_folders {
            let r = app.run("assets.library.setFolders", json!({"folders": []}));
            app.assets.status = match r.and_then(|_| crate::prefs_ui::save_preferences(app).map(|_| ())) {
                Ok(()) => "Library folders cleared".into(),
                Err(e) => e,
            };
        }
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = (search, place, add_folder, clear_folders, choose_save);
    }
}
