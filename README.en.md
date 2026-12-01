# Desklin

[Русский](README.md) | **English**

A tiny pet for the Windows and macOS desktop: it sits on top of your windows, jumps, watches the cursor with its eyes and occasionally says something in a speech bubble. Click it to get a phrase, drag it to move it somewhere else.

## Quick start in 30 seconds

**Windows**

1. Download `Desklin.exe` from **Releases** and run it.
2. If Windows SmartScreen warns that the file is unsigned, click **"More info"** → **"Run anyway"**.
3. Drop a `.zip`, a pet folder, a `.gif` or a `.png` onto the pet — the new friend appears in the list right away.

**macOS**

1. Download `Desklin-macos-arm64.zip` from **Releases** and unpack it.
2. Drag `Desklin.app` into **Applications** and launch it with a double click.
3. The first launch is blocked by macOS: the app is not signed with a paid Apple certificate. Right-click `Desklin.app` → **"Open"** → **"Open"** — this is needed once.
4. Pets are added with **"Import from Codex"** in the menu bar icon menu.

That's it. No installer needed.

## Where the data lives

- **Windows, normal run:** `%APPDATA%\Desklin\` — this is where `config.json`, `phrases.txt` and the `pets/` folder are stored.
- **Windows, portable mode:** put an empty `portable.txt` file next to `Desklin.exe`. Then `config.json`, `phrases.txt` and `pets/` are stored next to the program.
- **macOS:** `~/Library/Application Support/Desklin/` — the same `config.json`, `phrases.txt` and `pets/`.

**Releases** include a ready-made `Desklin-windows-x64-portable.zip`: it already contains `portable.txt`, so the data stays inside the unpacked folder. The exact paths are always shown in the settings window.

## What it can do

- A transparent window with animation and a jump on click.
- Dragging the pet with the mouse.
- Random phrases in a speech bubble; the phrase list can be edited in the settings.
- Eye tracking of the cursor for Codex v2 pets.
- Choosing a pet from the tray or in the settings.
- Starting with Windows (Windows only).
- Adding pets by dropping files and folders onto the cat or into the settings window (Windows only).
- Bringing the pet back on screen if a monitor was disconnected or the resolution changed.
- "Lock (click-through)" mode: the pet does not get in the way of your work.
- Hiding the pet to the tray and an optional single-instance mode.

On macOS the pet can be dragged with the mouse, changed in the settings and hidden to the tray; file drag-and-drop and autostart are not implemented there yet.

## Built-in pets

Three pets are included. You can pick any of them in the settings, the right-click menu or the tray:

- **Ryzhik** — a ginger cat that breathes and blinks.
- **Monitorchik** — a tiny computer with a screen, scanlines and a `^_^` face.
- **Utya** — a yellow rubber duck that sways and bounces.

All three are built into the app and available right after launch — no files in `pets/` are needed for them.

## Pet formats

- **Codex v1/v2** — a folder or ZIP with `spritesheet.webp` (or `.png`) and, optionally, `pet.json`.
- **A single Codex spritesheet** — `.webp` or `.png` sized `1536×1872` (v1) or `1536×2288` (v2). `pet.json` is optional.
- **GIF** — an animated pet.
- **PNG/WebP** — a static picture.

After a drop the pet appears in the list and becomes active immediately. The `pets/` folder is just ordinary files: pets can be copied there by hand.

## Codex compatibility

Desklin is compatible with Codex v1 and v2 pets: a folder or ZIP with `spritesheet.webp` (or `.png`) can be dropped in without conversion. `pet.json` is optional, and for v2 the cursor-tracking frames work.

In the settings click **"Import from Codex"**. The app searches for pets in `%USERPROFILE%\.codex`, `%APPDATA%` and `%LOCALAPPDATA%` with a depth limit. The folders it finds are copied to `pets/`, and a message tells you how many pets were added.

If Codex is not found, the standard folder picker opens. You can also simply drag a folder with `spritesheet.webp` onto the pet or into the settings window.

## Controls

- **Left click** — a jump and a random phrase.
- **Drag** — move the pet around the screen.
- **Right click** — menu: bring back on screen, lock, hide, settings, choose a pet, the `pets/` folder, reload, exit.
- **Double-click the tray icon** — settings; if the pet is hidden, it appears first.
- **Tray** — the same actions as the menu, plus showing a hidden pet.

## Phrases

Phrases live in `phrases.txt` in the data folder, one per line. The settings have **"Save phrases"** and **"Reset to defaults"** buttons. Empty lines are ignored.

## Building

Rust is required:

```powershell
cargo build --release
```

The local project configuration builds the GNU variant. For an MSVC build with a static CRT:

```powershell
$env:RUSTFLAGS = "-C target-feature=+crt-static"
cargo build --release --target x86_64-pc-windows-msvc
```

The output file is `target\<triple>\release\desklin.exe`. You can rename it to `Desklin.exe`.

On macOS the same sources build without the Windows platform dependencies:

```bash
cargo build --release
```

The output file is `target/release/desklin`.

Pushing a `v*` tag makes GitHub Actions build `Desklin.exe`, `Desklin-windows-x64-portable.zip`, `SHA256SUMS.txt`, plus `Desklin-macos-arm64.zip` and `SHA256SUMS-macos.txt`.

## License

MIT. See [LICENSE](LICENSE).
