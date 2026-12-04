use eframe::egui::{self, Color32, Pos2, Rect, Sense, TextureHandle, Vec2};
use qview_core::{
    album::{Album, EXTENSIONS},
    decode::DecodedImage,
    loader::Loader,
    view::{Transform, fit_scale},
};
use serde::{Deserialize, Serialize};
use std::{path::PathBuf, sync::Arc, time::Duration};

const SETTINGS_KEY: &str = "qview-rust-settings-v1";

#[derive(Serialize, Deserialize)]
#[serde(default)]
struct Settings {
    loop_folder: bool,
    smooth: bool,
    recents: Vec<PathBuf>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            loop_folder: true,
            smooth: true,
            recents: vec![],
        }
    }
}

pub struct Viewer {
    loader: Loader,
    album: Option<Album>,
    image: Option<Arc<DecodedImage>>,
    texture: Option<TextureHandle>,
    current_path: Option<PathBuf>,
    requested_path: Option<PathBuf>,
    loading: bool,
    error: Option<String>,
    settings: Settings,
    settings_open: bool,
    help_open: bool,
    transform: Transform,
    fit: bool,
    scale: f32,
    pan: Vec2,
    canvas: Rect,
    fullscreen: bool,
    max_texture_side: u32,
    pixels_per_point: f32,
}

impl Viewer {
    pub fn new(cc: &eframe::CreationContext<'_>, initial: Option<PathBuf>) -> Result<Self, String> {
        cc.egui_ctx.set_visuals(egui::Visuals::dark());
        install_system_font(&cc.egui_ctx);
        let ctx = cc.egui_ctx.clone();
        let loader = Loader::new(move || ctx.request_repaint())?;
        let settings = cc
            .storage
            .and_then(|storage| eframe::get_value(storage, SETTINGS_KEY))
            .unwrap_or_default();
        let mut viewer = Self {
            loader,
            album: None,
            image: None,
            texture: None,
            current_path: None,
            requested_path: None,
            loading: false,
            error: None,
            settings,
            settings_open: false,
            help_open: false,
            transform: Transform::default(),
            fit: true,
            scale: 1.0,
            pan: Vec2::ZERO,
            canvas: Rect::NOTHING,
            fullscreen: false,
            max_texture_side: cc.egui_ctx.input(|i| i.max_texture_side as u32),
            pixels_per_point: cc.egui_ctx.pixels_per_point(),
        };
        if let Some(path) = initial {
            viewer.open(path, false);
        }
        Ok(viewer)
    }

    fn open(&mut self, path: PathBuf, reload: bool) {
        self.loader
            .request(path.clone(), self.max_texture_side, reload);
        self.requested_path = Some(path);
        self.loading = true;
        self.error = None;
    }

    fn pick(&mut self) {
        let mut dialog = rfd::FileDialog::new()
            .add_filter("Images", EXTENSIONS)
            .add_filter("All files", &["*"]);
        if let Some(parent) = self.current_path.as_ref().and_then(|p| p.parent()) {
            dialog = dialog.set_directory(parent);
        }
        if let Some(path) = dialog.pick_file() {
            self.open(path, false);
        }
    }

    fn poll(&mut self, ctx: &egui::Context) {
        let Some(completion) = self.loader.poll() else {
            return;
        };
        self.loading = false;
        match completion.result {
            Ok(loaded) => {
                let path = loaded.album.files[loaded.album.index].clone();
                let pixels = egui::ColorImage::from_rgba_unmultiplied(
                    [loaded.image.width as usize, loaded.image.height as usize],
                    &loaded.image.rgba,
                );
                self.texture =
                    Some(ctx.load_texture("current-image", pixels, self.texture_options()));
                self.image = Some(loaded.image);
                self.album = Some(loaded.album);
                self.current_path = Some(path.clone());
                self.transform = Transform::default();
                self.reset_fit();
                self.settings.recents.retain(|p| p != &path);
                self.settings.recents.insert(0, path.clone());
                self.settings.recents.truncate(10);
                ctx.send_viewport_cmd(egui::ViewportCommand::Title(format!(
                    "{} — qView++",
                    path.file_name().unwrap_or_default().to_string_lossy()
                )));
            }
            Err(error) => {
                self.error = Some(format!("{}\n{error}", completion.path.display()));
                // Restore navigation to the image still on screen after a failed request.
                if let (Some(album), Some(path)) = (&mut self.album, &self.current_path)
                    && let Some(index) = album.files.iter().position(|p| p == path)
                {
                    album.index = index;
                }
            }
        }
    }

    fn texture_options(&self) -> egui::TextureOptions {
        if self.settings.smooth {
            egui::TextureOptions::LINEAR
        } else {
            egui::TextureOptions::NEAREST
        }
    }

    fn navigate(&mut self, delta: isize) {
        let next = self
            .album
            .as_mut()
            .and_then(|a| a.step(delta, self.settings.loop_folder));
        if let Some(path) = next {
            self.open(path, false);
        }
    }

    fn edge(&mut self, last: bool) {
        if let Some(path) = self.album.as_mut().and_then(|a| a.edge(last)) {
            self.open(path, false);
        }
    }

    fn reset_fit(&mut self) {
        self.fit = true;
        self.pan = Vec2::ZERO;
    }

    fn actual_size(&mut self) {
        self.fit = false;
        self.scale = 1.0 / self.pixels_per_point;
        self.pan = Vec2::ZERO;
    }

    fn zoom(&mut self, factor: f32, anchor: Pos2) {
        let old = self.scale;
        self.scale = (self.scale * factor).clamp(0.01, 64.0);
        self.fit = false;
        let anchor = anchor - self.canvas.center();
        self.pan = anchor - (anchor - self.pan) * (self.scale / old);
    }

    fn rotate(&mut self, clockwise: bool) {
        self.transform.turns = (self.transform.turns + if clockwise { 1 } else { 3 }) % 4;
        self.reset_fit();
    }

    fn toggle_fullscreen(&mut self, ctx: &egui::Context) {
        self.fullscreen = !self.fullscreen;
        ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(self.fullscreen));
    }

    fn keyboard(&mut self, ctx: &egui::Context) {
        if self.settings_open || self.help_open || ctx.wants_keyboard_input() {
            return;
        }
        let (
            open,
            next,
            previous,
            first,
            last,
            fit,
            actual,
            right,
            left,
            mirror,
            flip,
            fullscreen,
            escape,
            reload,
            plus,
            minus,
        ) = ctx.input(|i| {
            use egui::Key;
            (
                i.modifiers.command && i.key_pressed(Key::O),
                i.key_pressed(Key::ArrowRight),
                i.key_pressed(Key::ArrowLeft),
                i.key_pressed(Key::Home),
                i.key_pressed(Key::End),
                i.key_pressed(Key::F),
                i.key_pressed(Key::Num1),
                i.key_pressed(Key::R) && !i.modifiers.shift,
                i.key_pressed(Key::R) && i.modifiers.shift,
                i.key_pressed(Key::H),
                i.key_pressed(Key::V),
                i.key_pressed(Key::F11),
                i.key_pressed(Key::Escape),
                i.key_pressed(Key::F5),
                i.key_pressed(Key::Plus) || i.key_pressed(Key::Equals),
                i.key_pressed(Key::Minus),
            )
        });
        if open {
            self.pick();
        }
        if next {
            self.navigate(1);
        }
        if previous {
            self.navigate(-1);
        }
        if first {
            self.edge(false);
        }
        if last {
            self.edge(true);
        }
        if fit {
            self.reset_fit();
        }
        if actual {
            self.actual_size();
        }
        if right {
            self.rotate(true);
        }
        if left {
            self.rotate(false);
        }
        if mirror {
            self.transform.mirror = !self.transform.mirror;
        }
        if flip {
            self.transform.flip = !self.transform.flip;
        }
        if fullscreen || (escape && self.fullscreen) {
            self.toggle_fullscreen(ctx);
        }
        if reload && let Some(path) = self.current_path.clone() {
            self.open(path, true);
        }
        if plus {
            self.zoom(1.25, self.canvas.center());
        }
        if minus {
            self.zoom(0.8, self.canvas.center());
        }
    }

    fn toolbar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("toolbar").show(ctx, |ui| {
            ui.horizontal(|ui| {
                if ui.button("Open...").on_hover_text("Ctrl+O").clicked() {
                    self.pick();
                }
                ui.menu_button("Recent", |ui| {
                    let mut selected = None;
                    if self.settings.recents.is_empty() {
                        ui.label("No recent images");
                    }
                    for path in &self.settings.recents {
                        if ui
                            .button(path.file_name().unwrap_or_default().to_string_lossy())
                            .on_hover_text(path.display().to_string())
                            .clicked()
                        {
                            selected = Some(path.clone());
                            ui.close();
                        }
                    }
                    if !self.settings.recents.is_empty() && ui.button("Clear history").clicked() {
                        self.settings.recents.clear();
                        ui.close();
                    }
                    if let Some(path) = selected {
                        self.open(path, false);
                    }
                });
                ui.separator();
                ui.add_enabled_ui(self.album.is_some(), |ui| {
                    if ui.button("<").on_hover_text("Previous / Left").clicked() {
                        self.navigate(-1);
                    }
                    if ui.button(">").on_hover_text("Next / Right").clicked() {
                        self.navigate(1);
                    }
                });
                ui.separator();
                ui.add_enabled_ui(self.image.is_some(), |ui| {
                    if ui.button("Fit").on_hover_text("F / Double click").clicked() {
                        self.reset_fit();
                    }
                    if ui.button("1:1").on_hover_text("1").clicked() {
                        self.actual_size();
                    }
                    if ui.button("-").clicked() {
                        self.zoom(0.8, self.canvas.center());
                    }
                    if ui.button("+").clicked() {
                        self.zoom(1.25, self.canvas.center());
                    }
                    if ui.button("Rotate").on_hover_text("R / Shift+R").clicked() {
                        self.rotate(true);
                    }
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("?").clicked() {
                        self.help_open = true;
                    }
                    if ui.button("Settings").clicked() {
                        self.settings_open = true;
                    }
                    if ui.button("Fullscreen").on_hover_text("F11").clicked() {
                        self.toggle_fullscreen(ctx);
                    }
                });
            });
        });
    }

    fn status(&self, ctx: &egui::Context) {
        egui::TopBottomPanel::bottom("status").show(ctx, |ui| {
            ui.horizontal(|ui| {
                if self.loading {
                    ui.spinner();
                    ui.label("Loading...");
                }
                if let Some(image) = &self.image {
                    ui.label(format!(
                        "{} x {}  |  {:.0}%  |  {:.1} MiB",
                        image.width,
                        image.height,
                        self.scale * self.pixels_per_point * 100.0,
                        image.file_bytes as f64 / 1048576.0
                    ));
                }
                if let Some(album) = &self.album {
                    ui.label(format!("  {}/{}", album.index + 1, album.files.len()));
                }
                if let Some(path) = &self.current_path {
                    ui.label(path.file_name().unwrap_or_default().to_string_lossy())
                        .on_hover_text(path.display().to_string());
                }
            });
        });
    }

    fn canvas(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(Color32::from_rgb(25, 25, 27)))
            .show(ctx, |ui| {
                let (rect, response) =
                    ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
                self.canvas = rect;
                if let (Some(image), Some(texture)) = (&self.image, &self.texture) {
                    let dimensions = self.transform.size(image.width as f32, image.height as f32);
                    if self.fit {
                        self.scale = fit_scale(dimensions, [rect.width(), rect.height()])
                            .min(1.0 / self.pixels_per_point);
                    }
                    let size = Vec2::from(dimensions) * self.scale;
                    let image_rect = Rect::from_center_size(rect.center() + self.pan, size);
                    let mut mesh = egui::Mesh::with_texture(texture.id());
                    for (pos, uv) in [
                        (image_rect.left_top(), [0.0, 0.0]),
                        (image_rect.right_top(), [1.0, 0.0]),
                        (image_rect.right_bottom(), [1.0, 1.0]),
                        (image_rect.left_bottom(), [0.0, 1.0]),
                    ] {
                        let uv = self.transform.uv(uv[0], uv[1]);
                        mesh.vertices.push(egui::epaint::Vertex {
                            pos,
                            uv: Pos2::new(uv[0], uv[1]),
                            color: Color32::WHITE,
                        });
                    }
                    mesh.indices.extend_from_slice(&[0, 1, 2, 0, 2, 3]);
                    ui.painter().with_clip_rect(rect).rect_filled(
                        image_rect.intersect(rect),
                        0.0,
                        Color32::from_gray(55),
                    );
                    ui.painter().with_clip_rect(rect).add(mesh);
                    if response.dragged() {
                        self.pan += response.drag_delta();
                        self.fit = false;
                    }
                    if response.double_clicked() {
                        self.reset_fit();
                    }
                    if response.hovered() {
                        let (scroll, pos) =
                            ctx.input(|i| (i.raw_scroll_delta.y, i.pointer.hover_pos()));
                        if scroll != 0.0 {
                            self.zoom((scroll / 300.0).exp(), pos.unwrap_or(rect.center()));
                        }
                    }
                    response.context_menu(|ui| {
                        if ui.button("Fit to window").clicked() {
                            self.reset_fit();
                            ui.close();
                        }
                        if ui.button("Actual size").clicked() {
                            self.actual_size();
                            ui.close();
                        }
                        if ui.button("Rotate clockwise").clicked() {
                            self.rotate(true);
                            ui.close();
                        }
                        if ui.button("Mirror horizontally").clicked() {
                            self.transform.mirror = !self.transform.mirror;
                            ui.close();
                        }
                        if ui.button("Flip vertically").clicked() {
                            self.transform.flip = !self.transform.flip;
                            ui.close();
                        }
                    });
                } else {
                    ui.painter().text(
                        rect.center() - Vec2::new(0.0, 20.0),
                        egui::Align2::CENTER_CENTER,
                        "qView++",
                        egui::FontId::proportional(30.0),
                        Color32::from_gray(225),
                    );
                    ui.painter().text(
                        rect.center() + Vec2::new(0.0, 24.0),
                        egui::Align2::CENTER_CENTER,
                        "Drop an image or folder here, or press Ctrl+O",
                        egui::FontId::proportional(16.0),
                        Color32::from_gray(155),
                    );
                }
            });
    }

    fn dialogs(&mut self, ctx: &egui::Context) {
        let old_smooth = self.settings.smooth;
        egui::Window::new("Settings")
            .open(&mut self.settings_open)
            .resizable(false)
            .show(ctx, |ui| {
                ui.checkbox(
                    &mut self.settings.loop_folder,
                    "Loop at the end of a folder",
                );
                ui.checkbox(&mut self.settings.smooth, "Smooth image scaling");
                #[cfg(windows)]
                {
                    ui.separator();
                    if ui.button("Set default image app...").clicked()
                        && let Err(error) = crate::platform::open_default_apps() {
                        self.error = Some(error);
                    }
                    ui.label("Install qView++ first, then choose its image associations in Windows Settings.");
                }
            });
        if old_smooth != self.settings.smooth {
            let options = self.texture_options();
            // Update the actual texture rather than re-decoding the source file.
            if let Some(image) = &self.image {
                self.texture = Some(ctx.load_texture(
                    "current-image",
                    egui::ColorImage::from_rgba_unmultiplied(
                        [image.width as usize, image.height as usize],
                        &image.rgba,
                    ),
                    options,
                ));
            }
        }
        egui::Window::new("About qView++").open(&mut self.help_open).resizable(false).show(ctx, |ui| {
            ui.heading(format!("qView++ {}", env!("CARGO_PKG_VERSION")));
            ui.label("A fast, minimal native image viewer.");
            ui.separator();
            for text in ["Ctrl+O — Open image", "Left / Right / Home / End — Browse folder", "Mouse wheel / + / - — Zoom", "Mouse drag — Pan", "F / Double click — Fit to window", "1 — Actual size", "R / Shift+R — Rotate right / left", "H / V — Mirror / flip", "F11 / Escape — Fullscreen / leave fullscreen", "F5 — Reload from disk"] { ui.label(text); }
            ui.separator();
            ui.label("PNG, JPEG, GIF first frame, WebP first frame, BMP, TIFF first page, ICO.");
            ui.label("Animation, SVG, ICC display profiles, multi-window and file operations are planned.");
            ui.label("GPL-3.0 — based on qView. See the repository LICENSE.");
        });
        if let Some(error) = self.error.clone() {
            let mut show = true;
            egui::Window::new("Cannot open image")
                .open(&mut show)
                .show(ctx, |ui| {
                    ui.label(error);
                    if ui.button("Dismiss").clicked() {
                        self.error = None;
                    }
                });
            if !show {
                self.error = None;
            }
        }
    }
}

impl eframe::App for Viewer {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.pixels_per_point = ctx.pixels_per_point();
        self.fullscreen = ctx.input(|i| i.viewport().fullscreen.unwrap_or(self.fullscreen));
        self.poll(ctx);
        let dropped = ctx.input(|i| {
            i.raw
                .dropped_files
                .first()
                .and_then(|file| file.path.clone())
        });
        if let Some(path) = dropped {
            self.open(path, false);
        }
        self.keyboard(ctx);
        self.toolbar(ctx);
        self.status(ctx);
        self.canvas(ctx);
        self.dialogs(ctx);
        if self.loading {
            ctx.request_repaint_after(Duration::from_millis(50));
        }
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        eframe::set_value(storage, SETTINGS_KEY, &self.settings);
    }
}

fn install_system_font(ctx: &egui::Context) {
    // System fonts stay on the user's machine; none are copied into the repository.
    let candidates = if cfg!(target_os = "windows") {
        vec![PathBuf::from("C:/Windows/Fonts/msyh.ttc")]
    } else if cfg!(target_os = "macos") {
        vec![PathBuf::from("/System/Library/Fonts/PingFang.ttc")]
    } else {
        vec![PathBuf::from(
            "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
        )]
    };
    if let Some(bytes) = candidates
        .into_iter()
        .find_map(|path| std::fs::read(path).ok())
    {
        let mut fonts = egui::FontDefinitions::default();
        fonts.font_data.insert(
            "system-cjk".into(),
            Arc::new(egui::FontData::from_owned(bytes)),
        );
        fonts
            .families
            .entry(egui::FontFamily::Proportional)
            .or_default()
            .push("system-cjk".into());
        ctx.set_fonts(fonts);
    }
}
