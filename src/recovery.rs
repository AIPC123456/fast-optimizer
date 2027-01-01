//! 数据恢复（自研，不内嵌第三方闭源工具）：
//! ① 回收站还原（解析 $I/$R）；② 卷影副本（系统还原点/影子副本）捞取上一版文件。
//! 深度雕刻（原始卷签名扫描）受原始卷权限与碎片化边界限制，单独评估后再接。

use crate::reg;
use serde_json::Value;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug)]
pub struct RecycleItem {
    pub rfile: String,
    pub original: String,
    pub size: u64,
    pub name: String,
}

#[derive(Clone, Debug)]
pub struct ShadowInfo {
    pub id: String,
    pub volume: String,
    pub created: String,
    pub device: String,
}

pub fn fmt_size(n: u64) -> String {
    if n >= 1 << 30 {
        format!("{:.1} GB", n as f64 / (1 << 30) as f64)
    } else if n >= 1 << 20 {
        format!("{:.1} MB", n as f64 / (1 << 20) as f64)
    } else if n >= 1 << 10 {
        format!("{:.1} KB", n as f64 / (1 << 10) as f64)
    } else {
        format!("{} B", n)
    }
}

fn recycle_root() -> String {
    let win = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
    let root = Path::new(&win)
        .components()
        .next()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .unwrap_or_else(|| "C:".into());
    format!("{root}\\$Recycle.Bin")
}

fn utf16_slice(b: &[u8]) -> String {
    let units: Vec<u16> = b
        .chunks(2)
        .map(|c| u16::from_le_bytes([c[0], *c.get(1).unwrap_or(&0)]))
        .collect();
    let s = String::from_utf16_lossy(&units);
    s.trim_matches('\0').to_string()
}

pub fn recycle_bin() -> Vec<RecycleItem> {
    let mut out = Vec::new();
    let root = recycle_root();
    let Ok(sids) = std::fs::read_dir(&root) else { return out };
    for sid in sids.flatten() {
        let Ok(files) = std::fs::read_dir(sid.path()) else { continue };
        for f in files.flatten() {
            let p = f.path();
            let name = p
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            if !name.starts_with("$I") {
                continue;
            }
            let Ok(bytes) = std::fs::read(&p) else { continue };
            if bytes.len() < 28 {
                continue;
            }
            let size = i64::from_le_bytes(bytes[8..16].try_into().unwrap_or([0; 8])) as u64;
            let path_len = i32::from_le_bytes(bytes[24..28].try_into().unwrap_or([0; 4])) as usize;
            let mut original = if path_len > 0 && path_len < 16000 && 28 + path_len * 2 <= bytes.len() {
                utf16_slice(&bytes[28..28 + path_len * 2])
            } else {
                utf16_slice(&bytes[28..])
            };
            if let Some(i) = original.find('\0') {
                original.truncate(i);
            }
            if original.trim().is_empty() {
                continue;
            }
            let rname = "$R".to_string() + &name[2..];
            let rpath = sid.path().join(&rname);
            if !rpath.exists() {
                continue;
            }
            let rsize = if size > 0 {
                size
            } else {
                std::fs::metadata(&rpath).map(|m| m.len()).unwrap_or(0)
            };
            let name_only = Path::new(&original)
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| original.clone());
            out.push(RecycleItem {
                rfile: rpath.to_string_lossy().into(),
                original,
                size: rsize,
                name: name_only,
            });
        }
    }
    out
}

fn stamp() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub fn restore_recycle(item: &RecycleItem, target: &str) -> String {
    let _ = std::fs::create_dir_all(target);
    let mut dst = PathBuf::from(target).join(&item.name);
    if dst.exists() {
        let stem = Path::new(&item.name)
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        let ext = Path::new(&item.name)
            .extension()
            .map(|e| format!(".{}", e.to_string_lossy()))
            .unwrap_or_default();
        dst = PathBuf::from(target).join(format!("{stem}_{}{ext}", stamp() % 100000));
    }
    match std::fs::copy(&item.rfile, &dst) {
        Ok(_) => format!("✅ 已还原到：{}", dst.display()),
        Err(e) => format!("❌ 还原失败：{e}"),
    }
}

pub fn shadows() -> Vec<ShadowInfo> {
    let mut out = Vec::new();
    let script = "Get-CimInstance Win32_ShadowCopy | Select-Object ID,VolumeName,InstallDate,DeviceObject | ConvertTo-Json -Depth 3";
    let raw = reg::run_cmd(
        "powershell",
        &["-NoProfile", "-Command", &format!("[Console]::OutputEncoding=[Text.Encoding]::UTF8; {script}")],
    );
    let raw = raw.trim().to_string();
    if raw.len() < 5 {
        return out;
    }
    let v: Value = serde_json::from_str(&raw).unwrap_or(Value::Null);
    let arr = v.as_array().cloned().unwrap_or_else(|| vec![v]);
    for e in arr {
        let s = |k: &str| e[k].as_str().unwrap_or_default().to_string();
        let when = s("InstallDate");
        let created = if when.len() >= 14 { when[..14].to_string() } else { when };
        out.push(ShadowInfo {
            id: s("ID"),
            volume: s("VolumeName"),
            created,
            device: s("DeviceObject"),
        });
    }
    out
}

fn copy_recursive(src: PathBuf, dest_root: &Path, n: &mut usize, last: &mut String) -> std::io::Result<()> {
    if src.is_dir() {
        let rd = std::fs::read_dir(src)?;
        for c in rd.flatten() {
            copy_recursive(c.path(), dest_root, n, last)?;
        }
        Ok(())
    } else {
        let rel = src.file_name().map(|x| x.to_string_lossy().into_owned()).unwrap_or_default();
        let target = dest_root.join(&rel);
        std::fs::create_dir_all(target.parent().unwrap_or(dest_root))?;
        std::fs::copy(&src, &target)?;
        *n += 1;
        *last = rel;
        Ok(())
    }
}

pub fn restore_from_shadow(device: &str, rel: &str, dest: &str) -> (usize, String) {
    if device.trim().is_empty() {
        return (0, "❌ 卷影副本信息不完整".into());
    }
    let src = device.trim_end_matches('\\').to_string() + "\\" + rel.trim_start_matches('\\');
    let _ = std::fs::create_dir_all(dest);
    if Path::new(&src).is_dir() {
        let mut n = 0;
        let mut last = String::new();
        if let Ok(rd) = std::fs::read_dir(&src) {
            for f in rd.flatten() {
                let _ = copy_recursive(f.path(), Path::new(dest), &mut n, &mut last);
            }
        }
        (n, format!("✅ 从卷影副本恢复 {n} 个文件"))
    } else if Path::new(&src).is_file() {
        let target = PathBuf::from(dest).join(Path::new(&src).file_name().unwrap_or_default());
        match std::fs::copy(&src, &target) {
            Ok(_) => (1, format!("✅ 已恢复：{}", target.display())),
            Err(e) => (0, format!("❌ 恢复失败：{e}")),
        }
    } else {
        (0, format!("❌ 这一代副本里没有该路径：{rel}"))
    }
}
