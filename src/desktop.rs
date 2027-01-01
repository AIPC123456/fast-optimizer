//! 桌面个性化：任务栏 / 开始菜单 / 资源管理器 / 外观 / 桌面图标 / 隐私，全部写 HKCU 官方开关，可逆。

use crate::reg::{self, Hive};

const HKCU: Hive = Hive::Hkcu;

#[derive(Clone, Debug)]
pub struct DeskTweak {
    pub id: &'static str,
    pub group: &'static str,
    pub title: &'static str,
    pub desc: &'static str,
    pub path: &'static str,
    pub name: &'static str,
    pub on: &'static str,
    pub off: &'static str,
    pub is_string: bool,
    /// off 为空字符串表示删除该值回到系统默认。
    pub off_delete: bool,
    pub recommend: bool,
    pub need_explorer: bool,
}

/// 桌面开关目录（对齐 V4 DeskTweaks）。
pub fn catalog() -> Vec<DeskTweak> {
    let adv = r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced";
    let personalize = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
    let cdm = r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager";
    let new_start = r"Software\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel";
    let classic = r"Software\Classes\CLSID\{86ca1aa0-34aa-4e8b-a509-50c905bae2a2}\InprocServer32";
    let copilot = r"Software\Policies\Microsoft\Windows\WindowsCopilot";
    vec![
        // 任务栏
        DeskTweak { id: "taskbar.left", group: "任务栏", title: "任务栏图标左对齐", desc: "Win11 改成传统左对齐，习惯老布局的必开。", path: adv, name: "TaskbarAl", on: "0", off: "1", is_string: false, off_delete: false, recommend: true, need_explorer: false },
        DeskTweak { id: "taskbar.search", group: "任务栏", title: "隐藏任务栏搜索框", desc: "搜索框占一大块，隐藏后腾出位置。", path: r"Software\Microsoft\Windows\CurrentVersion\Search", name: "SearchboxTaskbarMode", on: "0", off: "2", is_string: false, off_delete: false, recommend: true, need_explorer: false },
        DeskTweak { id: "taskbar.widgets", group: "任务栏", title: "隐藏「小组件」按钮", desc: "去掉天气小组件入口，少一个后台联网进程。", path: adv, name: "TaskbarDa", on: "0", off: "1", is_string: false, off_delete: false, recommend: true, need_explorer: false },
        DeskTweak { id: "taskbar.chat", group: "任务栏", title: "隐藏「聊天 / 会议」按钮", desc: "不用 Teams 就关掉。", path: adv, name: "TaskbarMn", on: "0", off: "1", is_string: false, off_delete: false, recommend: false, need_explorer: false },
        DeskTweak { id: "taskbar.view", group: "任务栏", title: "隐藏「任务视图」按钮", desc: "Win+Tab 照样能用，只是不占按钮。", path: adv, name: "ShowTaskViewButton", on: "0", off: "1", is_string: false, off_delete: false, recommend: false, need_explorer: false },
        DeskTweak { id: "taskbar.seconds", group: "任务栏", title: "时钟显示秒", desc: "右下角时间精确到秒。", path: adv, name: "ShowSecondsInSystemClock", on: "1", off: "0", is_string: false, off_delete: false, recommend: false, need_explorer: false },
        DeskTweak { id: "taskbar.endtask", group: "任务栏", title: "右键任务栏可「结束任务」", desc: "卡死的窗口不用开任务管理器，右键直接结束。", path: adv, name: "TaskbarEndTask", on: "1", off: "0", is_string: false, off_delete: false, recommend: false, need_explorer: false },
        DeskTweak { id: "taskbar.anim", group: "任务栏", title: "关闭任务栏动画", desc: "老机器上能感觉利索一点。", path: adv, name: "TaskbarAnimations", on: "0", off: "1", is_string: false, off_delete: false, recommend: false, need_explorer: false },
        // 开始菜单
        DeskTweak { id: "start.rec", group: "开始菜单", title: "关闭开始菜单「推荐的项目」", desc: "推荐区经常推推广应用，关掉更清爽。", path: adv, name: "Start_IrisRecommendations", on: "0", off: "1", is_string: false, off_delete: false, recommend: true, need_explorer: false },
        DeskTweak { id: "start.track", group: "开始菜单", title: "不记录最近打开的应用", desc: "减少隐私痕迹，开始菜单更干净。", path: adv, name: "Start_TrackProgs", on: "0", off: "1", is_string: false, off_delete: false, recommend: false, need_explorer: false },
        DeskTweak { id: "start.acct", group: "开始菜单", title: "关闭账户相关通知", desc: "不弹「备份你的文件」之类提示。", path: adv, name: "Start_AccountNotifications", on: "0", off: "1", is_string: false, off_delete: false, recommend: false, need_explorer: false },
        // 资源管理器
        DeskTweak { id: "exp.ext", group: "资源管理器", title: "显示文件扩展名", desc: "看得见 .exe / .pdf，防改后缀的木马。", path: adv, name: "HideFileExt", on: "0", off: "1", is_string: false, off_delete: false, recommend: true, need_explorer: false },
        DeskTweak { id: "exp.hidden", group: "资源管理器", title: "显示隐藏文件", desc: "排查问题、清残留时用得上。", path: adv, name: "Hidden", on: "1", off: "2", is_string: false, off_delete: false, recommend: false, need_explorer: false },
        DeskTweak { id: "exp.superhidden", group: "资源管理器", title: "显示受保护的系统文件", desc: "能看见 bootmgr 这类文件，误删有风险。", path: adv, name: "ShowSuperHidden", on: "1", off: "0", is_string: false, off_delete: false, recommend: false, need_explorer: false },
        DeskTweak { id: "exp.launch", group: "资源管理器", title: "打开资源管理器直接进「此电脑」", desc: "不经过「主页 / 推荐」。", path: adv, name: "LaunchTo", on: "1", off: "2", is_string: false, off_delete: false, recommend: true, need_explorer: false },
        DeskTweak { id: "exp.classicmenu", group: "资源管理器", title: "右键恢复经典菜单", desc: "改完要重启资源管理器，Win11 24H2/25H2 同样有效。", path: classic, name: "", on: "", off: "", is_string: true, off_delete: true, recommend: true, need_explorer: true },
        DeskTweak { id: "exp.fullpath", group: "资源管理器", title: "标题栏显示完整路径", desc: "一眼看出文件到底在哪个目录。", path: adv, name: "FullPath", on: "1", off: "0", is_string: false, off_delete: false, recommend: false, need_explorer: false },
        DeskTweak { id: "exp.clock", group: "资源管理器", title: "资源管理器显示「删除确认」", desc: "防手滑，删除前弹确认。", path: adv, name: "ConfirmFileDelete", on: "1", off: "0", is_string: false, off_delete: false, recommend: false, need_explorer: false },
        // 外观与动效
        DeskTweak { id: "look.dark", group: "外观与动效", title: "应用深色模式", desc: "系统应用、设置界面全部深色。", path: personalize, name: "AppsUseLightTheme", on: "0", off: "1", is_string: false, off_delete: false, recommend: false, need_explorer: false },
        DeskTweak { id: "look.darksys", group: "外观与动效", title: "系统界面深色（任务栏 / 开始）", desc: "和上一项配套开。", path: personalize, name: "SystemUsesLightTheme", on: "0", off: "1", is_string: false, off_delete: false, recommend: false, need_explorer: false },
        DeskTweak { id: "look.trans", group: "外观与动效", title: "开启透明 / 亚克力效果", desc: "Win11 毛玻璃观感，喜欢 TranslucentTB 风格的开这个。", path: personalize, name: "EnableTransparency", on: "1", off: "0", is_string: false, off_delete: false, recommend: false, need_explorer: false },
        DeskTweak { id: "look.animate", group: "外观与动效", title: "关闭窗口最小化动画", desc: "弱机器上切窗口更快。", path: r"Control Panel\Desktop\WindowMetrics", name: "MinAnimate", on: "0", off: "1", is_string: true, off_delete: false, recommend: false, need_explorer: false },
        // 桌面图标
        DeskTweak { id: "icon.pc", group: "桌面图标", title: "桌面显示「此电脑」", desc: "双击直接进磁盘。", path: new_start, name: "{20D04FE0-3AEA-1069-A2D8-08002B30309D}", on: "0", off: "1", is_string: false, off_delete: false, recommend: true, need_explorer: false },
        DeskTweak { id: "icon.bin", group: "桌面图标", title: "桌面显示「回收站」", desc: "清空回收站方便。", path: new_start, name: "{645FF040-5081-101B-9F08-00AA002F954E}", on: "0", off: "1", is_string: false, off_delete: false, recommend: true, need_explorer: false },
        DeskTweak { id: "icon.user", group: "桌面图标", title: "桌面显示「用户文件夹」", desc: "文档、下载的快捷入口。", path: new_start, name: "{59031a47-3f72-44a7-89c5-5595fe6b30ee}", on: "0", off: "1", is_string: false, off_delete: false, recommend: false, need_explorer: false },
        DeskTweak { id: "icon.net", group: "桌面图标", title: "桌面显示「网络」", desc: "局域网、NAS 用户常开。", path: new_start, name: "{F02C1A0D-BE21-4350-88B0-7367FC96EF3C}", on: "0", off: "1", is_string: false, off_delete: false, recommend: false, need_explorer: false },
        DeskTweak { id: "icon.cpl", group: "桌面图标", title: "桌面显示「控制面板」", desc: "老设置入口，修驱动时顺手。", path: new_start, name: "{5399E694-6CE5-4D6C-8FCE-1D8870FDCBA0}", on: "0", off: "1", is_string: false, off_delete: false, recommend: false, need_explorer: false },
        // 干净与隐私
        DeskTweak { id: "clean.tips", group: "干净与隐私", title: "关闭 Windows 提示与建议", desc: "不弹「了解此图片」「试试这个」等推荐。", path: cdm, name: "SubscribedContent-338389Enabled", on: "0", off: "1", is_string: false, off_delete: false, recommend: true, need_explorer: false },
        DeskTweak { id: "clean.settings", group: "干净与隐私", title: "关闭设置页里的推荐内容", desc: "设置首页不再推应用。", path: cdm, name: "SubscribedContent-338393Enabled", on: "0", off: "1", is_string: false, off_delete: false, recommend: false, need_explorer: false },
        DeskTweak { id: "clean.lock", group: "干净与隐私", title: "关闭锁屏「花絮 / 广告」", desc: "锁屏只留壁纸。", path: cdm, name: "RotatingLockScreenOverlayEnabled", on: "0", off: "1", is_string: false, off_delete: false, recommend: false, need_explorer: false },
        DeskTweak { id: "clean.suggest", group: "干净与隐私", title: "关闭开始菜单应用建议", desc: "不自动装推荐应用。", path: cdm, name: "SystemPaneSuggestionsEnabled", on: "0", off: "1", is_string: false, off_delete: false, recommend: false, need_explorer: false },
        DeskTweak { id: "clean.copilot", group: "干净与隐私", title: "关闭 Copilot 按钮", desc: "任务栏/设置里隐藏 Copilot 入口。", path: copilot, name: "TurnOffWindowsCopilot", on: "1", off: "0", is_string: false, off_delete: false, recommend: false, need_explorer: false },
        DeskTweak { id: "clean.gamebar", group: "干净与隐私", title: "关闭「使用游戏栏录制」提示", desc: "玩游戏不弹录制提示条。", path: r"Software\Microsoft\GameBar", name: "ShowStartupPanel", on: "0", off: "1", is_string: false, off_delete: false, recommend: false, need_explorer: false },
    ]
}

pub fn is_on(t: &DeskTweak) -> bool {
    let current = if t.is_string {
        reg::get_string(HKCU, t.path, t.name).unwrap_or_default()
    } else {
        reg::get_dword(HKCU, t.path, t.name).map(|v| v.to_string()).unwrap_or_default()
    };
    current == t.on
}

pub fn set(t: &DeskTweak, on: bool) -> bool {
    let val = if on { t.on } else { t.off };
    if !on && t.off_delete {
        return reg::delete_value(HKCU, t.path, t.name);
    }
    if t.is_string {
        reg::set_string(HKCU, t.path, t.name, val)
    } else if let Ok(num) = val.parse::<u32>() {
        reg::set_dword(HKCU, t.path, t.name, num)
    } else {
        false
    }
}

/// 一键推荐：打开所有推荐项，返回变更条数与日志。
pub fn apply_recommended() -> (usize, Vec<String>) {
    let mut changed = 0usize;
    let mut log = Vec::new();
    for t in catalog().into_iter().filter(|t| t.recommend) {
        if !is_on(&t) {
            set(&t, true);
            changed += 1;
        }
        log.push(format!("✓ {}", t.title));
    }
    (changed, log)
}

/// 恢复 Windows 默认：把每项关值写回。
pub fn restore_defaults() -> Vec<String> {
    let mut log = Vec::new();
    for t in catalog() {
        set(&t, false);
        log.push(format!("· 已还原 {}", t.title));
    }
    log
}

/// 重启资源管理器使改动生效（桌面闪一下，不丢文件）。
pub fn restart_explorer() {
    reg::run_cmd("taskkill", &["/f", "/im", "explorer.exe"]);
    std::thread::sleep(std::time::Duration::from_millis(900));
    reg::spawn("explorer.exe", &[]);
}
