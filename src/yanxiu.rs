//! 燕秀工具箱 → 天正 T30 配置档移植（对齐旧蓝本 YanXiuConfigurator.cs）。
//! 把燕秀 VLX 挂进天正独立配置档 TArch30V2：写启动组 / 受信任路径 / 菜单，
//! 并同步 .arg 快照文件，防止天正每次启动重写后被覆盖。

use crate::reg::{self, Hive};
use std::path::PathBuf;

/// 燕秀 / 天正配置参数。
#[derive(Clone, Debug)]
pub struct YanXiuOptions {
    pub yanxiu_dir: String,
    pub t30_dir: String,
    /// 注册表 AutoCAD 版本键（如 R25.0\ACAD-8101:804）。
    pub ac_key: String,
    /// 天正配置档名。
    pub profile: String,
}

impl Default for YanXiuOptions {
    fn default() -> Self {
        Self {
            yanxiu_dir: String::new(),
            t30_dir: String::new(),
            ac_key: r"R25.0\ACAD-8101:804".into(),
            profile: "TArch30V2".into(),
        }
    }
}

/// 备份根目录：文档\极速优化大师备份\燕秀天正配置。
pub fn backup_root() -> PathBuf {
    let root = dirs::document_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("极速优化大师备份")
        .join("燕秀天正配置");
    let _ = std::fs::create_dir_all(&root);
    root
}

/// AutoCAD 下拉可选项（显示文本 → 注册表版本键）。
pub const AC_KEY_OPTIONS: &[(&str, &str)] = &[
    (r"R25.0\ACAD-8101:804（AutoCAD 2025）", r"R25.0\ACAD-8101:804"),
];

fn profile_path(o: &YanXiuOptions, sub: &str) -> String {
    format!(r"SOFTWARE\Autodesk\AutoCAD\{}\Profiles\{}\{}", o.ac_key, o.profile, sub)
}

fn drives() -> Vec<String> {
    (b'C'..=b'Z')
        .map(|c| format!("{}:\\", c as char))
        .filter(|d| std::fs::metadata(d).is_ok())
        .collect()
}

/// 遍历本机 3.Design 目录，找燕秀安装目录（含 CadTool/yanxiu.vlx）。
pub fn detect_yanxiu() -> Option<String> {
    for drive in drives() {
        let design = PathBuf::from(&drive).join("3.Design");
        if !design.is_dir() {
            continue;
        }
        // 常见布局：D:\3.Design\CAD2025\YanXiu（多一层 CAD 版本目录）
        if let Ok(cads) = std::fs::read_dir(&design) {
            for cad in cads.flatten() {
                let cad_dir = cad.path();
                if cad_dir.is_dir() {
                    if let Some(name) = cad_dir.file_name().and_then(|n| n.to_str()) {
                        if name.starts_with("CAD") {
                            let y = cad_dir.join("YanXiu");
                            if y.join("CadTool").join("yanxiu.vlx").is_file() {
                                return Some(y.to_string_lossy().into_owned());
                            }
                        }
                    }
                }
            }
        }
        // 兼容直接放在 3.Design 下，或再深一层的情况
        if let Some(found) = scan_dir_for(&design, "YanXiu") {
            return Some(found);
        }
    }
    None
}

fn scan_dir_for(root: &PathBuf, dir_name: &str) -> Option<String> {
    let mut stack = vec![root.clone()];
    while let Some(cur) = stack.pop() {
    if let Ok(entries) = std::fs::read_dir(&cur) {
            for e in entries.flatten() {
                let p = e.path();
                if p.is_dir() {
                    if p.file_name().and_then(|n| n.to_str()) == Some(dir_name)
                        && p.join("CadTool").join("yanxiu.vlx").is_file()
                    {
                        return Some(p.to_string_lossy().into_owned());
                    }
                    stack.push(p);
                }
            }
        }
    }
    None
}

/// 遍历本机 3.Design，找天正 T30 目录（含 TArch30V2.arg）。
pub fn detect_t30() -> Option<String> {
    for drive in drives() {
        let design = PathBuf::from(&drive).join("3.Design");
        if !design.is_dir() {
            continue;
        }
        if let Ok(cads) = std::fs::read_dir(&design) {
            for cad in cads.flatten() {
                let cad_dir = cad.path();
                if cad_dir.is_dir() {
                    if let Some(name) = cad_dir.file_name().and_then(|n| n.to_str()) {
                        if name.starts_with("CAD") {
                            let t30 = cad_dir.join("T30");
                            if t30.is_dir() && find_arg_files(&t30.to_string_lossy()).is_empty() == false {
                                return Some(t30.to_string_lossy().into_owned());
                            }
                        }
                    }
                }
            }
        }
    }
    None
}

/// 是否已配置燕秀：读启动组 1Startup 是否含 yanxiu.vlx。
pub fn is_installed(o: &YanXiuOptions) -> bool {
    let v = reg::get_string(
        Hive::Hkcu,
        &profile_path(o, r"Dialogs\Appload\Startup"),
        "1Startup",
    );
    v.map(|s| s.to_lowercase().contains("yanxiu.vlx")).unwrap_or(false)
}

/// 收集 T30 目录下的 .arg 快照（根目录 + sys25x64）。
fn find_arg_files(t30: &str) -> Vec<String> {
    let mut list = Vec::new();
    let root = PathBuf::from(t30);
    if t30.is_empty() || !root.is_dir() {
        return list;
    }
    if let Ok(rd) = std::fs::read_dir(&root) {
        for e in rd.flatten() {
            if e.file_name().to_string_lossy() == "TArch30V2.arg" {
                list.push(e.path().to_string_lossy().into_owned());
            }
        }
    }
    let sys = root.join("sys25x64");
    if let Ok(rd) = std::fs::read_dir(&sys) {
        for e in rd.flatten() {
            if e.file_name().to_string_lossy() == "TArch30V2.arg" {
                list.push(e.path().to_string_lossy().into_owned());
            }
        }
    }
    list.sort();
    list.dedup();
    list
}

/// 追加路径到分号分隔的注册表字符串值（去重）。
fn append_path(key: &str, name: &str, additions: &[String]) {
    let cur = reg::get_string(Hive::Hkcu, key, name).unwrap_or_default();
    let mut parts: Vec<String> = cur.split(';').filter(|s| !s.trim().is_empty()).map(|s| s.trim_end_matches('\\').to_string()).collect();
    for a in additions {
        let a_key = a.trim_end_matches('\\');
        if !parts.iter().any(|p| p.eq_ignore_ascii_case(a_key)) {
            parts.push(a.to_string());
        }
    }
    let joined = if parts.is_empty() { String::new() } else { format!("{};", parts.join(";")) };
    reg::set_string(Hive::Hkcu, key, name, &joined);
}

/// 一键配置：备份注册表与 .arg，写配置档，并同步 .arg 快照。
pub fn apply<F: FnMut(String)>(o: &YanXiuOptions, mut log: F) -> Result<String, String> {
    let yanxiu = PathBuf::from(&o.yanxiu_dir);
    let vlx = yanxiu.join("CadTool").join("yanxiu.vlx");
    if !vlx.is_file() {
        return Err(format!("未找到 yanxiu.vlx，请确认燕秀安装目录：{}", vlx.display()));
    }
    let cad_tool = yanxiu.join("CadTool").to_string_lossy().into_owned();
    let common = yanxiu.join("Common").to_string_lossy().into_owned();
    let vlx_s = vlx.to_string_lossy().into_owned();

    let arg_files = find_arg_files(&o.t30_dir);
    let stamp = chrono_stamp();
    let reg_backup = backup_root().join(format!("Profile_{}_{stamp}.reg", o.profile));

    // 备份注册表配置档
    let reg_key = format!(r"HKCU\SOFTWARE\Autodesk\AutoCAD\{}\Profiles\{}", o.ac_key, o.profile);
    let _ = reg::run_cmd_code(
        "reg.exe",
        &["export", &reg_key, &reg_backup.to_string_lossy(), "/y"],
    );
    if reg_backup.is_file() {
        log(format!("已备份配置档：{}", reg_backup.display()));
    } else {
        log("注册表备份失败（配置档可能尚未存在）".to_string());
    }

    // 备份 .arg 快照
    for arg in &arg_files {
        let bak = backup_root().join(format!(
            "{}.{stamp}.bak",
            std::path::Path::new(arg).file_name().and_then(|n| n.to_str()).unwrap_or("arg")
        ));
    if std::fs::copy(arg, &bak).is_ok() {
            log(format!("已备份：{arg}"));
        } else {
            log(format!("arg 备份失败：{arg}"));
        }
    }

    // 写当前配置档（立即生效）
    reg::set_dword(Hive::Hkcu, &profile_path(o, r"Dialogs\Appload\Startup"), "NumStartup", 1);
    reg::set_string(Hive::Hkcu, &profile_path(o, r"Dialogs\Appload\Startup"), "1Startup", &vlx_s);
    append_path(&profile_path(o, "Variables"), "TRUSTEDPATHS", &[cad_tool.clone(), common.clone()]);
    reg::set_dword(Hive::Hkcu, &profile_path(o, "Variables"), "MENUBAR", 1);
    reg::set_string(Hive::Hkcu, &profile_path(o, "Menus"), "pop14", "YANXIU POP1");
    append_path(
        &profile_path(o, "General"),
        "ACAD",
        &[cad_tool.clone()],
    );
    log("已写入配置档 TArch30V2（启动组 / 受信任路径 / 菜单）".into());

    // 同步 .arg，防止天正启动时覆盖
    for arg in &arg_files {
    match sync_arg(o, arg, &cad_tool, &common, &vlx_s) {
            Ok(()) => log(format!("已同步 arg：{arg}")),
            Err(e) => log(format!("arg 写入失败：{arg}（{e}）")),
        }
    }

    Ok("配置完成。启动天正 T30 后，点击菜单栏「燕秀工具箱」即可使用。\n首次启动如弹出燕秀安全检查提示，请点「加入白名单」，不要点「删除」。".into())
}

/// 还原备份：导入最新 .reg，并把 .arg 还原到最新备份。
fn latest_backup(prefix: &str, suffix: &str) -> Option<std::path::PathBuf> {
    let mut best: Option<std::path::PathBuf> = None;
    if let Ok(rd) = std::fs::read_dir(backup_root()) {
        for e in rd.flatten() {
            let n = e.file_name().to_string_lossy().into_owned();
            if n.starts_with(prefix) && n.ends_with(suffix) {
                let cand = e.path();
                let newer = match &best {
                    Some(b) => cand.metadata().and_then(|m| m.modified()).ok()
                        .zip(b.metadata().and_then(|m| m.modified()).ok())
                        .map(|(c, b)| c > b)
                        .unwrap_or(false),
                    None => true,
                };
                if newer { best = Some(cand); }
            }
        }
    }
    best
}

pub fn restore<F: FnMut(String)>(o: &YanXiuOptions, mut log: F) -> String {
    let latest = latest_backup(&format!("Profile_{}_", o.profile), ".reg");
    if let Some(reg) = latest {
        let _ = reg::run_cmd_code("reg.exe", &["import", &reg.to_string_lossy()]);
        log(format!("已还原配置档：{}", reg.display()));
    } else {
        log("未找到可还原的注册表备份".to_string());
    }

    for arg in find_arg_files(&o.t30_dir) {
        let arg_name = std::path::Path::new(&arg).file_name().and_then(|n| n.to_str()).unwrap_or("arg").to_string();
        let bak = latest_backup(&format!("{arg_name}."), ".bak");
        if let Some(bak) = bak {
            if std::fs::copy(&bak, &arg).is_ok() {
                log(format!("已还原：{arg}"));
            }
        }
    }
    "还原完成，重启天正生效。".into()
}

// ---------------- .arg 快照文件编辑器（对齐 RegFileEditor） ----------------

#[derive(Clone)]
enum ArgChangeKind {
    String,
    Dword,
    AppendPath,
}

struct ArgChange {
    section: String,
 name: String,
    kind: ArgChangeKind,
    value: String,
}

fn sync_arg(o: &YanXiuOptions, path: &str, cad_tool: &str, common: &str, vlx: &str) -> Result<(), String> {
    let changes = vec![
        ArgChange { section: "General".into(), name: "ACAD".into(), kind: ArgChangeKind::AppendPath, value: cad_tool.into() },
        ArgChange { section: "Variables".into(), name: "TRUSTEDPATHS".into(), kind: ArgChangeKind::AppendPath, value: cad_tool.into() },
        ArgChange { section: "Variables".into(), name: "TRUSTEDPATHS".into(), kind: ArgChangeKind::AppendPath, value: common.into() },
        ArgChange { section: "Variables".into(), name: "MENUBAR".into(), kind: ArgChangeKind::Dword, value: "1".into() },
        ArgChange { section: "Menus".into(), name: "pop14".into(), kind: ArgChangeKind::String, value: "YANXIU POP1".into() },
        ArgChange { section: r"Dialogs\Appload\Startup".into(), name: "NumStartup".into(), kind: ArgChangeKind::Dword, value: "1".into() },
        ArgChange { section: r"Dialogs\Appload\Startup".into(), name: "1Startup".into(), kind: ArgChangeKind::String, value: vlx.into() },
    ];
    edit_arg_file(o, path, &changes)
}

/// 读取 .arg（兼容 UTF-16LE / UTF-8，ANSI 走 lossy 兜底），按节写入值后原样编码回写。
fn edit_arg_file(o: &YanXiuOptions, path: &str, changes: &[ArgChange]) -> Result<(), String> {
    let bytes = std::fs::read(path).map_err(|e| format!("读取失败：{e}"))?;

    let is_utf16 = bytes.len() >= 2 && bytes[0] == 0xFF && bytes[1] == 0xFE;
    let mut lines: Vec<String>;
    if is_utf16 {
        let utf: Vec<u16> = bytes[2..].chunks(2).map(|c| u16::from_le_bytes([c[0], c.get(1).copied().unwrap_or(0)])).collect();
        lines = String::from_utf16(&utf).map_err(|e| format!("UTF-16 解码失败：{e}"))?.replace("\r\n", "\n").split('\n').map(|s| s.to_string()).collect();
    } else {
        let text = String::from_utf8_lossy(&bytes);
        lines = text.replace("\r\n", "\n").split('\n').map(|s| s.to_string()).collect();
    }

    for ch in changes {
        let sec_header = format!(
            "[HKEY_CURRENT_USER\\Software\\Autodesk\\AutoCAD\\{}\\Profiles\\{}\\{}]",
            o.ac_key, o.profile, ch.section
        );
        let sec_idx = match lines.iter().position(|l| l.trim().eq_ignore_ascii_case(&sec_header)) {
            Some(i) => i,
            None => {
                let needle = format!(r"\Profiles\{}\{}]", o.profile, ch.section);
                let fuzzy = lines.iter().position(|l| l.trim_start().starts_with('[') && l.contains(&needle));
                match fuzzy {
                    Some(i) => i,
                    None => {
                        lines.push(String::new());
                        lines.push(sec_header.clone());
                        lines.len() - 1
                    }
                }
            }
        };

        let sec_end = lines.iter().skip(sec_idx + 1).position(|l| l.trim_start().starts_with('[')).map(|i| sec_idx + 1 + i).unwrap_or(lines.len());

        let existing = lines.iter().skip(sec_idx + 1).position(|l| l.trim_start().starts_with(&format!("\"{}\"", ch.name)));
        let new_line = match ch.kind {
            ArgChangeKind::Dword => {
                let n: u32 = ch.value.parse().unwrap_or(0);
                format!("\"{}\"=dword:{:08X}", ch.name, n)
            }
            ArgChangeKind::AppendPath => {
                let old = if let Some(e) = existing {
                    let line = &lines[sec_idx + 1 + e];
                    extract_quoted(line).unwrap_or_default()
                } else {
                    String::new()
                };
                let mut parts: Vec<String> = old.split(';').filter(|s| !s.trim().is_empty()).map(|s| s.trim_end_matches('\\').to_string()).collect();
                if !parts.iter().any(|p| p.eq_ignore_ascii_case(ch.value.trim_end_matches('\\'))) {
                    parts.push(ch.value.clone());
                }
                let joined = parts.join(";").replace('\\', "\\\\");
                format!("\"{}\"=\"{joined};\"", ch.name)
            }
            ArgChangeKind::String => {
                let v = ch.value.replace('\\', "\\\\");
                format!("\"{}\"=\"{v}\"", ch.name)
            }
        };

        if let Some(e) = existing {
            lines[sec_idx + 1 + e] = new_line;
        } else {
            lines.insert(sec_end, new_line);
        }
    }

    let out = lines.join("\r\n");
    if is_utf16 {
        let wide: Vec<u16> = out.encode_utf16().collect();
        let mut data = vec![0xFF, 0xFE];
        for w in wide {
            data.extend_from_slice(&w.to_le_bytes());
        }
        std::fs::write(path, data).map_err(|e| format!("写入失败：{e}"))
    } else {
        std::fs::write(path, out.as_bytes()).map_err(|e| format!("写入失败：{e}"))
    }
}

/// 从 `"Name"="旧值"` 行提取引号内旧值（还原转义）。
fn extract_quoted(line: &str) -> Option<String> {
    let q: Vec<usize> = line.match_indices('"').map(|(i, _)| i).collect();
    if q.len() >= 2 {
        Some(line[q[1] + 1..*q.last().unwrap()].replace("\\\\", "\\"))
    } else {
        None
    }
}

fn chrono_stamp() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let ns = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    format!("{ns}")
}
