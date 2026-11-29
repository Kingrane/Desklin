use std::path::{Path, PathBuf};
use std::ptr;

use windows_sys::Win32::Foundation::{
    CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE, HWND, POINT, RECT,
};
use windows_sys::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromPoint, MonitorFromRect, MonitorFromWindow, HMONITOR,
    MONITORINFO, MONITOR_DEFAULTTONEAREST, MONITOR_DEFAULTTOPRIMARY,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::Shell::{
    DragFinish, DragQueryFileW, ShellExecuteW, HDROP,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    FindWindowW, GetCursorPos, GetSystemMetrics, GetWindowRect, LoadIconW, MessageBoxW, HICON,
    IDI_APPLICATION, MB_ICONERROR, MB_ICONINFORMATION, MB_OK, SM_CXSCREEN, SM_CYSCREEN,
    SW_SHOWNORMAL,
};

const BOTTOM_OVERLAP: i32 = 8;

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

pub unsafe fn find_window(class_name: &str) -> HWND {
    let class_name = wide(class_name);
    FindWindowW(class_name.as_ptr(), ptr::null())
}

pub unsafe fn acquire_single_instance() -> Result<Option<HANDLE>, String> {
    let name = wide(&format!(
        "Local\\{}_SingleInstance",
        crate::config::APP_NAME
    ));
    let handle = CreateMutexW(ptr::null(), 1, name.as_ptr());
    if handle.is_null() {
        return Err(format!(
            "Не удалось создать мьютекс (код {})",
            GetLastError()
        ));
    }
    if GetLastError() == ERROR_ALREADY_EXISTS {
        CloseHandle(handle);
        Ok(None)
    } else {
        Ok(Some(handle))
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
    primary_rects().0
}

unsafe fn primary_rects() -> (RECT, RECT) {
    let monitor = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
    monitor_rects(monitor)
}

unsafe fn monitor_work(monitor: HMONITOR) -> RECT {
    monitor_rects(monitor).0
}

unsafe fn monitor_rects(monitor: HMONITOR) -> (RECT, RECT) {
    if !monitor.is_null() {
        let mut info: MONITORINFO = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(monitor, &mut info) != 0 {
            return (info.rcWork, info.rcMonitor);
        }
    }
    let screen = RECT {
        left: 0,
        top: 0,
        right: GetSystemMetrics(SM_CXSCREEN),
        bottom: GetSystemMetrics(SM_CYSCREEN),
    };
    (screen, screen)
}

pub unsafe fn is_position_visible(x: i32, y: i32, width: i32, height: i32) -> bool {
    let width = width.max(1);
    let height = height.max(1);
    let rect = RECT {
        left: x,
        top: y,
        right: x + width,
        bottom: y + height,
    };
    let monitor = MonitorFromRect(&rect, MONITOR_DEFAULTTONEAREST);
    let work = monitor_work(monitor);
    let overlap_w = (rect.right.min(work.right) - rect.left.max(work.left)).max(0);
    let overlap_h = (rect.bottom.min(work.bottom) - rect.top.max(work.top)).max(0);
    overlap_w * 2 >= width && overlap_h * 2 >= height
}

pub unsafe fn clamp_to_work_area(x: i32, y: i32, width: i32, height: i32) -> (i32, i32) {
    clamp_to_work_area_with_bottom(x, y, width, height, 0)
}

pub unsafe fn clamp_to_work_area_with_bottom(
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    bottom_inset: i32,
) -> (i32, i32) {
    let width = width.max(1);
    let height = height.max(1);
    let rect = RECT {
        left: x,
        top: y,
        right: x + width,
        bottom: y + height,
    };
    let monitor = MonitorFromRect(&rect, MONITOR_DEFAULTTONEAREST);
    let (work, area) = monitor_rects(monitor);
    let bottom_extra = (area.bottom - work.bottom).clamp(0, BOTTOM_OVERLAP);
    let max_bottom = (work.bottom + bottom_extra + bottom_inset.max(0)).min(area.bottom);
    let max_x = (work.right - width).max(work.left);
    let max_y = (max_bottom - height).max(work.top);
    (x.clamp(work.left, max_x), y.clamp(work.top, max_y))
}

pub unsafe fn place_window(
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    previous_height: i32,
    bottom_inset: i32,
) -> (i32, i32) {
    let width = width.max(1);
    let height = height.max(1);
    let previous_height = previous_height.max(1);
    let rect = RECT {
        left: x,
        top: y,
        right: x + width,
        bottom: y + previous_height,
    };
    let monitor = MonitorFromRect(&rect, MONITOR_DEFAULTTONEAREST);
    let (work, area) = monitor_rects(monitor);
    let bottom_extra = (area.bottom - work.bottom).clamp(0, BOTTOM_OVERLAP);
    let max_bottom = (work.bottom + bottom_extra + bottom_inset.max(0)).min(area.bottom);
    let max_y = (max_bottom - height).max(work.top);
    let y = if y + previous_height >= work.bottom {
        max_y
    } else {
        (y + previous_height - height).clamp(work.top, max_y)
    };
    let max_x = (work.right - width).max(work.left);
    (x.clamp(work.left, max_x), y)
}

pub unsafe fn primary_bottom_right(width: i32, height: i32) -> (i32, i32) {
    let (work, area) = primary_rects();
    let width = width.max(1);
    let height = height.max(1);
    let bottom_extra = (area.bottom - work.bottom).clamp(0, BOTTOM_OVERLAP);
    let x = (work.right - width - 24).max(work.left);
    let y = (work.bottom + bottom_extra - height).max(work.top);
    (x, y)
}

pub unsafe fn primary_center(width: i32, height: i32) -> (i32, i32) {
    let work = primary_work_area();
    let width = width.max(1);
    let height = height.max(1);
    let x = work.left + (work.right - work.left - width).max(0) / 2;
    let y = work.top + (work.bottom - work.top - height).max(0) / 2;
    (x, y)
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
    let title = wide(crate::config::APP_NAME);
    MessageBoxW(hwnd, text.as_ptr(), title.as_ptr(), MB_OK | MB_ICONERROR);
}

pub unsafe fn message_box_info(hwnd: HWND, text: &str) {
    message_box_info_titled(hwnd, crate::config::APP_NAME, text);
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
