//! 系统维护 / 软件优化 / 系统修复里可直接在本机落地的命令与注册表动作。
//! 需要管理员的动作（服务、HKLM 策略、重置网络）在普通身份下会被静默跳过，日志中给出提示。

use std::path::{Path, PathBuf};

use crate::memory;
use crate::reg::{self, Hive};

const EDGE_HKLM: &str = r"SOFTWARE\Policies\Microsoft\Edge";
const EDGE_HKCU: &str = r"SOFTWARE\Policies\Microsoft\Edge";
const ADV: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced";

// ---------------- Edge 优化 ----------------

pub fn edge_optimize() -> Vec<String> {
    let mut log = Vec::new();
    // 按本机物理内存档位设定空闲标签休眠时长：内存越小越快休眠，压后台占用
    let total_mb = memory::snapshot().total_mb;
    let timeout: u32 = if total_mb < 12288.0 { 120 } else if total_mb < 24576.0 { 180 } else if total_mb < 49152.0 { 300 } else { 600 };
    let hklm: &[(&str, u32)] = &[
        ("PersonalizationReportingEnabled", 0),
        ("EdgeShoppingAssistantEnabled", 0),
        ("ShowRecommendationsEnabled", 0),
        ("WebWidgetAllowed", 0),
        ("HubsSidebarEnabled", 0),
        ("EdgeCollectionsEnabled", 0),
        ("UserFeedbackAllowed", 0),
        ("PaymentMethodQueryEnabled", 0),
        ("StartupBoostEnabled", 0),
        ("BackgroundModeEnabled", 0),
        ("SleepingTabsEnabled", 1),
        ("SleepingTabsTimeout", timeout),
        ("PromotionalTabsEnabled", 0),
        ("HardwareAccelerationModeEnabled", 1),
    ];
    for (name, val) in hklm {
        reg::set_dword(Hive::Hklm, EDGE_HKLM, name, *val);
    }
    reg::set_dword(Hive::Hkcu, EDGE_HKCU, "EdgeShoppingAssistantEnabled", 0);
    reg::set_dword(Hive::Hkcu, EDGE_HKCU, "ShowRecommendationsEnabled", 0);
    // 性能检测器（部分版本读 HKCU）：关闭，减少后台探针
    reg::set_dword(Hive::Hkcu, EDGE_HKCU, "PerformanceDetectorEnabled", 0);
    log.push("已关闭启动增强 / 后台常驻 / 性能检测器".to_string());
    log.push(format!("内存节省：空闲标签 {timeout} 秒后自动休眠（按本机内存档位）"));
    log.push("已写入 Edge 广告/推荐/侧边栏策略（下次启动 Edge 生效）".to_string());
    log
}

/// 停用 / 恢复 Edge 后台更新与提权服务，减少常驻内存。
pub fn edge_services(disable: bool) -> Vec<String> {
    let mut log = Vec::new();
    let svcs = ["edgeupdate", "edgeupdatem", "MicrosoftEdgeElevationService"];
    for s in svcs {
        let mode = if disable { "disabled" } else { "demand" };
        reg::run_cmd("sc", &["config", s, "start=", mode]);
        if disable {
            reg::run_cmd("sc", &["stop", s]);
        }
        log.push(format!("{s} → {}", if disable { "禁用" } else { "手动" }));
    }
    log
}

pub fn edge_revert() -> Vec<String> {
    let names = [
        "PersonalizationReportingEnabled",
        "EdgeShoppingAssistantEnabled",
        "ShowRecommendationsEnabled",
        "WebWidgetAllowed",
        "HubsSidebarEnabled",
        "EdgeCollectionsEnabled",
        "UserFeedbackAllowed",
        "PaymentMethodQueryEnabled",
        "StartupBoostEnabled",
        "BackgroundModeEnabled",
        "SleepingTabsEnabled",
        "SleepingTabsTimeout",
        "PromotionalTabsEnabled",
        "HardwareAccelerationModeEnabled",
        "PerformanceDetectorEnabled",
    ];
    for name in names {
        reg::delete_value(Hive::Hklm, EDGE_HKLM, name);
        reg::delete_value(Hive::Hkcu, EDGE_HKCU, name);
    }
    vec!["已删除 Edge 自定义策略，Edge 恢复系统默认（重启 Edge 生效）".to_string()]
}

// ---------------- 缩略图修复 ----------------

pub fn fix_thumbnails() -> Vec<String> {
    let mut log = Vec::new();
    // Advanced 与 Policies 两处的缩略图开关全部打开
    for (hive, path) in [
        (Hive::Hkcu, ADV),
        (Hive::Hklm, ADV),
        (Hive::Hkcu, r"Software\Microsoft\Windows\CurrentVersion\Policies\Explorer"),
        (Hive::Hklm, r"SOFTWARE\Policies\Microsoft\Windows\Explorer"),
    ] {
        reg::set_dword(hive, path, "IconsOnly", 0);
        reg::set_dword(hive, path, "DisableThumbnailCache", 0);
        reg::set_dword(hive, path, "DisableThumbnails", 0);
    }
    reg::set_dword(Hive::Hkcu, r"Software\Microsoft\Windows\CurrentVersion\Explorer\VisualEffects", "VisualFXSetting", 3);
    log.push("已恢复缩略图显示相关注册表".to_string());

    // 重置图片文件关联：被错误关联/被推荐应用覆盖后，资源管理器只显格式图标、不出缩略图
    for ext in [".jpg", ".jpeg", ".png", ".gif", ".bmp", ".webp", ".tif", ".tiff", ".ico"] {
        reg::delete_key_tree(
            Hive::Hkcu,
            &format!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\FileExts\{ext}\UserChoice"),
        );
    }
    log.push("已重置图片文件关联（UserChoice）".to_string());

    // 清理缩略图 / 图标缓存（被占用的重启后自动重建）
    let cache = dirs::data_local_dir()
        .map(|p| p.join("Microsoft").join("Windows").join("Explorer"))
        .unwrap_or_else(|| Path::new(".").to_path_buf());
    let mut deleted = 0usize;
    if let Ok(entries) = std::fs::read_dir(&cache) {
        for ent in entries.flatten() {
            let name = ent.file_name().to_string_lossy().into_owned();
            if name.starts_with("thumbcache_") || name.starts_with("iconcache_") {
                if std::fs::remove_file(ent.path()).is_ok() {
                    deleted += 1;
                }
            }
        }
    }
    // 旧版独立图标缓存文件（Win11 多已并入 Explorer 目录）
    if let Some(icon_db) = dirs::data_local_dir().map(|p| p.join("IconCache.db")) {
        if std::fs::remove_file(&icon_db).is_ok() {
            deleted += 1;
        }
    }
    log.push(format!("已清理缓存文件 {deleted} 个（被占用的重启后自动重建）"));

    // 重启资源管理器让缓存与关联生效
    reg::run_cmd("taskkill", &["/f", "/im", "explorer.exe"]);
    std::thread::sleep(std::time::Duration::from_millis(1500));
    reg::spawn("explorer.exe", &[]);
    log.push("资源管理器已重启，缩略图将自动重建".to_string());

    log
}

// ---------------- 搜索索引 ----------------

pub fn search_index(action: &str) -> String {
    match action {
        "status" => reg::run_cmd("sc", &["query", "WSearch"]),
        "enable" => {
            reg::run_cmd("sc", &["config", "WSearch", "start=", "auto"]);
            reg::run_cmd("net", &["start", "WSearch"]);
            "已启用 Windows 搜索索引（需管理员）".to_string()
        }
        "disable" => {
            reg::run_cmd("net", &["stop", "WSearch"]);
            reg::run_cmd("sc", &["config", "WSearch", "start=", "disabled"]);
            "已停用 Windows 搜索索引（需管理员）".to_string()
        }
        "rebuild" => {
            reg::run_cmd("net", &["stop", "WSearch"]);
            reg::delete_key_tree(Hive::Hkcu, r"Software\Microsoft\Windows\Search\SearchManager\Settings");
            reg::run_cmd("net", &["start", "WSearch"]);
            "已触发索引重建，可能需要几分钟".to_string()
        }
        _ => "未知操作".to_string(),
    }
}

// ---------------- 网络修复 ----------------

pub fn net_fix() -> Vec<String> {
    let mut log = Vec::new();
    log.push(reg::run_cmd("ipconfig", &["/flushdns"]));
    log.push(reg::run_cmd("netsh", &["winsock", "reset"]));
    log.push(reg::run_cmd("netsh", &["int", "ip", "reset"]));
    log.push("网络栈已重置，请重启电脑后生效（需管理员）".to_string());
    log
}

pub fn dns_fix(primary: &str, secondary: &str) -> Vec<String> {
    let mut log = Vec::new();
    log.push(reg::run_cmd("ipconfig", &["/flushdns"]));
    let p = if primary.trim().is_empty() { "223.5.5.5" } else { primary.trim() };
    let s = if secondary.trim().is_empty() { "223.6.6.6" } else { secondary.trim() };
    let ps = format!(
        "Get-NetAdapter -Physical | Where-Object {{$_.Status -eq 'Up'}} | ForEach-Object {{ Set-DnsClientServerAddress -InterfaceIndex $_.ifIndex -ServerAddresses ('{p}','{s}') }}; 'DNS 已设置为 {p} / {s}'"
    );
    log.push(reg::run_cmd("powershell", &["-NoProfile", "-Command", &ps]));
    log
}

pub fn lsp_fix() -> Vec<String> {
    let mut log = Vec::new();
    log.push(reg::run_cmd("netsh", &["winsock", "reset"]));
    log.push(reg::run_cmd("netsh", &["int", "ip", "reset"]));
    log.push("LSP/Winsock 已重置；部分 VPN、代理、加速器或抓包软件可能需要重新安装或重启。".to_string());
    log
}

/// 一键网络诊断：网关 / DNS / 主机解析 / 外网连通 / 系统代理 / WinHTTP 代理 / hosts 行数。
pub fn net_diagnose() -> Vec<String> {
    let ps = r#"
$gw = (Get-NetRoute -DestinationPrefix '0.0.0.0/0' -ErrorAction SilentlyContinue | Select-Object -First 1).NextHop
'网关：' + $gw
$dns = (Get-DnsClientServerAddress -AddressFamily IPv4 -ErrorAction SilentlyContinue | Where-Object { $_.ServerAddresses.Count -gt 0 } | Select-Object -First 1).ServerAddresses -join ', '
'DNS：' + $dns
'主机名解析：' + (Resolve-DnsName www.microsoft.com -ErrorAction SilentlyContinue | Select-Object -First 1).IPAddress
'外网连通：' + (Test-NetConnection www.microsoft.com -Port 443 -InformationLevel Quiet -WarningAction SilentlyContinue)
$p = Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Internet Settings' -ErrorAction SilentlyContinue
'系统代理：' + $(if ($p.ProxyEnable -eq 1) { $p.ProxyServer } else { '未启用' })
'WinHTTP 代理：' + ((netsh winhttp show proxy) -join ' ')
'hosts 行数：' + ((Get-Content (Join-Path $env:windir 'System32\drivers\etc\hosts') -ErrorAction SilentlyContinue | Where-Object { $_ -and -not $_.StartsWith('#') }).Count)
"#;
    let out = reg::run_cmd("powershell", &["-NoProfile", "-Command", ps]);
    out.lines()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

/// 刷新 DNS 缓存（ipconfig /flushdns）。
pub fn flush_dns() -> Vec<String> {
    let (code, out) = reg::run_cmd_code("ipconfig", &["/flushdns"]);
    vec![if code == 0 {
        "DNS 缓存已刷新".to_string()
    } else {
        format!("DNS 刷新失败：{out}")
    }]
}

/// 重置 Winsock（需重启生效；高危动作前需二次确认）。
pub fn reset_winsock() -> Vec<String> {
    let (code, out) = reg::run_cmd_code("netsh", &["winsock", "reset"]);
    vec![if code == 0 {
        "Winsock 已重置，请重启电脑后生效（需管理员）".to_string()
    } else {
        format!("Winsock 重置失败：{out}")
    }]
}

/// 重置 TCP/IP（需重启生效；静态 IP 会丢失，高危动作前需二次确认）。
pub fn reset_tcpip() -> Vec<String> {
    let (code, out) = reg::run_cmd_code("netsh", &["int", "ip", "reset"]);
    vec![if code == 0 {
        "TCP/IP 已重置，请重启电脑后生效（需管理员）".to_string()
    } else {
        format!("TCP/IP 重置失败：{out}")
    }]
}

/// 关闭 IE/系统代理，并重置 WinHTTP 代理。
pub fn disable_proxy() -> Vec<String> {
    let mut log = Vec::new();
    reg::set_dword(
        Hive::Hkcu,
        r"Software\Microsoft\Windows\CurrentVersion\Internet Settings",
        "ProxyEnable",
        0,
    );
    let (_c, out) = reg::run_cmd_code("netsh", &["winhttp", "reset", "proxy"]);
    log.push("已关闭 IE/系统代理并重置 WinHTTP 代理（可重新手动开启）".to_string());
    let out = out.trim().to_string();
    if !out.is_empty() {
        log.push(out);
    }
    log
}

fn hosts_path() -> PathBuf {
    let win = std::env::var("windir").unwrap_or_else(|_| r"C:\Windows".into());
    PathBuf::from(win).join("System32").join("drivers").join("etc").join("hosts")
}

fn hosts_backup_dir() -> PathBuf {
    dirs::document_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("极速优化大师备份")
        .join("hosts")
}

fn clear_readonly(p: &Path) {
    if let Ok(md) = std::fs::metadata(p) {
        let mut perm = md.permissions();
        perm.set_readonly(false);
        let _ = std::fs::set_permissions(p, perm);
    }
}

/// 备份当前 hosts 到文档备份目录，再重置为默认 localhost 内容。
pub fn hosts_backup_clean() -> Vec<String> {
    let hosts = hosts_path();
    let mut log = Vec::new();
    if !hosts.exists() {
        return vec!["未找到 hosts 文件".to_string()];
    }
    let bak_dir = hosts_backup_dir();
    if std::fs::create_dir_all(&bak_dir).is_err() {
        return vec!["hosts 备份目录创建失败（需管理员权限）".to_string()];
    }
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let bak = bak_dir.join(format!("hosts_{stamp}.bak"));
    match std::fs::copy(&hosts, &bak) {
        Ok(_) => log.push(format!("hosts 已备份：{}", bak.display())),
        Err(e) => return vec![format!("hosts 备份失败：{e}（请确认以管理员身份运行）")],
    }
    clear_readonly(&hosts);
    let default = "# 由极速优化大师重置\r\n127.0.0.1 localhost\r\n::1 localhost\r\n";
    match std::fs::write(&hosts, default) {
        Ok(_) => log.push("hosts 已重置为默认内容".to_string()),
        Err(e) => log.push(format!("hosts 写入失败：{e}（hosts 可能被只读属性或杀毒软件锁定）")),
    }
    log
}

/// 从备份目录取最新一份 hosts 备份还原。
pub fn hosts_restore() -> Vec<String> {
    let bak_dir = hosts_backup_dir();
    let mut backups: Vec<PathBuf> = std::fs::read_dir(&bak_dir)
        .map(|rd| {
            rd.flatten()
                .filter(|e| e.path().extension().map(|x| x == "bak").unwrap_or(false))
                .map(|e| e.path())
                .collect()
        })
        .unwrap_or_default();
    if backups.is_empty() {
        return vec!["没有 hosts 备份".to_string()];
    }
    backups.sort_by_key(|p| std::fs::metadata(p).and_then(|m| m.modified()).unwrap_or(std::time::SystemTime::UNIX_EPOCH));
    let newest = backups.last().cloned().unwrap();
    let hosts = hosts_path();
    clear_readonly(&hosts);
    match std::fs::copy(&newest, &hosts) {
        Ok(_) => vec![format!("已恢复 hosts：{}", newest.display())],
        Err(e) => vec![format!("恢复 hosts 失败：{e}")],
    }
}

/// 打开 Windows 网络设置页（ms-settings:network）。
pub fn open_network_settings() {
    reg::open_url("ms-settings:network");
}

/// QoS 保留带宽：zero=true 解除保留(0%)，false 恢复默认 20%。
pub fn set_bandwidth_reserve(zero: bool) -> Vec<String> {
    let val: u32 = if zero { 0 } else { 20 };
    reg::set_dword(
        Hive::Hklm,
        r"SOFTWARE\Policies\Microsoft\Windows\Psched",
        "NonBestEffortLimit",
        val,
    );
    vec![format!("已把 QoS 保留带宽设为 {val}%（原默认 20%，可随时回退）")]
}

pub fn speed_test() -> String {
    let ps = r#"
$ErrorActionPreference='SilentlyContinue'
$adapters = Get-NetAdapter -Physical | Where-Object {$_.Status -eq 'Up'}
$link = ($adapters | Select-Object -First 1).LinkSpeed
$ping = Test-Connection -ComputerName 223.5.5.5 -Count 4 -ErrorAction SilentlyContinue
$lat = if($ping){[math]::Round(($ping | Measure-Object ResponseTime -Average).Average,1)}else{0}
$dlUrl='https://speed.cloudflare.com/__down?bytes=20000000'
$dl = Measure-Command { try { Invoke-WebRequest -Uri $dlUrl -OutFile "$env:TEMP\fastopt-speed.bin" -UseBasicParsing -TimeoutSec 30 } catch {} }
$dlBytes = if(Test-Path "$env:TEMP\fastopt-speed.bin"){ (Get-Item "$env:TEMP\fastopt-speed.bin").Length } else { 0 }
$dlMbps = if($dl.TotalSeconds -gt 0 -and $dlBytes -gt 0){[math]::Round(($dlBytes*8/1MB)/$dl.TotalSeconds,2)}else{0}
$upUrl='https://speed.cloudflare.com/__up'
$bytes = New-Object byte[] 5000000
$up = Measure-Command { try { Invoke-WebRequest -Uri $upUrl -Method Post -Body $bytes -UseBasicParsing -TimeoutSec 30 | Out-Null } catch {} }
$upMbps = if($up.TotalSeconds -gt 0){[math]::Round((5000000*8/1MB)/$up.TotalSeconds,2)}else{0}
$adapterName = ($adapters | Select-Object -First 1).Name
"网卡：$adapterName`n链路连接速率：$link`n延迟：${lat} ms`n下载：$dlMbps Mbps`n上传：$upMbps Mbps`n说明：链路速率是网卡协商速度，实际带宽受测速节点、宽带套餐、Wi-Fi 信号和设备性能影响。"
"#;
    reg::run_cmd("powershell", &["-NoProfile", "-Command", ps])
}

// ---------------- 系统修复 ----------------

pub fn repair_system(kind: &str) -> String {
    match kind {
        "sfc" => reg::run_cmd("sfc", &["/scannow"]),
        "dism" => reg::run_cmd("dism", &["/Online", "/Cleanup-Image", "/RestoreHealth"]),
        "chkdsk" => reg::run_cmd("chkdsk", &["C:", "/f", "/r"]),
        "store" => reg::run_cmd("wsreset", &[]),
        _ => "未知修复项".to_string(),
    }
}

// ---------------- 驱动 ----------------

pub fn driver_search() -> String {
    reg::run_cmd(
        "powershell",
        &["-NoProfile", "-Command",
          "$s = New-Object -ComObject Microsoft.Update.Session; $sr = $s.CreateUpdateSearcher(); $sr.Online = $true; $r = $sr.Search(\"IsInstalled=0 and Type='Driver'\"); if ($r.Updates.Count -eq 0) { '没有可用的驱动更新' } else { $r.Updates | ForEach-Object { '- ' + $_.Title } }"],
    )
}

// ---------------- 大文件 / 重复文件 ----------------

use std::sync::atomic::{AtomicBool, Ordering};

const SKIP_DIRS: &[&str] = &[
    "System Volume Information", "$Recycle.Bin", "$WinREAgent", "Config.Msi", "Recovery",
    "Windows.old", "node_modules", ".git",
];

/// 枚举本机就绪的固定硬盘盘符（A-Z），返回盘符字母列表。
pub fn fixed_drives() -> Vec<String> {
    let mut out = Vec::new();
    for letter in b'A'..=b'Z' {
        let l = letter as char;
        let p = PathBuf::from(format!("{l}:\\"));
        if p.exists() {
            out.push(l.to_string());
        }
    }
    out
}

fn walk(root: &Path, out: &mut Vec<(String, u64)>, min_bytes: u64, depth: usize, cancel: &AtomicBool) {
    if depth > 8 || cancel.load(Ordering::Relaxed) {
        return;
    }
    let entries = match std::fs::read_dir(root) {
        Ok(e) => e,
        Err(_) => return,
    };
    for ent in entries.flatten() {
        if cancel.load(Ordering::Relaxed) {
            return;
        }
        let path = ent.path();
        let meta = match ent.metadata() {
            Ok(m) => m,
            Err(_) => continue,
        };
        if meta.is_dir() {
            let name = ent.file_name().to_string_lossy().into_owned();
            if SKIP_DIRS.contains(&name.as_str()) {
                continue;
            }
            walk(&path, out, min_bytes, depth + 1, cancel);
        } else if meta.len() >= min_bytes {
            out.push((path.to_string_lossy().into_owned(), meta.len()));
        }
    }
}

/// 扫描所选硬盘上超过阈值的大文件，按大小降序，最多前 200 个。
pub fn big_files_on(drives: &[String], min_mb: u64, cancel: &AtomicBool) -> Vec<(String, u64)> {
    let min_bytes = min_mb.saturating_mul(1024 * 1024);
    let mut out = Vec::new();
    for d in drives {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        let root = PathBuf::from(format!("{d}:\\"));
        if root.exists() {
            walk(&root, &mut out, min_bytes, 0, cancel);
        }
    }
    out.sort_by(|a, b| b.1.cmp(&a.1));
    out.truncate(200);
    out
}
