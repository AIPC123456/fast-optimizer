//! 内存加速：物理内存快照、后台进程清单、工作集释放、系统备用/修改页面列表清理。

use sysinfo::System;

#[derive(Clone, Default, Debug)]
pub struct Snapshot {
    pub total_mb: f64,
    pub avail_mb: f64,
    pub used_mb: f64,
    pub used_percent: u32,
    pub commit_mb: f64,
    pub commit_limit_mb: f64,
}

#[repr(C)]
struct MemoryStatusEx {
    dw_length: u32,
    dw_memory_load: u32,
    ull_total_phys: u64,
    ull_avail_phys: u64,
    ull_total_page_file: u64,
    ull_avail_page_file: u64,
    ull_total_virtual: u64,
    ull_avail_virtual: u64,
    ull_avail_extended_virtual: u64,
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GlobalMemoryStatusEx(lp: *mut MemoryStatusEx) -> i32;
}

pub fn snapshot() -> Snapshot {
    let mut m = MemoryStatusEx {
        dw_length: std::mem::size_of::<MemoryStatusEx>() as u32,
        dw_memory_load: 0, ull_total_phys: 0, ull_avail_phys: 0,
        ull_total_page_file: 0, ull_avail_page_file: 0,
        ull_total_virtual: 0, ull_avail_virtual: 0, ull_avail_extended_virtual: 0,
    };
    unsafe {
        if GlobalMemoryStatusEx(&mut m) != 0 {
            return Snapshot {
                total_mb: m.ull_total_phys as f64 / 1048576.0,
                avail_mb: m.ull_avail_phys as f64 / 1048576.0,
                used_mb: (m.ull_total_phys - m.ull_avail_phys) as f64 / 1048576.0,
                used_percent: m.dw_memory_load,
                commit_mb: (m.ull_total_page_file - m.ull_avail_page_file) as f64 / 1048576.0,
                commit_limit_mb: m.ull_total_page_file as f64 / 1048576.0,
            };
        }
    }
    Snapshot::default()
}

#[derive(Clone, Debug)]
pub struct ProcItem {
    pub pid: u32,
    pub name: String,
    pub ws_mb: f64,
    pub is_foreground: bool,
    pub is_protected: bool,
    pub advice: String,
    pub reason: String,
}

const PROTECTED: &[&str] = &[
    "system", "idle", "registry", "memory compression", "secure system", "smss", "csrss", "wininit",
    "winlogon", "services", "lsass", "svchost", "dwm", "fontdrvhost", "audiodg", "sihost", "taskhostw",
    "runtimebroker", "shellexperiencehost", "startmenuexperiencehost", "searchhost", "textinputhost",
    "applicationframehost", "explorer", "ctfmon", "imeservice", "msmpeng", "nissrv", "securityhealthservice",
    "securityhealthsystray", "spoolsv", "wmiprvse", "dllhost", "wudfhost", "logonui", "wlanext",
    "conhost", "openconsole", "fast-optimizer", "极速优化大师", "极速优化大师v5", "doubao", "豆包",
];

fn bloat() -> &'static [(&'static str, &'static str)] {
    &[
        ("thunder", "迅雷下载"), ("迅雷", "迅雷下载"), ("xlservice", "迅雷服务"), ("xldlstat", "迅雷统计"),
        ("ahadoctor", "Aha Doctor"), ("adskaccess", "Autodesk Access 后台"),
        ("autodeskdesktopagent", "Autodesk 桌面代理"), ("adsklicensing", "Autodesk 许可服务"),
        ("adobe creative cloud", "Adobe Creative Cloud"), ("creative cloud", "Adobe Creative Cloud"),
        ("ccxprocess", "Adobe CC 进程"), ("adobeipcbroker", "Adobe IPC"),
        ("foxitpdfeditorupdate", "Foxit 更新服务"), ("foxitupdate", "Foxit 更新"),
        ("crashpad_handler", "崩溃上报"),
    ]
}

#[link(name = "user32")]
unsafe extern "system" {
    fn GetForegroundWindow() -> isize;
    fn GetWindowThreadProcessId(hwnd: isize, pid: *mut u32) -> u32;
}

fn foreground_pid() -> u32 {
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd == 0 { return 0; }
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, &mut pid);
        pid
    }
}

pub fn scan() -> Vec<ProcItem> {
    let Ok(mut sys) = System::new_all() else { return Vec::new() };
    sys.refresh_all();
    let fg = foreground_pid();
    let self_pid = std::process::id();
    let mut list = Vec::new();

    for (_pid, proc) in sys.processes() {
        let pid_u = proc.pid().as_u32();
        if pid_u == self_pid { continue; }
        let name = proc.name().to_string_lossy().to_string();
        let lower = name.to_lowercase();
        let base = lower.strip_suffix(".exe").unwrap_or(lower.as_str()).to_string();
        let ws = proc.memory() as f64 / 1048576.0;
        let is_protected = PROTECTED.contains(&base.as_str());
        let is_foreground = fg != 0 && pid_u == fg;

        let (advice, reason): (&str, String) = if is_protected {
            ("受保护", "系统/桌面关键进程，不动".to_string())
        } else if is_foreground {
            ("正在使用", "当前前台窗口，关闭会丢未保存内容".to_string())
        } else if let Some(&(_, label)) = bloat().iter().find(|(k, _)| lower.contains(k)) {
            ("建议关闭", format!("{label}，常驻后台占内存"))
        } else if ws >= 120.0 {
            ("可选关闭", "后台占用较大，确认不用再关".to_string())
        } else {
            ("后台", "后台进程".to_string())
        };

        list.push(ProcItem {
            pid: pid_u, name, ws_mb: ws, is_foreground, is_protected,
            advice: advice.to_string(), reason,
        });
    }
    list.sort_by(|a, b| b.ws_mb.partial_cmp(&a.ws_mb).unwrap_or(std::cmp::Ordering::Equal));
    list
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn OpenProcess(access: u32, inherit: i32, pid: u32) -> isize;
    fn CloseHandle(h: isize) -> i32;
}
#[link(name = "psapi")]
unsafe extern "system" {
    fn EmptyWorkingSet(h: isize) -> i32;
}

const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
const PROCESS_SET_QUOTA: u32 = 0x0100;

/// 释放单个进程工作集，返回是否成功。
pub fn trim_pid(pid: u32) -> bool {
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SET_QUOTA, 0, pid);
        if h == 0 { return false; }
        let ok = EmptyWorkingSet(h) != 0;
        CloseHandle(h);
        ok
    }
}

/// 释放所有可释放进程的工作集，返回成功个数。
pub fn trim_all() -> usize {
    let items = scan();
    let mut ok = 0usize;
    for it in items.iter().filter(|i| !i.is_protected && !i.is_foreground) {
        if trim_pid(it.pid) { ok += 1; }
    }
    ok
}

#[repr(C)]
struct MemoryListInfo {
    action: u32,
    flags: u32,
}

#[link(name = "ntdll")]
unsafe extern "system" {
    fn NtSetSystemInformation(cls: i32, info: *mut MemoryListInfo, len: i32) -> i32;
}

/// 清空系统备用列表 / 已修改页面列表 / 低优先级备用列表。需要管理员。
pub fn purge_system_caches() -> usize {
    const SYSTEM_MEMORY_LIST_INFORMATION: i32 = 0x50;
    let mut ok = 0usize;
    for action in [4u32, 5, 7] {
        let mut info = MemoryListInfo { action, flags: 0 };
        let status = unsafe {
            NtSetSystemInformation(SYSTEM_MEMORY_LIST_INFORMATION, &mut info, std::mem::size_of::<MemoryListInfo>() as i32)
        };
        if status >= 0 { ok += 1; }
    }
    ok
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn TerminateProcess(h: isize, exit: u32) -> i32;
}

/// 结束指定进程（仅用于非受保护后台进程）。
pub fn kill_pid(pid: u32) -> bool {
    unsafe {
        let h = OpenProcess(0x0001, 0, pid); // PROCESS_TERMINATE
        if h == 0 { return false; }
        let ok = TerminateProcess(h, 0) != 0;
        CloseHandle(h);
        ok
    }
}

pub struct BoostResult {
    pub closed: usize,
    pub trimmed: usize,
    pub purged: usize,
    pub freed_mb: f64,
    pub details: Vec<String>,
}

/// 一键加速：结束“建议关闭”后台进程 → 释放工作集 → 清理系统缓存列表。
pub fn one_key_boost() -> BoostResult {
    let before = snapshot();
    let items = scan();
    let mut details = Vec::new();
    let mut closed = 0usize;

    for it in items.iter().filter(|i| matches!(i.advice.as_str(), "建议关闭" | "可选关闭") && !i.is_protected && !i.is_foreground) {
        if kill_pid(it.pid) {
            closed += 1;
            details.push(format!("关闭 {} ({}) {:.0}MB", it.name, it.pid, it.ws_mb));
        } else {
            details.push(format!("跳过 {} ({})", it.name, it.pid));
        }
    }

    let trimmed = trim_all();
    let purged = purge_system_caches();
    let after = snapshot();
    let freed_mb = (after.avail_mb - before.avail_mb).max(0.0);
    details.push(format!("释放工作集 {trimmed} 个进程，清理缓存列表 {purged} 项，可用内存 +{freed_mb:.0} MB"));

    BoostResult { closed, trimmed, purged, freed_mb, details }
}

/// WPS / 金山办公系列：深度释放时保留，不关闭。
pub fn is_office_keep(name: &str) -> bool {
    let l = name.to_lowercase();
    ["wps.exe", "et.exe", "wpp.exe", "wpscloudsvr.exe", "ksolaunch.exe", "ksomisc.exe",
        "wpscenter.exe", "wpsnotify.exe", "wpsupdate.exe", "ksopenapi.exe"]
        .iter().any(|k| l == *k) || l.contains("kingsoft")
}

/// 深度释放候选：系统受保护、前台、办公白名单之外的第三方后台进程。
pub fn deep_targets() -> Vec<ProcItem> {
    scan().into_iter()
        .filter(|i| !i.is_protected && !i.is_foreground && !is_office_keep(&i.name))
        .collect()
}

/// 批量关闭给定候选名单，再释放工作集、清理系统缓存。
pub fn kill_list(targets: &[ProcItem]) -> BoostResult {
    let before = snapshot();
    let mut details = Vec::new();
    let mut closed = 0usize;
    for it in targets {
        if kill_pid(it.pid) {
            closed += 1;
            details.push(format!("关闭 {} ({}) {:.0}MB", it.name, it.pid, it.ws_mb));
        } else {
            details.push(format!("跳过 {} ({})", it.name, it.pid));
        }
    }
    let trimmed = trim_all();
    let purged = purge_system_caches();
    let after = snapshot();
    let freed_mb = (after.avail_mb - before.avail_mb).max(0.0);
    details.push(format!("释放工作集 {trimmed} 个进程，清理缓存列表 {purged} 项，可用内存 +{freed_mb:.0} MB"));
    BoostResult { closed, trimmed, purged, freed_mb, details }
}
