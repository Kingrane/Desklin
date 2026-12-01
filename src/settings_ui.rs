use std::ffi::c_void;
use std::path::PathBuf;
use std::ptr;

use windows_sys::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    CreateFontW, DeleteObject, GetSysColorBrush, SetBkMode, CLIP_DEFAULT_PRECIS,
    CLEARTYPE_QUALITY, COLOR_WINDOW, DEFAULT_CHARSET, DEFAULT_PITCH, FW_NORMAL, HBRUSH, HDC,
    HGDIOBJ, HFONT, OUT_DEFAULT_PRECIS, TRANSPARENT,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Controls::{
    InitCommonControlsEx, BST_CHECKED, BST_UNCHECKED, ICC_BAR_CLASSES, INITCOMMONCONTROLSEX,
    TBM_SETPOS, TBM_SETRANGE, TBM_SETTICFREQ, TBS_AUTOTICKS, TBS_HORZ,
};
use windows_sys::Win32::UI::Controls::Dialogs::{
    GetOpenFileNameW, OFN_FILEMUSTEXIST, OFN_NOCHANGEDIR, OFN_PATHMUSTEXIST, OPENFILENAMEW,
};
use windows_sys::Win32::UI::HiDpi::GetDpiForSystem;
use windows_sys::Win32::UI::Shell::{
    DragAcceptFiles, HDROP, ILFree, SHBrowseForFolderW, SHGetPathFromIDListW, BIF_RETURNONLYFSDIRS,
    BROWSEINFOW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AdjustWindowRectEx, BM_GETCHECK, BM_SETCHECK, BN_CLICKED, BS_AUTOCHECKBOX, BS_PUSHBUTTON,
    CBN_SELCHANGE, CB_ADDSTRING, CB_GETCURSEL, CB_RESETCONTENT, CB_SETCURSEL, CBS_DROPDOWNLIST,
    CreateWindowExW, CW_USEDEFAULT, DefWindowProcW, DestroyWindow, ES_AUTOVSCROLL, ES_MULTILINE,
    ES_WANTRETURN, GetDlgItem, GetWindowLongPtrW, GetWindowTextLengthW, GetWindowTextW,
    GWLP_USERDATA, IDC_ARROW, IsWindow, LoadCursorW, RegisterClassW, SendMessageW,
    SetForegroundWindow, SetWindowLongPtrW, SetWindowTextW, ShowWindow, SW_SHOW, WM_CLOSE,
    WM_COMMAND, WM_CTLCOLORBTN, WM_CTLCOLORSTATIC, WM_DROPFILES, WM_HSCROLL, WM_NCDESTROY,
    WM_SETFONT, WNDCLASSW, WS_BORDER, WS_CAPTION, WS_CHILD, WS_EX_CLIENTEDGE, WS_MINIMIZEBOX,
    WS_OVERLAPPED, WS_SYSMENU, WS_TABSTOP, WS_VISIBLE, WS_VSCROLL,
};

const SETTINGS_CLASS: &str = "DesklinSettings";
const TBM_GETPOS: u32 = 1024;
const SS_LEFT: u32 = 0;
const WIDTH: i32 = 480;
const HEIGHT: i32 = 626;

const ID_COMBO: usize = 4001;
const ID_RELOAD_BTN: usize = 4002;
const ID_IMPORT: usize = 4003;
const ID_OPEN_PETS: usize = 4004;
const ID_SCALE: usize = 4005;
const ID_SCALE_VALUE: usize = 4006;
const ID_FOLLOW: usize = 4007;
const ID_AUTOSTART: usize = 4008;
const ID_PHRASES: usize = 4009;
const ID_SAVE: usize = 4010;
const ID_CODEX_IMPORT: usize = 4011;
const ID_RESET: usize = 4012;
const ID_ANIM_SPEED: usize = 4013;
const ID_ANIM_SPEED_VALUE: usize = 4014;
const ID_HELP: usize = 4015;
const ID_SINGLE_INSTANCE: usize = 4016;
const ID_CLICK_THROUGH: usize = 4017;
const ID_ANIM_JUMP: usize = 4018;
const ID_ANIM_WAVE: usize = 4019;
const ID_ANIM_REVIEW: usize = 4020;

pub fn open(app: &mut crate::app::App) -> Result<(), String> {
    unsafe {
        if !app.settings.is_null() && IsWindow(app.settings) != 0 {
            SetForegroundWindow(app.settings);
            return Ok(());
        }

        let hinst = GetModuleHandleW(ptr::null());
        if hinst.is_null() {
            return Err("Не удалось получить HINSTANCE".to_string());
        }

        let class_name = crate::win::wide(SETTINGS_CLASS);
        let wc = WNDCLASSW {
            style: 0,
            lpfnWndProc: Some(settings_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinst,
            hIcon: crate::win::app_icon(),
            hCursor: LoadCursorW(ptr::null_mut(), IDC_ARROW),
            hbrBackground: (COLOR_WINDOW as usize + 1) as HBRUSH,
            lpszMenuName: ptr::null(),
            lpszClassName: class_name.as_ptr(),
        };
        RegisterClassW(&wc);
        init_common_controls();

        let dpi = GetDpiForSystem() as f32 / 96.0;
        let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX;
        let mut rect = RECT {
            left: 0,
            top: 0,
            right: (WIDTH as f32 * dpi).round() as i32,
            bottom: (HEIGHT as f32 * dpi).round() as i32,
        };
        AdjustWindowRectEx(&mut rect, style, 0, 0);
        let width = rect.right - rect.left;
        let height = rect.bottom - rect.top;
        let title = crate::win::wide(&format!("Настройки — {}", crate::config::APP_NAME));

        let hwnd = CreateWindowExW(
            0,
            class_name.as_ptr(),
            title.as_ptr(),
            style,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            width,
            height,
            ptr::null_mut(),
            ptr::null_mut(),
            hinst,
            ptr::null(),
        );
        if hwnd.is_null() {
            return Err("Не удалось создать окно настроек".to_string());
        }
        DragAcceptFiles(hwnd, 1);

        app.settings = hwnd;
        build_controls(hwnd, hinst, dpi, app);
        ShowWindow(hwnd, SW_SHOW);
        SetForegroundWindow(hwnd);
    }
    Ok(())
}

unsafe fn init_common_controls() {
    let settings = INITCOMMONCONTROLSEX {
        dwSize: std::mem::size_of::<INITCOMMONCONTROLSEX>() as u32,
        dwICC: ICC_BAR_CLASSES,
    };
    InitCommonControlsEx(&settings);
}

unsafe fn build_controls(parent: HWND, hinst: HINSTANCE, dpi: f32, app: &crate::app::App) {
    let s = |value: i32| ((value as f32) * dpi).round() as i32;
    let face = crate::win::wide("Segoe UI");
    let font = CreateFontW(
        -s(12),
        0,
        0,
        0,
        FW_NORMAL as i32,
        0,
        0,
        0,
        DEFAULT_CHARSET as u32,
        OUT_DEFAULT_PRECIS as u32,
        CLIP_DEFAULT_PRECIS as u32,
        CLEARTYPE_QUALITY as u32,
        DEFAULT_PITCH as u32,
        face.as_ptr(),
    );
    if !font.is_null() {
        SetWindowLongPtrW(parent, GWLP_USERDATA, font as isize);
    }

    add_control(
        parent, hinst, "STATIC", "Питомец:", SS_LEFT as u32, 0,
        s(16), s(16), s(72), s(22), 0, font,
    );

    let combo = add_control(
        parent,
        hinst,
        "COMBOBOX",
        "",
        (CBS_DROPDOWNLIST as u32) | WS_VSCROLL | WS_TABSTOP,
        WS_EX_CLIENTEDGE,
        s(92),
        s(12),
        s(220),
        s(220),
        ID_COMBO,
        font,
    );
    fill_pets(combo, app);

    add_control(
        parent, hinst, "BUTTON", "Обновить", (BS_PUSHBUTTON as u32) | WS_TABSTOP, 0,
        s(316), s(12), s(76), s(28), ID_RELOAD_BTN, font,
    );
    add_control(
        parent, hinst, "BUTTON", "?", (BS_PUSHBUTTON as u32) | WS_TABSTOP, 0,
        s(404), s(12), s(28), s(28), ID_HELP, font,
    );
    add_control(
        parent, hinst, "BUTTON", "Добавить файл/ZIP", (BS_PUSHBUTTON as u32) | WS_TABSTOP, 0,
        s(16), s(50), s(150), s(30), ID_IMPORT, font,
    );
    add_control(
        parent, hinst, "BUTTON", "Импорт из Codex", (BS_PUSHBUTTON as u32) | WS_TABSTOP, 0,
        s(174), s(50), s(150), s(30), ID_CODEX_IMPORT, font,
    );
    add_control(
        parent, hinst, "BUTTON", "Открыть папку pets/", (BS_PUSHBUTTON as u32) | WS_TABSTOP, 0,
        s(332), s(50), s(140), s(30), ID_OPEN_PETS, font,
    );

    add_control(
        parent,
        hinst,
        "STATIC",
        "Перетащи .zip, папку из Codex, .gif или .png прямо на питомца",
        SS_LEFT as u32,
        0,
        s(16),
        s(92),
        s(452),
        s(20),
        0,
        font,
    );

    add_control(
        parent, hinst, "STATIC", "Масштаб:", SS_LEFT as u32, 0,
        s(16), s(124), s(80), s(22), 0, font,
    );
    let slider = add_control(
        parent,
        hinst,
        "msctls_trackbar32",
        "",
        ((TBS_HORZ | TBS_AUTOTICKS) as u32) | WS_TABSTOP,
        0,
        s(100),
        s(116),
        s(260),
        s(32),
        ID_SCALE,
        font,
    );
    let range = (200u32 << 16) | 50u32;
    SendMessageW(slider, TBM_SETRANGE, 1, range as isize);
    SendMessageW(slider, TBM_SETTICFREQ, 10, 0);
    let position = (app.scale() * 100.0).round() as isize;
    SendMessageW(slider, TBM_SETPOS, 1, position);
    let scale_text = crate::win::wide(&format!("{}%", (app.scale() * 100.0).round() as i32));
    add_control(
        parent, hinst, "STATIC", &String::from_utf16_lossy(
            &scale_text[..scale_text.len().saturating_sub(1)],
        ), SS_LEFT as u32, 0,
        s(368), s(124), s(80), s(22), ID_SCALE_VALUE, font,
    );

    add_control(
        parent, hinst, "STATIC", "Скорость анимации:", SS_LEFT as u32, 0,
        s(16), s(160), s(136), s(22), 0, font,
    );
    let speed_slider = add_control(
        parent,
        hinst,
        "msctls_trackbar32",
        "",
        ((TBS_HORZ | TBS_AUTOTICKS) as u32) | WS_TABSTOP,
        0,
        s(150),
        s(152),
        s(210),
        s(32),
        ID_ANIM_SPEED,
        font,
    );
    let speed_range = (200u32 << 16) | 50u32;
    SendMessageW(speed_slider, TBM_SETRANGE, 1, speed_range as isize);
    SendMessageW(speed_slider, TBM_SETTICFREQ, 25, 0);
    let speed_position = (app.animation_speed() * 100.0).round() as isize;
    SendMessageW(speed_slider, TBM_SETPOS, 1, speed_position);
    let speed_text = crate::win::wide(&format!("{:.1}x", app.animation_speed()));
    add_control(
        parent, hinst, "STATIC", &String::from_utf16_lossy(
            &speed_text[..speed_text.len().saturating_sub(1)],
        ), SS_LEFT as u32, 0,
        s(368), s(160), s(80), s(22), ID_ANIM_SPEED_VALUE, font,
    );

    let follow = add_control(
        parent,
        hinst,
        "BUTTON",
        "Следить глазами за курсором",
        (BS_AUTOCHECKBOX as u32) | WS_TABSTOP,
        0,
        s(16),
        s(190),
        s(340),
        s(24),
        ID_FOLLOW,
        font,
    );
    SendMessageW(
        follow,
        BM_SETCHECK,
        if app.follow_cursor() {
            BST_CHECKED as usize
        } else {
            BST_UNCHECKED as usize
        },
        0,
    );

    let autostart = add_control(
        parent,
        hinst,
        "BUTTON",
        "Запускать вместе с Windows",
        (BS_AUTOCHECKBOX as u32) | WS_TABSTOP,
        0,
        s(16),
        s(214),
        s(448),
        s(24),
        ID_AUTOSTART,
        font,
    );
    SendMessageW(
        autostart,
        BM_SETCHECK,
        if crate::app::autostart_enabled() {
            BST_CHECKED as usize
        } else {
            BST_UNCHECKED as usize
        },
        0,
    );

    let single = add_control(
        parent,
        hinst,
        "BUTTON",
        "Один экземпляр (второй запуск не создаёт нового питомца)",
        (BS_AUTOCHECKBOX as u32) | WS_TABSTOP,
        0,
        s(16),
        s(240),
        s(448),
        s(24),
        ID_SINGLE_INSTANCE,
        font,
    );
    SendMessageW(
        single,
        BM_SETCHECK,
        if app.single_instance() {
            BST_CHECKED as usize
        } else {
            BST_UNCHECKED as usize
        },
        0,
    );

    let click_through = add_control(
        parent,
        hinst,
        "BUTTON",
        "Зафиксировать (пропускать клики)",
        (BS_AUTOCHECKBOX as u32) | WS_TABSTOP,
        0,
        s(16),
        s(266),
        s(448),
        s(24),
        ID_CLICK_THROUGH,
        font,
    );
    SendMessageW(
        click_through,
        BM_SETCHECK,
        if app.click_through() {
            BST_CHECKED as usize
        } else {
            BST_UNCHECKED as usize
        },
        0,
    );

    let jump_box = add_control(
        parent, hinst, "BUTTON", "Прыжок по клику",
        (BS_AUTOCHECKBOX as u32) | WS_TABSTOP, 0,
        s(16), s(292), s(200), s(24), ID_ANIM_JUMP, font,
    );
    SendMessageW(
        jump_box,
        BM_SETCHECK,
        if app.allow_jump() { BST_CHECKED as usize } else { BST_UNCHECKED as usize },
        0,
    );

    let wave_box = add_control(
        parent, hinst, "BUTTON", "Махать при наведении",
        (BS_AUTOCHECKBOX as u32) | WS_TABSTOP, 0,
        s(16), s(316), s(230), s(24), ID_ANIM_WAVE, font,
    );
    SendMessageW(
        wave_box,
        BM_SETCHECK,
        if app.allow_wave() { BST_CHECKED as usize } else { BST_UNCHECKED as usize },
        0,
    );

    let review_box = add_control(
        parent, hinst, "BUTTON", "Иногда показывать review",
        (BS_AUTOCHECKBOX as u32) | WS_TABSTOP, 0,
        s(16), s(340), s(300), s(24), ID_ANIM_REVIEW, font,
    );
    SendMessageW(
        review_box,
        BM_SETCHECK,
        if app.allow_review() { BST_CHECKED as usize } else { BST_UNCHECKED as usize },
        0,
    );

    add_control(
        parent, hinst, "STATIC", "Фразы (одна на строку):", SS_LEFT as u32, 0,
        s(16), s(370), s(300), s(22), 0, font,
    );

    let phrases = add_control(
        parent,
        hinst,
        "EDIT",
        "",
        ((ES_MULTILINE | ES_AUTOVSCROLL | ES_WANTRETURN) as u32)
            | WS_BORDER
            | WS_VSCROLL
            | WS_TABSTOP,
        WS_EX_CLIENTEDGE,
        s(16),
        s(394),
        s(448),
        s(130),
        ID_PHRASES,
        font,
    );
    let phrases_text = crate::win::wide(&app.phrases_text());
    SetWindowTextW(phrases, phrases_text.as_ptr());

    add_control(
        parent, hinst, "BUTTON", "Сохранить фразы", (BS_PUSHBUTTON as u32) | WS_TABSTOP, 0,
        s(16), s(530), s(170), s(30), ID_SAVE, font,
    );
    add_control(
        parent,
        hinst,
        "BUTTON",
        "Сбросить на дефолтные",
        (BS_PUSHBUTTON as u32) | WS_TABSTOP,
        0,
        s(194),
        s(530),
        s(190),
        s(30),
        ID_RESET,
        font,
    );
    let data_path = format!("Данные: {}", app.data_dir().display());
    add_control(
        parent,
        hinst,
        "STATIC",
        &data_path,
        SS_LEFT as u32,
        0,
        s(16),
        s(564),
        s(448),
        s(20),
        0,
        font,
    );
    let phrases_path = format!("Фразы: {}", app.phrases_path().display());
    add_control(
        parent,
        hinst,
        "STATIC",
        &phrases_path,
        SS_LEFT as u32,
        0,
        s(16),
        s(584),
        s(448),
        s(20),
        0,
        font,
    );
    add_control(
        parent,
        hinst,
        "STATIC",
        "Питомцы: папка pets/ внутри папки данных.",
        SS_LEFT as u32,
        0,
        s(16),
        s(604),
        s(448),
        s(20),
        0,
        font,
    );
}

unsafe fn add_control(
    parent: HWND,
    hinst: HINSTANCE,
    class: &str,
    text: &str,
    style: u32,
    ex_style: u32,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    id: usize,
    font: HFONT,
) -> HWND {
    let class_name = crate::win::wide(class);
    let text_value = crate::win::wide(text);
    let hwnd = CreateWindowExW(
        ex_style,
        class_name.as_ptr(),
        text_value.as_ptr(),
        WS_CHILD | WS_VISIBLE | style,
        x,
        y,
        width,
        height,
        parent,
        id as *mut c_void,
        hinst,
        ptr::null(),
    );
    if !hwnd.is_null() && !font.is_null() {
        SendMessageW(hwnd, WM_SETFONT, font as usize, 1);
    }
    hwnd
}

unsafe fn fill_pets(combo: HWND, app: &crate::app::App) {
    if combo.is_null() {
        return;
    }
    SendMessageW(combo, CB_RESETCONTENT, 0, 0);
    for name in app.pet_names() {
        let text = crate::win::wide(&name);
        SendMessageW(combo, CB_ADDSTRING, 0, text.as_ptr() as isize);
    }
    if let Some(index) = app.selected_pet_index() {
        SendMessageW(combo, CB_SETCURSEL, index, 0);
    } else {
        SendMessageW(combo, CB_SETCURSEL, usize::MAX, 0);
    }
}

unsafe fn refresh_combo(owner: HWND) {
    let combo = GetDlgItem(owner, ID_COMBO as i32);
    crate::app::with_app(|app| fill_pets(combo, app));
}

unsafe fn get_text(hwnd: HWND) -> String {
    let length = GetWindowTextLengthW(hwnd);
    if length <= 0 {
        return String::new();
    }
    let mut buffer = vec![0u16; length as usize + 1];
    let written = GetWindowTextW(hwnd, buffer.as_mut_ptr(), buffer.len() as i32);
    if written <= 0 {
        return String::new();
    }
    String::from_utf16_lossy(&buffer[..written as usize])
}

unsafe fn pick_file(owner: HWND) -> Option<String> {
    let mut buffer = [0u16; 1024];
    let filter_text = "Питомцы (*.zip;*.gif;*.png;*.webp)\0*.zip;*.gif;*.png;*.webp\0Все файлы (*.*)\0*.*\0";
    let mut filter: Vec<u16> = filter_text.encode_utf16().collect();
    filter.push(0);
    let title = crate::win::wide("Добавить питомца");

    let mut ofn: OPENFILENAMEW = std::mem::zeroed();
    ofn.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
    ofn.hwndOwner = owner;
    ofn.lpstrFilter = filter.as_ptr();
    ofn.lpstrFile = buffer.as_mut_ptr();
    ofn.nMaxFile = buffer.len() as u32;
    ofn.lpstrTitle = title.as_ptr();
    ofn.Flags = OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR;

    if GetOpenFileNameW(&mut ofn) == 0 {
        return None;
    }

    let length = buffer
        .iter()
        .position(|&character| character == 0)
        .unwrap_or(buffer.len());
    Some(String::from_utf16_lossy(&buffer[..length]))
}

unsafe fn import_dirs(owner: HWND, dirs: &[PathBuf]) {
    let mut imported = 0usize;
    let mut last_error = None;
    for dir in dirs {
        match crate::app::with_app(|app| app.import_path(dir)) {
            Some(Ok(_)) => imported += 1,
            Some(Err(error)) => last_error = Some(error),
            None => {}
        }
    }
    if imported == 0 {
        let text = last_error.unwrap_or_else(|| "Питомцы не найдены".to_string());
        crate::win::message_box_error(owner, &text);
        return;
    }
    refresh_combo(owner);
    crate::app::with_app(|app| app.announce("Новый друг установлен!"));
    crate::win::message_box_info(owner, &format!("Импортировано питомцев: {imported}"));
}

unsafe fn pick_folder(owner: HWND) -> Option<PathBuf> {
    let mut display = [0u16; 260];
    let mut info: BROWSEINFOW = std::mem::zeroed();
    info.hwndOwner = owner;
    info.pszDisplayName = display.as_mut_ptr();
    let title = crate::win::wide("Папка с питомцами Codex");
    info.lpszTitle = title.as_ptr();
    info.ulFlags = BIF_RETURNONLYFSDIRS;

    let pidl = SHBrowseForFolderW(&info);
    if pidl.is_null() {
        return None;
    }
    let mut path = [0u16; 1024];
    let ok = SHGetPathFromIDListW(pidl, path.as_mut_ptr());
    ILFree(pidl);
    if ok == 0 {
        return None;
    }
    let end = path
        .iter()
        .position(|&value| value == 0)
        .unwrap_or(path.len());
    Some(PathBuf::from(String::from_utf16_lossy(&path[..end])))
}

unsafe extern "system" fn settings_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_COMMAND => {
            let id = (wparam & 0xFFFF) as usize;
            let code = ((wparam >> 16) & 0xFFFF) as u32;
            match id {
                ID_IMPORT if code == BN_CLICKED => {
                    if let Some(path) = pick_file(hwnd) {
                        let result = crate::app::with_app(|app| {
                            app.import_path(std::path::Path::new(&path))
                        });
                        match result {
                            Some(Ok(_)) => refresh_combo(hwnd),
                            Some(Err(error)) => crate::win::message_box_error(hwnd, &error),
                            None => {}
                        }
                    }
                }
                ID_HELP if code == BN_CLICKED => {
                    crate::win::message_box_info_titled(
                        hwnd,
                        "Как добавить питомца",
                        "Три способа добавить питомца:\n\n\
                         1. Перетащите .zip, папку с питомцем,\n   .gif или .png прямо на питомца.\n\
                         2. Нажмите «Импорт из Codex» —\n   Desklin сам найдёт питомцев.\n\
                         3. Нажмите «Открыть папку pets/» и положите\n   туда папку питомца. Внутри — manifest.json\n   или spritesheet.webp.\n\n\
                         После импорта питомец появится в списке «Питомец».",
                    );
                }
                ID_CODEX_IMPORT if code == BN_CLICKED => {
                    let mut dirs = crate::pet_loader::find_codex_pets();
                    if dirs.is_empty() {
                        if let Some(root) = pick_folder(hwnd) {
                            dirs = crate::pet_loader::find_pet_dirs_in(&root);
                        }
                    }
                    if dirs.is_empty() {
                        crate::win::message_box_error(
                            hwnd,
                            "Питомцы Codex не найдены. Перетащи папку с питомцем в это окно.",
                        );
                    } else {
                        import_dirs(hwnd, &dirs);
                    }
                }
                ID_OPEN_PETS if code == BN_CLICKED => {
                    let result = crate::app::with_app(|app| {
                        app.handle_menu(crate::tray::ID_OPEN_PETS)
                    });
                    if let Some(Err(error)) = result {
                        crate::win::message_box_error(hwnd, &error);
                    }
                }
                ID_RELOAD_BTN if code == BN_CLICKED => {
                    let result = crate::app::with_app(|app| app.reload());
                    match result {
                        Some(Ok(())) => refresh_combo(hwnd),
                        Some(Err(error)) => crate::win::message_box_error(hwnd, &error),
                        None => {}
                    }
                }
                ID_SAVE if code == BN_CLICKED => {
                    let edit = GetDlgItem(hwnd, ID_PHRASES as i32);
                    let text = get_text(edit);
                    let result = crate::app::with_app(|app| app.save_phrases(&text));
                    match result {
                        Some(Ok(())) => crate::win::message_box_info(hwnd, "Фразы сохранены."),
                        Some(Err(error)) => crate::win::message_box_error(hwnd, &error),
                        None => {}
                    }
                }
                ID_RESET if code == BN_CLICKED => {
                    let result = crate::app::with_app(|app| app.reset_phrases());
                    match result {
                        Some(Ok(text)) => {
                            let edit = GetDlgItem(hwnd, ID_PHRASES as i32);
                            let text = crate::win::wide(&text);
                            SetWindowTextW(edit, text.as_ptr());
                        }
                        Some(Err(error)) => crate::win::message_box_error(hwnd, &error),
                        None => {}
                    }
                }
                ID_FOLLOW if code == BN_CLICKED => {
                    let check = GetDlgItem(hwnd, ID_FOLLOW as i32);
                    let checked = SendMessageW(check, BM_GETCHECK, 0, 0) as u32 == BST_CHECKED;
                    crate::app::with_app(|app| app.set_follow_cursor(checked));
                }
                ID_AUTOSTART if code == BN_CLICKED => {
                    let check = GetDlgItem(hwnd, ID_AUTOSTART as i32);
                    let checked = SendMessageW(check, BM_GETCHECK, 0, 0) as u32 == BST_CHECKED;
                    if let Err(error) = crate::app::set_autostart(checked) {
                        let revert = if checked { BST_UNCHECKED } else { BST_CHECKED };
                        SendMessageW(check, BM_SETCHECK, revert as usize, 0);
                        crate::win::message_box_error(hwnd, &error);
                    }
                }
                ID_SINGLE_INSTANCE if code == BN_CLICKED => {
                    let check = GetDlgItem(hwnd, ID_SINGLE_INSTANCE as i32);
                    let checked = SendMessageW(check, BM_GETCHECK, 0, 0) as u32 == BST_CHECKED;
                    let result =
                        crate::app::with_app(|app| app.set_single_instance(checked));
                    if let Some(Err(error)) = result {
                        let revert = if checked { BST_UNCHECKED } else { BST_CHECKED };
                        SendMessageW(check, BM_SETCHECK, revert as usize, 0);
                        crate::win::message_box_error(hwnd, &error);
                    }
                }
                ID_CLICK_THROUGH if code == BN_CLICKED => {
                    let check = GetDlgItem(hwnd, ID_CLICK_THROUGH as i32);
                    let checked = SendMessageW(check, BM_GETCHECK, 0, 0) as u32 == BST_CHECKED;
                    crate::app::with_app(|app| app.set_click_through(checked));
                }
                ID_ANIM_JUMP if code == BN_CLICKED => {
                    let check = GetDlgItem(hwnd, ID_ANIM_JUMP as i32);
                    let checked = SendMessageW(check, BM_GETCHECK, 0, 0) as u32 == BST_CHECKED;
                    crate::app::with_app(|app| app.set_allow_jump(checked));
                }
                ID_ANIM_WAVE if code == BN_CLICKED => {
                    let check = GetDlgItem(hwnd, ID_ANIM_WAVE as i32);
                    let checked = SendMessageW(check, BM_GETCHECK, 0, 0) as u32 == BST_CHECKED;
                    crate::app::with_app(|app| app.set_allow_wave(checked));
                }
                ID_ANIM_REVIEW if code == BN_CLICKED => {
                    let check = GetDlgItem(hwnd, ID_ANIM_REVIEW as i32);
                    let checked = SendMessageW(check, BM_GETCHECK, 0, 0) as u32 == BST_CHECKED;
                    crate::app::with_app(|app| app.set_allow_review(checked));
                }
                ID_COMBO if code == CBN_SELCHANGE => {
                    let combo = GetDlgItem(hwnd, ID_COMBO as i32);
                    let selection = SendMessageW(combo, CB_GETCURSEL, 0, 0);
                    if selection >= 0 {
                        let result =
                            crate::app::with_app(|app| app.select_pet(selection as usize));
                        if let Some(Err(error)) = result {
                            crate::win::message_box_error(hwnd, &error);
                            refresh_combo(hwnd);
                        }
                    }
                }
                _ => {}
            }
            0
        }
        WM_HSCROLL => {
            let slider = GetDlgItem(hwnd, ID_SCALE as i32);
            if lparam as HWND == slider {
                let position = SendMessageW(slider, TBM_GETPOS, 0, 0) as i32;
                let label = GetDlgItem(hwnd, ID_SCALE_VALUE as i32);
                let text = crate::win::wide(&format!("{position}%"));
                SetWindowTextW(label, text.as_ptr());
                crate::app::with_app(|app| app.set_scale(position as f32 / 100.0));
            }
            let speed_slider = GetDlgItem(hwnd, ID_ANIM_SPEED as i32);
            if lparam as HWND == speed_slider {
                let position = SendMessageW(speed_slider, TBM_GETPOS, 0, 0) as i32;
                let label = GetDlgItem(hwnd, ID_ANIM_SPEED_VALUE as i32);
                let text = crate::win::wide(&format!("{:.1}x", position as f32 / 100.0));
                SetWindowTextW(label, text.as_ptr());
                crate::app::with_app(|app| app.set_animation_speed(position as f32 / 100.0));
            }
            0
        }
        WM_CTLCOLORSTATIC | WM_CTLCOLORBTN => {
            let hdc = wparam as HDC;
            SetBkMode(hdc, TRANSPARENT as i32);
            GetSysColorBrush(COLOR_WINDOW as i32) as LRESULT
        }
        WM_DROPFILES => {
            if let Some(path) = crate::win::dropped_path(wparam as HDROP) {
                match crate::app::with_app(|app| app.import_path(&path)) {
                    Some(Ok(_)) => {
                        refresh_combo(hwnd);
                        crate::app::with_app(|app| app.announce("Новый друг установлен!"));
                    }
                    Some(Err(error)) => crate::win::message_box_error(hwnd, &error),
                    None => {}
                }
            }
            0
        }
        WM_CLOSE => {
            DestroyWindow(hwnd);
            0
        }
        WM_NCDESTROY => {
            let font = GetWindowLongPtrW(hwnd, GWLP_USERDATA);
            if font != 0 {
                DeleteObject(font as HGDIOBJ);
            }
            crate::app::with_app(|app| {
                if app.settings == hwnd {
                    app.settings = ptr::null_mut();
                }
            });
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}
