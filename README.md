<p align="center">
  <img src="docs/logo.svg" width="88" height="88" alt="Desklin">
</p>

<h1 align="center">Desklin</h1>

<p align="center">
  Питомец, который живёт поверх окон.<br>
  Нативное окно на Rust, ~10 МБ ОЗУ, без установщика.
</p>

<p align="center">
  <a href="https://github.com/Kingrane/Desklin/releases/latest"><img src="https://img.shields.io/github/v/release/Kingrane/Desklin?label=release" alt="Release"></a>
  <img src="https://img.shields.io/badge/Windows-10%2F11-4a9eff" alt="Windows 10/11">
  <img src="https://img.shields.io/badge/macOS-arm64-8e8e93" alt="macOS arm64">
  <img src="https://img.shields.io/badge/Rust-Win32-d97a3f" alt="Rust">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-2e9e5b" alt="MIT"></a>
</p>

<p align="center">
  <b>Русский</b> | <a href="README.en.md">English</a>
</p>

---

Сидит поверх всех окон, прыгает от клика, следит глазами за курсором и иногда говорит что-то в облачке. Никакого Electron и WebView — тонкий слой Win32 (на macOS — AppKit) и своя отрисовка.

## Скачать

| Платформа | Файл |
| --- | --- |
| **Windows 10/11** | [`Desklin.exe`](https://github.com/Kingrane/Desklin/releases/latest/download/Desklin.exe) · [портативная версия](https://github.com/Kingrane/Desklin/releases/latest/download/Desklin-windows-x64-portable.zip) |
| **macOS (Apple Silicon)** | [`Desklin-macos-arm64.zip`](https://github.com/Kingrane/Desklin/releases/latest/download/Desklin-macos-arm64.zip) |

Windows SmartScreen может ругаться на сборку без подписи: **«Подробнее»** → **«Выполнить в любом случае»**.
На macOS первый запуск блокируется — правый клик по `Desklin.app` → **«Открыть»**, это нужно один раз.

## Что умеет

- 🐾 **Живёт поверх окон** — прозрачное окно, прозрачные пиксели пропускают клики.
- 👆 **Реагирует** — прыжок и фраза в облачке по клику, перетаскивание мышью.
- 👀 **Смотрит на курсор** — 16 направлений взгляда у Codex-питомцев v2.
- 🎒 **Принимает питомцев** — перетащи `.zip`, папку, `.gif`, `.png` или `.webp`.
- 🧩 **Совместим с Codex** — v1 и v2 без конвертации, плюс импорт одним нажатием.
- 🪶 **Лёгкий** — один `.exe`, около 10 МБ ОЗУ в простое.

В комплекте три питомца: **Рыжик**, **Мониторчик** и **Утя**. Фразы и питомцы — обычные файлы, их можно менять вручную.

## Где лежат данные

`config.json`, `phrases.txt` и `pets/` — в `%APPDATA%\Desklin\`, а если рядом с `Desklin.exe` лежит `portable.txt`, то рядом с программой. На macOS — `~/Library/Application Support/Desklin/`.

## Сборка

```powershell
cargo build --release
```

Windows: `target\x86_64-pc-windows-gnu\release\desklin.exe`. macOS: `target/release/desklin`.
Тег `v*` собирает в CI `Desklin.exe`, портативный zip, `Desklin-macos-arm64.zip` и контрольные суммы.

## Лицензия

MIT — см. [LICENSE](LICENSE).
