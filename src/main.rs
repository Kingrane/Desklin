#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)]
mod app;
#[cfg(windows)]
mod bubble;
mod config;
#[cfg(target_os = "macos")]
mod mac;
mod pet;
mod pet_loader;
mod phrases;
mod renderer;
#[cfg(windows)]
mod settings_ui;
#[cfg(windows)]
mod tray;
#[cfg(windows)]
mod win;

#[cfg(windows)]
fn main() {
    use windows_sys::Win32::UI::HiDpi::{
        SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
    };

    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }

    if let Err(error) = app::run() {
        unsafe {
            win::message_box_error(std::ptr::null_mut(), &error);
        }
    }
}

#[cfg(target_os = "macos")]
fn main() {
    mac::run();
}
