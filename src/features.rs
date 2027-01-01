//! 第二批落地功能：硬件信息、重复文件、预装应用、注册表残留、插件清单、开机服务等。
//! 只读枚举项不修改系统；涉及系统状态的动作（服务禁用、卸载 Appx、防火墙、网速调优）均提供可回退入口。

use crate::reg;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
#[cfg(windows)]
use std::os::windows::process::CommandExt;

/// 执行 PowerShell 脚本，强制 UTF-8 输出，避免中文服务名 / 发布者乱码。
fn ps(script: &str) -> String {
    reg::run_cmd(
        "powershell",
        &["-NoProfile", "-Command",
          &format!("[Console]::OutputEncoding=[System.Text.Encoding]::UTF8; {}", script)],
    )
}

// ---------------- 硬件信息（只读 WMI） ----------------

/// 显卡 / 磁盘 / 电池等本机硬件信息，键值对便于直接渲染。
pub fn hardware() -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();

    let gpu = ps("Get-CimInstance Win32_VideoController | ForEach-Object { $_.Name } | Select-Object -Unique");
    let disk = ps("Get-CimInstance Win32_DiskDrive | ForEach-Object { '{0}  {1:N0} GB' -f $_.Model, ($_.Size/1GB) }");
    let battery = ps("if (Get-CimInstance Win32_Battery) { Get-CimInstance Win32_Battery | ForEach-Object { '{0} · 剩余 {1}%' -f $_.Name, $_.EstimatedChargeRemaining } } else { '未检测到电池（台式机）' }");

    for line in gpu.lines().filter(|l| !l.trim().is_empty()) {
        out.push(("显卡".into(), line.trim().to_string()));
    }
    for line in disk.lines().filter(|l| !l.trim().is_empty()) {
        out.push(("磁盘".into(), line.trim().to_string()));
    }
    for line in battery.lines().filter(|l| !l.trim().is_empty()) {
        out.push(("电池".into(), line.trim().to_string()));
    }
    out
}

// ---------------- 驱动体检 / 备份 / 还原 ----------------

#[derive(Clone, Debug)]
pub struct DriverRow {
    pub device: String,
    pub class: String,
    pub version: String,
    pub date: String,
    pub maker: String,
    pub error_code: i32,
}

impl DriverRow {
    pub fn problem(&self) -> bool {
        self.error_code != 0
    }
    pub fn state(&self) -> String {
        match self.error_code {
            0 => "正常".into(),
            28 => "未装驱动".into(),
            c => format!("异常(码{c})"),
        }
    }
}

/// 列出本机全部已装驱动（版本/日期/厂商/异常码），异常设备排前面。
pub fn list_drivers() -> Vec<DriverRow> {
    let script = r#"
$errs = @{}
Get-CimInstance Win32_PnPEntity | ForEach-Object { if ($_.DeviceID) { $errs[$_.DeviceID] = [int]$_.ConfigManagerErrorCode } }
foreach ($d in Get-CimInstance Win32_PnPSignedDriver) {
  if (-not $d.DeviceName) { continue }
  $ec = 0
  if ($d.DeviceID -and $errs.ContainsKey($d.DeviceID)) { $ec = $errs[$d.DeviceID] }
  $date = ''
  if ($d.DriverDate) { $date = ([datetime]$d.DriverDate).ToString('yyyy-MM-dd') }
  $cls = $d.DeviceClass; if (-not $cls) { $cls = '' }
  $maker = $d.Manufacturer; if (-not $maker) { $maker = '' }
  $ver = $d.DriverVersion; if (-not $ver) { $ver = '' }
  [string]::Join([char]9, @($d.DeviceName, $cls, $ver, $date, $maker, $ec))
}"#;
    let raw = ps(script);
    let mut list = Vec::new();
    for line in raw.lines() {
        let s = line.trim_end_matches('\r');
        if s.is_empty() {
            continue;
        }
        let p: Vec<&str> = s.split('\t').collect();
        if p.len() < 6 {
            continue;
        }
        let ec: i32 = p[5].trim().parse().unwrap_or(0);
        list.push(DriverRow {
            device: p[0].trim().into(),
            class: p[1].trim().into(),
            version: p[2].trim().into(),
            date: p[3].trim().into(),
            maker: p[4].trim().into(),
            error_code: ec,
        });
    }
    list.sort_by(|a, b| {
        b.problem()
            .cmp(&a.problem())
            .then(a.class.cmp(&b.class))
            .then(a.device.cmp(&b.device))
    });
    list
}

fn collect_infs(dir: &str) -> Vec<String> {
    let mut out = Vec::new();
    if let Ok(entries) = std::fs::read_dir(dir) {
        for ent in entries.flatten() {
            let p = ent.path();
            if p.is_dir() {
                out.extend(collect_infs(&p.to_string_lossy()));
            } else if p.extension().and_then(|e| e.to_str()) == Some("inf") {
                out.push(p.to_string_lossy().into_owned());
            }
        }
    }
    out
}

/// 默认驱动备份目录：文档\极速优化大师备份\驱动备份_时间戳。
pub fn default_driver_dir() -> String {
    let doc = dirs::document_dir().unwrap_or_else(|| PathBuf::from("."));
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    doc.join("极速优化大师备份")
        .join(format!("驱动备份_{stamp}"))
        .to_string_lossy()
        .into_owned()
}

/// 把本机第三方驱动导出成文件夹（pnputil /export-driver），重装系统后可直接还原。
pub fn backup_drivers(dir: &str) -> String {
    let _ = std::fs::create_dir_all(dir);
    let (_code, out) = reg::run_cmd_code("pnputil.exe", &["/export-driver", "*", dir]);
    let infs = collect_infs(dir).len();
    if infs == 0 {
        format!("没有导出到驱动（可能全部为系统自带驱动）。pnputil：{}", out.lines().next().unwrap_or(""))
    } else {
        format!("已备份 {infs} 个驱动包到 {dir}")
    }
}

/// 从备份目录批量还原驱动（pnputil /add-driver … /install）。
pub fn restore_drivers(dir: &str) -> String {
    if !Path::new(dir).exists() {
        return format!("备份目录不存在：{dir}");
    }
    let infs = collect_infs(dir);
    if infs.is_empty() {
        return "备份目录里没有 .inf 驱动包".into();
    }
    let mut ok = 0usize;
    let mut fail = 0usize;
    for inf in &infs {
        let (code, _) = reg::run_cmd_code("pnputil.exe", &["/add-driver", inf, "/install"]);
        if code == 0 {
            ok += 1;
        } else {
            fail += 1;
        }
    }
    format!("还原完成：成功 {ok} 个，失败 {fail} 个（重启后生效）")
}

/// 离线网卡一键部署：安装内置有线/无线网卡驱动（装系统后没网卡也能先联网）。
pub fn install_offline_nic(root: &str) -> Vec<String> {
    let mut log = Vec::new();
    for sub in ["NIC", "WLAN"] {
        let dir = PathBuf::from(root).join(sub);
        let infs = collect_infs(&dir.to_string_lossy());
        if infs.is_empty() {
            log.push(format!("⚠️ {sub}：未找到驱动包（{}）", dir.display()));
            continue;
        }
        for inf in infs {
            let (code, out) = reg::run_cmd_code("pnputil.exe", &["/add-driver", &inf, "/install"]);
            let name = Path::new(&inf).file_name().unwrap_or_default().to_string_lossy().into_owned();
            if code == 0 {
                log.push(format!("✅ {sub} 已安装 {name}"));
            } else {
                log.push(format!("❌ {sub} {name} 安装失败（{code}）：{}", out.lines().next().unwrap_or("")));
            }
        }
    }
    log
}

// ---------------- 重复文件（只读扫描，按大小+文件名分组） ----------------

const SKIP_DIRS: &[&str] = &[
    "System Volume Information", "$Recycle.Bin", "$WinREAgent", "Config.Msi", "Recovery",
    "Windows.old", "node_modules", ".git", "AppData",
];

fn walk_dup(root: &Path, out: &mut Vec<(String, u64)>, depth: usize) {
    if depth > 7 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(root) else { return };
    for ent in entries.flatten() {
        let path = ent.path();
        let meta = match ent.metadata() { Ok(m) => m, Err(_) => continue };
        if meta.is_dir() {
            let name = ent.file_name().to_string_lossy().into_owned();
            if SKIP_DIRS.contains(&name.as_str()) { continue; }
            walk_dup(&path, out, depth + 1);
        } else {
            out.push((path.to_string_lossy().into_owned(), meta.len()));
        }
    }
}

/// 返回重复副本组：每组内至少 2 个同名同大小文件；先按大小过滤到 KB 阈值之上。
pub fn dup_files_on(drives: &[String], min_kb: u64) -> Vec<Vec<(String, u64)>> {
    let min_bytes = min_kb.saturating_mul(1024);
    let mut all: Vec<(String, u64)> = Vec::new();
    for d in drives {
        let root = PathBuf::from(format!("{d}:\\"));
        if root.exists() {
            walk_dup(&root, &mut all, 0);
        }
    }
    all.retain(|(_, sz)| *sz >= min_bytes);

    // 按 (文件名, 大小) 分组
    let mut groups: std::collections::BTreeMap<(String, u64), Vec<(String, u64)>> = std::collections::BTreeMap::new();
    for (path, size) in all {
        let name = Path::new(&path).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        groups.entry((name, size)).or_default().push((path, size));
    }
    groups.into_values().filter(|g| g.len() >= 2).take(200).collect()
}

/// 删除给定文件路径，返回 (释放字节数, 失败条数)。
pub fn delete_files(paths: &[String]) -> (u64, usize) {
    let mut freed = 0u64;
    let mut err = 0usize;
    for p in paths {
        match std::fs::metadata(p) {
            Ok(meta) => {
                let sz = meta.len();
                if std::fs::remove_file(p).is_ok() { freed += sz; } else { err += 1; }
            }
            Err(_) => err += 1,
        }
    }
    (freed, err)
}

// ---------------- 预装应用（Appx，只列 Windows 自带臃肿预装） ----------------

pub struct Appx {
    pub name: String,
    pub full_name: String,
    pub title: String,
    pub install_location: String,
    pub is_system: bool,
}

/// 蓝本 Bloat 白名单：只匹配这些 Windows 自带臃肿预装，第三方商店应用一律不列。
const BLOAT: &[&str] = &[
    "clipchamp", "bingnews", "bingweather", "gethelp", "getstarted", "feedbackhub", "solitaire",
    "people", "windowsmaps", "zunevideo", "zunemusic", "skypeapp", "teams", "microsoftteams",
    "phoneexperiencehost", "yourphone", "xbox", "xboxgamebar", "xboxgamingoverlay", "xboxidentityprovider",
    "gamingapp", "spotifyab", "netflix", "facebook", "instagram", "twitter", "tiktok",
    "powerautomate", "microsofttodo", "stickynotes", "mixedreality", "3dbuilder", "officehub",
    "onenote", "cortana", "news", "weather", "communicationsapps", "windowscommunicationsapps",
];

fn friendly(n: &str) -> String {
    let low = n.to_lowercase();
    let s = if low.contains("clipchamp") { "Clipchamp 视频编辑器" }
    else if low.contains("bingnews") { "MSN 资讯" }
    else if low.contains("bingweather") { "MSN 天气" }
    else if low.contains("solitaire") { "纸牌游戏" }
    else if low.contains("zunevideo") { "电影和电视" }
    else if low.contains("zunemusic") { "媒体播放器（旧 Groove）" }
    else if low.contains("xbox") { "Xbox 相关组件" }
    else if low.contains("teams") { "Teams 个人版" }
    else if low.contains("phone") { "手机连接" }
    else if low.contains("feedback") { "反馈中心" }
    else if low.contains("gethelp") { "获取帮助" }
    else if low.contains("people") { "人脉" }
    else if low.contains("maps") { "地图" }
    else if low.contains("skype") { "Skype" }
    else if low.contains("todo") { "Microsoft To Do" }
    else if low.contains("powerautomate") { "Power Automate" }
    else if low.contains("mixedreality") { "混合现实门户" }
    else if low.contains("3dbuilder") { "3D 查看器" }
    else if low.contains("officehub") { "Office Hub" }
    else if low.contains("cortana") { "Cortana" }
    else { n };
    s.to_string()
}

/// 枚举可卸载的 Windows 自带预装；`Windows\SystemApps` 下的系统组件自动跳过。
pub fn appx_list() -> Vec<Appx> {
    let raw = ps("Get-AppxPackage | ForEach-Object { $_.Name + '|' + $_.PackageFullName + '|' + $_.InstallLocation }");
    let mut out: Vec<Appx> = Vec::new();
    for line in raw.lines() {
        let t = line.trim();
        if t.is_empty() { continue; }
        let parts: Vec<&str> = t.splitn(3, '|').collect();
        if parts.len() < 2 || parts[0].is_empty() { continue; }
        let name = parts[0].trim().to_string();
        let full = parts[1].trim().to_string();
        let loc = if parts.len() >= 3 { parts[2].trim().to_string() } else { String::new() };
        let low = name.to_lowercase();
        if !BLOAT.iter().any(|b| low.contains(b)) { continue; }
        let system = loc.to_lowercase().contains(r"\windows\systemapps");
        if system { continue; } // 系统组件受保护，不进可卸载列表
        let title = friendly(&name);
        out.push(Appx { name, full_name: full, title, install_location: loc, is_system: false });
    }
    out.sort_by(|a, b| a.title.cmp(&b.title));
    out
}

/// 卸载指定预装（按 PackageFullName）；返回成功/人话失败原因。
pub fn appx_remove(full: &str) -> String {
    let raw = ps(&format!(
        "try {{ Remove-AppxPackage -Package '{}' -ErrorAction Stop; 'OK' }} catch {{ '× ' + $_.Exception.Message }}",
        full.replace('\'', "''")
    ));
    let t = raw.trim().replace('\r', " ").replace('\n', " ");
    if t.is_empty() { return "❌ 无返回（可能被其它进程占用，注销/重启后再试）".to_string(); }
    if t == "OK" { return "✅ 已卸载".to_string(); }
    human_error(&t)
}

/// 把 PowerShell 抛出的长 HRESULT 压成一句能看懂的话。
fn human_error(raw: &str) -> String {
    if raw.contains("0x80073CFA") || raw.contains("SystemApps") {
        "❌ 系统组件被 Windows 保护（0x80073CFA），不能卸载；已跳过".to_string()
    } else if raw.contains("0x80073CF3") || raw.contains("0x80073D02") {
        "❌ 应用正在运行或被其它包依赖，先关闭相关应用/重启后再试".to_string()
    } else if raw.contains("0x80070005") {
        "❌ 权限不足，请右键以管理员身份运行本软件".to_string()
    } else if raw.contains("0x80073CF9") {
        "❌ 应用商店包存储异常，重启后再试，或用「设置 → 应用」卸载".to_string()
    } else {
        let t = if raw.len() > 160 { format!("{}…", &raw[..160]) } else { raw.to_string() };
        format!("❌ {t}")
    }
}

// ---------------- 注册表残留（扫描 + 可清理） ----------------

#[derive(Clone, Debug)]
pub struct RegLeftover {
    pub hive: reg::Hive,
    pub base: &'static str,
    pub subkey: String,
    pub name: String,
    pub loc: String,
}

/// 扫描卸载条目里指向不存在路径的残留项。
pub fn reg_leftovers() -> Vec<RegLeftover> {
    use crate::reg::{self, Hive};
    let mut out: Vec<RegLeftover> = Vec::new();
    let uninstall_keys = [
        (Hive::Hklm, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall"),
        (Hive::Hklm, r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall"),
        (Hive::Hkcu, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall"),
    ];
    for (hive, base) in uninstall_keys {
        let Some(k) = reg::open_read(hive, base) else { continue };
        for sk in k.enum_keys().flatten() {
            let Ok(item) = k.open_subkey(&sk) else { continue };
            let name: String = item.get_value("DisplayName").unwrap_or_default();
            let loc: String = item.get_value("InstallLocation").unwrap_or_default();
            let icon: String = item.get_value("DisplayIcon").unwrap_or_default();
            let candidate = if !loc.is_empty() { loc.clone() } else { icon };
            if name.is_empty() || candidate.is_empty() { continue; }
            let exists = Path::new(&candidate).exists() || std::fs::metadata(&candidate).is_ok();
            if !exists {
                out.push(RegLeftover { hive, base, subkey: sk, name, loc: candidate });
            }
        }
    }
    out
}

/// 删除指定残留卸载注册表子树，返回结果说明。
pub fn reg_remove(lo: &RegLeftover) -> String {
    let full = format!(r"{}\{}", lo.base, lo.subkey);
    reg::delete_key_tree(lo.hive, &full);
    format!("已清理残留注册表项：{}", lo.name)
}

// ---------------- 浏览器插件 / 扩展（扫描 + 整组删除） ----------------

#[derive(Clone, Debug)]
pub struct PluginItem {
    pub browser: String,
    pub name: String,
    pub id: String,
    pub version: String,
    pub size: u64,
    pub path: String, // 版本目录（删除时取其父目录即扩展 ID 目录）
}

/// 扫描 Edge / Chrome / Chrome Beta / Brave 各 profile 的已安装扩展，按占用降序。
pub fn plugins_scan() -> Vec<PluginItem> {
    let mut out: Vec<PluginItem> = Vec::new();
    let local = dirs::data_local_dir().unwrap_or_default();
    let roots: [(&str, PathBuf); 4] = [
        ("Edge", local.join(r"Microsoft\Edge\User Data")),
        ("Chrome", local.join(r"Google\Chrome\User Data")),
        ("Chrome", local.join(r"Google\Chrome Beta\User Data")),
        ("Brave", local.join(r"BraveSoftware\Brave-Browser\User Data")),
    ];
    for (browser, root) in roots {
        let Ok(profiles) = std::fs::read_dir(&root) else { continue };
        for prof in profiles.flatten() {
            if !prof.path().is_dir() { continue; }
            let ext_dir = prof.path().join("Extensions");
            let Ok(ids) = std::fs::read_dir(&ext_dir) else { continue };
            for id_entry in ids.flatten() {
                if !id_entry.path().is_dir() { continue; }
                let id = id_entry.file_name().to_string_lossy().into_owned();
                let Ok(vers) = std::fs::read_dir(id_entry.path()) else { continue };
                for ver in vers.flatten() {
                    if !ver.path().is_dir() { continue; }
                    let version = ver.file_name().to_string_lossy().into_owned();
                    let manifest = ver.path().join("manifest.json");
                    let mut name = id.clone();
                    let mut ver_name = version.clone();
                    if let Ok(text) = std::fs::read_to_string(&manifest) {
                        if let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) {
                            if let Some(n) = v.get("name").and_then(|x| x.as_str()) {
                                if !n.starts_with("__MSG_") { name = n.to_string(); }
                            }
                            if let Some(vv) = v.get("version").and_then(|x| x.as_str()) {
                                ver_name = vv.to_string();
                            }
                        }
                    }
                    let size = crate::cleaner::dir_size(&ver.path().to_string_lossy());
                    if name.chars().count() > 46 {
                        name = name.chars().take(46).collect::<String>() + "…";
                    }
                    out.push(PluginItem {
                        browser: browser.to_string(),
                        name,
                        id: id.clone(),
                        version: ver_name,
                        size,
                        path: ver.path().to_string_lossy().into_owned(),
                    });
                }
            }
        }
    }
    out.sort_by(|a, b| b.size.cmp(&a.size));
    out
}

/// 删除整个扩展 ID 目录（含各版本），浏览器重启后不再加载。
pub fn plugin_delete(ver_dir: &str) -> String {
    let Some(id_dir) = Path::new(ver_dir).parent() else {
        return "❌ 无法定位扩展目录".to_string();
    };
    match std::fs::remove_dir_all(id_dir) {
        Ok(_) => format!(
            "✅ 已删除浏览器扩展：{}",
            id_dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
        ),
        Err(e) => format!("❌ 删除失败：{e}"),
    }
}

// ---------------- 开机服务 ----------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SvcCat {
    /// 系统关键 / 安全 / 网络 / 音频 / 驱动，默认不推荐停用
    Keep,
    /// 公认低风险，可推荐禁用（第三方更新器 / 遥测等）
    Recommend,
    /// 第三方但性质不明，谨慎处理
    Caution,
}

#[derive(Clone, Debug)]
pub struct Svc {
    pub name: String,
    pub display: String,
    pub start: String,
    pub state: String,
    pub path: String,
}

impl Svc {
    /// 蓝本 V4 推荐禁用清单：诊断遥测、地图、零售演示、传真、媒体共享、远程注册表、超级预读。
    /// 另有第三方更新器/遥测常见项一并纳入推荐。
    pub fn is_recommended(&self) -> bool {
        let n = self.name.to_lowercase();
        const REC: &[&str] = &[
            "diagtrack",            // 连接用户体验和遥测
            "mapsbroker",           // 地图下载管理器
            "retaildemo",           // 零售演示服务
            "fax",                  // 传真
            "wmpnetworksvc",        // Windows 媒体播放器网络共享
            "remoteregistry",       // 远程注册表
            "sysmain",              // 超级预读（Superfetch）
            "dmwappushservice",     // WAP 推送消息路由
            "adobeupdateservice",   // Adobe 更新
            "adobearmservice",      // Adobe 更新监视器
            "gupdate",              // Google 更新
            "gupdatem",
            "xblauthmanager",       // Xbox 身份验证
            "xblgamesave",          // Xbox 游戏存档
            "xboxnetapissvc",       // Xbox 网络 API
            "xboxgip",              // Xbox 外设
            "gaming services",       // 游戏服务
            "gamebarpresencewriter",// Game Bar 状态写入
            "phone service",        // 手机连接
            "cdpusersvc",           // 跨设备体验
            "messagestore",         // 消息存储
            "sharedaccess",         // Internet 连接共享
            "wisvc",                // Windows Insider
            "wercplsupport",        // 错误报告
            "remoteregistry",
            "tabletinputservice",    // 触摸键盘/手写面板
            "sensr",                // 传感器服务
            "shellhwdetection",     // 硬件检测
            "scardsvc",             // 智能卡
            "scdeviceenum",         // 智能卡设备枚举
            "lfsvc",                // 地理位置
            "diagnosticshub",       // 诊断中心
            "dps",                  // 诊断策略
            "dcap",                 // 设备关联
            "camsvc",               // 摄像头帧服务器
            "frameserver",
            "storsvc",              // 存储服务（谨慎，仅推荐项不强制）
            "trkwks",               // 分布式链接跟踪客户端
            "w32time",              // 时间同步（按需）
            "seclogon",             // 二次登录（按需）
            "lltdsvc",              // 链路层拓扑发现
        ];
        REC.contains(&n.as_str())
    }

    /// 服务分类：先看是否命中推荐清单，再按是否系统自带判定。
    pub fn category(&self) -> SvcCat {
        if self.is_recommended() {
            return SvcCat::Recommend;
        }
        let p = self.path.to_lowercase();
        let n = self.name.to_lowercase();
        // 网络、打印、输入、音频、安全、许可、CAD/设计软件依赖等关键服务，即使位于系统目录也不进入推荐禁用。
        const KEEP_NAMES: &[&str] = &[
            "rpcss", "rpcep", "dcomlaunch", "lsm", "winmgmt", "eventlog", "eventSystem",
            "plugplay", "power", "profsvc", "userprofile", "mpssvc", "bfe", "mpssvc",
            "windefend", "wscsvc", "securityhealthservice", "wlanautoconfig", "wcmsvc",
            "nsi", "netman", "netprofm", "dhcp", "dnscache", "tcpip", "lanmanworkstation",
            "lanmanserver", "browser", "fdrespub", "fdhost", "upnphost", "ssdpdiscovery",
            "spooler", "printnotify", "audiosrv",
            "audioendpointbuilder", "mmcss", "textinputmanagement", "tabletinputservice",
            "themes", "fonts", "cryptsvc", "msiserver", "installservice", "license",
            "clipsvc", "cscservice", "schedule", "systemeventsbroker", "coremessaging",
            "tiledatamodelsvc", "stateRepository", "appxsrv", "cbdhsvc", "gpsvc",
            "winlogon", "userManager", "sgrmbroker", "wudfpf", "umfd", "storsvc",
            "storqosflt", "nvsvc", "amdkmd", "intel", "nvidia", "autodesk", "adsk",
            "flexnet", "fnp", "solidworks", "coredl", "coreldraw", "gstar", "tangent",
            "zhcd", "cad", "revit", "navisworks", "photoshop", "adobe", "acrobat",
            "office", "winword", "excel", "powerpoint", "outlook", "onenote",
            "wps", "kingsoft", "printer", "print", "lprsvc", "network", "dns",
            "workstation", "server", "sharedaccess", "upnp", "ssdp",
        ];
        if KEEP_NAMES.iter().any(|k| n.contains(k)) {
            return SvcCat::Keep;
        }
        let ms = p.is_empty()
            || p.contains("\\windows\\system32")
            || p.contains("\\windows\\syswow64")
            || p.contains("\\windows\\servicing")
            || p.contains("\\windows\\");
        if ms { SvcCat::Keep } else { SvcCat::Caution }
    }
}

/// 枚举本机服务（只读）。
pub fn services() -> Vec<Svc> {
    let raw = ps("Get-CimInstance Win32_Service | Sort-Object Name | ForEach-Object { ($_.Name + '||' + $_.DisplayName + '||' + $_.StartMode + '||' + $_.State + '||' + $_.PathName) }");
    raw.lines()
        .filter_map(|l| {
            let mut it = l.splitn(5, "||");
            let name = it.next()?.trim().to_string();
            let display = it.next().unwrap_or_default().trim().to_string();
            let start = it.next().unwrap_or_default().trim().to_string();
            let state = it.next().unwrap_or_default().trim().to_string();
            let path = it.next().unwrap_or_default().trim().to_string();
            if name.is_empty() { None } else { Some(Svc { name, display, start, state, path }) }
        })
        .collect()
}

/// 调整服务启动类型：disabled / manual / auto。需管理员。
pub fn service_set(name: &str, kind: &str) -> String {
    let sc = match kind {
        "disabled" => "disabled",
        "manual" => "demand",
        "auto" => "auto",
        _ => return "❌ 未知启动类型".into(),
    };
    let (code, out) = reg::run_cmd_code("sc", &["config", name, "start=", sc]);
    if code != 0 {
        return format!("❌ 设置失败：{name}（{}）", extract_err(&out));
    }
    // 禁用时把失败恢复策略改为“无操作”，避免系统在服务崩溃后偷偷拉起（对齐蓝本 V4）。
    if kind == "disabled" {
        let _ = reg::run_cmd_code("sc", &["failure", name, "reset=", "0", "actions=", "////"]);
    }
    format!("✅ 已设置服务：{name} → {kind}")
}

// ---------------- 网速优化（可逆） ----------------

const TCPIP_INTERFACES: &str = r"SYSTEM\CurrentControlSet\Services\Tcpip\Parameters\Interfaces";

#[derive(Clone, Debug)]
pub struct Nic {
    pub name: String,
    pub desc: String,
    pub info: String,
}

/// 枚举物理网卡（只读）。
pub fn list_adapters() -> Vec<Nic> {
    let raw = ps("Get-NetAdapter -Physical | ForEach-Object { ($_.Name + '||' + $_.InterfaceDescription + '||' + $_.Status + ' ' + $_.LinkSpeed) }");
    raw.lines().filter_map(|l| {
        let mut it = l.splitn(3, "||");
        let name = it.next()?.trim().to_string();
        let desc = it.next().unwrap_or_default().trim().to_string();
        let info = it.next().unwrap_or_default().trim().to_string();
        if name.is_empty() { None } else { Some(Nic { name, desc, info }) }
    }).collect()
}

/// 关闭选中网卡的省电关闭（不允许系统为省电断开网卡），需管理员。
pub fn nic_power_keep(name: &str) -> String {
    let safe = name.replace('\'', "''");
    ps(&format!("Set-NetAdapterPowerManagement -Name '{}' -AllowComputerToTurnOffDevice Disabled -NoRestart -ErrorAction SilentlyContinue", safe));
    format!("已设置网卡「{}」不允许系统关闭以省电", name)
}

/// 注册表 / netsh 层面的网络调优，附还原入口。
pub fn net_tweak() -> Vec<String> {
    let mut log = Vec::new();
    // QoS 保留带宽 20% → 0（解除预留带宽）
    reg::set_dword(reg::Hive::Hklm, r"SOFTWARE\Policies\Microsoft\Windows\Psched", "NonBestEffortLimit", 0);
    // 多媒体网络节流关闭（0xFFFFFFFF = 不限速）
    reg::set_dword(reg::Hive::Hklm, r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile", "NetworkThrottlingIndex", u32::MAX);
    // 传递优化仅走 HTTP，不再 P2P 上行占带宽
    reg::set_dword(reg::Hive::Hklm, r"SOFTWARE\Policies\Microsoft\Windows\DeliveryOptimization", "DODownloadMode", 0);

    reg::run_cmd("netsh", &["int", "tcp", "set", "global", "autotuninglevel=normal"]);
    reg::run_cmd("netsh", &["int", "tcp", "set", "global", "rss=enabled"]);
    reg::run_cmd("netsh", &["int", "tcp", "set", "global", "ecncapability=disabled"]);
    reg::run_cmd("netsh", &["int", "tcp", "set", "global", "timestamps=disabled"]);
    reg::run_cmd("netsh", &["int", "tcp", "set", "supplemental", "internet", "congestionprovider=ctcp"]);

    let mut n = 0usize;
    if let Some(base) = reg::open_read(reg::Hive::Hklm, TCPIP_INTERFACES) {
        for sk in base.enum_keys().flatten() {
            let Ok(ifk) = base.open_subkey(&sk) else { continue };
            let ip: String = ifk.get_value("DhcpIPAddress").unwrap_or_default();
            let ip2: String = ifk.get_value("IPAddress").unwrap_or_default();
            let addr = if !ip.is_empty() { ip } else { ip2 };
            if addr.is_empty() || addr == "0.0.0.0" { continue; }
            let full = format!(r"{}\{}", TCPIP_INTERFACES, sk);
            reg::set_dword(reg::Hive::Hklm, &full, "TcpAckFrequency", 1);
            reg::set_dword(reg::Hive::Hklm, &full, "TCPNoDelay", 1);
            n += 1;
        }
    }
    reg::run_cmd("ipconfig", &["/flushdns"]);
    log.push(format!("TCP 全局：自动调节 normal、RSS 开启、关闭 ECN、拥塞控制 ctcp；关闭 Nagle（{} 个联网接口），已刷新 DNS", n));
    log
}

pub fn net_tweak_revert() -> Vec<String> {
    let mut n = 0usize;
    reg::delete_value(reg::Hive::Hklm, r"SOFTWARE\Policies\Microsoft\Windows\Psched", "NonBestEffortLimit");
    reg::set_dword(reg::Hive::Hklm, r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile", "NetworkThrottlingIndex", 10);
    reg::delete_value(reg::Hive::Hklm, r"SOFTWARE\Policies\Microsoft\Windows\DeliveryOptimization", "DODownloadMode");
    if let Some(base) = reg::open_read(reg::Hive::Hklm, TCPIP_INTERFACES) {
        for sk in base.enum_keys().flatten() {
            let full = format!(r"{}\{}", TCPIP_INTERFACES, sk);
            reg::delete_value(reg::Hive::Hklm, &full, "TcpAckFrequency");
            reg::delete_value(reg::Hive::Hklm, &full, "TCPNoDelay");
            n += 1;
        }
    }
    reg::run_cmd("netsh", &["int", "tcp", "set", "global", "autotuninglevel=normal"]);
    reg::run_cmd("netsh", &["int", "tcp", "set", "global", "ecncapability=disabled"]);
    reg::run_cmd("netsh", &["int", "tcp", "set", "global", "timestamps=disabled"]);
    reg::run_cmd("ipconfig", &["/flushdns"]);
    vec![format!("已恢复 Nagle（{} 个接口），TCP 全局恢复系统默认，已刷新 DNS", n)]
}

// ---------------- 一键共享文件夹 / 分区（SMB + NTFS 双授权） ----------------

/// 把指定目录（可到卷根）设为网络共享，Everyone 在共享权限与 NTFS 安全两处都给可读可写、继承子项。
pub fn share_folder(dir: &str, share_name: &str) -> String {
    let dir = dir.trim();
    if dir.is_empty() {
        return "❌ 请选择要共享的文件夹或分区".to_string();
    }
    if !std::path::Path::new(dir).exists() {
        return format!("❌ 路径不存在：{dir}");
    }
    let name = if share_name.trim().is_empty() {
        std::path::Path::new(dir).file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| "Share".to_string())
    } else {
        share_name.trim().to_string()
    };
    if name.chars().any(|c| ['\\', '/', ':', '*', '?', '"', '<', '>', '|'].contains(&c)) {
        return format!("❌ 共享名包含非法字符：{name}");
    }

    let mut log = Vec::new();

    // 微软 Windows 11 官方“授予访问权限”流程：
    // 专用网络 → 网络发现/文件共享 → 共享文件夹 → 共享权限 → NTFS 安全权限。
    // 这里不依赖旧版“小手托文件夹”图标，而是回读 SMB 共享、权限和 \\localhost。
    let setup_script = format!(r#"
$ErrorActionPreference = 'Continue'
$dir = '{dir}'
$name = '{name}'
$log = @()
$shareCreated = $false
$ntfsOk = $false
$shareError = ''
$ntfsError = ''

function Add-Log([string]$Text) {{ $script:log += $Text }}

# 1. 仅把当前活动的可信专用网络用于网络发现；公共网络不自动放开。
$profiles = Get-NetConnectionProfile -ErrorAction SilentlyContinue
foreach ($p in $profiles) {{
    if ($p.IPv4Connectivity -eq 'Internet' -or $p.IPv4Connectivity -eq 'LocalNetwork') {{
        if ($p.NetworkCategory -ne 'Private') {{
            try {{ Set-NetConnectionProfile -InterfaceIndex $p.InterfaceIndex -NetworkCategory Private -ErrorAction Stop; Add-Log "已将网络「$($p.Name)」设为专用" }}
            catch {{ Add-Log "⚠ 网络类型设置失败：$($_.Exception.Message)" }}
        }}
    }}
}}

# 2. 微软要求的网络发现/文件共享服务；功能发现服务使用自动延迟启动。
$services = @(
    @('LanmanServer','Server'),
    @('LanmanWorkstation','Workstation'),
    @('FDHost','功能发现提供程序主机'),
    @('FDResPub','功能发现资源发布'),
    @('SSDPSRV','SSDP 发现'),
    @('upnphost','UPnP 设备主机')
)
foreach ($item in $services) {{
    $svc = Get-Service -Name $item[0] -ErrorAction SilentlyContinue
    if (-not $svc) {{ Add-Log "⚠ 未找到服务 $($item[0])"; continue }}
    $startType = if ($item[0] -in @('FDHost','FDResPub')) {{ 'AutomaticDelayedStart' }} else {{ 'Automatic' }}
    try {{
        Set-Service -Name $item[0] -StartupType $startType -ErrorAction Stop
        if ($svc.Status -ne 'Running') {{ Start-Service -Name $item[0] -ErrorAction Stop }}
        Add-Log "✅ $($item[1]) 已启动"
    }} catch {{
        Add-Log "⚠ $($item[1]) 启动失败：$($_.Exception.Message)"
    }}
}}

# 3. 启用网络发现和文件/打印机共享防火墙规则。
# DisplayGroup 是本地化字符串，中文系统上写英文名一定找不到；
# 这里用与语言无关的规范化组 ID（FirewallAPI.dll 间接字符串），失败再退回 netsh 本地化名。
$groupIds = @('@FirewallAPI.dll,-28502', '@FirewallAPI.dll,-32752')
$groupLabels = @('文件和打印机共享', '网络发现')
for ($i = 0; $i -lt $groupIds.Count; $i++) {{
    $gid = $groupIds[$i]
    $glabel = $groupLabels[$i]
    $done = $false
    try {{
        Set-NetFirewallRule -Group $gid -Enabled True -ErrorAction Stop
        $done = $true
    }} catch {{
        foreach ($alias in @($glabel, 'File and Printer Sharing', 'Network Discovery')) {{
            $null = & netsh advfirewall firewall set rule group="$alias" new enable=Yes 2>&1
            if ($LASTEXITCODE -eq 0) {{ $done = $true; break }}
        }}
    }}
    if ($done) {{ Add-Log "✅ 已启用防火墙组：$glabel" }}
    else {{ Add-Log "⚠ 未能确认启用防火墙组：$glabel（局域网不通时请到 Windows 安全中心手动勾选）" }}
}}

# 4. 微软官方路径：设置 → 网络和 Internet → 高级网络设置 → 高级共享设置。
# 密码保护共享关闭后，Everyone 才能在不输入账户密码的情况下访问；
# 不使用旧版 Guest/ForceGuest 注册表猜测，避免把不安全的旧策略当成官方开关。
$passwordSharing = $false
try {{
    $lsa = Get-ItemProperty -Path 'HKLM:\SYSTEM\CurrentControlSet\Control\Lsa' -ErrorAction SilentlyContinue
    $anon = $lsa.everyoneincludesanonymous
    $passwordSharing = ($anon -ne 1)
    if ($passwordSharing) {{
        Add-Log 'ℹ 当前系统可能仍启用密码保护共享；若访问时要求账号密码，请在“高级共享设置 → 所有网络”中关闭。'
    }} else {{
        Add-Log '✅ 已检测到匿名/Everyone 访问相关配置，仍建议以实际 \\localhost 验证为准。'
    }}
}} catch {{ Add-Log "⚠ 密码保护共享状态读取失败：$($_.Exception.Message)" }}

# 5. 清理同名旧共享，再按微软“特定人员 → 所有人 → 读取/写入”的等价结果创建。
$existing = Get-SmbShare -Name $name -ErrorAction SilentlyContinue
if ($existing) {{
    try {{ Remove-SmbShare -Name $name -Force -ErrorAction Stop; Add-Log "已删除旧共享 $name" }}
    catch {{ Add-Log "⚠ 删除旧共享失败：$($_.Exception.Message)" }}
}}
try {{
    # 关键：ReadAccess 与 ChangeAccess 不能同时给同一个账户，否则 New-SmbShare 报“参数错误”。
    # Change 已包含读取，对应官方“读取/写入”。
    New-SmbShare -Name $name -Path $dir -ChangeAccess 'Everyone' -ErrorAction Stop | Out-Null
    $shareCreated = $true
    Add-Log '✅ 已创建 SMB 共享，共享权限：Everyone 读取/写入'
}} catch {{
    $shareError = $_.Exception.Message
    # 回退 1：先建空共享，再单独授权
    try {{
        New-SmbShare -Name $name -Path $dir -ErrorAction Stop | Out-Null
        Grant-SmbShareAccess -Name $name -AccountName 'Everyone' -AccessRight Change -Force -ErrorAction Stop | Out-Null
        $shareCreated = $true
        $shareError = ''
        Add-Log '✅ 已创建共享并单独授予 Everyone 更改/读取权限'
    }} catch {{
        $shareError = "$shareError / 回退授权：$($_.Exception.Message)"
        # 回退 2：net share 老命令，兼容性最好
        $netOut = & net.exe share "$name=$dir" /grant:"Everyone,CHANGE" 2>&1 | Out-String
        if ($LASTEXITCODE -eq 0) {{
            $shareCreated = $true
            $shareError = ''
            Add-Log '✅ 已通过 net share 创建共享（Everyone 更改/读取）'
        }} else {{
            $shareError = "$shareError / net share：$($netOut.Trim())"
        }}
    }}
}}

# 6. NTFS 层授予 Everyone 修改权限并继承到子项；SID 避免中文账户名差异。
if ($shareCreated) {{
    try {{
        $acl = Get-Acl -LiteralPath $dir
        $rule = New-Object System.Security.AccessControl.FileSystemAccessRule(
            'S-1-1-0',
            'Modify,ReadAndExecute,ListDirectory,Read,Write',
            'ContainerInherit,ObjectInherit',
            'None',
            'Allow'
        )
        $acl.SetAccessRule($rule)
        Set-Acl -LiteralPath $dir -AclObject $acl -ErrorAction Stop
        $ntfsOk = $true
        Add-Log '✅ NTFS 权限：Everyone 可读取、写入、修改，并继承到子文件和子文件夹'
    }} catch {{
        $ntfsError = $_.Exception.Message
        Add-Log "⚠ NTFS 权限设置失败：$ntfsError"
    }}
}}

# 7. 回读共享、共享权限、NTFS 权限、网络配置和 SMB 服务状态。
$share = Get-SmbShare -Name $name -ErrorAction SilentlyContinue
$shareAccess = Get-SmbShareAccess -Name $name -ErrorAction SilentlyContinue | Where-Object {{ $_.AccountName -match 'Everyone|所有人|S-1-1-0' }}
$ntfs = Get-Acl -LiteralPath $dir -ErrorAction SilentlyContinue
$ntfsRule = $ntfs.Access | Where-Object {{ $_.IdentityReference -match 'Everyone|所有人|S-1-1-0' -and $_.FileSystemRights -match 'Modify|Write|Read' }} | Select-Object -First 1
$network = Get-NetConnectionProfile -ErrorAction SilentlyContinue | Select-Object -First 1
$ip = (Get-NetIPAddress -AddressFamily IPv4 -ErrorAction SilentlyContinue | Where-Object {{ $_.IPAddress -notlike '127.*' -and $_.IPAddress -notlike '169.254.*' -and $_.PrefixOrigin -ne 'WellKnown' }} | Sort-Object InterfaceIndex | Select-Object -First 1).IPAddress
$server = Get-Service LanmanServer -ErrorAction SilentlyContinue
$firewall = Get-NetFirewallRule -Group '@FirewallAPI.dll,-28502' -Enabled True -ErrorAction SilentlyContinue | Select-Object -First 1
[pscustomobject]@{{
    ShareCreated=[bool]$share;
    ShareName=$share.Name;
    SharePath=$share.Path;
    ShareAccess=($shareAccess.AccessRight -join ',');
    NtfsOk=[bool]$ntfsRule;
    Ntfs=($ntfsRule.FileSystemRights -join ',');
    Network=$network.Name;
    Category=$network.NetworkCategory;
    IpAddress=$ip;
    ServerStatus=$server.Status;
    FirewallOk=[bool]$firewall;
    PasswordSharing=$passwordSharing;
    ShareError=$shareError;
    NtfsError=$ntfsError;
    Log=($log -join "`n")
}} | ConvertTo-Json -Compress
"#, dir = dir, name = name);
    let setup = ps(&setup_script);
    let mut share_created = false;
    let mut ntfs_ok = false;
    let mut share_access = String::new();
    let mut ntfs_rights = String::new();
    let mut ip = String::new();
    let mut network = String::new();
    let mut share_error = String::new();
    let mut ntfs_error = String::new();
    let mut server_status = String::new();
    let mut firewall_ok = false;
    let mut password_sharing = false;

    // 只解析最后一个 JSON 对象，避免 PowerShell 进度/警告文本干扰。
    if let Some(json_start) = setup.rfind('{') {
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(&setup[json_start..]) {
            share_created = v["ShareCreated"].as_bool().unwrap_or(false);
            ntfs_ok = v["NtfsOk"].as_bool().unwrap_or(false);
            share_access = v["ShareAccess"].as_str().unwrap_or("").to_string();
            ntfs_rights = v["Ntfs"].as_str().unwrap_or("").to_string();
            ip = v["IpAddress"].as_str().unwrap_or("").trim().to_string();
            network = v["Network"].as_str().unwrap_or("").trim().to_string();
            server_status = v["ServerStatus"].as_str().unwrap_or("").trim().to_string();
            firewall_ok = v["FirewallOk"].as_bool().unwrap_or(false);
            password_sharing = v["PasswordSharing"].as_bool().unwrap_or(false);
            share_error = v["ShareError"].as_str().unwrap_or("").trim().to_string();
            ntfs_error = v["NtfsError"].as_str().unwrap_or("").trim().to_string();
            if let Some(detail) = v["Log"].as_str() {
                log.push(detail.replace("\\r\\n", "\n").replace("\\n", "\n"));
            }
        }
    }

    if !share_created {
        let reason = if share_error.is_empty() {
            extract_err(&setup)
        } else {
            share_error
        };
        log.push(format!("❌ 共享未创建：{reason}"));
        log.push("请确认当前程序以管理员身份运行、路径可访问，且没有被安全软件拦截。".to_string());
        return format!("❌ 共享失败「{name}」→ {dir}\n{}", log.join("\n"));
    }

    if share_access.trim().is_empty() {
        log.push("⚠ 共享已创建，但未回读到 Everyone 共享权限；请在“高级共享”中检查权限。".to_string());
    } else {
        log.push(format!("✅ 共享权限回读：{share_access}"));
    }

    if ntfs_ok {
        log.push(format!("✅ NTFS 权限回读：{ntfs_rights}"));
    } else {
        let reason = if ntfs_error.is_empty() {
            "未匹配到 Everyone 可写规则".to_string()
        } else {
            ntfs_error
        };
        log.push(format!("⚠ 共享已创建，但 NTFS 写入权限未完成：{reason}"));
    }

    if !network.is_empty() {
        log.push(format!("当前网络：{network}（已按专用网络处理）"));
    }
    if !server_status.is_empty() {
        log.push(if server_status.eq_ignore_ascii_case("Running") {
            "✅ Server（LanmanServer）服务正在运行。".to_string()
        } else {
            format!("⚠ Server 服务状态为 {server_status}，可能导致无法访问共享。")
        });
    }
    log.push(if firewall_ok {
        "✅ 文件和打印机共享防火墙规则已启用。".to_string()
    } else {
        "⚠ 未回读到已启用的文件和打印机共享防火墙规则。".to_string()
    });
    if password_sharing {
        log.push("⚠ 检测到密码保护共享可能仍开启；请在“高级共享设置 → 所有网络”关闭，或使用有权限的账户访问。".to_string());
    }

    // 8. 刷新资源管理器；图标由 Shell 按共享状态绘制，不强制旧版小手图标。
    let _ = ps("(New-Object -ComObject Shell.Application).Windows() | ForEach-Object { $_.Refresh() }");

    // 9. 按微软官方排障方式做本机访问验证：\\localhost 能枚举到共享名。
    let verify_script = format!(
        "$p='\\\\localhost\\{name}'; try {{ $items=Get-ChildItem -LiteralPath $p -ErrorAction Stop; 'LOCALHOST_OK:'+$items.Count }} catch {{ 'LOCALHOST_FAIL:'+$_.Exception.Message }}",
        name = name
    );
    let verify = ps(&verify_script);
    let localhost_ok = verify.contains("LOCALHOST_OK:");
    if localhost_ok {
        log.push("✅ 本机访问验证通过：\\\\localhost 可打开该共享。".to_string());
    } else {
        let reason = extract_err(&verify);
        log.push(format!("⚠ 本机访问验证未通过：{reason}。共享和权限已回读，但仍需检查密码保护共享、防火墙或当前账户权限。"));
    }

    let access = if ip.is_empty() {
        format!("\\\\计算机名\\{name}")
    } else {
        format!("\\\\{ip}\\{name}")
    };
    log.push(format!("局域网访问地址：{access}"));
    log.push("验证方式：资源管理器地址栏输入 \\\\localhost，或右键文件夹 → 属性 → 共享，应能看到共享名和“读取/写入”权限。".to_string());
    log.push("说明：Windows 11 不一定继续显示旧版“小手托文件夹”图标；图标不变不代表共享失败，应以 \\\\localhost、共享属性和 Get-SmbShare 回读为准。".to_string());

    if ntfs_ok && !share_access.trim().is_empty() && localhost_ok && server_status.eq_ignore_ascii_case("Running") {
        format!("✅ 共享配置完成「{name}」→ {dir}\n{}", log.join("\n"))
    } else {
        format!("⚠ 共享已创建，但验证仍不完整「{name}」→ {dir}\n{}", log.join("\n"))
    }
}

/// 从命令输出里提取含错误说明的行（跳过回显表头/空行）。
fn extract_err(out: &str) -> String {
    let lines: Vec<&str> = out.lines().map(|s| s.trim()).filter(|s| !s.is_empty()).collect();
    if let Some(e) = lines.iter().find(|l| {
        let lo = l.to_lowercase();
        lo.contains("error") || lo.contains("错误") || lo.contains("存在")
            || lo.contains("拒绝") || lo.contains("denied") || lo.contains("already")
    }) {
        return e.to_string();
    }
    lines.last().map(|s| s.to_string()).unwrap_or_else(|| "未知错误".to_string())
}

/// 删除指定共享（仅解除共享，不删本机文件）。
pub fn unshare_folder(share_name: &str) -> String {
    let name = share_name.trim();
    if name.is_empty() { return "❌ 共享名为空".to_string(); }
    let script = format!(
        "$s=Get-SmbShare -Name '{esc}' -ErrorAction SilentlyContinue; if(-not $s){{'NOT_FOUND'; exit 0}}; try {{ Remove-SmbShare -Name '{esc}' -Force -ErrorAction Stop; 'REMOVED' }} catch {{ $_.Exception.Message; exit 1 }}",
        esc = ps_quote(name)
    );
    let out = ps(&script);
    if out.contains("REMOVED") || out.contains("NOT_FOUND") {
        format!("✅ 已解除共享「{name}」")
    } else {
        format!("❌ 解除失败：{}", extract_err(&out))
    }
}

/// 只读取并验证共享状态，不修改文件或权限。
pub fn verify_share(share_name: &str) -> String {
    let name = share_name.trim();
    if name.is_empty() { return "❌ 请先填写共享名".to_string(); }
    let esc = ps_quote(name);
    let script = format!(
        "$s=Get-SmbShare -Name '{esc}' -ErrorAction SilentlyContinue; if(-not $s){{'NOT_FOUND'; exit}}; $a=Get-SmbShareAccess -Name '{esc}' -ErrorAction SilentlyContinue | Where-Object {{$_.AccountName -match 'Everyone|所有人|S-1-1-0'}}; $i=Get-Acl -LiteralPath $s.Path -ErrorAction SilentlyContinue; $e=$i.Access | Where-Object {{$_.IdentityReference -match 'Everyone|所有人|S-1-1-0' -and $_.FileSystemRights -match 'Modify|Write|Read'}}; [pscustomobject]@{{Name=$s.Name; Path=$s.Path; ShareAccess=($a.AccessRight -join ','); Ntfs=($e.FileSystemRights -join ','); FolderExists=(Test-Path -LiteralPath $s.Path)}} | ConvertTo-Json -Compress"
    );
    let out = ps(&script);
    if out.contains("NOT_FOUND") {
        format!("❌ 未找到共享「{name}」；请检查共享名，或重新执行“开始共享”。")
    } else if out.contains(&name) {
        format!("✅ 共享存在，回读信息：\n{out}")
    } else {
        format!("⚠ 未能确认共享「{name}」：{}", extract_err(&out))
    }
}

// ---------------- 设计软件断网（防火墙出站） ----------------

/// 扫描卸载注册表，按名称关键词识别已安装的设计类软件（只读，路径不存在则跳过）。
pub fn design_apps() -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    let keys = [
        (reg::Hive::Hklm, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall"),
        (reg::Hive::Hklm, r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall"),
        (reg::Hive::Hkcu, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall"),
    ];
    let kw = ["autocad", "autodesk", "photoshop", "illustrator", "premiere", "after effects",
        "tangent", "天正", "gstar", "浩辰", "corelcad", "solidworks", "rhino", "sketchup",
        "3ds max", "civil 3d", "navisworks", "revit", "blender", "lightroom", "indesign",
        "audition", "substance", "zbrush", "keyshot", "lumion"];
    for (hive, base) in keys {
        let Some(k) = reg::open_read(hive, base) else { continue };
        for sk in k.enum_keys().flatten() {
            let Ok(item) = k.open_subkey(&sk) else { continue };
            let name: String = item.get_value("DisplayName").unwrap_or_default();
            let loc: String = item.get_value("InstallLocation").unwrap_or_default();
            let icon: String = item.get_value("DisplayIcon").unwrap_or_default();
            let candidate = if !loc.is_empty() { loc.clone() } else { icon };
            if name.is_empty() || candidate.is_empty() { continue; }
            let lname = name.to_lowercase();
            if !kw.iter().any(|w| lname.contains(w)) { continue; }
            let p = Path::new(&candidate);
            if !p.exists() && std::fs::metadata(&candidate).is_err() { continue; }
            out.push((name, candidate));
        }
    }
    out
}

/// 把卸载条目里的候选位置（InstallLocation 目录 / DisplayIcon 图标路径）解析为 exe 完整路径。
fn resolve_design_exe(name: &str, candidate: &str) -> Option<String> {
    let raw = candidate.trim().trim_matches('"').to_string();
    // DisplayIcon 形如 `C:\app\app.exe,0`，去掉末尾图标序号
    let no_icon = match raw.rfind(',') {
        Some(idx) if raw[idx + 1..].trim().parse::<u32>().is_ok() => raw[..idx].to_string(),
        _ => raw,
    };
    let p = Path::new(&no_icon);
    let is_exe = |p: &Path| p.extension().and_then(|e| e.to_str()).map(|e| e.eq_ignore_ascii_case("exe")).unwrap_or(false);
    if p.is_file() && is_exe(p) {
        return Some(no_icon);
    }
    if p.is_dir() {
    let mut first: Option<String> = None;
        if let Ok(rd) = std::fs::read_dir(p) {
            let want = name.to_lowercase();
            let want_head: String = want.chars().take(4).collect();
            for e in rd.flatten() {
                let ep = e.path();
                if ep.is_file() && is_exe(&ep) {
                    let stem = ep.file_stem().map(|s| s.to_string_lossy().to_lowercase()).unwrap_or_default();
                    if first.is_none() { first = Some(ep.to_string_lossy().to_string()); }
                    if !want_head.is_empty() && stem.contains(&want_head) {
                        return Some(ep.to_string_lossy().to_string());
                    }
                }
            }
        }
        return first;
    }
    None
}

/// 本工具阻断规则名前缀（纯 ASCII，不含管符/中文）。
pub const FW_RULE_PREFIX: &str = "FastOpt-Design-";
pub const FW_APP_RULE_PREFIX: &str = "FastOpt-AppNet-";
pub const FW_PERM_RULE_PREFIX: &str = "FastOpt-PermanentNet-";

fn rule_name(exe: &str) -> String {
    let stem = Path::new(exe).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let slug: String = stem.chars().map(|c| if c.is_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect();
    format!("{FW_RULE_PREFIX}{slug}")
}

/// PowerShell 单引号字符串转义。
fn ps_quote(s: &str) -> String {
    s.replace('\'', "''")
}

/// 为指定程序添加出站阻断规则（防火墙）；按 exe 完整路径绑定，判重并回报成败。
pub fn firewall_block(name: &str, path: &str) -> String {
    let Some(exe) = resolve_design_exe(name, path) else {
        return format!("❌ 未找到 {} 的可执行文件，跳过阻断", name);
    };
    let rule = rule_name(&exe);
    let out = reg::run_cmd("netsh", &["advfirewall", "firewall", "add", "rule",
        &format!("name={rule}"), "dir=out", "action=block", "program", &format!("program={exe}")]);
    if out.is_empty() || out.contains("Ok") || out.contains("确定") {
        format!("✅ 已阻断联网：{}（规则 {}，{exe}）", name, rule)
    } else if out.contains("已存在") || out.contains("already exists") {
        format!("ℹ️ 规则已存在，保持阻断：{}（规则 {}）", name, rule)
    } else {
        format!("❌ 阻断失败：{}（{}）", name, out.lines().next().unwrap_or("未知错误").trim())
    }
}

/// 一次拉取本机所有出站阻断规则对应的程序路径（小写），供批量匹配，避免每个程序起一次 PowerShell。
pub fn blocked_programs() -> HashSet<String> {
    let raw = ps(
        "Get-NetFirewallRule -Direction Outbound -Action Block | ForEach-Object { $f = $_ | Get-NetFirewallApplicationFilter; if ($f) { $f.Program } }",
    );
    raw.lines()
        .map(|l| l.trim().to_lowercase())
        .filter(|s| !s.is_empty())
        .collect()
}

/// 一次读取全部启用的出站阻断规则，返回（小写程序路径，是否永久规则）。
pub fn firewall_rule_status_map() -> std::collections::HashMap<String, u8> {
    let raw = ps(
        "Get-NetFirewallRule -Direction Outbound -Action Block -Enabled True | ForEach-Object { $f=$_ | Get-NetFirewallApplicationFilter; if($f -and $f.Program){ [pscustomobject]@{Name=$_.DisplayName; Program=$f.Program} } } | ConvertTo-Json -Compress",
    );
    let v: serde_json::Value = serde_json::from_str(raw.trim()).unwrap_or(serde_json::Value::Null);
    let arr = v.as_array().cloned().unwrap_or_else(|| if v.is_null() { vec![] } else { vec![v] });
    let mut map: std::collections::HashMap<String, u8> = std::collections::HashMap::new();
    for item in arr {
        let program = item["Program"].as_str().unwrap_or_default().trim().to_lowercase();
        if program.is_empty() { continue; }
        let name = item["Name"].as_str().unwrap_or_default();
        let status: u8 = if name.starts_with(FW_PERM_RULE_PREFIX) { 2 } else { 1 };
        map.entry(program).and_modify(|old| *old = (*old).max(status)).or_insert(status);
    }
    map
}

/// 批量回读每个设计软件是否已被阻断：一次 PowerShell 拉集合后内存匹配。
pub fn firewall_blocked_batch(apps: &[(String, String)]) -> Vec<bool> {
    let blocked = blocked_programs();
    apps.iter()
        .map(|(n, p)| match resolve_design_exe(n, p) {
            Some(exe) => blocked.contains(&exe.to_lowercase()),
            None => false,
        })
        .collect()
}

/// 回读某 exe 当前是否存在本工具写入的出站阻断规则。
pub fn firewall_blocked(name: &str, path: &str) -> bool {
    let Some(exe) = resolve_design_exe(name, path) else { return false };
    let esc = ps_quote(&exe);
    let script = format!(
        "Get-NetFirewallRule -Direction Outbound -Action Block | ForEach-Object {{ $f = $_ | Get-NetFirewallApplicationFilter; if ($f -and $f.Program -ieq '{esc}') {{ 'BLOCKED' }} }}"
    );
    ps(&script).contains("BLOCKED")
}

/// 单条恢复联网：按 exe 完整路径精确删除本工具写入的阻断规则。
pub fn firewall_restore_one(name: &str, path: &str) -> String {
    let Some(exe) = resolve_design_exe(name, path) else {
        return format!("❌ 未找到 {} 的可执行文件，跳过恢复", name);
    };
    let esc = ps_quote(&exe);
    let script = format!(
        "$exe = '{esc}'; $r = Get-NetFirewallRule | Where-Object {{ $f = $_ | Get-NetFirewallApplicationFilter; $f -and $f.Program -ieq $exe }}; if ($r) {{ $r | Remove-NetFirewallRule; 'REMOVED' }} else {{ 'NONE' }}"
    );
    let out = ps(&script);
    if out.contains("REMOVED") {
        format!("✅ 已恢复联网：{}（{}）", name, exe)
    } else {
        format!("ℹ️ {} 当前未被阻断", name)
    }
}

/// 移除本工具添加的全部设计软件阻断规则。
pub fn firewall_restore() -> String {
    ps(&format!("Get-NetFirewallRule | Where-Object {{ $_.DisplayName -like '{FW_RULE_PREFIX}*' }} | Remove-NetFirewallRule"));
    "已移除本工具添加的防火墙出站阻断规则".into()
}

/// 为用户手动选择的 EXE 创建独立出站阻断规则。
pub fn firewall_block_exe(exe: &str, display: &str) -> String {
    let exe = exe.trim().trim_matches('"');
    if exe.is_empty() || !Path::new(exe).is_file() {
        return format!("❌ 请选择有效的 EXE 文件：{exe}");
    }
    let stem = Path::new(exe).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "app".into());
    let slug: String = stem.chars().map(|c| if c.is_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect();
    let rule = format!("{FW_APP_RULE_PREFIX}{slug}");
    let esc = ps_quote(exe);
    let script = format!(
        "$exe='{esc}'; $name='{rule}'; $old=Get-NetFirewallRule -DisplayName $name -ErrorAction SilentlyContinue; if($old){{$old|Remove-NetFirewallRule}}; New-NetFirewallRule -DisplayName $name -Direction Outbound -Action Block -Program $exe -Profile Any -ErrorAction Stop | Out-Null; 'OK'"
    );
    let out = ps(&script);
    if out.contains("OK") {
        format!("✅ 已阻断「{display}」联网：{exe}")
    } else {
        format!("❌ 阻断失败：{}", extract_err(&out))
    }
}

/// 为指定程序创建永久出站阻断规则。
///
/// 这里的“永久禁用”指规则会一直保留在 Windows 防火墙中，重启后仍然生效；
/// 与临时阻断的区别仅在规则名和日志标识，实际都是按 EXE 路径阻止出站连接。
pub fn firewall_permanent_block_exe(exe: &str, display: &str) -> String {
    let exe = exe.trim().trim_matches('"');
    if exe.is_empty() || !Path::new(exe).is_file() {
        return format!("❌ 请选择有效的 EXE 文件：{exe}");
    }
    let stem = Path::new(exe).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "app".into());
    let slug: String = stem.chars().map(|c| if c.is_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect();
    let rule = format!("{FW_PERM_RULE_PREFIX}{slug}");
    let esc = ps_quote(exe);
    let script = format!(
        "$exe='{esc}'; $name='{rule}'; $old=Get-NetFirewallRule -DisplayName $name -ErrorAction SilentlyContinue; if($old){{$old|Remove-NetFirewallRule}}; New-NetFirewallRule -DisplayName $name -Direction Outbound -Action Block -Program $exe -Profile Any -ErrorAction Stop | Out-Null; 'OK'"
    );
    let out = ps(&script);
    if out.contains("OK") {
        format!("✅ 已永久禁用「{display}」联网，重启后仍生效：{exe}")
    } else {
        format!("❌ 永久禁用失败：{}", extract_err(&out))
    }
}

/// 删除手动 EXE 的全部阻断规则（临时阻断和永久禁用都会清除）。
pub fn firewall_restore_exe(exe: &str) -> String {
    let exe = exe.trim().trim_matches('"');
    let esc = ps_quote(exe);
    let script = format!(
        "$exe='{esc}'; $r=Get-NetFirewallRule -Direction Outbound -Action Block -ErrorAction SilentlyContinue | Where-Object {{ $f=$_ | Get-NetFirewallApplicationFilter; $f -and $f.Program -ieq $exe }}; if($r){{$r|Remove-NetFirewallRule; 'REMOVED'}} else {{'NONE'}}"
    );
    let out = ps(&script);
    if out.contains("REMOVED") { format!("✅ 已恢复联网：{exe}") } else { format!("ℹ️ 未找到该程序的阻断规则：{exe}") }
}

/// 列出当前网络连接和进程信息，供网络连接管理窗口使用。
#[derive(Clone, Debug)]
pub struct NetConnection {
    pub pid: u32,
    pub process: String,
    pub path: String,
    pub local: String,
    pub remote: String,
    pub state: String,
    pub protocol: String,
}

pub fn net_connections() -> Vec<NetConnection> {
    let script = r#"
$procs=@{}
Get-CimInstance Win32_Process | ForEach-Object { if($_.ProcessId -gt 0){ $procs[$_.ProcessId]=$_.ExecutablePath } }
$rows = @()
Get-NetTCPConnection -ErrorAction SilentlyContinue | ForEach-Object {
  $p=$procs[$_.OwningProcess]
  if(-not $p){$p=''}
  $rn = if($_.RemoteAddress){$_.RemoteAddress+':'+$_.RemotePort}else{''}
  $pn = (Get-Process -Id $_.OwningProcess -ErrorAction SilentlyContinue).ProcessName
  $rows += [pscustomobject]@{Pid=$_.OwningProcess; Process=$pn; Path=$p; Local=$_.LocalAddress+':'+$_.LocalPort; Remote=$rn; State=$_.State; Protocol='TCP'}
}
Get-NetUDPEndpoint -ErrorAction SilentlyContinue | ForEach-Object {
  $p=$procs[$_.OwningProcess]
  if(-not $p){$p=''}
  $pn = (Get-Process -Id $_.OwningProcess -ErrorAction SilentlyContinue).ProcessName
  $rows += [pscustomobject]@{Pid=$_.OwningProcess; Process=$pn; Path=$p; Local=$_.LocalAddress+':'+$_.LocalPort; Remote=''; State='UDP'; Protocol='UDP'}
}
$rows | ConvertTo-Json -Depth 3 -Compress"#;
    let raw = ps(script);
    let v: serde_json::Value = serde_json::from_str(raw.trim()).unwrap_or(serde_json::Value::Null);
    let arr = v.as_array().cloned().unwrap_or_else(|| if v.is_null() { vec![] } else { vec![v] });
    let mut out = Vec::new();
    for e in arr {
        let s = |k: &str| e[k].as_str().unwrap_or_default().to_string();
        let pid = e["Pid"].as_u64().unwrap_or(0) as u32;
        if pid == 0 { continue; }
        out.push(NetConnection {
            pid,
            process: s("Process"),
            path: s("Path"),
            local: s("Local"),
            remote: s("Remote"),
            state: s("State"),
            protocol: s("Protocol"),
        });
    }
    out.sort_by(|a,b| a.process.cmp(&b.process).then(a.remote.cmp(&b.remote)));
    out.truncate(500);
    out
}

// ---------------- CAD 字体 / 天正检测（只读） ----------------

/// 列出常见 CAD 字体目录及现有字体数量。
pub fn cad_fonts() -> Vec<String> {
    let local = dirs::data_local_dir().unwrap_or_default();
    let roaming = dirs::config_dir().unwrap_or_default();
    let mut roots: Vec<PathBuf> = Vec::new();
    for (_name, loc) in design_apps() {
        let p = Path::new(&loc);
        if p.exists() { roots.push(p.join("Fonts")); }
    }
    roots.push(local.join("Autodesk\\Fonts"));
    roots.push(roaming.join("Tangent\\Fonts"));

    let mut out: Vec<String> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for root in roots {
        let key = root.to_string_lossy().to_string();
        if !seen.insert(key) || !root.exists() { continue; }
        let n = std::fs::read_dir(&root)
            .map(|rd| rd.filter_map(|e| e.ok()).count())
            .unwrap_or(0);
        out.push(format!("{}：{} 个字体文件", root.to_string_lossy(), n));
    }
    if out.is_empty() { out.push("未检测到已安装的 CAD 字体目录；离线环境无法自动补齐缺失字体。".into()); }
    out
}

/// 检测本机设计软件安装路径，供接入指引参考。
pub fn cad_detect() -> Vec<String> {
    let apps = design_apps();
    let mut out: Vec<String> = apps.iter().map(|(n, p)| format!("检测到 {n}：{p}")).collect();
    if out.is_empty() {
        out.push("未检测到 AutoCAD / 天正 / 浩辰等设计软件；燕秀工具箱需在对应 CAD 会话内 VLX/.NET 加载项接入。".into());
    }
    out
}

/// 生成 CAD 自动字体替换 LISP 插件。
/// 打开图纸时扫描缺失字体，并把缺失字体映射到宋体；不修改用户 DWG 原图。
pub fn cad_font_fix_install(cad_dir: &str, replacement: &str) -> String {
    let cad_dir = cad_dir.trim();
    if cad_dir.is_empty() {
        return "❌ 请选择 CAD 安装目录或支持目录".into();
    }
    let dir = Path::new(cad_dir);
    if !dir.exists() {
        return format!("❌ 目录不存在：{cad_dir}");
    }
    let font = if replacement.trim().is_empty() { "simsun.ttf" } else { replacement.trim() };
    let lsp = format!(r#"; 极速优化大师 CAD 缺字体自动替换
(vl-load-com)
(defun fastopt:replace-missing-fonts (/ doc db fonts i fname target)
  (setq target "{font}")
  (vl-catch-all-apply
   '(lambda ()
      (setq doc (vla-get-ActiveDocument (vlax-get-acad-object)))
      (setq db (vla-get-TextStyles doc))
      (vlax-for ts db
        (setq fname (vla-get-fontfile ts))
        (if (and fname (/= fname "") (not (findfile fname)))
          (vl-catch-all-apply 'vla-put-fontfile (list ts target))))
      (setq fonts (vla-get-TextStyles doc))
      (vlax-for ts fonts
        (if (= (strcase (vla-get-fontfile ts)) "")
          (vl-catch-all-apply 'vla-put-fontfile (list ts target))))
      (princ "\n[极速优化大师] 已在后台检查并替换缺失字体。")))
  (princ))
(if (not (member "fastopt-font-fix.lsp" (atoms-family 1)))
  (vlr-docmanager-reactor "fastopt-font-fix" '((:vlr-documentCreated . fastopt:replace-missing-fonts) (:vlr-documentActivated . fastopt:replace-missing-fonts))))
(princ "\n[极速优化大师] CAD 字体自动修复已加载。")
(princ)
"#);
    let target = dir.join("fastopt-font-fix.lsp");
    if let Err(e) = std::fs::write(&target, lsp) {
        return format!("❌ 写入插件失败：{e}");
    }
    let loader = dir.join("acaddoc.lsp");
    let mut old = std::fs::read_to_string(&loader).unwrap_or_default();
    if !old.contains("fastopt-font-fix.lsp") {
        let line = r#"(vl-catch-all-apply 'load (list "fastopt-font-fix.lsp"))"#;
        if !old.is_empty() && !old.ends_with('\n') { old.push('\n'); }
        old.push_str(line);
        old.push('\n');
        if std::fs::write(&loader, old).is_err() {
            return format!("⚠️ 插件已写入 {}，但自动加载配置失败，请手动在 CAD 启动组加载。", target.display());
        }
    }
    format!("✅ 已安装 CAD 字体修复插件：{}\n打开 CAD 或图纸时会在后台替换缺失字体为 {font}。", target.display())
}

/// 卸载 CAD 字体自动修复插件。
pub fn cad_font_fix_uninstall(cad_dir: &str) -> String {
    let dir = Path::new(cad_dir.trim());
    let lsp = dir.join("fastopt-font-fix.lsp");
    let loader = dir.join("acaddoc.lsp");
    let mut removed: Vec<String> = Vec::new();
    if lsp.exists() && std::fs::remove_file(&lsp).is_ok() { removed.push(lsp.to_string_lossy().into()); }
    if loader.exists() {
        if let Ok(txt) = std::fs::read_to_string(&loader) {
            let kept: Vec<&str> = txt.lines().filter(|l| !l.contains("fastopt-font-fix.lsp")).collect();
            let new = kept.join("\n");
            if std::fs::write(&loader, new).is_ok() { removed.push(loader.to_string_lossy().into()); }
        }
    }
    if removed.is_empty() { "ℹ️ 未发现本工具安装的 CAD 字体插件".into() } else { format!("✅ 已移除：{}", removed.join("；")) }
}

// ---------------- 已装软件 / 卸载残留 / AppData 残留（对齐 V4 UninstallManager / AppLeftovers） ----------------

#[derive(Clone, Debug)]
pub struct InstalledApp {
    pub name: String,
    pub version: String,
    pub publisher: String,
    pub install_location: String,
    pub uninstall_string: String,
    pub quiet_uninstall: String,
    pub size_text: String,
    pub reg_path: String,
    pub hive: reg::Hive,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Residual {
    pub kind: String,
    pub path: String,
    pub note: String,
    pub hive: Option<reg::Hive>,
}

const UNINSTALL_ROOTS: [(reg::Hive, &str); 3] = [
    (reg::Hive::Hklm, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall"),
    (reg::Hive::Hklm, r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall"),
    (reg::Hive::Hkcu, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall"),
];

fn backup_dir() -> String {
    let doc = dirs::document_dir().unwrap_or_else(|| PathBuf::from("."));
    let dir = doc.join("极速优化大师备份").join("注册表");
    let _ = std::fs::create_dir_all(&dir);
    dir.to_string_lossy().into_owned()
}

/// 导出注册表项备份到文档备份目录，返回备份文件路径（失败返回空串）。
pub fn backup_reg(hive: reg::Hive, subkey: &str) -> String {
    let safe = subkey.replace('\\', "_").replace(':', "");
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| format!("{}", d.as_secs()))
        .unwrap_or_default();
    let file = Path::new(&backup_dir()).join(format!("{safe}_{ts}.reg"));
    let root = match hive {
        reg::Hive::Hkcu => "HKCU",
        reg::Hive::Hklm => "HKLM",
    };
    let full = format!(r"{}\{}", root, subkey);
    reg::run_cmd("reg", &["export", &full, &file.to_string_lossy(), "/y"]);
    if file.exists() { file.to_string_lossy().into_owned() } else { String::new() }
}

/// 枚举三根卸载注册表，跳过系统组件/补丁/父键，返回已装软件（按名称排序，最多 500）。
pub fn installed_list(filter: &str) -> Vec<InstalledApp> {
    let mut out: Vec<InstalledApp> = Vec::new();
    let filter = filter.trim().to_lowercase();
    for (hive, base) in UNINSTALL_ROOTS {
        let Some(k) = reg::open_read(hive, base) else { continue };
        for sk in k.enum_keys().flatten() {
            let Ok(item) = k.open_subkey(&sk) else { continue };
            let name: String = item.get_value("DisplayName").unwrap_or_default();
            if name.trim().is_empty() { continue; }
            let sc: u32 = item.get_value("SystemComponent").unwrap_or(0);
            if sc == 1 { continue; }
            let parent: String = item.get_value("ParentKeyName").unwrap_or_default();
            if !parent.is_empty() { continue; }
            if name.starts_with("KB") && name.len() > 2 && name.chars().nth(2).map(|c| c.is_ascii_digit()).unwrap_or(false) { continue; }
            let size_kb: u32 = item.get_value("EstimatedSize").unwrap_or(0);
            let loc: String = item.get_value("InstallLocation").unwrap_or_default();
            let size = (size_kb as u64) * 1024;
            let app = InstalledApp {
                version: item.get_value("DisplayVersion").unwrap_or_default(),
                publisher: item.get_value("Publisher").unwrap_or_default(),
                install_location: loc.trim().trim_matches('"').to_string(),
                uninstall_string: item.get_value("UninstallString").unwrap_or_default(),
                quiet_uninstall: item.get_value("QuietUninstallString").unwrap_or_default(),
                size_text: if size > 0 { crate::cleaner::fmt(size) } else { String::new() },
                reg_path: format!(r"{}\{}", base, sk),
                hive,
                name,
            };
            if !filter.is_empty() && !app.name.to_lowercase().contains(&filter) { continue; }
            out.push(app);
        }
    }
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    out.truncate(500);
    out
}

/// 调用软件自带卸载程序，静默等待退出；返回 (是否已拉起, 说明)。
pub fn run_uninstaller(app: &InstalledApp) -> (bool, String) {
    let mut cmd = if !app.quiet_uninstall.trim().is_empty() {
        app.quiet_uninstall.trim().to_string()
    } else {
        app.uninstall_string.trim().to_string()
    };
    if cmd.is_empty() {
        return (false, "该程序没有登记卸载命令，可直接用「强制删除目录」。".to_string());
    }
    // MSI 安装：把 /I 改成 /X 才走卸载
    if cmd.to_lowercase().contains("msiexec") {
        let mut out = String::new();
        let mut chars = cmd.chars().peekable();
        while let Some(c) = chars.next() {
            if c == '/' && chars.peek() == Some(&'I') || chars.peek() == Some(&'i') {
                out.push_str("/X");
                chars.next();
            } else {
                out.push(c);
            }
        }
        cmd = out;
    }
    let status = std::process::Command::new("cmd")
        .args(["/c", &cmd])
        .creation_flags(0x0800_0000)
        .status();
    match status {
        Ok(s) => (true, format!("卸载程序已退出（ExitCode={}）", s.code().map(|c| c.to_string()).unwrap_or_default())),
        Err(e) => (false, format!("卸载失败：{e}")),
    }
}

/// 扫描单个软件的卸载残留：安装目录、注册表同名项、开始菜单/桌面快捷方式。
pub fn scan_residuals(app: &InstalledApp) -> Vec<Residual> {
    let mut list: Vec<Residual> = Vec::new();
    let mut seen = std::collections::HashSet::new();

    if !app.install_location.is_empty() && Path::new(&app.install_location).exists() {
        list.push(Residual { kind: "目录".into(), path: app.install_location.clone(), note: "安装目录仍然存在".into(), hive: None });
        seen.insert(app.install_location.clone());
    }

    if reg::key_exists(app.hive, &app.reg_path) {
        let r = Residual { kind: "注册表".into(), path: app.reg_path.clone(), note: "卸载信息未清理".into(), hive: Some(app.hive) };
        seen.insert(r.path.clone());
        list.push(r);
    }

    for hive in [reg::Hive::Hkcu, reg::Hive::Hklm] {
        let p1 = format!(r"SOFTWARE\{}\{}", app.publisher, app.name);
        if !app.publisher.is_empty() && reg::key_exists(hive, &p1) {
            let r = Residual { kind: "注册表".into(), path: p1.clone(), note: "厂商目录下的同名项".into(), hive: Some(hive) };
            if seen.insert(r.path.clone()) { list.push(r); }
        }
        let p2 = format!(r"SOFTWARE\{}", app.name);
        if reg::key_exists(hive, &p2) {
            let r = Residual { kind: "注册表".into(), path: p2.clone(), note: "软件同名注册表项".into(), hive: Some(hive) };
            if seen.insert(r.path.clone()) { list.push(r); }
        }
    }

    let shortcuts = shortcut_dirs();
    for dir in shortcuts {
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        for f in rd.flatten() {
            if !f.path().is_file() { continue; }
            let Some(n) = f.path().file_stem().map(|s| s.to_string_lossy().into_owned()) else { continue };
            if !n.to_lowercase().contains(&app.name.to_lowercase()) { continue; }
            let p = f.path().to_string_lossy().into_owned();
            let r = Residual { kind: "快捷方式".into(), path: p.clone(), note: "开始菜单/桌面快捷方式".into(), hive: None };
            if seen.insert(p) { list.push(r); }
        }
    }
    list
}

fn shortcut_dirs() -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Some(roaming) = dirs::config_dir() {
        out.push(roaming.join(r"Microsoft\Windows\Start Menu\Programs"));
    }
    if let Some(pd) = std::env::var_os("ProgramData") {
        out.push(PathBuf::from(pd).join(r"Microsoft\Windows\Start Menu\Programs"));
    }
    if let Some(desktop) = dirs::desktop_dir() {
        out.push(desktop);
    }
    out
}

/// 强删目录：能删就删，占用文件/目录登记重启后删除。返回 (成功删除, 登记重启)。
pub fn force_delete_dir(path: &str) -> (usize, usize) {
    let mut ok = 0usize;
    let mut scheduled = 0usize;
    let root = Path::new(path);
    let files: Vec<PathBuf> = walk_files(root);
    for f in &files {
        if std::fs::remove_file(f).is_err() {
            if reg::move_file_reboot(&f.to_string_lossy()) { scheduled += 1; }
        }
    }
    let mut dirs: Vec<PathBuf> = walk_dirs(root);
    dirs.sort_by(|a, b| b.as_os_str().len().cmp(&a.as_os_str().len()));
    for d in dirs {
        let _ = std::fs::remove_dir(&d);
    }
    if std::fs::remove_dir(root).is_ok() { ok += 1; }
    else if reg::move_file_reboot(path) { scheduled += 1; }
    (ok, scheduled)
}

fn walk_files(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let Ok(rd) = std::fs::read_dir(dir) else { return out };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() { out.extend(walk_files(&p)); } else { out.push(p); }
    }
    out
}

fn walk_dirs(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let Ok(rd) = std::fs::read_dir(dir) else { return out };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() { out.push(p.clone()); out.extend(walk_dirs(&p)); }
    }
    out
}

/// 删除一组残留：注册表先备份再删树；目录/文件强删，占用登记重启。返回 (删除, 重启删除, 错误)。
pub fn delete_residuals(items: &[Residual]) -> (usize, usize, Vec<String>) {
    let mut deleted = 0usize;
    let mut scheduled = 0usize;
    let mut errors: Vec<String> = Vec::new();
    for it in items {
        if it.kind == "注册表" {
            if let Some(hive) = it.hive {
                let _ = backup_reg(hive, &it.path);
                if reg::delete_key_tree(hive, &it.path) { deleted += 1; }
                else { errors.push(format!("注册表删除失败：{}", it.path)); }
            }
            continue;
        }
        match std::fs::metadata(&it.path) {
            Ok(m) if m.is_dir() => {
                let (ok, sch) = force_delete_dir(&it.path);
                deleted += ok; scheduled += sch;
            }
            Ok(_) => {
                if std::fs::remove_file(&it.path).is_ok() { deleted += 1; }
                else if reg::move_file_reboot(&it.path) { scheduled += 1; }
                else { errors.push(format!("删除失败：{}", it.path)); }
            }
            Err(_) => errors.push(format!("路径不存在：{}", it.path)),
        }
    }
    (deleted, scheduled, errors)
}

/// 强制删除单个目录或文件，返回 (成功, 重启删除)。
pub fn force_delete(path: &str) -> (usize, usize) {
    match std::fs::metadata(path) {
        Ok(m) if m.is_dir() => force_delete_dir(path),
        Ok(_) => {
            if std::fs::remove_file(path).is_ok() { (1, 0) }
            else if reg::move_file_reboot(path) { (0, 1) }
            else { (0, 0) }
        }
        Err(_) => (0, 0),
    }
}

// ---------------- AppData 残留目录（移植 krezio/roomy，MIT） ----------------

#[derive(Clone, Debug)]
pub struct Leftover {
    pub path: String,
    pub size: u64,
    pub last_change: String,
}

const APPDATA_NEVER: &[&str] = &[
    "Microsoft", "Windows", "Packages", "Temp", "Programs", "Publishers", "Comms", "ConnectedDevicesPlatform",
    "D3DSCache", "CrashDumps", "IsolatedStorage", "VirtualStore", "PlaceholderTileLogoFolder", "Package Cache",
    "Microsoft Help", "Microsoft_Corporation", "MicrosoftEdge", "History", "Application Data",
    "NVIDIA", "NVIDIA Corporation", "AMD", "ATI", "Intel", "Realtek",
    "npm", "npm-cache", "pip", "Yarn", "NuGet", "pnpm", "pnpm-cache", "node-gyp", "Python", "Java", "Sun", "Oracle",
    "Adobe", "Google", "Mozilla", "BraveSoftware", "Opera Software", "Vivaldi", "Chromium",
    "Steam", "Discord", "Spotify", "Slack", "Code", "Battle.net", "EpicGamesLauncher", "Electronic Arts", "Ubisoft Game Launcher",
    "Riot Games", "GOG.com", "Roomy", "SquirrelTemp", "Downloaded Installations", "ElevatedDiagnostics",
    "FastOptimizerV2", "FastOptimizer", "Kingsoft", "Tencent", "WeChat Files", "xwechat_files",
];

fn norm_name(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase()
}

fn installed_names() -> std::collections::HashSet<String> {
    let mut names = std::collections::HashSet::new();
    let mut add = |s: &str| {
        if s.trim().is_empty() { return; }
        let n = norm_name(s);
        if n.len() >= 3 { names.insert(n.clone()); }
        for w in s.split(|c: char| c == ' ' || c == '.' || c == '_' || c == '-' || c == '(' || c == ')' || c == ',') {
            let wn = norm_name(w);
            if wn.len() >= 4 { names.insert(wn); }
        }
    };
    for (hive, base) in UNINSTALL_ROOTS {
        let Some(k) = reg::open_read(hive, base) else { continue };
        for sk in k.enum_keys().flatten() {
            add(&sk);
            let Ok(item) = k.open_subkey(&sk) else { continue };
            let loc: String = item.get_value("InstallLocation").unwrap_or_default();
            if loc.len() > 3 { add(Path::new(loc.trim_end_matches('\\')).file_name().map(|n| n.to_string_lossy()).unwrap_or_default().as_ref()); }
            add(&item.get_value::<String, _>("DisplayName").unwrap_or_default());
            add(&item.get_value::<String, _>("Publisher").unwrap_or_default());
        }
    }
    if let Some(local) = dirs::data_local_dir() {
        let pk = local.join("Packages");
        if let Ok(rd) = std::fs::read_dir(pk) {
            for d in rd.flatten() {
                let n = d.file_name().to_string_lossy().split('_').next().unwrap_or_default().to_string();
                add(&n);
            }
        }
        for pf in [local.join("Programs")] {
            if let Ok(rd) = std::fs::read_dir(pf) {
                for d in rd.flatten() { add(&d.file_name().to_string_lossy()); }
            }
        }
    }
    for pf in [std::env::var("ProgramFiles").ok(), std::env::var("ProgramFiles(x86)").ok()] {
        if let Some(p) = pf {
            if let Ok(rd) = std::fs::read_dir(&p) {
                for d in rd.flatten() { add(&d.file_name().to_string_lossy()); }
            }
        }
    }
    names
}

fn belongs_to_installed(folder: &str, installed: &std::collections::HashSet<String>) -> bool {
    let n = norm_name(folder);
    if n.len() < 4 { return true; }
    for name in installed {
        if name.len() >= 4 && (n.contains(name.as_str()) || name.contains(n.as_str())) { return true; }
    }
    false
}

/// 扫描 AppData（Local/Roaming/LocalLow）疑似已卸载软件残留目录：>50MB、90 天未改动。
pub fn appdata_leftovers() -> Vec<Leftover> {
    let installed = installed_names();
    let mut found: Vec<Leftover> = Vec::new();
    let min_size = 50u64 * 1024 * 1024;
    let min_idle = std::time::Duration::from_secs(90 * 24 * 3600);
    let now = std::time::SystemTime::now();

    let mut roots: Vec<PathBuf> = Vec::new();
    if let Some(local) = dirs::data_local_dir() {
        roots.push(local.clone());
        roots.push(dirs::config_dir().unwrap_or_default());
        if let Some(parent) = local.parent() { roots.push(parent.join("LocalLow")); }
    }
    for root in roots {
        let Ok(rd) = std::fs::read_dir(&root) else { continue };
        for d in rd.flatten() {
            let p = d.path();
            let Some(name) = p.file_name().map(|n| n.to_string_lossy().into_owned()) else { continue };
            if name.starts_with('.') || name.starts_with('{') || APPDATA_NEVER.iter().any(|x| x.eq_ignore_ascii_case(&name)) { continue; }
            let Ok(attr) = std::fs::symlink_metadata(&p) else { continue };
            if attr.file_type().is_symlink() { continue; }
            if belongs_to_installed(&name, &installed) { continue; }
            let (size, newest) = measure_dir(&p);
            let idle = now.duration_since(newest).unwrap_or_default();
            if size < min_size || idle < min_idle { continue; }
            let last = newest.duration_since(std::time::UNIX_EPOCH)
                .map(|d| {
                    let sec = d.as_secs();
                    let y = 1970 + (sec / 31556952);
                    let m = ((sec % 31556952) / 2629800) + 1;
                    let day = ((sec % 2629800) / 86400) + 1;
                    format!("{y:04}-{m:02}-{day:02}")
                }).unwrap_or_default();
            found.push(Leftover { path: p.to_string_lossy().into_owned(), size, last_change: last });
        }
    }
    found.sort_by(|a, b| b.size.cmp(&a.size));
    found.truncate(30);
    found
}

fn measure_dir(dir: &Path) -> (u64, std::time::SystemTime) {
    let mut size = 0u64;
    let mut newest = std::time::SystemTime::UNIX_EPOCH;
    let Ok(rd) = std::fs::read_dir(dir) else { return (0, newest) };
    for e in rd.flatten() {
        let Ok(m) = e.metadata() else { continue };
        if m.is_dir() {
            let (s, t) = measure_dir(&e.path());
            size += s;
            if t > newest { newest = t; }
        } else {
            size += m.len();
            if let Ok(t) = m.modified() { if t > newest { newest = t; } }
        }
    }
    (size, newest)
}
