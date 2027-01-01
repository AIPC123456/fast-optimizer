#![cfg_attr(windows, windows_subsystem = "windows")]
#![allow(dead_code)]

mod appstore;
mod async_state;
mod bench;
mod cleaner;
mod desktop;
mod disk;
mod engines;
mod features;
mod ico;
mod memory;
mod optimizer;
mod recovery;
mod reg;
mod startup;
mod store;
mod tools;
mod ui;
mod yanxiu;

use cleaner::CleanItem;
use memory::{ProcItem, Snapshot};
use optimizer::Tweak;
use startup::StartupItem;
use store::KomiRepo;

use sysinfo::System;
use std::sync::Mutex;

static SPEED_RESULT: Mutex<Option<String>> = Mutex::new(None);
static NET_DIAG: Mutex<Option<Vec<String>>> = Mutex::new(None);
static STARTUP_RESULT: Mutex<Option<Vec<StartupItem>>> = Mutex::new(None);

enum MemoryResult {
    Snap(Snapshot),
    Procs(Vec<ProcItem>),
    Boost(memory::BoostResult),
}
static MEMORY_RESULT: Mutex<Option<MemoryResult>> = Mutex::new(None);

fn main() -> eframe::Result<()> {
    let app_icon = image::load_from_memory(include_bytes!("../assets/app.png"))
        .map(|img| {
            let rgba = img.to_rgba8();
            egui::IconData { rgba: rgba.to_vec(), width: rgba.width(), height: rgba.height() }
        })
        .unwrap_or_default();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("极速优化大师 V2027.03.25")
            .with_inner_size([1280.0, 820.0])
            .with_min_inner_size([1120.0, 720.0])
            .with_icon(app_icon),
        ..Default::default()
    };
    eframe::run_native(
        "极速优化大师 V2027.03.25",
        options,
        Box::new(|cc| {
            ui::setup_style(&cc.egui_ctx);
            Ok(Box::new(App::default()))
        }),
    )
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Memory,
    Optimize,
    Desktop,
    Software,
    Maintain,
    Repair,
    Store,
    About,
}

impl Page {
    fn title(&self) -> &'static str {
        match self {
            Page::Memory => "内存加速",
            Page::Optimize => "系统优化",
            Page::Desktop => "桌面优化",
            Page::Software => "软件优化",
            Page::Maintain => "垃圾清理",
            Page::Repair => "系统修复",
            Page::Store => "软件商店",
            Page::About => "使用说明",
        }
    }
    /// 页面内子标签；空数组表示单子页。
    fn tabs(&self) -> &'static [&'static str] {
        match self {
            Page::Software => &[
                "设计软件断网", "CAD 缺字体修复", "燕秀 → 天正T30", "缩略图修复",
                "Edge 优化", "开机服务", "开机启动项", "图片转 ICO", "安卓应用",
            ],
            Page::Maintain => &[
                "垃圾清理", "大文件查找", "重复文件", "插件清理", "预装应用",
                "注册表残留", "搜索索引", "卸载与残留",
            ],
            Page::Repair => &["硬件信息", "驱动更新", "磁盘分区", "系统修复", "网络修复", "数据恢复"],
            _ => &[],
        }
    }
}

/// 商店卡片上的点击动作：先收集，再在帧末统一处理，避免与 &self 数据借用冲突。
#[derive(Clone, Copy, PartialEq)]
enum StoreAct {
    Install,
    Web,
    Home,
    Download,
}

struct App {
    page: Page,
    tab: String,
    // 内存
    mem_snap: Snapshot,
    procs: Vec<ProcItem>,
    mem_refresh_at: std::time::Instant,
    proc_refresh_at: std::time::Instant,
    mem_loading: bool,
    proc_loading: bool,
    boost_log: Vec<String>,
    // 清理
    clean_items: Vec<CleanItem>,
    clean_log: Vec<String>,
    clean_freed: u64,
    // 启动项
    startup: Vec<StartupItem>,
    startup_log: Vec<String>,
    startup_checked: Vec<bool>,
    svc_checked: Vec<bool>,
    // 系统优化
    tweaks: Vec<Tweak>,
    tweak_checked: Vec<bool>,
    tweak_applied: Vec<bool>,
    tweak_applied_loaded: bool,
    optimize_log: Vec<String>,
    // 桌面优化
    desk_checked: Vec<bool>,
    desk_log: Vec<String>,
    // 商店
    catalog: Vec<KomiRepo>,
    komi_net: async_state::Async<Option<Vec<KomiRepo>>>,
    komi_net_applied: bool,
    komi_ver: u32,
    komi_offline: bool,
    store_query: String,
    app_query: String,
    app_cat: String,
    app_catalog: Vec<appstore::App>,
    app_filter_key: String,
    app_filtered: Vec<usize>,
    komi_filter_key: String,
    komi_filtered: Vec<KomiRepo>,
    // 大文件
    big_min: u64,
    big_files: Vec<(String, u64)>,
    big_drives: Vec<String>,
    big_drive_checked: Vec<bool>,
    big_checked: Vec<bool>,
    big_cancel: std::sync::atomic::AtomicBool,
    big_to_delete: Vec<String>,
    big_delete_confirm: bool,
    // 重复文件缓存
    dup_files: Vec<Vec<(String, u64)>>,
    dup_checked: Vec<Vec<bool>>,
    dup_min_kb: u64,
    dup_drive_idx: usize,
    dup_to_delete: Vec<String>,
    dup_delete_confirm: bool,
    // 图片转 ICO
    ico_src: String,
    ico_dst: String,
    ico_sizes: Vec<bool>,
    ico_recursive: bool,
    ico_overwrite: bool,
    // 注册表残留缓存与勾选
    reg_leftovers: Vec<features::RegLeftover>,
    reg_checked: Vec<bool>,
    // 浏览器插件缓存与勾选
    plugins: Vec<features::PluginItem>,
    plugin_checked: Vec<bool>,
    plugin_to_delete: Vec<String>,
    plugin_delete_confirm: bool,
    // 预装应用缓存与勾选
    appx_list: Vec<features::Appx>,
    appx_checked: Vec<bool>,
    appx_to_remove: Vec<String>,
    appx_delete_confirm: bool,
    // 已装软件 / 卸载残留 / AppData 残留
    inst_list: Vec<features::InstalledApp>,
    inst_checked: Vec<bool>,
    inst_query: String,
    inst_residual: Vec<features::Residual>,
    res_checked: Vec<bool>,
    res_to_delete: Vec<features::Residual>,
    res_delete_confirm: bool,
    leftovers: Vec<features::Leftover>,
    leftover_checked: Vec<bool>,
    leftover_delete_confirm: bool,
    // 深度释放待确认名单与弹窗开关
    deep_pending: Vec<memory::ProcItem>,
    deep_open: bool,
    // 各页日志（软件优化、垃圾清理、系统修复均按子标签隔离）
    maintain_log: std::collections::HashMap<String, Vec<String>>,
    software_log: std::collections::HashMap<String, Vec<String>>,
    repair_log: std::collections::HashMap<String, Vec<String>>,
    // 只读枚举缓存：重型枚举后台线程化，主线程只渲染缓存，避免帧回调阻塞界面
    startup_loaded: bool,
    design_apps: async_state::Async<Vec<(String, String)>>,
    design_blocked: async_state::Async<Vec<bool>>,
    svcs: async_state::Async<Vec<features::Svc>>,
    cad_fonts: async_state::Async<Vec<String>>,
    cad_fix_log: Vec<String>,
    cad_detect: Vec<String>,
    cad_detect_loaded: bool,
    yanxiu: yanxiu::YanXiuOptions,
    nics: async_state::Async<Vec<features::Nic>>,
    nics_loaded: bool,
    hw_extra: async_state::Async<Vec<(String, String)>>,
    cpu_name: async_state::Async<String>,
    hw_loaded: bool,
    disks: async_state::Async<Vec<disk::DiskRow>>,
    disks_free: async_state::Async<Vec<disk::DiskFree>>,
    disks_loaded: bool,
    // 网速优化：选中网卡名
    net_adapter: String,
    // 一键共享：目录与共享名
    share_dir: String,
    share_name: String,
    // 最近一次硬件跑分结果
    bench_last: Option<bench::BenchResult>,
    // 驱动体检清单与备份目录
    drivers: async_state::Async<Vec<features::DriverRow>>,
    driver_dir: String,
    driver_checked: Vec<bool>,
    part_sel: String,
    new_part_disk: String,
    new_part_size: String,
    new_part_letter: String,
    new_part_fs: String,
    new_part_label: String,
    resize_size: String,
    format_confirm: bool,
    delete_confirm: bool,
    // 数据恢复
    recycle: Vec<recovery::RecycleItem>,
    recycle_checked: Vec<bool>,
    shadows: Vec<recovery::ShadowInfo>,
    restore_dir: String,
    shadow_rel: String,
    // CAD 字体修复
    cad_fix_dir: String,
    cad_fix_font: String,
    // 手动 EXE 断网
    manual_exe: String,
    manual_exe_name: String,
    // 网络修复
    dns_primary: String,
    dns_secondary: String,
    speed_result: String,
    speed_running: bool,
    net_diag_running: bool,
    net_conns: async_state::Async<Vec<features::NetConnection>>,
    net_rule_map: async_state::Async<std::collections::HashMap<String, u8>>,
    net_filter: String,
    // 网络重置二次确认（winsock / tcpip）
    net_reset_confirm: bool,
    net_reset_pending: String,
    // 磁盘诊断
    disk_layout: async_state::Async<Vec<disk::DiskLayout>>,
    // 收款码 / 关注码纹理
    donate_wechat: Option<egui::TextureHandle>,
    donate_alipay: Option<egui::TextureHandle>,
    donate_douyin: Option<egui::TextureHandle>,
}

impl Default for App {
    fn default() -> Self {
        let clean_items = cleaner::build_items();
        let tweaks = optimizer::build();
        let catalog = store::embedded();
        let mut app = Self {
            page: Page::Memory,
            tab: String::new(),
            mem_snap: memory::snapshot(),
            procs: Vec::new(),
            mem_refresh_at: std::time::Instant::now() + std::time::Duration::from_secs(2),
            proc_refresh_at: std::time::Instant::now() + std::time::Duration::from_secs(3),
            mem_loading: false,
            proc_loading: false,
            boost_log: Vec::new(),
            clean_items,
            clean_log: Vec::new(),
            clean_freed: 0,
            startup: Vec::new(),
            startup_log: Vec::new(),
            startup_checked: Vec::new(),
            svc_checked: Vec::new(),
            tweaks,
            tweak_checked: Vec::new(),
            tweak_applied: Vec::new(),
            tweak_applied_loaded: false,
            optimize_log: Vec::new(),
            desk_checked: Vec::new(),
            desk_log: Vec::new(),
            catalog,
            komi_net: Default::default(),
            komi_net_applied: false,
            komi_ver: 0,
            komi_offline: false,
            store_query: String::new(),
            app_query: String::new(),
            app_cat: "全部".to_string(),
            app_catalog: appstore::catalog(),
            app_filter_key: String::new(),
            app_filtered: Vec::new(),
            komi_filter_key: String::new(),
            komi_filtered: Vec::new(),
            big_min: 500,
            big_files: Vec::new(),
            big_drives: tools::fixed_drives(),
            big_drive_checked: Vec::new(),
            big_checked: Vec::new(),
            big_cancel: std::sync::atomic::AtomicBool::new(false),
            big_to_delete: Vec::new(),
            big_delete_confirm: false,
            dup_files: Vec::new(),
            dup_checked: Vec::new(),
            dup_min_kb: 1024,
            dup_drive_idx: 0,
            dup_to_delete: Vec::new(),
            dup_delete_confirm: false,
            ico_src: String::new(),
            ico_dst: String::new(),
            ico_sizes: vec![true, false, true, true, false, false, true],
            ico_recursive: false,
            ico_overwrite: true,
            reg_leftovers: Vec::new(),
            reg_checked: Vec::new(),
            plugins: Vec::new(),
            plugin_checked: Vec::new(),
            plugin_to_delete: Vec::new(),
            plugin_delete_confirm: false,
            appx_list: Vec::new(),
            appx_checked: Vec::new(),
            appx_to_remove: Vec::new(),
            appx_delete_confirm: false,
            inst_list: Vec::new(),
            inst_checked: Vec::new(),
            inst_query: String::new(),
            inst_residual: Vec::new(),
            res_checked: Vec::new(),
            res_to_delete: Vec::new(),
            res_delete_confirm: false,
            leftovers: Vec::new(),
            leftover_checked: Vec::new(),
            leftover_delete_confirm: false,
            deep_pending: Vec::new(),
            deep_open: false,
            maintain_log: std::collections::HashMap::new(),
            software_log: std::collections::HashMap::new(),
            repair_log: std::collections::HashMap::new(),
            startup_loaded: false,
            design_apps: Default::default(),
            design_blocked: Default::default(),
            svcs: Default::default(),
            cad_fonts: Default::default(),
            cad_fix_log: Vec::new(),
            cad_detect: Vec::new(),
            cad_detect_loaded: false,
            yanxiu: Default::default(),
            nics: Default::default(),
            nics_loaded: false,
            hw_extra: Default::default(),
            cpu_name: Default::default(),
            hw_loaded: false,
            disks: Default::default(),
            disks_free: Default::default(),
            disks_loaded: false,
            net_adapter: String::new(),
            share_dir: String::new(),
            share_name: String::new(),
            bench_last: None,
            drivers: Default::default(),
            driver_dir: String::new(),
            driver_checked: Vec::new(),
            part_sel: String::new(),
            new_part_disk: "0".to_string(),
            new_part_size: String::new(),
            new_part_letter: String::new(),
            new_part_fs: "NTFS".to_string(),
            new_part_label: String::new(),
            resize_size: String::new(),
            format_confirm: false,
            delete_confirm: false,
            recycle: Vec::new(),
            recycle_checked: Vec::new(),
            shadows: Vec::new(),
            restore_dir: dirs::document_dir()
                .map(|p| p.join("极速优化大师恢复"))
                .unwrap_or_else(|| std::path::PathBuf::from("极速优化大师恢复"))
                .to_string_lossy()
                .into(),
            shadow_rel: String::new(),
            cad_fix_dir: String::new(),
            cad_fix_font: "simsun.ttf".to_string(),
            manual_exe: String::new(),
            manual_exe_name: String::new(),
            dns_primary: "223.5.5.5".to_string(),
            dns_secondary: "223.6.6.6".to_string(),
            speed_result: String::new(),
            speed_running: false,
            net_diag_running: false,
            net_conns: Default::default(),
            net_rule_map: Default::default(),
            net_filter: String::new(),
            net_reset_confirm: false,
            net_reset_pending: String::new(),
            disk_layout: Default::default(),
            donate_wechat: None,
            donate_alipay: None,
            donate_douyin: None,
        };
        // 首屏不阻塞 UI；进程和启动项在对应页面进入后后台加载。
        app.tweak_checked = vec![false; app.tweaks.len()];
        app.desk_checked = vec![false; desktop::catalog().len()];
        app
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.auto_refresh_memory(ui.ctx());
        self.nav_side(ui);
        egui::CentralPanel::default().show(ui, |body| {
            body.add_space(2.0);
            body.heading(self.page.title());
            body.separator();
            if !self.page.tabs().is_empty() {
                if self.tab.is_empty() {
                    self.tab = self.page.tabs()[0].to_string();
                }
                ui::tab_bar(body, self.page.tabs(), &mut self.tab);
                body.add_space(6.0);
            }
            match self.page {
                Page::Memory => self.page_memory(body),
                Page::Optimize => self.page_optimize(body),
                Page::Desktop => self.page_desktop(body),
                Page::Software => self.page_software(body),
                Page::Maintain => self.page_maintain(body),
                Page::Repair => self.page_repair(body),
                Page::Store => self.page_store(body),
                Page::About => self.page_about(body),
            }
        });
    }
}

impl App {
    fn nav_side(&mut self, ui: &mut egui::Ui) {
        let panels = [
            (Page::Maintain, "🧹 垃圾清理"),
            (Page::Memory, "🚀 内存加速"),
            (Page::Optimize, "⚙ 系统优化"),
            (Page::Desktop, "🖥 桌面优化"),
            (Page::Software, "🧩 软件优化"),
            (Page::Repair, "🔧 系统修复"),
            (Page::Store, "🛒 软件商店"),
            (Page::About, "ℹ 使用说明"),
        ];
        egui::Panel::left("side")
            .resizable(false)
            .frame(egui::Frame::default().fill(ui::NAV_BG))
            .show(ui, |side| {
                side.add_space(10.0);
                side.label(egui::RichText::new("⚡ 极速优化大师").color(egui::Color32::WHITE).strong().size(18.0));
                side.label(egui::RichText::new("V2027.03.25 · Rust 轻量开源版").color(ui::TEXT_GRAY));
                side.add_space(10.0);
                for (p, label) in panels {
                    let active = self.page == p;
                    let resp = side.add(
                        egui::Button::new(egui::RichText::new(label).color(if active { egui::Color32::WHITE } else { egui::Color32::from_rgb(226, 232, 240) }))
                            .min_size(egui::Vec2::new(172.0, 31.0))
                            .fill(if active { ui::ACCENT } else { ui::NAV_BG }),
                    );
                    if resp.clicked() {
                        self.page = p;
                        self.tab = String::new();
                    }
                }
                side.add_space(12.0);
                side.vertical_centered(|v| {
                    v.label(egui::RichText::new("署名：风影 · 全部功能免费开放").color(ui::TEXT_GRAY).size(10.0));
                });
                side.add_space(10.0);
                // 侧边栏底部竖排：微信 / 支付宝收款码、抖音关注码。
                self.ensure_qr(side.ctx());
                Self::side_qr(side, &self.donate_wechat, "微信支付", egui::Color32::from_rgb(7, 193, 96));
                side.add_space(8.0);
                Self::side_qr(side, &self.donate_alipay, "支付宝", egui::Color32::from_rgb(64, 158, 255));
                side.add_space(8.0);
                Self::side_qr(side, &self.donate_douyin, "关注抖音 · 风影", egui::Color32::from_rgb(226, 232, 240));
                side.add_space(6.0);
                side.vertical_centered(|v| {
                    v.label(egui::RichText::new("💛 支持作者").color(egui::Color32::from_rgb(226, 232, 240)).size(10.0));
                });
            });
    }

    /// 侧边栏单个小码：居中方形码 + 下方浅色标签。
    fn side_qr(side: &mut egui::Ui, tex: &Option<egui::TextureHandle>, label: &str, color: egui::Color32) {
        let Some(t) = tex else { return };
        side.vertical_centered(|v| {
            v.add(egui::Image::new(egui::load::SizedTexture::new(t.id(), t.resolution_vec2()))
                .max_width(84.0)
                .corner_radius(egui::CornerRadius::same(6)));
            v.add_space(3.0);
            v.label(egui::RichText::new(label).color(color).size(10.0));
        });
    }

    /// 关于页大方码：居中 + 标签。
    fn about_qr(ui: &mut egui::Ui, tex: &Option<egui::TextureHandle>, label: &str) {
        Self::about_qr_sized(ui, tex, label, 150.0);
    }

    fn about_qr_sized(ui: &mut egui::Ui, tex: &Option<egui::TextureHandle>, label: &str, size: f32) {
        let card_w = size + 24.0;
        ui.allocate_ui_with_layout(
            egui::Vec2::new(card_w, size + 42.0),
            egui::Layout::top_down(egui::Align::Center),
            |v| {
                let Some(t) = tex else {
                    v.allocate_ui(egui::Vec2::splat(size), |_| {});
                    v.label(egui::RichText::new(label).color(ui::TEXT_GRAY).size(12.0));
                    return;
                };
                v.add(egui::Image::new(egui::load::SizedTexture::new(t.id(), t.resolution_vec2()))
                    .fit_to_exact_size(egui::Vec2::splat(size))
                    .corner_radius(egui::CornerRadius::same(8)));
                v.add_space(6.0);
                v.label(egui::RichText::new(label).color(ui::TEXT_GRAY).size(12.0));
            },
        );
    }

    fn sys_info() -> Vec<(String, String)> {
        let Ok(mut sys) = System::new_all() else { return Vec::new() };
        sys.refresh_all();
        let cpu = sys.cpus().first().map(|c| c.brand().to_string()).unwrap_or_else(|| "未知".into());
        vec![
            ("系统".into(), System::name().unwrap_or_default()),
            ("版本".into(), System::os_version().unwrap_or_default()),
            ("内核".into(), System::kernel_version().unwrap_or_default()),
            ("处理器".into(), cpu),
            ("内存总量".into(), format!("{:.1} GB", sys.total_memory() as f64 / 1073741824.0)),
        ]
    }

    fn auto_refresh_memory(&mut self, ctx: &egui::Context) {
        if self.page != Page::Memory {
            return;
        }
        let now = std::time::Instant::now();
        if !self.mem_loading && now >= self.mem_refresh_at {
            self.mem_loading = true;
            self.mem_refresh_at = now + std::time::Duration::from_secs(2);
            let ctx = ctx.clone();
            std::thread::spawn(move || {
                let snap = memory::snapshot();
                MEMORY_RESULT.lock().unwrap().replace(MemoryResult::Snap(snap));
                ctx.request_repaint();
            });
        }
        if !self.proc_loading && now >= self.proc_refresh_at {
            self.proc_loading = true;
            self.proc_refresh_at = now + std::time::Duration::from_secs(3);
            let ctx = ctx.clone();
            std::thread::spawn(move || {
                let procs = memory::scan();
                MEMORY_RESULT.lock().unwrap().replace(MemoryResult::Procs(procs));
                ctx.request_repaint();
            });
        }
        if let Ok(mut slot) = MEMORY_RESULT.lock() {
            if let Some(result) = slot.take() {
                match result {
                    MemoryResult::Snap(snap) => {
                        self.mem_snap = snap;
                        self.mem_loading = false;
                    }
                    MemoryResult::Procs(procs) => {
                        self.procs = procs;
                        self.proc_loading = false;
                        if self.deep_open && self.deep_pending.is_empty() {
                            self.deep_pending = self.procs.iter()
                                .filter(|i| !i.is_protected && !i.is_foreground && !memory::is_office_keep(&i.name))
                                .cloned()
                                .collect();
                        }
                    }
                    MemoryResult::Boost(r) => {
                        self.boost_log = r.details.clone();
                        self.boost_log.push(format!("关闭 {} 个后台进程，可用内存 +{:.0} MB", r.closed, r.freed_mb));
                        Self::trim_log(&mut self.boost_log);
                        self.mem_loading = true;
                        self.proc_loading = true;
                        self.mem_refresh_at = std::time::Instant::now() + std::time::Duration::from_secs(2);
                        self.proc_refresh_at = std::time::Instant::now() + std::time::Duration::from_secs(3);
                    }
                }
            }
        }
    }

    // ---------- 内存加速 ----------
    fn page_memory(&mut self, ui: &mut egui::Ui) {
        ui::card(ui, "内存总览", |body| {
            let s = &self.mem_snap;
            body.label(format!("已用 {:.0} / {:.0} MB（{}%），可用 {:.0} MB；提交 {:.0} / {:.0} MB",
                s.used_mb, s.total_mb, s.used_percent, s.avail_mb, s.commit_mb, s.commit_limit_mb));
            body.add(egui::ProgressBar::new(s.used_percent as f32 / 100.0).show_percentage());
            body.horizontal(|h| {
                if ui::primary_button(h, "🚀 一键加速").clicked() {
                    self.run_boost(h.ctx());
                }
                if ui::ghost_button(h, "深度释放内存").clicked() {
                    self.deep_open = true;
                    self.deep_pending.clear();
                    self.proc_loading = true;
                    self.proc_refresh_at = std::time::Instant::now() + std::time::Duration::from_secs(3);
                }
                if ui::ghost_button(h, "刷新").clicked() {
                    self.mem_loading = true;
                    self.proc_loading = true;
                    self.mem_refresh_at = std::time::Instant::now() + std::time::Duration::from_secs(2);
                    self.proc_refresh_at = std::time::Instant::now() + std::time::Duration::from_secs(3);
                }
            });
        });

        let kill_ctx = ui.ctx().clone();
        ui::card(ui, "后台进程（谁在吃内存）", |body| {
            let mut to_kill: Option<u32> = None;
            let mut visible: Vec<&ProcItem> = self.procs.iter().collect();
            visible.sort_by(|a, b| b.ws_mb.partial_cmp(&a.ws_mb).unwrap_or(std::cmp::Ordering::Equal));
            visible.truncate(200);
            egui::ScrollArea::vertical().max_height(360.0).show(body, |scroll| {
                egui::Grid::new("procgrid").num_columns(5).striped(true).show(scroll, |g| {
                    g.label(egui::RichText::new("进程").strong());
                    g.label(egui::RichText::new("占用").strong());
                    g.label(egui::RichText::new("建议").strong());
                    g.label(egui::RichText::new("说明").strong());
                    g.end_row();
                    for p in visible.iter() {
                        g.label(&p.name);
                        g.label(format!("{:.0} MB", p.ws_mb));
                        g.label(&p.advice);
                        g.label(egui::RichText::new(&p.reason).weak());
                        let can_close = !p.is_protected && !p.is_foreground;
                        if can_close && g.button("关闭").clicked() {
                            to_kill = Some(p.pid);
                        }
                        g.end_row();
                    }
                });
            });
            if self.procs.len() > visible.len() {
                body.label(egui::RichText::new(format!("共 {} 个进程，按内存占用显示前 {} 个；关闭后会自动刷新。", self.procs.len(), visible.len())).weak().size(11.0));
            }
            if let Some(pid) = to_kill {
                let ctx = kill_ctx.clone();
                std::thread::spawn(move || {
                    memory::kill_pid(pid);
                    ctx.request_repaint();
                });
                self.proc_loading = true;
                self.proc_refresh_at = std::time::Instant::now() + std::time::Duration::from_secs(3);
            }
        });

        if !self.boost_log.is_empty() {
            ui::card(ui, "日志", |body| {
                egui::ScrollArea::vertical().id_salt("sa_1").max_height(110.0).show(body, |l| {
                    for line in &self.boost_log { l.label(line); }
                });
            });
        }

        let mut deep_open = self.deep_open;
        let mut close_dialog = false;
        if deep_open {
            egui::Window::new("深度释放确认").open(&mut deep_open).resizable(false).collapsible(false).show(ui, |w| {
                if self.deep_pending.is_empty() && self.proc_loading {
                    w.label("正在扫描可释放进程…");
                } else if self.deep_pending.is_empty() {
                    w.label("当前没有需要关闭的第三方后台进程。");
                } else {
                    w.label(egui::RichText::new("将关闭以下第三方后台进程（已保留系统项、前台程序与 WPS）：").weak());
                    egui::ScrollArea::vertical().max_height(220.0).show(w, |s| {
                        for p in self.deep_pending.iter().take(200) {
                            s.label(format!("{} — {:.0} MB", p.name, p.ws_mb));
                        }
                        if self.deep_pending.len() > 200 {
                            s.label(egui::RichText::new(format!("其余 {} 项将一并关闭。", self.deep_pending.len() - 200)).weak());
                        }
                    });
                    w.add_space(6.0);
                    w.label(egui::RichText::new("⚠ 请先保存正在编辑的文档；未保存内容可能丢失。").color(ui::DANGER));
                    w.horizontal(|h| {
                        if ui::primary_button(h, "确认关闭").clicked() {
                            let targets = self.deep_pending.clone();
                            self.deep_pending.clear();
                            close_dialog = true;
                            self.mem_loading = true;
                            self.proc_loading = true;
                            self.mem_refresh_at = std::time::Instant::now() + std::time::Duration::from_secs(2);
                            self.proc_refresh_at = std::time::Instant::now() + std::time::Duration::from_secs(3);
                            let ctx = ui.ctx().clone();
                            std::thread::spawn(move || {
                                let r = memory::kill_list(&targets);
                                MEMORY_RESULT.lock().unwrap().replace(MemoryResult::Boost(r));
                                ctx.request_repaint();
                            });
                        }
                        if ui::ghost_button(h, "取消").clicked() {
                            self.deep_pending.clear();
                            close_dialog = true;
                        }
                    });
                }
            });
        }
        if close_dialog { self.deep_open = false; } else { self.deep_open = deep_open; }
    }

    fn run_boost(&mut self, ctx: &egui::Context) {
        self.boost_log.clear();
        self.boost_log.push("正在执行一键加速，请稍候…".to_string());
        Self::trim_log(&mut self.boost_log);
        self.mem_loading = true;
        self.proc_loading = true;
        self.mem_refresh_at = std::time::Instant::now() + std::time::Duration::from_secs(2);
        self.proc_refresh_at = std::time::Instant::now() + std::time::Duration::from_secs(3);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let r = memory::one_key_boost();
            MEMORY_RESULT.lock().unwrap().replace(MemoryResult::Boost(r));
            ctx.request_repaint();
        });
    }

    // ---------- 系统优化 ----------
    fn page_optimize(&mut self, ui: &mut egui::Ui) {
        ui.label("以下优化均写入本机注册表 / 策略，重启后依然生效；每项可单独还原。执行结果见下方日志。");
        if !self.tweak_applied_loaded {
            self.tweak_applied = self.tweaks.iter().map(|t| t.check.applied()).collect();
            self.tweak_applied_loaded = true;
        }
        let mut pending_enable: Vec<usize> = Vec::new();
        let mut pending_revert: Vec<usize> = Vec::new();

        ui.horizontal(|h| {
            if ui::primary_button(h, "✅ 一键应用勾选").clicked() {
                let mut ok = 0usize;
                let mut fail = 0usize;
                let mut logs: Vec<String> = Vec::new();
                for (i, t) in self.tweaks.iter().enumerate() {
                    if self.tweak_checked.get(i).copied().unwrap_or(false) && !t.check.applied() {
                        let errs = t.apply();
                        if errs.is_empty() {
                            ok += 1;
                            logs.push(format!("✅ 已应用：{}", t.name));
                        } else {
                            fail += 1;
                            for e in errs { logs.push(format!("❌ {}：{}", t.name, e)); }
                        }
                    }
                }
                logs.push(format!("批量应用完成：成功 {} 项，失败 {} 项", ok, fail));
                self.optimize_log.extend(logs);
                Self::trim_log(&mut self.optimize_log);
                self.tweak_applied_loaded = false;
            }
            if ui::ghost_button(h, "⭐ 一键推荐").clicked() {
                let safe = ["隐私与安全", "广告与推荐", "桌面与资源管理器"];
                let mut ok = 0usize;
                let mut fail = 0usize;
                let mut logs: Vec<String> = Vec::new();
                for (i, t) in self.tweaks.iter().enumerate() {
                    let on = safe.contains(&t.group);
                    if let Some(c) = self.tweak_checked.get_mut(i) { *c = on; }
                    if on && !t.check.applied() {
                        let errs = t.apply();
                        if errs.is_empty() { ok += 1; logs.push(format!("✅ 已应用：{}", t.name)); }
                        else { fail += 1; for e in errs { logs.push(format!("❌ {}：{}", t.name, e)); } }
                    }
                }
                logs.push(format!("推荐应用完成：成功 {} 项，失败 {} 项", ok, fail));
                self.optimize_log.extend(logs);
                Self::trim_log(&mut self.optimize_log);
                self.tweak_applied_loaded = false;
            }
            if ui::ghost_button(h, "↩ 还原全部").clicked() {
                let mut ok = 0usize;
                let mut fail = 0usize;
                let mut logs: Vec<String> = Vec::new();
                for t in self.tweaks.iter().filter(|x| x.check.applied()) {
                    let errs = t.revert();
                    if errs.is_empty() { ok += 1; logs.push(format!("↩ 已还原：{}", t.name)); }
                    else { fail += 1; for e in errs { logs.push(format!("❌ {}：{}", t.name, e)); } }
                }
                logs.push(format!("批量还原完成：成功 {} 项，失败 {} 项", ok, fail));
                self.optimize_log.extend(logs);
                Self::trim_log(&mut self.optimize_log);
                self.tweak_applied_loaded = false;
            }
            if ui::ghost_button(h, "全选").clicked() { self.tweak_checked.iter_mut().for_each(|c| *c = true); }
            if ui::ghost_button(h, "清空勾选").clicked() { self.tweak_checked.iter_mut().for_each(|c| *c = false); }
        });
        ui::card(ui, "优化项目", |body| {
            let visible_tweaks: Vec<&Tweak> = self.tweaks.iter().take(300).collect();
            egui::ScrollArea::vertical().id_salt("sa_2").max_height(420.0).show(body, |scroll| {
                let mut last_group = String::new();
                for (i, t) in visible_tweaks.iter().enumerate() {
                    if t.group != last_group {
                        last_group = t.group.to_string();
                        scroll.add_space(6.0);
                        scroll.label(egui::RichText::new(t.group).strong());
                    }
                    let applied = self.tweak_applied.get(i).copied().unwrap_or(false);
                    let mut en = false;
                    let mut rv = false;
                    egui::Grid::new(format!("tw-{}", t.id)).num_columns(4).show(scroll, |g| {
                        if let Some(c) = self.tweak_checked.get_mut(i) { g.checkbox(c, ""); }
                        g.label(if applied { egui::RichText::new(t.name).strong() } else { egui::RichText::new(t.name) });
                        g.label(egui::RichText::new(t.desc).weak());
                        if applied {
                            g.horizontal(|h| {
                                h.colored_label(ui::OK, "已应用");
                                if h.button("还原").clicked() { rv = true; }
                            });
                        } else {
                            g.horizontal(|h| {
                                h.colored_label(ui::TEXT_GRAY, "未应用");
                                if h.button("启用").clicked() { en = true; }
                            });
                        }
                        g.end_row();
                    });
                    if en { pending_enable.push(i); }
                    if rv { pending_revert.push(i); }
                }
            });
            if self.tweaks.len() > visible_tweaks.len() {
                body.label(egui::RichText::new(format!("共 {} 项，当前显示前 {} 项；批量应用仍按全部勾选执行。", self.tweaks.len(), visible_tweaks.len())).weak().size(11.0));
            }
        });

        // 单项操作统一落盘并写日志
        for &i in pending_enable.iter() {
            if let Some(t) = self.tweaks.get(i) {
                let errs = t.apply();
                if errs.is_empty() { self.optimize_log.push(format!("✅ 已应用：{}", t.name)); }
                else { for e in errs { self.optimize_log.push(format!("❌ {}：{}", t.name, e)); } }
            }
        }
        for &i in pending_revert.iter() {
            if let Some(t) = self.tweaks.get(i) {
                let errs = t.revert();
                if errs.is_empty() { self.optimize_log.push(format!("↩ 已还原：{}", t.name)); }
                else { for e in errs { self.optimize_log.push(format!("❌ {}：{}", t.name, e)); } }
            }
        }
        if !pending_enable.is_empty() || !pending_revert.is_empty() {
            self.tweak_applied_loaded = false;
            Self::trim_log(&mut self.optimize_log);
        }

        if !self.optimize_log.is_empty() {
            ui::card(ui, "执行日志", |body| {
                egui::ScrollArea::vertical().id_salt("sa_3").max_height(110.0).show(body, |l| {
                    for line in &self.optimize_log {
                        let color = if line.starts_with("✅") || line.starts_with("↩") { ui::OK }
                        else if line.starts_with("❌") { ui::DANGER }
                        else { ui::TEXT_GRAY };
                        l.label(egui::RichText::new(line).color(color).size(12.0));
                    }
                });
            });
        }
    }

    // ---------- 桌面优化 ----------
    fn page_desktop(&mut self, ui: &mut egui::Ui) {
        let desk = desktop::catalog();
        if self.desk_checked.len() != desk.len() {
            self.desk_checked = vec![false; desk.len()];
        }
        let mut pending_enable: Vec<usize> = Vec::new();
        let mut pending_revert: Vec<usize> = Vec::new();

        ui::card(ui, "快捷操作", |body| {
            body.label(egui::RichText::new("勾选需要的桌面项后一键应用；推荐项已预先标记，随时可「恢复 Windows 默认」。").weak());
            body.horizontal(|h| {
                if ui::primary_button(h, "✅ 一键应用勾选").clicked() {
                    let mut ok = 0usize;
                    let mut fail = 0usize;
                    let mut logs: Vec<String> = Vec::new();
                    for (i, t) in desk.iter().enumerate() {
                        if self.desk_checked.get(i).copied().unwrap_or(false) && !desktop::is_on(t) {
                            if desktop::set(t, true) { ok += 1; logs.push(format!("✅ 已开启：{}", t.title)); }
                            else { fail += 1; logs.push(format!("❌ 开启失败：{}", t.title)); }
                        }
                    }
                    logs.push(format!("批量应用完成：成功 {} 项，失败 {} 项", ok, fail));
                    self.desk_log.extend(logs);
                    Self::trim_log(&mut self.desk_log);
                }
                if ui::ghost_button(h, "⭐ 一键推荐").clicked() {
                    let mut ok = 0usize;
                    let mut fail = 0usize;
                    let mut logs: Vec<String> = Vec::new();
                    for (i, t) in desk.iter().enumerate() {
                        let on = t.recommend;
                        if let Some(c) = self.desk_checked.get_mut(i) { *c = on; }
                        if on && !desktop::is_on(t) {
                            if desktop::set(t, true) { ok += 1; logs.push(format!("✅ 已开启：{}", t.title)); }
                            else { fail += 1; logs.push(format!("❌ 开启失败：{}", t.title)); }
                        }
                    }
                    logs.push(format!("推荐应用完成：成功 {} 项，失败 {} 项", ok, fail));
                    self.desk_log.extend(logs);
                    Self::trim_log(&mut self.desk_log);
                }
                if ui::ghost_button(h, "全选").clicked() { self.desk_checked.iter_mut().for_each(|c| *c = true); }
                if ui::ghost_button(h, "清空勾选").clicked() { self.desk_checked.iter_mut().for_each(|c| *c = false); }
                if ui::ghost_button(h, "↩ 恢复默认").clicked() {
                    let mut ok = 0usize;
                    let mut fail = 0usize;
                    let mut logs: Vec<String> = Vec::new();
                    for t in desk.iter() {
                        if desktop::set(t, false) { ok += 1; logs.push(format!("↩ 已还原：{}", t.title)); }
                        else { fail += 1; logs.push(format!("❌ 还原失败：{}", t.title)); }
                    }
                    logs.push(format!("恢复默认完成：成功 {} 项，失败 {} 项", ok, fail));
                    self.desk_log.extend(logs);
                    Self::trim_log(&mut self.desk_log);
                }
                if ui::ghost_button(h, "🔄 重启资源管理器").clicked() {
                    desktop::restart_explorer();
                    self.desk_log.push("已重启资源管理器".to_string());
                }
            });
        });

        ui::card(ui, "桌面开关", |body| {
            let visible_desk: Vec<&desktop::DeskTweak> = desk.iter().take(300).collect();
            egui::ScrollArea::vertical().id_salt("sa_4").max_height(420.0).show(body, |scroll| {
                let mut last_group = String::new();
                for (i, t) in visible_desk.iter().enumerate() {
                    if t.group != last_group {
                        last_group = t.group.to_string();
                        scroll.add_space(6.0);
                        scroll.label(egui::RichText::new(t.group).strong());
                    }
                    let on = desktop::is_on(t);
                    let mut en = false;
                    let mut rv = false;
                    egui::Grid::new(format!("desk-{}", t.id)).num_columns(4).show(scroll, |g| {
                        if let Some(c) = self.desk_checked.get_mut(i) { g.checkbox(c, ""); }
                        g.label(if on { egui::RichText::new(t.title).strong() } else { egui::RichText::new(t.title) });
                        g.label(egui::RichText::new(t.desc).weak());
                        if on {
                            g.horizontal(|h| {
                                h.colored_label(ui::OK, "已开启");
                                if h.button("还原").clicked() { rv = true; }
                            });
                        } else {
                            g.horizontal(|h| {
                                h.colored_label(ui::TEXT_GRAY, "未开启");
                                if h.button("开启").clicked() { en = true; }
                            });
                        }
                        g.end_row();
                    });
                    if en { pending_enable.push(i); }
                    if rv { pending_revert.push(i); }
                }
            });
            if desk.len() > visible_desk.len() {
                body.label(egui::RichText::new(format!("共 {} 项，当前显示前 {} 项；批量操作仍按全部勾选执行。", desk.len(), visible_desk.len())).weak().size(11.0));
            }
        });

        for i in pending_enable {
            if let Some(t) = desk.get(i) {
                if desktop::set(t, true) { self.desk_log.push(format!("✅ 已开启：{}", t.title)); }
                else { self.desk_log.push(format!("❌ 开启失败：{}", t.title)); }
            }
        }
        for i in pending_revert {
            if let Some(t) = desk.get(i) {
                if desktop::set(t, false) { self.desk_log.push(format!("↩ 已还原：{}", t.title)); }
                else { self.desk_log.push(format!("❌ 还原失败：{}", t.title)); }
            }
        }
        Self::trim_log(&mut self.desk_log);

        if !self.desk_log.is_empty() {
            ui::card(ui, "执行日志", |body| {
                egui::ScrollArea::vertical().id_salt("sa_5").max_height(110.0).show(body, |l| {
                    for line in &self.desk_log {
                        let color = if line.starts_with("✅") || line.starts_with("↩") { ui::OK }
                        else if line.starts_with("❌") { ui::DANGER }
                        else { ui::TEXT_GRAY };
                        l.label(egui::RichText::new(line).color(color).size(12.0));
                    }
                });
            });
        }
    }

    // ---------- 软件优化 ----------
    fn page_software(&mut self, ui: &mut egui::Ui) {
        let tab = self.tab.clone();
        // 切换子页时只重置该页的重型缓存；渲染线程不执行 WMI/PowerShell。
        ui::card(ui, &tab, |body| {
            self.software_panel(body);
        });
    }

    // ---------- 系统维护 ----------
    fn page_maintain(&mut self, ui: &mut egui::Ui) {
        let tab = self.tab.clone();
        match tab.as_str() {
            "垃圾清理" => self.maintain_clean(ui),
            _ => ui::card(ui, &tab, |body| {
                self.maintain_panel(body);
            }),
        }
    }

    fn maintain_clean(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|h| {
            if ui::ghost_button(h, "🔍 扫描").clicked() {
                let total = cleaner::scan_all(&mut self.clean_items);
                self.clean_log.push(format!("扫描完成，可清理约 {}", cleaner::fmt(total)));
                Self::trim_log(&mut self.clean_log);
            }
            if ui::primary_button(h, "✅ 一键清理").clicked() {
                let (freed, errs) = cleaner::clean(&self.clean_items, &mut |s| self.clean_log.push(s));
                self.clean_freed += freed;
                self.clean_log.push(format!("本次共释放 {}，{} 项占用跳过", cleaner::fmt(freed), errs));
                Self::trim_log(&mut self.clean_log);
                cleaner::scan_all(&mut self.clean_items);
            }
            if ui::ghost_button(h, "全选").clicked() { self.clean_items.iter_mut().for_each(|i| i.checked = true); }
            if ui::ghost_button(h, "清空勾选").clicked() { self.clean_items.iter_mut().for_each(|i| i.checked = false); }
        });
        ui.label(format!("累计释放：{}", cleaner::fmt(self.clean_freed)));
        let visible_clean_count = self.clean_items.len().min(300);
        egui::ScrollArea::vertical().id_salt("sa_6").max_height(420.0).show(ui, |scroll| {
            let mut last_group = String::new();
            for item in self.clean_items.iter_mut().take(visible_clean_count) {
                if item.group != last_group {
                    last_group = item.group.clone();
                    scroll.add_space(6.0);
                    scroll.label(egui::RichText::new(item.group.clone()).strong());
                }
                egui::Grid::new(format!("row-{}", item.name)).num_columns(3).show(scroll, |g| {
                    g.checkbox(&mut item.checked, &item.name);
                    g.label(egui::RichText::new(&item.desc).weak());
                    g.label(item.size_text());
                    g.end_row();
                });
            }
        });
        if self.clean_items.len() > visible_clean_count {
            ui.label(egui::RichText::new(format!("共 {} 项，当前显示前 {} 项；清理仍按全部勾选执行。", self.clean_items.len(), visible_clean_count)).weak().size(11.0));
        }
        if !self.clean_log.is_empty() {
            egui::ScrollArea::vertical().id_salt("sa_7").max_height(100.0).show(ui, |l| {
                for line in &self.clean_log { l.label(line); }
            });
        }
    }

    // ---------- 系统修复 ----------
    fn page_repair(&mut self, ui: &mut egui::Ui) {
        let tab = self.tab.clone();
        ui::card(ui, &tab, |body| {
            self.repair_panel(body);
        });
    }

    // ---------- 软件商店 ----------
    const STORE_COLS: usize = 6;

    fn page_store(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().show(ui, |body| {
        ui::card(body, "常用软件一键安装", |body| {
            body.horizontal(|h| {
                h.label("搜索：");
                h.add(egui::TextEdit::singleline(&mut self.app_query).desired_width(220.0));
                h.with_layout(egui::Layout::right_to_left(egui::Align::Center), |r| {
                    if ui::ghost_button(r, "🔄 刷新").clicked() {
                self.app_cat = "全部".to_string();
                self.app_query.clear();
                self.app_filter_key.clear();
            }
                });
            });
            body.add_space(6.0);
            // 分类标签横条
            egui::ScrollArea::horizontal().show(body, |strip| {
                strip.horizontal_wrapped(|h| {
                    for c in appstore::categories() {
                        h.spacing_mut().button_padding.x = 3.0;
                        let active = self.app_cat == c;
                        let btn = h.add(
                            egui::Button::new(egui::RichText::new(c).color(if active { egui::Color32::WHITE } else { ui::TEXT_DARK }))
                                .min_size(egui::Vec2::new(0.0, 28.0))
                                .corner_radius(egui::CornerRadius::same(8))
                                .fill(if active { ui::ACCENT } else { ui::CARD }),
                        );
                        if btn.clicked() {
                            self.app_cat = c.to_string();
                            self.app_filter_key.clear();
                        }
                    }
                });
            });
            body.add_space(8.0);

            let q = self.app_query.trim().to_lowercase();
            let filter_key = format!("{}\u{1}{}", self.app_cat, q);
            if filter_key != self.app_filter_key {
                self.app_filtered = self.app_catalog.iter().enumerate()
                    .filter(|(_, a)| self.app_cat == "全部" || a.category == self.app_cat)
                    .filter(|(_, a)| q.is_empty() || a.name.to_lowercase().contains(&q) || a.category.to_lowercase().contains(&q))
                    .map(|(i, _)| i)
                    .take(100)
                    .collect();
                self.app_filter_key = filter_key;
            }
            let list = self.app_filtered.as_slice();
            body.label(egui::RichText::new(format!("共 {} 款软件，当前显示前 {} 款", list.len(), list.len())).weak().size(11.0));
            body.add_space(6.0);
            let gap_x = 10.0;
            let gap_y = 10.0;
            let avail = body.available_width();
            let card_w = ((avail - gap_x * (Self::STORE_COLS - 1) as f32) / Self::STORE_COLS as f32).floor();
            let card_h = 58.0;
            let mut app_act: Option<(usize, StoreAct)> = None;
            egui::Grid::new("store-app-grid")
                .num_columns(Self::STORE_COLS)
                .spacing(egui::Vec2::new(gap_x, gap_y))
                .min_col_width(card_w)
                .max_col_width(card_w)
                .show(body, |g| {
                    for (i, idx) in list.iter().enumerate() {
                        let a = &self.app_catalog[*idx];
                        if let Some(act) = self.store_app_card(g, a, card_w, card_h) {
                            app_act = Some((*idx, act));
                        }
                        if (i + 1) % Self::STORE_COLS == 0 { g.end_row(); }
                    }
                    if list.len() % Self::STORE_COLS != 0 { g.end_row(); }
                });
            if let Some((idx, act)) = app_act {
                match act {
                    StoreAct::Install => {
                        let a = self.app_catalog[idx].clone();
                        let line = appstore::install(&a);
                        self.maint_log_mut().push(line);
                    }
                    StoreAct::Web => {
                        reg::open_url(self.app_catalog[idx].url);
                    }
                    _ => {}
                }
            }
        });

        body.add_space(10.0);
        ui::card(body, "开源精选（Komi / GitHub）", |body| {
            body.horizontal(|h| {
                h.label("搜索：");
                h.add(egui::TextEdit::singleline(&mut self.store_query).desired_width(220.0));
                if ui::ghost_button(h, "🔄 重新加载").clicked() {
                    self.komi_net.reset();
                    self.komi_net_applied = false;
                }
            });
            // 联网刷新放到后台线程，避免点一次“重新加载”界面冻结十几秒。
            self.komi_net.load(body.ctx(), store::fetch_catalog);
            if let Some(res) = self.komi_net.get() {
                if !self.komi_net_applied {
                    self.komi_net_applied = true;
                    match res {
                        Some(list) if !list.is_empty() => {
                            self.catalog = list;
                            self.komi_offline = false;
                            self.komi_ver = self.komi_ver.wrapping_add(1);
                        }
                        _ => { self.komi_offline = true; }
                    }
                }
            }
            let q = self.store_query.trim().to_lowercase();
            // 关键：把目录版本号并入缓存键，否则初始 q 与缓存键都是空串，
            // 筛选永远不会执行，界面就会出现“共 0 个”的空列表。
            let kmi_key = format!("{}\u{1}{}", self.komi_ver, q);
            if kmi_key != self.komi_filter_key {
                self.komi_filtered = self.catalog.iter()
                    .filter(|r| q.is_empty() || r.name.to_lowercase().contains(&q) || r.description.to_lowercase().contains(&q))
                    .take(120)
                    .cloned()
                    .collect();
                self.komi_filter_key = kmi_key;
            }
            let filtered = self.komi_filtered.as_slice();
            let src_note = if self.komi_net.started() && !self.komi_net_applied {
                "（正在联网刷新…）"
            } else if self.komi_offline {
                "（GitHub 连接失败，已使用内置离线目录）"
            } else {
                "（已联网刷新）"
            };
            body.label(egui::RichText::new(format!("共 {} 个 Windows 开源应用，当前显示前 {} 个{}", filtered.len(), filtered.len(), src_note)).weak().size(11.0));
            body.add_space(6.0);
            let gap_x = 10.0;
            let gap_y = 10.0;
            let avail = body.available_width();
            let card_w = ((avail - gap_x * (Self::STORE_COLS - 1) as f32) / Self::STORE_COLS as f32).floor();
            let card_h = 58.0;
            let mut komi_act: Option<(usize, StoreAct)> = None;
            egui::Grid::new("komi-app-grid")
                .num_columns(Self::STORE_COLS)
                .spacing(egui::Vec2::new(gap_x, gap_y))
                .min_col_width(card_w)
                .max_col_width(card_w)
                .show(body, |g| {
                    for (i, r) in filtered.iter().enumerate() {
                        if let Some(act) = self.store_komi_card(g, r, card_w, card_h) {
                            komi_act = Some((i, act));
                        }
                        if (i + 1) % Self::STORE_COLS == 0 { g.end_row(); }
                    }
                    if filtered.len() % Self::STORE_COLS != 0 { g.end_row(); }
                });
            if let Some((i, act)) = komi_act {
                let r = filtered[i].clone();
                match act {
                    StoreAct::Home => reg::open_url(&r.html_url),
                    StoreAct::Download => self.download_repo(&r),
                    _ => {}
                }
            }
        });
        });
    }

    /// 常用软件卡片：首字徽标 + 名称/分类 + 安装/官网；固定尺寸，按钮贴底。
    fn store_app_card(&self, ui: &mut egui::Ui, a: &appstore::App, card_w: f32, card_h: f32) -> Option<StoreAct> {
        let mut act = None;
        ui.allocate_ui_with_layout(
            egui::Vec2::new(card_w, card_h),
            egui::Layout::top_down(egui::Align::Min),
            |f| {
                egui::Frame::default()
                    .fill(ui::CARD)
                    .stroke(egui::Stroke::new(1.0, ui::LINE))
                    .corner_radius(egui::CornerRadius::same(10))
                    .inner_margin(egui::Vec2::new(6.0, 6.0))
                    .show(f, |body| {
                        body.set_min_size(egui::Vec2::new(card_w - 12.0, card_h - 12.0));
                        body.spacing_mut().item_spacing = egui::Vec2::new(0.0, 0.0);
                        let cw = card_w - 18.0;
                        body.horizontal_top(|h| {
                            h.set_height(22.0);
                            h.spacing_mut().item_spacing.x = 4.0;
                            let ch = a.name.chars().next().unwrap_or('·');
                            egui::Frame::default()
                                .fill(ui::ACCENT)
                                .corner_radius(egui::CornerRadius::same(5))
                                .inner_margin(egui::Vec2::new(0.0, 0.0))
                                .show(h, |b| {
                                    b.allocate_ui_with_layout(
                                        egui::Vec2::new(11.0, 22.0),
                                        egui::Layout::centered_and_justified(egui::Direction::TopDown),
                                        |badge| {
                                            badge.label(egui::RichText::new(ch).color(egui::Color32::WHITE).strong().size(9.5));
                                        },
                                    );
                                });
                            h.allocate_ui_with_layout(
                                egui::Vec2::new(cw - 15.0, 22.0),
                                egui::Layout::top_down(egui::Align::Min),
                                |v| {
                                    v.spacing_mut().item_spacing = egui::Vec2::new(0.0, 0.0);
                                    let name: String = a.name.chars().take(18).collect();
                                    v.add(egui::Label::new(egui::RichText::new(name).strong().size(11.5).color(ui::TEXT_DARK)).truncate());
                                    v.label(egui::RichText::new(a.category).size(9.0).color(ui::TEXT_GRAY));
                                },
                            );
                        });

                        body.add_space(4.0);
                        body.horizontal_top(|h| {
                            h.set_height(20.0);
                            h.spacing_mut().item_spacing.x = 4.0;
                            let install_btn = h.add(egui::Button::new("安装")
                                .min_size(egui::Vec2::new(44.0, 20.0))
                                .corner_radius(egui::CornerRadius::same(5))
                                .fill(ui::CARD));
                            if install_btn.clicked() {
                                act = Some(StoreAct::Install);
                            }
                            let web_btn = h.add(egui::Button::new("官网")
                                .min_size(egui::Vec2::new(44.0, 20.0))
                                .corner_radius(egui::CornerRadius::same(5))
                                .fill(ui::CARD));
                            if web_btn.clicked() {
                                act = Some(StoreAct::Web);
                            }
                        });
                    });
            },
        );
        act
    }

    /// 第三方工具外链卡片：只跳转官网下载，不内嵌其程序（合规边界）。
    fn external_card(&self, ui: &mut egui::Ui, title: &str, category: &str, note: &str, url: &str) {
        let card_w = ui.available_width();
        let card_h = 126.0;
        ui.allocate_ui_with_layout(
            egui::Vec2::new(card_w, card_h),
            egui::Layout::top_down(egui::Align::Min),
            |f| {
                egui::Frame::default()
                    .fill(ui::CARD)
                    .stroke(egui::Stroke::new(1.0, ui::LINE))
                    .corner_radius(egui::CornerRadius::same(10))
                    .inner_margin(egui::Vec2::new(12.0, 10.0))
                    .show(f, |card| {
                        card.set_min_size(egui::Vec2::new(card_w, card_h));
                        card.horizontal_top(|h| {
                            h.set_height(38.0);
                            h.allocate_ui_with_layout(
                                egui::Vec2::new(38.0, 38.0),
                                egui::Layout::centered_and_justified(egui::Direction::TopDown),
                                |badge_ui| {
                                    egui::Frame::default()
                                        .fill(ui::ACCENT)
                                        .corner_radius(egui::CornerRadius::same(8))
                                        .inner_margin(egui::Vec2::new(0.0, 0.0))
                                        .show(badge_ui, |b| {
                                            b.label(egui::RichText::new("微").color(egui::Color32::WHITE).strong().size(15.0));
                                        });
                                },
                            );
                            h.add_space(10.0);
                            h.allocate_ui_with_layout(
                                egui::Vec2::new((h.available_width() - 48.0).max(120.0), 38.0),
                                egui::Layout::top_down(egui::Align::Min),
                                |v| {
                                    v.add(egui::Label::new(egui::RichText::new(title).strong().size(13.0).color(ui::TEXT_DARK)).wrap());
                                    v.add_space(3.0);
                                    v.label(egui::RichText::new(category).size(10.0).color(ui::TEXT_GRAY));
                                },
                            );
                        });
                        card.add_space(7.0);
                        card.add(egui::Label::new(egui::RichText::new(note).size(10.0).color(ui::TEXT_GRAY).weak()).wrap());
                        card.add_space(8.0);
                        if ui::ghost_button(card, "🌐 打开官网下载").clicked() {
                            reg::open_url(url);
                        }
                    });
            },
        );
    }

    /// Komi 开源仓库卡片。
    fn store_komi_card(&self, ui: &mut egui::Ui, r: &KomiRepo, card_w: f32, card_h: f32) -> Option<StoreAct> {
        let mut act = None;
        ui.allocate_ui_with_layout(
            egui::Vec2::new(card_w, card_h),
            egui::Layout::top_down(egui::Align::Min),
            |f| {
                egui::Frame::default()
                    .fill(ui::CARD)
                    .stroke(egui::Stroke::new(1.0, ui::LINE))
                    .corner_radius(egui::CornerRadius::same(10))
                    .inner_margin(egui::Vec2::new(6.0, 6.0))
                    .show(f, |body| {
                        body.set_min_size(egui::Vec2::new(card_w - 12.0, card_h - 12.0));
                        body.spacing_mut().item_spacing = egui::Vec2::new(0.0, 0.0);
                        let cw = card_w - 18.0;
                        body.horizontal_top(|h| {
                            h.set_height(22.0);
                            h.spacing_mut().item_spacing.x = 4.0;
                            let ch = r.name.chars().next().unwrap_or('·');
                            egui::Frame::default()
                                .fill(ui::NAV_BG)
                                .corner_radius(egui::CornerRadius::same(5))
                                .inner_margin(egui::Vec2::new(0.0, 0.0))
                                .show(h, |b| {
                                    b.allocate_ui_with_layout(
                                        egui::Vec2::new(11.0, 22.0),
                                        egui::Layout::centered_and_justified(egui::Direction::TopDown),
                                        |badge| {
                                            badge.label(egui::RichText::new(ch).color(egui::Color32::WHITE).strong().size(9.5));
                                        },
                                    );
                                });
                            h.allocate_ui_with_layout(
                                egui::Vec2::new(cw - 15.0, 22.0),
                                egui::Layout::top_down(egui::Align::Min),
                                |v| {
                                    v.spacing_mut().item_spacing = egui::Vec2::new(0.0, 0.0);
                                    let name: String = r.name.chars().take(18).collect();
                                    v.add(egui::Label::new(egui::RichText::new(name).strong().size(11.5).color(ui::TEXT_DARK)).truncate());
                                    v.label(egui::RichText::new(format!("⭐ {}  🍴 {}", r.stargazers_count, r.forks_count)).size(9.0).color(ui::TEXT_GRAY));
                                },
                            );
                        });
                        body.add_space(4.0);
                        body.horizontal_top(|h| {
                            h.set_height(20.0);
                            h.spacing_mut().item_spacing.x = 4.0;
                            let home_btn = h.add(egui::Button::new("主页")
                                .min_size(egui::Vec2::new(44.0, 20.0))
                                .corner_radius(egui::CornerRadius::same(5))
                                .fill(ui::CARD));
                            if home_btn.clicked() { act = Some(StoreAct::Home); }
                            let download_btn = h.add(egui::Button::new("下载")
                                .min_size(egui::Vec2::new(44.0, 20.0))
                                .corner_radius(egui::CornerRadius::same(5))
                                .fill(ui::CARD));
                            if download_btn.clicked() { act = Some(StoreAct::Download); }
                        });
                    });
            },
        );
        act
    }

    fn download_repo(&self, r: &KomiRepo) {
        let tag = r.platform_releases.as_ref().and_then(|p| p.windows.as_ref()).map(|w| w.tag.clone());
        match tag {
            Some(tag) => {
                let assets = store::fetch_assets(&r.full_name, &tag);
                match store::pick_windows_asset(&assets) {
                    Some(a) => reg::open_url(&a.browser_download_url),
                    None => reg::open_url(&format!("{}/releases", r.html_url)),
                }
            }
            None => reg::open_url(&r.html_url),
        }
    }

    // ---------- 关于 ----------
    fn page_about(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().show(ui, |body| {
            ui::card(body, "关于本软件", |body| {
                body.label("极速优化大师 V2027.03.25 · Rust 原生轻量开源版");
                body.label("署名：风影 · 无授权加锁 / 全部功能免费开放");
                body.label(egui::RichText::new("定位：把系统优化、软件修复、系统维护、系统修复四类常用工具合到一个窗口。").weak());
                body.label(egui::RichText::new("承蒙各位关照，软件持续打磨，愿与诸君长久相伴。").weak());
            });
            #[cfg(feature = "donate")]
            {
                self.ensure_qr(body.ctx());
                ui::card(body, "支持作者", |body| {
                    body.vertical_centered(|v| {
                        let qr_size = 176.0;
                        let gap = 40.0;
                        let card_w = qr_size + 24.0;
                        let group_w = card_w * 3.0 + gap * 2.0;
                        v.allocate_ui_with_layout(
                            egui::Vec2::new(group_w, 248.0),
                            egui::Layout::left_to_right(egui::Align::Center),
                            |h| {
                                Self::about_qr_sized(h, &self.donate_wechat, "微信支付", qr_size);
                                h.add_space(gap);
                                Self::about_qr_sized(h, &self.donate_alipay, "支付宝", qr_size);
                                h.add_space(gap);
                                Self::about_qr_sized(h, &self.donate_douyin, "抖音", qr_size);
                            },
                        );
                        v.add_space(12.0);
                        v.label(egui::RichText::new("觉得好用，欢迎随缘支持").strong().size(14.0).color(ui::TEXT_DARK));
                        v.add_space(4.0);
                        v.label(egui::RichText::new("捐赠自愿，软件全部功能不受影响，你的认可是持续更新的动力").weak().size(10.0).color(ui::TEXT_GRAY));
                    });
                });
            }
            ui::card(body, "功能来源 / 致谢", |body| {
                for s in [
                    "krezio/roomy —— 垃圾清理目录思路（MIT）",
                    "memreduct —— 工作集释放 / 备用列表清理思路",
                    "Komi Store —— GitHub 开源应用目录",
                    "egui/eframe · sysinfo · ureq · serde · winreg（Rust 生态）",
                ] { body.label(format!("· {s}")); }
            });
            ui::card(body, "合规声明", |body| {
                body.label("本软件不包含系统激活、破解或绕过授权功能；Windows 版权请通过微软官方渠道获取。第三方磁盘分区 / 卸载 / 美化等引擎未内嵌进单 exe，按需调用外部程序；所有优化项重启后保持生效。");
            });
        });
    }

    #[cfg(feature = "donate")]
    fn png_bytes(which: &str) -> Option<&'static [u8]> {
        match which {
            "wechat" => Some(include_bytes!("../assets/qr_wechat.png")),
            "alipay" => Some(include_bytes!("../assets/qr_alipay.png")),
            "douyin" => Some(include_bytes!("../assets/qr_douyin.png")),
            _ => None,
        }
    }
    #[cfg(not(feature = "donate"))]
    fn png_bytes(_which: &str) -> Option<&'static [u8]> {
        None
    }

    fn decode_png(bytes: &[u8]) -> Option<egui::ColorImage> {
        let img = image::load_from_memory(bytes).ok()?;
        let rgba = img.to_rgba8();
        let w = rgba.width() as usize;
        let h = rgba.height() as usize;
        Some(egui::ColorImage::from_rgba_unmultiplied([w, h], &rgba))
    }

    fn load_qr(ctx: &egui::Context, id: &str, which: &str) -> Option<egui::TextureHandle> {
        let bytes = Self::png_bytes(which)?;
        let img = Self::decode_png(bytes)?;
        Some(ctx.load_texture(id, img, egui::TextureOptions::default()))
    }

    fn ensure_qr(&mut self, ctx: &egui::Context) {
        if self.donate_wechat.is_none() { self.donate_wechat = Self::load_qr(ctx, "qr_wechat", "wechat"); }
        if self.donate_alipay.is_none() { self.donate_alipay = Self::load_qr(ctx, "qr_alipay", "alipay"); }
        if self.donate_douyin.is_none() { self.donate_douyin = Self::load_qr(ctx, "qr_douyin", "douyin"); }
    }
}

impl App {
    fn engine_by_id(&self, id: &str) -> Option<engines::Engine> {
        engines::catalog().into_iter().find(|e| e.id == id)
    }

    fn offline_driver_root(&self) -> String {
        let exe = std::env::current_exe().ok();
        let mut bases: Vec<std::path::PathBuf> = Vec::new();
        if let Some(e) = &exe {
            let mut cur = e.parent().map(|p| p.to_path_buf());
            for _ in 0..3 {
                if let Some(c) = cur.take() {
                    bases.push(c.clone());
                    cur = c.parent().map(|p| p.to_path_buf());
                }
            }
        }
        for b in bases {
            let c = b.join("assets").join("offline-drivers");
            if c.exists() {
                return c.to_string_lossy().into_owned();
            }
        }
        "assets\\offline-drivers".into()
    }

    fn placeholder(&self, body: &mut egui::Ui, detail: &str) {
        body.label(egui::RichText::new("该功能入口已保留，具体动作随后续版本完善。").weak());
        if !detail.is_empty() {
            body.label(egui::RichText::new(detail).weak());
        }
    }

    // ---------- 软件优化 ----------
    fn software_panel(&mut self, body: &mut egui::Ui) {
        match self.tab.as_str() {
            "缩略图修复" => {
                body.horizontal(|h| {
                    if ui::primary_button(h, "🔧 修复缩略图与图标缓存").clicked() {
                        let log = tools::fix_thumbnails();
                        self.sw_log_mut().extend(log);
                    }
                });
                self.print_log(body, self.sw_log_current());
            }
            "Edge 优化" => {
                body.horizontal(|h| {
                    if ui::primary_button(h, "🧹 关闭广告/推荐/侧边栏/后台常驻").clicked() {
                        self.sw_log_mut().extend(tools::edge_optimize());
                    }
                    if ui::ghost_button(h, "🔌 停用后台更新服务").clicked() {
                        self.sw_log_mut().extend(tools::edge_services(true));
                    }
                    if ui::ghost_button(h, "↩ 恢复 Edge 默认").clicked() {
                        self.sw_log_mut().extend(tools::edge_revert());
                        self.sw_log_mut().extend(tools::edge_services(false));
                    }
                });
                body.label(egui::RichText::new("停用更新服务后 Edge 不会自动升级；需要更新时点「恢复默认」。").weak());
                self.print_log(body, self.sw_log_current());
            }
            "开机启动项" => {
                if !self.startup_loaded {
                    let ctx = body.ctx().clone();
                    body.ctx().request_repaint();
                    std::thread::spawn(move || {
                        let items = startup::list();
                        STARTUP_RESULT.lock().unwrap().replace(items);
                        ctx.request_repaint();
                    });
                    self.startup_loaded = true;
                }
                if let Ok(mut slot) = STARTUP_RESULT.lock() {
                    if let Some(items) = slot.take() {
                        self.startup = items;
                        self.startup_checked = vec![false; self.startup.len()];
                    }
                }
                if self.startup_checked.len() != self.startup.len() {
                    self.startup_checked = vec![false; self.startup.len()];
                }
                if self.startup.is_empty() {
                    body.label("正在读取开机启动项…");
                    self.print_log(body, self.sw_log_current());
                    return;
                }
                let startup: Vec<StartupItem> = self.startup.iter().take(300).cloned().collect();
                let mut pending_disable = false;
                let mut pending_enable = false;

                body.horizontal(|h| {
                    if ui::primary_button(h, "🚫 禁用选中").clicked() { pending_disable = true; }
                    if ui::ghost_button(h, "✅ 启用选中").clicked() { pending_enable = true; }
                    if ui::ghost_button(h, "✅ 勾选建议").clicked() {
                        for (i, it) in startup.iter().enumerate() {
                            if let Some(c) = self.startup_checked.get_mut(i) {
                                *c = it.enabled && !it.suggestion.is_empty();
                            }
                        }
                    }
                    if ui::ghost_button(h, "全选").clicked() { self.startup_checked.iter_mut().for_each(|c| *c = true); }
                    if ui::ghost_button(h, "清空勾选").clicked() { self.startup_checked.iter_mut().for_each(|c| *c = false); }
                });
                body.label(format!("共 {} 个开机启动项，当前显示前 {} 个；禁用前已记档，可随时启用回来。", self.startup.len(), startup.len()));
                egui::ScrollArea::vertical().id_salt("sa_8").max_height(420.0).show(body, |scroll| {
                    for (i, it) in startup.iter().enumerate() {
                        egui::Frame::group(scroll.style()).inner_margin(egui::Vec2::new(10.0, 6.0)).show(scroll, |f| {
                            f.horizontal(|h| {
                                if let Some(c) = self.startup_checked.get_mut(i) { h.checkbox(c, ""); }
                                h.label(egui::RichText::new(&it.name).strong().size(12.0));
                                h.label(egui::RichText::new(&it.location).size(10.0).color(ui::TEXT_GRAY));
                                let st = if it.enabled { egui::RichText::new("启用").color(ui::OK) } else { egui::RichText::new("已禁用").color(ui::TEXT_GRAY) };
                                h.label(st);
                                if !it.suggestion.is_empty() {
                                    h.label(egui::RichText::new(&it.suggestion).size(10.0).color(ui::DANGER));
                                }
                            });
                            f.label(egui::RichText::new(&it.command).weak().size(10.0));
                        });
                    }
                });

                if pending_disable {
                    let picked: Vec<StartupItem> = startup.iter().enumerate()
                        .filter(|(i, _)| self.startup_checked.get(*i).copied().unwrap_or(false))
                        .map(|(_, x)| x.clone()).collect();
                    for l in startup::disable(&picked) { self.sw_log_mut().push(l); }
                    self.startup_loaded = false;
                    self.startup.clear();
                    self.startup_checked.clear();
                }
                if pending_enable {
                    let picked: Vec<StartupItem> = startup.iter().enumerate()
                        .filter(|(i, _)| self.startup_checked.get(*i).copied().unwrap_or(false))
                        .map(|(_, x)| x.clone()).collect();
                    for l in startup::enable(&picked) { self.sw_log_mut().push(l); }
                    self.startup_loaded = false;
                    self.startup.clear();
                    self.startup_checked.clear();
                }
                self.print_log(body, self.sw_log_current());
            }
            "安卓应用" => {
                body.label("通过 ApkStart 引擎在本机安装/运行安卓应用（红果漫剧等）。");
                body.horizontal(|h| {
                    if ui::primary_button(h, "📱 启动 ApkStart").clicked() {
                        if let Some(e) = self.engine_by_id("apkstart") {
                            self.sw_log_mut().push(engines::launch(&e));
                        }
                    }
                });
                self.print_log(body, self.sw_log_current());
            }
            "设计软件断网" => {
                self.design_apps.load(body.ctx(), || features::design_apps());
                let all_apps = self.design_apps.get().unwrap_or_default();
                let apps: Vec<(String, String)> = all_apps.iter().take(120).cloned().collect();
                if !apps.is_empty() {
                    let apps_clone = apps.clone();
                    self.design_blocked.load(body.ctx(), move || features::firewall_blocked_batch(&apps_clone));
                }
                let blocked_cache = self.design_blocked.get().unwrap_or_default();
                if all_apps.is_empty() {
                    body.label("未检测到已安装的 AutoCAD / Adobe / 天正 / 浩辰设计软件，可手动选择 EXE。");
                } else if all_apps.len() > apps.len() {
                    body.label(egui::RichText::new(format!("共检测到 {} 个程序，当前显示前 {} 个；可手动选择 EXE 处理未列出的程序。", all_apps.len(), apps.len())).weak());
                }
                body.add_space(6.0);
                ui::card(body, "手动选择程序", |c| {
                    c.horizontal(|h| {
                        h.label("EXE：");
                        h.add(egui::TextEdit::singleline(&mut self.manual_exe).desired_width(360.0));
                        if ui::ghost_button(h, "浏览…").clicked() {
                            if let Some(p) = rfd::FileDialog::new().add_filter("程序", &["exe"]).pick_file() {
                                self.manual_exe = p.to_string_lossy().into_owned();
                                self.manual_exe_name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                            }
                        }
                    });
                    c.horizontal(|h| {
                        if ui::primary_button(h, "🚫 阻断该程序联网").clicked() {
                            let exe = self.manual_exe.clone();
                            let name = if self.manual_exe_name.is_empty() { exe.clone() } else { self.manual_exe_name.clone() };
                            self.sw_log_mut().push(features::firewall_block_exe(&exe, &name));
                            self.design_blocked.reset();
                        }
                        if ui::ghost_button(h, "↩ 恢复该程序联网").clicked() {
                            let exe = self.manual_exe.clone();
                            self.sw_log_mut().push(features::firewall_restore_exe(&exe));
                            self.design_blocked.reset();
                        }
                        h.add_space(10.0);
                        if ui::ghost_button(h, "↩ 恢复全部联网").clicked() {
                            self.sw_log_mut().push(features::firewall_restore());
                            self.design_apps.reset();
                            self.design_blocked.reset();
                        }
                    });
                });
                body.add_space(6.0);
                let available_w = body.available_width();
                let gap = 12.0;
                let card_w = ((available_w - gap) / 2.0).max(300.0);
                // 名称、路径、状态+操作三行紧贴排布，卡片高度只给内容所需，底部不留空白。
                let card_h = 66.0;
                let rows = (apps.len() + 1) / 2;
                let needed_h = rows as f32 * (card_h + 8.0);
                let list_h = (needed_h + 4.0).min((body.available_height() - 28.0).max(140.0));
                egui::ScrollArea::vertical()
                    .max_height(list_h)
                    .auto_shrink([false, true])
                    .show(body, |scroll| {
                        scroll.set_min_width(available_w);
                        egui::Grid::new("design-app-grid")
                            .num_columns(2)
                            .spacing(egui::Vec2::new(gap, 8.0))
                            .min_col_width(card_w)
                            .show(scroll, |g| {
                                for (idx, (name, path)) in apps.iter().enumerate() {
                                    let name = name.clone();
                                    let path = path.clone();
                                    let blocked = blocked_cache.get(idx).copied().unwrap_or(false);
                                    g.allocate_ui_with_layout(
                                        egui::Vec2::new(card_w, card_h),
                                        egui::Layout::top_down(egui::Align::Min),
                                        |f| {
                                            egui::Frame::group(f.style())
                                                .inner_margin(egui::Vec2::new(10.0, 6.0))
                                                .show(f, |card| {
                                                    card.set_min_size(egui::Vec2::new(card_w, card_h));
                                                    card.add(egui::Label::new(
                                                        egui::RichText::new(&name).strong().size(13.0),
                                                    ).wrap().truncate());
                                                    card.add_space(1.0);
                                                    card.add(egui::Label::new(
                                                        egui::RichText::new(&path).size(10.0).weak(),
                                                    ).wrap().truncate());
                                                    card.add_space(2.0);
                                                    card.horizontal_top(|h| {
                                                        h.set_height(22.0);
                                                        let status = if blocked {
                                                            egui::RichText::new("● 已阻断联网").color(ui::DANGER)
                                                        } else {
                                                            egui::RichText::new("● 可联网").color(ui::OK)
                                                        };
                                                        h.add(egui::Label::new(status).wrap_mode(egui::TextWrapMode::Extend));
                                                        h.add_space(18.0);
                                                        if !blocked {
                                                            if ui::ghost_button(h, "🚫 阻断联网").clicked() {
                                                                self.sw_log_mut().push(features::firewall_block(&name, &path));
                                                                self.design_apps.reset();
                                                                self.design_blocked.reset();
                                                            }
                                                        } else {
                                                            if ui::ghost_button(h, "↩ 恢复联网").clicked() {
                                                                self.sw_log_mut().push(features::firewall_restore_one(&name, &path));
                                                                self.design_apps.reset();
                                                                self.design_blocked.reset();
                                                            }
                                                        }
                                                    });
                                                });
                                        },
                                    );
                                    if idx % 2 == 1 { g.end_row(); }
                                }
                                if apps.len() % 2 == 1 { g.end_row(); }
                            });
                    });
                body.add_space(6.0);
                body.label(egui::RichText::new("阻断按单个 exe 全路径写入 Windows 防火墙出站规则；可单条恢复，也可一键恢复全部；规则生效需管理员权限。").weak());
                self.print_log(body, self.sw_log_current());
            }
            "CAD 缺字体修复" => {
                self.cad_fonts.load(body.ctx(), features::cad_fonts);
                let cad_fonts = self.cad_fonts.get().unwrap_or_default();
                for line in &cad_fonts { body.label(line); }
                body.add_space(6.0);
                ui::card(body, "一键安装自动替换插件", |c| {
                    c.horizontal(|h| {
                        h.label("CAD 目录：");
                        h.add(egui::TextEdit::singleline(&mut self.cad_fix_dir).desired_width(340.0));
                        if ui::ghost_button(h, "浏览…").clicked() {
                            if let Some(p) = rfd::FileDialog::new().pick_folder() {
                                self.cad_fix_dir = p.to_string_lossy().into_owned();
                            }
                        }
                    });
                    c.horizontal(|h| {
                        h.label("替换字体：");
                        h.add(egui::TextEdit::singleline(&mut self.cad_fix_font).desired_width(180.0));
                        h.label(egui::RichText::new("默认宋体 simsun.ttf；也可使用微软雅黑 msyh.ttc、黑体 simhei.ttf。").weak());
                    });
                    c.horizontal(|h| {
                        if ui::primary_button(h, "⚙ 一键修复").clicked() {
                            let dir = self.cad_fix_dir.clone();
                            let font = self.cad_fix_font.clone();
                            let msg = features::cad_font_fix_install(&dir, &font);
                            self.cad_fix_log.push(msg.clone());
                            Self::trim_log(&mut self.cad_fix_log);
                            self.sw_log_mut().push(msg);
                        }
                        if ui::ghost_button(h, "↩ 卸载插件").clicked() {
                            let dir = self.cad_fix_dir.clone();
                            let msg = features::cad_font_fix_uninstall(&dir);
                            self.cad_fix_log.push(msg.clone());
                            Self::trim_log(&mut self.cad_fix_log);
                            self.sw_log_mut().push(msg);
                        }
                    });
                    c.label(egui::RichText::new("插件会写入 CAD 支持目录并通过 acaddoc.lsp 自动加载；打开图纸时在后台替换缺失字体，不直接修改 DWG 原图。").weak());
                });
                ui::card(body, "修复日志", |c| {
                    if self.cad_fix_log.is_empty() {
                        c.label(egui::RichText::new("尚未执行修复；点击“一键修复”或“卸载插件”后，结果会显示在这里。").weak());
                    } else {
                        egui::ScrollArea::vertical().id_salt("sa_9").max_height(150.0).show(c, |l| {
                            for line in &self.cad_fix_log {
                                let color = if line.starts_with("✅") || line.starts_with("✓") || line.starts_with("↩") {
                                    ui::OK
                                } else if line.starts_with("❌") || line.contains("失败") || line.contains("错误") {
                                    ui::DANGER
                                } else {
                                    ui::TEXT_GRAY
                                };
                                l.label(egui::RichText::new(line).color(color).size(12.0));
                            }
                        });
                    }
                });
            }
            "燕秀 → 天正T30" => {
                body.label(egui::RichText::new("把燕秀工具箱挂进天正 T30 专用配置档 TArch30V2：写启动组 / 受信任路径 / 菜单，并同步 .arg 快照防止天正启动时覆盖。").weak());
                if self.yanxiu.yanxiu_dir.is_empty() {
                    if let Some(d) = yanxiu::detect_yanxiu() { self.yanxiu.yanxiu_dir = d; }
                }
                if self.yanxiu.t30_dir.is_empty() {
                    if let Some(d) = yanxiu::detect_t30() { self.yanxiu.t30_dir = d; }
                }
                let mut pick_yx = false;
                let mut pick_t30 = false;
                body.horizontal(|h| {
                    h.label("燕秀目录：");
                    h.add(egui::TextEdit::singleline(&mut self.yanxiu.yanxiu_dir).desired_width(320.0));
                    if ui::ghost_button(h, "浏览…").clicked() { pick_yx = true; }
                });
                body.horizontal(|h| {
                    h.label("天正 T30 目录：");
                    h.add(egui::TextEdit::singleline(&mut self.yanxiu.t30_dir).desired_width(320.0));
                    if ui::ghost_button(h, "浏览…").clicked() { pick_t30 = true; }
                });
                body.horizontal(|h| {
                    h.label("CAD 配置档：");
                    egui::ComboBox::from_id_salt("yx-ac-key")
                        .selected_text(match yanxiu::AC_KEY_OPTIONS.iter().find(|(_, k)| *k == self.yanxiu.ac_key) { Some((l, _)) => *l, None => &self.yanxiu.ac_key })
                        .show_ui(h, |cb| {
                            for (label, key) in yanxiu::AC_KEY_OPTIONS {
                                cb.selectable_value(&mut self.yanxiu.ac_key, key.to_string(), *label);
                            }
                        });
                });
                if pick_yx {
                    if let Some(p) = rfd::FileDialog::new().pick_folder() { self.yanxiu.yanxiu_dir = p.to_string_lossy().into_owned(); }
                }
                if pick_t30 {
                    if let Some(p) = rfd::FileDialog::new().pick_folder() { self.yanxiu.t30_dir = p.to_string_lossy().into_owned(); }
                }
                let installed = yanxiu::is_installed(&self.yanxiu);
                body.label(egui::RichText::new(
                    format!("当前状态：{}", if installed { "已挂载燕秀工具箱" } else { "尚未挂载" })
                ).color(if installed { ui::OK } else { ui::TEXT_GRAY }));

                let mut apply = false;
                let mut restore = false;
                let mut open_dir = false;
                body.horizontal(|h| {
                    if ui::primary_button(h, "⚙ 一键配置").clicked() { apply = true; }
                    if ui::ghost_button(h, "♻ 还原备份").clicked() { restore = true; }
                    if ui::ghost_button(h, "📂 打开备份目录").clicked() { open_dir = true; }
                });
                if apply {
                    let opts = self.yanxiu.clone();
                    let res = yanxiu::apply(&opts, |m| self.sw_log_mut().push(m));
                    match res {
                        Ok(msg) => self.sw_log_mut().push(format!("✅ {msg}")),
                        Err(e) => self.sw_log_mut().push(format!("❌ {e}")),
                    }
                }
                if restore {
                    let opts = self.yanxiu.clone();
                    let msg = yanxiu::restore(&opts, |m| self.sw_log_mut().push(m));
                    self.sw_log_mut().push(format!("✅ {msg}"));
                }
                if open_dir {
                    reg::open_dir(&yanxiu::backup_root().to_string_lossy());
                }
                self.print_log(body, self.sw_log_current());
            }
            "开机服务" => {
                self.svcs.load(body.ctx(), || features::services());
                let all_svcs = self.svcs.get().unwrap_or_default();
                if self.svc_checked.len() != all_svcs.len() {
                    self.svc_checked = vec![false; all_svcs.len()];
                }
                let svcs: Vec<&features::Svc> = all_svcs.iter().take(300).collect();
                let mut pending_disable = false;
                body.horizontal(|h| {
                    if ui::primary_button(h, "🚫 禁用选中服务").clicked() { pending_disable = true; }
                    if ui::ghost_button(h, "✅ 勾选推荐").clicked() {
                        let mut picked = 0usize;
                        for (i, s) in all_svcs.iter().enumerate() {
                            if let Some(c) = self.svc_checked.get_mut(i) {
                                let recommend = s.category() == features::SvcCat::Recommend;
                                *c = recommend;
                                if recommend { picked += 1; }
                            }
                        }
                        self.sw_log_mut().push(if picked > 0 {
                            format!("✅ 已勾选 {picked} 个推荐可禁用服务；网络、打印、办公和设计软件依赖均已保留。")
                        } else {
                            "ℹ️ 当前服务列表没有命中推荐禁用项；网络、打印、办公和设计软件依赖保持不动。".into()
                        });
                    }
                    if ui::ghost_button(h, "全选").clicked() { self.svc_checked.iter_mut().for_each(|c| *c = true); }
                    if ui::ghost_button(h, "清空勾选").clicked() { self.svc_checked.iter_mut().for_each(|c| *c = false); }
                });
                body.label(egui::RichText::new(format!("共 {} 个服务，当前显示前 {} 个；绿标「推荐可禁用」为第三方更新器/遥测等公认低风险项；灰标「系统关键」请勿停用；黄标「谨慎」请确认后再禁。", all_svcs.len(), svcs.len())).weak());
                egui::ScrollArea::vertical().id_salt("sa_10").max_height(420.0).show(body, |scroll| {
                    for (i, s) in svcs.iter().enumerate() {
                        let name = s.name.clone();
                        let (tag, color) = match s.category() {
                            features::SvcCat::Recommend => ("推荐可禁用", ui::OK),
                            features::SvcCat::Keep => ("系统关键", ui::TEXT_GRAY),
                            features::SvcCat::Caution => ("谨慎", egui::Color32::from_rgb(180, 120, 0)),
                        };
                        egui::Frame::group(scroll.style()).inner_margin(egui::Vec2::new(10.0, 6.0)).show(scroll, |f| {
                            f.horizontal(|h| {
                                if let Some(c) = self.svc_checked.get_mut(i) { h.checkbox(c, ""); }
                                h.label(egui::RichText::new(&s.display).strong());
                                h.label(egui::RichText::new(tag).color(color));
                                h.label(egui::RichText::new(format!("{} · {} · {}", s.start, s.state, s.name)).weak());
                            });
                            f.horizontal(|h| {
                                if ui::ghost_button(h, "禁用").clicked() {
                                    self.sw_log_mut().push(features::service_set(&name, "disabled"));
                                    self.svcs.reset();
                                }
                                if ui::ghost_button(h, "手动").clicked() {
                                    self.sw_log_mut().push(features::service_set(&name, "manual"));
                                    self.svcs.reset();
                                }
                                if ui::ghost_button(h, "自动").clicked() {
                                    self.sw_log_mut().push(features::service_set(&name, "auto"));
                                    self.svcs.reset();
                                }
                            });
                        });
                    }
                });
                if pending_disable {
                    for (i, s) in all_svcs.iter().enumerate() {
                        if self.svc_checked.get(i).copied().unwrap_or(false) {
                            self.sw_log_mut().push(features::service_set(&s.name, "disabled"));
                        }
                    }
                    self.svcs.reset();
                }
                self.print_log(body, self.sw_log_current());
            }
            "图片转 ICO" => {
                const SIZES: [u32; 7] = [16, 24, 32, 48, 64, 128, 256];
                body.label("PNG / JPG / BMP / GIF / TIFF → Windows 图标（.ico），一个文件写入 16~256 多尺寸，全部本机完成。");
                let mut pick_src = false;
                let mut pick_dst = false;
                body.horizontal(|h| {
                    h.label("源图片：");
                    h.label(egui::RichText::new(if self.ico_src.is_empty() { "（未选择）" } else { &self.ico_src }).weak());
                    if ui::ghost_button(h, "浏览…").clicked() { pick_src = true; }
                });
                body.horizontal(|h| {
                    h.label("输出 ICO：");
                    h.label(egui::RichText::new(if self.ico_dst.is_empty() { "（未指定）" } else { &self.ico_dst }).weak());
                    if ui::ghost_button(h, "另存为…").clicked() { pick_dst = true; }
                });
                body.horizontal_wrapped(|h| {
                    h.label("图标尺寸：");
                    for (i, &s) in SIZES.iter().enumerate() {
                        if let Some(c) = self.ico_sizes.get_mut(i) { h.checkbox(c, s.to_string()); }
                    }
                });
                body.horizontal(|h| {
                    h.checkbox(&mut self.ico_recursive, "包含子文件夹");
                    h.checkbox(&mut self.ico_overwrite, "覆盖同名 ico");
                });
                let mut conv = false;
                let mut batch = false;
                let mut open_dir = false;
                body.horizontal(|h| {
                    if ui::primary_button(h, "🔄 转换为 ICO").clicked() { conv = true; }
                    if ui::ghost_button(h, "📁 批量转换整个文件夹").clicked() { batch = true; }
                    if ui::ghost_button(h, "📂 打开输出目录").clicked() { open_dir = true; }
                });
                if pick_src {
                    if let Some(p) = rfd::FileDialog::new()
                        .add_filter("图片", &["png", "jpg", "jpeg", "bmp", "gif", "tif", "tiff"])
                        .pick_file()
                    {
                        self.ico_src = p.to_string_lossy().into_owned();
                        self.ico_dst = p.with_extension("ico").to_string_lossy().into_owned();
                    }
                }
                if pick_dst {
                    if let Some(p) = rfd::FileDialog::new()
                        .set_file_name("icon.ico")
                        .add_filter("Windows 图标", &["ico"])
                        .save_file()
                    {
                        self.ico_dst = p.to_string_lossy().into_owned();
                    }
                }
                let sizes: Vec<u32> = SIZES.iter().enumerate()
                    .filter(|(i, _)| self.ico_sizes.get(*i).copied().unwrap_or(false))
                    .map(|(_, &s)| s).collect();
                let size_text: String = sizes.iter().map(|s| s.to_string()).collect::<Vec<_>>().join("/");
                if conv {
                    if self.ico_src.is_empty() {
                        self.sw_log_mut().push("❌ 请先选择源图片".to_string());
                    } else if self.ico_dst.is_empty() {
                        self.sw_log_mut().push("❌ 请指定输出 ICO 路径".to_string());
                    } else {
                        let dst = self.ico_dst.clone();
                        match ico::convert(&self.ico_src, &dst, &sizes) {
                            Ok(sz) => self.sw_log_mut().push(format!("✅ 已生成 {}（{} KB，尺寸 {}）", dst, sz / 1024, size_text)),
                            Err(e) => self.sw_log_mut().push(format!("❌ 转换失败：{e}")),
                        }
                    }
                }
                if batch {
                    if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                        let out_dir = match rfd::FileDialog::new().pick_folder() {
                            Some(d) => d.to_string_lossy().into_owned(),
                            None => folder.to_string_lossy().into_owned(),
                        };
                        let (ok, err) = ico::batch(&folder.to_string_lossy(), &out_dir, &sizes, self.ico_recursive, self.ico_overwrite, self.sw_log_mut());
                        self.sw_log_mut().push(format!("✅ 批量完成：成功 {} 张，失败 {} 张", ok, err));
                    }
                }
                if open_dir {
                    let dir = if !self.ico_dst.is_empty() {
                        std::path::Path::new(&self.ico_dst).parent().map(|p| p.to_string_lossy().into_owned())
                    } else { None };
                    if let Some(d) = dir { reg::open_dir(&d); }
                }
                self.print_log(body, self.sw_log_current());
            }
            _ => self.placeholder(body, ""),
        }
    }

    // ---------- 系统维护 ----------
    fn maintain_panel(&mut self, body: &mut egui::Ui) {
        match self.tab.as_str() {
            "大文件查找" => {
                if self.big_drive_checked.len() != self.big_drives.len() {
                    self.big_drive_checked = vec![true; self.big_drives.len()];
                }
                body.horizontal_wrapped(|h| {
                    h.label(egui::RichText::new("扫描硬盘：").strong());
                    for (i, d) in self.big_drives.iter().enumerate() {
                        if let Some(c) = self.big_drive_checked.get_mut(i) {
                            h.checkbox(c, format!("{} 盘", d));
                        }
                    }
                });
                let mut scan = false;
                let mut stop = false;
                let mut del = false;
                let mut open_dir = false;
                body.horizontal(|h| {
                    h.label("大于");
                    h.add(egui::DragValue::new(&mut self.big_min).range(10..=100000).suffix(" MB"));
                    if ui::primary_button(h, "🔍 开始扫描").clicked() { scan = true; }
                    if ui::ghost_button(h, "⏹ 停止").clicked() { stop = true; }
                    if ui::ghost_button(h, "📁 打开所在目录").clicked() { open_dir = true; }
                    if ui::danger_button(h, "🗑 删除勾选大文件").clicked() { del = true; }
                });
                if stop {
                    self.big_cancel.store(true, std::sync::atomic::Ordering::Relaxed);
                }
                if scan {
                    self.big_cancel.store(false, std::sync::atomic::Ordering::Relaxed);
                    let sel: Vec<String> = self.big_drives.iter().enumerate()
                        .filter(|(i, _)| self.big_drive_checked.get(*i).copied().unwrap_or(false))
                        .map(|(_, d)| d.clone()).collect();
                    if sel.is_empty() {
                        self.maint_log_mut().push("❌ 请至少勾选一块硬盘".to_string());
                    } else {
                        self.big_files = tools::big_files_on(&sel, self.big_min, &self.big_cancel);
                        self.big_checked = vec![false; self.big_files.len()];
                        let n = self.big_files.len();
                        self.maint_log_mut().push(format!("✅ 扫描完成，命中 {} 个大文件（最多显示前 200）", n));
                    }
                }
                if open_dir {
                    if let Some(i) = self.big_checked.iter().position(|c| *c) {
                        if let Some((p, _)) = self.big_files.get(i) { reg::open_containing_dir(p); }
                    } else if let Some((p, _)) = self.big_files.first() {
                        reg::open_containing_dir(p);
                    }
                }
                if del {
                    self.big_to_delete = self.big_files.iter().enumerate()
                        .filter(|(i, _)| self.big_checked.get(*i).copied().unwrap_or(false))
                        .map(|(_, (p, _))| p.clone()).collect();
                    if self.big_to_delete.is_empty() {
                        self.maint_log_mut().push("❌ 请先勾选要删除的大文件".to_string());
                    } else {
                        self.big_delete_confirm = true;
                    }
                }
                if self.big_delete_confirm {
                    egui::Window::new("确认删除大文件")
                        .collapsible(false).resizable(false)
                        .show(body.ctx(), |w| {
                            w.label(format!("将永久删除 {} 个已勾选文件，不可恢复。", self.big_to_delete.len()));
                            w.label(egui::RichText::new("请确认这些不是个人资料或系统文件。").weak());
                            w.horizontal(|h| {
                                if ui::danger_button(h, "确认删除").clicked() {
                                    let (freed, err) = features::delete_files(&self.big_to_delete);
                                    self.maint_log_mut().push(format!("✅ 删除完成，释放 {}，{} 项失败", cleaner::fmt(freed), err));
                                    let gone: std::collections::HashSet<String> = self.big_to_delete.iter().cloned().collect();
                                    self.big_files.retain(|(p, _)| !gone.contains(p));
                                    self.big_checked = vec![false; self.big_files.len()];
                                    self.big_delete_confirm = false;
                                    self.big_to_delete.clear();
                                }
                                if ui::ghost_button(h, "取消").clicked() {
                                    self.big_delete_confirm = false;
                                    self.big_to_delete.clear();
                                }
                            });
                        });
                }
                let visible_big: Vec<&(String, u64)> = self.big_files.iter().take(300).collect();
                egui::ScrollArea::vertical().max_height(360.0).show(body, |scroll| {
                    for (i, (path, size)) in visible_big.iter().enumerate() {
                        let mb = (*size as f64 / 1048576.0).round();
                        let fname = std::path::Path::new(path).file_name()
                            .map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                        let mut open = false;
                        egui::Frame::group(scroll.style()).inner_margin(egui::Vec2::new(10.0, 6.0)).show(scroll, |f| {
                            f.horizontal(|h| {
                                if let Some(c) = self.big_checked.get_mut(i) { h.checkbox(c, ""); }
                                h.label(egui::RichText::new(format!("{mb:.0} MB")).strong());
                                h.label(egui::RichText::new(fname).strong());
                                h.label(egui::RichText::new(path).weak());
                                if ui::ghost_button(h, "📁").clicked() { open = true; }
                            });
                        });
                        if open { reg::open_containing_dir(path); }
                    }
                });
                if self.big_files.len() > visible_big.len() {
                    body.label(egui::RichText::new(format!("共 {} 个大文件，当前显示前 {} 个；删除勾选仍按完整结果处理。", self.big_files.len(), visible_big.len())).weak().size(11.0));
                }
                self.print_log(body, self.maint_log_current());
            }
            "搜索索引" => {
                body.horizontal(|h| {
                    if ui::ghost_button(h, "查询索引状态").clicked() {
                        self.maint_log_mut().push(tools::search_index("status"));
                    }
                    if ui::primary_button(h, "启用索引").clicked() {
                        self.maint_log_mut().push(tools::search_index("enable"));
                    }
                    if ui::ghost_button(h, "停用索引").clicked() {
                        self.maint_log_mut().push(tools::search_index("disable"));
                    }
                    if ui::ghost_button(h, "重建索引").clicked() {
                        self.maint_log_mut().push(tools::search_index("rebuild"));
                    }
                });
                self.print_log(body, self.maint_log_current());
            }
            "卸载与残留" => {
                let mut scan = false;
                let mut do_uninstall = false;
                let mut do_res_scan = false;
                let mut do_res_delete = false;
                let mut do_force_uninstall = false;
                let mut do_force_dir = false;
                let mut scan_left = false;
                let mut del_left = false;

                body.horizontal(|h| {
                    h.label("搜索：");
                    h.add(egui::TextEdit::singleline(&mut self.inst_query).desired_width(160.0));
                    if ui::ghost_button(h, "🔍 搜索 / 显示全部").clicked() { scan = true; }
                });

                if scan {
                    self.inst_list = features::installed_list(&self.inst_query);
                    self.inst_checked = vec![false; self.inst_list.len()];
                    self.inst_residual = Vec::new();
                    self.res_checked = Vec::new();
                    let n = self.inst_list.len();
                    self.maint_log_mut().push(format!("✅ 已扫描到 {n} 个已安装程序"));
                }
                if self.inst_list.is_empty() {
                    self.inst_list = features::installed_list(&self.inst_query);
                    self.inst_checked = vec![false; self.inst_list.len()];
                }

                body.horizontal(|h| {
                    if ui::primary_button(h, "🗑 卸载选中程序").clicked() { do_uninstall = true; }
                    if ui::ghost_button(h, "🔍 扫描勾选程序残留").clicked() { do_res_scan = true; }
                    if ui::ghost_button(h, "🧹 删除勾选残留").clicked() { do_res_delete = true; }
                    if ui::ghost_button(h, "⛔ 强制卸载").clicked() { do_force_uninstall = true; }
                    if ui::danger_button(h, "⛔ 强制删除安装目录").clicked() { do_force_dir = true; }
                });

                if do_uninstall {
                    let picked: Vec<features::InstalledApp> = self.inst_list.iter().enumerate()
                        .filter(|(i, _)| self.inst_checked.get(*i).copied().unwrap_or(false))
                        .map(|(_, a)| a.clone()).collect();
                    if picked.is_empty() {
                        self.maint_log_mut().push("❌ 请先勾选要卸载的程序".to_string());
                    } else {
                        let mut msgs: Vec<String> = Vec::new();
                        for a in &picked {
                            let (ok, msg) = features::run_uninstaller(a);
                            msgs.push(if ok { format!("✅ {}：{}", a.name, msg) } else { format!("❌ {}：{}", a.name, msg) });
                        }
                        for m in msgs { self.maint_log_mut().push(m); }
                        self.inst_list = features::installed_list(&self.inst_query);
                        self.inst_checked = vec![false; self.inst_list.len()];
                    }
                }
                if do_res_scan {
                    let picked: Vec<features::InstalledApp> = self.inst_list.iter().enumerate()
                        .filter(|(i, _)| self.inst_checked.get(*i).copied().unwrap_or(false))
                        .map(|(_, a)| a.clone()).collect();
                    if picked.is_empty() {
                        self.maint_log_mut().push("❌ 请先勾选要扫描残留的程序".to_string());
                    } else {
                        let mut all: Vec<features::Residual> = Vec::new();
                        for a in &picked { all.extend(features::scan_residuals(a)); }
                        self.inst_residual = all;
                        self.res_checked = vec![false; self.inst_residual.len()];
                        let n = self.inst_residual.len();
                        self.maint_log_mut().push(format!("✅ 扫描完成，命中 {n} 条残留"));
                    }
                }
                if do_force_uninstall {
                    let picked: Vec<features::InstalledApp> = self.inst_list.iter().enumerate()
                        .filter(|(i, _)| self.inst_checked.get(*i).copied().unwrap_or(false))
                        .map(|(_, a)| a.clone()).collect();
                    if picked.is_empty() {
                        self.maint_log_mut().push("❌ 请先勾选要强制卸载的程序".to_string());
                    } else {
        for a in &picked {
                            let (ok, msg) = features::run_uninstaller(a);
                            self.maint_log_mut().push(if ok { format!("✅ {}：{}", a.name, msg) } else { format!("❌ {}：{}", a.name, msg) });
                            let res = features::scan_residuals(a);
                            if !res.is_empty() {
                                let (d, s, errs) = features::delete_residuals(&res);
                                self.maint_log_mut().push(format!("✅ {}：清理 {d} 项残留（{s} 项重启后删除）", a.name));
                                for e in errs { self.maint_log_mut().push(format!("❌ {}", e)); }
                            }
                            if !a.install_location.is_empty() {
                                let (okd, sch) = features::force_delete_dir(&a.install_location);
                                if okd + sch > 0 {
                                    self.maint_log_mut().push(format!("✅ {}：安装目录已删除（{sch} 项重启后删除）", a.name));
                                } else {
                                    self.maint_log_mut().push(format!("❌ {}：安装目录删除失败（可能被占用）", a.name));
                                }
                            }
                        }
                        self.inst_list = features::installed_list(&self.inst_query);
                        self.inst_checked = vec![false; self.inst_list.len()];
                    }
                }
                if do_force_dir {
                    let picked: Vec<features::InstalledApp> = self.inst_list.iter().enumerate()
                        .filter(|(i, _)| self.inst_checked.get(*i).copied().unwrap_or(false))
                        .map(|(_, a)| a.clone()).collect();
                    if picked.is_empty() {
                        self.maint_log_mut().push("❌ 请先勾选要强制删除目录的程序".to_string());
                    } else {
                        let mut msgs: Vec<String> = Vec::new();
                        for a in &picked {
                            if a.install_location.is_empty() {
                                msgs.push(format!("ℹ️ {} 未登记安装位置，跳过", a.name));
                            } else {
                                let (ok, sch) = features::force_delete_dir(&a.install_location);
                                msgs.push(if ok + sch > 0 {
                                    format!("✅ {}：目录已删除（{} 项重启后删除）", a.name, sch)
                                } else {
                                    format!("❌ {}：目录删除失败（可能被占用）", a.name)
                                });
                            }
                        }
                        for m in msgs { self.maint_log_mut().push(m); }
                    }
                }

                // 残留列表
                if do_res_delete {
                    self.res_to_delete = self.inst_residual.iter().enumerate()
                        .filter(|(i, _)| self.res_checked.get(*i).copied().unwrap_or(false))
                        .map(|(_, r)| r.clone()).collect();
                    if self.res_to_delete.is_empty() {
                        self.maint_log_mut().push("❌ 请先勾选要删除的残留".to_string());
                    } else {
                        self.res_delete_confirm = true;
                    }
                }
                if self.res_delete_confirm {
                    egui::Window::new("确认删除残留").collapsible(false).resizable(false)
                        .show(body.ctx(), |w| {
                            w.label(format!("将删除 {} 项残留（注册表项已先备份到文档备份目录）。", self.res_to_delete.len()));
                            w.horizontal(|h| {
                                if ui::danger_button(h, "确认删除").clicked() {
                                    let (deleted, scheduled, errs) = features::delete_residuals(&self.res_to_delete);
                                    self.maint_log_mut().push(format!("✅ 删除完成：{} 项已删，{} 项登记重启后删除", deleted, scheduled));
                                    for e in errs { self.maint_log_mut().push(format!("❌ {e}")); }
                                    self.inst_residual.retain(|r| !self.res_to_delete.contains(r));
                                    self.res_checked = vec![false; self.inst_residual.len()];
                                    self.res_delete_confirm = false;
                                    self.res_to_delete.clear();
                                }
                                if ui::ghost_button(h, "取消").clicked() {
                                    self.res_delete_confirm = false;
                                    self.res_to_delete.clear();
                                }
                            });
                        });
                }

                let visible_inst: Vec<&features::InstalledApp> = self.inst_list.iter().take(300).collect();
                egui::ScrollArea::vertical().id_salt("sa_11").max_height(420.0).show(body, |scroll| {
                    egui::Frame::group(scroll.style()).inner_margin(egui::Vec2::new(10.0, 6.0)).show(scroll, |f| {
                        f.label(egui::RichText::new(format!("已安装程序（{}，显示前 {}）", self.inst_list.len(), visible_inst.len())).strong());
                        for (i, a) in visible_inst.iter().enumerate() {
                            f.horizontal(|h| {
                                if let Some(c) = self.inst_checked.get_mut(i) { h.checkbox(c, ""); }
                                h.label(egui::RichText::new(&a.name).strong());
                                h.label(egui::RichText::new(format!("v{}", a.version)).weak().size(10.0));
                                h.label(egui::RichText::new(&a.publisher).weak().size(10.0));
                                if !a.size_text.is_empty() { h.label(egui::RichText::new(&a.size_text).weak().size(10.0)); }
                                h.label(egui::RichText::new(&a.install_location).weak().size(10.0));
                            });
                        }
                    });
                });
                if !self.inst_residual.is_empty() {
                    let visible_residual: Vec<&features::Residual> = self.inst_residual.iter().take(200).collect();
                    egui::ScrollArea::vertical().max_height(200.0).show(body, |scroll| {
                        egui::Frame::group(scroll.style()).inner_margin(egui::Vec2::new(10.0, 6.0)).show(scroll, |f| {
                            f.label(egui::RichText::new(format!("扫描到的残留（{}，显示前 {}）", self.inst_residual.len(), visible_residual.len())).strong());
                            for (i, r) in visible_residual.iter().enumerate() {
                                f.horizontal(|h| {
                                    if let Some(c) = self.res_checked.get_mut(i) { h.checkbox(c, ""); }
                                    h.label(egui::RichText::new(&r.kind).weak().size(10.0));
                                    h.label(egui::RichText::new(&r.path).weak().size(10.0));
                                    h.label(egui::RichText::new(&r.note).weak().size(10.0));
                                });
                            }
                        });
                    });
                }

                // AppData 残留
                body.separator();
                body.horizontal(|h| {
                    if ui::ghost_button(h, "🔍 扫描 AppData 残留").clicked() { scan_left = true; }
                    if ui::danger_button(h, "🧹 清理勾选 AppData 残留").clicked() { del_left = true; }
                });
                if scan_left {
                    self.leftovers = features::appdata_leftovers();
                    self.leftover_checked = vec![false; self.leftovers.len()];
                    let n = self.leftovers.len();
                    self.maint_log_mut().push(format!("✅ 扫描完成，{n} 个疑似残留目录（>50MB 且 90 天未改动）"));
                }
                if del_left {
                    self.leftover_delete_confirm = true;
                }
                if self.leftover_delete_confirm {
                    egui::Window::new("确认清理 AppData 残留").collapsible(false).resizable(false)
                        .show(body.ctx(), |w| {
                            w.label("将删除勾选的 AppData 残留目录，请确认其中没有个人配置。");
                            w.horizontal(|h| {
                                if ui::danger_button(h, "确认清理").clicked() {
                                    let mut n = 0usize;
                                    for (i, l) in self.leftovers.iter().enumerate() {
                                        if self.leftover_checked.get(i).copied().unwrap_or(false) {
                                            let (ok, _) = features::force_delete(&l.path);
                                            n += ok;
                                        }
                                    }
                                    self.maint_log_mut().push(format!("✅ 已清理 {} 个 AppData 残留目录", n));
                                    self.leftovers = features::appdata_leftovers();
                                    self.leftover_checked = vec![false; self.leftovers.len()];
                                    self.leftover_delete_confirm = false;
                                }
                                if ui::ghost_button(h, "取消").clicked() { self.leftover_delete_confirm = false; }
                            });
                        });
                }
                let visible_leftovers: Vec<&features::Leftover> = self.leftovers.iter().take(200).collect();
                egui::ScrollArea::vertical().max_height(260.0).show(body, |scroll| {
                    for (i, l) in visible_leftovers.iter().enumerate() {
                        egui::Frame::group(scroll.style()).inner_margin(egui::Vec2::new(10.0, 6.0)).show(scroll, |f| {
                            f.horizontal(|h| {
                                if let Some(c) = self.leftover_checked.get_mut(i) { h.checkbox(c, ""); }
                                h.label(egui::RichText::new(&l.path).weak().size(10.0));
                                h.label(egui::RichText::new(format!("{} · 改动 {}", cleaner::fmt(l.size), l.last_change)).weak().size(10.0));
                            });
                        });
                    }
                });
                self.print_log(body, self.maint_log_current());
            }
            "重复文件" => {
                let all_drives = tools::fixed_drives();
                let drive_options: Vec<String> = std::iter::once("全部固定硬盘".to_string())
                    .chain(all_drives.iter().map(|d| format!("{} 盘", d))).collect();
                if self.dup_drive_idx >= drive_options.len() { self.dup_drive_idx = 0; }
                let mut scan = false;
                let mut del_checked = false;
                let mut del_rest = false;
                body.horizontal(|h| {
                    h.label("扫描盘符：");
                    egui::ComboBox::from_id_salt("dup_drive")
                        .selected_text(drive_options[self.dup_drive_idx].clone())
                        .show_ui(h, |ui| {
                            for (i, opt) in drive_options.iter().enumerate() {
                                ui.selectable_value(&mut self.dup_drive_idx, i, opt);
                            }
                        });
                    h.label("至少");
                    h.add(egui::DragValue::new(&mut self.dup_min_kb).range(1..=1000000).suffix(" KB"));
                    if ui::primary_button(h, "🔍 扫描重复文件").clicked() { scan = true; }
                    if ui::ghost_button(h, "全选副本").clicked() {
                        for row in self.dup_checked.iter_mut() {
                            for c in row.iter_mut().skip(1) { *c = true; }
                        }
                    }
                    if ui::ghost_button(h, "🗑 删除勾选副本").clicked() { del_checked = true; }
                    if ui::danger_button(h, "删除多余副本").clicked() { del_rest = true; }
                });
                if scan {
                    let sel: Vec<String> = if self.dup_drive_idx == 0 { all_drives.clone() }
                        else { all_drives.iter().skip(self.dup_drive_idx - 1).take(1).cloned().collect() };
                    self.dup_files = features::dup_files_on(&sel, self.dup_min_kb);
                    self.dup_checked = self.dup_files.iter().map(|g| vec![false; g.len()]).collect();
                    let n = self.dup_files.len();
                    self.maint_log_mut().push(format!("✅ 扫描完成，命中 {} 组重复副本（最多 200 组）", n));
                }
                let collect_checked = |files: &[Vec<(String, u64)>], checked: &[Vec<bool>]| -> Vec<String> {
                    let mut v = Vec::new();
                    for (i, g) in files.iter().enumerate() {
                        for (j, (p, _)) in g.iter().enumerate() {
                            if j > 0 && checked.get(i).and_then(|r| r.get(j)).copied().unwrap_or(false) {
                                v.push(p.clone());
                            }
                        }
                    }
                    v
                };
                if del_checked {
                    self.dup_to_delete = collect_checked(&self.dup_files, &self.dup_checked);
                    if self.dup_to_delete.is_empty() {
                        self.maint_log_mut().push("❌ 请先勾选要删除的副本".to_string());
                    } else {
                        self.dup_delete_confirm = true;
                    }
                }
                if del_rest {
                    self.dup_to_delete = self.dup_files.iter().flat_map(|g| g.iter().skip(1).map(|(p, _)| p.clone())).collect();
                    if self.dup_to_delete.is_empty() {
                        self.maint_log_mut().push("❌ 没有可删除的重复文件".to_string());
                    } else {
                        self.dup_delete_confirm = true;
                    }
                }
                if self.dup_delete_confirm {
                    egui::Window::new("确认删除重复文件")
                        .collapsible(false).resizable(false)
                        .show(body.ctx(), |w| {
                            w.label(format!("将删除 {} 个重复文件，每组保留第一份，不可恢复。", self.dup_to_delete.len()));
                            w.horizontal(|h| {
                                if ui::danger_button(h, "确认删除").clicked() {
                                    let (freed, err) = features::delete_files(&self.dup_to_delete);
                                    self.maint_log_mut().push(format!("✅ 删除完成，释放 {}，{} 项失败", cleaner::fmt(freed), err));
                                    let gone: std::collections::HashSet<String> = self.dup_to_delete.iter().cloned().collect();
                                    for g in self.dup_files.iter_mut() { g.retain(|(p, _)| !gone.contains(p)); }
                                    self.dup_files.retain(|g| g.len() >= 2);
                                    self.dup_checked = self.dup_files.iter().map(|g| vec![false; g.len()]).collect();
                                    self.dup_delete_confirm = false;
                                    self.dup_to_delete.clear();
                                }
                                if ui::ghost_button(h, "取消").clicked() {
                                    self.dup_delete_confirm = false;
                                    self.dup_to_delete.clear();
                                }
                            });
                        });
                }
                let visible_dup_groups: Vec<&Vec<(String, u64)>> = self.dup_files.iter().take(100).collect();
                egui::ScrollArea::vertical().id_salt("sa_12").max_height(420.0).show(body, |scroll| {
                    for (i, grp) in visible_dup_groups.iter().enumerate() {
                        egui::Frame::group(scroll.style()).inner_margin(egui::Vec2::new(10.0, 6.0)).show(scroll, |f| {
                            f.label(egui::RichText::new(format!("第 {} 组 · 共 {} 个副本", i + 1, grp.len())).strong());
                            for (j, (p, sz)) in grp.iter().take(20).enumerate() {
                                if j == 0 {
                                    f.label(egui::RichText::new(format!("📌 保留原件 {}（{}）", p, cleaner::fmt(*sz))).weak());
                                } else if let Some(c) = self.dup_checked.get_mut(i).and_then(|r| r.get_mut(j)) {
                                    f.checkbox(c, format!("{}（{}）", p, cleaner::fmt(*sz)));
                                }
                            }
                        });
                    }
                });
                if self.dup_files.len() > visible_dup_groups.len() {
                    body.label(egui::RichText::new(format!("共 {} 组，当前显示前 {} 组；删除勾选仍按完整扫描结果处理。", self.dup_files.len(), visible_dup_groups.len())).weak().size(11.0));
                }
                body.label(egui::RichText::new("提示：按文件名与大小保守匹配；每组默认保留原件，请人工确认副本后再删除。").weak());
                self.print_log(body, self.maint_log_current());
            }
            "插件清理" => {
                if self.plugins.is_empty() {
                    self.plugins = features::plugins_scan();
                    self.plugin_checked = vec![false; self.plugins.len()];
                }
                let mut scan = false;
                let mut del = false;
                body.horizontal(|h| {
                    if ui::ghost_button(h, "🔍 扫描浏览器插件").clicked() { scan = true; }
                    if ui::ghost_button(h, "全选").clicked() { self.plugin_checked.fill(true); }
                    if ui::ghost_button(h, "清空勾选").clicked() { self.plugin_checked.fill(false); }
                    if ui::danger_button(h, "🗑 删除选中插件").clicked() { del = true; }
                });
                if scan {
                    self.plugins = features::plugins_scan();
                    self.plugin_checked = vec![false; self.plugins.len()];
                    let n = self.plugins.len();
                    self.maint_log_mut().push(format!("✅ 扫描完成，共 {n} 个浏览器扩展"));
                }
                if del {
                    self.plugin_to_delete = self.plugins.iter().enumerate()
                        .filter(|(i, _)| self.plugin_checked.get(*i).copied().unwrap_or(false))
                        .map(|(_, p)| p.path.clone()).collect();
                    if self.plugin_to_delete.is_empty() {
                        self.maint_log_mut().push("❌ 请先勾选要删除的浏览器扩展".to_string());
                    } else {
                        self.plugin_delete_confirm = true;
                    }
                }
                if self.plugin_delete_confirm {
                    egui::Window::new("确认删除浏览器扩展")
                        .collapsible(false).resizable(false)
                        .show(body.ctx(), |w| {
                            w.label(format!("将删除 {} 个浏览器扩展（整组删除，不可恢复）。", self.plugin_to_delete.len()));
                            w.label(egui::RichText::new("建议先关闭对应浏览器。").weak());
                            w.horizontal(|h| {
                                if ui::danger_button(h, "确认删除").clicked() {
                                    let mut msgs: Vec<String> = Vec::new();
                                    for p in &self.plugin_to_delete {
                                        msgs.push(features::plugin_delete(p));
                                    }
                                    for m in msgs { self.maint_log_mut().push(m); }
                                    self.plugins = features::plugins_scan();
                                    self.plugin_checked = vec![false; self.plugins.len()];
                                    self.plugin_delete_confirm = false;
                                    self.plugin_to_delete.clear();
                                }
                                if ui::ghost_button(h, "取消").clicked() {
                                    self.plugin_delete_confirm = false;
                                    self.plugin_to_delete.clear();
                                }
                            });
                        });
                }
                let visible_plugins: Vec<&features::PluginItem> = self.plugins.iter().take(200).collect();
                body.label(format!("共 {} 个浏览器扩展，按占用排序，显示前 {}", self.plugins.len(), visible_plugins.len()));
                egui::ScrollArea::vertical().max_height(360.0).show(body, |scroll| {
                    for (i, p) in visible_plugins.iter().enumerate() {
                        egui::Frame::group(scroll.style()).inner_margin(egui::Vec2::new(10.0, 6.0)).show(scroll, |f| {
                            f.horizontal(|h| {
                                if let Some(c) = self.plugin_checked.get_mut(i) { h.checkbox(c, ""); }
                                h.label(egui::RichText::new(&p.browser).strong().size(11.0));
                                h.label(egui::RichText::new(&p.name).strong());
                                h.label(egui::RichText::new(format!("v{}", p.version)).weak());
                                h.label(egui::RichText::new(crate::cleaner::fmt(p.size)).weak());
                            });
                            f.label(egui::RichText::new(&p.path).weak().size(10.0));
                        });
                    }
                });
                self.print_log(body, self.maint_log_current());
            }
            "预装应用" => {
                if self.appx_list.is_empty() {
                    self.appx_list = features::appx_list();
                    self.appx_checked = vec![false; self.appx_list.len()];
                }
                let mut scan = false;
                let mut remove = false;
                body.horizontal(|h| {
                    if ui::ghost_button(h, "🔄 扫描预装应用").clicked() { scan = true; }
                    if ui::ghost_button(h, "全选").clicked() { self.appx_checked.fill(true); }
                    if ui::ghost_button(h, "清空勾选").clicked() { self.appx_checked.fill(false); }
                    if ui::danger_button(h, "🗑 卸载选中应用").clicked() { remove = true; }
                });
                if scan {
                    self.appx_list = features::appx_list();
                    self.appx_checked = vec![false; self.appx_list.len()];
                    let n = self.appx_list.len();
                    self.maint_log_mut().push(format!("✅ 扫描完成，共 {n} 个可卸载预装应用"));
                }
                if remove {
                    self.appx_to_remove = self.appx_list.iter().enumerate()
                        .filter(|(i, _)| self.appx_checked.get(*i).copied().unwrap_or(false))
                        .map(|(_, a)| a.full_name.clone()).collect();
                    if self.appx_to_remove.is_empty() {
                        self.maint_log_mut().push("❌ 请先勾选要卸载的预装应用".to_string());
                    } else {
                        self.appx_delete_confirm = true;
                    }
                }
                if self.appx_delete_confirm {
                    egui::Window::new("确认卸载预装应用")
                        .collapsible(false).resizable(false)
                        .show(body.ctx(), |w| {
                            w.label(format!("将卸载 {} 个预装应用（可在商店重新安装）。", self.appx_to_remove.len()));
                            w.label(egui::RichText::new("核心系统组件不在此列表内。").weak());
                            w.horizontal(|h| {
                                if ui::danger_button(h, "确认卸载").clicked() {
                                    let mut msgs: Vec<String> = Vec::new();
                                    for full in &self.appx_to_remove {
                                        msgs.push(features::appx_remove(full));
                                    }
                                    for m in msgs { self.maint_log_mut().push(m); }
                                    self.appx_list = features::appx_list();
                                    self.appx_checked = vec![false; self.appx_list.len()];
                                    self.appx_delete_confirm = false;
                                    self.appx_to_remove.clear();
                                }
                                if ui::ghost_button(h, "取消").clicked() {
                                    self.appx_delete_confirm = false;
                                    self.appx_to_remove.clear();
                                }
                            });
                        });
                }
                let visible_appx: Vec<&features::Appx> = self.appx_list.iter().take(200).collect();
                body.label(format!("共 {} 个可卸载预装应用（仅 Windows 自带臃肿预装，系统组件已跳过），显示前 {}", self.appx_list.len(), visible_appx.len()));
                egui::ScrollArea::vertical().max_height(360.0).show(body, |scroll| {
                    for (i, a) in visible_appx.iter().enumerate() {
                        egui::Frame::group(scroll.style()).inner_margin(egui::Vec2::new(10.0, 6.0)).show(scroll, |f| {
                            f.horizontal(|h| {
                                if let Some(c) = self.appx_checked.get_mut(i) { h.checkbox(c, ""); }
                                h.label(egui::RichText::new(&a.title).strong());
                                h.label(egui::RichText::new(&a.full_name).weak().size(10.0));
                            });
                        });
                    }
                });
                self.print_log(body, self.maint_log_current());
            }
            "注册表残留" => {
                if self.reg_leftovers.is_empty() {
                    self.reg_leftovers = features::reg_leftovers();
                    self.reg_checked = vec![false; self.reg_leftovers.len()];
                }
                body.horizontal(|h| {
                    if ui::ghost_button(h, "🔄 重新扫描").clicked() {
                        self.reg_leftovers = features::reg_leftovers();
                        self.reg_checked = vec![false; self.reg_leftovers.len()];
                    }
                    if ui::ghost_button(h, "全选").clicked() { self.reg_checked.fill(true); }
                    if ui::primary_button(h, "🧹 清理勾选残留").clicked() {
                        let mut n = 0usize;
                        let mut msgs: Vec<String> = Vec::new();
                        for (i, lo) in self.reg_leftovers.iter().enumerate() {
                            if self.reg_checked.get(i).copied().unwrap_or(false) {
                                msgs.push(features::reg_remove(lo));
                                n += 1;
                            }
                        }
                        for m in msgs { self.maint_log_mut().push(m); }
                        self.maint_log_mut().push(format!("已清理 {} 条残留注册表项（建议重启后生效）", n));
                        self.reg_leftovers = features::reg_leftovers();
                        self.reg_checked = vec![false; self.reg_leftovers.len()];
                    }
                });
                let visible_reg: Vec<&features::RegLeftover> = self.reg_leftovers.iter().take(200).collect();
                body.label(format!("扫描到 {} 条指向无效路径的卸载残留，显示前 {}", self.reg_leftovers.len(), visible_reg.len()));
                egui::ScrollArea::vertical().max_height(360.0).show(body, |scroll| {
                    for (i, lo) in visible_reg.iter().enumerate() {
                        egui::Frame::group(scroll.style()).inner_margin(egui::Vec2::new(10.0, 6.0)).show(scroll, |f| {
                            if let Some(c) = self.reg_checked.get_mut(i) {
                                f.checkbox(c, &lo.name);
                            }
                            f.label(egui::RichText::new(&lo.loc).weak());
                        });
                    }
                });
                body.label(egui::RichText::new("仅删除指向无效路径的卸载注册表项，不卸载程序本体；HKEY_LOCAL_MACHINE 项需管理员权限。").weak());
                self.print_log(body, self.maint_log_current());
            }
            _ => self.placeholder(body, ""),
        }
    }

    fn export_hw_report(&self, cpu: &str, snap: &memory::Snapshot, extra: &[(String, String)]) -> String {
        let doc = dirs::document_dir().unwrap_or_else(|| std::path::PathBuf::from("."));
        let dir = doc.join("极速优化大师备份");
        let _ = std::fs::create_dir_all(&dir);
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let file = dir.join(format!("系统信息报告_{stamp}.txt"));
        let mut s = String::new();
        s.push_str("极速优化大师 · 系统信息报告\n");
        s.push_str("========================\n");
        s.push_str(&format!("CPU：{cpu}\n"));
        s.push_str(&format!("内存：总量 {:.0} MB / 已用 {:.0} MB（{}%）\n", snap.total_mb, snap.used_mb, snap.used_percent));
        s.push_str(&format!("系统：{}\n", std::env::consts::OS));
        for (k, v) in extra {
            s.push_str(&format!("{k}：{v}\n"));
        }
        if let Some(b) = &self.bench_last {
            s.push_str("\n跑分：\n");
            s.push_str(&b.detail);
            s.push('\n');
        }
        match std::fs::write(&file, s) {
            Ok(_) => format!("✅ 报告已导出：{}", file.to_string_lossy()),
            Err(e) => format!("❌ 导出失败：{e}"),
        }
    }

    // ---------- 系统修复 ----------
    fn repair_panel(&mut self, body: &mut egui::Ui) {
        match self.tab.as_str() {
            "硬件信息" => {
                self.cpu_name.load(body.ctx(), || {
                    System::new_all()
                        .ok()
                        .and_then(|mut s| {
                            s.refresh_all();
                            Some(s.cpus().first()?.name().to_string())
                        })
                        .unwrap_or_else(|| "未知".into())
                });
                self.hw_extra.load(body.ctx(), || features::hardware());
                let snap = memory::snapshot();
                let cpu = self.cpu_name.get().unwrap_or_else(|| "未知".into());
                let extra = self.hw_extra.get().unwrap_or_default();

                body.horizontal(|h| {
                    if ui::primary_button(h, "🔄 刷新信息").clicked() {
                        self.cpu_name.reset();
                        self.hw_extra.reset();
                        self.rep_log_mut().push("已刷新系统信息".into());
                    }
                    if ui::ghost_button(h, "🏁 硬件跑分").clicked() {
        self.bench_last = Some(bench::run());
                        let msg = self.bench_last.as_ref()
                            .map(|b| format!("🏁 {}", b.detail.replace('\n', " · ")));
                        if let Some(msg) = msg { self.rep_log_mut().push(msg); }
                    }
                    if ui::ghost_button(h, "📄 导出报告").clicked() {
                        let report = self.export_hw_report(&cpu, &snap, &extra);
                        self.rep_log_mut().push(report);
                    }
                });

                egui::Grid::new("hw-grid").num_columns(2).show(body, |g| {
                    g.label("CPU"); g.label(&cpu); g.end_row();
                    g.label("内存总量"); g.label(format!("{:.0} MB", snap.total_mb)); g.end_row();
                    g.label("已用内存"); g.label(format!("{:.0} MB（{}%）", snap.used_mb, snap.used_percent)); g.end_row();
                    g.label("系统"); g.label(std::env::consts::OS); g.end_row();
                    for (k, v) in &extra {
                        g.label(k); g.label(v); g.end_row();
                    }
                });

                if let Some(b) = &self.bench_last {
                    body.add_space(6.0);
                    body.label(egui::RichText::new(format!("综合得分：{}（{}）", b.total, b.level)).strong());
                    body.label(egui::RichText::new(format!("CPU {} · 内存 {} · 磁盘 {}", b.cpu_score, b.mem_score, b.disk_score)).weak());
                }
            }
            "驱动更新" => {
                let ctx = body.ctx().clone();
                self.drivers.load(&ctx, || features::list_drivers());
                let drivers = self.drivers.get().unwrap_or_default();
                if self.driver_checked.len() != drivers.len() {
                    self.driver_checked = vec![false; drivers.len()];
                }
                let mut pending_install = false;
                body.horizontal(|h| {
                    if ui::primary_button(h, "📶 离线网卡一键部署").clicked() {
                        let root = self.offline_driver_root();
                        for m in features::install_offline_nic(&root) {
                            self.rep_log_mut().push(m);
                        }
                    }
                    if ui::ghost_button(h, "🔄 扫描本机驱动").clicked() {
                        self.drivers.reset();
                        self.drivers.load(&ctx, || features::list_drivers());
                        self.rep_log_mut().push("正在后台重新扫描本机驱动…".into());
                    }
                    if ui::ghost_button(h, "🔍 检查驱动更新").clicked() {
                        self.rep_log_mut().push(tools::driver_search());
                    }
                    if ui::ghost_button(h, "📂 浏览备份目录").clicked() {
                        if let Some(p) = rfd::FileDialog::new().pick_folder() {
                            self.driver_dir = p.to_string_lossy().into_owned();
                        }
                    }
                    if ui::ghost_button(h, "📦 备份驱动").clicked() {
                        if self.driver_dir.is_empty() {
                            self.driver_dir = features::default_driver_dir();
                        }
                        let dir = self.driver_dir.clone();
                        self.rep_log_mut().push(features::backup_drivers(&dir));
                    }
                    if ui::ghost_button(h, "♻️ 还原驱动").clicked() {
                        if self.driver_dir.is_empty() {
                            self.rep_log_mut().push("❌ 请先浏览选择驱动备份目录".to_string());
                        } else {
                            let dir = self.driver_dir.clone();
                            self.rep_log_mut().push(features::restore_drivers(&dir));
                        }
                    }
                    if ui::primary_button(h, "✅ 安装勾选驱动").clicked() {
                        pending_install = true;
                    }
                });

                if pending_install {
                    let picked: Vec<String> = drivers.iter().enumerate()
                        .filter(|(i, _)| self.driver_checked.get(*i).copied().unwrap_or(false))
                        .map(|(_, d)| d.device.clone())
                        .collect();
                    if picked.is_empty() {
                        self.rep_log_mut().push("❌ 请先在列表中勾选要安装驱动的设备".to_string());
                    } else {
                        for dev in &picked {
                            self.rep_log_mut().push(format!("⏳ 安装驱动：{dev}"));
                        }
                        let dir = if self.driver_dir.is_empty() { features::default_driver_dir() } else { self.driver_dir.clone() };
                        self.rep_log_mut().push(features::restore_drivers(&dir));
                    }
                }

                if !drivers.is_empty() {
                    let visible_drivers: Vec<&features::DriverRow> = drivers.iter().take(300).collect();
                    egui::ScrollArea::vertical().max_height(360.0).show(body, |scroll| {
                        egui::Grid::new("drv-grid").num_columns(7).striped(true).show(scroll, |g| {
                            g.label(""); g.label("设备"); g.label("类别"); g.label("版本"); g.label("日期"); g.label("厂商"); g.label("状态"); g.end_row();
                            for (i, d) in visible_drivers.iter().enumerate() {
                                let state = d.state();
                                let color = if d.problem() { ui::DANGER } else { ui::OK };
                                if let Some(c) = self.driver_checked.get_mut(i) { g.checkbox(c, ""); } else { g.label(""); }
                                g.label(&d.device);
                                g.label(&d.class);
                                g.label(&d.version);
                                g.label(&d.date);
                                g.label(&d.maker);
                                g.label(egui::RichText::new(&state).color(color));
                                g.end_row();
                            }
                        });
                    });
                    if drivers.len() > visible_drivers.len() {
                        body.label(egui::RichText::new(format!("共 {} 个设备，当前显示前 {} 个。", drivers.len(), visible_drivers.len())).weak().size(11.0));
                    }
                } else {
                    body.label(egui::RichText::new("正在加载设备列表；点「扫描本机驱动」列出设备与驱动状态，异常设备排最前。").weak());
                }
                body.label(egui::RichText::new("驱动更新走 Windows Update / pnputil，不夹带第三方驱动包；勾选设备按本地已有驱动包安装，缺失包需联网 Windows Update；备份/还原需管理员。").weak());
                self.print_log(body, self.rep_log_current());
            }
            "磁盘分区" => {
                self.disk_layout.load(body.ctx(), disk::disk_layout);
                body.add_space(2.0);
                self.disks.load(body.ctx(), disk::list_disks);
                self.disks_free.load(body.ctx(), disk::list_disks_free);
                let disks = self.disks.get().unwrap_or_default();
                let disks_free = self.disks_free.get().unwrap_or_default();
                if let Some(layouts) = self.disk_layout.get() {
                    for d in layouts {
                        if !d.diagnostics.is_empty() {
                            ui::card(body, &format!("磁盘 {} 诊断", d.disk), |c| {
                                c.label(egui::RichText::new(format!("分区样式：{}；总容量 {:.1} GB；未分配 {:.1} GB。", d.partition_style, d.total as f64 / 1e9, d.unallocated as f64 / 1e9)).weak());
                                for msg in &d.diagnostics {
                                    c.label(egui::RichText::new(format!("⚠ {msg}")).color(ui::DANGER));
                                }
                            });
                        }
                    }
                }
                body.horizontal(|h| {
                    if ui::ghost_button(h, "🔄 刷新分区").clicked() {
                        self.disks.reset();
                        self.disks_free.reset();
                        self.disk_layout.reset();
                    }
                });
                body.label(egui::RichText::new("基于系统磁盘管理原生接口（Storage cmdlet），不内嵌第三方分区工具。").weak());
                egui::Grid::new("disk-grid").num_columns(7).striped(true).show(body, |g| {
                    g.label("磁盘"); g.label("分区"); g.label("盘符"); g.label("类型"); g.label("文件系统"); g.label("标签"); g.label("大小/可用"); g.end_row();
                    for d in &disks {
                        let selected = self.part_sel == d.letter;
                        g.label(format!("{}", d.disk));
                        g.label(format!("{}", d.part));
                        let letter = if d.letter.is_empty() { "—".to_string() } else { format!("{}:", d.letter) };
                        if g.selectable_label(selected, letter).clicked() {
                            self.part_sel = d.letter.clone();
                        }
                        g.label(&d.kind);
                        g.label(&d.fs);
                        g.label(&d.label);
                        g.label(format!("{:.1} GB / 剩 {:.1} GB", d.size as f64 / 1073741824.0, d.free as f64 / 1073741824.0));
                        g.end_row();
                    }
                });

                for df in &disks_free {
                    let free_gb = df.free as f64 / 1073741824.0;
                    let color = if free_gb <= 0.1 { ui::DANGER } else { ui::TEXT_GRAY };
                    body.label(egui::RichText::new(format!(
                        "磁盘 {}：总 {:.1} GB，未分配空闲 {:.1} GB",
                        df.disk,
                        df.total as f64 / 1073741824.0,
                        free_gb
                    )).color(color).size(10.0));
                }

                let sel = disks.iter().find(|d| d.letter == self.part_sel).cloned();
                body.horizontal(|h| {
                    if ui::ghost_button(h, "📈 扩容到最大").clicked() {
                        if let Some(s) = &sel {
                            self.rep_log_mut().push(disk::resize_max(&s.letter));
                            self.disks.reset();
                            self.disks_free.reset();
                            self.disk_layout.reset();
                        }
                    }
                    if ui::ghost_button(h, "🧹 格式化").clicked() {
                        if sel.is_some() {
                            self.format_confirm = true;
                        }
                    }
                    if ui::danger_button(h, "🗑 删除分区").clicked() {
                        if sel.is_some() {
                            self.delete_confirm = true;
                        }
                    }
                });

                if self.format_confirm {
                    let target = disks.iter().find(|d| d.letter == self.part_sel).cloned();
                    egui::Window::new("确认格式化分区")
                        .collapsible(false).resizable(false)
                        .show(body.ctx(), |w| {
                            let desc = target.as_ref().map(|s| format!("分区 {}:（磁盘 {} 分区 {}，{}，可用 {:.1} GB）", s.letter, s.disk, s.part, s.fs, s.free as f64 / 1073741824.0));
                            w.label(desc.unwrap_or_default());
                            w.label(egui::RichText::new("格式化将清空该分区全部数据，不可恢复；请确认已备份。").color(ui::DANGER));
                            w.horizontal(|h| {
                                if ui::danger_button(h, "确认格式化").clicked() {
                                    if let Some(s) = &target {
                                        let fs = self.new_part_fs.clone();
                                        let lbl = self.new_part_label.clone();
                                        self.rep_log_mut().push(disk::format_volume(&s.letter, &fs, &lbl));
                                    }
                                    self.disks.reset();
                                    self.disks_free.reset();
                                    self.disk_layout.reset();
                                    self.format_confirm = false;
                                }
                                if ui::ghost_button(h, "取消").clicked() {
                                    self.format_confirm = false;
                                }
                            });
                        });
                }

                if self.delete_confirm {
                    let target = disks.iter().find(|d| d.letter == self.part_sel).cloned();
                    egui::Window::new("确认删除分区")
                        .collapsible(false).resizable(false)
                        .show(body.ctx(), |w| {
                            let desc = target.as_ref().map(|s| format!("分区 {}:（磁盘 {} 分区 {}，{}，{:.1} GB）", s.letter, s.disk, s.part, s.fs, s.size as f64 / 1073741824.0));
                            w.label(desc.unwrap_or_default());
                            w.label(egui::RichText::new("删除分区会清空该分区全部数据，不可恢复；请确认已备份。").color(ui::DANGER));
                            w.horizontal(|h| {
                                if ui::danger_button(h, "确认删除").clicked() {
                                    if let Some(s) = &target {
                                        self.rep_log_mut().push(disk::delete_partition(s.disk, s.part));
                                    }
                                    self.disks.reset();
                                    self.disks_free.reset();
                                    self.disk_layout.reset();
                                    self.delete_confirm = false;
                                }
                                if ui::ghost_button(h, "取消").clicked() {
                                    self.delete_confirm = false;
                                }
                            });
                        });
                }

                body.add_space(6.0);
                body.label(egui::RichText::new("新建分区").strong());
                body.horizontal(|h| {
                    h.label("磁盘：");
                    if disks_free.is_empty() {
                        h.add(egui::TextEdit::singleline(&mut self.new_part_disk).desired_width(50.0));
                    } else {
                        egui::ComboBox::from_id_salt("new-part-disk")
                            .selected_text(format!("磁盘 {}", self.new_part_disk))
                            .show_ui(h, |ui| {
                                for df in &disks_free {
                                    let label = format!("磁盘 {}（空闲 {:.1} GB）", df.disk, df.free as f64 / 1073741824.0);
                                    ui.selectable_value(&mut self.new_part_disk, df.disk.to_string(), label);
                                }
                            });
                    }
                    h.label("大小 MB（0=占满）："); h.add(egui::TextEdit::singleline(&mut self.new_part_size).desired_width(80.0));
                    h.label("盘符："); h.add(egui::TextEdit::singleline(&mut self.new_part_letter).desired_width(45.0));
                    h.label("文件系统："); h.add(egui::TextEdit::singleline(&mut self.new_part_fs).desired_width(70.0));
                    h.label("标签："); h.add(egui::TextEdit::singleline(&mut self.new_part_label).desired_width(100.0));
                    if ui::primary_button(h, "➕ 新建分区").clicked() {
                        let disk: i32 = self.new_part_disk.trim().parse().unwrap_or(0);
                        let size: u64 = self.new_part_size.trim().parse().unwrap_or(0);
                        let letter = self.new_part_letter.clone();
                        let fs = self.new_part_fs.clone();
                        let lbl = self.new_part_label.clone();
                        let free_mb = disks_free.iter()
                            .find(|d| d.disk == disk)
                            .map(|d| d.free / 1048576)
                            .unwrap_or(u64::MAX);
                        if disks_free.is_empty() {
                            self.rep_log_mut().push(disk::create_partition(disk, size, &letter, &fs, &lbl));
                            self.disks_loaded = false;
                        } else if free_mb < 1 {
                            self.rep_log_mut().push(format!("❌ 磁盘 {} 无未分配空间；需先压缩某卷腾出空间（卷内剩余不能新建分区）", disk));
                        } else if size > 0 && size > free_mb {
                            self.rep_log_mut().push(format!("❌ 磁盘 {} 未分配空闲 {:.1} GB，小于申请的 {} MB", disk, free_mb as f64 / 1024.0, size));
                        } else {
                            self.rep_log_mut().push(disk::create_partition(disk, size, &letter, &fs, &lbl));
                            self.disks_loaded = false;
                        }
                    }
                });

                // 压缩卷（缩小）：选中原卷，输入目标 MB，先压出未分配空间。
                body.horizontal(|h| {
                    h.label("压缩卷到：");
                    h.add(egui::TextEdit::singleline(&mut self.resize_size).desired_width(90.0));
                    h.label("MB（小于当前大小）");
                    if ui::ghost_button(h, "📉 缩小所选分区").clicked() {
                        if let Some(s) = &sel {
                            let size: u64 = self.resize_size.trim().parse().unwrap_or(0);
                            self.rep_log_mut().push(disk::resize_to(&s.letter, size));
                            self.disks_loaded = false;
                        } else {
                            self.rep_log_mut().push("❌ 请先在上方列表选中要缩小的分区".to_string());
                        }
                    }
                });
                body.label(egui::RichText::new("删除分区、格式化会清空数据，操作前请备份；需管理员权限。").weak());
                self.print_log(body, self.rep_log_current());
            }
            "系统修复" => {
                ui::card(body, "系统安装目录", |c| {
                    let gap = 12.0;
                    let card_w = ((c.available_width() - gap) / 2.0).max(260.0);
                    c.horizontal_top(|h| {
                        h.allocate_ui_with_layout(egui::Vec2::new(card_w, 126.0), egui::Layout::top_down(egui::Align::Min), |ch| {
                            self.external_card(ch, "微 PE 工具箱", "纯净 PE 装机维护", "用于制作启动 U 盘、备份数据、分区和安装系统，适合系统无法正常启动时使用。", "https://www.wepe.com.cn/");
                        });
                        h.add_space(gap);
                        h.allocate_ui_with_layout(egui::Vec2::new(card_w, 126.0), egui::Layout::top_down(egui::Align::Min), |ch| {
                            self.external_card(ch, "微软官方 Windows 下载", "原版系统镜像", "从微软官网下载最新版 Windows 安装镜像，也可制作启动 U 盘或升级当前系统。", "https://www.microsoft.com/software-download/windows11");
                        });
                    });
                });
                body.add_space(8.0);
                body.horizontal(|h| {
                    if ui::primary_button(h, "SFC 系统文件扫描").clicked() {
                        self.rep_log_mut().push(tools::repair_system("sfc"));
                    }
                    if ui::ghost_button(h, "DISM 镜像修复").clicked() {
                        self.rep_log_mut().push(tools::repair_system("dism"));
                    }
                    if ui::ghost_button(h, "磁盘检查 chkdsk").clicked() {
                        self.rep_log_mut().push(tools::repair_system("chkdsk"));
                    }
                    if ui::ghost_button(h, "重置应用商店").clicked() {
                        self.rep_log_mut().push(tools::repair_system("store"));
                    }
                });
                self.placeholder(body, "SFC / DISM / chkdsk 需要管理员身份运行；结果在下方日志查看。");
                self.print_log(body, self.rep_log_current());
            }
            "网络修复" => {
                // 网络修复：对照 V4 蓝本三行按钮全集
                body.label(egui::RichText::new("网络修复").strong());
                let diag_ctx = body.ctx().clone();
                body.horizontal(|h| {
                    if ui::primary_button(h, "🔍 一键网络诊断").clicked() && !self.net_diag_running {
                        self.net_diag_running = true;
                        self.rep_log_mut().push("正在后台诊断网络，请稍候…".to_string());
                        std::thread::spawn(move || {
                            let r = tools::net_diagnose();
                            NET_DIAG.lock().unwrap().replace(r);
                            diag_ctx.request_repaint();
                        });
                    }
                    if self.net_diag_running {
                        h.label(egui::RichText::new("诊断中…").weak());
                    }
                    if ui::ghost_button(h, "刷新 DNS 缓存").clicked() {
                        self.rep_log_mut().extend(tools::flush_dns());
                    }
                    if ui::ghost_button(h, "重置 Winsock").clicked() {
                        self.net_reset_pending = "winsock".to_string();
                        self.net_reset_confirm = true;
                    }
                    if ui::ghost_button(h, "重置 TCP/IP").clicked() {
                        self.net_reset_pending = "tcpip".to_string();
                        self.net_reset_confirm = true;
                    }
                });
                body.horizontal(|h| {
                    if ui::ghost_button(h, "🚫 关闭系统代理").clicked() {
                        self.rep_log_mut().extend(tools::disable_proxy());
                    }
                    if ui::ghost_button(h, "📋 备份并清理 hosts").clicked() {
                        self.rep_log_mut().extend(tools::hosts_backup_clean());
                    }
                    if ui::ghost_button(h, "♻ 恢复 hosts 备份").clicked() {
                        self.rep_log_mut().extend(tools::hosts_restore());
                    }
                    if ui::ghost_button(h, "⚙ 打开网络设置").clicked() {
                        tools::open_network_settings();
                    }
                });
                body.horizontal(|h| {
                    if ui::ghost_button(h, "🔓 解除带宽保留（20%→0）").clicked() {
                        self.rep_log_mut().extend(tools::set_bandwidth_reserve(true));
                    }
                    if ui::ghost_button(h, "↩ 恢复默认 20%").clicked() {
                        self.rep_log_mut().extend(tools::set_bandwidth_reserve(false));
                    }
                });
                body.label(egui::RichText::new("Win11 默认未启用带宽限制时，带宽保留项无实际收益，可随时回退；重置 Winsock / TCP-IP 需重启生效，静态 IP 会丢失，操作前请确认。").weak());

                // 备用：手动指定 DNS 与 LSP 修复
                body.horizontal(|h| {
                    h.label("DNS：");
                    h.add(egui::TextEdit::singleline(&mut self.dns_primary).desired_width(110.0));
                    h.add(egui::TextEdit::singleline(&mut self.dns_secondary).desired_width(110.0));
                    if ui::ghost_button(h, "DNS 修复").clicked() {
                        let primary = self.dns_primary.clone();
                        let secondary = self.dns_secondary.clone();
                        self.rep_log_mut().extend(tools::dns_fix(&primary, &secondary));
                    }
                    if ui::ghost_button(h, "LSP 修复").clicked() {
                        self.rep_log_mut().extend(tools::lsp_fix());
                    }
                });
                body.add_space(6.0);
                let ctx = body.ctx().clone();
                body.horizontal(|h| {
                    if ui::primary_button(h, "🚀 一键测速").clicked() && !self.speed_running {
                        self.speed_running = true;
                        self.speed_result = "正在测速，请稍候…".into();
                        std::thread::spawn(move || {
                            let r = tools::speed_test();
                            SPEED_RESULT.lock().unwrap().replace(r);
                            ctx.request_repaint();
                        });
                    }
                    if self.speed_running { h.label("测速中…"); }
                });
                if let Ok(mut g) = SPEED_RESULT.lock() {
                    if let Some(r) = g.take() {
                        self.speed_result = r;
                        self.speed_running = false;
                    }
                }
                if let Ok(mut g) = NET_DIAG.lock() {
                    if let Some(r) = g.take() {
                        self.net_diag_running = false;
                        self.rep_log_mut().extend(r);
                    }
                }
                if !self.speed_result.is_empty() {
                    body.label(egui::RichText::new(&self.speed_result).weak());
                }
                body.add_space(8.0);
                ui::card(body, "网络连接管理", |c| {
                    self.net_conns.load(c.ctx(), features::net_connections);
                    self.net_rule_map.load(c.ctx(), features::firewall_rule_status_map);
                    c.horizontal(|h| {
                        h.label("筛选：");
                        h.add(egui::TextEdit::singleline(&mut self.net_filter).desired_width(220.0));
                        if ui::ghost_button(h, "刷新连接").clicked() { self.net_conns.reset(); }
                    });
                    if let Some(conns) = self.net_conns.get() {
                        let q = self.net_filter.to_lowercase();
                        let rows: Vec<_> = conns.iter().filter(|x| q.is_empty() || x.process.to_lowercase().contains(&q) || x.remote.to_lowercase().contains(&q) || x.path.to_lowercase().contains(&q)).collect();
                        if rows.is_empty() {
                            c.label(egui::RichText::new("当前没有匹配的连接；可清空筛选或点击“刷新连接”。").weak());
                        } else {
                            c.label(egui::RichText::new(format!("共 {} 条连接，显示前 120 条；状态会显示“可联网 / 临时阻断 / 永久禁用”，操作按 EXE 路径写入防火墙规则。", rows.len())).weak());
                            let rule_map = self.net_rule_map.get().unwrap_or_default();
                            let statuses: Vec<u8> = rows.iter().take(120)
                                .map(|x| {
                                    if x.path.is_empty() || x.path.to_lowercase().contains("\\windows\\") {
                                        0
                                    } else {
                                        rule_map.get(&x.path.trim().trim_matches('"').to_lowercase()).copied().unwrap_or(0)
                                    }
                                })
                                .collect();
                            egui::ScrollArea::vertical()
                                .id_salt("net-conn-scroll")
                                .max_height(280.0)
                                .auto_shrink([false, false])
                                .show(c, |sc| {
                                    egui::Grid::new("net-conn-grid")
                                        .num_columns(7)
                                        .striped(true)
                                        .spacing(egui::Vec2::new(10.0, 6.0))
                                        .show(sc, |g| {
                                            g.label(egui::RichText::new("进程").strong());
                                            g.label(egui::RichText::new("PID").strong());
                                            g.label(egui::RichText::new("协议").strong());
                                            g.label(egui::RichText::new("本地").strong());
                                            g.label(egui::RichText::new("远程").strong());
                                            g.label(egui::RichText::new("联网状态").strong());
                                            g.label(egui::RichText::new("操作").strong());
                                            g.end_row();
                                            for (idx, x) in rows.iter().take(120).enumerate() {
                                                g.add(egui::Label::new(&x.process).truncate());
                                                g.label(x.pid.to_string());
                                                g.label(&x.protocol);
                                                g.add(egui::Label::new(&x.local).truncate());
                                                g.add(egui::Label::new(&x.remote).truncate());
                                                let status = statuses.get(idx).copied().unwrap_or(0);
                                                let status_text = match status {
                                                    2 => "⛔ 永久禁用",
                                                    1 => "🚫 临时阻断",
                                                    _ => "✅ 可联网",
                                                };
                                                let status_color = match status {
                                                    2 => ui::DANGER,
                                                    1 => ui::DANGER,
                                                    _ => ui::OK,
                                                };
                                                g.label(egui::RichText::new(status_text).color(status_color).strong());
                                                if !x.path.is_empty() && !x.path.to_lowercase().contains("\\windows\\") {
                                                    let path = x.path.clone();
                                                    let name = x.process.clone();
                                                    g.horizontal_top(|h| {
                                                        h.set_height(30.0);
                                                        h.spacing_mut().item_spacing.x = 6.0;
                                                        if ui::ghost_button(h, "阻断").clicked() {
                                                            self.rep_log_mut().push(features::firewall_block_exe(&path, &name));
                                                            self.net_conns.reset();
                                                            self.net_rule_map.reset();
                                                        }
                                                        if ui::danger_button(h, "永久禁用").clicked() {
                                                            self.rep_log_mut().push(features::firewall_permanent_block_exe(&path, &name));
                                                            self.net_conns.reset();
                                                            self.net_rule_map.reset();
                                                        }
                                                        if ui::ghost_button(h, "恢复联网").clicked() {
                                                            self.rep_log_mut().push(features::firewall_restore_exe(&path));
                                                            self.net_conns.reset();
                                                            self.net_rule_map.reset();
                                                        }
                                                    });
                                                } else {
                                                    g.label(egui::RichText::new("系统/无路径").weak());
                                                }
                                                g.end_row();
                                            }
                                        });
                                });
                        }
                    } else {
                        c.label(egui::RichText::new("正在后台读取网络连接，界面不会卡顿…").weak());
                    }
                });

                // 网卡与网速调优（自软件优化页迁入）
                body.add_space(8.0);
                body.label(egui::RichText::new("网卡与网速").strong());
                self.nics.load(body.ctx(), features::list_adapters);
                let nics = self.nics.get().unwrap_or_default();
                if nics.is_empty() {
                    body.label(egui::RichText::new("正在后台读取网卡信息…").weak());
                } else {
                    if self.net_adapter.is_empty() {
                        self.net_adapter = nics[0].name.clone();
                    }
                    body.horizontal(|h| {
                        h.label("网卡：");
                        egui::ComboBox::from_id_salt("nic-sel-repair").selected_text(&self.net_adapter).show_ui(h, |cb| {
                            for n in &nics {
                                cb.selectable_value(&mut self.net_adapter, n.name.clone(), format!("{}（{}）", n.name, n.desc));
                            }
                        });
                    });
                    if let Some(n) = nics.iter().find(|n| n.name == self.net_adapter) {
                        body.label(egui::RichText::new(format!("状态：{}", n.info)).weak());
                    }
                    body.horizontal(|h| {
                        if ui::primary_button(h, "⚡ 应用网络调优").clicked() {
                            self.rep_log_mut().extend(features::net_tweak());
                        }
                        if ui::ghost_button(h, "🔌 网卡保持供电").clicked() {
                            let nic = self.net_adapter.clone();
                            if !nic.is_empty() {
                                self.rep_log_mut().push(features::nic_power_keep(&nic));
                            }
                        }
                        if ui::ghost_button(h, "↩ 恢复默认").clicked() {
                            self.rep_log_mut().extend(features::net_tweak_revert());
                        }
                    });
                }
                body.label(egui::RichText::new("含解除 20% QoS 带宽预留、关闭网络节流、传递优化仅走 HTTP；重启后完全生效，部分项需管理员。").weak());

                // 一键共享文件夹 / 分区
                body.add_space(8.0);
                body.label(egui::RichText::new("一键共享文件夹 / 分区").strong());
                body.horizontal(|h| {
                    h.label("路径：");
                    h.add(egui::TextEdit::singleline(&mut self.share_dir).desired_width(260.0));
                    if ui::ghost_button(h, "📂 浏览").clicked() {
                        if let Some(p) = rfd::FileDialog::new().pick_folder() {
                            self.share_dir = p.to_string_lossy().into_owned();
                            if self.share_name.is_empty() {
                                self.share_name = std::path::Path::new(&self.share_dir)
                                    .file_name().map(|s| s.to_string_lossy().into_owned())
                                    .unwrap_or_default();
                            }
                        }
                    }
                });
                body.horizontal(|h| {
                    h.label("共享名：");
                    h.add(egui::TextEdit::singleline(&mut self.share_name).desired_width(160.0));
                    if ui::primary_button(h, "📤 开始共享").clicked() {
                        let dir = self.share_dir.clone();
                        let name = self.share_name.clone();
                        self.rep_log_mut().push(features::share_folder(&dir, &name));
                    }
                    if ui::ghost_button(h, "↩ 解除共享").clicked() {
                        let name = self.share_name.clone();
                        self.rep_log_mut().push(features::unshare_folder(&name));
                    }
                    if ui::ghost_button(h, "🔎 验证共享").clicked() {
                        let name = self.share_name.clone();
                        self.rep_log_mut().push(features::verify_share(&name));
                    }
                    if ui::ghost_button(h, "🌐 打开 \\localhost").clicked() {
                        let _ = reg::run_cmd("explorer", &["\\\\localhost"]);
                    }
                });
                body.label(egui::RichText::new("按微软 Windows 11 官方流程配置：专用网络、网络发现、文件与打印机共享、SMB 共享、Everyone 读取/写入及 NTFS 继承授权，并通过 \\\\localhost 实测。微软说明：Win11 可通过“授予访问权限 → 特定人员 → 所有人”共享；图标是否变化不是成功依据。若提示密码保护共享，请在“高级共享设置 → 所有网络”中关闭。共享分区根目录前请确认无敏感数据，操作需管理员。").weak());

                if self.net_reset_confirm {
                    let msg = if self.net_reset_pending == "tcpip" {
                        "重置 TCP/IP 将还原网络协议栈，静态 IP / 网关 / DNS 等手动配置会丢失，需重启后生效；是否继续？"
                    } else {
                        "重置 Winsock 将重建网络套接字，部分 VPN、代理、加速器或抓包软件可能需要重装，需重启后生效；是否继续？"
                    };
                    egui::Window::new("确认网络重置").collapsible(false).resizable(false).show(body, |w| {
                        w.label(egui::RichText::new(msg).color(ui::DANGER));
                        w.horizontal(|h| {
                            if ui::danger_button(h, "确认重置").clicked() {
                                if self.net_reset_pending == "tcpip" {
                                    self.rep_log_mut().extend(tools::reset_tcpip());
                                } else {
                                    self.rep_log_mut().extend(tools::reset_winsock());
                                }
                                self.net_reset_confirm = false;
                                self.net_reset_pending.clear();
                            }
                            if ui::ghost_button(h, "取消").clicked() {
                                self.net_reset_confirm = false;
                                self.net_reset_pending.clear();
                            }
                        });
                    });
                }

                self.print_log(body, self.rep_log_current());
            }
            "数据恢复" => {
                ui::card(body, "恢复向导", |c| {
                    c.horizontal(|h| {
                        h.label("① 选择恢复目标：");
                        h.add(egui::TextEdit::singleline(&mut self.restore_dir).desired_width(320.0));
                        if ui::ghost_button(h, "浏览").clicked() {
                            if let Some(p) = rfd::FileDialog::new().pick_folder() {
                                self.restore_dir = p.to_string_lossy().into();
                            }
                        }
                    });
                    c.label(egui::RichText::new("② 扫描来源：回收站、卷影副本；深度恢复建议先做磁盘镜像，不要把文件恢复到源盘。").weak());
                    c.label(egui::RichText::new("③ 勾选文件后恢复。SSD 已 TRIM、覆盖写入或物理损坏的文件可能无法恢复。").weak());
                });
                body.add_space(8.0);

                body.add_space(6.0);
                body.horizontal(|h| {
                    h.label(egui::RichText::new("回收站").strong());
                    if ui::ghost_button(h, "🔍 扫描回收站").clicked() {
                        self.recycle = recovery::recycle_bin();
                        self.recycle_checked = vec![false; self.recycle.len()];
                        let total = self.recycle.len();
                        self.rep_log_mut().push(format!("回收站共 {} 项", total));
                    }
                });
                if self.recycle.is_empty() {
                    body.label(egui::RichText::new("尚未扫描或回收站暂无已删除文件（清空回收站后无法通过本页还原）。").weak());
                } else {
                    egui::Grid::new("recycle-grid").num_columns(4).striped(true).show(body, |g| {
                        g.label("选择");
                        g.label("名称");
                        g.label("大小");
                        g.label("原路径");
                        g.end_row();
                        for (i, it) in self.recycle.iter_mut().enumerate() {
                            let mut checked = self.recycle_checked.get(i).copied().unwrap_or(false);
                            g.checkbox(&mut checked, "");
                            if let Some(c) = self.recycle_checked.get_mut(i) { *c = checked; }
                            g.label(&it.name);
                            g.label(recovery::fmt_size(it.size));
                            g.label(&it.original);
                            g.end_row();
                        }
                    });
                    body.horizontal(|h| {
                        if ui::primary_button(h, "♻️ 还原勾选文件").clicked() {
                            let dir = self.restore_dir.clone();
                            let selected: Vec<recovery::RecycleItem> = self.recycle.iter().enumerate()
                                .filter(|(i, _)| self.recycle_checked.get(*i).copied().unwrap_or(false))
                                .map(|(_, it)| it.clone())
                                .collect();
                            for it in &selected {
                                self.rep_log_mut().push(recovery::restore_recycle(it, &dir));
                            }
                        }
                        if ui::ghost_button(h, "全选").clicked() {
                            self.recycle_checked = vec![true; self.recycle.len()];
                        }
                        if ui::ghost_button(h, "全不选").clicked() {
                            self.recycle_checked = vec![false; self.recycle.len()];
                        }
                    });
                }

                body.add_space(6.0);
                body.horizontal(|h| {
                    h.label(egui::RichText::new("卷影副本（上一版文件）").strong());
                    if ui::ghost_button(h, "🔍 列出副本").clicked() {
                        self.shadows = recovery::shadows();
                        let total = self.shadows.len();
                        self.rep_log_mut().push(format!("卷影副本共 {} 代", total));
                    }
                });
                if self.shadows.is_empty() {
                    body.label(egui::RichText::new("本机暂无还原点 / 影子副本；开启系统保护后，系统会在改动前留存上一版文件。").weak());
                } else {
                    egui::Grid::new("shadow-grid").num_columns(2).striped(true).show(body, |g| {
                        g.label("时间");
                        g.label("卷");
                        g.end_row();
                        for s in &self.shadows {
                            g.label(&s.created);
                            g.label(&s.volume);
                            g.end_row();
                        }
                    });
                    body.horizontal(|h| {
                        h.label("文件相对路径（如 Users\\G\\Documents）：");
                        h.add(egui::TextEdit::singleline(&mut self.shadow_rel).desired_width(260.0));
                    });
                    if ui::primary_button(body, "🕐 从最新副本恢复").clicked() {
                        if let Some(s) = self.shadows.first().cloned() {
                            let rel = self.shadow_rel.clone();
                            let dir = self.restore_dir.clone();
                            let (_, msg) = recovery::restore_from_shadow(&s.device, &rel, &dir);
                            self.rep_log_mut().push(msg);
                        }
                    }
                }
                body.label(egui::RichText::new("误删后请尽快停止写入目标盘；恢复文件请先核对再使用。").weak());
                self.print_log(body, self.rep_log_current());
            }
            _ => self.placeholder(body, ""),
        }
    }

    /// 当前软件优化子标签的日志（按标签隔离，避免历史日志串到别的标签）。
    fn sw_log_mut(&mut self) -> &mut Vec<String> {
        let k = self.tab.clone();
        let log = self.software_log.entry(k).or_default();
        Self::trim_log(log);
        log
    }
    fn sw_log_current(&self) -> &[String] {
        self.software_log.get(&self.tab).map(|v| v.as_slice()).unwrap_or_default()
    }

    /// 当前系统修复子标签的日志（按标签隔离，避免历史日志串到别的标签）。
    fn rep_log_mut(&mut self) -> &mut Vec<String> {
        let k = self.tab.clone();
        let log = self.repair_log.entry(k).or_default();
        Self::trim_log(log);
        log
    }
    fn rep_log_current(&self) -> &[String] {
        self.repair_log.get(&self.tab).map(|v| v.as_slice()).unwrap_or_default()
    }

    /// 当前垃圾清理子标签的日志（按标签隔离，避免各工序记录混在一块）。
    fn maint_log_mut(&mut self) -> &mut Vec<String> {
        let k = self.tab.clone();
        let log = self.maintain_log.entry(k).or_default();
        Self::trim_log(log);
        log
    }
    fn maint_log_current(&self) -> &[String] {
        self.maintain_log.get(&self.tab).map(|v| v.as_slice()).unwrap_or_default()
    }

    fn print_log(&self, body: &mut egui::Ui, log: &[String]) {
        if !log.is_empty() {
            let lines: Vec<&String> = log.iter().rev().take(200).collect();
            // 日志区使用按当前子标签隔离的独立滚动 id：避免与外层列表/其它标签
            // 的 ScrollArea 共用同一个 ui id，出现“滚列表时日志跟着滚”的联动。
            egui::ScrollArea::vertical()
                .id_salt(format!("log_area_{}", self.tab))
                .max_height(170.0)
                .auto_shrink([false, false])
                .show(body, |l| {
                    for line in lines.into_iter().rev() {
                        let color = if line.starts_with("✅") || line.starts_with("✓") || line.starts_with("↩") { ui::OK }
                        else if line.starts_with("❌") || line.starts_with("失败") || line.starts_with("错误") { ui::DANGER }
                        else { ui::TEXT_GRAY };
                        l.label(egui::RichText::new(line).color(color).size(12.0));
                    }
                });
        }
    }

    /// 限制各模块日志长度，避免长时间运行后日志数组无限增长。
    fn trim_log(log: &mut Vec<String>) {
        const MAX_LOG_LINES: usize = 300;
        if log.len() > MAX_LOG_LINES {
            let remove = log.len() - MAX_LOG_LINES;
            log.drain(0..remove);
        }
    }
}