use std::path::{Path, PathBuf};
use std::ptr;

use windows_sys::Win32::Foundation::{HWND, POINT, RECT};
use windows_sys::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromPoint, MonitorFromWindow, HMONITOR, MONITORINFO,
    MONITOR_DEFAULTTONEAREST, MONITOR_DEFAULTTOPRIMARY,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::Shell::{
    DragFinish, DragQueryFileW, ShellExecuteW, HDROP,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetCursorPos, GetSystemMetrics, GetWindowRect, LoadIconW, MessageBoxW, HICON, IDI_APPLICATION,
    MB_ICONERROR, MB_ICONINFORMATION, MB_OK, SM_CXSCREEN, SM_CYSCREEN, SM_CXVIRTUALSCREEN,
    SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SW_SHOWNORMAL,
};

pub fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(std::iter::once(0)).collect()
}

pub unsafe fn app_icon() -> HICON {
    let module = GetModuleHandleW(ptr::null());
    let icon = LoadIconW(module, 1usize as *const u16);
    if icon.is_null() {
        LoadIconW(ptr::null_mut(), IDI_APPLICATION)
    } else {
        icon
    }
}

pub unsafe fn dropped_path(hdrop: HDROP) -> Option<PathBuf> {
    if hdrop.is_null() {
        return None;
    }
    let length = DragQueryFileW(hdrop, 0, ptr::null_mut(), 0);
    if length == 0 {
        DragFinish(hdrop);
        return None;
    }
    let mut buffer = vec![0u16; length as usize + 1];
    let written = DragQueryFileW(hdrop, 0, buffer.as_mut_ptr(), buffer.len() as u32);
    DragFinish(hdrop);
    if written == 0 {
        return None;
    }
    let end = buffer
        .iter()
        .position(|&value| value == 0)
        .unwrap_or(buffer.len());
    Some(PathBuf::from(String::from_utf16_lossy(&buffer[..end])))
}

pub unsafe fn cursor_pos() -> POINT {
    let mut point = POINT { x: 0, y: 0 };
    GetCursorPos(&mut point);
    point
}

pub unsafe fn window_rect(hwnd: HWND) -> RECT {
    let mut rect = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    GetWindowRect(hwnd, &mut rect);
    rect
}

pub unsafe fn work_area(hwnd: HWND) -> RECT {
    let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
    monitor_work(monitor)
}

pub unsafe fn primary_work_area() -> RECT {
    let monitor = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
    monitor_work(monitor)
}

unsafe fn monitor_work(monitor: HMONITOR) -> RECT {
    if !monitor.is_null() {
        let mut info: MONITORINFO = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(monitor, &mut info) != 0 {
            return info.rcWork;
        }
    }
    RECT {
        left: 0,
        top: 0,
        right: GetSystemMetrics(SM_CXSCREEN),
        bottom: GetSystemMetrics(SM_CYSCREEN),
    }
}

pub unsafe fn virtual_screen() -> RECT {
    let x = GetSystemMetrics(SM_XVIRTUALSCREEN);
    let y = GetSystemMetrics(SM_YVIRTUALSCREEN);
    let w = GetSystemMetrics(SM_CXVIRTUALSCREEN);
    let h = GetSystemMetrics(SM_CYVIRTUALSCREEN);
    RECT {
        left: x,
        top: y,
        right: x + w,
        bottom: y + h,
    }
}

pub unsafe fn clamp_position(x: i32, y: i32, width: i32, height: i32) -> (i32, i32) {
    let screen = virtual_screen();
    let margin = 32;
    let min_x = screen.left - width + margin;
    let max_x = screen.right - margin;
    let min_y = screen.top;
    let max_y = screen.bottom - margin;
    let cx = if max_x < min_x {
        screen.left
    } else {
        x.clamp(min_x, max_x)
    };
    let cy = if max_y < min_y {
        screen.top
    } else {
        y.clamp(min_y, max_y)
    };
    let _ = height;
    (cx, cy)
}

pub unsafe fn dpi_scale(hwnd: HWND) -> f32 {
    let dpi = GetDpiForWindow(hwnd);
    if dpi == 0 {
        1.0
    } else {
        dpi as f32 / 96.0
    }
}

pub unsafe fn message_box_error(hwnd: HWND, text: &str) {
    let text = wide(text);
    let title = wide("DeskPet");
    MessageBoxW(hwnd, text.as_ptr(), title.as_ptr(), MB_OK | MB_ICONERROR);
}

pub unsafe fn message_box_info(hwnd: HWND, text: &str) {
    message_box_info_titled(hwnd, "DeskPet", text);
}

pub unsafe fn message_box_info_titled(hwnd: HWND, title: &str, text: &str) {
    let text = wide(text);
    let title = wide(title);
    MessageBoxW(hwnd, text.as_ptr(), title.as_ptr(), MB_OK | MB_ICONINFORMATION);
}

pub unsafe fn open_path(path: &Path) {
    let operation = wide("open");
    let file = wide(&path.to_string_lossy());
    ShellExecuteW(
        ptr::null_mut(),
        operation.as_ptr(),
        file.as_ptr(),
        ptr::null(),
        ptr::null(),
        SW_SHOWNORMAL,
    );
}
