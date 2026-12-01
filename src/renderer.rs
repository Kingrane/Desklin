#[cfg(windows)]
use std::ffi::c_void;
#[cfg(windows)]
use std::ptr;
#[cfg(windows)]
use std::slice;

#[cfg(windows)]
use windows_sys::Win32::Foundation::{HWND, POINT, SIZE};
#[cfg(windows)]
use windows_sys::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GetDC, ReleaseDC, SelectObject,
    BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION, DIB_RGB_COLORS, HDC, HGDIOBJ, BI_RGB,
    AC_SRC_ALPHA, AC_SRC_OVER,
};
#[cfg(windows)]
use windows_sys::Win32::UI::WindowsAndMessaging::{UpdateLayeredWindow, ULW_ALPHA};

#[derive(Clone, Copy)]
pub struct Color(pub u8, pub u8, pub u8, pub u8);

pub struct Canvas {
    pub width: i32,
    pub height: i32,
    pub pixels: Vec<u8>,
}

impl Canvas {
    pub fn new(width: i32, height: i32) -> Self {
        let width = width.max(1);
        let height = height.max(1);
        Self {
            width,
            height,
            pixels: vec![0; (width * height * 4) as usize],
        }
    }

    pub fn resize(&mut self, width: i32, height: i32) {
        let width = width.max(1);
        let height = height.max(1);
        if width != self.width || height != self.height {
            self.width = width;
            self.height = height;
            self.pixels = vec![0; (width * height * 4) as usize];
        }
    }

    pub fn clear(&mut self) {
        self.pixels.fill(0);
    }

    #[inline]
    pub fn blend(&mut self, x: i32, y: i32, color: Color, coverage: f32) {
        let coverage = coverage.clamp(0.0, 1.0);
        let a = color.3 as f32 / 255.0 * coverage;
        if a <= 0.0001 {
            return;
        }
        if x < 0 || y < 0 || x >= self.width || y >= self.height {
            return;
        }
        let idx = ((y * self.width + x) * 4) as usize;
        let dst_a = self.pixels[idx + 3] as f32 / 255.0;
        let out_a = a + dst_a * (1.0 - a);
        if out_a <= 0.0001 {
            self.pixels[idx + 3] = 0;
            return;
        }
        let inv = 1.0 / out_a;
        for c in 0..3 {
            let src = match c {
                0 => color.0,
                1 => color.1,
                _ => color.2,
            } as f32;
            let dst = self.pixels[idx + c] as f32;
            self.pixels[idx + c] =
                ((src * a + dst * dst_a * (1.0 - a)) * inv).round().clamp(0.0, 255.0) as u8;
        }
        self.pixels[idx + 3] = (out_a * 255.0).round() as u8;
    }

    pub fn fill_round_rect(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        radius: f32,
        color: Color,
    ) {
        let r = radius.min(w / 2.0).min(h / 2.0).max(0.0);
        let cx = x + w / 2.0;
        let cy = y + h / 2.0;
        let hw = w / 2.0;
        let hh = h / 2.0;
        let x0 = x.floor().max(0.0) as i32;
        let y0 = y.floor().max(0.0) as i32;
        let x1 = (x + w).ceil().min(self.width as f32) as i32;
        let y1 = (y + h).ceil().min(self.height as f32) as i32;
        for py in y0..y1 {
            for px in x0..x1 {
                let qx = ((px as f32 + 0.5) - cx).abs() - (hw - r);
                let qy = ((py as f32 + 0.5) - cy).abs() - (hh - r);
                let outside = qx.max(0.0).hypot(qy.max(0.0));
                let inside = qx.max(qy).min(0.0);
                let dist = outside + inside - r;
                let cov = (0.5 - dist).clamp(0.0, 1.0);
                if cov > 0.0 {
                    self.blend(px, py, color, cov);
                }
            }
        }
    }

    pub fn soft_round_rect(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        radius: f32,
        blur: f32,
        color: Color,
        opacity: f32,
    ) {
        let r = radius.min(w / 2.0).min(h / 2.0).max(0.0);
        let cx = x + w / 2.0;
        let cy = y + h / 2.0;
        let hw = w / 2.0;
        let hh = h / 2.0;
        let pad = blur + 2.0;
        let x0 = (x - pad).floor().max(0.0) as i32;
        let y0 = (y - pad).floor().max(0.0) as i32;
        let x1 = (x + w + pad).ceil().min(self.width as f32) as i32;
        let y1 = (y + h + pad).ceil().min(self.height as f32) as i32;
        let blur = blur.max(0.5);
        for py in y0..y1 {
            for px in x0..x1 {
                let qx = ((px as f32 + 0.5) - cx).abs() - (hw - r);
                let qy = ((py as f32 + 0.5) - cy).abs() - (hh - r);
                let outside = qx.max(0.0).hypot(qy.max(0.0));
                let inside = qx.max(qy).min(0.0);
                let dist = outside + inside - r;
                let t = ((-dist / blur) + 0.5).clamp(0.0, 1.0);
                let smooth = t * t * (3.0 - 2.0 * t);
                let a = smooth * opacity;
                if a > 0.0 {
                    self.blend(px, py, color, a);
                }
            }
        }
    }

    pub fn fill_ellipse(
        &mut self,
        cx: f32,
        cy: f32,
        rx: f32,
        ry: f32,
        color: Color,
    ) {
        if rx <= 0.0 || ry <= 0.0 {
            return;
        }
        let x0 = (cx - rx - 1.0).floor().max(0.0) as i32;
        let y0 = (cy - ry - 1.0).floor().max(0.0) as i32;
        let x1 = (cx + rx + 1.0).ceil().min(self.width as f32) as i32;
        let y1 = (cy + ry + 1.0).ceil().min(self.height as f32) as i32;
        let edge = rx.min(ry);
        for py in y0..y1 {
            for px in x0..x1 {
                let nx = (px as f32 + 0.5 - cx) / rx;
                let ny = (py as f32 + 0.5 - cy) / ry;
                let d = (nx * nx + ny * ny).sqrt();
                let dist = (d - 1.0) * edge;
                let cov = (0.5 - dist).clamp(0.0, 1.0);
                if cov > 0.0 {
                    self.blend(px, py, color, cov);
                }
            }
        }
    }

    pub fn fill_triangle(
        &mut self,
        a: (f32, f32),
        b: (f32, f32),
        c: (f32, f32),
        color: Color,
    ) {
        let min_x = a.0.min(b.0).min(c.0).floor().max(0.0) as i32;
        let min_y = a.1.min(b.1).min(c.1).floor().max(0.0) as i32;
        let max_x = a.0.max(b.0).max(c.0).ceil().min(self.width as f32) as i32;
        let max_y = a.1.max(b.1).max(c.1).ceil().min(self.height as f32) as i32;
        let edge = |p: (f32, f32), q: (f32, f32), r: (f32, f32)| -> f32 {
            (q.0 - p.0) * (r.1 - p.1) - (q.1 - p.1) * (r.0 - p.0)
        };
        let area = edge(a, b, c);
        if area.abs() < 0.0001 {
            return;
        }
        for py in min_y..max_y {
            for px in min_x..max_x {
                let mut hits = 0;
                for (ox, oy) in [(0.25f32, 0.25f32), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)] {
                    let p = (px as f32 + ox, py as f32 + oy);
                    let w0 = edge(b, c, p) / area;
                    let w1 = edge(c, a, p) / area;
                    let w2 = edge(a, b, p) / area;
                    if w0 >= -0.001 && w1 >= -0.001 && w2 >= -0.001 {
                        hits += 1;
                    }
                }
                if hits > 0 {
                    self.blend(px, py, color, hits as f32 / 4.0);
                }
            }
        }
    }

    pub fn fill_line(
        &mut self,
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
        width: f32,
        color: Color,
    ) {
        let half = width / 2.0;
        let x0 = (x1.min(x2) - half - 1.0).floor().max(0.0) as i32;
        let y0 = (y1.min(y2) - half - 1.0).floor().max(0.0) as i32;
        let x_end = (x1.max(x2) + half + 1.0).ceil().min(self.width as f32) as i32;
        let y_end = (y1.max(y2) + half + 1.0).ceil().min(self.height as f32) as i32;
        let dx = x2 - x1;
        let dy = y2 - y1;
        let len2 = dx * dx + dy * dy;
        for py in y0..y_end {
            for px in x0..x_end {
                let pxx = px as f32 + 0.5;
                let pyy = py as f32 + 0.5;
                let t = if len2 <= 0.0001 {
                    0.0
                } else {
                    (((pxx - x1) * dx + (pyy - y1) * dy) / len2).clamp(0.0, 1.0)
                };
                let nx = x1 + dx * t;
                let ny = y1 + dy * t;
                let dist = ((pxx - nx) * (pxx - nx) + (pyy - ny) * (pyy - ny)).sqrt();
                let cov = (half + 0.5 - dist).clamp(0.0, 1.0);
                if cov > 0.0 {
                    self.blend(px, py, color, cov);
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw_image(
        &mut self,
        src: &[u8],
        sw: i32,
        sh: i32,
        dx: i32,
        dy: i32,
        dw: i32,
        dh: i32,
        alpha: f32,
        smooth: bool,
    ) {
        if sw <= 0 || sh <= 0 || dw <= 0 || dh <= 0 || alpha <= 0.0 {
            return;
        }
        let x0 = dx.max(0);
        let y0 = dy.max(0);
        let x1 = (dx + dw).min(self.width);
        let y1 = (dy + dh).min(self.height);
        if x0 >= x1 || y0 >= y1 {
            return;
        }
        let bilinear = smooth || dw < sw || dh < sh;

        for py in y0..y1 {
            let v = ((py - dy) as f32 + 0.5) * sh as f32 / dh as f32 - 0.5;
            for px in x0..x1 {
                if !bilinear {
                    let u = ((px - dx) as f32 + 0.5) * sw as f32 / dw as f32;
                    let sx = (u as i32).clamp(0, sw - 1);
                    let sy = (v.round() as i32).clamp(0, sh - 1);
                    let si = ((sy * sw + sx) * 4) as usize;
                    let a = src[si + 3] as f32 / 255.0;
                    if a > 0.001 {
                        self.blend(
                            px,
                            py,
                            Color(src[si], src[si + 1], src[si + 2], 255),
                            a * alpha,
                        );
                    }
                } else {
                    let u = ((px - dx) as f32 + 0.5) * sw as f32 / dw as f32 - 0.5;
                    let x_floor = u.floor();
                    let y_floor = v.floor();
                    let fx = (u - x_floor).clamp(0.0, 1.0);
                    let fy = (v - y_floor).clamp(0.0, 1.0);
                    let sx0 = (x_floor as i32).clamp(0, sw - 1);
                    let sx1 = (sx0 + 1).min(sw - 1);
                    let sy0 = (y_floor as i32).clamp(0, sh - 1);
                    let sy1 = (sy0 + 1).min(sh - 1);

                    let mut acc = [0f32; 4];
                    for (sx, sy, weight) in [
                        (sx0, sy0, (1.0 - fx) * (1.0 - fy)),
                        (sx1, sy0, fx * (1.0 - fy)),
                        (sx0, sy1, (1.0 - fx) * fy),
                        (sx1, sy1, fx * fy),
                    ] {
                        let si = ((sy * sw + sx) * 4) as usize;
                        let a = src[si + 3] as f32 / 255.0;
                        acc[0] += src[si] as f32 * a * weight;
                        acc[1] += src[si + 1] as f32 * a * weight;
                        acc[2] += src[si + 2] as f32 * a * weight;
                        acc[3] += a * weight;
                    }
                    let a = acc[3];
                    if a > 0.001 {
                        let inv = 1.0 / a;
                        self.blend(
                            px,
                            py,
                            Color(
                                (acc[0] * inv).round().clamp(0.0, 255.0) as u8,
                                (acc[1] * inv).round().clamp(0.0, 255.0) as u8,
                                (acc[2] * inv).round().clamp(0.0, 255.0) as u8,
                                255,
                            ),
                            a * alpha,
                        );
                    }
                }
            }
        }
    }
}

#[cfg(windows)]
pub struct Layered {
    hwnd: HWND,
    screen_dc: HDC,
    mem_dc: HDC,
    bitmap: HGDIOBJ,
    old_bitmap: HGDIOBJ,
    bits: *mut u8,
    width: i32,
    height: i32,
}

#[cfg(windows)]
impl Layered {
    pub fn new(hwnd: HWND, width: i32, height: i32) -> Result<Self, String> {
        unsafe {
            let screen_dc = GetDC(ptr::null_mut());
            if screen_dc.is_null() {
                return Err("GetDC failed".to_string());
            }
            let mem_dc = CreateCompatibleDC(screen_dc);
            if mem_dc.is_null() {
                ReleaseDC(ptr::null_mut(), screen_dc);
                return Err("CreateCompatibleDC failed".to_string());
            }
            let mut layered = Self {
                hwnd,
                screen_dc,
                mem_dc,
                bitmap: ptr::null_mut(),
                old_bitmap: ptr::null_mut(),
                bits: ptr::null_mut(),
                width: 0,
                height: 0,
            };
            if let Err(err) = layered.resize(width, height) {
                return Err(err);
            }
            Ok(layered)
        }
    }

    pub fn resize(&mut self, width: i32, height: i32) -> Result<(), String> {
        let width = width.max(1);
        let height = height.max(1);
        if width == self.width && height == self.height && !self.bitmap.is_null() {
            return Ok(());
        }
        unsafe {
            if !self.bitmap.is_null() {
                SelectObject(self.mem_dc, self.old_bitmap);
                DeleteObject(self.bitmap);
                self.bitmap = ptr::null_mut();
                self.old_bitmap = ptr::null_mut();
                self.bits = ptr::null_mut();
            }
            let mut bmi: BITMAPINFO = std::mem::zeroed();
            bmi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
            bmi.bmiHeader.biWidth = width;
            bmi.bmiHeader.biHeight = -height;
            bmi.bmiHeader.biPlanes = 1;
            bmi.bmiHeader.biBitCount = 32;
            bmi.bmiHeader.biCompression = BI_RGB;
            let mut bits: *mut c_void = ptr::null_mut();
            let bitmap = CreateDIBSection(
                self.screen_dc,
                &bmi,
                DIB_RGB_COLORS,
                &mut bits,
                ptr::null_mut(),
                0,
            );
            if bitmap.is_null() || bits.is_null() {
                return Err("CreateDIBSection failed".to_string());
            }
            let old = SelectObject(self.mem_dc, bitmap);
            self.bitmap = bitmap;
            self.old_bitmap = old;
            self.bits = bits as *mut u8;
            self.width = width;
            self.height = height;
            Ok(())
        }
    }

    pub fn present(&mut self, canvas: &Canvas, alpha: f32) {
        if canvas.width != self.width || canvas.height != self.height {
            if self.resize(canvas.width, canvas.height).is_err() {
                return;
            }
        }
        let len = (self.width * self.height * 4) as usize;
        let dst = unsafe { slice::from_raw_parts_mut(self.bits, len) };
        let alpha = alpha.clamp(0.0, 1.0);
        for i in 0..len / 4 {
            let a = (canvas.pixels[i * 4 + 3] as f32 * alpha).round() as u32;
            let a = a.min(255);
            if a == 0 {
                dst[i * 4] = 0;
                dst[i * 4 + 1] = 0;
                dst[i * 4 + 2] = 0;
                dst[i * 4 + 3] = 0;
                continue;
            }
            let r = canvas.pixels[i * 4] as u32;
            let g = canvas.pixels[i * 4 + 1] as u32;
            let b = canvas.pixels[i * 4 + 2] as u32;
            dst[i * 4] = ((b * a + 127) / 255) as u8;
            dst[i * 4 + 1] = ((g * a + 127) / 255) as u8;
            dst[i * 4 + 2] = ((r * a + 127) / 255) as u8;
            dst[i * 4 + 3] = a as u8;
        }

        let size = SIZE {
            cx: self.width,
            cy: self.height,
        };
        let src = POINT { x: 0, y: 0 };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        unsafe {
            UpdateLayeredWindow(
                self.hwnd,
                self.screen_dc,
                ptr::null(),
                &size,
                self.mem_dc,
                &src,
                0,
                &blend,
                ULW_ALPHA,
            );
        }
    }
}

#[cfg(windows)]
impl Drop for Layered {
    fn drop(&mut self) {
        unsafe {
            if !self.bitmap.is_null() {
                SelectObject(self.mem_dc, self.old_bitmap);
                DeleteObject(self.bitmap);
            }
            if !self.mem_dc.is_null() {
                DeleteDC(self.mem_dc);
            }
            if !self.screen_dc.is_null() {
                ReleaseDC(ptr::null_mut(), self.screen_dc);
            }
        }
    }
}
