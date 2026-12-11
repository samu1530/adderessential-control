//! Colours and typefaces: flat charcoal panels with one green accent.

use std::sync::Arc;

use eframe::egui::{
    self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Shadow, Stroke, TextStyle,
};

const fn grey(v: u8) -> Color32 {
    Color32::from_rgb(v, v, v)
}

pub const BG: Color32 = grey(0x14);
pub const CARD: Color32 = grey(0x1e);
pub const BORDER: Color32 = grey(0x2c);
pub const HOVER: Color32 = grey(0x2c);
/// Slider tracks, and the outlines of controls.
pub const TRACK: Color32 = grey(0x33);
pub const TEXT: Color32 = grey(0xd2);
pub const MUTED: Color32 = grey(0x99);
pub const FAINT: Color32 = grey(0x66);
/// Text on green.
pub const INK: Color32 = grey(0x11);
pub const ACCENT: Color32 = Color32::from_rgb(0x44, 0xd6, 0x2c);
/// The one corner used for boxes of every kind.
pub const CORNER: u8 = 2;

pub fn regular(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

pub fn medium(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("medium".into()))
}

/// The geometric face used for panel headings and tabs.
pub fn heading(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("heading".into()))
}

pub fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bold".into()))
}

fn fonts() -> FontDefinitions {
    let mut f = FontDefinitions::default();
    let fallback = f.families[&FontFamily::Proportional].clone();
    for (name, bytes) in [
        ("roboto", &include_bytes!("../assets/Roboto-Regular.ttf")[..]),
        ("roboto-medium", &include_bytes!("../assets/Roboto-Medium.ttf")[..]),
        ("montserrat", &include_bytes!("../assets/Montserrat-SemiBold.ttf")[..]),
        ("montserrat-bold", &include_bytes!("../assets/Montserrat-Bold.ttf")[..]),
    ] {
        f.font_data.insert(name.into(), Arc::new(FontData::from_static(bytes)));
    }
    let with = |first: &str| [vec![first.to_string()], fallback.clone()].concat();
    f.families.insert(FontFamily::Proportional, with("roboto"));
    f.families.insert(FontFamily::Name("medium".into()), with("roboto-medium"));
    f.families.insert(FontFamily::Name("heading".into()), with("montserrat"));
    f.families.insert(FontFamily::Name("bold".into()), with("montserrat-bold"));
    f
}

pub fn apply(ctx: &egui::Context) {
    ctx.set_fonts(fonts());
    ctx.set_theme(egui::Theme::Dark);
    ctx.all_styles_mut(|s| {
        s.text_styles.insert(TextStyle::Body, regular(14.0));
        s.text_styles.insert(TextStyle::Button, regular(14.0));
        s.spacing.item_spacing = egui::vec2(8.0, 8.0);
        s.spacing.button_padding = egui::vec2(12.0, 6.0);
        s.spacing.menu_margin = egui::Margin::same(1);
        s.spacing.scroll = egui::style::ScrollStyle::floating();
        s.interaction.selectable_labels = false;
        let v = &mut s.visuals;
        v.panel_fill = BG;
        v.window_fill = CARD;
        v.window_stroke = Stroke::new(1.0, BORDER);
        v.window_corner_radius = CornerRadius::same(CORNER);
        v.menu_corner_radius = CornerRadius::same(CORNER);
        v.window_shadow = Shadow::NONE;
        v.popup_shadow = Shadow::NONE;
        v.extreme_bg_color = BG;
        v.override_text_color = Some(TEXT);
        v.selection.bg_fill = ACCENT.gamma_multiply(0.4);
        v.selection.stroke = Stroke::new(1.0, ACCENT);
        for w in [
            &mut v.widgets.noninteractive,
            &mut v.widgets.inactive,
            &mut v.widgets.hovered,
            &mut v.widgets.active,
            &mut v.widgets.open,
        ] {
            w.corner_radius = CornerRadius::same(CORNER);
            w.bg_stroke = Stroke::new(1.0, TRACK);
            w.expansion = 0.0;
        }
        v.widgets.inactive.weak_bg_fill = BG;
        v.widgets.hovered.weak_bg_fill = HOVER;
    });
}
