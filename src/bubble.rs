use crate::renderer::{Canvas, Color, Layered};
use ab_glyph::{point, Font, FontArc, PxScale, PxScaleFont, ScaleFont};
use std::ptr;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, KillTimer, LoadCursorW, RegisterClassW, SetTimer,
    SetWindowPos, ShowWindow, HWND_TOPMOST, IDC_ARROW, SWP_NOACTIVATE, SWP_NOSIZE, SW_HIDE,
    SW_SHOWNOACTIVATE, WM_TIMER, WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};

const TIMER_ID: usize = 1;
const FADE_IN_MS: u64 = 160;
const HOLD_MS: u64 = 3000;
const FADE_OUT_MS: u64 = 350;
const TOTAL_MS: u64 = FADE_IN_MS + HOLD_MS + FADE_OUT_MS;

const BG: Color = Color(253, 253, 255, 250);
const BORDER: Color = Color(216, 219, 226, 255);
const TEXT: Color = Color(38, 41, 48, 255);

pub struct Bubble {
    hwnd: HWND,
    layered: Option<Layered>,
    canvas: Canvas,
    shown_at: u64,
    visible: bool,
    font: Option<FontArc>,
    peg: i32,
}

impl Bubble {
    pub fn new() -> Result<Self, String> {
        unsafe {
            let hinst = GetModuleHandleW(ptr::null());
            let class_name = crate::win::wide("DesklinBubble");
            let wc = WNDCLASSW {
                style: 0,
                lpfnWndProc: Some(bubble_proc),
                cbClsExtra: 0,
                cbWndExtra: 0,
                hInstance: hinst,
                hIcon: ptr::null_mut(),
                hCursor: LoadCursorW(ptr::null_mut(), IDC_ARROW),
                hbrBackground: ptr::null_mut(),
                lpszMenuName: ptr::null(),
                lpszClassName: class_name.as_ptr(),
            };
            RegisterClassW(&wc);

            let title = crate::win::wide("");
            let hwnd = CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOPMOST
                    | WS_EX_TOOLWINDOW,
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
                return Err("Не создалось окно облачка".to_string());
            }

            let font = load_font();
            Ok(Self {
                hwnd,
                layered: None,
                canvas: Canvas::new(1, 1),
                shown_at: 0,
                visible: false,
                font,
                peg: 0,
            })
        }
    }

    pub fn show(
        &mut self,
        text: &str,
        pet_rect: RECT,
        work: RECT,
        dpi: f32,
        now: u64,
    ) {
        if text.trim().is_empty() {
            return;
        }
        let dpi = if dpi > 0.1 { dpi } else { 1.0 };
        self.build(text, dpi);
        if self.layered.is_none() {
            match Layered::new(self.hwnd, self.canvas.width, self.canvas.height) {
                Ok(l) => self.layered = Some(l),
                Err(_) => return,
            }
        }
        if let Some(layered) = &mut self.layered {
            if layered.resize(self.canvas.width, self.canvas.height).is_err() {
                return;
            }
            layered.present(&self.canvas, 0.0);
        }
        self.shown_at = now;
        self.visible = true;
        let (x, y) = self.position(pet_rect, work);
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
            ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
            SetTimer(self.hwnd, TIMER_ID, 30, None);
        }
    }

    pub fn tick(&mut self, now: u64) {
        if !self.visible {
            return;
        }
        let elapsed = now.saturating_sub(self.shown_at);
        if elapsed >= TOTAL_MS {
            self.hide();
            return;
        }
        let fade_in = (elapsed as f32 / FADE_IN_MS as f32).clamp(0.0, 1.0);
        let fade_out = if elapsed + FADE_OUT_MS >= TOTAL_MS {
            ((TOTAL_MS - elapsed) as f32 / FADE_OUT_MS as f32).clamp(0.0, 1.0)
        } else {
            1.0
        };
        let alpha = (fade_in * fade_out).clamp(0.0, 1.0);
        if let Some(layered) = &mut self.layered {
            layered.present(&self.canvas, alpha);
        }
    }

    pub fn reposition(&self, pet_rect: RECT, work: RECT) {
        if !self.visible {
            return;
        }
        let (x, y) = self.position(pet_rect, work);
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
    }

    pub fn hide(&mut self) {
        if !self.visible {
            return;
        }
        self.visible = false;
        unsafe {
            ShowWindow(self.hwnd, SW_HIDE);
            KillTimer(self.hwnd, TIMER_ID);
        }
    }

    pub fn is_visible(&self) -> bool {
        self.visible
    }

    fn position(&self, pet: RECT, work: RECT) -> (i32, i32) {
        let bw = self.canvas.width;
        let bh = self.canvas.height;
        let pet_w = pet.right - pet.left;
        let mut x = pet.left + pet_w / 2 - bw / 2;
        let mut y = pet.top - bh - 2 + self.peg;
        let min_x = work.left + 4;
        let max_x = work.right - bw - 4;
        if max_x >= min_x {
            x = x.clamp(min_x, max_x);
        }
        if y < work.top + 4 {
            y = work.top + 4;
        }
        (x, y)
    }

    fn build(&mut self, text: &str, dpi: f32) {
        let font_size = 16.0 * dpi;
        let pad_x = 15.0 * dpi;
        let pad_y = 11.0 * dpi;
        let radius = 13.0 * dpi;
        let margin = 16.0 * dpi;
        let tail = 10.0 * dpi;
        self.peg = margin.ceil() as i32;
        let max_text_width = 240.0 * dpi;

        let lines = match &self.font {
            Some(font) => wrap_text(font, font_size, max_text_width, text),
            None => vec![String::new()],
        };

        let (ascent, line_h, text_width) = match &self.font {
            Some(font) => {
                let scaled = font.as_scaled(font_size);
                let ascent = scaled.ascent();
                let line_h =
                    (scaled.ascent() - scaled.descent() + scaled.line_gap()).max(font_size * 1.15);
                let mut widest: f32 = 0.0;
                for line in &lines {
                    widest = widest.max(measure(font, &scaled, line));
                }
                (ascent, line_h, widest)
            }
            None => (font_size * 0.8, font_size * 1.3, 0.0),
        };

        let body_w = (text_width + pad_x * 2.0).max(64.0 * dpi);
        let body_h = (lines.len() as f32 * line_h + pad_y * 2.0).max(36.0 * dpi);
        let canvas_w = (body_w + margin * 2.0).ceil() as i32;
        let canvas_h = (body_h + margin * 2.0 + tail).ceil() as i32;
        self.canvas.resize(canvas_w, canvas_h);
        self.canvas.clear();

        let body_x = margin;
        let body_y = margin;
        let body_bottom = body_y + body_h;
        let cx = canvas_w as f32 / 2.0;
        let tail_tip_y = body_bottom + tail;

        self.canvas.soft_round_rect(
            body_x,
            body_y + 3.0 * dpi,
            body_w,
            body_h,
            radius,
            10.0 * dpi,
            Color(20, 22, 28, 255),
            0.16,
        );

        self.canvas.fill_triangle(
            (cx - 12.0 * dpi, body_bottom - 1.0),
            (cx + 12.0 * dpi, body_bottom - 1.0),
            (cx, tail_tip_y),
            BORDER,
        );
        self.canvas.fill_triangle(
            (cx - 9.5 * dpi, body_bottom),
            (cx + 9.5 * dpi, body_bottom),
            (cx, tail_tip_y - 2.0 * dpi),
            BG,
        );

        self.canvas.fill_round_rect(
            body_x,
            body_y,
            body_w,
            body_h,
            radius,
            BORDER,
        );
        self.canvas.fill_round_rect(
            body_x + 1.4 * dpi,
            body_y + 1.4 * dpi,
            body_w - 2.8 * dpi,
            body_h - 2.8 * dpi,
            (radius - 1.4 * dpi).max(1.0),
            BG,
        );

        if let Some(font) = &self.font {
            let scaled = font.as_scaled(font_size);
            let scale = PxScale::from(font_size);
            for (i, line) in lines.iter().enumerate() {
                let baseline = body_y + pad_y + ascent + i as f32 * line_h;
                let mut pen_x = body_x + pad_x;
                for ch in line.chars() {
                    let glyph_id = font.glyph_id(ch);
                    let advance = scaled.h_advance(glyph_id);
                    if !ch.is_whitespace() {
                        if let Some(outline) = font.outline_glyph(
                            glyph_id.with_scale_and_position(scale, point(pen_x, baseline)),
                        ) {
                            let bounds = outline.px_bounds();
                            let ox = bounds.min.x as i32;
                            let oy = bounds.min.y as i32;
                            outline.draw(|gx, gy, coverage| {
                                self.canvas.blend(
                                    ox + gx as i32,
                                    oy + gy as i32,
                                    TEXT,
                                    coverage,
                                );
                            });
                        }
                    }
                    pen_x += advance;
                }
            }
        }
    }
}

fn load_font() -> Option<FontArc> {
    let candidates = [
        "C:\\Windows\\Fonts\\segoeui.ttf",
        "C:\\Windows\\Fonts\\arial.ttf",
    ];
    for path in candidates {
        if let Ok(data) = std::fs::read(path) {
            if let Ok(font) = FontArc::try_from_vec(data) {
                return Some(font);
            }
        }
    }
    None
}

fn measure(font: &FontArc, scaled: &PxScaleFont<&FontArc>, line: &str) -> f32 {
    line.chars()
        .map(|ch| scaled.h_advance(font.glyph_id(ch)))
        .sum()
}

fn wrap_text(font: &FontArc, size: f32, max_width: f32, text: &str) -> Vec<String> {
    let scaled = font.as_scaled(size);
    let width = |s: &str| -> f32 { measure(font, &scaled, s) };
    let mut lines = Vec::new();

    for paragraph in text.split('\n') {
        if paragraph.trim().is_empty() {
            lines.push(String::new());
            continue;
        }
        let mut line = String::new();
        for word in paragraph.split_whitespace() {
            let candidate = if line.is_empty() {
                word.to_string()
            } else {
                format!("{line} {word}")
            };
            if width(&candidate) <= max_width {
                line = candidate;
                continue;
            }
            if !line.is_empty() {
                lines.push(line);
            }
            if width(word) <= max_width {
                line = word.to_string();
            } else {
                let mut chunk = String::new();
                for ch in word.chars() {
                    let candidate = format!("{chunk}{ch}");
                    if width(&candidate) > max_width && !chunk.is_empty() {
                        lines.push(chunk);
                        chunk = String::new();
                    }
                    chunk.push(ch);
                }
                line = chunk;
            }
        }
        if !line.is_empty() || lines.is_empty() {
            lines.push(line);
        }
    }

    if lines.is_empty() {
        lines.push(String::new());
    }
    lines
}

impl Drop for Bubble {
    fn drop(&mut self) {
        unsafe {
            DestroyWindow(self.hwnd);
        }
    }
}

unsafe extern "system" fn bubble_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_TIMER => {
            if wparam == TIMER_ID {
                crate::app::with_app(|app| {
                    let now = app.now_ms();
                    app.bubble.tick(now);
                });
            }
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}
