<p align="center">
  <img src="docs/logo.svg" width="88" height="88" alt="Desklin">
</p>

<h1 align="center">Desklin</h1>

<p align="center">
  A pet that lives on top of your windows.<br>
  A native Rust window, ~10 MB of RAM, no installer.
</p>

<p align="center">
  <a href="https://github.com/Kingrane/Desklin/releases/latest"><img src="https://img.shields.io/github/v/release/Kingrane/Desklin?label=release" alt="Release"></a>
  <img src="https://img.shields.io/badge/Windows-10%2F11-4a9eff" alt="Windows 10/11">
  <img src="https://img.shields.io/badge/macOS-arm64-8e8e93" alt="macOS arm64">
  <img src="https://img.shields.io/badge/Rust-Win32-d97a3f" alt="Rust">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-2e9e5b" alt="MIT"></a>
</p>

<p align="center">
  <a href="README.md">Русский</a> | <b>English</b>
</p>

---

It sits above every window, jumps when clicked, follows the cursor with its eyes and occasionally says something in a speech bubble. No Electron, no WebView — a thin Win32 layer (AppKit on macOS) and its own renderer.

## Download

| Platform | File |
| --- | --- |
| **Windows 10/11** | [`Desklin.exe`](https://github.com/Kingrane/Desklin/releases/latest/download/Desklin.exe) · [portable build](https://github.com/Kingrane/Desklin/releases/latest/download/Desklin-windows-x64-portable.zip) |
| **macOS (Apple Silicon)** | [`Desklin-macos-arm64.zip`](https://github.com/Kingrane/Desklin/releases/latest/download/Desklin-macos-arm64.zip) |

Windows SmartScreen may warn about an unsigned build: **"More info"** → **"Run anyway"**.
On macOS the first launch is blocked — right-click `Desklin.app` → **"Open"**, once.

## What it does

- 🐾 **Lives on top** — a layered window; transparent pixels let clicks through.
- 👆 **Reacts** — a jump and a phrase on click, drag it with the mouse.
- 👀 **Watches the cursor** — 16 gaze directions for Codex v2 pets.
- 🎒 **Takes pets** — drop a `.zip`, a folder, a `.gif`, a `.png` or a `.webp`.
- 🧩 **Codex compatible** — v1 and v2 without conversion, plus one-click import.
- 🪶 **Light** — a single `.exe`, about 10 MB of RAM at rest.

Three pets are built in: **Ryzhik**, **Monitorchik** and **Utya**. Phrases and pets are plain files you can edit by hand.

## Where the data lives

`config.json`, `phrases.txt` and `pets/` live in `%APPDATA%\Desklin\`, or next to the program if `portable.txt` sits beside `Desklin.exe`. On macOS — `~/Library/Application Support/Desklin/`.

## Building

```powershell
cargo build --release
```

Windows: `target\x86_64-pc-windows-gnu\release\desklin.exe`. macOS: `target/release/desklin`.
A `v*` tag makes CI build `Desklin.exe`, the portable zip, `Desklin-macos-arm64.zip` and checksums.

## License

MIT — see [LICENSE](LICENSE).
