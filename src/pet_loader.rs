use crate::pet::{Frame, Pet, PetKind, ProceduralKind};
use image::{AnimationDecoder, ImageReader, RgbaImage};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

const CELL_W: u32 = 192;
const CELL_H: u32 = 208;
const MAX_STATIC_SIDE: u32 = 512;
const GIF_BUDGET_BYTES: u64 = 7_000_000;
const MAX_GIF_FRAMES: usize = 120;

#[derive(Clone)]
pub enum PetSource {
    Builtin(ProceduralKind),
    CodexDir(PathBuf),
    CodexZip(PathBuf),
    Gif(PathBuf),
    Static(PathBuf),
}

#[derive(Clone)]
pub struct PetEntry {
    pub id: String,
    pub name: String,
    pub source: PetSource,
}

impl PetEntry {
    pub fn is_builtin(&self) -> bool {
        matches!(self.source, PetSource::Builtin(_))
    }
}

pub fn builtin_entries() -> Vec<PetEntry> {
    ProceduralKind::ALL
        .iter()
        .map(|kind| PetEntry {
            id: kind.id().to_string(),
            name: kind.name().to_string(),
            source: PetSource::Builtin(*kind),
        })
        .collect()
}

pub fn scan(pets_dir: &Path) -> Vec<PetEntry> {
    let _ = fs::create_dir_all(pets_dir);
    let Ok(read_dir) = fs::read_dir(pets_dir) else {
        return Vec::new();
    };

    let mut items: Vec<_> = read_dir.flatten().collect();
    items.sort_by_key(|e| e.file_name().to_string_lossy().to_lowercase());

    let mut entries = Vec::new();
    for item in items {
        let path = item.path();
        let file_name = item.file_name().to_string_lossy().to_string();
        if file_name.starts_with('.') {
            continue;
        }
        let Ok(file_type) = item.file_type() else {
            continue;
        };

        if file_type.is_dir() {
            if let Some(sheet) = find_sheet(&path, 2) {
                let name = display_name_near(sheet.parent().unwrap_or(&path))
                    .or_else(|| display_name_near(&path))
                    .unwrap_or_else(|| file_name.clone());
                entries.push(PetEntry {
                    id: file_name,
                    name,
                    source: PetSource::CodexDir(sheet),
                });
            }
            continue;
        }

        if !file_type.is_file() {
            continue;
        }
        let ext = path
            .extension()
            .unwrap_or_default()
            .to_string_lossy()
            .to_lowercase();
        match ext.as_str() {
            "zip" => {
                if let Some((has_sheet, display_name)) = zip_info(&path) {
                    if has_sheet {
                        entries.push(PetEntry {
                            id: file_name.clone(),
                            name: display_name.unwrap_or_else(|| file_stem(&path)),
                            source: PetSource::CodexZip(path),
                        });
                    }
                }
            }
            "gif" => entries.push(PetEntry {
                id: file_name.clone(),
                name: file_stem(&path),
                source: PetSource::Gif(path),
            }),
            "png" | "webp" => entries.push(PetEntry {
                id: file_name.clone(),
                name: file_stem(&path),
                source: PetSource::Static(path),
            }),
            _ => {}
        }
    }
    entries
}

pub fn load(entry: &PetEntry) -> Result<Pet, String> {
    match &entry.source {
        PetSource::Builtin(kind) => Ok(Pet::procedural(*kind)),
        PetSource::CodexDir(sheet) => load_codex(sheet, entry.name.clone()),
        PetSource::CodexZip(zip) => {
            let dir = ensure_zip_dir(zip)?;
            let sheet = find_sheet(&dir, 2)
                .ok_or_else(|| "В архиве не найден spritesheet".to_string())?;
            load_codex(&sheet, entry.name.clone())
        }
        PetSource::Gif(path) => load_gif(path, entry.name.clone()),
        PetSource::Static(path) => load_static_or_sheet(path, entry.name.clone()),
    }
}

fn load_codex(sheet_path: &Path, name: String) -> Result<Pet, String> {
    let img = open_rgba(sheet_path)?;
    build_codex(img, name)
}

fn build_codex(img: RgbaImage, name: String) -> Result<Pet, String> {
    let (width, height) = img.dimensions();
    if !is_codex_dims(width, height) {
        return Err(format!(
            "Неверный размер спрайт-листа: {}×{}. Ожидается 8 колонок и 9 или 11 строк по {}×{}",
            width, height, CELL_W, CELL_H
        ));
    }
    let cols = width / CELL_W;
    let rows = height / CELL_H;

    let mut frames: Vec<Frame> = Vec::new();

    let mut idle = Vec::new();
    for col in 0..6.min(cols) {
        idle.push(frames.len());
        frames.push(Frame {
            pixels: crop_cell(&img, col, 0),
            delay_ms: 180,
        });
    }
    if idle.is_empty() {
        return Err("Пустой спрайт-лист".to_string());
    }

    let mut jump = Vec::new();
    for col in 0..5.min(cols) {
        jump.push(frames.len());
        frames.push(Frame {
            pixels: crop_cell(&img, col, 4),
            delay_ms: 110,
        });
    }
    if jump.is_empty() {
        jump = idle.clone();
    }

    let mut gaze = None;
    if rows >= 11 && cols >= 8 {
        let mut g = Vec::with_capacity(16);
        for row in 9..=10 {
            for col in 0..8 {
                g.push(frames.len());
                frames.push(Frame {
                    pixels: crop_cell(&img, col, row),
                    delay_ms: 120,
                });
            }
        }
        if g.len() == 16 {
            gaze = Some(g);
        }
    }

    Ok(Pet {
        name,
        width: CELL_W,
        height: CELL_H,
        kind: PetKind::Sprite {
            frames,
            idle,
            jump,
            gaze,
            v2: rows >= 11,
        },
    })
}

pub fn is_codex_dims(width: u32, height: u32) -> bool {
    width % CELL_W == 0
        && height % CELL_H == 0
        && width / CELL_W == 8
        && matches!(height / CELL_H, 9 | 11)
}

fn load_static_or_sheet(path: &Path, name: String) -> Result<Pet, String> {
    let img = open_rgba(path)?;
    let (width, height) = img.dimensions();
    if is_codex_dims(width, height) {
        build_codex(img, name)
    } else {
        Ok(static_pet(img, name))
    }
}

fn static_pet(img: RgbaImage, name: String) -> Pet {
    let img = fit_image(img, MAX_STATIC_SIDE);
    let (width, height) = img.dimensions();
    Pet {
        name,
        width,
        height,
        kind: PetKind::Static {
            frame: Frame {
                pixels: img.into_raw(),
                delay_ms: 0,
            },
        },
    }
}

fn load_gif(path: &Path, name: String) -> Result<Pet, String> {
    let file = File::open(path).map_err(|e| format!("Не открывается GIF: {e}"))?;
    let decoder = image::codecs::gif::GifDecoder::new(std::io::BufReader::new(file))
        .map_err(|e| format!("Ошибка GIF: {e}"))?;
    let decoded = decoder
        .into_frames()
        .collect_frames()
        .map_err(|e| format!("Ошибка GIF: {e}"))?;
    if decoded.is_empty() {
        return Err("В GIF нет кадров".to_string());
    }

    let mut raw: Vec<(RgbaImage, u32)> = Vec::with_capacity(decoded.len());
    for frame in decoded {
        let (num, den) = frame.delay().numer_denom_ms();
        let mut delay = if den == 0 { 100 } else { num / den };
        if delay == 0 {
            delay = 100;
        }
        raw.push((frame.into_buffer(), delay));
    }

    if raw.len() > MAX_GIF_FRAMES {
        let step = raw.len().div_ceil(MAX_GIF_FRAMES);
        let mut kept: Vec<(RgbaImage, u32)> = Vec::with_capacity(MAX_GIF_FRAMES);
        let mut acc = 0u32;
        for (i, (img, delay)) in raw.into_iter().enumerate() {
            acc = acc.saturating_add(delay);
            if (i + 1) % step == 0 {
                kept.push((img, acc));
                acc = 0;
            }
        }
        if acc > 0 {
            if let Some(last) = kept.last_mut() {
                last.1 = last.1.saturating_add(acc);
            }
        }
        raw = kept;
    }

    let max_side = gif_target_side(raw.len());
    let mut frames = Vec::with_capacity(raw.len());
    let mut dimensions = (1u32, 1u32);
    for (img, delay) in raw {
        let img = fit_image(img, max_side);
        dimensions = img.dimensions();
        frames.push(Frame {
            pixels: img.into_raw(),
            delay_ms: delay.max(10),
        });
    }

    let total_ms: u32 = frames.iter().map(|f| f.delay_ms).sum();
    let (width, height) = dimensions;

    Ok(Pet {
        name,
        width,
        height,
        kind: PetKind::Gif {
            frames,
            total_ms: total_ms.max(1),
        },
    })
}

fn gif_target_side(frame_count: usize) -> u32 {
    let mut side = 384u32;
    while side > 64 {
        let bytes = frame_count as u64 * side as u64 * side as u64 * 4;
        if bytes <= GIF_BUDGET_BYTES {
            break;
        }
        side = side * 3 / 4;
    }
    side
}

fn fit_image(img: RgbaImage, max_side: u32) -> RgbaImage {
    let (w, h) = img.dimensions();
    if w <= max_side && h <= max_side {
        return img;
    }
    let scale = max_side as f32 / w.max(h) as f32;
    let nw = ((w as f32 * scale).round() as u32).max(1);
    let nh = ((h as f32 * scale).round() as u32).max(1);
    image::imageops::resize(&img, nw, nh, image::imageops::FilterType::Lanczos3)
}

fn crop_cell(img: &RgbaImage, col: u32, row: u32) -> Vec<u8> {
    let x = col * CELL_W;
    let y = row * CELL_H;
    let src = img.as_raw();
    let mut out = vec![0u8; (CELL_W * CELL_H * 4) as usize];
    let row_bytes = (CELL_W * 4) as usize;
    for r in 0..CELL_H {
        let src_start = (((y + r) * img.width() + x) * 4) as usize;
        let dst_start = (r * CELL_W * 4) as usize;
        out[dst_start..dst_start + row_bytes]
            .copy_from_slice(&src[src_start..src_start + row_bytes]);
    }
    out
}

fn open_rgba(path: &Path) -> Result<RgbaImage, String> {
    let reader = ImageReader::open(path)
        .map_err(|e| format!("Не открывается {}: {e}", path.display()))?
        .with_guessed_format()
        .map_err(|e| format!("Не определяется формат {}: {e}", path.display()))?;
    let img = reader
        .decode()
        .map_err(|e| format!("Не декодируется {}: {e}", path.display()))?;
    Ok(img.to_rgba8())
}

fn find_sheet(dir: &Path, depth: u32) -> Option<PathBuf> {
    for name in ["spritesheet.webp", "spritesheet.png"] {
        let candidate = dir.join(name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    if depth == 0 {
        return None;
    }
    let read_dir = fs::read_dir(dir).ok()?;
    let mut subdirs: Vec<_> = read_dir
        .flatten()
        .filter(|e| e.file_type().map(|t| t.is_dir()).unwrap_or(false))
        .collect();
    subdirs.sort_by_key(|e| e.file_name().to_string_lossy().to_lowercase());
    for sub in subdirs {
        let name = sub.file_name().to_string_lossy().to_string();
        if name.starts_with('.') || name.eq_ignore_ascii_case("__MACOSX") {
            continue;
        }
        if let Some(found) = find_sheet(&sub.path(), depth - 1) {
            return Some(found);
        }
    }
    None
}

fn display_name_near(dir: &Path) -> Option<String> {
    let text = fs::read_to_string(dir.join("pet.json")).ok()?;
    parse_display_name(&text)
}

fn parse_display_name(text: &str) -> Option<String> {
    let value: serde_json::Value = serde_json::from_str(text).ok()?;
    let name = value.get("displayName")?.as_str()?.trim();
    if name.is_empty() {
        None
    } else {
        Some(name.to_string())
    }
}

fn zip_info(path: &Path) -> Option<(bool, Option<String>)> {
    let file = File::open(path).ok()?;
    let mut archive = zip::ZipArchive::new(file).ok()?;
    let mut has_sheet = false;
    let mut display_name = None;
    for i in 0..archive.len() {
        let Ok(mut entry) = archive.by_index(i) else {
            continue;
        };
        let base = entry
            .name()
            .rsplit(['/', '\\'])
            .next()
            .unwrap_or("")
            .to_ascii_lowercase();
        if base == "spritesheet.webp" || base == "spritesheet.png" {
            has_sheet = true;
        } else if base == "pet.json" {
            let mut text = String::new();
            if entry.read_to_string(&mut text).is_ok() {
                if let Some(name) = parse_display_name(&text) {
                    display_name = Some(name);
                }
            }
        }
    }
    Some((has_sheet, display_name))
}

fn ensure_zip_dir(zip_path: &Path) -> Result<PathBuf, String> {
    let meta = fs::metadata(zip_path).map_err(|e| format!("Не читается архив: {e}"))?;
    let modified = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let tag = format!(
        "{}-{}-{}",
        sanitize_tag(&file_stem(zip_path)),
        meta.len(),
        modified
    );
    let dir = std::env::temp_dir().join("deskpet").join(tag);
    if find_sheet(&dir, 2).is_some() {
        return Ok(dir);
    }
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).map_err(|e| format!("Не создаётся временная папка: {e}"))?;
    extract_zip(zip_path, &dir)?;
    Ok(dir)
}

fn extract_zip(zip_path: &Path, dest: &Path) -> Result<(), String> {
    let file = File::open(zip_path).map_err(|e| format!("Не открывается архив: {e}"))?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| format!("Ошибка архива: {e}"))?;
    for i in 0..archive.len() {
        let mut entry = archive
            .by_index(i)
            .map_err(|e| format!("Ошибка архива: {e}"))?;
        let Some(relative) = entry.enclosed_name() else {
            continue;
        };
        if relative
            .components()
            .any(|c| c.as_os_str().eq_ignore_ascii_case("__MACOSX"))
        {
            continue;
        }
        let out_path = dest.join(relative);
        if entry.is_dir() {
            fs::create_dir_all(&out_path).map_err(|e| format!("Не создаётся папка: {e}"))?;
            continue;
        }
        if let Some(parent) = out_path.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("Не создаётся папка: {e}"))?;
        }
        let mut out_file =
            File::create(&out_path).map_err(|e| format!("Не создаётся файл: {e}"))?;
        std::io::copy(&mut entry, &mut out_file)
            .map_err(|e| format!("Ошибка распаковки: {e}"))?;
        let _ = out_file.flush();
    }
    Ok(())
}

pub fn import_any(src: &Path, pets_dir: &Path) -> Result<String, String> {
    if src.is_dir() {
        import_dir(src, pets_dir)
    } else {
        import_file(src, pets_dir)
    }
}

pub fn import_dir(src: &Path, pets_dir: &Path) -> Result<String, String> {
    if src.starts_with(pets_dir) {
        return Err("Питомец уже находится в папке pets".to_string());
    }
    let root = find_pet_root(src)
        .ok_or_else(|| "В папке не найден spritesheet.webp или spritesheet.png".to_string())?;
    let name = root
        .file_name()
        .ok_or_else(|| "Некорректное имя папки".to_string())?
        .to_string_lossy()
        .to_string();
    fs::create_dir_all(pets_dir).map_err(|e| format!("Не создаётся папка pets: {e}"))?;
    let dest = unique_path(pets_dir, &name, true);
    copy_dir(&root, &dest)?;
    Ok(dest
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string())
}

fn find_pet_root(dir: &Path) -> Option<PathBuf> {
    if has_sheet(dir) {
        return Some(dir.to_path_buf());
    }
    find_sheet(dir, 3).and_then(|sheet| sheet.parent().map(Path::to_path_buf))
}

fn has_sheet(dir: &Path) -> bool {
    ["spritesheet.webp", "spritesheet.png"]
        .iter()
        .any(|name| dir.join(name).is_file())
}

fn copy_dir(src: &Path, dest: &Path) -> Result<(), String> {
    fs::create_dir_all(dest).map_err(|e| format!("Не создаётся папка: {e}"))?;
    let read_dir = fs::read_dir(src).map_err(|e| format!("Не читается папка: {e}"))?;
    for entry in read_dir.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if name.eq_ignore_ascii_case("__MACOSX") {
            continue;
        }
        let from = entry.path();
        let to = dest.join(&name);
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        if file_type.is_dir() {
            copy_dir(&from, &to)?;
        } else if file_type.is_file() {
            fs::copy(&from, &to).map_err(|e| format!("Не копируется файл: {e}"))?;
        }
    }
    Ok(())
}

pub fn find_codex_pets() -> Vec<PathBuf> {
    let mut roots: Vec<(PathBuf, u32)> = Vec::new();
    if let Some(home) = std::env::var_os("USERPROFILE") {
        roots.push((PathBuf::from(home).join(".codex"), 6));
    }
    if let Some(appdata) = std::env::var_os("APPDATA") {
        roots.push((PathBuf::from(appdata), 3));
    }
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        roots.push((PathBuf::from(local), 3));
    }

    let mut budget = 12_000usize;
    let mut found = Vec::new();
    for (root, depth) in roots {
        walk_pet_dirs(&root, depth, &mut budget, &mut found);
    }
    found.sort();
    found.dedup();
    found
}

pub fn find_pet_dirs_in(root: &Path) -> Vec<PathBuf> {
    let mut budget = 50_000usize;
    let mut found = Vec::new();
    walk_pet_dirs(root, 6, &mut budget, &mut found);
    found.sort();
    found.dedup();
    found
}

fn walk_pet_dirs(dir: &Path, depth: u32, budget: &mut usize, found: &mut Vec<PathBuf>) {
    if *budget == 0 || !dir.is_dir() {
        return;
    }
    *budget -= 1;
    if has_sheet(dir) {
        found.push(dir.to_path_buf());
        return;
    }
    if depth == 0 {
        return;
    }
    let Ok(read_dir) = fs::read_dir(dir) else {
        return;
    };
    let mut children: Vec<_> = read_dir
        .flatten()
        .filter(|entry| entry.file_type().map(|kind| kind.is_dir()).unwrap_or(false))
        .collect();
    children.sort_by_key(|entry| entry.file_name().to_string_lossy().to_lowercase());
    for entry in children {
        let name = entry.file_name().to_string_lossy().to_lowercase();
        if name.starts_with('.') || skip_dir(&name) {
            continue;
        }
        walk_pet_dirs(&entry.path(), depth - 1, budget, found);
    }
}

fn skip_dir(name: &str) -> bool {
    matches!(
        name,
        "node_modules"
            | "target"
            | "cache"
            | "cacheddata"
            | "temp"
            | "crashpad"
            | "__macosx"
            | "packages"
            | "microsoft"
            | "programs"
    )
}

pub fn import_file(src: &Path, pets_dir: &Path) -> Result<String, String> {
    if src.starts_with(pets_dir) {
        return Err("Питомец уже находится в папке pets".to_string());
    }
    fs::create_dir_all(pets_dir).map_err(|e| format!("Не создаётся папка pets: {e}"))?;
    let ext = src
        .extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_lowercase();

    if ext == "zip" {
        let (has_sheet, _) = zip_info(src).ok_or_else(|| "Не удалось открыть архив".to_string())?;
        if !has_sheet {
            return Err("В архиве нет spritesheet.webp или spritesheet.png".to_string());
        }
        let dir = unique_path(pets_dir, &file_stem(src), true);
        fs::create_dir_all(&dir).map_err(|e| format!("Не создаётся папка: {e}"))?;
        extract_zip(src, &dir)?;
        return Ok(dir
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string());
    }

    if matches!(ext.as_str(), "gif" | "png" | "webp") {
        let file_name = src
            .file_name()
            .ok_or_else(|| "Некорректное имя файла".to_string())?
            .to_string_lossy()
            .to_string();
        let dest = unique_path(pets_dir, &file_name, false);
        fs::copy(src, &dest).map_err(|e| format!("Не копируется файл: {e}"))?;
        return Ok(dest.file_name().unwrap_or_default().to_string_lossy().to_string());
    }

    Err("Поддерживаются .zip, .gif, .png и .webp".to_string())
}

fn unique_path(dir: &Path, name: &str, is_dir: bool) -> PathBuf {
    let candidate = dir.join(name);
    if !candidate.exists() {
        return candidate;
    }
    let path = Path::new(name);
    let stem = path
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string();
    let ext = if is_dir {
        String::new()
    } else {
        path.extension()
            .map(|e| format!(".{}", e.to_string_lossy()))
            .unwrap_or_default()
    };
    for n in 2..1000 {
        let candidate = dir.join(format!("{stem} ({n}){ext}"));
        if !candidate.exists() {
            return candidate;
        }
    }
    dir.join(format!("{stem}-new{ext}"))
}

fn file_stem(path: &Path) -> String {
    path.file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string()
}

fn sanitize_tag(name: &str) -> String {
    name.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect()
}
