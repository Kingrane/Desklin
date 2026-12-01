# DeskPet — инструкции для агента

## Что это
Лёгкий десктопный питомец для Windows (Rust + чистый Win32 API) и macOS (Rust + eframe/egui). Без Electron, Tauri, WebView2. Один портативный `.exe`, целевое потребление в простое — меньше 15 МБ ОЗУ. Питомец живёт в layered-окне поверх всех окон, реагирует на клик, перетаскивается, показывает облачко с фразами, управляется из трея и окна настроек.

## Сборка и запуск
Работаем в PowerShell. Rust в PATH по умолчанию может отсутствовать.

```powershell
$env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"
cargo check --message-format short
cargo build --release
```

Готовый файл:

```
D:\REDMI\vscodik\deskpet\target\x86_64-pc-windows-gnu\release\deskpet.exe
```

Путь содержит `x86_64-pc-windows-gnu`, потому что локально проект собирается на GNU-toolchain: MSVC Build Tools требуют UAC, а установка была отменена. Это зафиксировано в `rust-toolchain.toml` и `.cargo/config.toml`. Не переключай локальную сборку на MSVC без проверки наличия линковщика. CI собирает MSVC-вариант со статическим CRT явным `--target x86_64-pc-windows-msvc`.

macOS-часть проверяется кросс-компиляцией на Windows, запустить её здесь нельзя:

```powershell
cargo check --target aarch64-apple-darwin --message-format short
```

Таргет ставится через `rustup target add aarch64-apple-darwin`. Правка Windows-кода не должна ломать эту проверку, и наоборот.

Проверка запуска и памяти:

```powershell
$exe = "D:\REDMI\vscodik\deskpet\target\x86_64-pc-windows-gnu\release\deskpet.exe"
$p = Start-Process -FilePath $exe -WorkingDirectory (Split-Path $exe) -PassThru
Start-Sleep -Seconds 3
$p.Refresh()
"$([math]::Round($p.WorkingSet64 / 1MB, 2)) MB"
```

Закрывать приложение лучше через `WM_CLOSE` главному окну класса `DeskPetMain`, а не `Stop-Process`: так сохраняется конфиг и корректно завершается цикл сообщений.

## Структура
- `src/main.rs` — точка входа, `windows_subsystem = "windows"`, DPI awareness, запуск `app::run()`.
- `src/app.rs` — глобальное состояние `App`, главное окно, цикл сообщений, клик/драг, таймеры, меню, автозапуск, `with_app`.
- `src/bubble.rs` — отдельное layered-окно облачка, вёрстка и рендер текста через `ab_glyph`, fade in/out.
- `src/config.rs` — `Config` и `Paths`; конфиг лежит рядом с exe.
- `src/pet.rs` — модель питомца, кадры, отрисовка спрайтов/GIF/статики и встроенного процедурного кота.
- `build.rs` — генерация `.ico` из мини-кота и Win32-манифеста (Common-Controls v6, PerMonitorV2) через `winresource`.
- `src/pet_loader.rs` — сканирование `pets/`, Codex-спрайтшиты, GIF, PNG/WebP, ZIP-импорт, импорт папок, поиск Codex-питомцев.
- `src/phrases.rs` — словарь фраз, миграция старого дефолтного `phrases.txt`, `phrases.txt`.
- `src/renderer.rs` — `Canvas` (RGBA, блендинг, фигуры) и `Layered` (DIB, premultiplied BGRA, `UpdateLayeredWindow`).
- `src/settings_ui.rs` — окно настроек на нативных Win32-контролах, drag&drop, импорт Codex, сброс фраз.
- `src/tray.rs` — иконка в трее и контекстное меню.
- `src/win.rs` — мелкие обёртки Win32: координаты, мониторы, DPI, message box, `ShellExecuteW`, иконка, dropped path.
- `src/mac/mod.rs` — вся macOS-версия на `eframe`/`egui` + `tray-icon`: окно питомца, клик/драг, облачко, настройки, трей, импорт Codex. Подключается только под `cfg(target_os = "macos")`, Windows-модули (`app`, `bubble`, `settings_ui`, `tray`, `win`) под `cfg(windows)`.

Windows-модули `app.rs`, `bubble.rs`, `settings_ui.rs`, `tray.rs`, `win.rs` в macOS-сборку не входят. Общие: `pet.rs`, `pet_loader.rs`, `phrases.rs`, `config.rs`, `renderer.rs` (в `renderer.rs` под `cfg(windows)` только `Layered`).

## Ключевые технические решения
- Окно питомца: `WS_POPUP` + `WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW`; отрисовка только через `UpdateLayeredWindow` с 32-битным DIB и premultiplied BGRA (`AC_SRC_ALPHA`). Прозрачные пиксели автоматически click-through.
- Облачко и питомец — разные окна. Облачко не активируется и не перехватывает мышь.
- Текст рисуется в RGBA-буфер через `ab_glyph`, без GDI: GDI обнуляет альфу.
- Формат Codex: ячейка `192×208`; `v1` — `8×9` (`1536×1872`), `v2` — `8×11` (`1536×2288`). Строки: `0` idle, `4` jump, `9–10` — 16 направлений взгляда (v2). Одиночный PNG/WebP с такой сеткой распознаётся как Codex без `pet.json`.
- Окно настроек использует манифест Common-Controls v6 и `WM_CTLCOLORSTATIC`/`WM_CTLCOLORBTN` с кистью `COLOR_WINDOW`; иконка грузится из ресурса с ID `1`.
- Drag&drop (`DragAcceptFiles`/`WM_DROPFILES`) включён на окне питомца и в настройках; папки копируются, файлы `.zip`/`.gif`/`.png`/`.webp` импортируются.
- Дефолтные фразы версионируются: старый заводской `phrases.txt` автоматически заменяется новым, пользовательские правки не трогаются.
- Портативность: `config.json`, `phrases.txt` и `pets/` создаются рядом с `.exe`. Ничего не пишется в реестр, кроме ключа автозапуска по желанию пользователя.
- Глобальное состояние: `static APP: AtomicPtr<App>` и `with_app`. Это однопоточное UI-приложение; не вызывай `with_app` вложенно из замыкания `with_app`.
- Процедурный кот — fallback, если в `pets/` нет валидных питомцев; он должен быть доступен как обычный питомец.
- Таймер: 100 мс в покое (10 FPS), 33 мс во время прыжка/драга; у облачка свой таймер 30 мс на время показа.

## Соглашения
- Язык интерфейса и сообщений — русский.
- Код без комментариев, если не попросили иначе.
- Не менять соседний код без необходимости; правки хирургические.
- Все пользовательские пути и команды — в стиле PowerShell.
- Сборка должна проходить без предупреждений: `cargo check` и `cargo build --release`.
- Не коммитить изменения и не делать `git push` без явной просьбы.
- Новые зависимости добавлять только при реальной необходимости и проверять, что они собираются на GNU-toolchain.
- Не использовать `unwrap()` на данных пользователя; ошибки показывать через `win::message_box_error`.

## Гочи windows-sys 0.59
- Константы разбросаны по модулям: `TBS_*`/`TBM_*` — в `Win32::UI::Controls`, `BM_*`/`BST_*` — в `WindowsAndMessaging`, часть `SS_*` — в `SystemServices` (фича не включена).
- `TBM_GETPOS` в крейте отсутствует; локальная константа равна `1024`.
- `SS_LEFT` равен `0`; в проекте объявлен локально.
- `HWND`, `HBRUSH`, `HFONT` — сырые указатели; приведение ID контрола к `HMENU` делается через `as *mut c_void`.
- `GetWindowRect` из DPI-unaware процесса (например, PowerShell) возвращает виртуализированные координаты; не пугайся расхождению с `config.json` на HiDPI.

## Проверка изменений
1. `cargo check --message-format short` — без ошибок и предупреждений.
2. `cargo build --release`.
3. Запуск exe, проверка видимого окна, клика (прыжок + облачко), закрытия через `WM_CLOSE`.
4. Проверка памяти: working set в простое меньше 15 МБ.
5. Проверка, что рядом с exe появились `config.json`, `phrases.txt`, `pets/`.

## Текущие задания
- `task.md` — исходное ТЗ, реализовано.
- `task2.md` — полировка open-source релиза, реализовано: встроенный питомец, манифест и иконка, drag&drop, импорт Codex, новые фразы, упаковка.
- Релиз: `target\x86_64-pc-windows-gnu\release\deskpet.exe`; CI `.github/workflows/release.yml` собирает MSVC-вариант по тегу `v*`.
- `task3-macos` — macOS-версия, реализовано: отдельный слой `src/mac`, платформенные `cfg`, job `macos` в CI, раздел про macOS в README. Не реализовано и в README отмечено: drag&drop файлов на macOS и автозапуск. Требует проверки на реальном Mac.
