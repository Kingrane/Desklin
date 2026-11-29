use std::ptr;

use windows_sys::Win32::Foundation::{HWND, POINT};
use windows_sys::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY,
    NOTIFYICONDATAW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyMenu, GetCursorPos, PostMessageW, SetForegroundWindow,
    TrackPopupMenu, MF_CHECKED, MF_GRAYED, MF_POPUP, MF_SEPARATOR, MF_STRING, TPM_NONOTIFY,
    TPM_RETURNCMD, TPM_RIGHTBUTTON, WM_APP, WM_NULL,
};

pub const WM_TRAY: u32 = WM_APP + 1;

pub const ID_SETTINGS: usize = 1000;
pub const ID_OPEN_PETS: usize = 1001;
pub const ID_RELOAD: usize = 1002;
pub const ID_EXIT: usize = 1003;
pub const ID_RETURN: usize = 1004;
pub const ID_LOCK: usize = 1005;
pub const ID_HIDE: usize = 1006;
pub const ID_PET_BASE: usize = 2000;

pub struct Tray {
    nid: NOTIFYICONDATAW,
    added: bool,
}

impl Tray {
    pub fn new(hwnd: HWND) -> Self {
        unsafe {
            let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
            nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
            nid.hWnd = hwnd;
            nid.uID = 1;
            nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
            nid.uCallbackMessage = WM_TRAY;
            nid.hIcon = crate::win::app_icon();
            fill_tip(&mut nid.szTip, crate::config::APP_NAME);
            let added = Shell_NotifyIconW(NIM_ADD, &nid) != 0;
            Self { nid, added }
        }
    }

    pub fn set_tip(&mut self, text: &str) {
        fill_tip(&mut self.nid.szTip, text);
        if self.added {
            unsafe {
                Shell_NotifyIconW(NIM_MODIFY, &self.nid);
            }
        }
    }

    pub fn remove(&mut self) {
        if self.added {
            unsafe {
                Shell_NotifyIconW(NIM_DELETE, &self.nid);
            }
            self.added = false;
        }
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        self.remove();
    }
}

fn fill_tip(buffer: &mut [u16; 128], text: &str) {
    let short: String = text.chars().take(120).collect();
    let mut wide = crate::win::wide(&short);
    if wide.len() > 128 {
        wide.truncate(127);
        wide.push(0);
    }
    buffer.fill(0);
    let n = wide.len().min(128);
    buffer[..n].copy_from_slice(&wide[..n]);
}

pub fn show_menu(hwnd: HWND) {
    unsafe {
        let point = {
            let mut point = POINT { x: 0, y: 0 };
            GetCursorPos(&mut point);
            point
        };

        let data = crate::app::with_app(|app| {
            (
                app.pet_menu_names(),
                app.selected_pet_index(),
                app.click_through(),
                app.hidden(),
            )
        });
        let (names, selected, click_through, hidden) = data.unwrap_or_default();

        let menu = CreatePopupMenu();
        let submenu = CreatePopupMenu();
        if menu.is_null() || submenu.is_null() {
            if !menu.is_null() {
                DestroyMenu(menu);
            }
            if !submenu.is_null() {
                DestroyMenu(submenu);
            }
            return;
        }

        if names.is_empty() {
            let empty = crate::win::wide("Питомцев нет");
            AppendMenuW(submenu, MF_STRING | MF_GRAYED, 0, empty.as_ptr());
        } else {
            for (i, name) in names.iter().enumerate() {
                let label = crate::win::wide(name);
                let mut flags = MF_STRING;
                if selected == Some(i) {
                    flags |= MF_CHECKED;
                }
                AppendMenuW(submenu, flags, ID_PET_BASE + i, label.as_ptr());
            }
        }

        let choose = crate::win::wide("Выбрать питомца");
        AppendMenuW(menu, MF_POPUP, submenu as usize, choose.as_ptr());
        AppendMenuW(menu, MF_SEPARATOR, 0, ptr::null());

        let back = crate::win::wide("Вернуть на экран");
        AppendMenuW(menu, MF_STRING, ID_RETURN, back.as_ptr());
        let mut lock_flags = MF_STRING;
        if click_through {
            lock_flags |= MF_CHECKED;
        }
        let lock = crate::win::wide("Зафиксировать (пропускать клики)");
        AppendMenuW(menu, lock_flags, ID_LOCK, lock.as_ptr());
        let hide_label = if hidden {
            "Показать питомца"
        } else {
            "Скрыть питомца"
        };
        let hide = crate::win::wide(hide_label);
        AppendMenuW(menu, MF_STRING, ID_HIDE, hide.as_ptr());
        AppendMenuW(menu, MF_SEPARATOR, 0, ptr::null());

        let settings = crate::win::wide("Настройки");
        AppendMenuW(menu, MF_STRING, ID_SETTINGS, settings.as_ptr());
        let open = crate::win::wide("Открыть папку pets/");
        AppendMenuW(menu, MF_STRING, ID_OPEN_PETS, open.as_ptr());
        let reload = crate::win::wide("Перезагрузить питомцев");
        AppendMenuW(menu, MF_STRING, ID_RELOAD, reload.as_ptr());
        AppendMenuW(menu, MF_SEPARATOR, 0, ptr::null());
        let exit = crate::win::wide("Выход");
        AppendMenuW(menu, MF_STRING, ID_EXIT, exit.as_ptr());

        SetForegroundWindow(hwnd);
        let cmd = TrackPopupMenu(
            menu,
            TPM_RIGHTBUTTON | TPM_RETURNCMD | TPM_NONOTIFY,
            point.x,
            point.y,
            0,
            hwnd,
            ptr::null(),
        ) as usize;
        DestroyMenu(menu);
        PostMessageW(hwnd, WM_NULL, 0, 0);

        if cmd != 0 {
            let result = crate::app::with_app(|app| app.handle_menu(cmd));
            if let Some(Err(error)) = result {
                crate::win::message_box_error(hwnd, &error);
            }
        }
    }
}
