//! 第三方外部引擎统一接入：定位随包「参考软件资料」目录，按 本机已装 → 本地便携/安装包 → 官网引导 处理。
//! 引擎为外部可执行程序，不内嵌进单 exe；找不到本地包时引导到官方发布页。

use std::path::{Path, PathBuf};

use crate::reg;

/// 第三方引擎描述。
#[derive(Clone, Debug)]
pub struct Engine {
    pub id: &'static str,
    pub name: &'static str,
    pub category: &'static str,
    pub note: &'static str,
    /// 本地可执行文件名（小写匹配，支持多个候选名）。
    pub exe_names: &'static [&'static str],
    /// 本地安装包/便携目录相对根的子路径（可选）。
    pub rel_dir: &'static str,
    pub url: &'static str,
    /// winget 包 ID（可选，用于一键安装）。
    pub winget: Option<&'static str>,
}

/// 全部外部引擎目录（对齐 V4 集成说明）。
pub fn catalog() -> Vec<Engine> {
    vec![
        Engine {
            id: "diskgenius",
            name: "DiskGenius 分区/备份",
            category: "磁盘分区",
            note: "磁盘分区、分区备份与还原；闭源外部引擎，不内嵌。",
            exe_names: &["diskgenius_pro_v6.2.0.1829v3_x64-chs.exe"],
            rel_dir: "",
            url: "https://www.diskgenius.cn/",
            winget: None,
        },
        Engine {
            id: "geek",
            name: "Geek 强制卸载",
            category: "软件卸载",
            note: "强制卸载残留软件；闭源外部引擎，我方做残留兜底。",
            exe_names: &["geek软件卸载.exe", "geek.exe"],
            rel_dir: "",
            url: "https://geekuninstaller.com/",
            winget: None,
        },
        Engine {
            id: "mdm",
            name: "Mister Download Manager",
            category: "下载管理",
            note: "开源 IDM 替代品，多线程/断点续传/浏览器接管。",
            exe_names: &["misterdownloadmanager.exe"],
            rel_dir: "",
            url: "https://github.com/anefzaoui/misterdownloadmanager",
            winget: Some("AhmedNefzaoui.MisterDownloadManager"),
        },
        Engine {
            id: "apkstart",
            name: "ApkStart 安卓运行",
            category: "安卓应用",
            note: "内置 QEMU 的 Windows 安卓应用运行器（开源 MIT）。",
            exe_names: &["apkstart.exe"],
            rel_dir: r"tools\ApkStart-portable",
            url: "https://github.com/RoutineMiku/apkstart/releases",
            winget: None,
        },
        Engine {
            id: "lively",
            name: "Lively Wallpaper 动态壁纸",
            category: "桌面美化",
            note: "星数/下载最高的开源动态壁纸引擎，本地唯一内置美化引擎。",
            exe_names: &["lively.exe"],
            rel_dir: r"tools",
            url: "https://github.com/rocksdanister/lively/releases",
            winget: None,
        },
        Engine {
            id: "lume",
            name: "Lume Desktop",
            category: "桌面美化",
            note: "开源桌面美化客户端（AGPL-3.0），未捆绑本地包。",
            exe_names: &["lume.exe"],
            rel_dir: r"tools",
            url: "https://github.com/HloongDev/Lumedesktop/releases",
            winget: None,
        },
        Engine {
            id: "glassboard",
            name: "GlassBoard 毛玻璃 Dock",
            category: "桌面美化",
            note: "毛玻璃 Dock / 灵动岛 / 控制中心（开源）。",
            exe_names: &["glassboard.exe"],
            rel_dir: r"tools\GlassBoard",
            url: "https://github.com/llm147369/GlassBoard-Source/releases",
            winget: None,
        },
        Engine {
            id: "arke",
            name: "Arke 文件管理器",
            category: "桌面美化",
            note: "高颜值快速文件管理器（AGPL-3.0），外置便携拉起。",
            exe_names: &["arke.exe"],
            rel_dir: r"tools",
            url: "https://github.com/Koimsurai/Arke/releases",
            winget: None,
        },
        Engine {
            id: "snipaste",
            name: "Snipaste 截图",
            category: "截图工具",
            note: "截图 / 贴图 / 取色；已装则加入开始菜单与桌面。",
            exe_names: &["snipaste.exe"],
            rel_dir: "",
            url: "https://www.snipaste.com/download.html",
            winget: None,
        },
    ]
}

/// 候选根目录（按顺序取第一个存在的）。
fn root_candidates() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."));
    roots.push(exe_dir.join("参考软件资料"));
    roots.push(exe_dir.join("..").join("参考软件资料"));
    roots.push(PathBuf::from(r"F:\9.豆包工程产物\极速优化大师V4\参考软件资料"));
    roots.push(PathBuf::from(r"F:\9.豆包工程产物\极速优化大师V3.25\参考软件资料"));
    roots
}

fn walk_find(dir: &Path, names: &[&str], depth: usize, out: &mut Option<PathBuf>) {
    if out.is_some() || depth > 5 {
        return;
    }
    let entries = match std::fs::read_dir(dir) {
        Ok(e) => e,
        Err(_) => return,
    };
    for ent in entries.flatten() {
        let path = ent.path();
        if path.is_file() {
            if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                let lower = name.to_lowercase();
                if names.iter().any(|n| lower == n.to_lowercase()) {
                    *out = Some(path);
                    return;
                }
            }
        } else if path.is_dir() {
            walk_find(&path, names, depth + 1, out);
            if out.is_some() {
                return;
            }
        }
    }
}

/// 在候选根目录递归查找引擎主程序，返回绝对路径。
pub fn find(engine: &Engine) -> Option<PathBuf> {
    for root in root_candidates() {
        if !root.exists() {
            continue;
        }
        let base = if engine.rel_dir.is_empty() {
            root.clone()
        } else {
            root.join(engine.rel_dir)
        };
        if !base.exists() {
            continue;
        }
        let mut out = None;
        walk_find(&base, engine.exe_names, 0, &mut out);
        if let Some(p) = out {
            return Some(p);
        }
    }
    None
}

/// 探测本机已装路径（Program Files / LocalAppData 常见目录）。
fn find_installed(exe_names: &[&str]) -> Option<PathBuf> {
    let locals = [
        std::env::var("LOCALAPPDATA").ok().map(|p| PathBuf::from(p).join("Programs")),
        std::env::var("ProgramFiles").ok().map(PathBuf::from),
        std::env::var("ProgramFiles(x86)").ok().map(PathBuf::from),
    ];
    for base in locals.into_iter().flatten() {
        if !base.exists() {
            continue;
        }
        let mut out = None;
        walk_find(&base, exe_names, 0, &mut out);
        if let Some(p) = out {
            return Some(p);
        }
    }
    None
}

/// 拉起引擎：本地存在则启动，否则返回官网引导提示。
pub fn launch(engine: &Engine) -> String {
    let local = find(engine).or_else(|| find_installed(engine.exe_names));
    match local {
        Some(exe) => {
            reg::spawn(exe.to_string_lossy().as_ref(), &[]);
            register_shortcut(&exe, engine.name, engine.note);
            format!("已启动：{}", exe.file_name().unwrap_or_default().to_string_lossy())
        }
        None => {
            reg::open_url(engine.url);
            format!("本地未找到 {}，已打开发布页下载：{}", engine.name, engine.url)
        }
    }
}

/// 用 WScript.Shell 在开始菜单与桌面创建快捷方式（.lnk）。
pub fn register_shortcut(exe: &Path, name: &str, description: &str) -> String {
    if !exe.exists() {
        return format!("程序不存在，无法创建快捷方式：{}", exe.display());
    }
    let exe_q = exe.to_string_lossy().replace('\'', "''");
    let name_q = name.replace('\'', "''");
    let desc_q = description.replace('\'', "''");
    let start_dir = std::env::var("ProgramData")
        .map(|p| PathBuf::from(p).join(r"Microsoft\Windows\Start Menu\Programs"))
        .unwrap_or_else(|_| PathBuf::from("."));
    let desktop = dirs::desktop_dir().unwrap_or_else(|| PathBuf::from("."));
    let _ = std::fs::create_dir_all(&start_dir);

    for target in [start_dir.join(format!("{name}.lnk")), desktop.join(format!("{name}.lnk"))] {
        let dir = exe.parent().map(|d| d.to_string_lossy().to_string()).unwrap_or_default();
        let script = format!(
            "$ws = New-Object -ComObject WScript.Shell; \
             $sc = $ws.CreateShortcut('{target}'); \
             $sc.TargetPath = '{exe_q}'; \
             $sc.Description = '{desc_q}'; \
             $sc.WorkingDirectory = '{dir}'; \
             $sc.Save()",
            target = target.to_string_lossy(),
        );
        let _ = reg::run_cmd("powershell", &["-NoProfile", "-Command", &script]);
    }
    let _ = name_q;
    format!("已创建快捷方式：{name}")
}
