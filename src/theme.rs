use eframe::egui;
use std::path::Path;
use std::sync::{Arc, LazyLock};

pub const APP_NAME: &str = "trueVK";

pub const BG: egui::Color32 = egui::Color32::from_rgb(0x0A, 0x0D, 0x13);
pub const PANEL: egui::Color32 = egui::Color32::from_rgb(0x10, 0x14, 0x1D);
pub const DECK: egui::Color32 = egui::Color32::from_rgb(0x0E, 0x12, 0x1A);
pub const SURFACE: egui::Color32 = egui::Color32::from_rgb(0x15, 0x1A, 0x24);
pub const SURFACE_HIGH: egui::Color32 = egui::Color32::from_rgb(0x1C, 0x23, 0x30);
pub const HOVER: egui::Color32 = egui::Color32::from_rgb(0x1A, 0x21, 0x2E);
pub const ROW_HOVER: egui::Color32 = egui::Color32::from_rgb(0x13, 0x19, 0x23);
pub const ROW_PLAYING: egui::Color32 = egui::Color32::from_rgb(0x12, 0x1E, 0x32);
pub const SELECTED: egui::Color32 = egui::Color32::from_rgb(0x17, 0x2A, 0x47);
pub const BORDER: egui::Color32 = egui::Color32::from_rgb(0x20, 0x28, 0x36);
pub const HAIRLINE: egui::Color32 = egui::Color32::from_rgb(0x2C, 0x36, 0x47);
pub const TEXT: egui::Color32 = egui::Color32::from_rgb(0xEE, 0xF2, 0xF8);
pub const TEXT_SOFT: egui::Color32 = egui::Color32::from_rgb(0xD3, 0xDA, 0xE6);
pub const MUTED: egui::Color32 = egui::Color32::from_rgb(0x89, 0x94, 0xA8);
pub const FAINT: egui::Color32 = egui::Color32::from_rgb(0x5E, 0x69, 0x7D);
pub const ACCENT: egui::Color32 = egui::Color32::from_rgb(0x4C, 0x8D, 0xFF);
pub const ACCENT_HOVER: egui::Color32 = egui::Color32::from_rgb(0x70, 0xA5, 0xFF);
pub const ACCENT_PRESSED: egui::Color32 = egui::Color32::from_rgb(0x3B, 0x78, 0xE6);
pub const ACCENT_DIM: egui::Color32 = egui::Color32::from_rgb(0x1D, 0x3A, 0x66);
pub const ACCENT_ON: egui::Color32 = egui::Color32::from_rgb(0x06, 0x10, 0x22);
pub const DANGER: egui::Color32 = egui::Color32::from_rgb(0xEF, 0x5D, 0x69);
pub const WARN: egui::Color32 = egui::Color32::from_rgb(0xF2, 0xB8, 0x5C);

pub const RADIUS_SM: u8 = 8;
pub const RADIUS_MD: u8 = 12;
pub const RADIUS_LG: u8 = 16;
pub const RADIUS_ROW: u8 = 10;

pub fn accent_alpha(alpha: u8) -> egui::Color32 {
    let [r, g, b, _] = ACCENT.to_array();
    egui::Color32::from_rgba_unmultiplied(r, g, b, alpha)
}

pub fn warn_alpha(alpha: u8) -> egui::Color32 {
    let [r, g, b, _] = WARN.to_array();
    egui::Color32::from_rgba_unmultiplied(r, g, b, alpha)
}

const INTER_REGULAR: &[u8] = include_bytes!("../assets/fonts/Inter-Regular.ttf");
const INTER_SEMIBOLD: &[u8] = include_bytes!("../assets/fonts/Inter-SemiBold.ttf");
const JETBRAINS_MONO: &[u8] = include_bytes!("../assets/fonts/JetBrainsMono-Regular.ttf");

pub const SEMIBOLD_FAMILY: &str = "inter_semibold";
pub const MONO_FAMILY: &str = "mono";

static SEMIBOLD_FAMILY_ARC: LazyLock<Arc<str>> = LazyLock::new(|| Arc::from(SEMIBOLD_FAMILY));
static MONO_FAMILY_ARC: LazyLock<Arc<str>> = LazyLock::new(|| Arc::from(MONO_FAMILY));

pub fn semibold_font(size: f32) -> egui::FontId {
    egui::FontId::new(size, egui::FontFamily::Name(Arc::clone(&*SEMIBOLD_FAMILY_ARC)))
}

pub fn mono_font(size: f32) -> egui::FontId {
    egui::FontId::new(size, egui::FontFamily::Name(Arc::clone(&*MONO_FAMILY_ARC)))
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
    visuals.error_fg_color = DANGER;
    visuals.faint_bg_color = SURFACE;
    visuals.extreme_bg_color = SURFACE;
    visuals.text_edit_bg_color = Some(SURFACE);
    visuals.code_bg_color = SURFACE;
    visuals.window_fill = PANEL;
    visuals.window_stroke = egui::Stroke::new(1.0, BORDER);
    visuals.window_corner_radius = egui::CornerRadius::same(RADIUS_MD);
    visuals.menu_corner_radius = egui::CornerRadius::same(RADIUS_MD);
    visuals.panel_fill = BG;
    visuals.selection.bg_fill = SELECTED;
    visuals.selection.stroke = egui::Stroke::new(1.0, ACCENT);
    let text_stroke = egui::Stroke::new(1.0, TEXT);
    visuals.widgets.noninteractive.weak_bg_fill = SURFACE;
    visuals.widgets.noninteractive.bg_fill = PANEL;
    visuals.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0, BORDER);
    visuals.widgets.noninteractive.fg_stroke = egui::Stroke::new(1.0, TEXT_SOFT);
    visuals.widgets.noninteractive.corner_radius = egui::CornerRadius::same(RADIUS_SM);
    visuals.widgets.inactive.weak_bg_fill = SURFACE;
    visuals.widgets.inactive.bg_fill = HOVER;
    visuals.widgets.inactive.bg_stroke = egui::Stroke::new(1.0, BORDER);
    visuals.widgets.inactive.fg_stroke = egui::Stroke::new(1.0, TEXT_SOFT);
    visuals.widgets.inactive.corner_radius = egui::CornerRadius::same(RADIUS_SM);
    visuals.widgets.hovered.weak_bg_fill = HOVER;
    visuals.widgets.hovered.bg_fill = SURFACE_HIGH;
    visuals.widgets.hovered.bg_stroke = egui::Stroke::new(1.0, HAIRLINE);
    visuals.widgets.hovered.fg_stroke = text_stroke;
    visuals.widgets.hovered.corner_radius = egui::CornerRadius::same(RADIUS_SM);
    visuals.widgets.active.weak_bg_fill = ACCENT_DIM;
    visuals.widgets.active.bg_fill = ACCENT_DIM;
    visuals.widgets.active.bg_stroke = egui::Stroke::new(1.0, ACCENT);
    visuals.widgets.active.fg_stroke = text_stroke;
    visuals.widgets.active.corner_radius = egui::CornerRadius::same(RADIUS_SM);
    visuals.widgets.open.weak_bg_fill = SURFACE;
    visuals.widgets.open.bg_fill = SURFACE;
    visuals.widgets.open.bg_stroke = egui::Stroke::new(1.0, HAIRLINE);
    visuals.widgets.open.fg_stroke = text_stroke;
    visuals.widgets.open.corner_radius = egui::CornerRadius::same(RADIUS_SM);
    ctx.set_visuals_of(egui::Theme::Dark, visuals);
    ctx.set_theme(egui::ThemePreference::Dark);
    ctx.all_styles_mut(|style| {
        style.text_styles = [
            (egui::TextStyle::Small, egui::FontId::proportional(11.5)),
            (egui::TextStyle::Body, egui::FontId::proportional(13.5)),
            (egui::TextStyle::Button, egui::FontId::proportional(13.0)),
            (egui::TextStyle::Heading, semibold_font(19.0)),
            (egui::TextStyle::Monospace, egui::FontId::new(12.5, egui::FontFamily::Monospace)),
        ]
        .into();
        style.spacing.item_spacing = egui::vec2(8.0, 5.0);
        style.spacing.window_margin = egui::Margin::same(10);
        style.spacing.button_padding = egui::vec2(12.0, 5.0);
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
