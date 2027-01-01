//! 开机启动项：枚举注册表 Run 键与启动文件夹，禁用先备份到本工具注册表档，可随时启用还原。

use crate::reg::{self, Hive};
use std::path::PathBuf;

#[derive(Clone, Debug)]
pub struct StartupItem {
    pub hive: Option<Hive>,
    /// Reg: 注册表键路径；File: 启动文件夹目录。
    pub path: String,
    pub name: String,
    pub command: String,
    pub location: String,
    /// Reg / File
    pub kind: String,
    pub enabled: bool,
    /// 命中第三方自启关键词时给「建议禁用」。
    pub suggestion: String,
    /// 是否由本工具禁用（可还原）。
    pub disabled_by_us: bool,
}

const RUN_KEYS: &[(Hive, &str, &str)] = &[
    (Hive::Hkcu, r"Software\Microsoft\Windows\CurrentVersion\Run", "注册表 Run（用户）"),
    (Hive::Hklm, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Run", "注册表 Run（机器）"),
    (Hive::Hklm, r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Run", "注册表 Run（32 位）"),
];

/// 本工具禁用项的备份档（HKCU）。
const STORE: &str = r"SOFTWARE\FastOptimizerV5\DisabledStartup";

/// 第三方自启 / 自动更新关键词，命中且非微软项标为「建议禁用」。
const BLOAT_KEYS: &[&str] = &[
    "adobe", "creative cloud", "ccxprocess", "acrotray", "officeclicktorun",
    "teams", "onedrive", "skype", "dropbox", "icloud", "googleupdate", "edgeupdate",
    "thunder", "迅雷", "baidu", "百度", "wangpan", "网盘",
    "qq", "tencent", "微信", "wechat", "dingtalk", "钉钉",
    "netease", "网易", "cloudmusic", "kugou", "酷狗", "sogou", "搜狗", "iflytek", "讯飞",
    "360", "qihoo", "kingsoft", "金山", "wps", "toutiao", "今日头条", "douyin", "抖音",
    "steam", "epic", "riot", "spotify", "potplayer", "drivegenius", "驱动人生", "驱动精灵",
    "updater", "update", "autoupdate", "startup", "自动更新",
];

fn suggest(name: &str, command: &str) -> String {
    let s = format!("{name} {command}").to_lowercase();
    if s.contains("microsoft") || s.contains("windows") {
        return String::new();
    }
    if BLOAT_KEYS.iter().any(|k| s.contains(k)) { "建议禁用".to_string() } else { String::new() }
}

pub fn list() -> Vec<StartupItem> {
    let mut out = Vec::new();

    // 注册表 Run 键
    for &(hive, path, loc) in RUN_KEYS {
        for (name, command) in reg::enum_values(hive, path) {
            if name.trim().is_empty() { continue; }
            let off = command.trim().is_empty() || command.trim().eq_ignore_ascii_case("--disabled--");
            let sug = suggest(&name, &command);
            out.push(StartupItem {
                hive: Some(hive),
                path: path.to_string(),
                name,
                command: if off { "（已被其它工具停用）".into() } else { command.clone() },
                location: loc.to_string(),
                kind: "Reg".into(),
                enabled: !off,
                suggestion: sug,
                disabled_by_us: false,
            });
        }
    }

    // 启动文件夹（用户 / 公共）
    let mut folders: Vec<(PathBuf, &str)> = Vec::new();
    if let Some(home) = dirs::home_dir() {
        folders.push((home.join(r"AppData\Roaming\Microsoft\Windows\Start Menu\Programs\Startup"), "启动文件夹（用户）"));
    }
    if let Some(prog) = std::env::var("ProgramData").map(PathBuf::from).ok() {
        folders.push((prog.join(r"Microsoft\Windows\Start Menu\Programs\Startup"), "启动文件夹（公共）"));
    }
    for (dir, loc) in folders {
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        for ent in rd.flatten() {
            let f = ent.path();
            let Some(fn_) = f.file_name().map(|n| n.to_string_lossy().into_owned()) else { continue };
            if fn_.eq_ignore_ascii_case("desktop.ini") || fn_.ends_with(".disabled") || fn_.starts_with("~$") { continue; }
            let name = f.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or(fn_);
            let sug = suggest(&name, &f.to_string_lossy());
            out.push(StartupItem {
                hive: None,
                path: dir.to_string_lossy().into_owned(),
                name,
                command: f.to_string_lossy().into_owned(),
                location: loc.to_string(),
                kind: "File".into(),
                enabled: true,
                suggestion: sug,
                disabled_by_us: false,
            });
        }
    }

    // 本工具已禁用的备份档
    if let Some(store) = reg::open_read(Hive::Hkcu, STORE) {
        for id in store.enum_keys().flatten() {
            let Ok(item) = store.open_subkey(&id) else { continue };
            let name: String = item.get_value("Name").unwrap_or_default();
            if name.is_empty() { continue; }
            let command: String = item.get_value("Command").unwrap_or_default();
            let location: String = item.get_value("Location").unwrap_or("已禁用".into());
            let path: String = item.get_value("KeyPath").unwrap_or_default();
            let kind: String = item.get_value("Kind").unwrap_or("Reg".into());
            out.push(StartupItem {
                hive: None,
                path,
                suggestion: suggest(&name, &command),
                name,
                command,
                location,
                kind,
                enabled: false,
                disabled_by_us: true,
            });
        }
    }

    // 启用优先，其次名称排序
    out.sort_by(|a, b| b.enabled.cmp(&a.enabled).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    out
}

/// 禁用勾选的启动项：Reg 项先写备份档再删 Run 值；返回日志。
pub fn disable(items: &[StartupItem]) -> Vec<String> {
    let mut logs = Vec::new();
    for it in items.iter().filter(|x| x.enabled) {
        let id = format!("fo5_{}", chrono_id());
        let store_key = format!(r"{}\{}", STORE, id);
        reg::set_string(Hive::Hkcu, &store_key, "Name", &it.name);
        reg::set_string(Hive::Hkcu, &store_key, "Command", &it.command);
        reg::set_string(Hive::Hkcu, &store_key, "Location", &it.location);
        reg::set_string(Hive::Hkcu, &store_key, "KeyPath", &it.path);
        reg::set_string(Hive::Hkcu, &store_key, "Kind", &it.kind);

        if it.kind == "Reg" {
            if let Some(hive) = it.hive {
                if reg::delete_value(hive, &it.path, &it.name) {
                    logs.push(format!("✅ 已禁用：{}", it.name));
                } else {
                    logs.push(format!("❌ 禁用失败：{}", it.name));
                }
            }
        } else {
            logs.push(format!("ℹ️ 启动文件夹项需手动移出：{}（{}）", it.name, it.command));
        }
    }
    if logs.is_empty() { logs.push("没有可禁用的启用项".into()); }
    logs
}

/// 启用被本工具禁用的项：从备份档还原 Reg 值并删档。
pub fn enable(items: &[StartupItem]) -> Vec<String> {
    let mut logs = Vec::new();
    let Some(store) = reg::open_read(Hive::Hkcu, STORE) else { return vec!["备份档不存在".into()] };
    for it in items.iter().filter(|x| !x.enabled && x.disabled_by_us) {
        let mut restored = false;
        for id in store.enum_keys().flatten() {
            let Ok(item) = store.open_subkey(&id) else { continue };
            let name: String = item.get_value("Name").unwrap_or_default();
            if name != it.name { continue; }
            let command: String = item.get_value("Command").unwrap_or_default();
            let path: String = item.get_value("KeyPath").unwrap_or_default();
            let kind: String = item.get_value("Kind").unwrap_or("Reg".into());
            if kind == "Reg" {
                // 还原到原键（HKCU / HKLM 按路径粗分：含 HKLm 判定由调用方记录，这里默认 HKCU，键不存在则跳过）
                let hive = if path.starts_with("SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Run")
                    || path.starts_with("SOFTWARE\\WOW6432") { Hive::Hklm } else { Hive::Hkcu };
                if reg::set_string(hive, &path, &name, &command) { restored = true; }
            }
            let _ = reg::delete_key_tree(Hive::Hkcu, &format!(r"{}\{}", STORE, id));
            break;
        }
        if restored { logs.push(format!("✅ 已启用：{}", it.name)); } else { logs.push(format!("❌ 启用失败：{}", it.name)); }
    }
    if logs.is_empty() { logs.push("没有选中可还原的禁用项".into()); }
    logs
}

/// 简单时间戳 ID，避免依赖 chrono 依赖。
fn chrono_id() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let ns = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    format!("{ns}")
}
