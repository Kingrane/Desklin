use std::path::{Path, PathBuf};
use std::ptr;
use std::sync::atomic::{AtomicPtr, Ordering};
use std::time::Instant;

use windows_sys::Win32::Foundation::{
    CloseHandle, ERROR_FILE_NOT_FOUND, ERROR_SUCCESS, HANDLE, HWND, LPARAM, LRESULT, POINT,
    WPARAM,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Registry::{
    RegCloseKey, RegDeleteValueW, RegGetValueW, RegOpenKeyExW, RegSetValueExW, HKEY,
    HKEY_CURRENT_USER, KEY_SET_VALUE, REG_SZ, RRF_RT_REG_SZ,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    ReleaseCapture, SetCapture, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT,
};
use windows_sys::Win32::UI::Shell::{DragAcceptFiles, HDROP};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW,
    GetWindowLongPtrW, KillTimer, LoadCursorW, PostQuitMessage, RegisterClassW,
    PostMessageW, SetWindowLongPtrW, SetTimer, SetWindowPos, ShowWindow, TranslateMessage,
    GWL_EXSTYLE, HWND_TOPMOST, IDC_ARROW, MSG, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE,
    SWP_NOSIZE,
    SWP_NOZORDER, SWP_SHOWWINDOW, SW_HIDE, SW_SHOWNOACTIVATE, WM_APP, WM_CAPTURECHANGED,
    WM_CONTEXTMENU, WM_DESTROY, WM_DISPLAYCHANGE, WM_DROPFILES, WM_LBUTTONDBLCLK,
    WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_RBUTTONUP, WM_TIMER,
    WNDCLASSW, WS_EX_LAYERED, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};

const WM_MOUSELEAVE: u32 = 0x02A3;
const WAVE_COOLDOWN_MS: u64 = 1_500;

use crate::bubble::Bubble;
use crate::config::{Config, Paths};
use crate::pet::{self, DrawCtx, Pet, PetKind, ProceduralKind};
use crate::pet_loader::{self, PetEntry};
use crate::phrases::Phrases;
use crate::renderer::{Canvas, Layered};
use crate::tray::{self, Tray};
use crate::win;

const PET_CLASS: &str = "DesklinMain";
const TIMER_ANIM: usize = 1;
const IDLE_INTERVAL: u32 = 100;
const ACTIVE_INTERVAL: u32 = 33;
const AUTOSTART_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const AUTOSTART_VALUE: &str = "Desklin";
const LEGACY_AUTOSTART_VALUE: &str = "DeskPet";
const WM_ALREADY_RUNNING: u32 = WM_APP + 2;

static APP: AtomicPtr<App> = AtomicPtr::new(ptr::null_mut());

struct SingleInstance(HANDLE);

impl Drop for SingleInstance {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}

pub fn with_app<T>(f: impl FnOnce(&mut App) -> T) -> Option<T> {
    let ptr = APP.load(Ordering::Acquire);
    if ptr.is_null() {
        return None;
    }
    Some(f(unsafe { &mut *ptr }))
}

struct Press {
    origin: POINT,
    win_x: i32,
    win_y: i32,
    dragging: bool,
}

pub struct App {
    pub hwnd: HWND,
    pub bubble: Bubble,
    pub settings: HWND,
    layered: Layered,
    canvas: Canvas,
    pet: Pet,
    entries: Vec<PetEntry>,
    selected: Option<usize>,
    config: Config,
    paths: Paths,
    instance: Option<SingleInstance>,
    phrases: Phrases,
    tray: Tray,
    start: Instant,
    x: i32,
    y: i32,
    disp_w: i32,
    disp_h: i32,
    pad: i32,
    press: Option<Press>,
    dragging: bool,
    hidden: bool,
    jumping: bool,
    jump_start: u64,
    waving: bool,
    wave_start: u64,
    reviewing: bool,
    review_start: u64,
    next_review_at: u64,
    hovering: bool,
    last_wave_at: u64,
    pending_phrase: Option<String>,
    carry: i32,
    carry_at: u64,
    gaze: Option<usize>,
    timer_interval: u32,
}

pub fn run() -> Result<(), String> {
    let paths = Paths::new()?;
    let config = Config::load(&paths.config_path());
    let single_instance = if config.single_instance {
        match unsafe { win::acquire_single_instance()? } {
            Some(handle) => Some(SingleInstance(handle)),
            None => {
                let existing = unsafe { win::find_window(PET_CLASS) };
                if !existing.is_null() {
                    unsafe {
                        PostMessageW(existing, WM_ALREADY_RUNNING, 0, 0);
                    }
                }
                return Ok(());
            }
        }
    } else {
        None
    };

    unsafe {
        let hinst = GetModuleHandleW(ptr::null());
        if hinst.is_null() {
            return Err("Не удалось получить HINSTANCE".to_string());
        }

        let class_name = win::wide(PET_CLASS);
        let wc = WNDCLASSW {
            style: 0,
            lpfnWndProc: Some(pet_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinst,
            hIcon: win::app_icon(),
            hCursor: LoadCursorW(ptr::null_mut(), IDC_ARROW),
            hbrBackground: ptr::null_mut(),
            lpszMenuName: ptr::null(),
            lpszClassName: class_name.as_ptr(),
        };
        RegisterClassW(&wc);

        let title = win::wide(crate::config::APP_NAME);
        let hwnd = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            class_name.as_ptr(),
            title.as_ptr(),
            WS_POPUP,
            0,
            0,
            1,
            1,
            ptr::null_mut(),
            ptr::null_mut(),
            hinst,
            ptr::null(),
        );
        if hwnd.is_null() {
            return Err("Не удалось создать окно питомца".to_string());
        }
        DragAcceptFiles(hwnd, 1);

        let app = match App::new(hwnd, paths, config, single_instance) {
            Ok(app) => app,
            Err(error) => {
                DestroyWindow(hwnd);
                return Err(error);
            }
        };
        let app_ptr = Box::into_raw(Box::new(app));
        APP.store(app_ptr, Ordering::Release);

        let result = with_app(|app| app.initial_show())
            .unwrap_or_else(|| Err("Приложение не инициализировано".to_string()));
        if let Err(error) = result {
            let app_ptr = APP.swap(ptr::null_mut(), Ordering::AcqRel);
            if !app_ptr.is_null() {
                drop(Box::from_raw(app_ptr));
            }
            DestroyWindow(hwnd);
            return Err(error);
        }

        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        let app_ptr = APP.swap(ptr::null_mut(), Ordering::AcqRel);
        if !app_ptr.is_null() {
            let mut app = Box::from_raw(app_ptr);
            app.shutdown();
        }
    }

    Ok(())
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

fn collect_entries(pets_dir: &Path) -> Vec<PetEntry> {
    let mut entries = pet_loader::builtin_entries();
    entries.extend(pet_loader::scan(pets_dir));
    entries
}

impl App {
    fn new(
        hwnd: HWND,
        paths: Paths,
        mut config: Config,
        instance: Option<SingleInstance>,
    ) -> Result<Self, String> {
        std::fs::create_dir_all(paths.pets_dir())
            .map_err(|error| format!("Не создаётся папка pets: {error}"))?;
        let phrases = Phrases::load(paths.phrases_path());
        let entries = collect_entries(&paths.pets_dir());

        let selected = config
            .pet
            .as_deref()
            .and_then(|id| entries.iter().position(|entry| entry.id == id))
            .or_else(|| entries.iter().position(|entry| !entry.is_builtin()))
            .or(Some(0));

        let pet = match selected {
            Some(index) => pet_loader::load(&entries[index])
                .unwrap_or_else(|_| Pet::procedural(ProceduralKind::Cat)),
            None => Pet::procedural(ProceduralKind::Cat),
        };
        if let Some(index) = selected {
            config.pet = Some(entries[index].id.clone());
        }

        let scale = config.scale.clamp(0.5, 2.0);
        config.scale = scale;
        let (disp_w, disp_h, pad) = layout(&pet, scale);
        let legacy_h = (pet.original_height() as f32 * scale).round() as i32;
        let legacy_pad = (legacy_h as f32 * 0.28).ceil().max(8.0) as i32;
        let legacy_window_h = legacy_h + legacy_pad;
        let bottom_inset = (pet.idle_bottom as f32 * scale).round() as i32;
        let canvas = Canvas::new(disp_w, disp_h + pad);
        let layered = Layered::new(hwnd, disp_w, disp_h + pad)?;
        let bubble = Bubble::new()?;
        let tray = Tray::new(hwnd);

        let window_h = disp_h + pad;
        let (x, y) = match (config.x, config.y) {
            (Some(x), Some(y))
                if unsafe { win::is_position_visible(x, y, disp_w, window_h) } =>
            {
                unsafe {
                    win::place_window(x, y, disp_w, window_h, legacy_window_h, bottom_inset)
                }
            }
            _ => {
                let (x, y) = unsafe { win::primary_bottom_right(disp_w, window_h) };
                unsafe {
                    win::clamp_to_work_area_with_bottom(
                        x,
                        y + bottom_inset,
                        disp_w,
                        window_h,
                        bottom_inset,
                    )
                }
            }
        };

        Ok(Self {
            hwnd,
            bubble,
            settings: ptr::null_mut(),
            layered,
            canvas,
            pet,
            entries,
            selected,
            config,
            paths,
            instance,
            phrases,
            tray,
            start: Instant::now(),
            x,
            y,
            disp_w,
            disp_h,
            pad,
            press: None,
            dragging: false,
            hidden: false,
            jumping: false,
            jump_start: 0,
            waving: false,
            wave_start: 0,
            reviewing: false,
            review_start: 0,
            next_review_at: 0,
            hovering: false,
            last_wave_at: 0,
            pending_phrase: None,
            carry: 0,
            carry_at: 0,
            gaze: None,
            timer_interval: IDLE_INTERVAL,
        })
    }

    fn initial_show(&mut self) -> Result<(), String> {
        self.render();
        let width = self.canvas.width;
        let height = self.canvas.height;
        let shown = unsafe {
            SetWindowPos(
                self.hwnd,
                HWND_TOPMOST,
                self.x,
                self.y,
                width,
                height,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            )
        };
        if shown == 0 {
            return Err("Не удалось показать окно питомца".to_string());
        }
        self.apply_click_through_style();
        unsafe {
            SetTimer(self.hwnd, TIMER_ANIM, self.timer_interval, None);
        }
        self.tray
            .set_tip(&format!("{} — {}", crate::config::APP_NAME, self.pet.name));
        self.save_config();
        Ok(())
    }

    pub fn now_ms(&self) -> u64 {
        self.start.elapsed().as_millis() as u64
    }

    fn render(&mut self) {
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
            disp_w: self.disp_w,
            disp_h: self.disp_h,
            pad: self.pad,
        };
        pet::draw(&self.pet, &mut self.canvas, &ctx);
        self.layered.present(&self.canvas, 1.0);
    }

    fn apply_layout(&mut self) {
        let (width, height, pad) = layout(&self.pet, self.config.scale);
        let old_w = self.canvas.width;
        let old_h = self.canvas.height;
        if width == self.disp_w && height == self.disp_h && pad == self.pad {
            return;
        }
        let center_x = self.x + old_w / 2;
        let bottom = self.y + old_h;
        self.disp_w = width;
        self.disp_h = height;
        self.pad = pad;
        self.canvas.resize(width, height + pad);
        self.x = center_x - width / 2;
        self.y = bottom - (height + pad);
        let (x, y) = unsafe { win::clamp_to_work_area(self.x, self.y, width, height + pad) };
        self.x = x;
        self.y = y;
        unsafe {
            SetWindowPos(
                self.hwnd,
                HWND_TOPMOST,
                x,
                y,
                width,
                height + pad,
                SWP_NOACTIVATE,
            );
        }
    }

    fn raise_pet(&self) {
        unsafe {
            SetWindowPos(
                self.hwnd,
                HWND_TOPMOST,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
        }
    }

    fn bubble_anchor_top(&self) -> i32 {
        self.pad + (self.pet.idle_top as f32 * self.config.scale).round() as i32
    }

    fn move_to(&mut self, x: i32, y: i32) {
        self.x = x;
        self.y = y;
        unsafe {
            SetWindowPos(
                self.hwnd,
                HWND_TOPMOST,
                x,
                y,
                0,
                0,
                SWP_NOSIZE | SWP_NOACTIVATE,
            );
        }
        if self.bubble.is_visible() {
            let mut pet_rect = unsafe { win::window_rect(self.hwnd) };
            pet_rect.top += self.bubble_anchor_top();
            let work = unsafe { win::work_area(self.hwnd) };
            self.bubble.reposition(pet_rect, work);
            self.raise_pet();
        }
    }

    fn apply_click_through_style(&mut self) {
        let ex = unsafe { GetWindowLongPtrW(self.hwnd, GWL_EXSTYLE) } as u32;
        let ex = if self.config.click_through {
            ex | WS_EX_TRANSPARENT
        } else {
            ex & !WS_EX_TRANSPARENT
        };
        unsafe {
            SetWindowLongPtrW(self.hwnd, GWL_EXSTYLE, ex as isize);
            SetWindowPos(
                self.hwnd,
                HWND_TOPMOST,
                0,
                0,
                0,
                0,
                SWP_FRAMECHANGED
                    | SWP_NOACTIVATE
                    | SWP_NOMOVE
                    | SWP_NOSIZE
                    | SWP_NOZORDER,
            );
        }
    }

    pub fn return_to_screen(&mut self) {
        if self.hidden {
            self.show_pet();
        }
        let (x, y) = unsafe { win::primary_center(self.canvas.width, self.canvas.height) };
        self.move_to(x, y);
        self.save_config();
        self.jump();
    }

    pub fn on_display_change(&mut self) {
        self.bubble.hide();
        let width = self.canvas.width;
        let height = self.canvas.height;
        if !unsafe { win::is_position_visible(self.x, self.y, width, height) } {
            let (x, y) = unsafe { win::primary_bottom_right(width, height) };
            self.move_to(x, y);
            self.save_config();
        }
    }

    pub fn select_pet(&mut self, index: usize) -> Result<(), String> {
        let entry = self
            .entries
            .get(index)
            .cloned()
            .ok_or_else(|| "Питомец не найден".to_string())?;
        let pet = pet_loader::load(&entry)?;
        self.pet = pet;
        self.selected = Some(index);
        self.config.pet = Some(entry.id.clone());
        self.jumping = false;
        self.gaze = None;
        self.apply_layout();
        self.render();
        self.save_config();
        self.tray
            .set_tip(&format!("{} — {}", crate::config::APP_NAME, entry.name));
        Ok(())
    }

    pub fn reload(&mut self) -> Result<(), String> {
        let keep = self
            .selected
            .and_then(|index| self.entries.get(index))
            .map(|entry| entry.id.clone())
            .or_else(|| self.config.pet.clone());

        let entries = collect_entries(&self.paths.pets_dir());
        let index = keep
            .as_deref()
            .and_then(|id| entries.iter().position(|entry| entry.id == id))
            .or_else(|| entries.iter().position(|entry| !entry.is_builtin()))
            .unwrap_or(0);
        let entry = entries[index].clone();
        let loaded = pet_loader::load(&entry);
        self.entries = entries;

        match loaded {
            Ok(pet) => {
                self.pet = pet;
                self.selected = Some(index);
                self.config.pet = Some(entry.id.clone());
            }
            Err(error) => {
                self.pet = Pet::procedural(ProceduralKind::Cat);
                self.selected = Some(0);
                self.config.pet = self.entries.first().map(|entry| entry.id.clone());
                self.apply_layout();
                self.render();
                self.save_config();
                return Err(error);
            }
        }

        self.jumping = false;
        self.gaze = None;
        self.apply_layout();
        self.render();
        self.save_config();
        self.tray
            .set_tip(&format!("{} — {}", crate::config::APP_NAME, entry.name));
        Ok(())
    }

    pub fn import_path(&mut self, source: &Path) -> Result<String, String> {
        let id = pet_loader::import_any(source, &self.paths.pets_dir())?;
        self.entries = collect_entries(&self.paths.pets_dir());
        let index = self
            .entries
            .iter()
            .position(|entry| entry.id == id)
            .ok_or_else(|| "Импортированный питомец не найден".to_string())?;
        self.select_pet(index)?;
        Ok(id)
    }

    pub fn announce(&mut self, text: &str) {
        if text.trim().is_empty() {
            return;
        }
        self.pending_phrase = Some(text.to_string());
        self.flush_phrase();
    }

    pub fn set_scale(&mut self, scale: f32) {
        let scale = scale.clamp(0.5, 2.0);
        if (self.config.scale - scale).abs() < 0.0005 {
            return;
        }
        self.config.scale = scale;
        self.apply_layout();
        self.render();
        self.save_config();
    }

    pub fn animation_speed(&self) -> f32 {
        self.config.animation_speed
    }

    pub fn set_animation_speed(&mut self, speed: f32) {
        let speed = speed.clamp(0.5, 2.0);
        if (self.config.animation_speed - speed).abs() < 0.0005 {
            return;
        }
        self.config.animation_speed = speed;
        self.render();
        self.save_config();
    }

    pub fn click_through(&self) -> bool {
        self.config.click_through
    }

    pub fn set_click_through(&mut self, enabled: bool) {
        if self.config.click_through == enabled {
            return;
        }
        self.config.click_through = enabled;
        if enabled {
            if self.press.take().is_some() {
                self.dragging = false;
                unsafe {
                    ReleaseCapture();
                }
                self.refresh_timer();
            }
        }
        self.apply_click_through_style();
        self.save_config();
    }

    pub fn single_instance(&self) -> bool {
        self.config.single_instance
    }

    pub fn set_single_instance(&mut self, enabled: bool) -> Result<(), String> {
        if self.config.single_instance == enabled {
            return Ok(());
        }
        if enabled && self.instance.is_none() {
            match unsafe { win::acquire_single_instance()? } {
                Some(handle) => self.instance = Some(SingleInstance(handle)),
                None => {
                    return Err(format!(
                        "Уже запущен другой экземпляр {}.",
                        crate::config::APP_NAME
                    ));
                }
            }
        }
        if !enabled {
            self.instance = None;
        }
        self.config.single_instance = enabled;
        self.save_config();
        Ok(())
    }

    pub fn hidden(&self) -> bool {
        self.hidden
    }

    pub fn hide_pet(&mut self) {
        if self.hidden {
            return;
        }
        self.hidden = true;
        self.bubble.hide();
        self.press = None;
        self.dragging = false;
        unsafe {
            KillTimer(self.hwnd, TIMER_ANIM);
            ShowWindow(self.hwnd, SW_HIDE);
        }
    }

    pub fn show_pet(&mut self) {
        if !self.hidden {
            return;
        }
        self.hidden = false;
        unsafe {
            ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
            SetTimer(self.hwnd, TIMER_ANIM, self.timer_interval, None);
        }
        self.render();
    }

    pub fn notify_already_running(&mut self) {
        if self.hidden {
            self.show_pet();
        }
        self.jump();
        self.announce("Я уже тут!");
    }

    pub fn set_follow_cursor(&mut self, follow: bool) {
        if self.config.follow_cursor == follow {
            return;
        }
        self.config.follow_cursor = follow;
        if !follow {
            self.gaze = None;
        }
        self.save_config();
    }

    pub fn allow_jump(&self) -> bool {
        self.config.allow_jump
    }

    pub fn allow_wave(&self) -> bool {
        self.config.allow_wave
    }

    pub fn allow_review(&self) -> bool {
        self.config.allow_review
    }

    pub fn set_allow_jump(&mut self, allow: bool) {
        if self.config.allow_jump == allow {
            return;
        }
        self.config.allow_jump = allow;
        self.save_config();
    }

    pub fn set_allow_wave(&mut self, allow: bool) {
        if self.config.allow_wave == allow {
            return;
        }
        self.config.allow_wave = allow;
        if !allow {
            self.waving = false;
        }
        self.save_config();
        self.render();
    }

    pub fn set_allow_review(&mut self, allow: bool) {
        if self.config.allow_review == allow {
            return;
        }
        self.config.allow_review = allow;
        if !allow {
            self.reviewing = false;
        }
        self.save_config();
        self.render();
    }

    pub fn pet_names(&self) -> Vec<String> {
        self.entries.iter().map(|entry| entry.name.clone()).collect()
    }

    pub fn pet_menu_names(&self) -> Vec<String> {
        self.pet_names()
    }

    pub fn selected_pet_index(&self) -> Option<usize> {
        self.selected
    }

    pub fn scale(&self) -> f32 {
        self.config.scale
    }

    pub fn follow_cursor(&self) -> bool {
        self.config.follow_cursor
    }

    pub fn phrases_text(&self) -> String {
        self.phrases.text()
    }

    pub fn data_dir(&self) -> &Path {
        self.paths.data_dir()
    }

    pub fn phrases_path(&self) -> PathBuf {
        self.paths.phrases_path()
    }

    pub fn save_phrases(&mut self, text: &str) -> Result<(), String> {
        self.phrases.set_text(text);
        self.phrases
            .save()
            .map_err(|error| format!("Не сохраняются фразы: {error}"))
    }

    pub fn reset_phrases(&mut self) -> Result<String, String> {
        self.phrases.reset();
        self.phrases
            .save()
            .map_err(|error| format!("Не сохраняются фразы: {error}"))?;
        Ok(self.phrases.text())
    }

    pub fn handle_menu(&mut self, cmd: usize) -> Result<(), String> {
        match cmd {
            tray::ID_RETURN => {
                self.return_to_screen();
                Ok(())
            }
            tray::ID_LOCK => {
                self.set_click_through(!self.config.click_through);
                Ok(())
            }
            tray::ID_HIDE => {
                if self.hidden {
                    self.show_pet();
                } else {
                    self.hide_pet();
                }
                Ok(())
            }
            tray::ID_SETTINGS => crate::settings_ui::open(self),
            tray::ID_OPEN_PETS => {
                let dir = self.paths.pets_dir();
                std::fs::create_dir_all(&dir)
                    .map_err(|error| format!("Не создаётся папка pets: {error}"))?;
                unsafe {
                    win::open_path(&dir);
                }
                Ok(())
            }
            tray::ID_RELOAD => self.reload(),
            tray::ID_EXIT => {
                unsafe {
                    PostQuitMessage(0);
                }
                Ok(())
            }
            _ if cmd >= tray::ID_PET_BASE => self.select_pet(cmd - tray::ID_PET_BASE),
            _ => Ok(()),
        }
    }

    fn save_config(&mut self) {
        self.config.pet = self
            .selected
            .and_then(|index| self.entries.get(index))
            .map(|entry| entry.id.clone());
        self.config.x = Some(self.x);
        self.config.y = Some(self.y);
        self.config.save(&self.paths.config_path());
    }

    fn on_lbutton_down(&mut self) {
        let cursor = unsafe { win::cursor_pos() };
        let rect = unsafe { win::window_rect(self.hwnd) };
        self.press = Some(Press {
            origin: cursor,
            win_x: rect.left,
            win_y: rect.top,
            dragging: false,
        });
        unsafe {
            SetCapture(self.hwnd);
        }
    }

    fn on_mouse_move(&mut self) {
        if self.press.is_none() {
            self.on_hover();
            return;
        }
        let Some(press) = &self.press else {
            return;
        };
        let cursor = unsafe { win::cursor_pos() };
        let dx = cursor.x - press.origin.x;
        let dy = cursor.y - press.origin.y;
        let was_dragging = press.dragging;
        let win_x = press.win_x;
        let win_y = press.win_y;

        if !was_dragging {
            if dx * dx + dy * dy < 25 {
                return;
            }
            if let Some(press) = self.press.as_mut() {
                press.dragging = true;
            }
            self.dragging = true;
            self.refresh_timer();
        }

        let (x, y) = unsafe {
            win::clamp_to_work_area(
                win_x + dx,
                win_y + dy,
                self.canvas.width,
                self.canvas.height,
            )
        };
        let step = x - self.x;
        if step != 0 {
            self.carry = if step > 0 { 1 } else { -1 };
            self.carry_at = self.now_ms();
        }
        self.x = x;
        self.y = y;
        unsafe {
            SetWindowPos(self.hwnd, HWND_TOPMOST, x, y, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE);
        }
        if self.bubble.is_visible() {
            let mut pet_rect = unsafe { win::window_rect(self.hwnd) };
            pet_rect.top += self.bubble_anchor_top();
            let work = unsafe { win::work_area(self.hwnd) };
            self.bubble.reposition(pet_rect, work);
            self.raise_pet();
        }
    }

    fn on_hover(&mut self) {
        if self.hovering {
            return;
        }
        self.hovering = true;
        let mut track = TRACKMOUSEEVENT {
            cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
            dwFlags: TME_LEAVE,
            hwndTrack: self.hwnd,
            dwHoverTime: 0,
        };
        unsafe {
            TrackMouseEvent(&mut track);
        }
        self.start_wave();
    }

    fn on_mouse_leave(&mut self) {
        self.hovering = false;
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
        self.render();
        self.refresh_timer();
    }

    fn cursor_over_pet(&self) -> bool {
        let cursor = unsafe { win::cursor_pos() };
        let rect = unsafe { win::window_rect(self.hwnd) };
        cursor.x >= rect.left && cursor.x < rect.right && cursor.y >= rect.top && cursor.y < rect.bottom
    }

    fn start_review(&mut self) {
        let now = self.now_ms();
        self.reviewing = true;
        self.review_start = now;
        self.next_review_at = now + self.pet.review_duration_ms() + Self::review_delay_ms();
        self.gaze = None;
    }

    fn review_delay_ms() -> u64 {
        use rand::Rng;
        rand::thread_rng().gen_range(45_000..=120_000)
    }

    fn on_lbutton_up(&mut self) {
        let press = self.press.take();
        unsafe {
            ReleaseCapture();
        }
        let was_dragging = press.as_ref().map(|item| item.dragging).unwrap_or(false) || self.dragging;
        self.dragging = false;
        self.carry = 0;
        self.refresh_timer();
        if press.is_none() {
            return;
        }
        if was_dragging {
            self.save_config();
        } else {
            self.jump();
            self.say();
        }
    }

    fn on_capture_lost(&mut self) {
        if self.press.is_some() {
            self.press = None;
            self.dragging = false;
            self.carry = 0;
            self.refresh_timer();
        }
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
        self.render();
        self.refresh_timer();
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
        let mut pet_rect = unsafe { win::window_rect(self.hwnd) };
        pet_rect.top += self.bubble_anchor_top();
        let work = unsafe { win::work_area(self.hwnd) };
        let dpi = unsafe { win::dpi_scale(self.hwnd) };
        let now = self.now_ms();
        self.bubble.show(&text, pet_rect, work, dpi, now);
        self.raise_pet();
    }

    fn tick(&mut self) {
        let now = self.now_ms();
        let speed = self.config.effective_animation_speed();
        let jump_ms = (self.pet.jump_duration_ms() as f32 / speed).round() as u64;
        if self.jumping && now.saturating_sub(self.jump_start) >= jump_ms {
            self.jumping = false;
            self.refresh_timer();
            self.flush_phrase();
        }
        let wave_ms = (self.pet.wave_duration_ms() as f32 / speed).round() as u64;
        if self.waving && now.saturating_sub(self.wave_start) >= wave_ms {
            self.waving = false;
            self.refresh_timer();
        }
        let review_ms = (self.pet.review_duration_ms() as f32 / speed).round() as u64;
        if self.reviewing && now.saturating_sub(self.review_start) >= review_ms {
            self.reviewing = false;
            self.next_review_at = now + Self::review_delay_ms();
            self.refresh_timer();
        }
        if self.next_review_at == 0 {
            self.next_review_at = now + Self::review_delay_ms();
        } else if !self.reviewing
            && !self.jumping
            && !self.dragging
            && !self.waving
            && !self.hidden
            && !self.cursor_over_pet()
            && self.config.allow_review
            && self.pet.supports_review()
            && now >= self.next_review_at
        {
            self.start_review();
            self.refresh_timer();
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
        self.render();
    }

    fn refresh_timer(&mut self) {
        let interval = if self.jumping || self.dragging || self.waving || self.reviewing {
            ACTIVE_INTERVAL
        } else {
            IDLE_INTERVAL
        };
        if interval != self.timer_interval {
            self.timer_interval = interval;
            unsafe {
                SetTimer(self.hwnd, TIMER_ANIM, interval, None);
            }
        }
    }

    fn gaze_target(&self) -> Option<usize> {
        let cursor = unsafe { win::cursor_pos() };
        let rect = unsafe { win::window_rect(self.hwnd) };
        let center_x = (rect.left + rect.right) as f32 / 2.0;
        let center_y = rect.top as f32 + self.pad as f32 + self.disp_h as f32 * 0.4;
        let dx = cursor.x as f32 - center_x;
        let dy = cursor.y as f32 - center_y;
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

    fn shutdown(&mut self) {
        self.save_config();
        self.tray.remove();
        self.bubble.hide();
    }
}

unsafe extern "system" fn pet_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_LBUTTONDOWN => {
            with_app(|app| app.on_lbutton_down());
            0
        }
        WM_MOUSEMOVE => {
            with_app(|app| app.on_mouse_move());
            0
        }
        WM_MOUSELEAVE => {
            with_app(|app| app.on_mouse_leave());
            0
        }
        WM_LBUTTONUP => {
            with_app(|app| app.on_lbutton_up());
            0
        }
        WM_RBUTTONUP => {
            tray::show_menu(hwnd);
            0
        }
        WM_CAPTURECHANGED => {
            with_app(|app| app.on_capture_lost());
            0
        }
        WM_TIMER => {
            if wparam == TIMER_ANIM {
                with_app(|app| app.tick());
            }
            0
        }
        WM_DISPLAYCHANGE => {
            with_app(|app| app.on_display_change());
            0
        }
        WM_ALREADY_RUNNING => {
            with_app(|app| app.notify_already_running());
            0
        }
        WM_DROPFILES => {
            if let Some(path) = win::dropped_path(wparam as HDROP) {
                match with_app(|app| app.import_path(&path)) {
                    Some(Ok(_)) => {
                        with_app(|app| app.announce("Новый друг установлен!"));
                    }
                    Some(Err(error)) => win::message_box_error(hwnd, &error),
                    None => {}
                }
            }
            0
        }
        tray::WM_TRAY => {
            let event = lparam as u32;
            if event == WM_RBUTTONUP || event == WM_CONTEXTMENU {
                tray::show_menu(hwnd);
            } else if event == WM_LBUTTONDBLCLK {
                let result = with_app(|app| {
                    if app.hidden() {
                        app.show_pet();
                        Ok(())
                    } else {
                        crate::settings_ui::open(app)
                    }
                });
                if let Some(Err(error)) = result {
                    win::message_box_error(hwnd, &error);
                }
            }
            0
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn autostart_command() -> Result<String, String> {
    let exe = std::env::current_exe()
        .map_err(|error| format!("Не найден путь к .exe: {error}"))?;
    Ok(format!("\"{}\"", exe.display()))
}

pub fn autostart_enabled() -> bool {
    let Ok(command) = autostart_command() else {
        return false;
    };
    let subkey = win::wide(AUTOSTART_KEY);
    let value = win::wide(AUTOSTART_VALUE);
    let mut buffer = vec![0u16; 32768];
    let mut size = (buffer.len() * std::mem::size_of::<u16>()) as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            subkey.as_ptr(),
            value.as_ptr(),
            RRF_RT_REG_SZ,
            ptr::null_mut(),
            buffer.as_mut_ptr() as *mut _,
            &mut size,
        )
    };
    if status != ERROR_SUCCESS {
        return false;
    }
    let end = buffer.iter().position(|&value| value == 0).unwrap_or(buffer.len());
    let registered = String::from_utf16_lossy(&buffer[..end]);
    registered.trim().eq_ignore_ascii_case(command.trim())
}

pub fn set_autostart(enabled: bool) -> Result<(), String> {
    let command = if enabled {
        Some(autostart_command()?)
    } else {
        None
    };

    let subkey = win::wide(AUTOSTART_KEY);
    let value = win::wide(AUTOSTART_VALUE);
    let mut key: HKEY = ptr::null_mut();
    let status = unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            subkey.as_ptr(),
            0,
            KEY_SET_VALUE,
            &mut key,
        )
    };
    if status != ERROR_SUCCESS {
        return Err(format!("Не удалось открыть ключ автозапуска (код {status})"));
    }

    let legacy = win::wide(LEGACY_AUTOSTART_VALUE);
    unsafe {
        RegDeleteValueW(key, legacy.as_ptr());
    }

    let result = if let Some(command) = command {
        let data = win::wide(&command);
        unsafe {
            RegSetValueExW(
                key,
                value.as_ptr(),
                0,
                REG_SZ,
                data.as_ptr() as *const u8,
                (data.len() * std::mem::size_of::<u16>()) as u32,
            )
        }
    } else {
        unsafe { RegDeleteValueW(key, value.as_ptr()) }
    };

    unsafe {
        RegCloseKey(key);
    }

    if result == ERROR_SUCCESS || (!enabled && result == ERROR_FILE_NOT_FOUND) {
        Ok(())
    } else {
        Err(format!("Ошибка записи автозапуска (код {result})"))
    }
}
