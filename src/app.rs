use std::path::Path;
use std::ptr;
use std::sync::atomic::{AtomicPtr, Ordering};
use std::time::Instant;

use windows_sys::Win32::Foundation::{
    ERROR_FILE_NOT_FOUND, ERROR_SUCCESS, HWND, LPARAM, LRESULT, POINT, WPARAM,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Registry::{
    RegCloseKey, RegDeleteValueW, RegGetValueW, RegOpenKeyExW, RegSetValueExW, HKEY,
    HKEY_CURRENT_USER, KEY_SET_VALUE, REG_SZ, RRF_RT_REG_SZ,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture};
use windows_sys::Win32::UI::Shell::{DragAcceptFiles, HDROP};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW, LoadCursorW,
    PostQuitMessage, RegisterClassW, SetTimer, SetWindowPos, TranslateMessage, HWND_TOPMOST,
    IDC_ARROW, MSG, SWP_NOACTIVATE, SWP_NOSIZE, SWP_SHOWWINDOW, WM_CAPTURECHANGED, WM_CONTEXTMENU,
    WM_DESTROY, WM_DROPFILES, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_RBUTTONUP, WM_TIMER,
    WNDCLASSW, WS_EX_LAYERED, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

use crate::bubble::Bubble;
use crate::config::{Config, Paths};
use crate::pet::{self, DrawCtx, Pet, ProceduralKind};
use crate::pet_loader::{self, PetEntry};
use crate::phrases::Phrases;
use crate::renderer::{Canvas, Layered};
use crate::tray::{self, Tray};
use crate::win;

const PET_CLASS: &str = "DeskPetMain";
const TIMER_ANIM: usize = 1;
const IDLE_INTERVAL: u32 = 100;
const ACTIVE_INTERVAL: u32 = 33;
const AUTOSTART_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const AUTOSTART_VALUE: &str = "DeskPet";

static APP: AtomicPtr<App> = AtomicPtr::new(ptr::null_mut());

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
    jumping: bool,
    jump_start: u64,
    gaze: Option<usize>,
    timer_interval: u32,
}

pub fn run() -> Result<(), String> {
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

        let title = win::wide("DeskPet");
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

        let app = match App::new(hwnd) {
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
    let pad = (height as f32 * 0.28).ceil().max(8.0) as i32;
    (width, height, pad)
}

fn collect_entries(pets_dir: &Path) -> Vec<PetEntry> {
    let mut entries = pet_loader::builtin_entries();
    entries.extend(pet_loader::scan(pets_dir));
    entries
}

impl App {
    fn new(hwnd: HWND) -> Result<Self, String> {
        let paths = Paths::new();
        let _ = std::fs::create_dir_all(paths.pets_dir());
        let mut config = Config::load(&paths.config_path());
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

        let scale = config.scale.clamp(0.5, 1.5);
        config.scale = scale;
        let (disp_w, disp_h, pad) = layout(&pet, scale);
        let canvas = Canvas::new(disp_w, disp_h + pad);
        let layered = Layered::new(hwnd, disp_w, disp_h + pad)?;
        let bubble = Bubble::new()?;
        let tray = Tray::new(hwnd);

        let work = unsafe { win::primary_work_area() };
        let (x, y) = match (config.x, config.y) {
            (Some(x), Some(y)) => unsafe { win::clamp_position(x, y, disp_w, disp_h + pad) },
            _ => unsafe {
                win::clamp_position(
                    work.right - disp_w - 40,
                    work.bottom - (disp_h + pad) - 8,
                    disp_w,
                    disp_h + pad,
                )
            },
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
            jumping: false,
            jump_start: 0,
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
        unsafe {
            SetTimer(self.hwnd, TIMER_ANIM, self.timer_interval, None);
        }
        self.tray.set_tip(&format!("DeskPet — {}", self.pet.name));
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
            speed: self.config.animation_speed,
            jumping: self.jumping,
            jump_start: self.jump_start,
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
        let (x, y) = unsafe { win::clamp_position(self.x, self.y, width, height + pad) };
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
        self.tray.set_tip(&format!("DeskPet — {}", entry.name));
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
        self.tray.set_tip(&format!("DeskPet — {}", entry.name));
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
        let pet_rect = unsafe { win::window_rect(self.hwnd) };
        let work = unsafe { win::work_area(self.hwnd) };
        let dpi = unsafe { win::dpi_scale(self.hwnd) };
        self.bubble.show(text, pet_rect, work, dpi, self.now_ms());
    }

    pub fn set_scale(&mut self, scale: f32) {
        let scale = scale.clamp(0.5, 1.5);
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
            win::clamp_position(
                win_x + dx,
                win_y + dy,
                self.canvas.width,
                self.canvas.height,
            )
        };
        self.x = x;
        self.y = y;
        unsafe {
            SetWindowPos(self.hwnd, HWND_TOPMOST, x, y, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE);
        }
        if self.bubble.is_visible() {
            let pet_rect = unsafe { win::window_rect(self.hwnd) };
            let work = unsafe { win::work_area(self.hwnd) };
            self.bubble.reposition(pet_rect, work);
        }
    }

    fn on_lbutton_up(&mut self) {
        let press = self.press.take();
        unsafe {
            ReleaseCapture();
        }
        let was_dragging = press.as_ref().map(|item| item.dragging).unwrap_or(false) || self.dragging;
        self.dragging = false;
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
            self.refresh_timer();
        }
    }

    fn jump(&mut self) {
        self.jumping = true;
        self.jump_start = self.now_ms();
        self.gaze = None;
        self.render();
        self.refresh_timer();
    }

    fn say(&mut self) {
        let text = self.phrases.pick();
        if text.trim().is_empty() {
            return;
        }
        let pet_rect = unsafe { win::window_rect(self.hwnd) };
        let work = unsafe { win::work_area(self.hwnd) };
        let dpi = unsafe { win::dpi_scale(self.hwnd) };
        let now = self.now_ms();
        self.bubble.show(&text, pet_rect, work, dpi, now);
    }

    fn tick(&mut self) {
        let now = self.now_ms();
        let jump_ms =
            (self.pet.jump_duration_ms() as f32 / self.config.animation_speed).round() as u64;
        if self.jumping && now.saturating_sub(self.jump_start) >= jump_ms {
            self.jumping = false;
            self.refresh_timer();
        }
        self.gaze = if !self.jumping
            && !self.dragging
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
        let interval = if self.jumping || self.dragging {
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

pub fn autostart_enabled() -> bool {
    let subkey = win::wide(AUTOSTART_KEY);
    let value = win::wide(AUTOSTART_VALUE);
    let mut buffer = [0u16; 1024];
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
    status == ERROR_SUCCESS
}

pub fn set_autostart(enabled: bool) -> Result<(), String> {
    let command = if enabled {
        let exe = std::env::current_exe()
            .map_err(|error| format!("Не найден путь к .exe: {error}"))?;
        Some(format!("\"{}\"", exe.display()))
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
