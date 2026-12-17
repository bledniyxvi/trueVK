use eframe::egui;
use std::path::Path;
use std::sync::Arc;

pub const APP_NAME: &str = "trueVK";

pub const BG: egui::Color32 = egui::Color32::from_rgb(0x0B, 0x0B, 0x0F);
pub const PANEL: egui::Color32 = egui::Color32::from_rgb(0x10, 0x10, 0x15);
pub const DECK: egui::Color32 = egui::Color32::from_rgb(0x0E, 0x0E, 0x13);
pub const SURFACE: egui::Color32 = egui::Color32::from_rgb(0x16, 0x16, 0x1D);
pub const SURFACE_HIGH: egui::Color32 = egui::Color32::from_rgb(0x1E, 0x1E, 0x28);
pub const HOVER: egui::Color32 = egui::Color32::from_rgb(0x1C, 0x1C, 0x25);
pub const SELECTED: egui::Color32 = egui::Color32::from_rgb(0x24, 0x12, 0x19);
pub const BORDER: egui::Color32 = egui::Color32::from_rgb(0x23, 0x23, 0x2D);
pub const HAIRLINE: egui::Color32 = egui::Color32::from_rgb(0x2E, 0x2E, 0x3A);
pub const TEXT: egui::Color32 = egui::Color32::from_rgb(0xEC, 0xE9, 0xE6);
pub const MUTED: egui::Color32 = egui::Color32::from_rgb(0x7C, 0x7C, 0x88);
pub const ACCENT: egui::Color32 = egui::Color32::from_rgb(0xFF, 0x33, 0x55);
pub const ACCENT_HOVER: egui::Color32 = egui::Color32::from_rgb(0xFF, 0x4D, 0x6D);
pub const ACCENT_DIM: egui::Color32 = egui::Color32::from_rgb(0x5A, 0x16, 0x26);
pub const WARN: egui::Color32 = egui::Color32::from_rgb(0xFF, 0xB0, 0x20);

pub const RADIUS_SM: u8 = 8;
pub const RADIUS_MD: u8 = 12;
pub const RADIUS_LG: u8 = 16;

const INTER_REGULAR: &[u8] = include_bytes!("../assets/fonts/Inter-Regular.ttf");
const INTER_SEMIBOLD: &[u8] = include_bytes!("../assets/fonts/Inter-SemiBold.ttf");
const JETBRAINS_MONO: &[u8] = include_bytes!("../assets/fonts/JetBrainsMono-Regular.ttf");

pub const SEMIBOLD_FAMILY: &str = "inter_semibold";
pub const MONO_FAMILY: &str = "mono";

pub fn semibold_font(size: f32) -> egui::FontId {
    named_font(SEMIBOLD_FAMILY, size)
}

pub fn mono_font(size: f32) -> egui::FontId {
    named_font(MONO_FAMILY, size)
}

fn named_font(name: &str, size: f32) -> egui::FontId {
    egui::FontId::new(size, egui::FontFamily::Name(Arc::from(name)))
}

fn insert_at(names: &mut Vec<String>, name: &str, index: usize) {
    names.retain(|value| value != name);
    let pos = index.min(names.len());
    names.insert(pos, name.to_owned());
}

pub fn apply(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.dark_mode = true;
    visuals.override_text_color = None;
    visuals.weak_text_color = Some(MUTED);
    visuals.hyperlink_color = ACCENT;
    visuals.warn_fg_color = WARN;
    visuals.error_fg_color = WARN;
    visuals.faint_bg_color = SURFACE;
    visuals.extreme_bg_color = SURFACE;
    visuals.text_edit_bg_color = Some(SURFACE);
    visuals.code_bg_color = SURFACE;
    visuals.window_fill = BG;
    visuals.window_stroke = egui::Stroke::new(1.0, BORDER);
    visuals.window_corner_radius = egui::CornerRadius::same(RADIUS_MD);
    visuals.menu_corner_radius = egui::CornerRadius::same(RADIUS_MD);
    visuals.panel_fill = PANEL;
    visuals.selection.bg_fill = SELECTED;
    visuals.selection.stroke = egui::Stroke::new(1.0, ACCENT);
    let text_stroke = egui::Stroke::new(1.0, TEXT);
    visuals.widgets.noninteractive.weak_bg_fill = SURFACE;
    visuals.widgets.noninteractive.bg_fill = PANEL;
    visuals.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0, BORDER);
    visuals.widgets.noninteractive.fg_stroke = text_stroke;
    visuals.widgets.noninteractive.corner_radius = egui::CornerRadius::same(RADIUS_SM);
    visuals.widgets.inactive.weak_bg_fill = SURFACE;
    visuals.widgets.inactive.bg_fill = HOVER;
    visuals.widgets.inactive.bg_stroke = egui::Stroke::new(1.0, BORDER);
    visuals.widgets.inactive.fg_stroke = text_stroke;
    visuals.widgets.inactive.corner_radius = egui::CornerRadius::same(RADIUS_SM);
    visuals.widgets.hovered.weak_bg_fill = HOVER;
    visuals.widgets.hovered.bg_fill = HOVER;
    visuals.widgets.hovered.bg_stroke = egui::Stroke::new(1.0, ACCENT_DIM);
    visuals.widgets.hovered.fg_stroke = text_stroke;
    visuals.widgets.hovered.corner_radius = egui::CornerRadius::same(RADIUS_SM);
    visuals.widgets.active.weak_bg_fill = ACCENT_DIM;
    visuals.widgets.active.bg_fill = ACCENT_DIM;
    visuals.widgets.active.bg_stroke = egui::Stroke::new(1.0, ACCENT);
    visuals.widgets.active.fg_stroke = text_stroke;
    visuals.widgets.active.corner_radius = egui::CornerRadius::same(RADIUS_SM);
    visuals.widgets.open.weak_bg_fill = SURFACE;
    visuals.widgets.open.bg_fill = SURFACE;
    visuals.widgets.open.bg_stroke = egui::Stroke::new(1.0, BORDER);
    visuals.widgets.open.fg_stroke = text_stroke;
    visuals.widgets.open.corner_radius = egui::CornerRadius::same(RADIUS_SM);
    ctx.set_visuals_of(egui::Theme::Dark, visuals);
    ctx.set_theme(egui::ThemePreference::Dark);
    ctx.all_styles_mut(|style| {
        style.text_styles = [
            (egui::TextStyle::Small, egui::FontId::proportional(12.0)),
            (egui::TextStyle::Body, egui::FontId::proportional(14.0)),
            (egui::TextStyle::Button, egui::FontId::proportional(14.0)),
            (egui::TextStyle::Heading, semibold_font(20.0)),
            (egui::TextStyle::Monospace, egui::FontId::new(13.0, egui::FontFamily::Monospace)),
        ]
        .into();
        style.spacing.item_spacing = egui::vec2(10.0, 5.0);
        style.spacing.window_margin = egui::Margin::same(10);
        style.spacing.button_padding = egui::vec2(10.0, 4.0);
        let mut scroll = egui::style::ScrollStyle::thin();
        scroll.bar_width = 6.0;
        scroll.floating_width = 4.0;
        scroll.floating_allocated_width = 4.0;
        scroll.foreground_color = false;
        style.spacing.scroll = scroll;
    });
}

pub fn font_definitions(cjk: Option<(Vec<u8>, u32)>, indic: Option<(Vec<u8>, u32)>) -> egui::FontDefinitions {
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert("InterRegular".to_owned(), Arc::new(egui::FontData::from_static(INTER_REGULAR)));
    fonts.font_data.insert("InterSemiBold".to_owned(), Arc::new(egui::FontData::from_static(INTER_SEMIBOLD)));
    fonts.font_data.insert("JetBrainsMono".to_owned(), Arc::new(egui::FontData::from_static(JETBRAINS_MONO)));
    if let Some(names) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
        insert_at(names, "InterRegular", 0);
    }
    if let Some(names) = fonts.families.get_mut(&egui::FontFamily::Monospace) {
        insert_at(names, "JetBrainsMono", 0);
    }
    fonts.families.insert(
        egui::FontFamily::Name(Arc::from(SEMIBOLD_FAMILY)),
        vec!["InterSemiBold".to_owned()],
    );
    fonts.families.insert(
        egui::FontFamily::Name(Arc::from(MONO_FAMILY)),
        vec!["JetBrainsMono".to_owned()],
    );
    for (name, data) in [("CJK", cjk), ("Indic", indic)] {
        if let Some((bytes, index)) = data {
            fonts.font_data.insert(name.to_owned(), Arc::new(egui::FontData::from_blob(Arc::new(bytes), index)));
            for family in [
                egui::FontFamily::Proportional,
                egui::FontFamily::Name(Arc::from(SEMIBOLD_FAMILY)),
            ] {
                if let Some(names) = fonts.families.get_mut(&family) {
                    let pos = names.len();
                    insert_at(names, name, pos);
                }
            }
        }
    }
    fonts
}

pub fn needs_cjk(text: &str) -> bool {
    text.chars().any(|c| {
        matches!(
            c,
            '\u{3040}'..='\u{30FF}' | '\u{3400}'..='\u{9FFF}' | '\u{AC00}'..='\u{D7AF}'
        )
    })
}

pub fn needs_indic(text: &str) -> bool {
    text.chars().any(|c| {
        matches!(
            c,
            '\u{0900}'..='\u{0DFF}' | '\u{0E00}'..='\u{0EFF}' | '\u{1000}'..='\u{109F}' | '\u{1780}'..='\u{17FF}'
        )
    })
}

pub fn indic_font_bytes() -> Option<(Vec<u8>, u32)> {
    for name in ["Nirmala.ttc", "LeelawUI.ttf", "LeelaUIb.ttf"] {
        let path = Path::new(r"C:\Windows\Fonts").join(name);
        if let Ok(bytes) = std::fs::read(path) {
            return Some((bytes, 0));
        }
    }
    None
}

pub fn cjk_font_bytes() -> Option<(Vec<u8>, u32)> {
    for name in ["msyh.ttc", "YuGothM.ttc", "malgun.ttf"] {
        let path = Path::new(r"C:\Windows\Fonts").join(name);
        if let Ok(bytes) = std::fs::read(path) {
            return Some((bytes, 0));
        }
    }
    None
}
