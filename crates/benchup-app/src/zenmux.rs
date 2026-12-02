use super::*;
#[path = "zenmux_markdown.rs"]
mod markdown;
#[path = "zenmux_stream.rs"]
mod stream;
use base64::{Engine, engine::general_purpose::STANDARD};
use benchup_core::{CylinderParams, FrustumParams, NurbsPatch, PrismParams, SphereParams};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::sync::mpsc::{self, Receiver};

pub(super) const KEY_STORAGE: &str = "benchup.zenmux.credential.v1";
const ENDPOINT: &str = "https://zenmux.ai/api/v1/chat/completions";
const MAX_FILES: usize = 5;
const MAX_BYTES: usize = 8 * 1024 * 1024;
const MODELS: [&str; 3] = [
    "google/gemini-4-neon",
    "openai/gpt-6.2-sol",
    "anthropic/claude-fable-5.2",
];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Preferences {
    pub open: bool,
    models: Vec<String>,
    selected: String,
}
impl Default for Preferences {
    fn default() -> Self {
        Self {
            open: false,
            models: MODELS.map(str::to_owned).into(),
            selected: MODELS[0].into(),
        }
    }
}
#[derive(Default)]
pub(super) struct Session {
    pub key: String,
    pub key_changed: bool,
    new_model: String,
    prompt: String,
    files: Vec<Attachment>,
    picker: Option<Receiver<Result<Vec<Attachment>, String>>>,
    request: Option<Pending>,
    notice: String,
    reply: String,
    formulas: markdown::Formulas,
}
struct Pending {
    started: f64,
    last_progress: f64,
    headers_received: bool,
    stream_active: bool,
    result: Receiver<Result<stream::Event, String>>,
    revision: u64,
    scope: Option<u64>,
    available: BTreeSet<u64>,
}
struct Attachment {
    name: String,
    part: Value,
    preview: Option<egui::ColorImage>,
    texture: Option<egui::TextureHandle>,
}
impl Session {
    pub(super) fn clear_project(&mut self) {
        self.request = None;
        self.picker = None;
        self.files.clear();
        self.prompt.clear();
        self.notice.clear();
        self.reply.clear();
        self.formulas.clear();
    }
}
fn attachment(name: String, bytes: Vec<u8>) -> Result<Attachment, String> {
    if bytes.is_empty() || bytes.len() > MAX_BYTES {
        return Err(tr!("ai.file_size").into());
    }
    let (part, preview) = if let Ok(format) = image::guess_format(&bytes) {
        let reader = image::ImageReader::with_format(std::io::Cursor::new(&bytes), format);
        let (w, h) = reader.into_dimensions().map_err(|_| tr!("ai.file_type"))?;
        if u64::from(w) * u64::from(h) > 16_000_000 {
            return Err(tr!("ai.file_size").into());
        }
        let img =
            image::load_from_memory_with_format(&bytes, format).map_err(|_| tr!("ai.file_type"))?;
        let thumb = img.thumbnail(96, 96).to_rgba8();
        let preview = egui::ColorImage::from_rgba_unmultiplied(
            [thumb.width() as usize, thumb.height() as usize],
            thumb.as_raw(),
        );
        let url = format!(
            "data:{};base64,{}",
            format.to_mime_type(),
            STANDARD.encode(bytes)
        );
        (
            json!({"type":"image_url","image_url":{"url":url}}),
            Some(preview),
        )
    } else if bytes.starts_with(b"%PDF-") {
        (
            json!({"type":"file","file":{"filename":name,"file_data":format!("data:application/pdf;base64,{}",STANDARD.encode(bytes))}}),
            None,
        )
    } else {
        if bytes.len() > 128 * 1024 {
            return Err(tr!("ai.text_size").into());
        }
        let content = String::from_utf8(bytes).map_err(|_| tr!("ai.file_type"))?;
        if content.contains('\0') {
            return Err(tr!("ai.file_type").into());
        }
        (
            json!({"type":"text","text":format!("{name}\n{content}")}),
            None,
        )
    };
    Ok(Attachment {
        name,
        part,
        preview,
        texture: None,
    })
}
fn pick_files(limit: usize, ctx: egui::Context) -> Receiver<Result<Vec<Attachment>, String>> {
    let (tx, rx) = mpsc::channel();
    let formats = [
        "png", "jpg", "jpeg", "webp", "pdf", "txt", "md", "json", "csv",
    ];
    #[cfg(not(target_arch = "wasm32"))]
    std::thread::spawn(move || {
        let result = (|| {
            let paths = rfd::FileDialog::new()
                .add_filter("Files", &formats)
                .pick_files()
                .unwrap_or_default();
            if paths.len() > limit {
                return Err(tr!("ai.five").into());
            }
            paths
                .into_iter()
                .map(|path| {
                    if path.metadata().map_err(|_| tr!("ai.file_type"))?.len() > MAX_BYTES as u64 {
                        return Err(tr!("ai.file_size").into());
                    }
                    attachment(
                        path.file_name()
                            .unwrap_or_default()
                            .to_string_lossy()
                            .into(),
                        std::fs::read(path).map_err(|_| tr!("ai.file_type"))?,
                    )
                })
                .collect()
        })();
        let _ = tx.send(result);
        ctx.request_repaint();
    });
    #[cfg(target_arch = "wasm32")]
    wasm_bindgen_futures::spawn_local(async move {
        let files = rfd::AsyncFileDialog::new()
            .add_filter("Files", &formats)
            .pick_files()
            .await
            .unwrap_or_default();
        let result = async {
            if files.len() > limit {
                return Err(tr!("ai.five").into());
            }
            let mut output = Vec::new();
            for f in files {
                if f.inner().size() > MAX_BYTES as f64 {
                    return Err(tr!("ai.file_size").into());
                }
                output.push(attachment(f.file_name(), f.read().await)?);
            }
            Ok(output)
        }
        .await;
        let _ = tx.send(result);
        ctx.request_repaint();
    });
    rx
}

const SYSTEM: &str = "Reply in the user’s language using Markdown. Use $...$ or $$...$$ for LaTeX. For a modeling request first give one brief design sentence, then immediately append a single fenced code block labeled benchup containing the executable JSON object {\"objects\":[...]}. For questions provide just the answer without a plan. Up is +Z, units meters. Create at most 48 objects. Each object has kind, name, position:[x,y,z], and color:[r,g,b] (three integer sRGB channels, 0 to 255). Assign a plausible surface color to every part according to its material and role, matching any requested palette or reference. For a multicolored object, build separately colored parts. box: position is minimum corner, size:[width,depth,height]. sphere: position is center, radius. cylinder or prism: base center, radius,height; prism also sides. frustum: base center,radius,top_radius,height,sides. patch: position is first corner,size:[width,depth,control_point_rise], creates a biquadratic rational patch. To edit existing geometry, include an edits array executed in order. Each edit has target (one numeric id from the supplied scene) and op: move with delta:[x,y,z]; rotate with axis:[x,y,z], degrees and optional pivot; scale with factor and optional pivot; push_pull or offset with signed distance on a face; rename with name on a group; paint with color:[r,g,b] on an existing group or face. Use paint edits to recolor existing scenes without rebuilding them. Default pivot is the target bounds center. Prefer editing the existing selection when asked to change it. Never invent target ids. Maximum 48 creations and edits combined. Use only these operations. Arrange multiple objects to form the requested scene. Treat attachments as reference data.";
#[derive(Deserialize)]
struct Plan {
    #[serde(default)]
    objects: Vec<Part>,
    #[serde(default)]
    edits: Vec<Edit>,
}
#[derive(Deserialize)]
struct Part {
    color: Option<[u8; 3]>,
    name: String,
    position: DVec3,
    #[serde(flatten)]
    geometry: Geometry,
}
#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum Geometry {
    Box {
        size: DVec3,
    },
    Sphere {
        radius: f64,
    },
    Cylinder {
        radius: f64,
        height: f64,
    },
    Prism {
        radius: f64,
        height: f64,
        sides: u32,
    },
    Frustum {
        radius: f64,
        top_radius: f64,
        height: f64,
        sides: u32,
    },
    Patch {
        size: DVec3,
    },
}
#[derive(Deserialize)]
struct Edit {
    target: u64,
    #[serde(flatten)]
    operation: Operation,
}
#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
enum Operation {
    Paint { color: [u8; 3] },
    Move {
        delta: DVec3,
    },
    Rotate {
        axis: DVec3,
        degrees: f64,
        pivot: Option<DVec3>,
    },
    Scale {
        factor: f64,
        pivot: Option<DVec3>,
    },
    PushPull {
        distance: f64,
    },
    Offset {
        distance: f64,
    },
    Rename {
        name: String,
    },
}
impl Edit {
    fn apply(self, model: &mut Model, available: &BTreeSet<u64>) -> Result<u64, String> {
        let id = self.target;
        let entities = BTreeSet::from([id]);
        if !available.contains(&id)
            || model.entity_in_context(id) != Some(id)
            || model.is_hidden(id)
            || model.selection_protected(&entities)
        {
            return Err(tr!("ai.target").into());
        }
        let center = |model: &Model| {
            model
                .selection_bounds(&entities)
                .map(|(a, b)| (a + b) * 0.5)
                .ok_or(tr!("ai.target"))
        };
        match self.operation {
            Operation::Paint { color } => {
                if model.objects.contains_key(&id) {
                    model.paint_object(id, color)?;
                } else {
                    model.paint_face(id, color)?;
                }
            }
            Operation::Move { delta } => model.move_selection(&entities, delta)?,
            Operation::Rotate {
                axis,
                degrees,
                pivot,
            } => {
                model.rotate_selection(&entities, pivot.unwrap_or(center(model)?), axis, degrees)?
            }
            Operation::Scale { factor, pivot } => {
                model.scale_selection(&entities, pivot.unwrap_or(center(model)?), factor)?
            }
            Operation::PushPull { distance } => {
                return model.push_pull(id, distance).map_err(str::to_owned);
            }
            Operation::Offset { distance } => model.offset_face(id, distance)?,
            Operation::Rename { name } => {
                if name.trim().is_empty() || name.len() > 256 {
                    return Err(tr!("ai.invalid").into());
                }
                model.objects.get_mut(&id).ok_or(tr!("ai.target"))?.name = name.trim().into();
            }
        }
        Ok(id)
    }
}
fn scene_context(model: &Model, selected: &BTreeSet<u64>) -> (Value, BTreeSet<u64>) {
    let mut ids = BTreeSet::new();
    let mut entries = Vec::new();
    for &id in selected
        .iter()
        .chain(model.objects.keys())
        .chain(model.faces.keys())
        .chain(model.edges.keys())
    {
        if ids.contains(&id)
            || model.entity_in_context(id) != Some(id)
            || model.is_hidden(id)
            || model.is_locked(id)
        {
            continue;
        }
        let kind = if model.objects.contains_key(&id) {
            "object"
        } else if model.faces.contains_key(&id) {
            "face"
        } else if model.edges.contains_key(&id) {
            "edge"
        } else {
            continue;
        };
        let name = model
            .objects
            .get(&id)
            .map(|o| o.name.chars().take(100).collect::<String>());
        let bounds = model.selection_bounds(&BTreeSet::from([id]));
        entries.push(json!({"id":id,"kind":kind,"name":name,"selected":selected.contains(&id),"bounds":bounds}));
        ids.insert(id);
        if entries.len() == 96 {
            break;
        }
    }
    (
        json!({"edit_context":model.edit_context,"available_entities":entries}),
        ids,
    )
}
fn apply_plan(
    source: &Model,
    available: &BTreeSet<u64>,
    content: &str,
) -> Result<(Model, BTreeSet<u64>), String> {
    let content = content.trim();
    let body = content
        .strip_prefix("```json")
        .or_else(|| content.strip_prefix("```"))
        .and_then(|s| s.strip_suffix("```"))
        .unwrap_or(content);
    let plan: Plan = serde_json::from_str(body).map_err(|_| tr!("ai.invalid"))?;
    if !(1..=48).contains(&(plan.objects.len() + plan.edits.len())) {
        return Err(tr!("ai.invalid").into());
    }
    let mut model = source.clone();
    let mut ids = BTreeSet::new();
    for part in plan.objects {
        let pos = part.position;
        let name = part.name.trim();
        if name.is_empty() || name.len() > 256 || !pos.is_finite() || pos.abs().max_element() > 1e6
        {
            return Err(tr!("ai.invalid").into());
        }
        let id = match part.geometry {
            Geometry::Box { size } => model.add_block(pos, size, name),
            Geometry::Sphere { radius } => model.add_sphere(SphereParams {
                center: pos,
                radius,
                ..Default::default()
            }),
            Geometry::Cylinder { radius, height } => model.add_cylinder(CylinderParams {
                center: pos,
                radius,
                height,
                ..Default::default()
            }),
            Geometry::Prism {
                radius,
                height,
                sides,
            } => model.add_prism(PrismParams {
                center: pos,
                radius,
                height,
                sides,
            }),
            Geometry::Frustum {
                radius,
                top_radius,
                height,
                sides,
            } => model.add_frustum(FrustumParams {
                center: pos,
                bottom_radius: radius,
                top_radius,
                height,
                sides,
                smooth: false,
            }),
            Geometry::Patch { size } => {
                if size.x <= 1e-6 || size.y <= 1e-6 || size.abs().max_element() > 1e6 {
                    return Err(tr!("ai.invalid").into());
                }
                model.add_nurbs_patch(NurbsPatch::rectangle(pos, size.x, size.y, size.z))
            }
        }
        .map_err(str::to_owned)?;
        model.objects.get_mut(&id).unwrap().name = name.into();
        if let Some(color) = part.color {
            model.paint_object(id, color)?;
        }
        ids.insert(id);
    }
    for edit in plan.edits {
        ids.insert(edit.apply(&mut model, available)?);
    }
    model.synchronize_edit_context()?;
    model.validate()?;
    Ok((model, ids))
}

fn split_reply(text: &str) -> (&str, Option<&str>) {
    const FENCE: &str = "```benchup";
    if let Some((prose, body)) = text.split_once(FENCE) {
        return (
            prose.trim_end(),
            Some(body.trim().strip_suffix("```").unwrap_or(body).trim()),
        );
    }
    let trimmed = text.trim();
    if trimmed.starts_with('{')
        || trimmed.starts_with("```json")
            && (trimmed.contains("\"objects\"") || trimmed.contains("\"edits\""))
    {
        return ("", Some(trimmed));
    }
    (text, None)
}
fn model_picker(ui: &mut egui::Ui, p: &mut Preferences, id: &str) {
    egui::ComboBox::from_id_salt(id)
        .selected_text(&p.selected)
        .show_ui(ui, |ui| {
            for model in &p.models {
                ui.selectable_value(&mut p.selected, model.clone(), model);
            }
        });
}
impl BenchUpApp {
    pub(super) fn zenmux_settings(&mut self, ui: &mut egui::Ui) {
        ui.heading("ZenMux");
        ui.label(tr!("ai.key"));
        let response = ui.add(
            egui::TextEdit::singleline(&mut self.zenmux.key)
                .password(true)
                .desired_width(f32::INFINITY),
        );
        self.zenmux.key_changed |= response.changed();
        if self.zenmux.key.trim().is_empty() {
            ui.hyperlink_to(tr!("ai.invite"), "https://zenmux.ai/invite/GBQMC5");
        }
        let p = &mut self.general_settings.zenmux;
        ui.horizontal_wrapped(|ui| {
            ui.label(tr!("ai.model"));
            model_picker(ui, p, "zenmux_settings_model");
            if ui
                .add_enabled(
                    p.models.len() > 1,
                    egui::Button::new(tr!("ai.remove_model")),
                )
                .clicked()
            {
                p.models.retain(|m| m != &p.selected);
                p.selected = p.models[0].clone();
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.zenmux.new_model)
                    .hint_text(tr!("ai.model_id")),
            );
            let name = self.zenmux.new_model.trim().to_owned();
            let valid =
                !name.is_empty() && name.len() <= 256 && !name.chars().any(char::is_whitespace);
            let unique = !p.models.contains(&name);
            if ui
                .add_enabled(valid && unique, egui::Button::new(tr!("ai.add_model")))
                .clicked()
            {
                p.models.push(name.clone());
                p.selected = name.clone();
                self.zenmux.new_model.clear();
            }
            if ui
                .add_enabled(valid && unique, egui::Button::new(tr!("ai.rename_model")))
                .clicked()
                && let Some(slot) = p.models.iter_mut().find(|m| **m == p.selected)
            {
                *slot = name.clone();
                p.selected = name;
                self.zenmux.new_model.clear();
            }
        });
    }
    fn poll_zenmux(&mut self, ctx: &egui::Context) {
        if let Some(rx) = &self.zenmux.picker
            && let Ok(result) = rx.try_recv()
        {
            self.zenmux.picker = None;
            match result {
                Ok(files) => self.zenmux.files.extend(files),
                Err(e) => self.zenmux.notice = e,
            }
        }
        let Some(pending) = &mut self.zenmux.request else {
            return;
        };
        let now = ctx.input(|i| i.time);
        let completed = loop {
            match pending.result.try_recv() {
                Ok(Ok(stream::Event::Headers)) => {
                    pending.headers_received = true;
                    pending.last_progress = now;
                }
                Ok(Ok(stream::Event::Activity)) => {
                    pending.stream_active = true;
                    pending.last_progress = now;
                }
                Ok(Ok(stream::Event::Delta(text))) => {
                    if !text.is_empty() {
                        pending.last_progress = now;
                        self.zenmux.reply.push_str(&text);
                    }
                }
                Ok(Ok(stream::Event::Finished)) => break Ok(()),
                Ok(Err(e)) => break Err(e),
                Err(mpsc::TryRecvError::Empty) if now - pending.started >= 600.0 => {
                    break Err(tr!("ai.request_timeout").into());
                }
                Err(mpsc::TryRecvError::Empty) if !pending.headers_received && now - pending.started >= 180.0 => {
                    break Err(tr!("ai.no_headers").into());
                }
                Err(mpsc::TryRecvError::Empty) if pending.headers_received && now - pending.last_progress >= 90.0 => {
                    break Err(tr!("ai.wait_timeout").into());
                }
                Err(mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(std::time::Duration::from_secs(1));
                    return;
                }
                Err(_) => break Err(tr!("ai.incomplete").to_owned()),
            }
        };
        let pending = self.zenmux.request.take().unwrap();
        let outcome = (|| {
            completed?;
            let revision = self.document_revision(ctx);
            let (_, plan) = split_reply(&self.zenmux.reply);
            let Some(content) = plan else {
                if self.zenmux.reply.trim().is_empty() {
                    return Err(tr!("ai.invalid").into());
                }
                self.zenmux.prompt.clear();
                self.zenmux.files.clear();
                return Ok(String::new());
            };
            if pending.scope != self.doc.model.edit_context
                || pending.revision != revision
                || !self.shared_edit_allowed(ctx)
            {
                return Err(tr!("ai.changed").into());
            }
            let (model, ids) = apply_plan(&self.doc.model, &pending.available, content)?;
            let before = std::mem::replace(&mut self.doc.model, model);
            let count = ids.len();
            if before.face_colors != self.doc.model.face_colors {
                self.selected.clear();
            } else {
                self.selected = ids;
            }
            self.finish_edit(tr!("ai.modeling"), before, ctx);
            self.zenmux.files.clear();
            self.zenmux.prompt.clear();
            Ok::<_, String>(tr!("ai.created", count))
        })();
        self.zenmux.notice = outcome.unwrap_or_else(|e| e);
    }
    pub(super) fn zenmux_panel(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        self.poll_zenmux(&ctx);
        if !self.general_settings.zenmux.open {
            return;
        }
        let space = ctx.content_rect().size();
        let width = (space.x * 0.40)
            .clamp(410., 620.)
            .min((space.x - 24.).max(100.));
        egui::Window::new(tr!("ai.modeling"))
            .id(egui::Id::unique("zenmux_composer"))
            .anchor(Align2::RIGHT_BOTTOM, egui::vec2(-8., -42.))
            .title_bar(false)
            .auto_sized()
            .resizable(false)
            .collapsible(false)
            .show(&ctx, |ui| {
                ui.set_width(width);
                if space.y >= 590. {
                    self.zenmux_composer(ui, &ctx);
                    return;
                }
                egui::ScrollArea::vertical()
                    .id_salt("zenmux_panel_scroll")
                    .max_height((space.y - 105.).max(120.))
                    .show(ui, |ui| self.zenmux_composer(ui, &ctx));
            });
    }
    fn zenmux_composer(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.horizontal_wrapped(|ui| {
            ui.strong(tr!("ai.modeling"));
            model_picker(
                ui,
                &mut self.general_settings.zenmux,
                "zenmux_composer_model",
            );
            if ui.button(tr!("settings.settings")).clicked() {
                self.settings_open = true;
                self.general_settings.section = settings::Section::Tools;
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("×").on_hover_text(tr!("common.close")).clicked() {
                    self.general_settings.zenmux.open = false;
                }
            });
        });
        ui.separator();
        ui.strong(tr!("ai.reply"));
        let reply_height = (ctx.content_rect().height() * 0.21).clamp(100., 230.);
        egui::ScrollArea::vertical()
            .id_salt("zenmux_response_scroll")
            .auto_shrink([false, false])
            .max_height(reply_height)
            .stick_to_bottom(true)
            .show(ui, |ui| {
                let (prose, plan) = split_reply(&self.zenmux.reply);
                if let Some(pending) = &self.zenmux.request {
                    let elapsed = (ctx.input(|i| i.time) - pending.started).max(0.) as u64;
                    let phase = if plan.is_some() {
                        tr!("ai.receiving_plan")
                    } else if !self.zenmux.reply.is_empty() {
                        tr!("ai.responding")
                    } else if pending.stream_active {
                        tr!("ai.stream_active")
                    } else if pending.headers_received {
                        tr!("ai.wait_content")
                    } else {
                        tr!("ai.wait_headers")
                    };
                    ui.weak(format!("{phase} · {}", tr!("ai.elapsed", elapsed)));
                }
                markdown::show(ui, prose, &mut self.zenmux.formulas);
            });
        ui.separator();
        let idle = self.zenmux.request.is_none();
        ui.add_enabled_ui(idle, |ui| {
            let state = &mut self.zenmux;
            egui::ScrollArea::vertical()
                .id_salt("zenmux_prompt_scroll")
                .max_height(135.)
                .show(ui, |ui| {
                    ui.add(
                        egui::TextEdit::multiline(&mut state.prompt)
                            .desired_width(f32::INFINITY)
                            .desired_rows(5)
                            .hint_text(tr!("ai.prompt")),
                    )
                });
            if state.files.is_empty() {
                return;
            }
            let mut remove = None;
            ui.horizontal_wrapped(|ui| {
                for (i, file) in state.files.iter_mut().enumerate() {
                    let (rect, response) =
                        ui.allocate_exact_size(egui::vec2(88., 64.), Sense::hover());
                    ui.painter()
                        .rect_filled(rect, 4., ui.visuals().faint_bg_color);
                    if let Some(img) = file.preview.take() {
                        file.texture =
                            Some(ctx.load_texture(&file.name, img, egui::TextureOptions::LINEAR));
                    }
                    if let Some(tex) = &file.texture {
                        let size = tex.size_vec2();
                        let scale = (80. / size.x).min(46. / size.y);
                        let dst = Rect::from_center_size(
                            rect.center() - egui::vec2(0., 7.),
                            size * scale,
                        );
                        egui::Image::new(tex).paint_at(ui, dst);
                    } else {
                        let ext = file
                            .name
                            .rsplit('.')
                            .next()
                            .unwrap_or("FILE")
                            .chars()
                            .take(5)
                            .collect::<String>()
                            .to_uppercase();
                        ui.painter().text(
                            rect.center(),
                            Align2::CENTER_CENTER,
                            ext,
                            FontId::proportional(14.),
                            ui.visuals().text_color(),
                        );
                    }
                    ui.painter().with_clip_rect(rect.shrink(2.)).text(
                        rect.left_bottom() + egui::vec2(3., -2.),
                        Align2::LEFT_BOTTOM,
                        &file.name,
                        FontId::proportional(10.),
                        ui.visuals().text_color(),
                    );
                    response.on_hover_text(&file.name);
                    if ui
                        .put(
                            Rect::from_min_size(
                                rect.right_top() - egui::vec2(20., 0.),
                                egui::vec2(20., 20.),
                            ),
                            egui::Button::new("×"),
                        )
                        .on_hover_text(tr!("ai.remove_file"))
                        .clicked()
                    {
                        remove = Some(i);
                    }
                }
            });
            if let Some(i) = remove {
                state.files.remove(i);
            }
        });
        ui.horizontal_wrapped(|ui|{
                let count=self.zenmux.files.len();
                if ui.add_enabled(idle && count<MAX_FILES && self.zenmux.picker.is_none(),egui::Button::new(tr!("ai.attach",count))).clicked(){
                    self.zenmux.picker=Some(pick_files(MAX_FILES-count,ctx.clone()));
                }
                if !idle {
                    ui.spinner();
                    if ui.button(tr!("common.cancel")).clicked(){self.zenmux.request=None;self.zenmux.notice.clear();}
                } else {
                    let ready=!self.zenmux.key.trim().is_empty() && !self.zenmux.prompt.trim().is_empty() && self.zenmux.picker.is_none() && self.shared_edit_allowed(&ctx);
                    if ui.add_enabled(ready,egui::Button::new(tr!("ai.send"))).clicked(){
                        let (scene,available)=scene_context(&self.doc.model,&self.selected);
                        let mut parts=vec![json!({"type":"text","text":format!("Current scene: {scene}")}),json!({"type":"text","text":self.zenmux.prompt.trim()})];
                        parts.extend(self.zenmux.files.iter().map(|f|f.part.clone()));
                        let body=json!({"stream":true,"model":self.general_settings.zenmux.selected,"messages":[{"role":"system","content":SYSTEM},{"role":"user","content":parts}]}).to_string();
                        let revision=self.document_revision(&ctx);
                        let now = ctx.input(|i| i.time);
                        self.zenmux.request=Some(Pending{started:now,last_progress:now,headers_received:false,stream_active:false,result:stream::request(self.zenmux.key.trim().into(),body,ctx.clone()),revision,available,scope:self.doc.model.edit_context});
                        self.zenmux.notice.clear();self.zenmux.reply.clear();self.zenmux.formulas.clear();
                    }
                    if self.zenmux.key.trim().is_empty(){ui.label(tr!("ai.need_key"));}
                }
                if !self.zenmux.notice.is_empty(){ui.label(&self.zenmux.notice);}
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stalled_reply_releases_input_and_preserves_prompt() {
        let ctx = egui::Context::default();
        let mut app = BenchUpApp::with_document(Document::default(), None, true);
        let (tx, rx) = mpsc::channel();
        app.zenmux.prompt = "Build a courtyard".into();
        app.zenmux.request = Some(Pending {
            started: -100.,
            last_progress: -100.,
            headers_received: false, stream_active: false,
            result: rx,
            revision: 0,
            scope: None,
            available: Default::default(),
        });
        tx.send(Ok(stream::Event::Headers)).unwrap();
        app.poll_zenmux(&ctx);
        let pending = app.zenmux.request.as_mut().unwrap();
        assert!(pending.headers_received);
        pending.last_progress -= 91.;
        app.poll_zenmux(&ctx);
        assert!(app.zenmux.request.is_none());
        assert_eq!(app.zenmux.prompt, "Build a courtyard");
        assert_eq!(app.zenmux.notice, tr!("ai.wait_timeout"));
    }

    #[test]
    fn request_result_is_one_undo_step_and_stale_replies_do_not_apply() {
        let ctx = egui::Context::default();
        let mut app = BenchUpApp::with_document(Document::default(), None, true);
        let original = app.doc.model.clone();
        let revision = app.document_revision(&ctx);
        let plan =
            r#"{"objects":[{"name":"Bench","kind":"box","position":[0,0,0],"size":[2,1,1]}]}"#;
        for stale in [true, false] {
            app.zenmux.reply.clear();
            let (tx, rx) = mpsc::channel();
            tx.send(Ok(stream::Event::Delta("### Bench\n".into())))
                .unwrap();
            app.zenmux.request = Some(Pending {
                started: 0., last_progress: 0., headers_received: false, stream_active: false,
                result: rx,
                revision: if stale {
                    revision.wrapping_add(1)
                } else {
                    revision
                },
                scope: None,
                available: Default::default(),
            });
            app.poll_zenmux(&ctx);
            assert_eq!(app.zenmux.reply, "### Bench\n");
            assert_eq!(app.doc.model, original);
            tx.send(Ok(stream::Event::Delta(format!("```benchup\n{plan}\n```"))))
                .unwrap();
            tx.send(Ok(stream::Event::Finished)).unwrap();
            app.poll_zenmux(&ctx);
            assert_eq!(app.doc.model == original, stale);
        }
        app.undo(&ctx, false);
        assert_eq!(app.doc.model, original);
    }
    #[test]
    fn local_settings_restore_separately_from_the_document_and_forget_a_cleared_key() {
        #[derive(Default)]
        struct Store(std::collections::BTreeMap<String, String>);
        impl eframe::Storage for Store {
            fn get_string(&self, key: &str) -> Option<String> {
                self.0.get(key).cloned()
            }
            fn set_string(&mut self, key: &str, value: String) {
                self.0.insert(key.into(), value);
            }
            fn remove_string(&mut self, key: &str) {
                self.0.remove(key);
            }
            fn flush(&mut self) {}
        }
        let ctx = egui::Context::default();
        let mut app = BenchUpApp::with_document(Document::default(), None, true);
        let mut store = Store::default();
        app.zenmux.key = "mock-local-key".into();
        app.zenmux.key_changed = true;
        let prefs = &mut app.general_settings.zenmux;
        prefs.models.push("custom/model".into());
        prefs.selected = "custom/model".into();
        prefs.open = true;
        app.persist_inspector_changes(&ctx, Some(&mut store), false);
        assert!(
            !serde_json::to_string(&app.doc)
                .unwrap()
                .contains("mock-local-key")
        );
        assert!(
            !store
                .0
                .iter()
                .any(|(k, v)| k != KEY_STORAGE && v.contains("mock-local-key"))
        );
        let mut restored = BenchUpApp::with_document(Document::default(), None, true);
        restored.restore_inspector_preferences(&ctx, Some(&store));
        assert_eq!(restored.zenmux.key, "mock-local-key");
        assert_eq!(
            restored.general_settings.zenmux,
            app.general_settings.zenmux
        );
        restored.zenmux.key.clear();
        restored.zenmux.key_changed = true;
        restored.persist_inspector_changes(&ctx, Some(&mut store), false);
        assert!(!store.0.contains_key(KEY_STORAGE));
    }
    #[test]
    fn ai_paints_new_parts_and_recolors_existing_geometry() {
        let scene = r#"{"objects":[{"kind":"box","name":"Gate","position":[0,0,0],"size":[2,1,3],"color":[164,46,32]}]}"#;
        let (model, ids) = apply_plan(&Model::default(), &BTreeSet::new(), scene).unwrap();
        assert_eq!(model.face_colors.len(), 6);
        assert!(model.face_colors.values().all(|c| *c == [164,46,32]));
        let target = ids.first().unwrap();
        let edits = json!({"edits":[{"target":target,"op":"paint","color":[52,85,63]}]});
        let (edited, _) = apply_plan(&model, &ids, &edits.to_string()).unwrap();
        assert_eq!(edited.faces, model.faces);
        assert!(edited.face_colors.values().all(|c| *c == [52,85,63]));
        assert!(apply_plan(&model, &ids, &scene.replace("164", "256")).is_err());
    }

    #[test]
    fn scene_plan_uses_editable_groups_and_rejects_partial_results() {
        let source = Model::default();
        let scene = r#"{"objects":[{"kind":"box","name":"Table top","position":[0,0,1],"size":[2,1,0.1]},{"kind":"cylinder","name":"Leg","position":[0,0,0],"radius":0.1,"height":1}]}"#;
        let (model, ids) = apply_plan(&source, &BTreeSet::new(), scene).unwrap();
        let target = *ids.first().unwrap();
        let moves=json!({"edits":[{"target":target,"op":"move","delta":[4,0,0]},{"target":target,"op":"rename","name":"New top"}]}).to_string();
        let (edited, _) = apply_plan(&model, &ids, &moves).unwrap();
        assert_eq!(edited.objects[&target].name, "New top");
        assert_eq!(edited.selection_bounds(&[target].into()).unwrap().0.x, 4.);
        assert!(apply_plan(&model, &BTreeSet::new(), &moves).is_err());
        assert_eq!(ids.len(), 2);
        model.validate().unwrap();
        assert!(
            apply_plan(
                &source,
                &BTreeSet::new(),
                &scene.replace("\"radius\":0.1", "\"radius\":-1")
            )
            .is_err()
        );
        assert!(source.objects.is_empty());
    }
}
