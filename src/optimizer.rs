//! 系统优化：全部为可还原的本机注册表/策略开关，写入注册表后重启依然生效。

use crate::reg::{self, Hive};

#[derive(Clone, Copy, Debug)]
pub enum Check {
    DwordZero(Hive, &'static str, &'static str),
    DwordOne(Hive, &'static str, &'static str),
    /// 服务 Start == 4（禁用）
    DwordFour(Hive, &'static str, &'static str),
    /// 兼容 REG_SZ / REG_DWORD，值归一为 "0"
    DwordOrStringZero(Hive, &'static str, &'static str),
    /// 子键存在（用于经典右键菜单等按键存在判定的项）
    KeyExists(Hive, &'static str),
    StringContains(Hive, &'static str, &'static str, &'static str),
    AlwaysFalse,
}

impl Check {
    pub fn applied(&self) -> bool {
        match self {
            Check::DwordZero(h, p, n) => reg::get_dword(*h, p, n) == Some(0),
            Check::DwordOne(h, p, n) => reg::get_dword(*h, p, n) == Some(1),
            Check::DwordFour(h, p, n) => reg::get_dword(*h, p, n) == Some(4),
            Check::DwordOrStringZero(h, p, n) => {
                reg::get_string_or_dword(*h, p, n).map(|s| s.trim() == "0").unwrap_or(false)
            }
            Check::KeyExists(h, p) => reg::key_exists(*h, p),
            Check::StringContains(h, p, n, sub) => {
                reg::get_string(*h, p, n).map(|s| s.contains(sub)).unwrap_or(false)
            }
            Check::AlwaysFalse => false,
        }
    }
}

#[derive(Clone, Debug)]
pub enum Step {
    SetDword(Hive, &'static str, &'static str, u32),
    SetString(Hive, &'static str, &'static str, &'static str),
    DeleteValue(Hive, &'static str, &'static str),
    DeleteKey(Hive, &'static str),
    Cmd(&'static str, &'static [&'static str]),
}

impl Step {
    /// 返回失败原因；None 表示成功。
    fn run(&self) -> Option<String> {
        match self {
            Step::SetDword(h, p, n, v) => {
                if reg::set_dword(*h, p, n, *v) { None } else { Some(format!("写入 DWORD 失败：{n}")) }
            }
            Step::SetString(h, p, n, v) => {
                if reg::set_string(*h, p, n, v) { None } else { Some(format!("写入字符串失败：{n}")) }
            }
            Step::DeleteValue(h, p, n) => {
                if reg::delete_value(*h, p, n) { None } else { Some(format!("删除值失败：{n}")) }
            }
            Step::DeleteKey(h, k) => {
                if reg::delete_key_tree(*h, k) { None } else { Some(format!("删除键失败：{k}")) }
            }
            Step::Cmd(exe, args) => {
                let out = reg::run_cmd(exe, args);
                if out.starts_with("ERR") { Some(out) } else { None }
            }
        }
    }
}

#[derive(Clone, Debug)]
pub struct Tweak {
    pub id: &'static str,
    pub group: &'static str,
    pub name: &'static str,
    pub desc: &'static str,
    pub need_reboot: bool,
    pub check: Check,
    apply: Vec<Step>,
    revert: Vec<Step>,
}

impl Tweak {
    /// 应用，返回失败原因列表（空 = 全部成功）。
    pub fn apply(&self) -> Vec<String> {
        self.apply.iter().filter_map(|s| s.run()).collect()
    }
    /// 还原，返回失败原因列表（空 = 全部成功）。
    pub fn revert(&self) -> Vec<String> {
        self.revert.iter().filter_map(|s| s.run()).collect()
    }
}

const HKCU: Hive = Hive::Hkcu;
const HKLM: Hive = Hive::Hklm;

pub fn build() -> Vec<Tweak> {
    let mut t = Vec::new();
    let mut add = |id, group, name, desc, reboot, check, apply: Vec<Step>, revert: Vec<Step>| {
        t.push(Tweak { id, group, name, desc, need_reboot: reboot, check, apply, revert });
    };

    // 隐私与安全
    add("telemetry", "隐私与安全", "关闭诊断遥测（数据上传）",
        "禁用 DiagTrack 服务 + 策略 AllowTelemetry=0，不再向微软上传使用数据", false,
        Check::DwordZero(HKLM, r"SOFTWARE\Policies\Microsoft\Windows\DataCollection", "AllowTelemetry"),
        vec![
            Step::SetDword(HKLM, r"SOFTWARE\Policies\Microsoft\Windows\DataCollection", "AllowTelemetry", 0),
            Step::Cmd("sc.exe", &["config", "DiagTrack", "start=", "disabled"]),
            Step::Cmd("sc.exe", &["stop", "DiagTrack"]),
        ],
        vec![
            Step::DeleteValue(HKLM, r"SOFTWARE\Policies\Microsoft\Windows\DataCollection", "AllowTelemetry"),
            Step::Cmd("sc.exe", &["config", "DiagTrack", "start=", "auto"]),
            Step::Cmd("sc.exe", &["start", "DiagTrack"]),
        ]);

    add("adid", "隐私与安全", "关闭广告 ID 与应用跟踪",
        "关闭“允许应用使用广告 ID”和“允许应用跟踪启动”", false,
        Check::DwordZero(HKCU, r"SOFTWARE\Microsoft\Windows\CurrentVersion\AdvertisingInfo", "Enabled"),
        vec![
            Step::SetDword(HKCU, r"SOFTWARE\Microsoft\Windows\CurrentVersion\AdvertisingInfo", "Enabled", 0),
            Step::SetDword(HKCU, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "Start_TrackApps", 0),
        ],
        vec![
            Step::SetDword(HKCU, r"SOFTWARE\Microsoft\Windows\CurrentVersion\AdvertisingInfo", "Enabled", 1),
            Step::SetDword(HKCU, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "Start_TrackApps", 1),
        ]);

    add("activity", "隐私与安全", "关闭活动历史记录",
        "不在本机保存、也不向微软上传活动历史", false,
        Check::DwordZero(HKLM, r"SOFTWARE\Policies\Microsoft\Windows\System", "EnableActivityFeed"),
        vec![
            Step::SetDword(HKLM, r"SOFTWARE\Policies\Microsoft\Windows\System", "EnableActivityFeed", 0),
            Step::SetDword(HKLM, r"SOFTWARE\Policies\Microsoft\Windows\System", "PublishUserActivities", 0),
            Step::SetDword(HKLM, r"SOFTWARE\Policies\Microsoft\Windows\System", "UploadUserActivities", 0),
        ],
        vec![
            Step::DeleteValue(HKLM, r"SOFTWARE\Policies\Microsoft\Windows\System", "EnableActivityFeed"),
            Step::DeleteValue(HKLM, r"SOFTWARE\Policies\Microsoft\Windows\System", "PublishUserActivities"),
            Step::DeleteValue(HKLM, r"SOFTWARE\Policies\Microsoft\Windows\System", "UploadUserActivities"),
        ]);

    // 广告与推荐
    add("startads", "广告与推荐", "关闭开始菜单推荐与建议",
        "关闭“偶尔显示建议”“推荐应用”等推广内容", false,
        Check::DwordZero(HKCU, r"SOFTWARE\Microsoft\Windows\CurrentVersion\ContentDeliveryManager", "SubscribedContent-338388Enabled"),
        vec![
            Step::SetDword(HKCU, r"SOFTWARE\Microsoft\Windows\CurrentVersion\ContentDeliveryManager", "SubscribedContent-338388Enabled", 0),
            Step::SetDword(HKCU, r"SOFTWARE\Microsoft\Windows\CurrentVersion\ContentDeliveryManager", "SubscribedContent-338389Enabled", 0),
            Step::SetDword(HKCU, r"SOFTWARE\Microsoft\Windows\CurrentVersion\ContentDeliveryManager", "SystemPaneSuggestionsEnabled", 0),
            Step::SetDword(HKCU, r"SOFTWARE\Microsoft\Windows\CurrentVersion\ContentDeliveryManager", "SilentInstalledAppsEnabled", 0),
        ],
        vec![
            Step::SetDword(HKCU, r"SOFTWARE\Microsoft\Windows\CurrentVersion\ContentDeliveryManager", "SubscribedContent-338388Enabled", 1),
            Step::SetDword(HKCU, r"SOFTWARE\Microsoft\Windows\CurrentVersion\ContentDeliveryManager", "SubscribedContent-338389Enabled", 1),
            Step::SetDword(HKCU, r"SOFTWARE\Microsoft\Windows\CurrentVersion\ContentDeliveryManager", "SystemPaneSuggestionsEnabled", 1),
        ]);

    add("lockads", "广告与推荐", "关闭锁屏花絮与广告",
        "锁屏只显示壁纸，不显示每日一图推广与提示", false,
        Check::DwordZero(HKCU, r"SOFTWARE\Microsoft\Windows\CurrentVersion\ContentDeliveryManager", "RotatingLockScreenOverlayEnabled"),
        vec![
            Step::SetDword(HKCU, r"SOFTWARE\Microsoft\Windows\CurrentVersion\ContentDeliveryManager", "RotatingLockScreenOverlayEnabled", 0),
            Step::SetDword(HKCU, r"SOFTWARE\Microsoft\Windows\CurrentVersion\ContentDeliveryManager", "SubscribedContent-338387Enabled", 0),
        ],
        vec![
            Step::SetDword(HKCU, r"SOFTWARE\Microsoft\Windows\CurrentVersion\ContentDeliveryManager", "RotatingLockScreenOverlayEnabled", 1),
            Step::SetDword(HKCU, r"SOFTWARE\Microsoft\Windows\CurrentVersion\ContentDeliveryManager", "SubscribedContent-338387Enabled", 1),
        ]);

    add("explorerads", "广告与推荐", "关闭资源管理器广告",
        "去掉文件资源管理器顶部的同步提供商通知广告", false,
        Check::DwordZero(HKCU, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "ShowSyncProviderNotifications"),
        vec![Step::SetDword(HKCU, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "ShowSyncProviderNotifications", 0)],
        vec![Step::SetDword(HKCU, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "ShowSyncProviderNotifications", 1)]);

    // 性能与体验
    add("hibernate", "性能与体验", "关闭休眠并删除休眠文件",
        "释放与内存等大的 hiberfil.sys；快速启动也随之关闭", false,
        Check::AlwaysFalse,
        vec![Step::Cmd("powercfg.exe", &["-h", "off"])],
        vec![Step::Cmd("powercfg.exe", &["-h", "on"])]);

    add("anim", "性能与体验", "关闭窗口动画与淡入淡出",
        "窗口最小化/最大化动画关闭，操作响应更干脆", false,
        Check::DwordOrStringZero(HKCU, r"Control Panel\Desktop\WindowMetrics", "MinAnimate"),
        vec![Step::SetString(HKCU, r"Control Panel\Desktop\WindowMetrics", "MinAnimate", "0")],
        vec![Step::SetString(HKCU, r"Control Panel\Desktop\WindowMetrics", "MinAnimate", "1")]);

    add("startupdelay", "性能与体验", "取消开机启动延迟",
        "去掉资源管理器启动后 10 秒的应用启动延迟", false,
        Check::DwordZero(HKCU, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Serialize", "StartupDelayInMSec"),
        vec![Step::SetDword(HKCU, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Serialize", "StartupDelayInMSec", 0)],
        vec![Step::DeleteValue(HKCU, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Serialize", "StartupDelayInMSec")]);

    add("powerhigh", "性能与体验", "电源计划切换为高性能",
        "插电笔记本建议开启；电池续航会下降", false,
        Check::AlwaysFalse,
        vec![Step::Cmd("powercfg.exe", &["/setactive", "SCHEME_MIN"])],
        vec![Step::Cmd("powercfg.exe", &["/setactive", "SCHEME_BALANCED"])]);

    add("widgets", "性能与体验", "关闭任务栏小组件（资讯广告）",
        "任务栏去掉天气/资讯按钮，减少后台流量", false,
        Check::DwordZero(HKCU, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "TaskbarDa"),
        vec![Step::SetDword(HKCU, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "TaskbarDa", 0)],
        vec![Step::SetDword(HKCU, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "TaskbarDa", 1)]);

    add("bingsearch", "性能与体验", "关闭开始菜单 Bing 网页搜索",
        "搜索只查本机文件与程序，不再联网拉网页结果", false,
        Check::DwordOne(HKCU, r"SOFTWARE\Policies\Microsoft\Windows\Explorer", "DisableSearchBoxSuggestions"),
        vec![Step::SetDword(HKCU, r"SOFTWARE\Policies\Microsoft\Windows\Explorer", "DisableSearchBoxSuggestions", 1)],
        vec![Step::DeleteValue(HKCU, r"SOFTWARE\Policies\Microsoft\Windows\Explorer", "DisableSearchBoxSuggestions")]);

    add("mouseaccel", "性能与体验", "关闭鼠标加速（设计更精准）",
        "关闭“提高指针精确度”，画线/CAD 点选更准", false,
        Check::DwordOrStringZero(HKCU, r"Control Panel\Mouse", "MouseSpeed"),
        vec![
            Step::SetString(HKCU, r"Control Panel\Mouse", "MouseSpeed", "0"),
            Step::SetString(HKCU, r"Control Panel\Mouse", "MouseThreshold1", "0"),
            Step::SetString(HKCU, r"Control Panel\Mouse", "MouseThreshold2", "0"),
        ],
        vec![
            Step::SetString(HKCU, r"Control Panel\Mouse", "MouseSpeed", "1"),
            Step::SetString(HKCU, r"Control Panel\Mouse", "MouseThreshold1", "6"),
            Step::SetString(HKCU, r"Control Panel\Mouse", "MouseThreshold2", "10"),
        ]);

    // 桌面与资源管理器
    add("ext", "桌面与资源管理器", "显示文件扩展名",
        "资源管理器显示 .exe/.dwg 等后缀，避免误点伪装文件", false,
        Check::DwordZero(HKCU, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "HideFileExt"),
        vec![Step::SetDword(HKCU, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "HideFileExt", 0)],
        vec![Step::SetDword(HKCU, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "HideFileExt", 1)]);

    add("autoplay", "桌面与资源管理器", "关闭所有驱动器自动播放",
        "插入 U 盘/光盘不再自动弹窗运行，防 U 盘病毒", false,
        Check::DwordOne(HKCU, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\AutoplayHandlers", "DisableAutoplay"),
        vec![Step::SetDword(HKCU, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\AutoplayHandlers", "DisableAutoplay", 1)],
        vec![Step::SetDword(HKCU, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\AutoplayHandlers", "DisableAutoplay", 0)]);

    add("explorerto", "桌面与资源管理器", "资源管理器默认打开“此电脑”",
        "Win+E 直接看盘符，不再先跳主页推荐", false,
        Check::DwordOne(HKCU, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "LaunchTo"),
        vec![Step::SetDword(HKCU, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "LaunchTo", 1)],
        vec![Step::SetDword(HKCU, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "LaunchTo", 2)]);

    add("recent", "桌面与资源管理器", "关闭“最近使用”与“常用文件夹”",
        "快速访问不再记录开过哪些图，少扫盘更清爽", false,
        Check::DwordZero(HKCU, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "Start_TrackDocs"),
        vec![
            Step::SetDword(HKCU, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "Start_TrackDocs", 0),
            Step::SetDword(HKCU, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "ShowRecent", 0),
            Step::SetDword(HKCU, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "ShowFrequent", 0),
        ],
        vec![
            Step::SetDword(HKCU, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "Start_TrackDocs", 1),
            Step::SetDword(HKCU, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "ShowRecent", 1),
            Step::SetDword(HKCU, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "ShowFrequent", 1),
        ]);

    add("classicmenu", "桌面与资源管理器", "恢复 Win10 经典右键菜单",
        "右键直接看到复制/剪切/发送到/属性，CAD 操作少点两下", false,
        Check::KeyExists(HKCU, r"Software\Classes\CLSID\{86ca1aa0-34aa-4e8b-a509-50c905bae2a2}"),
        vec![Step::SetString(HKCU, r"Software\Classes\CLSID\{86ca1aa0-34aa-4e8b-a509-50c905bae2a2}\InprocServer32", "", "")],
        vec![Step::DeleteKey(HKCU, r"Software\Classes\CLSID\{86ca1aa0-34aa-4e8b-a509-50c905bae2a2}")]);

    // 后台与内存
    add("sysmain", "后台与内存", "关闭 SysMain（超级预读）",
        "SSD 上收益很小，却常驻内存并频繁读写磁盘", false,
        Check::DwordFour(HKLM, r"SYSTEM\CurrentControlSet\Services\SysMain", "Start"),
        vec![
            Step::SetDword(HKLM, r"SYSTEM\CurrentControlSet\Services\SysMain", "Start", 4),
            Step::Cmd("sc.exe", &["stop", "SysMain"]),
        ],
        vec![Step::SetDword(HKLM, r"SYSTEM\CurrentControlSet\Services\SysMain", "Start", 2)]);

    add("wsearch", "后台与内存", "关闭 Windows Search 索引",
        "省 100-300MB 内存与磁盘索引占用；开始菜单搜索会变慢", false,
        Check::DwordFour(HKLM, r"SYSTEM\CurrentControlSet\Services\WSearch", "Start"),
        vec![
            Step::SetDword(HKLM, r"SYSTEM\CurrentControlSet\Services\WSearch", "Start", 4),
            Step::Cmd("sc.exe", &["stop", "WSearch"]),
        ],
        vec![Step::SetDword(HKLM, r"SYSTEM\CurrentControlSet\Services\WSearch", "Start", 2)]);

    add("remote", "后台与内存", "关闭远程注册表与次要登录",
        "RemoteRegistry + seclogon 停用，减少后台服务与攻击面", false,
        Check::DwordFour(HKLM, r"SYSTEM\CurrentControlSet\Services\RemoteRegistry", "Start"),
        vec![
            Step::SetDword(HKLM, r"SYSTEM\CurrentControlSet\Services\RemoteRegistry", "Start", 4),
            Step::SetDword(HKLM, r"SYSTEM\CurrentControlSet\Services\seclogon", "Start", 4),
        ],
        vec![
            Step::SetDword(HKLM, r"SYSTEM\CurrentControlSet\Services\RemoteRegistry", "Start", 3),
            Step::SetDword(HKLM, r"SYSTEM\CurrentControlSet\Services\seclogon", "Start", 3),
        ]);

    add("fastboot", "后台与内存", "关闭快速启动",
        "避免关机后仍占 hiberfil，双系统/更新后异常也少很多", false,
        Check::DwordZero(HKLM, r"SYSTEM\CurrentControlSet\Control\Session Manager\Power", "HiberbootEnabled"),
        vec![Step::SetDword(HKLM, r"SYSTEM\CurrentControlSet\Control\Session Manager\Power", "HiberbootEnabled", 0)],
        vec![Step::SetDword(HKLM, r"SYSTEM\CurrentControlSet\Control\Session Manager\Power", "HiberbootEnabled", 1)]);

    add("toast", "后台与内存", "关闭系统通知横幅",
        "不再弹更新、推荐、Xbox 等横幅，专注画图与训练", false,
        Check::DwordZero(HKCU, r"SOFTWARE\Microsoft\Windows\CurrentVersion\PushNotifications", "ToastEnabled"),
        vec![Step::SetDword(HKCU, r"SOFTWARE\Microsoft\Windows\CurrentVersion\PushNotifications", "ToastEnabled", 0)],
        vec![Step::SetDword(HKCU, r"SOFTWARE\Microsoft\Windows\CurrentVersion\PushNotifications", "ToastEnabled", 1)]);

    // 游戏
    add("gamebar", "游戏与 Xbox", "关闭 Game Bar（Win+G）",
        "关闭游戏栏浮层与其后台驻留，省内存、避免误触", false,
        Check::DwordZero(HKCU, r"SOFTWARE\Microsoft\Windows\CurrentVersion\GameDVR", "AppCaptureEnabled"),
        vec![
            Step::SetDword(HKCU, r"SOFTWARE\Microsoft\Windows\CurrentVersion\GameDVR", "AppCaptureEnabled", 0),
            Step::SetDword(HKCU, r"SOFTWARE\Microsoft\Windows\CurrentVersion\GameDVR", "GameDVR_Enabled", 0),
            Step::SetDword(HKCU, r"System\GameConfigStore", "GameDVR_Enabled", 0),
            Step::SetDword(HKLM, r"SOFTWARE\Policies\Microsoft\Windows\GameDVR", "AllowGameDVR", 0),
        ],
        vec![
            Step::SetDword(HKCU, r"SOFTWARE\Microsoft\Windows\CurrentVersion\GameDVR", "AppCaptureEnabled", 1),
            Step::SetDword(HKCU, r"SOFTWARE\Microsoft\Windows\CurrentVersion\GameDVR", "GameDVR_Enabled", 1),
            Step::SetDword(HKCU, r"System\GameConfigStore", "GameDVR_Enabled", 1),
            Step::DeleteValue(HKLM, r"SOFTWARE\Policies\Microsoft\Windows\GameDVR", "AllowGameDVR"),
        ]);

    add("storagesense", "性能与体验", "开启存储感知（每日自动清垃圾）",
        "自动清临时文件、回收站、下载残留，避免 C 盘越用越满", false,
        Check::DwordOne(HKCU, r"Software\Microsoft\Windows\CurrentVersion\StorageSense\Parameters\StoragePolicy", "01"),
        vec![
            Step::SetDword(HKCU, r"Software\Microsoft\Windows\CurrentVersion\StorageSense\Parameters\StoragePolicy", "01", 1),
            Step::SetDword(HKCU, r"Software\Microsoft\Windows\CurrentVersion\StorageSense\Parameters\StoragePolicy", "04", 1),
            Step::SetDword(HKCU, r"Software\Microsoft\Windows\CurrentVersion\StorageSense\Parameters\StoragePolicy", "08", 1),
            Step::SetDword(HKCU, r"Software\Microsoft\Windows\CurrentVersion\StorageSense\Parameters\StoragePolicy", "32", 1),
            Step::SetDword(HKCU, r"Software\Microsoft\Windows\CurrentVersion\StorageSense\Parameters\StoragePolicy", "2048", 1),
        ],
        vec![
            Step::DeleteValue(HKCU, r"Software\Microsoft\Windows\CurrentVersion\StorageSense\Parameters\StoragePolicy", "01"),
            Step::DeleteValue(HKCU, r"Software\Microsoft\Windows\CurrentVersion\StorageSense\Parameters\StoragePolicy", "04"),
            Step::DeleteValue(HKCU, r"Software\Microsoft\Windows\CurrentVersion\StorageSense\Parameters\StoragePolicy", "08"),
            Step::DeleteValue(HKCU, r"Software\Microsoft\Windows\CurrentVersion\StorageSense\Parameters\StoragePolicy", "32"),
            Step::DeleteValue(HKCU, r"Software\Microsoft\Windows\CurrentVersion\StorageSense\Parameters\StoragePolicy", "2048"),
        ]);

    // ---------- 以下项参考 Raphire/Win11Debloat、Thominho/windows-privacy-debloat 等开源项目的公开注册表清单整理 ----------

    // 隐私与安全（补充）
    add("tailored", "隐私与安全", "关闭诊断数据定向体验与程序跟踪",
        "不再用诊断数据做个性化推荐，不再跟踪程序启动顺序", false,
        Check::DwordZero(HKCU, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Privacy", "TailoredExperiencesWithDiagnosticDataEnabled"),
        vec![
            Step::SetDword(HKCU, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Privacy", "TailoredExperiencesWithDiagnosticDataEnabled", 0),
            Step::SetDword(HKCU, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "Start_TrackProgs", 0),
        ],
        vec![
            Step::SetDword(HKCU, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Privacy", "TailoredExperiencesWithDiagnosticDataEnabled", 1),
            Step::SetDword(HKCU, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "Start_TrackProgs", 1),
        ]);

    add("inputcollect", "隐私与安全", "关闭输入 / 手写 / 语音采集",
        "停止收集打字习惯、手写样本与在线语音识别数据用于“改进输入”", false,
        Check::DwordOne(HKCU, r"SOFTWARE\Microsoft\InputPersonalization", "RestrictImplicitTextCollection"),
        vec![
            Step::SetDword(HKCU, r"SOFTWARE\Microsoft\InputPersonalization", "RestrictImplicitTextCollection", 1),
            Step::SetDword(HKCU, r"SOFTWARE\Microsoft\InputPersonalization", "RestrictImplicitInkCollection", 1),
            Step::SetDword(HKCU, r"SOFTWARE\Microsoft\InputPersonalization\TrainedDataStore", "HarvestContacts", 0),
            Step::SetDword(HKCU, r"SOFTWARE\Microsoft\Speech_OneCore\Settings\OnlineSpeechPrivacy", "HasAccepted", 0),
        ],
        vec![
            Step::DeleteValue(HKCU, r"SOFTWARE\Microsoft\InputPersonalization", "RestrictImplicitTextCollection"),
            Step::DeleteValue(HKCU, r"SOFTWARE\Microsoft\InputPersonalization", "RestrictImplicitInkCollection"),
            Step::DeleteValue(HKCU, r"SOFTWARE\Microsoft\InputPersonalization\TrainedDataStore", "HarvestContacts"),
            Step::DeleteValue(HKCU, r"SOFTWARE\Microsoft\Speech_OneCore\Settings\OnlineSpeechPrivacy", "HasAccepted"),
        ]);

    add("airecall", "隐私与安全", "关闭 AI 采集（Recall / Click to Do）",
        "禁止 Recall 屏幕快照与点击即做采集，即便后续硬件升级也不会自动开启", false,
        Check::DwordOne(HKLM, r"SOFTWARE\Policies\Microsoft\Windows\WindowsAI", "DisableClickToDo"),
        vec![
            Step::SetDword(HKLM, r"SOFTWARE\Policies\Microsoft\Windows\WindowsAI", "AllowRecallEnablement", 0),
            Step::SetDword(HKLM, r"SOFTWARE\Policies\Microsoft\Windows\WindowsAI", "DisableClickToDo", 1),
        ],
        vec![
            Step::DeleteValue(HKLM, r"SOFTWARE\Policies\Microsoft\Windows\WindowsAI", "AllowRecallEnablement"),
            Step::DeleteValue(HKLM, r"SOFTWARE\Policies\Microsoft\Windows\WindowsAI", "DisableClickToDo"),
        ]);

    // 广告与推荐（补充）
    add("promoapps", "广告与推荐", "关闭预装 / OEM 推广应用自动安装",
        "阻止系统静默安装推广游戏、试用软件与 OEM 自带助手类应用", false,
        Check::DwordZero(HKCU, r"SOFTWARE\Microsoft\Windows\CurrentVersion\ContentDeliveryManager", "PreInstalledAppsEnabled"),
        vec![
            Step::SetDword(HKCU, r"SOFTWARE\Microsoft\Windows\CurrentVersion\ContentDeliveryManager", "PreInstalledAppsEnabled", 0),
            Step::SetDword(HKCU, r"SOFTWARE\Microsoft\Windows\CurrentVersion\ContentDeliveryManager", "OemPreInstalledAppsEnabled", 0),
            Step::SetDword(HKCU, r"SOFTWARE\Microsoft\Windows\CurrentVersion\ContentDeliveryManager", "ContentDeliveryAllowed", 0),
            Step::SetDword(HKCU, r"SOFTWARE\Microsoft\Windows\CurrentVersion\ContentDeliveryManager", "FeatureManagementEnabled", 0),
            Step::SetDword(HKCU, r"SOFTWARE\Microsoft\Windows\CurrentVersion\ContentDeliveryManager", "SubscribedContent-310093Enabled", 0),
            Step::SetDword(HKCU, r"SOFTWARE\Microsoft\Windows\CurrentVersion\ContentDeliveryManager", "SubscribedContent-338393Enabled", 0),
            Step::SetDword(HKCU, r"SOFTWARE\Microsoft\Windows\CurrentVersion\ContentDeliveryManager", "SubscribedContent-353694Enabled", 0),
            Step::SetDword(HKLM, r"SOFTWARE\Policies\Microsoft\Windows\CloudContent", "DisableWindowsConsumerFeatures", 1),
            Step::SetDword(HKLM, r"SOFTWARE\Policies\Microsoft\Windows\CloudContent", "DisableSoftLanding", 1),
            Step::SetDword(HKLM, r"SOFTWARE\Policies\Microsoft\Windows\CloudContent", "DisableCloudOptimizedContent", 1),
        ],
        vec![
            Step::SetDword(HKCU, r"SOFTWARE\Microsoft\Windows\CurrentVersion\ContentDeliveryManager", "PreInstalledAppsEnabled", 1),
            Step::SetDword(HKCU, r"SOFTWARE\Microsoft\Windows\CurrentVersion\ContentDeliveryManager", "OemPreInstalledAppsEnabled", 1),
            Step::SetDword(HKCU, r"SOFTWARE\Microsoft\Windows\CurrentVersion\ContentDeliveryManager", "ContentDeliveryAllowed", 1),
            Step::SetDword(HKCU, r"SOFTWARE\Microsoft\Windows\CurrentVersion\ContentDeliveryManager", "FeatureManagementEnabled", 1),
            Step::DeleteValue(HKCU, r"SOFTWARE\Microsoft\Windows\CurrentVersion\ContentDeliveryManager", "SubscribedContent-310093Enabled"),
            Step::DeleteValue(HKCU, r"SOFTWARE\Microsoft\Windows\CurrentVersion\ContentDeliveryManager", "SubscribedContent-338393Enabled"),
            Step::DeleteValue(HKCU, r"SOFTWARE\Microsoft\Windows\CurrentVersion\ContentDeliveryManager", "SubscribedContent-353694Enabled"),
            Step::DeleteValue(HKLM, r"SOFTWARE\Policies\Microsoft\Windows\CloudContent", "DisableWindowsConsumerFeatures"),
            Step::DeleteValue(HKLM, r"SOFTWARE\Policies\Microsoft\Windows\CloudContent", "DisableSoftLanding"),
            Step::DeleteValue(HKLM, r"SOFTWARE\Policies\Microsoft\Windows\CloudContent", "DisableCloudOptimizedContent"),
        ]);

    // 性能与体验（补充）
    add("transparency", "性能与体验", "关闭窗口透明度（省资源、文字更清晰）",
        "关掉任务栏 / 窗口半透明毛玻璃效果，老设备更流畅，文字对比更清楚", false,
        Check::DwordZero(HKCU, r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize", "EnableTransparency"),
        vec![Step::SetDword(HKCU, r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize", "EnableTransparency", 0)],
        vec![Step::SetDword(HKCU, r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize", "EnableTransparency", 1)]);

    add("explorerpreload", "性能与体验", "关闭资源管理器预加载（省内存）",
        "资源管理器未打开时不再后台预加载，减少常驻内存；首次打开略慢", false,
        Check::DwordZero(HKCU, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "ShouldPrelaunchFileExplorer"),
        vec![Step::SetDword(HKCU, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "ShouldPrelaunchFileExplorer", 0)],
        vec![Step::DeleteValue(HKCU, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "ShouldPrelaunchFileExplorer")]);

    add("spotlight", "性能与体验", "关闭桌面 Spotlight 轮换壁纸",
        "桌面不再自动轮换每日一图并推送“了解此图”推广", false,
        Check::DwordOne(HKCU, r"Software\Policies\Microsoft\Windows\CloudContent", "DisableSpotlightCollectionOnDesktop"),
        vec![Step::SetDword(HKCU, r"Software\Policies\Microsoft\Windows\CloudContent", "DisableSpotlightCollectionOnDesktop", 1)],
        vec![Step::DeleteValue(HKCU, r"Software\Policies\Microsoft\Windows\CloudContent", "DisableSpotlightCollectionOnDesktop")]);

    // AI 助手
    add("copilot", "AI 助手", "关闭 Copilot 助手与任务栏按钮",
        "隐藏任务栏 Copilot 按钮，停用 Copilot 策略与引导提示（不卸载系统组件）", false,
        Check::DwordOne(HKLM, r"SOFTWARE\Policies\Microsoft\Windows\WindowsCopilot", "TurnOffWindowsCopilot"),
        vec![
            Step::SetDword(HKCU, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "ShowCopilotButton", 0),
            Step::SetDword(HKCU, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "CopilotPWAPin", 0),
            Step::SetDword(HKCU, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "TaskbarCompanion", 0),
            Step::SetDword(HKCU, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "ShowCopilotNudges", 0),
            Step::SetDword(HKCU, r"SOFTWARE\Policies\Microsoft\Windows\WindowsCopilot", "TurnOffWindowsCopilot", 1),
            Step::SetDword(HKLM, r"SOFTWARE\Policies\Microsoft\Windows\WindowsCopilot", "TurnOffWindowsCopilot", 1),
        ],
        vec![
            Step::DeleteValue(HKCU, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "ShowCopilotButton"),
            Step::DeleteValue(HKCU, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "CopilotPWAPin"),
            Step::DeleteValue(HKCU, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "TaskbarCompanion"),
            Step::DeleteValue(HKCU, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "ShowCopilotNudges"),
            Step::DeleteValue(HKCU, r"SOFTWARE\Policies\Microsoft\Windows\WindowsCopilot", "TurnOffWindowsCopilot"),
            Step::DeleteValue(HKLM, r"SOFTWARE\Policies\Microsoft\Windows\WindowsCopilot", "TurnOffWindowsCopilot"),
        ]);

    // 后台与内存（补充）
    add("bgapps", "后台与内存", "关闭 Store 应用后台运行",
        "微软商店应用不再后台驻留收消息 / 同步；传统桌面程序不受影响，部分应用通知可能延迟", false,
        Check::DwordOne(HKCU, r"SOFTWARE\Microsoft\Windows\CurrentVersion\BackgroundAccessApplications", "GlobalUserDisabled"),
        vec![
            Step::SetDword(HKCU, r"SOFTWARE\Microsoft\Windows\CurrentVersion\BackgroundAccessApplications", "GlobalUserDisabled", 1),
            Step::SetDword(HKCU, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Search", "BackgroundAppGlobalToggle", 0),
        ],
        vec![
            Step::SetDword(HKCU, r"SOFTWARE\Microsoft\Windows\CurrentVersion\BackgroundAccessApplications", "GlobalUserDisabled", 0),
            Step::SetDword(HKCU, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Search", "BackgroundAppGlobalToggle", 1),
        ]);

    t
}
