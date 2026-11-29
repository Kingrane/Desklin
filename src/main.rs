#![windows_subsystem = "windows"]

mod app;
mod bubble;
mod config;
mod pet;
mod pet_loader;
mod phrases;
mod renderer;
mod settings_ui;
mod tray;
mod win;

use windows_sys::Win32::UI::HiDpi::{
    SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};

fn main() {
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }

    if let Err(error) = app::run() {
        unsafe {
            win::message_box_error(std::ptr::null_mut(), &error);
        }
    }
}
