//! 垃圾清理：目录白名单扫描 / 删除。目录与规则移植自 krezio/roomy（MIT）思路及本工具既有清单。

use std::fs;
use std::path::{Path, PathBuf};
use crate::reg;

#[derive(Clone, Debug)]
pub struct CleanItem {
    pub name: String,
    pub desc: String,
    pub group: String,
    pub paths: Vec<String>,
    pub files: Vec<String>,
    pub checked: bool,
    pub report_only: bool,
    pub is_command: bool,
    pub command_exe: String,
    pub command_args: String,
    pub is_recycle_bin: bool,
    pub size: u64,
}

impl CleanItem {
    pub fn size_text(&self) -> String {
        if self.is_command {
            "按需执行".to_string()
        } else if self.report_only {
            if self.size > 0 { format!("{}（只统计）", fmt(self.size)) } else { "只统计".to_string() }
        } else if self.is_recycle_bin {
            "不可恢复".to_string()
        } else {
            fmt(self.size)
        }
    }
}

pub fn fmt(bytes: u64) -> String {
    let b = bytes as f64;
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    if b >= GB { format!("{:.1} GB", b / GB) }
    else if b >= MB { format!("{:.1} MB", b / MB) }
    else if b >= KB { format!("{:.0} KB", b / KB) }
    else { format!("{} B", bytes) }
}

fn var(name: &str) -> String {
    std::env::var(name).unwrap_or_default()
}

pub fn build_items() -> Vec<CleanItem> {
    let local = var("LOCALAPPDATA");
    let roaming = var("APPDATA");
    let win = var("WINDIR");
    let pd = var("ProgramData");
    let home = var("USERPROFILE");
    let docs = dirs::document_dir().map(|d| d.to_string_lossy().to_string()).unwrap_or_default();
    let root = PathBuf::from(&win).parent().map(|p| p.to_string_lossy().to_string()).unwrap_or_else(|| "C:".to_string());

    let edge = Path::new(&local).join("Microsoft\\Edge\\User Data\\Default");
    let chrome = Path::new(&local).join("Google\\Chrome\\User Data\\Default");

    let edge_p = chromium_cache(&edge);
    let chrome_p = chromium_cache(&chrome);

    let mut items = Vec::new();

    let mut add = |name: &str, desc: &str, group: &str, paths: Vec<String>, files: Vec<String>, checked: bool, report_only: bool, is_command: bool, exe: &str, args: &str, bin: bool| {
        items.push(CleanItem {
            name: name.to_string(), desc: desc.to_string(), group: group.to_string(),
            paths, files, checked, report_only, is_command,
            command_exe: exe.to_string(), command_args: args.to_string(),
            is_recycle_bin: bin, size: 0,
        });
    };

    add("系统临时文件", "%TEMP% 与 Windows\\Temp 下的临时文件", "垃圾文件",
        vec![std::env::temp_dir().to_string_lossy().to_string(), Path::new(&win).join("Temp").to_string_lossy().to_string()],
        vec![], true, false, false, "", "", false);

    add("Windows 更新缓存", "已下载的系统更新安装包（可释放数 GB）", "垃圾文件",
        vec![Path::new(&win).join("SoftwareDistribution\\Download").to_string_lossy().to_string()],
        vec![], true, false, false, "", "", false);

    add("缩略图 / 图标缓存", "让资源管理器重建缩略图，修复显示异常", "垃圾文件",
        vec![Path::new(&local).join("Microsoft\\Windows\\Explorer").to_string_lossy().to_string()],
        vec![], true, false, false, "", "", false);

    add("Edge 浏览器缓存", "Edge 的 Cache / Code Cache / GPUCache", "垃圾文件", edge_p, vec![], true, false, false, "", "", false);
    add("Chrome 浏览器缓存", "Chrome 的 Cache / Code Cache / GPUCache", "垃圾文件", chrome_p, vec![], true, false, false, "", "", false);

    add("Brave / Vivaldi 浏览器缓存", "Brave、Vivaldi 的网页 / 代码 / GPU 缓存（不动书签密码）", "垃圾文件",
        vec![
            Path::new(&local).join("BraveSoftware\\Brave-Browser\\User Data\\Default\\Cache").to_string_lossy().to_string(),
            Path::new(&local).join("BraveSoftware\\Brave-Browser\\User Data\\Default\\Code Cache").to_string_lossy().to_string(),
            Path::new(&local).join("BraveSoftware\\Brave-Browser\\User Data\\Default\\GPUCache").to_string_lossy().to_string(),
            Path::new(&local).join("Vivaldi\\User Data\\Default\\Cache").to_string_lossy().to_string(),
            Path::new(&local).join("Vivaldi\\User Data\\Default\\Code Cache").to_string_lossy().to_string(),
            Path::new(&local).join("Vivaldi\\User Data\\Default\\GPUCache").to_string_lossy().to_string(),
        ], vec![], true, false, false, "", "", false);

    add("Firefox 缓存", "Firefox 磁盘缓存（cache2），不动书签与密码", "垃圾文件", firefox_cache(&roaming), vec![], true, false, false, "", "", false);

    add("Opera / Opera GX 缓存", "Opera Stable 与 GX 的网页缓存（不动书签密码）", "垃圾文件",
        vec![
            Path::new(&local).join("Opera Software\\Opera Stable\\Cache").to_string_lossy().to_string(),
            Path::new(&local).join("Opera Software\\Opera GX Stable\\Cache").to_string_lossy().to_string(),
        ], vec![], true, false, false, "", "", false);

    add("浏览器着色器缓存（ShaderCache）", "Chromium 系 ShaderCache/GrShaderCache/GraphiteDawnCache，删除后首次加载略慢，自动重建", "系统垃圾", browser_shaders(&local), vec![], true, false, false, "", "", false);

    add("DirectX / 显卡着色器缓存", "D3DSCache、NVIDIA DXCache/GLCache/NV_Cache，自动重建", "系统垃圾",
        vec![
            Path::new(&local).join("D3DSCache").to_string_lossy().to_string(),
            Path::new(&local).join("NVIDIA\\DXCache").to_string_lossy().to_string(),
            Path::new(&local).join("NVIDIA\\GLCache").to_string_lossy().to_string(),
            Path::new(&local).join("NVIDIA Corporation\\NV_Cache").to_string_lossy().to_string(),
        ], vec![], true, false, false, "", "", false);

    add("IE / 系统网络缓存", "INetCache / WebCache 临时文件", "系统垃圾",
        vec![Path::new(&local).join("Microsoft\\Windows\\INetCache").to_string_lossy().to_string()],
        vec![], true, false, false, "", "", false);

    add("预读取缓存（Prefetch）", "Windows 启动预读数据；清理后首次开机略慢，自动重建", "系统垃圾",
        vec![Path::new(&win).join("Prefetch").to_string_lossy().to_string()],
        vec![], false, false, false, "", "", false);

    add("VS Code / npm / pip / NuGet 缓存", "编辑器与开发包管理器缓存（不动源码与已装依赖）", "开发工具缓存",
        vec![
            Path::new(&roaming).join("Code\\Cache").to_string_lossy().to_string(),
            Path::new(&roaming).join("Code\\CachedData").to_string_lossy().to_string(),
            Path::new(&roaming).join("Code\\GPUCache").to_string_lossy().to_string(),
            Path::new(&local).join("npm-cache\\_cacache").to_string_lossy().to_string(),
            Path::new(&local).join("pip\\Cache").to_string_lossy().to_string(),
            Path::new(&roaming).join("NuGet\\v3-cache").to_string_lossy().to_string(),
        ], vec![], true, false, false, "", "", false);

    add("Steam / Discord / Spotify 缓存", "游戏与语音/音乐客户端网页缓存，不动游戏本体与账号", "开发工具缓存",
        vec![
            Path::new(&local).join("Steam\\htmlcache").to_string_lossy().to_string(),
            Path::new(&roaming).join("discord\\Cache").to_string_lossy().to_string(),
            Path::new(&roaming).join("discord\\Code Cache").to_string_lossy().to_string(),
            Path::new(&roaming).join("discord\\GPUCache").to_string_lossy().to_string(),
            Path::new(&roaming).join("Spotify\\Browser").to_string_lossy().to_string(),
        ], vec![], true, false, false, "", "", false);

    add("AMD 显卡着色器缓存", "AMD DxCache/DxcCache/GLCache/VkCache，自动重建", "系统垃圾",
        vec![
            Path::new(&local).join("AMD\\DxCache").to_string_lossy().to_string(),
            Path::new(&local).join("AMD\\DxcCache").to_string_lossy().to_string(),
            Path::new(&local).join("AMD\\GLCache").to_string_lossy().to_string(),
            Path::new(&local).join("AMD\\VkCache").to_string_lossy().to_string(),
        ], vec![], false, false, false, "", "", false);

    add("回收站", "清空回收站（删除后不可恢复）", "垃圾文件", vec![], vec![], true, false, false, "", "", true);

    let hiber = Path::new(&root).join("hiberfil.sys").to_string_lossy().to_string();
    add("系统休眠文件 hiberfil.sys", "关闭休眠并删除 hiberfil.sys，通常可释放数 GB；会同时关闭快速启动，需要时可重新开启", "系统垃圾",
        vec![], vec![hiber], false, false, true, "powercfg", "/h off", false);

    add("最近使用痕迹 / 跳转列表", "最近打开的文档快捷方式、任务栏跳转列表，不影响源文件", "清理痕迹",
        vec![
            Path::new(&roaming).join("Microsoft\\Windows\\Recent").to_string_lossy().to_string(),
            Path::new(&roaming).join("Microsoft\\Windows\\Recent\\AutomaticDestinations").to_string_lossy().to_string(),
            Path::new(&roaming).join("Microsoft\\Windows\\Recent\\CustomDestinations").to_string_lossy().to_string(),
        ], vec![], true, false, false, "", "", false);

    add("浏览器上网痕迹（历史记录）", "Edge/Chrome 浏览历史与常访问站点；会退出部分网站登录，请先关浏览器", "清理痕迹",
        vec![],
        vec![
            edge.join("History").to_string_lossy().to_string(), edge.join("History-journal").to_string_lossy().to_string(),
            edge.join("Top Sites").to_string_lossy().to_string(), edge.join("Visited Links").to_string_lossy().to_string(),
            chrome.join("History").to_string_lossy().to_string(), chrome.join("History-journal").to_string_lossy().to_string(),
            chrome.join("Top Sites").to_string_lossy().to_string(), chrome.join("Visited Links").to_string_lossy().to_string(),
        ], true, false, false, "", "", false);

    add("错误报告与内存转储", "WER 队列、蓝屏 minidump、内核报告（常见几百 MB）", "系统垃圾",
        vec![
            Path::new(&pd).join("Microsoft\\Windows\\WER\\ReportQueue").to_string_lossy().to_string(),
            Path::new(&pd).join("Microsoft\\Windows\\WER\\ReportArchive").to_string_lossy().to_string(),
            Path::new(&pd).join("Microsoft\\Windows\\WER\\Temp").to_string_lossy().to_string(),
            Path::new(&win).join("Minidump").to_string_lossy().to_string(),
            Path::new(&win).join("LiveKernelReports").to_string_lossy().to_string(),
        ],
        vec![Path::new(&win).join("MEMORY.DMP").to_string_lossy().to_string()],
        true, false, false, "", "", false);

    add("系统日志（CBS/DISM/Panther）", "组件服务与安装日志，排障后可清，常见 1-3 GB", "系统垃圾",
        vec![
            Path::new(&win).join("Logs\\CBS").to_string_lossy().to_string(),
            Path::new(&win).join("Logs\\DISM").to_string_lossy().to_string(),
            Path::new(&win).join("Panther").to_string_lossy().to_string(),
        ], vec![], true, false, false, "", "", false);

    add("传递优化缓存", "更新 P2P 缓存，往往占用数 GB", "系统垃圾",
        vec![
            Path::new(&win).join("ServiceProfiles\\NetworkService\\AppData\\Local\\Microsoft\\Windows\\DeliveryOptimization\\Cache").to_string_lossy().to_string(),
            Path::new(&local).join("Microsoft\\Windows\\DeliveryOptimization\\Cache").to_string_lossy().to_string(),
        ], vec![], true, false, false, "", "", false);

    add("Adobe 媒体缓存", "Premiere/AE 的 Media Cache 与 Peak Files，首次打开工程重建", "设计软件缓存",
        vec![
            Path::new(&roaming).join("Adobe\\Common\\Media Cache").to_string_lossy().to_string(),
            Path::new(&roaming).join("Adobe\\Common\\Media Cache Files").to_string_lossy().to_string(),
            Path::new(&roaming).join("Adobe\\Common\\PTX").to_string_lossy().to_string(),
            Path::new(&local).join("Temp\\Adobe").to_string_lossy().to_string(),
        ], vec![], true, false, false, "", "", false);

    add("WPS / Office 缓存", "WPS 预览与云缓存（不含自动备份），Office 临时缓存", "设计软件缓存",
        vec![
            Path::new(&local).join("Kingsoft\\office6\\cache").to_string_lossy().to_string(),
            Path::new(&roaming).join("Kingsoft\\office6\\cache").to_string_lossy().to_string(),
            Path::new(&local).join("Microsoft\\Office\\Unsaved").to_string_lossy().to_string(),
            Path::new(&local).join("Temp\\Kingsoft").to_string_lossy().to_string(),
        ], vec![], true, false, false, "", "", false);

    add("升级前的 Windows.old（只统计，不强删）", "旧系统备份，通常 10-30 GB；删掉就回不到旧版本。请到 设置→系统→存储→临时文件 清理", "系统垃圾",
        vec![Path::new(&root).join("Windows.old").to_string_lossy().to_string()],
        vec![], false, true, false, "", "", false);

    add("升级残留（$WINDOWS.~BT / ~WS）", "Win11 大版本升级留下的安装文件，常见 3-8 GB", "系统垃圾",
        vec![
            Path::new(&root).join("$WINDOWS.~BT").to_string_lossy().to_string(),
            Path::new(&root).join("$WINDOWS.~WS").to_string_lossy().to_string(),
            Path::new(&root).join("$SysReset").to_string_lossy().to_string(),
        ], vec![], false, false, false, "", "", false);

    add("字体缓存 FNTCACHE.DAT", "字体注册缓存，删掉后重启自动重建", "系统垃圾",
        vec![],
        vec![Path::new(&win).join("System32\\FNTCACHE.DAT").to_string_lossy().to_string()],
        true, false, false, "", "", false);

    add("商店 / 系统应用缓存", "微软商店、照片、地图等 UWP 应用本地缓存", "系统垃圾",
        vec![
            Path::new(&local).join("Packages\\Microsoft.WindowsStore\\LocalCache").to_string_lossy().to_string(),
            Path::new(&local).join("Packages\\Microsoft.WindowsStore\\LocalState\\Cache").to_string_lossy().to_string(),
            Path::new(&local).join("Packages\\Microsoft.Windows.Photos\\LocalCache").to_string_lossy().to_string(),
            Path::new(&local).join("Packages\\Microsoft.ZuneMusic\\LocalCache").to_string_lossy().to_string(),
            Path::new(&local).join("Packages\\Microsoft.ZuneVideo\\LocalCache").to_string_lossy().to_string(),
        ], vec![], false, false, false, "", "", false);

    add("用户级崩溃转储（CrashDumps）", "程序崩溃时留下的 dump 快照，排障后可清", "系统垃圾",
        vec![
            Path::new(&local).join("CrashDumps").to_string_lossy().to_string(),
            Path::new(&local).join("Microsoft\\Windows\\WER\\ReportQueue").to_string_lossy().to_string(),
            Path::new(&local).join("Microsoft\\Windows\\WER\\ReportArchive").to_string_lossy().to_string(),
        ], vec![], true, false, false, "", "", false);

    add("微信缓存（图片/视频/文件）", "微信图片、视频与文件缓存；聊天记录数据库不受影响", "聊天软件", wechat_paths(&docs), vec![], false, false, false, "", "", false);
    add("QQ / TIM 缓存", "QQ 图片、短视频与接收文件缓存；聊天记录不受影响", "聊天软件", qq_paths(&docs, &roaming), vec![], false, false, false, "", "", false);

    add("包管理器缓存（yarn/pnpm/Go/Gradle）", "前端/构建工具下载缓存，不动源码与已装依赖", "开发工具缓存",
        vec![
            Path::new(&local).join("Yarn\\Cache").to_string_lossy().to_string(),
            Path::new(&local).join("pnpm-cache").to_string_lossy().to_string(),
            Path::new(&local).join("pnpm\\store").to_string_lossy().to_string(),
            Path::new(&local).join("go-build").to_string_lossy().to_string(),
            Path::new(&home).join(".gradle\\caches").to_string_lossy().to_string(),
        ], vec![], false, false, false, "", "", false);

    // —— 以下清理类目参考 BleachBit 及 Komi Store 生态公开清单整理，目录不存在则自动跳过 ——

    add("浏览器本地存储（Local / Session Storage）", "网站本地存储与会话存储；清理后部分网站需重新登录，不动书签与密码", "垃圾文件",
        chromium_storage(&edge)
            .into_iter().chain(chromium_storage(&chrome))
            .chain(chromium_storage(&Path::new(&local).join("BraveSoftware\\Brave-Browser\\User Data\\Default")))
            .chain(chromium_storage(&Path::new(&local).join("Vivaldi\\User Data\\Default")))
            .collect(),
        vec![], false, false, false, "", "", false);

    add("剪映 / CapCut 缓存", "剪辑软件临时与预览缓存，不碰草稿工程与已导出成片", "设计软件缓存",
        vec![
            Path::new(&local).join("CapCut\\Cache").to_string_lossy().to_string(),
            Path::new(&local).join("CapCut\\Temp").to_string_lossy().to_string(),
            Path::new(&roaming).join("CapCut\\Cache").to_string_lossy().to_string(),
            Path::new(&roaming).join("CapCut\\Temp").to_string_lossy().to_string(),
        ], vec![], true, false, false, "", "", false);

    add("钉钉缓存", "钉钉图片/文件临时缓存，聊天记录与登录状态不受影响", "聊天软件",
        vec![
            Path::new(&local).join("DingTalk\\cache").to_string_lossy().to_string(),
            Path::new(&roaming).join("DingTalk\\cache").to_string_lossy().to_string(),
        ], vec![], true, false, false, "", "", false);

    add("飞书缓存", "飞书图片/文件临时缓存，聊天记录与登录状态不受影响", "聊天软件",
        vec![
            Path::new(&local).join("Lark\\Cache").to_string_lossy().to_string(),
            Path::new(&roaming).join("LarkShell\\Cache").to_string_lossy().to_string(),
        ], vec![], true, false, false, "", "", false);

    add("腾讯会议缓存", "会议临时录制与图片缓存，不碰会议记录与录制文件", "聊天软件",
        vec![
            Path::new(&local).join("Tencent\\WeMeet\\Cache").to_string_lossy().to_string(),
            Path::new(&roaming).join("Tencent\\WeMeet\\Cache").to_string_lossy().to_string(),
        ], vec![], true, false, false, "", "", false);

    add("Windows Defender 扫描历史", "防护扫描历史与日志记录；不关闭实时防护、不删隔离区", "系统垃圾",
        vec![Path::new(&pd).join("Microsoft\\Windows Defender\\Scans\\History").to_string_lossy().to_string()],
        vec![], true, false, false, "", "", false);

    add("NVIDIA 驱动安装包残留", "驱动安装包解压与下载残留，当前驱动不受影响", "系统垃圾",
        vec![
            Path::new(&local).join("NVIDIA\\Downloader").to_string_lossy().to_string(),
            Path::new(&pd).join("NVIDIA Corporation\\Downloader").to_string_lossy().to_string(),
        ], vec![], true, false, false, "", "", false);

    add("更新组件清理（DISM，可回滚）", "清理 WinSxS 被取代的旧组件，一般挤出 2-6 GB；需 5-15 分钟。不加 ResetBase，历史更新仍可卸载", "系统垃圾",
        vec![], vec![], false, false, true, "dism.exe", "/Online /Cleanup-Image /StartComponentCleanup", false);

    add("休眠文件 hiberfil.sys（关闭休眠）", "关闭休眠并删除 hiberfil.sys（通常占内存 40%-75% 大小，数 GB）；同时会关闭「快速启动」，需要时可在电源选项重新开启。需管理员。", "系统垃圾",
        vec![], vec![], false, false, true, "powercfg.exe", "/h off", false);

    items
}

fn chromium_cache(profile: &Path) -> Vec<String> {
    ["Cache", "Code Cache", "GPUCache", "Service Worker\\CacheStorage"]
        .iter()
        .map(|n| profile.join(n).to_string_lossy().to_string())
        .collect()
}

fn chromium_storage(profile: &Path) -> Vec<String> {
    ["Local Storage", "Session Storage"]
        .iter()
        .map(|n| profile.join(n).to_string_lossy().to_string())
        .collect()
}

fn browser_shaders(local: &str) -> Vec<String> {
    let mut out = Vec::new();
    let roots = [
        Path::new(local).join("Microsoft\\Edge\\User Data"),
        Path::new(local).join("Google\\Chrome\\User Data"),
        Path::new(local).join("BraveSoftware\\Brave-Browser\\User Data"),
        Path::new(local).join("Vivaldi\\User Data"),
    ];
    for ud in roots {
        for n in ["ShaderCache", "GrShaderCache", "GraphiteDawnCache"] {
            out.push(ud.join(n).to_string_lossy().to_string());
        }
    }
    out
}

fn firefox_cache(roaming: &str) -> Vec<String> {
    let mut out = Vec::new();
    let profiles = Path::new(roaming).join("Mozilla\\Firefox\\Profiles");
    if let Ok(rd) = fs::read_dir(&profiles) {
        for d in rd.flatten() {
            if d.path().is_dir() {
                out.push(d.path().join("cache2").to_string_lossy().to_string());
            }
        }
    }
    out
}

fn wechat_paths(docs: &str) -> Vec<String> {
    let mut out = Vec::new();
    let old = Path::new(docs).join("WeChat Files");
    if let Ok(rd) = fs::read_dir(&old) {
        for d in rd.flatten() {
            for sub in ["FileStorage\\Cache", "FileStorage\\Video", "FileStorage\\File", "FileStorage\\Image"] {
                out.push(d.path().join(sub).to_string_lossy().to_string());
            }
        }
    }
    let neu = Path::new(docs).join("xwechat_files");
    if let Ok(rd) = fs::read_dir(&neu) {
        for d in rd.flatten() {
            for sub in ["msg\\attach", "cache", "temp"] {
                out.push(d.path().join(sub).to_string_lossy().to_string());
            }
        }
    }
    out
}

fn qq_paths(docs: &str, roaming: &str) -> Vec<String> {
    let mut out = Vec::new();
    let tencent = Path::new(docs).join("Tencent Files");
    if let Ok(rd) = fs::read_dir(&tencent) {
        for d in rd.flatten() {
            for sub in ["Image", "Video", "FileRecv"] {
                out.push(d.path().join(sub).to_string_lossy().to_string());
            }
        }
    }
    out.push(Path::new(roaming).join("Tencent\\QQ\\Temp").to_string_lossy().to_string());
    out.push(Path::new(roaming).join("Tencent\\TIM\\Temp").to_string_lossy().to_string());
    out
}

pub fn dir_size(path: &str) -> u64 {
    let mut total = 0u64;
    walk_files(Path::new(path), &mut |p| {
        if let Ok(meta) = fs::metadata(p) {
            total += meta.len();
        }
    });
    total
}

fn walk_files(dir: &Path, f: &mut impl FnMut(&Path)) {
    let Ok(rd) = fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_symlink() { continue; }
        if p.is_dir() {
            walk_files(&p, f);
        } else {
            f(&p);
        }
    }
}

pub fn scan_all(items: &mut [CleanItem]) -> u64 {
    let mut total = 0u64;
    for it in items.iter_mut() {
        if it.is_command { it.size = 0; continue; }
        let mut s = 0u64;
        for p in &it.paths { s += dir_size(p); }
        for f in &it.files {
            if let Ok(m) = fs::metadata(f) { s += m.len(); }
        }
        it.size = s;
        total += s;
    }
    total
}

/// 清理已勾选项，返回 (释放字节数, 错误条数)。
pub fn clean(items: &[CleanItem], log: &mut impl FnMut(String)) -> (u64, usize) {
    let mut freed = 0u64;
    let mut errors = 0usize;
    for it in items.iter().filter(|i| i.checked) {
        if it.report_only {
            log(format!("· 跳过「{}」：只统计不删除，请到 设置→系统→存储→临时文件 清理", it.name));
            continue;
        }
        if it.is_command {
            log(format!("→ 正在执行：{}（需要几分钟，别关窗口）", it.name));
            let args: Vec<&str> = it.command_args.split_whitespace().collect();
            let output = reg::run_cmd(&it.command_exe, &args);
            if it.command_exe.eq_ignore_ascii_case("powercfg") && it.command_args.contains("/h off") {
                log("✓ 已关闭休眠；如需恢复，可执行 powercfg /h on。".to_string());
            } else if !output.trim().is_empty() {
                log(output);
            } else {
                log(format!("✓ {} 完成", it.name));
            }
            continue;
        }
        if it.is_recycle_bin {
            unsafe { empty_recycle_bin(); }
            log("✓ 回收站已清空".to_string());
            continue;
        }
        let before: u64 = it.paths.iter().map(|p| dir_size(p)).sum::<u64>()
            + it.files.iter().map(|f| fs::metadata(f).map(|m| m.len()).unwrap_or(0)).sum::<u64>();
        for p in &it.paths {
            clean_dir(p, &mut errors);
        }
        for f in &it.files {
            if fs::remove_file(f).is_err() { errors += 1; }
        }
        let after: u64 = it.paths.iter().map(|p| dir_size(p)).sum();
        freed += before.saturating_sub(after);
        log(format!("✓ {}：释放 {}", it.name, fmt(before.saturating_sub(after))));
    }
    (freed, errors)
}

fn clean_dir(dir: &str, errors: &mut usize) {
    let p = Path::new(dir);
    if !p.exists() { return; }
    let only_db = p.file_name().map(|n| n.eq_ignore_ascii_case("Explorer")).unwrap_or(false);
    let mut remove_files: Vec<PathBuf> = Vec::new();
    walk_files(p, &mut |f| remove_files.push(f.to_path_buf()));
    for f in remove_files {
        if only_db && !f.extension().map(|e| e.eq_ignore_ascii_case("db")).unwrap_or(false) {
            continue;
        }
        if fs::remove_file(&f).is_err() { *errors += 1; }
    }
    if only_db { return; }
    if let Ok(rd) = fs::read_dir(p) {
        for d in rd.flatten() {
            let _ = fs::remove_dir_all(d.path());
        }
    }
}

#[link(name = "shell32")]
unsafe extern "system" {
    fn SHEmptyRecycleBinW(hwnd: isize, root: *const u16, flags: u32) -> i32;
}

unsafe fn empty_recycle_bin() {
    const SHERB_NOCONFIRMATION: u32 = 0x1;
    const SHERB_NOPROGRESSUI: u32 = 0x2;
    const SHERB_NOSOUND: u32 = 0x4;
    unsafe {
        let _ = SHEmptyRecycleBinW(0, std::ptr::null(), SHERB_NOCONFIRMATION | SHERB_NOPROGRESSUI | SHERB_NOSOUND);
    }
}
