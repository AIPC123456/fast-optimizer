//! 图片转 ICO：把一张 PNG/JPG/BMP/GIF/TIFF 写成多尺寸 Windows 图标（.ico），全部本机完成。
//! 一个 .ico 内可含 16/24/32/48/64/128/256 多尺寸 PNG 帧（Vista+ 原生支持）。

use std::path::Path;
use image::ImageEncoder;

/// 支持的源图片扩展名。
pub const EXTS: &[&str] = &[".png", ".jpg", ".jpeg", ".bmp", ".gif", ".tif", ".tiff"];

fn supported(path: &str) -> bool {
    Path::new(path)
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| {
            let e = e.to_lowercase();
            EXTS.iter().any(|x| &x[1..] == e)
        })
        .unwrap_or(false)
}

/// 按目标尺寸等比缩放并居中贴到透明画布上。
fn resize_frame(src: &image::DynamicImage, s: u32) -> image::DynamicImage {
    let sw = src.width();
    let sh = src.height();
    let scale = (s as f32 / sw as f32).min(s as f32 / sh as f32);
    let w = ((sw as f32 * scale).round().max(1.0)) as u32;
    let h = ((sh as f32 * scale).round().max(1.0)) as u32;
    let scaled = src.resize_exact(w, h, image::imageops::FilterType::Lanczos3);
    let mut canvas = image::DynamicImage::new_rgba8(s, s);
    let x = ((s - w) / 2) as i64;
    let y = ((s - h) / 2) as i64;
    image::imageops::overlay(&mut canvas, &scaled, x, y);
    canvas
}

fn frame_to_png(img: &image::DynamicImage) -> Result<Vec<u8>, String> {
    let mut buf = Vec::new();
    let encoder = image::codecs::png::PngEncoder::new(&mut buf);
    encoder
        .write_image(img.as_bytes(), img.width(), img.height(), img.color().into())
        .map_err(|e| e.to_string())?;
    Ok(buf)
}

/// 把一帧帧 PNG 数据打包成 ICO 字节流。
fn write_ico(frames: &[(u32, Vec<u8>)]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&(0u16).to_le_bytes()); // reserved
    out.extend_from_slice(&(1u16).to_le_bytes()); // type = icon
    out.extend_from_slice(&(frames.len() as u16).to_le_bytes());

    let mut offset = 6u32 + 16u32 * frames.len() as u32;
    for &(size, ref png) in frames {
        let dim = if size >= 256 { 0u8 } else { size as u8 };
        out.push(dim); // width
        out.push(dim); // height
        out.push(0); // color count
        out.push(0); // reserved
        out.extend_from_slice(&(1u16).to_le_bytes()); // planes
        out.extend_from_slice(&(32u16).to_le_bytes()); // bit count
        out.extend_from_slice(&(png.len() as u32).to_le_bytes());
        out.extend_from_slice(&offset.to_le_bytes());
        offset += png.len() as u32;
    }
    for &(_, ref png) in frames {
        out.extend_from_slice(png);
    }
    out
}

/// 单张转换：读取 src，按 sizes 生成多尺寸 ICO 写到 dst。返回输出文件大小（字节）。
pub fn convert(src: &str, dst: &str, sizes: &[u32]) -> Result<u64, String> {
    if !supported(src) {
        return Err("不支持的图片格式（仅 PNG/JPG/BMP/GIF/TIFF）".to_string());
    }
    let img = image::open(src).map_err(|e| format!("读图失败：{e}"))?;
    let mut frames: Vec<(u32, Vec<u8>)> = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    for &s in sizes {
        if !(16..=256).contains(&s) || !seen.insert(s) {
            continue;
        }
        let frame = resize_frame(&img, s);
        let png = frame_to_png(&frame)?;
        frames.push((s, png));
    }
    if frames.is_empty() {
        return Err("请至少勾选一个图标尺寸".to_string());
    }
    let ico = write_ico(&frames);
    if let Some(dir) = Path::new(dst).parent() {
        if !dir.as_os_str().is_empty() {
            std::fs::create_dir_all(dir).map_err(|e| format!("创建输出目录失败：{e}"))?;
        }
    }
    std::fs::write(dst, &ico).map_err(|e| format!("写入 ICO 失败：{e}"))?;
    Ok(ico.len() as u64)
}

/// 批量转换整个文件夹。返回 (成功数, 失败数)，过程信息写入 log。
pub fn batch(
    folder: &str,
    out_dir: &str,
    sizes: &[u32],
    recursive: bool,
    overwrite: bool,
    log: &mut Vec<String>,
) -> (usize, usize) {
    let mut ok = 0usize;
    let mut err = 0usize;
    let entries = std::fs::read_dir(folder);
    let Ok(entries) = entries else {
        log.push("❌ 读取文件夹失败".to_string());
        return (ok, 1);
    };
    for ent in entries.flatten() {
        let path = ent.path();
        if path.is_dir() {
            if recursive {
                let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                if name == "." || name == ".." { continue; }
                let (o, e) = batch(&path.to_string_lossy(), out_dir, sizes, recursive, overwrite, log);
                ok += o;
                err += e;
            }
            continue;
        }
        let p = path.to_string_lossy().into_owned();
        if !supported(&p) {
            continue;
        }
        let stem = path.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let mut dst = Path::new(out_dir).join(format!("{stem}.ico"));
        if dst.exists() && !overwrite {
            dst = Path::new(out_dir).join(format!("{stem}_{}.ico", &std::process::id().to_string()[..4]));
        }
        match convert(&p, &dst.to_string_lossy(), sizes) {
            Ok(sz) => {
                ok += 1;
                log.push(format!("✅ {} → {}（{} KB）", path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), dst.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), sz / 1024));
            }
            Err(e) => {
                err += 1;
                log.push(format!("❌ {}：{e}", path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()));
            }
        }
    }
    (ok, err)
}
