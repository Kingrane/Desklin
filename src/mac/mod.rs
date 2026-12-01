use std::sync::Mutex;
use std::time::{Duration, Instant};

use eframe::egui;
use tray_icon::menu::{CheckMenuItem, IsMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};

use crate::config::{Config, Paths, APP_NAME};
use crate::pet::{self, DrawCtx, Pet, PetKind, ProceduralKind};
use crate::pet_loader::{self, PetEntry};
use crate::phrases::Phrases;
use crate::renderer::Canvas;

const BUBBLE_MS: u64 = 3500;
const WAVE_COOLDOWN_MS: u64 = 1_500;

fn review_delay_ms() -> u64 {
    use rand::Rng;
    rand::thread_rng().gen_range(45_000..=120_000)
}

static MENU_QUEUE: Mutex<Vec<String>> = Mutex::new(Vec::new());

type MEventFn = std::sync::Arc<dyn Fn(MenuEvent) + Send + Sync>;

pub fn run() {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(APP_NAME)
            .with_inner_size([220.0, 240.0])
            .with_decorations(false)
            .with_transparent(true)
            .with_always_on_top()
            .with_resizable(false),
        ..Default::default()
    };
    if let Err(error) = eframe::run_native(
        APP_NAME,
        options,
        Box::new(|cc| Ok(Box::new(App::new(cc)))),
    ) {
        eprintln!("Desklin: {error}");
    }
}

struct Bubble {
    text: String,
    shown_at: Instant,
}

struct App {
    paths: Paths,
    config: Config,
    entries: Vec<PetEntry>,
    selected: Option<usize>,
    pet: Pet,
    phrases: Phrases,
    canvas: Canvas,
    canvas_px: (i32, i32),
    texture: Option<egui::TextureHandle>,
    started: Instant,
    disp_w: i32,
    disp_h: i32,
    pad: i32,
    pos: Option<egui::Pos2>,
    dragging: bool,
    moved: bool,
    jumping: bool,
    jump_start: u64,
    pending_phrase: Option<String>,
    carry: i32,
    carry_at: u64,
    gaze: Option<usize>,
    waving: bool,
    wave_start: u64,
    reviewing: bool,
    review_start: u64,
    next_review_at: u64,
    hovering: bool,
    last_wave_at: u64,
    bubble: Option<Bubble>,
    settings_open: bool,
    hidden: bool,
    tray: Option<TrayIcon>,
}

fn layout(pet: &Pet, scale: f32) -> (i32, i32, i32) {
    let width = (pet.width as f32 * scale).round().max(1.0) as i32;
    let height = (pet.height as f32 * scale).round().max(1.0) as i32;
    let pad = if matches!(&pet.kind, PetKind::Sprite { .. }) {
        0
    } else {
        (height as f32 * 0.28).ceil().max(8.0) as i32
    };
    (width, height, pad)
}

fn open_path(path: &std::path::Path) {
    let _ = std::process::Command::new("open").arg(path).spawn();
}

fn menu(entries: &[PetEntry], selected: Option<usize>) -> Menu {
    let menu = Menu::new();
    let _ = menu.append(&MenuItem::with_id("show", "Показать питомца", true, None));
    let _ = menu.append(&MenuItem::with_id("hide", "Скрыть", true, None));
    let _ = menu.append(&PredefinedMenuItem::separator());
    if !entries.is_empty() {
        let items: Vec<CheckMenuItem> = entries
            .iter()
            .enumerate()
            .map(|(index, entry)| {
                CheckMenuItem::with_id(
                    format!("pet:{index}"),
                    &entry.name,
                    true,
                    selected == Some(index),
                    None,
                )
            })
            .collect();
        let refs: Vec<&dyn IsMenuItem> = items.iter().map(|item| item as &dyn IsMenuItem).collect();
        if let Ok(submenu) = Submenu::with_items("Питомец", true, &refs) {
            let _ = menu.append(&submenu);
        }
    }
    let _ = menu.append(&CheckMenuItem::with_id(
        "lock",
        "Зафиксировать (пропускать клики)",
        true,
        false,
        None,
    ));
    let _ = menu.append(&MenuItem::with_id("settings", "Настройки…", true, None));
    let _ = menu.append(&PredefinedMenuItem::separator());
    let _ = menu.append(&MenuItem::with_id("folder", "Папка питомцев", true, None));
    let _ = menu.append(&MenuItem::with_id(
        "import",
        "Импорт из Codex",
        true,
        None,
    ));
    let _ = menu.append(&MenuItem::with_id("phrases", "Фразы…", true, None));
    let _ = menu.append(&PredefinedMenuItem::separator());
    let _ = menu.append(&MenuItem::with_id("reload", "Перезапустить", true, None));
    let _ = menu.append(&MenuItem::with_id("quit", "Выход", true, None));
    menu
}

fn tray_icon(entries: &[PetEntry], selected: Option<usize>) -> Option<TrayIcon> {
    let size = 32u32;
    let mut rgba = vec![0u8; (size * size * 4) as usize];
    for y in 0..size {
        for x in 0..size {
            let dx = x as f32 - 16.0;
            let dy = y as f32 - 16.0;
            let idx = ((y * size + x) * 4) as usize;
            if dx * dx + dy * dy <= 13.0 * 13.0 {
                rgba[idx] = 244;
                rgba[idx + 1] = 166;
                rgba[idx + 2] = 94;
                rgba[idx + 3] = 255;
            }
            if (x as i32 - 11).abs() <= 1 && (y as i32 - 14).abs() <= 1 {
                rgba[idx] = 51;
                rgba[idx + 1] = 42;
                rgba[idx + 2] = 42;
                rgba[idx + 3] = 255;
            }
            if (x as i32 - 20).abs() <= 1 && (y as i32 - 14).abs() <= 1 {
                rgba[idx] = 51;
                rgba[idx + 1] = 42;
                rgba[idx + 2] = 42;
                rgba[idx + 3] = 255;
            }
        }
    }
    let icon = Icon::from_rgba(rgba, size, size).ok()?;
    MenuEvent::set_event_handler(Some(std::sync::Arc::new(|event: MenuEvent| {
        if let Ok(mut queue) = MENU_QUEUE.lock() {
            queue.push(event.id.0.clone());
        }
    }) as MEventFn));
    TrayIconBuilder::new()
        .with_menu(Box::new(menu(entries, selected)))
        .with_icon(icon)
        .with_tooltip(APP_NAME)
        .build()
        .ok()
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let paths = Paths::new().expect("папка данных");
        let config = Config::load(&paths.config_path());
        let entries = collect_entries(&paths);
        let selected = select_entry(&entries, &config);
        let pet = match selected {
            Some(index) => pet_loader::load(&entries[index])
                .unwrap_or_else(|_| Pet::procedural(ProceduralKind::Cat)),
            None => Pet::procedural(ProceduralKind::Cat),
        };
        let phrases = Phrases::load(paths.phrases_path());
        let scale = config.scale.clamp(0.5, 2.0);
        let (disp_w, disp_h, pad) = layout(&pet, scale);

        let mut fonts = egui::FontDefinitions::default();
        for path in [
            "/System/Library/Fonts/Supplemental/Arial.ttf",
            "/System/Library/Fonts/Helvetica.ttc",
        ] {
            if let Ok(bytes) = std::fs::read(path) {
                fonts.font_data.insert(
                    "system".to_owned(),
                    std::sync::Arc::new(egui::FontData::from_owned(bytes)),
                );
                fonts
                    .families
                    .entry(egui::FontFamily::Proportional)
                    .or_default()
                    .insert(0, "system".to_owned());
                break;
            }
        }
        cc.egui_ctx.set_fonts(fonts);

        let tray = tray_icon(&entries, selected);
        let app = Self {
            paths,
            config,
            entries,
            selected,
            pet,
            phrases,
            canvas: Canvas::new(disp_w.max(1), disp_h.max(1)),
            canvas_px: (disp_w.max(1), disp_h.max(1)),
            texture: None,
            started: Instant::now(),
            disp_w,
            disp_h,
            pad,
            pos: None,
            dragging: false,
            moved: false,
            jumping: false,
            jump_start: 0,
            pending_phrase: None,
            carry: 0,
            carry_at: 0,
            gaze: None,
            waving: false,
            wave_start: 0,
            reviewing: false,
            review_start: 0,
            next_review_at: 0,
            hovering: false,
            last_wave_at: 0,
            bubble: None,
            settings_open: false,
            hidden: false,
            tray,
        };
        app.apply_click_through(&cc.egui_ctx);
        app
    }

    fn now_ms(&self) -> u64 {
        self.started.elapsed().as_millis() as u64
    }

    fn save(&self) {
        self.config.save(&self.paths.config_path());
    }

    fn apply_click_through(&self, ctx: &egui::Context) {
        ctx.send_viewport_cmd(egui::ViewportCommand::MousePassthrough(
            self.config.click_through,
        ));
    }

    fn select_pet(&mut self, index: usize) {
        let Some(entry) = self.entries.get(index).cloned() else {
            return;
        };
        let Ok(pet) = pet_loader::load(&entry) else {
            return;
        };
        self.pet = pet;
        self.selected = Some(index);
        self.config.pet = Some(entry.id.clone());
        self.jumping = false;
        self.carry = 0;
        self.gaze = None;
        let (w, h, pad) = layout(&self.pet, self.config.scale);
        self.disp_w = w;
        self.disp_h = h;
        self.pad = pad;
        self.pos = None;
        self.save();
    }

    fn relayout(&mut self) {
        let (w, h, pad) = layout(&self.pet, self.config.scale);
        self.disp_w = w;
        self.disp_h = h;
        self.pad = pad;
        self.pos = None;
        self.save();
    }

    fn jump(&mut self) {
        if !self.config.allow_jump {
            return;
        }
        self.jumping = true;
        self.jump_start = self.now_ms();
        self.waving = false;
        self.reviewing = false;
        self.gaze = None;
    }

    fn start_wave(&mut self) {
        let now = self.now_ms();
        if self.dragging
            || self.jumping
            || !self.config.allow_wave
            || !self.pet.supports_wave()
            || now.saturating_sub(self.last_wave_at) < WAVE_COOLDOWN_MS
        {
            return;
        }
        self.last_wave_at = now;
        self.waving = true;
        self.wave_start = now;
        self.gaze = None;
    }

    fn start_review(&mut self) {
        let now = self.now_ms();
        self.reviewing = true;
        self.review_start = now;
        self.next_review_at = now + self.pet.review_duration_ms() + review_delay_ms();
        self.gaze = None;
    }

    fn say(&mut self) {
        let text = self.phrases.pick();
        if text.trim().is_empty() {
            return;
        }
        self.pending_phrase = Some(text);
        self.flush_phrase();
    }

    fn flush_phrase(&mut self) {
        if self.jumping {
            return;
        }
        let Some(text) = self.pending_phrase.take() else {
            return;
        };
        self.bubble = Some(Bubble {
            text,
            shown_at: Instant::now(),
        });
    }

    fn bubble_anchor(&self) -> f32 {
        self.pad as f32 + self.pet.idle_top as f32 * self.config.scale
    }

    fn handle_menu(&mut self, ctx: &egui::Context) {
        let events: Vec<String> = MENU_QUEUE
            .lock()
            .map(|mut queue| queue.drain(..).collect())
            .unwrap_or_default();
        for id in events {
            match id.as_str() {
                "show" => {
                    self.hidden = false;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                }
                "hide" => {
                    self.hidden = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
                }
                "lock" => {
                    self.config.click_through = !self.config.click_through;
                    self.apply_click_through(ctx);
                    self.save();
                }
                "settings" => self.settings_open = true,
                "folder" => open_path(&self.paths.pets_dir()),
                "phrases" => open_path(&self.paths.phrases_path()),
                "import" => {
                    let mut added = 0;
                    for dir in pet_loader::find_codex_pets() {
                        if pet_loader::import_dir(&dir, &self.paths.pets_dir()).is_ok() {
                            added += 1;
                        }
                    }
                    self.entries = collect_entries(&self.paths);
                    self.bubble = Some(Bubble {
                        text: format!("Добавлено питомцев: {added}"),
                        shown_at: Instant::now(),
                    });
                }
                "reload" => {
                    self.entries = collect_entries(&self.paths);
                    self.selected = select_entry(&self.entries, &self.config);
                    if let Some(index) = self.selected {
                        self.select_pet(index);
                    }
                }
                "quit" => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
                other => {
                    if let Some(rest) = other.strip_prefix("pet:") {
                        if let Ok(index) = rest.parse::<usize>() {
                            self.select_pet(index);
                        }
                    }
                }
            }
        }
    }

    fn tick(&mut self) {
        let now = self.now_ms();
        let jump_ms = (self.pet.jump_duration_ms() as f32
            / self.config.effective_animation_speed())
        .round() as u64;
        if self.jumping && now.saturating_sub(self.jump_start) >= jump_ms {
            self.jumping = false;
            self.flush_phrase();
        }
        let wave_ms = (self.pet.wave_duration_ms() as f32
            / self.config.effective_animation_speed())
        .round() as u64;
        if self.waving && now.saturating_sub(self.wave_start) >= wave_ms {
            self.waving = false;
        }
        let review_ms = (self.pet.review_duration_ms() as f32
            / self.config.effective_animation_speed())
        .round() as u64;
        if self.reviewing && now.saturating_sub(self.review_start) >= review_ms {
            self.reviewing = false;
            self.next_review_at = now + review_delay_ms();
        }
        if self.next_review_at == 0 {
            self.next_review_at = now + review_delay_ms();
        } else if !self.reviewing
            && !self.jumping
            && !self.dragging
            && !self.waving
            && !self.hidden
            && !self.hovering
            && self.config.allow_review
            && self.pet.supports_review()
            && now >= self.next_review_at
        {
            self.start_review();
        }
        if !self.dragging || now.saturating_sub(self.carry_at) > 150 {
            self.carry = 0;
        }
        self.gaze = if !self.jumping
            && !self.dragging
            && !self.waving
            && !self.reviewing
            && self.config.follow_cursor
            && self.pet.supports_gaze()
        {
            self.gaze_target()
        } else {
            None
        };
        if let Some(bubble) = &self.bubble {
            if bubble.shown_at.elapsed() >= Duration::from_millis(BUBBLE_MS) {
                self.bubble = None;
            }
        }
    }

    fn gaze_target(&self) -> Option<usize> {
        let (mx, my) = cursor_point()?;
        let center_x = self.pos.map(|p| p.x).unwrap_or(0.0) + self.disp_w as f32 / 2.0;
        let center_y = self.pos.map(|p| p.y).unwrap_or(0.0) + self.disp_h as f32 * 0.4;
        let dx = mx - center_x;
        let dy = my - center_y;
        if dx * dx + dy * dy > 350.0 * 350.0 {
            return None;
        }
        let angle = dx.atan2(-dy);
        let turned = if angle < 0.0 {
            angle + std::f32::consts::TAU
        } else {
            angle
        };
        let step = std::f32::consts::TAU / 16.0;
        Some(((turned / step).round() as usize) % 16)
    }

    fn render(&mut self, ppp: f32) {
        let px_w = ((self.disp_w as f32) * ppp).round().max(1.0) as i32;
        let px_h = ((self.disp_h as f32) * ppp).round().max(1.0) as i32;
        if self.canvas.width != px_w || self.canvas.height != px_h {
            self.canvas.resize(px_w, px_h);
            self.canvas_px = (px_w, px_h);
        }
        self.canvas.clear();
        let ctx = DrawCtx {
            now: self.now_ms(),
            speed: self.config.effective_animation_speed(),
            jumping: self.jumping,
            jump_start: self.jump_start,
            waving: self.waving,
            wave_start: self.wave_start,
            reviewing: self.reviewing,
            review_start: self.review_start,
            carry: self.carry,
            gaze: self.gaze,
            disp_w: px_w,
            disp_h: px_h,
            pad: (self.pad as f32 * ppp).round() as i32,
        };
        pet::draw(&self.pet, &mut self.canvas, &ctx);
    }

    fn texture(&mut self, ctx: &egui::Context) -> Option<egui::TextureHandle> {
        let (w, h) = self.canvas_px;
        if w <= 0 || h <= 0 {
            return None;
        }
        let mut bytes = Vec::with_capacity((w * h * 4) as usize);
        for px in self.canvas.pixels.chunks_exact(4) {
            let a = px[3] as u16;
            bytes.push(((px[0] as u16 * a) / 255) as u8);
            bytes.push(((px[1] as u16 * a) / 255) as u8);
            bytes.push(((px[2] as u16 * a) / 255) as u8);
            bytes.push(px[3]);
        }
        let image = egui::ColorImage::from_rgba_premultiplied([w as usize, h as usize], &bytes);
        if let Some(handle) = &mut self.texture {
            if handle.size() == [w as usize, h as usize] {
                handle.set(image, egui::TextureOptions::NEAREST);
                return Some(handle.clone());
            }
        }
        let handle = ctx.load_texture("pet", image, egui::TextureOptions::NEAREST);
        self.texture = Some(handle.clone());
        Some(handle)
    }

    fn pet_window(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let ppp = ctx.pixels_per_point();
        self.render(ppp);
        let Some(texture) = self.texture(&ctx) else {
            return;
        };
        let size = egui::vec2(self.disp_w as f32, self.disp_h as f32);
        if self.pos.is_none() {
            let monitor = ctx
                .input(|i| i.viewport().monitor_size)
                .unwrap_or(egui::vec2(1440.0, 900.0));
            let x = (monitor.x - size.x - 24.0).max(0.0);
            let y = (monitor.y - size.y - 24.0).max(0.0);
            let pos = egui::pos2(x, y);
            self.pos = Some(pos);
            ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(pos));
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(size));
        } else if let Some(rect) = ctx.input(|i| i.viewport().outer_rect) {
            self.pos = Some(rect.min);
        }

        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ui, |ui| {
                let rect = egui::Rect::from_min_size(ui.max_rect().min, size);
                ui.painter().image(
                    texture.id(),
                    rect,
                    egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                    egui::Color32::WHITE,
                );
            });

        self.handle_pointer(&ctx);
    }

    fn handle_pointer(&mut self, ctx: &egui::Context) {
        let (pressed, down, released, delta) = ctx.input(|i| {
            (
                i.pointer.primary_pressed(),
                i.pointer.primary_down(),
                i.pointer.primary_released(),
                i.pointer.delta(),
            )
        });
        if self.config.click_through {
            self.hovering = false;
            return;
        }
        let hovered = ctx.input(|i| i.pointer.hover_pos().is_some());
        if hovered && !self.hovering {
            self.hovering = true;
            self.start_wave();
        } else if !hovered {
            self.hovering = false;
        }
        if pressed {
            self.dragging = false;
            self.moved = false;
        }
        if down && !pressed && delta != egui::Vec2::ZERO {
            if !self.moved && delta.length() > 1.0 {
                self.dragging = true;
            }
            if self.dragging {
                self.moved = true;
                if let Some(pos) = self.pos {
                    let next = pos + delta;
                    self.pos = Some(next);
                    ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(next));
                }
                if delta.x.abs() > 0.4 {
                    self.carry = if delta.x > 0.0 { 1 } else { -1 };
                    self.carry_at = self.now_ms();
                }
            }
        }
        if released {
            if self.dragging || self.moved {
                self.dragging = false;
                self.moved = false;
                self.carry = 0;
                self.save();
            } else {
                self.jump();
                self.say();
            }
        }
    }

    fn show_bubble(&mut self, ctx: &egui::Context) {
        let Some(bubble) = &self.bubble else {
            return;
        };
        let elapsed = bubble.shown_at.elapsed().as_millis() as u64;
        let alpha = if elapsed < 160 {
            elapsed as f32 / 160.0
        } else if elapsed + 350 > BUBBLE_MS {
            ((BUBBLE_MS - elapsed) as f32 / 350.0).clamp(0.0, 1.0)
        } else {
            1.0
        };
        let font = egui::FontId::proportional(15.0);
        let color = egui::Color32::from_rgba_unmultiplied(38, 41, 48, (255.0 * alpha) as u8);
        let galley = ctx.fonts_mut(|f| f.layout(bubble.text.clone(), font.clone(), color, 240.0));
        let pad = egui::vec2(15.0, 10.0);
        let body = galley.size() + pad * 2.0;
        let tail = 10.0;
        let width = body.x.max(64.0);
        let height = body.y + tail;
        let head = self.pos.map(|p| p.y + self.bubble_anchor()).unwrap_or(0.0);
        let x = self
            .pos
            .map(|p| p.x + self.disp_w as f32 / 2.0 - width / 2.0)
            .unwrap_or(0.0);
        let monitor = ctx
            .input(|i| i.viewport().monitor_size)
            .unwrap_or(egui::vec2(1440.0, 900.0));
        let x = x.clamp(4.0, (monitor.x - width - 4.0).max(4.0));
        let y = (head - height - 2.0).max(4.0);

        let builder = egui::ViewportBuilder::default()
            .with_inner_size([width, height])
            .with_position([x, y])
            .with_decorations(false)
            .with_transparent(true)
            .with_always_on_top()
            .with_resizable(false)
            .with_mouse_passthrough(true)
            .with_taskbar(false);
        let fill = egui::Color32::from_rgba_unmultiplied(255, 255, 255, (245.0 * alpha) as u8);
        let border = egui::Color32::from_rgba_unmultiplied(216, 219, 226, (255.0 * alpha) as u8);
        let id = egui::ViewportId::from_hash_of("desklin-bubble");
        ctx.show_viewport_immediate(id, builder, |ui, _class| {
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE)
                .show(ui, |ui| {
                    let rect = ui.max_rect();
                    let body_rect = egui::Rect::from_min_size(rect.min, egui::vec2(rect.width(), rect.height() - tail));
                    ui.painter().rect_filled(body_rect, 13.0, fill);
                    ui.painter().rect_stroke(
                        body_rect,
                        13.0,
                        egui::Stroke::new(1.0, border),
                        egui::StrokeKind::Inside,
                    );
                    let cx = rect.center().x;
                    let points = vec![
                        egui::pos2(cx - 9.0, body_rect.bottom() - 1.0),
                        egui::pos2(cx + 9.0, body_rect.bottom() - 1.0),
                        egui::pos2(cx, rect.bottom()),
                    ];
                    ui.painter().add(egui::Shape::convex_polygon(
                        points,
                        fill,
                        egui::Stroke::NONE,
                    ));
                    ui.painter().galley(body_rect.min + pad, galley.clone(), color);
                });
        });
        ctx.request_repaint_after(Duration::from_millis(33));
    }

    fn show_settings(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let builder = egui::ViewportBuilder::default()
            .with_title("Desklin — настройки")
            .with_inner_size([440.0, 420.0])
            .with_resizable(false);
        let id = egui::ViewportId::from_hash_of("desklin-settings");
        let mut close = false;
        let mut scale_changed = false;
        let mut select: Option<usize> = None;
        let mut open_phrases = false;
        let mut reset_phrases = false;
        let mut open_folder = false;
        let mut import = false;

        ctx.show_viewport_immediate(id, builder, |ui, _class| {
            egui::CentralPanel::default().show(ui, |ui| {
                ui.heading("Desklin");
                ui.add_space(8.0);
                ui.label("Масштаб");
                if ui
                    .add(egui::Slider::new(&mut self.config.scale, 0.5..=2.0).step_by(0.1))
                    .changed()
                {
                    scale_changed = true;
                }
                ui.add_space(8.0);
                ui.label("Питомец");
                egui::ComboBox::from_id_salt("pet")
                    .selected_text(
                        self.selected
                            .and_then(|index| self.entries.get(index))
                            .map(|entry| entry.name.clone())
                            .unwrap_or_else(|| "Кот".to_string()),
                    )
                    .show_ui(ui, |ui| {
                        for (index, entry) in self.entries.iter().enumerate() {
                            if ui
                                .selectable_label(self.selected == Some(index), &entry.name)
                                .clicked()
                            {
                                select = Some(index);
                            }
                        }
                    });
                ui.add_space(12.0);
                if ui
                    .checkbox(&mut self.config.follow_cursor, "Следить за курсором")
                    .changed()
                {
                    self.save();
                }
                if ui
                    .checkbox(&mut self.config.click_through, "Пропускать клики")
                    .changed()
                {
                    self.apply_click_through(&ctx);
                    self.save();
                }
                ui.add_space(8.0);
                if ui
                    .checkbox(&mut self.config.allow_jump, "Прыжок по клику")
                    .changed()
                {
                    self.save();
                }
                if ui
                    .checkbox(&mut self.config.allow_wave, "Махать при наведении")
                    .changed()
                {
                    if !self.config.allow_wave {
                        self.waving = false;
                    }
                    self.save();
                }
                if ui
                    .checkbox(&mut self.config.allow_review, "Иногда показывать review")
                    .changed()
                {
                    if !self.config.allow_review {
                        self.reviewing = false;
                    }
                    self.save();
                }
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    if ui.button("Открыть фразы").clicked() {
                        open_phrases = true;
                    }
                    if ui.button("Сбросить фразы").clicked() {
                        reset_phrases = true;
                    }
                });
                ui.horizontal(|ui| {
                    if ui.button("Папка питомцев").clicked() {
                        open_folder = true;
                    }
                    if ui.button("Импорт из Codex").clicked() {
                        import = true;
                    }
                });
                ui.add_space(16.0);
                if ui.button("Закрыть").clicked() {
                    close = true;
                }
            });
        });

        if scale_changed {
            self.relayout();
        }
        if let Some(index) = select {
            self.select_pet(index);
        }
        if open_phrases {
            open_path(&self.paths.phrases_path());
        }
        if reset_phrases {
            self.phrases.reset();
            let _ = self.phrases.save();
        }
        if open_folder {
            open_path(&self.paths.pets_dir());
        }
        if import {
            let mut added = 0;
            for dir in pet_loader::find_codex_pets() {
                if pet_loader::import_dir(&dir, &self.paths.pets_dir()).is_ok() {
                    added += 1;
                }
            }
            self.entries = collect_entries(&self.paths);
            self.bubble = Some(Bubble {
                text: format!("Добавлено питомцев: {added}"),
                shown_at: Instant::now(),
            });
        }
        if close {
            self.settings_open = false;
        }
    }
}

impl eframe::App for App {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.handle_menu(&ctx);
        self.tick();
        self.pet_window(ui);
        self.show_bubble(&ctx);
        if self.settings_open {
            self.show_settings(ui);
        }
        let active = self.jumping || self.dragging || self.bubble.is_some();
        ctx.request_repaint_after(Duration::from_millis(if active { 33 } else { 110 }));
    }
}

fn collect_entries(paths: &Paths) -> Vec<PetEntry> {
    let mut entries = pet_loader::builtin_entries();
    entries.extend(pet_loader::scan(&paths.pets_dir()));
    entries
}

fn select_entry(entries: &[PetEntry], config: &Config) -> Option<usize> {
    config
        .pet
        .as_deref()
        .and_then(|id| entries.iter().position(|entry| entry.id == id))
        .or_else(|| entries.iter().position(|entry| !entry.is_builtin()))
        .or(Some(0))
}

fn cursor_point() -> Option<(f32, f32)> {
    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSEvent, NSScreen};
    let mtm = MainThreadMarker::new()?;
    let point = NSEvent::mouseLocation();
    let height = NSScreen::mainScreen(mtm).map(|screen| screen.frame().size.height)?;
    Some((point.x as f32, (height - point.y) as f32))
}
