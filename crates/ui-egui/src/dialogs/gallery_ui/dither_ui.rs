use egui::{Align2, FontId, Painter, Rect, RichText, Ui, pos2, vec2};
use photocraft_algo::quantize::Rgb8;
use photocraft_algo::{DITHER_SCREENS, GalleryFilter as F};
use serde_json::{Map, Value, json};

use super::{EffectLayer, GalleryDialog, Tokens, image};
use crate::PhotocraftApp;
use photocraft_doc::LayerId;
use photocraft_engine::gallery_cmds::{PLATES, cmyk_proof, svg_paths};

use photocraft_engine::gallery_cmds::dither_presets::{HUES, PALETTE_GROUPS, SWATCHES, looks};

/// The palette a stage starts with: the first preset (Newsprint).
fn default_palette() -> &'static [&'static str] {
    PALETTE_GROUPS.first().and_then(|(_, list)| list.first()).map_or(&["#000000", "#ffffff"], |(_, colors)| colors)
}

/// A grid of preset swatches; returns the one clicked.
pub(super) fn swatch_grid(ui: &mut Ui) -> Option<Rgb8> {
    let mut picked = None;
    egui::Grid::new("dither-swatches").spacing(vec2(3.0, 3.0)).show(ui, |ui| {
        for (i, (name, hex)) in SWATCHES.iter().enumerate() {
            let Some(color) = parse_hex(&json!(hex)) else { continue };
            let (rect, response) = ui.allocate_exact_size(vec2(20.0, 20.0), egui::Sense::click());
            ui.painter().rect_filled(rect, 3.0, egui::Color32::from_rgb(color[0], color[1], color[2]));
            if response.hovered() {
                ui.painter().rect_stroke(rect, 3.0, egui::Stroke::new(1.5, ui.visuals().strong_text_color()), egui::StrokeKind::Inside);
            }
            if response.on_hover_text(format!("{name} \u{b7} {hex}")).clicked() {
                picked = Some(color);
                ui.close();
            }
            if i % 9 == 8 {
                ui.end_row();
            }
        }
    });
    picked
}

/// A small "▾" menu of preset swatches beside a color button.
pub(super) fn swatch_menu(ui: &mut Ui, color: &mut Rgb8) -> bool {
    let mut changed = false;
    ui.menu_button("\u{25be}", |ui| {
        if let Some(c) = swatch_grid(ui) {
            *color = c;
            changed = true;
        }
    })
    .response
    .on_hover_text("Preset colors");
    changed
}

/// Named hues for a hue slider (Glow, Light Orbs).
pub(super) fn hue_menu(ui: &mut Ui, hue: &mut f32) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.menu_button("Hue presets \u{25be}", |ui| {
            for &(name, degrees) in HUES {
                if ui.button(format!("{name}  {degrees}\u{b0}")).clicked() {
                    *hue = f32::from(degrees);
                    changed = true;
                    ui.close();
                }
            }
        });
    });
    changed
}

/// The "+ Effect" menu, grouped. Every effect in [`F::DITHER_EFFECTS`] appears once (a test
/// checks), glow and light first.
pub(super) const EFFECT_GROUPS: &[(&str, &[F])] = &[
    ("FLARE & SKY", &[F::LensFlare, F::Sky, F::Aurora, F::Particles]),
    ("GLOW & LIGHT", &[F::Glow, F::LightOrbs, F::Bloom, F::NeonGlow, F::DiffuseGlow, F::CharacterGlow, F::GlowingEdges, F::SoftFocus]),
    (
        "GLITCH & SIGNAL",
        &[F::BlockCompression, F::ChannelSplit, F::SignalTear, F::SignalLines, F::PixelSort, F::Pixelate, F::ChromaticAberration, F::WaveDisplace],
    ),
    ("TONE", &[F::Posterize]),
    ("SPECIALTY SCREENS", &[F::ShapeScreen, F::CharacterScreen, F::HalftonePattern]),
    (
        "PRINT & TEXTURE",
        &[
            F::Grain,
            F::FilmGrain,
            F::Reticulation,
            F::Photocopy,
            F::Stamp,
            F::Spatter,
            F::InkBleed,
            F::Texturizer,
            F::Patchwork,
            F::MosaicTiles,
            F::StainedGlass,
            F::TornEdges,
            F::WaterPaper,
        ],
    ),
    ("PAINT & SKETCH", &[F::GraphicPen, F::Cutout, F::PosterEdges, F::AccentedEdges, F::DetailBoost, F::Glass, F::OceanRipple]),
];

pub(super) fn in_library(f: F) -> bool {
    f == F::PaletteDither || F::DITHER_EFFECTS.contains(&f)
}

pub(super) fn effect_name(effect: &EffectLayer) -> &str {
    if effect.filter == F::PaletteDither
        && let Some(mode) = effect.params.get("algorithm").and_then(Value::as_str)
        && let Some(screen) = DITHER_SCREENS.iter().find(|screen| screen.id == mode)
    {
        return screen.name;
    }
    effect.filter.name()
}

pub(super) fn title(p: &Painter, rect: Rect, t: &Tokens, layer: &str, canvas: photocraft_geom::Rect) {
    let left = rect.left() + 16.0;
    let mark = Rect::from_min_size(pos2(left, rect.top() + 17.0), vec2(22.0, 22.0));
    p.rect_filled(mark, 4.0, t.accent_soft);
    for (x, y) in [(5.0, 5.0), (11.0, 5.0), (5.0, 11.0), (11.0, 11.0), (15.0, 15.0)] {
        p.rect_filled(Rect::from_min_size(mark.min + vec2(x, y), vec2(3.0, 3.0)), 0.5, t.accent);
    }
    p.text(pos2(left + 33.0, rect.top() + 13.0), Align2::LEFT_TOP, "Dither Studio", FontId::proportional(18.0), t.text);
    p.text(pos2(left + 33.0, rect.top() + 36.0), Align2::LEFT_TOP, "DITHERSHOP  /  IMAGE EFFECTS", FontId::monospace(9.0), t.text_faint);
    let label = format!("{} × {} px", canvas.width(), canvas.height());
    p.text(rect.right_center() - vec2(16.0, 0.0), Align2::RIGHT_CENTER, label, FontId::monospace(12.0), t.text_dim);
    let width = (rect.width() - 430.0).max(0.0);
    if width > 80.0 {
        let area = Rect::from_center_size(rect.center(), vec2(width, rect.height()));
        p.with_clip_rect(area).text(area.center(), Align2::CENTER_CENTER, layer, FontId::proportional(13.0), t.text_dim);
    }
}

pub(super) fn library(ui: &mut Ui, d: &mut GalleryDialog, t: &Tokens) {
    ui.set_min_width(ui.available_width());
    ui.label(RichText::new("TREATMENTS").color(t.accent).monospace().size(11.0));
    let families = ["All screens", "Diffusion", "Ordered", "Pattern", "Modulation"];
    let family_id = ui.make_persistent_id("dither_screen_family");
    let mut family = ui.data(|data| data.get_temp::<usize>(family_id)).unwrap_or(0).min(families.len() - 1);
    ui.horizontal_wrapped(|ui| {
        craft_ui::ComboBox::from_id_salt("screen_family").selected_text(families[family]).show_ui(ui, |ui| {
            for (index, label) in families.iter().enumerate() {
                ui.selectable_value(&mut family, index, *label);
            }
        });
        ui.menu_button("+ Effect", |ui| {
            egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
                for (group, effects) in EFFECT_GROUPS {
                    ui.label(RichText::new(*group).monospace().size(10.0).color(t.accent));
                    for &effect in *effects {
                        if ui.add_enabled(d.effects.len() < 32, egui::Button::new(effect.name())).clicked() {
                            d.add();
                            *d.cur() = EffectLayer::new(effect);
                            ui.close();
                        }
                    }
                    ui.add_space(4.0);
                }
            });
        });
    });
    ui.data_mut(|data| data.insert_temp(family_id, family));
    ui.add_space(5.0);
    let screen = if d.effects.get(d.selected).is_some_and(|e| e.filter == F::PaletteDither) {
        Some(d.selected)
    } else {
        d.effects.iter().rposition(|e| e.filter == F::PaletteDither)
    };
    for item in DITHER_SCREENS.iter().filter(|item| family == 0 || item.family == families[family]) {
        let selected = screen.and_then(|i| d.effects.get(i)).and_then(|e| e.params.get("algorithm")).and_then(Value::as_str) == Some(item.id);
        let button = egui::Button::selectable(selected, item.name).min_size(vec2(ui.available_width(), 26.0));
        if ui.add_enabled(screen.is_some() || d.effects.len() < 32, button).clicked() {
            if let Some(index) = screen {
                d.selected = index;
            } else {
                d.effects.insert(0, EffectLayer::new(F::PaletteDither));
                d.selected = 0;
            }
            d.cur().params.insert("algorithm".into(), json!(item.id));
        }
    }
}

fn to_hex([r, g, b]: Rgb8) -> String {
    format!("#{r:02x}{g:02x}{b:02x}")
}

fn parse_hex(value: &Value) -> Option<Rgb8> {
    let hex = value.as_str()?.strip_prefix('#')?;
    let value = u32::from_str_radix(hex, 16).ok()?;
    (hex.len() == 6).then_some([(value >> 16) as u8, (value >> 8) as u8, value as u8])
}

/// The palette editor. `optional`: the effect colours itself from its hue without a palette
/// (Lens Flare, Sky, Aurora, Particles), so the palette can be added and cleared.
pub(super) fn palette(ui: &mut Ui, params: &mut Map<String, Value>, t: &Tokens, optional: bool) -> bool {
    if optional && !params.get("palette").and_then(Value::as_array).is_some_and(|a| a.len() >= 2) {
        ui.add_space(5.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new("PALETTE").monospace().color(t.accent).size(11.0));
            ui.label(RichText::new("off: colors come from the hue").color(t.text_faint).size(11.0));
        });
        ui.horizontal(|ui| {
            if ui.button("Use a palette").clicked() {
                params.insert("palette".into(), json!(default_palette()));
            }
            ui.menu_button("Presets", |ui| {
                for &(group, list) in PALETTE_GROUPS {
                    ui.menu_button(group, |ui| {
                        for &(name, hexes) in list {
                            if palette_button(ui, name, hexes).clicked() {
                                params.insert("palette".into(), json!(hexes));
                                ui.close();
                            }
                        }
                    });
                }
            });
        });
        return false;
    }
    if optional && ui.small_button("Clear palette").on_hover_text("Color from the hue again").clicked() {
        params.remove("palette");
        return false;
    }
    let mut colors: Vec<Rgb8> = params
        .get("palette")
        .and_then(Value::as_array)
        .map(|a| a.iter().take(16).filter_map(parse_hex).collect())
        .filter(|colors: &Vec<_>| colors.len() >= 2)
        .unwrap_or_else(|| default_palette().iter().filter_map(|hex| parse_hex(&json!(hex))).collect());
    let mut changed = false;
    let mut sample = false;
    ui.add_space(5.0);
    ui.label(RichText::new("PALETTE").monospace().color(t.accent).size(11.0));
    ui.horizontal(|ui| {
        ui.menu_button("Presets", |ui| {
            for &(group, list) in PALETTE_GROUPS {
                ui.menu_button(group, |ui| {
                    for &(name, hexes) in list {
                        if palette_button(ui, name, hexes).clicked() {
                            colors = hexes.iter().filter_map(|hex| parse_hex(&json!(hex))).collect();
                            changed = true;
                            ui.close();
                        }
                    }
                });
            }
        });
        sample = ui.button("Sample layer").on_hover_text("Extract colors across the full layer").clicked();
    });
    ui.horizontal_wrapped(|ui| {
        for (i, color) in colors.iter_mut().enumerate() {
            let response = ui.push_id(i, |ui| ui.color_edit_button_srgb(color)).inner;
            let tooltip = format!("Palette color {} · {} · right-click for preset colors", i + 1, to_hex(*color));
            let response = response.on_hover_text(tooltip);
            changed |= response.changed();
            response.context_menu(|ui| {
                if let Some(c) = swatch_grid(ui) {
                    *color = c;
                    changed = true;
                }
            });
        }
    });
    ui.horizontal(|ui| {
        if ui.add_enabled(colors.len() < 16, egui::Button::new("+ Color")).clicked() {
            colors.push([128, 128, 128]);
            changed = true;
        }
        if ui.add_enabled(colors.len() > 2, egui::Button::new("− Last")).clicked() {
            colors.pop();
            changed = true;
        }
    });
    if changed {
        params.insert("palette".into(), json!(colors.into_iter().map(to_hex).collect::<Vec<_>>()));
    }
    sample
}

/// A palette preset as a menu row: its name and a strip of its colors.
fn palette_button(ui: &mut Ui, name: &str, hexes: &[&str]) -> egui::Response {
    let response = ui.button(name);
    let strip = Rect::from_min_size(pos2(response.rect.right() + 6.0, response.rect.center().y - 6.0), vec2(12.0 * hexes.len().min(16) as f32, 12.0));
    let painter = ui.painter_at(strip.expand(1.0));
    for (i, hex) in hexes.iter().take(16).enumerate() {
        if let Some(c) = parse_hex(&json!(hex)) {
            let cell = Rect::from_min_size(pos2(strip.left() + 12.0 * i as f32, strip.top()), vec2(12.0, 12.0));
            painter.rect_filled(cell, 0.0, egui::Color32::from_rgb(c[0], c[1], c[2]));
        }
    }
    ui.allocate_space(vec2(strip.width() + 6.0, 0.0));
    response
}

/// Loads a look: its effects replace the stack (or, for the flare library, join it on top), and
/// a look that moves brings its Motion settings.
fn load_look(d: &mut GalleryDialog, name: &str, stack: &Value, adds: bool) {
    let effects = super::effects_from(stack);
    if effects.is_empty() {
        return;
    }
    if adds {
        d.effects.extend(effects);
        d.selected = d.effects.len().saturating_sub(1);
        d.status = format!("Added {name}");
    } else {
        d.effects = effects;
        d.selected = 0;
        d.status = format!("Loaded look: {name}");
    }
    if stack.get("motion").is_some() {
        d.motion = photocraft_engine::gallery_cmds::dither_motion::Motion::from_stack(stack);
        // A moving look opens most of the way through its loop, where it shows (a Reveal
        // starts from nothing on frame 0); Play runs it from there.
        let m = &d.motion;
        d.set_frame(m.loop_start + (m.loop_end.saturating_sub(m.loop_start)) * 3 / 4);
    }
}

/// Where the Looks menu's "Save current stack" fields keep their text between frames.
const SAVE_LOOK_NAME: &str = "dither-save-look-name";
const SAVE_LOOK_COLLECTION: &str = "dither-save-look-collection";
const DELETE_LOOK: &str = "dither-delete-look";

/// The look name and collection typed into the Looks menu.
pub(super) fn save_look_fields(ctx: &egui::Context) -> (String, String) {
    ctx.data(|m| {
        (
            m.get_temp::<String>(egui::Id::unique(SAVE_LOOK_NAME)).unwrap_or_default(),
            m.get_temp::<String>(egui::Id::unique(SAVE_LOOK_COLLECTION)).unwrap_or_default(),
        )
    })
}

/// The saved look whose delete button was pressed, as (collection, name).
pub(super) fn look_to_delete(ctx: &egui::Context) -> Option<(String, String)> {
    ctx.data_mut(|m| m.remove_temp::<(String, String)>(egui::Id::unique(DELETE_LOOK)))
}

/// The Looks menu: built-in stacks by group (the flare library adds to the stack, the others
/// replace it), the user's saved collections, and saving the current stack as a look.
fn looks_menu(ui: &mut Ui, d: &mut GalleryDialog) -> Option<&'static str> {
    let mut action = None;
    ui.menu_button("Looks", |ui| {
        let all = looks();
        let mut groups: Vec<&str> = Vec::new();
        for l in &all {
            if !groups.contains(&l.group) {
                groups.push(l.group);
            }
        }
        for group in groups {
            ui.menu_button(group, |ui| {
                for l in all.iter().filter(|l| l.group == group) {
                    let button = ui.button(l.name);
                    let button = if l.adds { button.on_hover_text("Adds this flare on top of the current stack") } else { button };
                    if button.clicked() {
                        load_look(d, l.name, &l.stack, l.adds);
                        ui.close();
                    }
                }
            });
        }
        let mine = photocraft_engine::gallery_cmds::dither_user_looks::list();
        let mut collections: Vec<&str> = Vec::new();
        for l in &mine {
            if !collections.contains(&l.collection.as_str()) {
                collections.push(&l.collection);
            }
        }
        if !collections.is_empty() {
            ui.separator();
        }
        for collection in collections {
            ui.menu_button(collection, |ui| {
                for l in mine.iter().filter(|l| l.collection == collection) {
                    ui.horizontal(|ui| {
                        if ui.button(&l.name).clicked() {
                            load_look(d, &l.name, &l.stack, false);
                            ui.close();
                        }
                        if ui.small_button("×").on_hover_text("Delete this look").clicked() {
                            let target = (l.collection.clone(), l.name.clone());
                            ui.ctx().data_mut(|m| m.insert_temp(egui::Id::unique(DELETE_LOOK), target));
                            action = Some("deleteLook");
                            ui.close();
                        }
                    });
                }
            });
        }
        ui.separator();
        ui.label("Save current stack as a look");
        let (mut name, mut collection) = save_look_fields(ui.ctx());
        if collection.is_empty() {
            collection = photocraft_engine::gallery_cmds::dither_user_looks::DEFAULT_COLLECTION.into();
        }
        ui.add(egui::TextEdit::singleline(&mut name).hint_text("Name").desired_width(180.0));
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut collection).hint_text("Collection").desired_width(130.0));
            ui.menu_button("▼", |ui| {
                for c in ["My Looks", "My Flares", "My Skies", "My Motion"] {
                    if ui.button(c).clicked() {
                        collection = c.into();
                        ui.close();
                    }
                }
            });
        });
        ui.ctx().data_mut(|m| {
            m.insert_temp(egui::Id::unique(SAVE_LOOK_NAME), name.clone());
            m.insert_temp(egui::Id::unique(SAVE_LOOK_COLLECTION), collection.clone());
        });
        if ui.add_enabled(!name.trim().is_empty(), egui::Button::new("Save Look")).clicked() {
            action = Some("saveLook");
            ui.close();
        }
    })
    .response
    .on_hover_text("Built-in stacks, the flare library and your saved looks");
    action
}

pub(super) fn workflow(ui: &mut Ui, d: &mut GalleryDialog) -> Option<&'static str> {
    let mut action = None;
    ui.horizontal(|ui| {
        if let Some(a) = looks_menu(ui, d) {
            action = Some(a);
        }
        ui.menu_button("Studio", |ui| {
            for (label, command) in [
                ("Load preset or palette…", "load"),
                ("Save stack preset…", "saveStack"),
                ("Save palette…", "savePalette"),
                ("Remove background (mask the subject)", "removeBackground"),
                ("Copy rendered image", "copy"),
                ("Batch current stack…", "batch"),
            ] {
                if ui.button(label).clicked() {
                    action = Some(command);
                    ui.close();
                }
            }
        });
        let mut live = d.frozen_preview.is_none();
        if ui.checkbox(&mut live, "Live").changed() {
            d.frozen_preview = (!live).then(|| d.params());
        }
        if !live && ui.button("Refresh").clicked() {
            d.frozen_preview = Some(d.params());
        }
    });
    ui.collapsing("Shuffle settings", |ui| {
        let e = d.cur();
        let mut seed = e.params.get("shuffleSeed").and_then(Value::as_u64).unwrap_or(1);
        if ui.add(egui::DragValue::new(&mut seed).prefix("Seed ")).changed() {
            e.params.insert("shuffleSeed".into(), json!(seed));
        }
        if ui.button("Shuffle unlocked values").clicked() {
            action = Some("shuffle");
        }
        let mut locks: Vec<String> =
            e.params.get("shuffleLocks").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).map(str::to_owned).collect();
        let mut keys: Vec<(String, String)> = e
            .filter
            .params()
            .into_iter()
            .filter(|p| matches!(p.kind, photocraft_algo::GalleryParamKind::Range { .. }))
            .map(|p| (p.key.into(), crate::filter_dialog::label(p.key)))
            .collect();
        if matches!(e.filter, F::PaletteDither | F::CharacterScreen) {
            let count = e.params.get("palette").and_then(Value::as_array).map_or(2, Vec::len).min(16);
            keys.extend((0..count).map(|i| (format!("swatch:{i}"), format!("Swatch {}", i + 1))));
        }
        ui.label("Lock values to keep");
        for (key, name) in keys {
            let mut locked = locks.contains(&key);
            if ui.checkbox(&mut locked, name).changed() {
                if locked {
                    locks.push(key);
                } else {
                    locks.retain(|lock| lock != &key);
                }
                e.params.insert("shuffleLocks".into(), json!(locks));
            }
        }
    });
    ui.collapsing("Print and vector", |ui| {
        ui.label("SVG threshold");
        ui.add(egui::Slider::new(&mut d.svg_threshold, 0.0..=100.0));
        if ui.button("Export black paths…").clicked() {
            action = Some("exportSvg");
        }
        ui.label("Lines per inch");
        ui.add(egui::Slider::new(&mut d.plate_settings.lpi, 1.0..=300.0));
        for (index, (name, export)) in PLATES.into_iter().zip(["cyan", "magenta", "yellow", "black"]).enumerate() {
            ui.push_id(index, |ui| {
                ui.horizontal(|ui| {
                    ui.checkbox(&mut d.plate_settings.visible[index], name);
                    ui.add(egui::DragValue::new(&mut d.plate_settings.angles[index]).range(0.0..=360.0).suffix("°"));
                    if ui.small_button("PNG").on_hover_text("Export this plate as black on white").clicked() {
                        action = Some(export);
                    }
                })
            });
        }
        ui.horizontal(|ui| {
            if ui.button("Proof CMYK").clicked() {
                action = Some("proof");
            }
            if d.proof.is_some() && ui.button("Back to stack").clicked() {
                d.proof = None;
            }
        });
    });
    if !d.status.is_empty() {
        ui.label(&d.status);
    }
    action
}

fn document_preset(d: &GalleryDialog, action: &str, name: &str) -> Value {
    if action == "savePalette" {
        let palette = d
            .effects
            .get(d.selected)
            .filter(|e| matches!(e.filter, F::PaletteDither | F::CharacterScreen))
            .and_then(|e| e.params.get("palette"))
            .cloned()
            .unwrap_or_else(|| json!(default_palette()));
        json!({"version":1,"kind":"palette","name":name,"palette":palette})
    } else {
        json!({"version":1,"kind":"stack","name":name,"stack":d.params()})
    }
}

fn render_output(d: &GalleryDialog) -> Result<photocraft_raster::Surface, String> {
    let canvas = d.canvas;
    if canvas.size().area() > 40_000_000 {
        return Err("Dither export supports images up to 40 megapixels".into());
    }
    let mut params = d.params();
    if d.before {
        params["effects"] = json!([]);
    }
    super::preview_pixels(&d.src, canvas, &params, canvas, 1, d.selection.as_ref(), &super::Interrupt::NONE)
        .ok_or_else(|| "Could not render the current stack".into())
}

pub(super) fn perform(app: &mut PhotocraftApp, ctx: &egui::Context, action: &str) -> Result<Value, String> {
    let d = app.distort.gallery.as_ref().ok_or("Dither Studio is closed")?;
    match action {
        "importShape" => {
            let (doc, selected, index) = (d.document, d.selected, d.shape_import);
            app.pick_file_bytes_filtered(&["svg"], move |app, _, bytes| {
                let mask = photocraft_engine::gallery_cmds::svg_mask(&bytes).map_err(|error| error.to_string())?;
                let d = app.distort.gallery.as_mut().filter(|d| d.document == doc).ok_or("Dither Studio is closed")?;
                let effect = d.effects.get_mut(selected).filter(|effect| effect.filter == F::ShapeScreen).ok_or("The shape stage was removed")?;
                let band = effect
                    .params
                    .get_mut("bands")
                    .and_then(Value::as_array_mut)
                    .and_then(|bands| bands.get_mut(index))
                    .ok_or("The luminance band was removed")?;
                band["shape"] = json!("Imported");
                band["mask"] = json!(mask);
                d.status = "Imported SVG shape into the band".into();
                Ok(Value::Null)
            })
        }
        "exportCharacters" => {
            let text = photocraft_engine::gallery_cmds::character_grid(&d.src, d.canvas, &d.params(), d.selected).map_err(|e| e.to_string())?;
            app.pick_export("dither-characters.txt", move |app, path| {
                app.services.write.as_mut().ok_or("File writing is unavailable")?(&path, text.as_bytes())?;
                if let Some(d) = app.distort.gallery.as_mut() {
                    d.status = "Exported UTF-8 character grid".into();
                }
                Ok(Value::Null)
            })
        }
        "exportSvg" => {
            let source = render_output(d)?;
            let svg = svg_paths(&source, d.canvas, d.svg_threshold / 100.0).map_err(|e| e.to_string())?;
            app.pick_export("dither.svg", move |app, path| {
                app.services.write.as_mut().ok_or("File writing is unavailable")?(&path, svg.as_bytes())?;
                if let Some(d) = app.distort.gallery.as_mut() {
                    d.status = "Exported SVG paths".into();
                }
                Ok(Value::Null)
            })
        }
        "proof" | "cyan" | "magenta" | "yellow" | "black" => {
            let plate = ["cyan", "magenta", "yellow", "black"].iter().position(|name| *name == action);
            let doc = &app.session.active().filter(|state| state.doc.id == d.document).ok_or("The document has closed")?.doc;
            let source = render_output(d)?;
            let proof = cmyk_proof(&source, doc, d.plate_settings, plate, || false).map_err(|e| e.to_string())?;
            let bounds = d.canvas;
            if let Some(index) = plate {
                let name = format!("dither-{}.png", PLATES[index].to_ascii_lowercase());
                let img = image(&proof, bounds.width() as usize, bounds.height() as usize);
                let bytes: Vec<_> = img.pixels.iter().flat_map(|p| p.to_srgba_unmultiplied()).collect();
                let png = app.services.encode_png.as_ref().ok_or("PNG encoding is unavailable")?(bounds.width(), bounds.height(), &bytes)?;
                app.pick_export(&name, move |app, path| {
                    app.services.write.as_mut().ok_or("File writing is unavailable")?(&path, &png)?;
                    if let Some(d) = app.distort.gallery.as_mut() {
                        d.status = "Exported CMYK plate".into();
                    }
                    Ok(Value::Null)
                })
            } else {
                let factor = bounds.width().max(bounds.height()).div_ceil(2048).max(1);
                let sampled = super::reduce(&proof, bounds, factor);
                let img = image(&sampled, bounds.width().div_ceil(factor) as usize, bounds.height().div_ceil(factor) as usize);
                if let Some(d) = app.distort.gallery.as_mut() {
                    d.proof = Some(ctx.load_texture("dither-cmyk-proof", img, egui::TextureOptions::LINEAR));
                    d.status = "CMYK proof of the current stack".into();
                }
                Ok(Value::Null)
            }
        }
        "shuffle" => {
            let e = d.effects.get(d.selected).ok_or("Select an effect")?;
            let result = app.run(
                "dither.shuffle",
                json!({"filter":e.filter.key(),"params":e.params,"seed":e.params.get("shuffleSeed"),"locks":e.params.get("shuffleLocks")}),
            )?;
            if let Some(d) = app.distort.gallery.as_mut()
                && let Value::Object(params) = result
            {
                d.cur().params = params;
            }
            Ok(Value::Null)
        }
        "samplePalette" => {
            let count = d.effects.get(d.selected).and_then(|e| e.params.get("colorDepth")).and_then(Value::as_f64).unwrap_or(6.0).round().clamp(2.0, 16.0);
            let colors = photocraft_engine::gallery_cmds::sample_palette(&d.src, d.canvas, count as usize).map_err(|e| e.to_string())?;
            if colors.as_array().is_none_or(|v| v.len() < 2) {
                return Err("The layer contains fewer than two colors".into());
            }
            if let Some(d) = app.distort.gallery.as_mut() {
                d.cur().params.insert("palette".into(), colors);
            }
            Ok(Value::Null)
        }
        "load" => {
            let doc = d.document;
            app.pick_file_bytes_filtered(&["json"], move |app, _, bytes| {
                if bytes.len() > 1_048_576 {
                    return Err("Dithershop preset exceeds 1 MiB".into());
                }
                let input: Value = serde_json::from_slice(&bytes).map_err(|error| error.to_string())?;
                let preset = app.run("dither.preset.validate", json!({"preset":input}))?;
                let d = app.distort.gallery.as_mut().filter(|d| d.document == doc).ok_or("Dither Studio is closed")?;
                if preset["kind"] == "palette" {
                    if !matches!(d.cur().filter, F::PaletteDither | F::CharacterScreen) {
                        return Err("Select a palette dither or character stage first".into());
                    }
                    d.cur().params.insert("palette".into(), preset["palette"].clone());
                } else {
                    d.effects = super::effects_from(&preset["stack"]);
                    d.selected = 0;
                    if let Some(color) = super::colour_param(&preset["stack"], "foreground") {
                        d.foreground = color;
                    }
                    if let Some(color) = super::colour_param(&preset["stack"], "background") {
                        d.background = color;
                    }
                }
                d.status = format!("Loaded {}", preset["name"].as_str().unwrap_or("preset"));
                Ok(Value::Null)
            })
        }
        "removeBackground" => {
            // Select Subject's model finds the subject and a layer mask hides the rest, so the
            // applied dither shows on the subject only. It runs as a job; Apply after it lands.
            let layer = d.layer;
            let r = crate::jobs_ui::run(app, "layer.removeBackground", json!({"layer": layer.0}))?;
            if let Some(d) = app.distort.gallery.as_mut() {
                d.status = if r.get("pending").is_some() {
                    "Masking the subject… the dither will show on the subject only".into()
                } else {
                    "Background masked: the dither shows on the subject only".into()
                };
            }
            Ok(r)
        }
        "saveLook" => {
            let (name, collection) = save_look_fields(ctx);
            let stack = d.params();
            let r = app.run("dither.looks.save", json!({"name": name.trim(), "collection": collection.trim(), "stack": stack}))?;
            if let Some(d) = app.distort.gallery.as_mut() {
                d.status = format!("Saved look {} in {}", r["name"].as_str().unwrap_or(""), r["collection"].as_str().unwrap_or(""));
            }
            ctx.data_mut(|m| m.remove_temp::<String>(egui::Id::unique(SAVE_LOOK_NAME)));
            Ok(r)
        }
        "deleteLook" => {
            let (collection, name) = look_to_delete(ctx).ok_or("No look was chosen")?;
            let r = app.run("dither.looks.delete", json!({"name": name, "collection": collection}))?;
            if let Some(d) = app.distort.gallery.as_mut() {
                d.status = format!("Deleted look {name}");
            }
            Ok(r)
        }
        "saveStack" | "savePalette" => {
            let mut preset = document_preset(d, action, "Dithershop");
            app.pick_save("dithershop.json", move |app, path| {
                let name = std::path::Path::new(&path).file_stem().and_then(|stem| stem.to_str()).unwrap_or("Dithershop");
                preset["name"] = json!(name);
                let checked = app.run("dither.preset.validate", json!({"preset":preset}))?;
                let bytes = serde_json::to_vec_pretty(&checked).map_err(|error| error.to_string())?;
                app.services.write.as_mut().ok_or("File writing is unavailable")?(&path, &bytes)?;
                if let Some(d) = app.distort.gallery.as_mut() {
                    d.status = format!("Saved {name}");
                }
                Ok(Value::Null)
            })
        }
        "copy" => {
            let canvas = d.canvas;
            if u64::from(canvas.width()) * u64::from(canvas.height()) > 24_000_000 {
                return Err("Clipboard copy supports images up to 24 megapixels".into());
            }
            if app.services.clipboard_set_image.is_none() {
                return Err("Image clipboard is unavailable".into());
            }
            let mut params = d.params();
            if d.before {
                params["effects"] = json!([]);
            }
            let rendered = super::preview_pixels(&d.src, canvas, &params, canvas, 1, d.selection.as_ref(), &super::Interrupt::NONE)
                .ok_or("Could not render the clipboard image")?;
            let img = image(&rendered, canvas.width() as usize, canvas.height() as usize);
            let bytes: Vec<_> = img.pixels.iter().flat_map(|p| p.to_srgba_unmultiplied()).collect();
            app.services.clipboard_set_image.as_mut().ok_or("Image clipboard is unavailable")?(canvas.width(), canvas.height(), &bytes)?;
            if let Some(d) = app.distort.gallery.as_mut() {
                d.status = "Copied the rendered image".into();
            }
            Ok(Value::Null)
        }
        "batch" => {
            if app.session.jobs().iter().any(|job| job.command == "file.dither.batch") {
                return Err("A Dither Batch is already running".into());
            }
            let preset = document_preset(d, "saveStack", "Current stack");
            app.ask_file(crate::file_dialog::FileDialogRequest::Open { multiple: true, initial_dir: None, extensions: None }, move |app, answer| {
                let crate::file_dialog::FileDialogAnswer::Paths(files) = answer else {
                    return Err("Dither Batch needs local files".into());
                };
                app.ask_folder(move |app, output| crate::jobs_ui::run(app, "file.dither.batch", json!({"preset":preset,"files":files,"output":output})))
            })
        }
        "exportGif" | "exportMp4" => {
            let (stack, layer) = (d.params(), d.layer);
            let (name, format) = if action == "exportGif" { ("dither.gif", "gif") } else { ("dither.mp4", "mp4") };
            app.pick_export(name, move |app, path| render_animation(app, stack, layer, format, path))
        }
        "exportPng" => {
            let (stack, layer) = (d.params(), d.layer);
            app.ask_folder(move |app, dir| render_animation(app, stack, layer, "png", dir))
        }
        "bake" => {
            let (stack, layer, doc) = (d.params(), d.layer, d.document);
            let r = app.with_document(doc, |app| crate::jobs_ui::run(app, "layer.dither.bakeAnimation", json!({"stack": stack, "layer": layer.0})))?;
            app.distort.gallery = None;
            app.ui.timeline.open = true;
            app.sync_views();
            Ok(r)
        }
        "locateFfmpeg" => {
            let request = crate::file_dialog::FileDialogRequest::Open { multiple: false, initial_dir: None, extensions: None };
            app.ask_file(request, |app, answer| {
                let crate::file_dialog::FileDialogAnswer::Paths(files) = answer else {
                    return Err("Choose ffmpeg.exe on this computer".into());
                };
                let path = files.into_iter().next().ok_or("Choose ffmpeg.exe")?;
                let r = app.run("video.ffmpeg.setPath", json!({"path": path}))?;
                crate::prefs_ui::save_preferences(app)?;
                if let Some(d) = app.distort.gallery.as_mut() {
                    d.ffmpeg = Some(super::ffmpeg_label(&r));
                    d.status = "FFmpeg location saved".into();
                }
                Ok(r)
            })
        }
        "openVideo" => {
            let request = crate::file_dialog::FileDialogRequest::Open { multiple: false, initial_dir: None, extensions: None };
            app.ask_file(request, |app, answer| {
                let crate::file_dialog::FileDialogAnswer::Paths(files) = answer else {
                    return Err("Choose a video file on this computer".into());
                };
                let path = files.into_iter().next().ok_or("Choose a video file")?;
                let r = app.run("file.video.open", json!({"path": path}))?;
                app.distort.gallery = None;
                app.ui.timeline.open = true;
                app.sync_views();
                Ok(r)
            })
        }
        _ => Err("Unknown Dither Studio action".into()),
    }
}

/// Advances the playhead while playing. Quick playback keeps time and shows whichever frame has
/// rendered; rendered playback waits for each frame, keeps it, then plays the kept frames at speed.
pub(super) fn tick_playback(d: &mut GalleryDialog, ctx: &egui::Context) {
    let Some(rendered) = d.play else { return };
    let now = ctx.input(|i| i.time);
    let interval = 1.0 / f64::from(d.motion.fps.max(1.0));
    let shown_current = d.shown.is_some() && d.latest.is_some_and(|(key, _)| d.shown.is_some_and(|(k, _)| k == key));
    if now - d.play_clock >= interval && (!rendered || shown_current) {
        let m = &d.motion;
        let last = if m.looping { m.loop_end } else { m.duration.saturating_sub(1) };
        let next = if d.frame >= last { if m.looping { m.loop_start } else { 0 } } else { d.frame + 1 };
        d.set_frame(next);
        d.play_clock = now;
    }
    ctx.request_repaint_after(std::time::Duration::from_secs_f64((interval / 2.0).max(0.005)));
}

/// The Motion section: transport, clock, temporal pattern, keys on the selected effect, exports
/// and FFmpeg. Returns an action for [`perform`].
pub(super) fn motion(ui: &mut Ui, d: &mut GalleryDialog, t: &Tokens) -> Option<&'static str> {
    use photocraft_engine::gallery_cmds::dither_motion::{EASES, PATTERNS, remove_key, set_key};

    let mut action = None;
    ui.add_space(6.0);
    let open = d.video.is_some() || d.play.is_some() || photocraft_engine::gallery_cmds::dither_motion::is_animated(&d.params());
    egui::CollapsingHeader::new(RichText::new("MOTION").monospace().color(t.accent).size(11.0)).id_salt("dither-motion").default_open(open).show(ui, |ui| {
        let last = d.motion.duration.saturating_sub(1);
        // The library column is narrow: every control fits its width, and rows wrap.
        let width = ui.available_width();
        ui.spacing_mut().slider_width = (width - 58.0).max(48.0);
        ui.horizontal_wrapped(|ui| {
            if ui.small_button("|<").on_hover_text("First frame").clicked() {
                d.set_frame(0);
            }
            if ui.small_button("<").on_hover_text("Previous frame").clicked() {
                d.set_frame(d.frame.saturating_sub(1));
            }
            let playing = d.play.is_some();
            if ui.button(if playing { "Stop" } else { "Play" }).clicked() {
                d.play = if playing { None } else { Some(false) };
                d.play_clock = ui.input(|i| i.time);
            }
            if ui.button("Render").on_hover_text("Play rendered: render every frame once, then play them at full speed").clicked() {
                d.play = Some(true);
                d.play_clock = ui.input(|i| i.time);
            }
            if ui.small_button(">").on_hover_text("Next frame").clicked() {
                d.set_frame((d.frame + 1).min(last));
            }
        });
        let mut frame = d.frame;
        if ui.add(egui::Slider::new(&mut frame, 0..=last)).on_hover_text("Playhead").changed() {
            d.set_frame(frame);
        }
        let seconds = d.frame as f32 / d.motion.fps.max(1.0);
        let cached = if d.frames.is_empty() { String::new() } else { format!(" · {} rendered", d.frames.len()) };
        ui.label(RichText::new(format!("Frame {} of {} · {seconds:.2} s{cached}", d.frame + 1, d.motion.duration)).color(t.text_dim).size(11.0));

        let m = &mut d.motion;
        let field = (width - 76.0).max(48.0);
        ui.spacing_mut().slider_width = (field - 52.0).max(36.0);
        egui::Grid::new("dither-motion-clock").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
            ui.label("Frames");
            let mut duration = m.duration;
            if ui.add(egui::DragValue::new(&mut duration).range(1..=10_000)).changed() {
                let follow = m.loop_end + 1 == m.duration;
                m.duration = duration;
                m.loop_end = if follow { duration - 1 } else { m.loop_end.min(duration - 1) };
                m.loop_start = m.loop_start.min(m.loop_end);
            }
            ui.end_row();
            ui.label("FPS");
            ui.add(egui::DragValue::new(&mut m.fps).range(1.0..=120.0).speed(0.1));
            ui.end_row();
            ui.checkbox(&mut m.looping, "Loop range");
            ui.horizontal(|ui| {
                let end = m.duration.saturating_sub(1);
                ui.add(egui::DragValue::new(&mut m.loop_start).range(0..=end));
                ui.label("to");
                ui.add(egui::DragValue::new(&mut m.loop_end).range(0..=end));
                m.loop_end = m.loop_end.max(m.loop_start);
            });
            ui.end_row();
            ui.label("Pattern");
            let name = PATTERNS.iter().find(|(id, _)| *id == m.pattern).map_or("None", |(_, n)| *n);
            craft_ui::ComboBox::from_id_salt("dither-pattern").selected_text(name).width(field).show_ui(ui, |ui| {
                for &(id, label) in PATTERNS {
                    ui.selectable_value(&mut m.pattern, id, label);
                }
            });
            ui.end_row();
            if m.pattern != "none" {
                ui.label("Speed");
                ui.add(egui::Slider::new(&mut m.speed, 1..=4)).on_hover_text("Whole cycles per loop");
                ui.end_row();
                ui.label("Amount");
                ui.add(egui::Slider::new(&mut m.amount, 0.0..=100.0));
                ui.end_row();
            }
        });
        let frame = d.frame;
        d.set_frame(frame);

        let local = d.local_frame();
        let Some(effect) = d.effects.get_mut(d.selected) else { return };
        let name = effect_name(effect).to_string();
        ui.collapsing(format!("Keys on {name} · frame {}", local + 1), |ui| {
            let ranges: Vec<(&'static str, String)> = effect
                .filter
                .params()
                .into_iter()
                .filter(|p| matches!(p.kind, photocraft_algo::GalleryParamKind::Range { .. }))
                .map(|p| (p.key, crate::filter_dialog::label(p.key)))
                .collect();
            for (key, label) in ranges {
                let keys: Option<Vec<Value>> = effect.params.get("keyframes").and_then(|k| k.get(key)).and_then(Value::as_array).cloned();
                let here = keys.as_ref().and_then(|list| list.iter().find(|k| k.get("frame").and_then(Value::as_u64) == Some(local as u64))).cloned();
                let count = keys.as_ref().map_or(0, Vec::len);
                let ease = here.as_ref().and_then(|k| k.get("ease")).and_then(Value::as_str).unwrap_or("linear").to_string();
                let mut keyed = here.is_some();
                ui.horizontal(|ui| {
                    let text = if count > 0 { format!("{label} · {count}") } else { label.clone() };
                    if ui.checkbox(&mut keyed, text).on_hover_text("Key this setting at the playhead").changed() {
                        if keyed {
                            let sampled =
                                keys.as_ref().and_then(|list| photocraft_engine::gallery_cmds::dither_motion::sample_keys(&Value::Array(list.clone()), local));
                            let value = sampled.or_else(|| effect.params.get(key).cloned()).unwrap_or_else(|| json!(0));
                            set_key(&mut effect.params, key, local, value, None);
                        } else {
                            remove_key(&mut effect.params, key, local);
                        }
                    }
                    if keyed {
                        let mut chosen = ease.clone();
                        let shown = EASES.iter().find(|(id, _)| *id == chosen).map_or("Linear", |(_, n)| *n);
                        craft_ui::ComboBox::from_id_salt(("dither-ease", key)).selected_text(shown).width(88.0).show_ui(ui, |ui| {
                            for &(id, label) in EASES {
                                ui.selectable_value(&mut chosen, id.to_string(), label);
                            }
                        });
                        if chosen != ease
                            && let Some(value) = here.as_ref().and_then(|k| k.get("value")).cloned()
                        {
                            set_key(&mut effect.params, key, local, value, Some(&chosen));
                        }
                    }
                });
            }
            if effect.params.contains_key("keyframes") && ui.button("Clear all keys on this effect").clicked() {
                effect.params.remove("keyframes");
            }
        });

        ui.label(RichText::new("Export animation").color(t.text_dim).size(11.0));
        ui.horizontal_wrapped(|ui| {
            for (label, id) in [("GIF…", "exportGif"), ("PNGs…", "exportPng"), ("MP4…", "exportMp4"), ("Bake to timeline", "bake")] {
                if ui.button(label).clicked() {
                    action = Some(id);
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            if let Some(status) = &d.ffmpeg {
                ui.add(egui::Label::new(RichText::new(status).color(t.text_faint).size(10.5)).truncate())
                    .on_hover_text("MP4 import and export use your installed FFmpeg");
            }
            if ui.small_button("Locate FFmpeg…").clicked() {
                action = Some("locateFfmpeg");
            }
            if ui.small_button("Open video…").on_hover_text("Open a video file as a new document").clicked() {
                action = Some("openVideo");
            }
        });
    });
    action
}

/// Starts an animation render of the current stack to `output`.
fn render_animation(app: &mut PhotocraftApp, stack: Value, layer: LayerId, format: &str, output: String) -> Result<Value, String> {
    let r = crate::jobs_ui::run(app, "file.dither.renderAnimation", json!({"stack": stack, "layer": layer.0, "format": format, "output": output}));
    if let Some(d) = app.distort.gallery.as_mut() {
        d.status = match &r {
            Ok(v) if v.get("job").is_some() => format!("Rendering {} animation…", format.to_ascii_uppercase()),
            Ok(v) => format!("Exported {} frames", v["frames"]),
            Err(e) => e.clone(),
        };
    }
    r
}

/// Palette Dither's "Bend lines" pad: drag left to right to draw the curve the screen's lines
/// follow (Bend Amount sets how far, Bend Repeat how often across the image).
pub(super) fn bend_editor(ui: &mut Ui, params: &mut Map<String, Value>, t: &Tokens) {
    let mut points: Vec<[f32; 2]> = params.get("bend").and_then(Value::as_array).map(|a| photocraft_engine::gallery_cmds::bend_points(a)).unwrap_or_default();
    let mut changed = false;
    ui.add_space(4.0);
    ui.label(RichText::new("BEND LINES").monospace().color(t.accent).size(11.0));
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 84.0), egui::Sense::drag());
    let p = ui.painter();
    p.rect_filled(rect, 3.0, t.field);
    p.line_segment([rect.left_center(), rect.right_center()], egui::Stroke::new(1.0, t.separator));
    let to_screen = |q: [f32; 2]| pos2(rect.left() + q[0] * rect.width(), rect.center().y - q[1] * rect.height() * 0.45);
    if points.len() >= 2 {
        let line: Vec<egui::Pos2> = points.iter().map(|q| to_screen(*q)).collect();
        p.add(egui::Shape::line(line, egui::Stroke::new(2.0, t.accent)));
    } else {
        p.text(rect.center(), Align2::CENTER_CENTER, "Drag left to right to draw the bend", FontId::proportional(11.0), t.text_faint);
    }
    if resp.drag_started() {
        points.clear();
        changed = true;
    }
    if resp.dragged()
        && let Some(at) = resp.interact_pointer_pos()
    {
        let x = ((at.x - rect.left()) / rect.width()).clamp(0.0, 1.0);
        let y = ((rect.center().y - at.y) / (rect.height() * 0.45)).clamp(-1.0, 1.0);
        // One point per narrow slice of x: drawing back over a part redraws it.
        points.retain(|q| (q[0] - x).abs() > 0.012);
        points.push([x, y]);
        points.sort_by(|a, b| a[0].total_cmp(&b[0]));
        changed = true;
    }
    ui.horizontal(|ui| {
        let shape = |f: &dyn Fn(f32) -> f32| (0..=32).map(|i| i as f32 / 32.0).map(|x| [x, f(x)]).collect::<Vec<_>>();
        if ui.small_button("Sine").clicked() {
            points = shape(&|x| (x * std::f32::consts::TAU).sin());
            changed = true;
        }
        if ui.small_button("Zigzag").clicked() {
            points = vec![[0.0, 0.0], [0.25, 1.0], [0.75, -1.0], [1.0, 0.0]];
            changed = true;
        }
        if ui.small_button("Ramp").clicked() {
            points = vec![[0.0, -1.0], [1.0, 1.0]];
            changed = true;
        }
        if ui.add_enabled(!points.is_empty(), egui::Button::new("Clear").small()).clicked() {
            points.clear();
            changed = true;
        }
    });
    if changed {
        if points.len() >= 2 && params.get("bendAmount").and_then(Value::as_f64).unwrap_or(0.0) == 0.0 {
            // A curve with no amount would do nothing: start at a visible bend.
            params.insert("bendAmount".into(), json!(24));
        }
        let rounded: Vec<Value> = points.iter().map(|q| json!([(q[0] * 1000.0).round() / 1000.0, (q[1] * 1000.0).round() / 1000.0])).collect();
        params.insert("bend".into(), Value::Array(rounded));
    }
}

pub(super) fn ink_color(ui: &mut Ui, params: &mut Map<String, Value>, key: &str, fallback: [f32; 4]) {
    let mut color = params.get(key).and_then(parse_hex).unwrap_or_else(|| std::array::from_fn(|i| (fallback[i].clamp(0.0, 1.0) * 255.0).round() as u8));
    ui.horizontal(|ui| {
        ui.label(crate::filter_dialog::label(key));
        let picked = ui.color_edit_button_srgb(&mut color).changed();
        if picked | swatch_menu(ui, &mut color) {
            params.insert(key.into(), json!(to_hex(color)));
        }
    });
}

pub(super) fn shape_controls(ui: &mut Ui, params: &mut Map<String, Value>) -> Option<usize> {
    use photocraft_algo::{SHAPE_KINDS, ShapeBand, default_bands};

    let mut bands: Vec<ShapeBand> = params.get("bands").cloned().and_then(|v| serde_json::from_value(v).ok()).unwrap_or_else(default_bands);
    if bands.is_empty() {
        bands = default_bands();
    }
    bands.truncate(8);
    let mut import = None;
    let mut remove = None;
    let can_remove = bands.len() > 1;
    for (i, band) in bands.iter_mut().enumerate() {
        ui.push_id(i, |ui| {
            ui.collapsing(format!("Band {} · {}", i + 1, band.shape), |ui| {
                craft_ui::ComboBox::from_id_salt("shape").selected_text(&band.shape).show_ui(ui, |ui| {
                    for &shape in SHAPE_KINDS {
                        if shape != "Imported" || band.mask.is_some() {
                            ui.selectable_value(&mut band.shape, shape.to_string(), shape);
                        }
                    }
                });
                ui.horizontal(|ui| {
                    if ui.button("Import SVG…").clicked() {
                        import = Some(i);
                    }
                    ui.color_edit_button_srgb(&mut band.color);
                });
                ui.add(egui::Slider::new(&mut band.size, 5.0..=200.0).text("Size %"));
                ui.add(egui::Slider::new(&mut band.rotation, -360.0..=360.0).text("Rotation °"));
                ui.add(egui::Slider::new(&mut band.weight, 0.05..=20.0).logarithmic(true).text("Band weight"));
                ui.add(egui::Slider::new(&mut band.jitter, 0.0..=100.0).text("Position jitter"));
                if ui.add_enabled(can_remove, egui::Button::new("Remove band")).clicked() {
                    remove = Some(i);
                }
            });
        });
    }
    if let Some(index) = remove {
        bands.remove(index);
    }
    if ui.add_enabled(bands.len() < 8, egui::Button::new("Add luminance band")).clicked() {
        bands.push(ShapeBand::default());
    }
    params.insert("bands".into(), json!(bands));
    import
}

pub(super) fn character_controls(ui: &mut Ui, params: &mut Map<String, Value>) -> bool {
    let sets = photocraft_algo::CHARACTER_SETS;
    let mut value = params.get("characters").and_then(Value::as_str).unwrap_or(sets[0].1).to_string();
    let name = sets.iter().find(|(_, chars)| *chars == value).map_or("Custom", |(name, _)| *name);
    craft_ui::ComboBox::from_id_salt("character-set").selected_text(name).show_ui(ui, |ui| {
        for &(name, ramp) in sets {
            ui.selectable_value(&mut value, ramp.to_string(), format!("{name} · {ramp}"));
        }
    });
    ui.label(egui::RichText::new(&value).monospace());
    let mut extra = params.get("extraCharacters").and_then(Value::as_str).unwrap_or_default().to_string();
    ui.add(egui::TextEdit::singleline(&mut extra).char_limit(10).hint_text("Add up to ten characters"));
    params.insert("characters".into(), json!(value));
    params.insert("extraCharacters".into(), json!(extra));
    ui.button("Export character grid…").clicked()
}
