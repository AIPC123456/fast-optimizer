//! 统一配色与界面辅助（对齐 V4 WinForms 风格：深色侧栏 + 浅色卡片 + 蓝色主色）。

use egui::Color32;

pub const BACK: Color32 = Color32::from_rgb(243, 245, 248);
pub const CARD: Color32 = Color32::WHITE;
pub const ACCENT: Color32 = Color32::from_rgb(0, 112, 192);
pub const TEXT_DARK: Color32 = Color32::from_rgb(32, 38, 45);
pub const TEXT_GRAY: Color32 = Color32::from_rgb(108, 117, 125);
pub const DANGER: Color32 = Color32::from_rgb(196, 43, 43);
pub const OK: Color32 = Color32::from_rgb(22, 135, 84);
pub const NAV_BG: Color32 = Color32::from_rgb(26, 34, 46);
pub const NAV_HOVER: Color32 = Color32::from_rgb(40, 52, 68);
pub const LINE: Color32 = Color32::from_rgb(226, 232, 240);

const R6: egui::CornerRadius = egui::CornerRadius::same(6);

/// 初始化全局浅色样式与字体。
pub fn setup_style(ctx: &egui::Context) {
    ctx.set_theme(egui::Theme::Light);
    ctx.global_style_mut(|style| {
        style.visuals.dark_mode = false;
        style.visuals.panel_fill = BACK;
        style.visuals.window_fill = CARD;
        style.visuals.faint_bg_color = LINE;
        style.visuals.extreme_bg_color = CARD;
        style.text_styles = [
            (egui::TextStyle::Body, egui::FontId::proportional(14.0)),
            (egui::TextStyle::Button, egui::FontId::proportional(14.0)),
            (egui::TextStyle::Heading, egui::FontId::proportional(18.0)),
            (egui::TextStyle::Monospace, egui::FontId::monospace(13.0)),
        ]
        .into();
    });
}

/// 渲染一行可换行的子标签条，返回是否切换了标签。
pub fn tab_bar(ui: &mut egui::Ui, tabs: &[&'static str], current: &mut String) -> bool {
    let mut changed = false;
    ui.horizontal_wrapped(|h| {
        for &tab in tabs {
            let active = current.as_str() == tab;
            let btn = h.add(
                egui::Button::new(egui::RichText::new(tab).color(if active { Color32::WHITE } else { TEXT_DARK }))
                    .min_size(egui::Vec2::new(0.0, 30.0))
                    .corner_radius(R6)
                    .fill(if active { ACCENT } else { CARD }),
            );
            if btn.clicked() {
                *current = tab.to_string();
                changed = true;
            }
        }
    });
    changed
}

/// 卡片容器：白底、圆角、内边距。
pub fn card<R>(ui: &mut egui::Ui, title: &str, add_contents: impl FnOnce(&mut egui::Ui) -> R) -> R {
    egui::Frame::default()
        .fill(CARD)
        .stroke(egui::Stroke::new(1.0, LINE))
        .corner_radius(R6)
        .inner_margin(egui::Vec2::new(12.0, 10.0))
        .show(ui, |body| {
            if !title.is_empty() {
                body.label(egui::RichText::new(title).strong().color(TEXT_DARK));
                body.add_space(4.0);
            }
            add_contents(body)
        })
        .inner
}

/// 主按钮（蓝色填充）。
pub fn primary_button(ui: &mut egui::Ui, text: &str) -> egui::Response {
    ui.add(egui::Button::new(egui::RichText::new(text).color(Color32::WHITE))
        .min_size(egui::Vec2::new(0.0, 30.0))
        .corner_radius(R6)
        .fill(ACCENT))
}

/// 次按钮（白底描边）。
pub fn ghost_button(ui: &mut egui::Ui, text: &str) -> egui::Response {
    ui.add(egui::Button::new(text)
        .min_size(egui::Vec2::new(0.0, 30.0))
        .corner_radius(R6)
        .fill(CARD))
}

/// 危险按钮（红填充白字）。
pub fn danger_button(ui: &mut egui::Ui, text: &str) -> egui::Response {
    ui.add(egui::Button::new(egui::RichText::new(text).color(Color32::WHITE))
        .min_size(egui::Vec2::new(0.0, 30.0))
        .corner_radius(R6)
        .fill(DANGER))
}
