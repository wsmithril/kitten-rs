use super::Palette;
use eframe::egui::{self, Color32, Frame, Stroke, Ui};

pub(super) const PALETTE: Palette = Palette {
    background: Color32::from_rgb(12, 16, 22),
    panel: Color32::from_rgb(20, 26, 34),
    surface: Color32::from_rgb(24, 32, 42),
    border: Color32::from_rgb(60, 75, 94),
    text: Color32::from_rgb(220, 229, 240),
    muted: Color32::from_rgb(164, 176, 191),
    accent: Color32::from_rgb(134, 181, 255),
    secondary: Color32::from_rgb(99, 218, 178),
    heading: Color32::from_rgb(228, 237, 247),
    primary: Color32::from_rgb(36, 83, 170),
    on_primary: Color32::WHITE,
    positive: Color32::from_rgb(109, 225, 162),
    warning: Color32::from_rgb(246, 196, 104),
    negative: Color32::from_rgb(255, 139, 139),
};

pub(super) fn configure(style: &mut egui::Style) {
    let visuals = &mut style.visuals;
    visuals.window_shadow = egui::epaint::Shadow::NONE;
    visuals.popup_shadow = egui::epaint::Shadow {
        offset: [0, 2],
        blur: 6,
        spread: 0,
        color: Color32::from_black_alpha(140),
    };
    visuals.window_stroke = Stroke::new(1.0_f32, PALETTE.border);
    visuals.selection.bg_fill = Color32::from_rgb(34, 54, 83);
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, PALETTE.border);
    visuals.widgets.hovered.bg_fill = Color32::from_rgb(31, 44, 61);
    visuals.widgets.hovered.weak_bg_fill = visuals.widgets.hovered.bg_fill;
    visuals.widgets.open = visuals.widgets.hovered;
    style.animation_time = 0.0;
}

pub(super) fn card(style: &egui::Style) -> Frame {
    Frame::group(style)
        .fill(PALETTE.surface)
        .corner_radius(2)
        .stroke(Stroke::new(1.0_f32, super::card_border(&PALETTE)))
        .shadow(egui::epaint::Shadow::NONE)
}

pub(super) fn heading(ui: &mut Ui, text: &str, size: f32, color: Color32) {
    ui.label(
        egui::RichText::new(text)
            .monospace()
            .size(size)
            .color(color),
    );
}
