#[cfg(target_os = "windows")]
use std::env;
#[cfg(target_os = "windows")]
use std::fs::File;
#[cfg(target_os = "windows")]
use std::io::Write;
#[cfg(target_os = "windows")]
use std::path::{Path, PathBuf};

#[cfg(target_os = "windows")]
const SIZES: [u32; 5] = [16, 32, 48, 64, 256];
#[cfg(target_os = "windows")]
const SS: u32 = 4;

#[cfg(target_os = "windows")]
const OUTLINE: [u8; 4] = [138, 82, 50, 255];
#[cfg(target_os = "windows")]
const BODY: [u8; 4] = [244, 166, 94, 255];
#[cfg(target_os = "windows")]
const EAR_PINK: [u8; 4] = [246, 179, 190, 255];
#[cfg(target_os = "windows")]
const EYE: [u8; 4] = [51, 42, 42, 255];
#[cfg(target_os = "windows")]
const WHITE: [u8; 4] = [255, 255, 255, 255];
#[cfg(target_os = "windows")]
const NOSE: [u8; 4] = [217, 122, 106, 255];

#[cfg(target_os = "windows")]
const MANIFEST: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <assemblyIdentity type="win32" name="Desklin" version="1.0.0.0" processorArchitecture="*"/>
  <description>Desklin</description>
  <dependency>
    <dependentAssembly>
      <assemblyIdentity type="win32" name="Microsoft.Windows.Common-Controls" version="6.0.0.0" processorArchitecture="*" publicKeyToken="6595b64144ccf1df" language="*"/>
    </dependentAssembly>
  </dependency>
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3">
    <security>
      <requestedPrivileges>
        <requestedExecutionLevel level="asInvoker" uiAccess="false"/>
      </requestedPrivileges>
    </security>
  </trustInfo>
  <application xmlns="urn:schemas-microsoft-com:asm.v3">
    <windowsSettings>
      <dpiAware xmlns="http://schemas.microsoft.com/SMI/2005/WindowsSettings">true/pm</dpiAware>
      <dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2</dpiAwareness>
    </windowsSettings>
  </application>
  <compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1">
    <application>
      <supportedOS Id="{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}"/>
      <supportedOS Id="{1f676c76-80e1-4239-95bb-83d0f6d0da78}"/>
      <supportedOS Id="{4a2f28e3-53b9-4441-ba9c-d69d4a4a6e38}"/>
    </application>
  </compatibility>
</assembly>
"#;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    #[cfg(target_os = "windows")]
    write_resources();
}

#[cfg(target_os = "windows")]
fn write_resources() {
    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    let icon_path = out_dir.join("desklin.ico");
    write_icon(&icon_path);

    let mut resource = winresource::WindowsResource::new();
    resource.set_icon(icon_path.to_string_lossy().as_ref());
    resource.set_manifest(MANIFEST);
    if let Err(error) = resource.compile() {
        panic!("resource compile failed: {error}");
    }
}

#[cfg(target_os = "windows")]
fn write_icon(path: &Path) {
    let images: Vec<(u32, Vec<u8>)> = SIZES
        .iter()
        .map(|&size| (size, encode_bmp(size, &render(size))))
        .collect();

    let mut file = Vec::new();
    file.extend_from_slice(&0u16.to_le_bytes());
    file.extend_from_slice(&1u16.to_le_bytes());
    file.extend_from_slice(&(images.len() as u16).to_le_bytes());

    let mut offset = 6 + 16 * images.len() as u32;
    for (size, bytes) in &images {
        let dimension = if *size >= 256 { 0 } else { *size as u8 };
        file.push(dimension);
        file.push(dimension);
        file.push(0);
        file.push(0);
        file.extend_from_slice(&1u16.to_le_bytes());
        file.extend_from_slice(&32u16.to_le_bytes());
        file.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
        file.extend_from_slice(&offset.to_le_bytes());
        offset += bytes.len() as u32;
    }

    for (_, bytes) in &images {
        file.extend_from_slice(bytes);
    }

    let mut output = File::create(path).expect("create icon");
    output.write_all(&file).expect("write icon");
}

#[cfg(target_os = "windows")]
fn encode_bmp(size: u32, pixels: &[[u8; 4]]) -> Vec<u8> {
    let mask_stride = ((size + 31) / 32) * 4;
    let xor_size = size * size * 4;
    let mask_size = mask_stride * size;
    let mut data = Vec::with_capacity(40 + (xor_size + mask_size) as usize);

    data.extend_from_slice(&40u32.to_le_bytes());
    data.extend_from_slice(&(size as i32).to_le_bytes());
    data.extend_from_slice(&((size * 2) as i32).to_le_bytes());
    data.extend_from_slice(&1u16.to_le_bytes());
    data.extend_from_slice(&32u16.to_le_bytes());
    data.extend_from_slice(&0u32.to_le_bytes());
    data.extend_from_slice(&(xor_size + mask_size).to_le_bytes());
    for _ in 0..4 {
        data.extend_from_slice(&0u32.to_le_bytes());
    }

    for row in (0..size).rev() {
        for col in 0..size {
            let pixel = pixels[(row * size + col) as usize];
            data.push(pixel[2]);
            data.push(pixel[1]);
            data.push(pixel[0]);
            data.push(pixel[3]);
        }
    }

    data.extend(std::iter::repeat(0u8).take(mask_size as usize));
    data
}

#[cfg(target_os = "windows")]
fn render(size: u32) -> Vec<[u8; 4]> {
    let mut pixels = Vec::with_capacity((size * size) as usize);
    let samples = (SS * SS) as f32;

    for py in 0..size {
        for px in 0..size {
            let mut red = 0.0f32;
            let mut green = 0.0f32;
            let mut blue = 0.0f32;
            let mut alpha = 0.0f32;

            for sy in 0..SS {
                for sx in 0..SS {
                    let x = (px as f32 + (sx as f32 + 0.5) / SS as f32) / size as f32;
                    let y = (py as f32 + (sy as f32 + 0.5) / SS as f32) / size as f32;
                    if let Some(color) = sample(x, y) {
                        let a = color[3] as f32 / 255.0;
                        red += color[0] as f32 * a;
                        green += color[1] as f32 * a;
                        blue += color[2] as f32 * a;
                        alpha += a;
                    }
                }
            }

            if alpha <= 0.0 {
                pixels.push([0, 0, 0, 0]);
            } else {
                pixels.push([
                    (red / alpha).round().clamp(0.0, 255.0) as u8,
                    (green / alpha).round().clamp(0.0, 255.0) as u8,
                    (blue / alpha).round().clamp(0.0, 255.0) as u8,
                    ((alpha / samples) * 255.0).round().clamp(0.0, 255.0) as u8,
                ]);
            }
        }
    }

    pixels
}

#[cfg(target_os = "windows")]
fn sample(x: f32, y: f32) -> Option<[u8; 4]> {
    let mut color = None;

    if in_triangle(x, y, (0.05, 0.58), (0.28, 0.02), (0.55, 0.50))
        || in_triangle(x, y, (0.45, 0.50), (0.72, 0.02), (0.95, 0.58))
    {
        color = Some(OUTLINE);
    }
    if in_ellipse(x, y, 0.5, 0.60, 0.46, 0.40) {
        color = Some(OUTLINE);
    }
    if in_triangle(x, y, (0.14, 0.53), (0.29, 0.12), (0.48, 0.49))
        || in_triangle(x, y, (0.52, 0.49), (0.71, 0.12), (0.86, 0.53))
    {
        color = Some(EAR_PINK);
    }
    if in_ellipse(x, y, 0.5, 0.60, 0.43, 0.36) {
        color = Some(BODY);
    }
    if in_ellipse(x, y, 0.36, 0.58, 0.055, 0.075)
        || in_ellipse(x, y, 0.64, 0.58, 0.055, 0.075)
    {
        color = Some(EYE);
    }
    if in_ellipse(x, y, 0.345, 0.555, 0.018, 0.018)
        || in_ellipse(x, y, 0.625, 0.555, 0.018, 0.018)
    {
        color = Some(WHITE);
    }
    if in_triangle(x, y, (0.465, 0.66), (0.535, 0.66), (0.5, 0.70)) {
        color = Some(NOSE);
    }

    color
}

#[cfg(target_os = "windows")]
fn in_triangle(x: f32, y: f32, a: (f32, f32), b: (f32, f32), c: (f32, f32)) -> bool {
    let d1 = (x - b.0) * (a.1 - b.1) - (a.0 - b.0) * (y - b.1);
    let d2 = (x - c.0) * (b.1 - c.1) - (b.0 - c.0) * (y - c.1);
    let d3 = (x - a.0) * (c.1 - a.1) - (c.0 - a.0) * (y - a.1);
    let has_negative = d1 < 0.0 || d2 < 0.0 || d3 < 0.0;
    let has_positive = d1 > 0.0 || d2 > 0.0 || d3 > 0.0;
    !(has_negative && has_positive)
}

#[cfg(target_os = "windows")]
fn in_ellipse(x: f32, y: f32, cx: f32, cy: f32, rx: f32, ry: f32) -> bool {
    let dx = (x - cx) / rx;
    let dy = (y - cy) / ry;
    dx * dx + dy * dy <= 1.0
}
