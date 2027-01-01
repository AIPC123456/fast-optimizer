//! 常用软件商店：分类目录 + winget 一键安装 / 官网直达，不夹带捆绑包。

use crate::reg;

#[derive(Clone, Debug)]
pub struct App {
    pub name: &'static str,
    pub category: &'static str,
    pub winget: Option<&'static str>,
    pub url: &'static str,
    pub note: &'static str,
}

/// 全量软件目录（对齐 V4 AppStore，18 类）。
pub fn catalog() -> Vec<App> {
    vec![
        // 办公沟通
        App { name: "微信", category: "办公沟通", winget: Some("Tencent.WeChat"), url: "https://pc.weixin.qq.com/", note: "" },
        App { name: "QQ", category: "办公沟通", winget: Some("Tencent.QQ.NT"), url: "https://im.qq.com/pcqq/", note: "" },
        App { name: "企业微信", category: "办公沟通", winget: Some("Tencent.WeCom"), url: "https://work.weixin.qq.com/#indexDownload", note: "" },
        App { name: "钉钉", category: "办公沟通", winget: Some("Alibaba.DingTalk"), url: "https://www.dingtalk.com/download", note: "" },
        App { name: "飞书", category: "办公沟通", winget: Some("ByteDance.Feishu"), url: "https://www.feishu.cn/download", note: "" },
        App { name: "腾讯会议", category: "办公沟通", winget: Some("Tencent.TencentMeeting"), url: "https://meeting.tencent.com/download", note: "" },
        App { name: "Telegram", category: "办公沟通", winget: Some("Telegram.TelegramDesktop"), url: "https://telegram.org/", note: "" },
        App { name: "Discord", category: "办公沟通", winget: Some("Discord.Discord"), url: "https://discord.com/", note: "" },
        // AI 工具
        App { name: "豆包（AI 助手）", category: "AI 工具", winget: Some("ByteDance.Doubao"), url: "https://www.doubao.com/download", note: "" },
        App { name: "WorkBuddy（腾讯 AI 办公）", category: "AI 工具", winget: Some("Tencent.WorkBuddy"), url: "https://workbuddy.tencent.com/", note: "" },
        App { name: "Ollama（本地大模型）", category: "AI 工具", winget: Some("Ollama.Ollama"), url: "https://ollama.com/download/windows", note: "" },
        // 办公文档
        App { name: "WPS Office", category: "办公文档", winget: Some("Kingsoft.WPSOffice"), url: "https://www.wps.cn/", note: "" },
        App { name: "Notepad++", category: "办公文档", winget: Some("Notepad++.Notepad++"), url: "https://notepad-plus-plus.org/downloads/", note: "" },
        App { name: "福昕 PDF 编辑器", category: "办公文档", winget: Some("Foxit.PhantomPDF"), url: "https://www.foxitsoftware.cn/pdf-editor/", note: "" },
        App { name: "福昕 PDF 阅读器", category: "办公文档", winget: Some("Foxit.FoxitReader"), url: "https://www.foxitsoftware.cn/pdf-reader/", note: "" },
        App { name: "XMind 思维导图", category: "办公文档", winget: Some("Xmind.Xmind"), url: "https://xmind.cn/download/", note: "" },
        // 浏览器
        App { name: "Chrome 浏览器", category: "浏览器", winget: Some("Google.Chrome"), url: "https://www.google.cn/chrome/", note: "" },
        App { name: "Edge 浏览器", category: "浏览器", winget: Some("Microsoft.Edge"), url: "https://www.microsoft.com/edge", note: "" },
        App { name: "Firefox 浏览器", category: "浏览器", winget: Some("Mozilla.Firefox"), url: "https://www.firefox.com.cn/", note: "" },
        App { name: "夸克浏览器", category: "浏览器", winget: Some("Alibaba.Quark"), url: "https://quark.cn/", note: "" },
        App { name: "Brave 浏览器", category: "浏览器", winget: Some("Brave.Brave"), url: "https://brave.com/zh/", note: "" },
        // 工具 / 解压
        App { name: "7-Zip 解压", category: "工具", winget: Some("7zip.7zip"), url: "https://www.7-zip.org/", note: "" },
        App { name: "Bandizip 解压", category: "工具", winget: Some("Bandisoft.Bandizip"), url: "https://cn.bandisoft.com/bandizip/", note: "" },
        App { name: "Everything 搜索", category: "工具", winget: Some("voidtools.Everything"), url: "https://www.voidtools.com/zh-cn/downloads/", note: "" },
        App { name: "NanaZip 解压（Win11 风）", category: "解压压缩", winget: Some("M2Team.NanaZip"), url: "https://github.com/M2Team/NanaZip", note: "7-Zip 内核的 Win11 风格右键菜单" },
        App { name: "PeaZip 解压", category: "解压压缩", winget: Some("GiorgioTani.PeaZip"), url: "https://peazip.github.io/", note: "" },
        App { name: "WinRAR", category: "解压压缩", winget: Some("RARLab.WinRAR"), url: "https://www.winrar.com.cn/", note: "" },
        // 输入法
        App { name: "搜狗拼音输入法", category: "输入法", winget: Some("Sogou.SogouInput"), url: "https://pinyin.sogou.com/", note: "" },
        App { name: "豆包输入法", category: "输入法", winget: None, url: "https://shurufa.doubao.com/pc", note: "" },
        // 影音
        App { name: "PotPlayer 播放器", category: "影音", winget: Some("Daum.PotPlayer"), url: "http://potplayer.daum.net/", note: "" },
        App { name: "网易云音乐", category: "影音", winget: Some("NetEase.CloudMusic"), url: "https://music.163.com/#/download", note: "" },
        App { name: "剪映专业版", category: "影音", winget: Some("ByteDance.JianyingPro"), url: "https://www.capcut.cn/", note: "" },
        App { name: "格式工厂", category: "影音", winget: None, url: "https://www.pcfreetime.com/formatfactory/CN/index.html", note: "" },
        App { name: "腾讯视频", category: "影音", winget: None, url: "https://v.qq.com/download/", note: "" },
        App { name: "优酷视频", category: "影音", winget: None, url: "https://v.youku.com/download", note: "" },
        App { name: "爱奇艺", category: "影音", winget: None, url: "https://app.iqiyi.com/pc/player/", note: "" },
        App { name: "哔哩哔哩", category: "影音", winget: None, url: "https://www.bilibili.com/download", note: "" },
        App { name: "抖音（电脑版）", category: "影音", winget: None, url: "https://www.douyin.com/download/pc", note: "" },
        App { name: "QQ音乐", category: "影音", winget: None, url: "https://y.qq.com/download/download.html", note: "" },
        App { name: "酷狗音乐", category: "影音", winget: None, url: "https://www.kugou.com/download/", note: "" },
        App { name: "Spotify 音乐", category: "影音", winget: Some("Spotify.Spotify"), url: "https://www.spotify.com/cn/", note: "" },
        App { name: "红果短剧", category: "影音", winget: None, url: "https://apps.microsoft.com/detail/xp8jzm5h793blk", note: "微软商店内由应用宝提供" },
        // 音乐播放
        App { name: "YesPlayMusic", category: "音乐播放", winget: Some("qier222.YesPlayMusic"), url: "https://github.com/qier222/YesPlayMusic", note: "第三方网易云客户端，无广告" },
        App { name: "MusicFree", category: "音乐播放", winget: Some("maotoumao.MusicFree"), url: "https://github.com/maotoumao/MusicFree", note: "插件化聚合音源播放器" },
        App { name: "洛雪音乐 LX Music", category: "音乐播放", winget: None, url: "https://github.com/lyswhut/lx-music-desktop/releases", note: "多音源聚合" },
        App { name: "Dopamine 3", category: "音乐播放", winget: Some("Digimezzo.Dopamine.3"), url: "https://github.com/digimezzo/dopamine", note: "" },
        App { name: "foobar2000", category: "音乐播放", winget: Some("PeterPawlowski.foobar2000"), url: "https://www.foobar2000.org/", note: "" },
        App { name: "AIMP", category: "音乐播放", winget: Some("AIMP.AIMP"), url: "https://www.aimp.ru/", note: "" },
        // 视频播放
        App { name: "VLC 播放器", category: "视频播放", winget: Some("VideoLAN.VLC"), url: "https://www.videolan.org/vlc/", note: "" },
        App { name: "MPC-HC", category: "视频播放", winget: Some("clsid2.mpc-hc"), url: "https://github.com/clsid2/mpc-hc", note: "" },
        App { name: "mpv 播放器（shinchiro 版）", category: "视频播放", winget: Some("shinchiro.mpv"), url: "https://github.com/shinchiro/mpv-winbuild", note: "" },
        // 学习阅读
        App { name: "番茄小说", category: "学习阅读", winget: None, url: "https://fanqienovel.com/", note: "" },
        App { name: "智慧中小学", category: "学习阅读", winget: None, url: "https://basic.smartedu.cn/", note: "教育部官方平台" },
        App { name: "百词斩", category: "学习阅读", winget: None, url: "https://www.baicizhan.com/", note: "" },
        // 网盘传输
        App { name: "百度网盘", category: "网盘传输", winget: Some("Baidu.BaiduNetdisk"), url: "https://pan.baidu.com/download", note: "" },
        App { name: "阿里云盘", category: "网盘传输", winget: Some("Alibaba.aDrive"), url: "https://www.alipan.com/", note: "" },
        App { name: "夸克网盘", category: "网盘传输", winget: Some("Alibaba.QuarkCloudDrive"), url: "https://pan.quark.cn/", note: "" },
        App { name: "迅雷", category: "网盘传输", winget: Some("Thunder.Thunder"), url: "https://www.xunlei.com/", note: "" },
        // 下载工具
        App { name: "Motrix 下载器", category: "下载工具", winget: Some("agalwood.Motrix"), url: "https://motrix.app/", note: "开源清爽，BT/磁力/HTTP" },
        App { name: "qBittorrent", category: "下载工具", winget: Some("qBittorrent.qBittorrent"), url: "https://www.qbittorrent.org/", note: "" },
        App { name: "Transmission", category: "下载工具", winget: Some("Transmission.Transmission"), url: "https://transmissionbt.com/", note: "" },
        App { name: "aria2 命令行下载", category: "下载工具", winget: Some("aria2.aria2"), url: "https://aria2.github.io/", note: "" },
        App { name: "Free Download Manager", category: "下载工具", winget: Some("SoftDeluxe.FreeDownloadManager"), url: "https://www.freedownloadmanager.org/", note: "" },
        App { name: "Internet Download Manager", category: "下载工具", winget: Some("Tonec.InternetDownloadManager"), url: "https://www.internetdownloadmanager.com/", note: "共享软件，30 天试用" },
        App { name: "Mister Download Manager", category: "下载工具", winget: Some("AhmedNefzaoui.MisterDownloadManager"), url: "https://github.com/anefzaoui/misterdownloadmanager", note: "开源下载管理器" },
        // 远程控制
        App { name: "向日葵远程", category: "远程控制", winget: None, url: "https://sunlogin.oray.com/download", note: "" },
        App { name: "ToDesk 远程", category: "远程控制", winget: None, url: "https://www.todesk.com/download.html", note: "" },
        App { name: "RustDesk 远程", category: "远程控制", winget: None, url: "https://rustdesk.com/zh/download", note: "开源远程桌面，可自建中继" },
        App { name: "AnyDesk 远程", category: "远程控制", winget: Some("AnyDesk.AnyDesk"), url: "https://anydesk.com/zh", note: "" },
        // 安全
        App { name: "火绒安全", category: "安全", winget: None, url: "https://www.huorong.cn/", note: "" },
        App { name: "360 安全卫士", category: "安全", winget: None, url: "https://weishi.360.cn/", note: "" },
        // 系统工具
        App { name: "PowerToys 增强工具集", category: "系统工具", winget: Some("Microsoft.PowerToys"), url: "https://github.com/microsoft/PowerToys", note: "微软官方窗口布局/批量重命名/取色器" },
        App { name: "QuickLook 空格预览", category: "系统工具", winget: Some("QL-Win.QuickLook"), url: "https://github.com/QL-Win/QuickLook", note: "选中文件按空格直接预览" },
        App { name: "Files 文件管理器", category: "系统工具", winget: Some("FilesCommunity.Files"), url: "https://github.com/files-community/Files", note: "" },
        App { name: "Rufus 启动盘", category: "系统工具", winget: Some("Rufus.Rufus"), url: "https://rufus.ie/zh/", note: "" },
        App { name: "Ventoy 多分区启动盘", category: "系统工具", winget: Some("Ventoy.Ventoy"), url: "https://www.ventoy.net/cn/index.html", note: "" },
        App { name: "Geek Uninstaller 卸载", category: "系统工具", winget: Some("GeekUninstaller.GeekUninstaller"), url: "https://geekuninstaller.com/", note: "" },
        App { name: "Bulk Crap Uninstaller", category: "系统工具", winget: Some("Klocman.BulkCrapUninstaller"), url: "https://www.bcuninstaller.com/", note: "开源批量卸载，带残留清理" },
        App { name: "VS Code 编辑器", category: "系统工具", winget: Some("Microsoft.VisualStudioCode"), url: "https://code.visualstudio.com/", note: "" },
        App { name: "ImageGlass 看图", category: "系统工具", winget: Some("DuongDieuPhap.ImageGlass"), url: "https://imageglass.org/", note: "" },
        // 设计
        App { name: "酷家乐（云设计）", category: "设计", winget: None, url: "https://www.kujiale.com/", note: "" },
        App { name: "GIMP 图像处理", category: "设计", winget: Some("GIMP.GIMP"), url: "https://www.gimp.org/", note: "" },
        // 游戏
        App { name: "Steam", category: "游戏", winget: Some("Valve.Steam"), url: "https://store.steampowered.com/about/", note: "" },
        App { name: "WeGame", category: "游戏", winget: None, url: "https://www.wegame.com.cn/", note: "" },
        App { name: "QQ游戏大厅", category: "游戏", winget: None, url: "https://qqgame.qq.com/", note: "" },
        // 桌面美化（壁纸 / 任务栏 / 开始菜单 / 挂件 / 主题）
        App { name: "Lively 动态壁纸", category: "桌面美化", winget: Some("rocksdanister.LivelyWallpaper"), url: "https://www.rocksdanister.com/lively/", note: "开源，视频/网页/壁纸动态桌面" },
        App { name: "Wallpaper Engine", category: "桌面美化", winget: None, url: "https://store.steampowered.com/app/431960/", note: "Steam 付费动态壁纸工坊" },
        App { name: "Rainmeter 桌面挂件", category: "桌面美化", winget: None, url: "https://www.rainmeter.net/", note: "桌面皮肤/仪表挂件" },
        App { name: "TranslucentTB 任务栏透明", category: "桌面美化", winget: Some("Microsoft.TranslucentTB"), url: "https://github.com/TranslucentTB/TranslucentTB", note: "开源，任务栏透明/亚克力" },
        App { name: "TaskbarX 任务栏居中", category: "桌面美化", winget: None, url: "https://github.com/13xforever/TaskbarX", note: "任务栏图标居中排列" },
        App { name: "Windhawk 系统定制", category: "桌面美化", winget: None, url: "https://windhawk.net/", note: "开源，模块化调整系统界面" },
        App { name: "ExplorerPatcher", category: "桌面美化", winget: None, url: "https://github.com/valinet/ExplorerPatcher", note: "开源，恢复经典任务栏/开始菜单" },
        App { name: "StartAllBack", category: "桌面美化", winget: None, url: "https://www.startallback.com/", note: "共享，开始菜单/任务栏/资源管理器定制" },
        App { name: "BeWidgets 桌面小组件", category: "桌面美化", winget: None, url: "https://www.microsoft.com/store/apps/9P719H62S2SB", note: "桌面时钟/天气/日历小组件" },
    ]
}

/// 分类列表（含「全部」）。
pub fn categories() -> Vec<&'static str> {
    let mut out = vec!["全部"];
    for a in catalog() {
        if !out.contains(&a.category) {
            out.push(a.category);
        }
    }
    out
}

/// winget 安装；无 winget id 时打开官网。返回结果提示。
pub fn install(app: &App) -> String {
    match app.winget {
        Some(id) => {
            reg::spawn("winget", &["install", "--id", id, "--exact", "--accept-package-agreements", "--accept-source-agreements"]);
            format!("已通过 winget 安装：{id}")
        }
        None => {
            reg::open_url(app.url);
            format!("无 winget 包，已打开官网下载：{}", app.name)
        }
    }
}
