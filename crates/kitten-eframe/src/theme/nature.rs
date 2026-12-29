use super::Palette;
use eframe::egui::{self, Color32, CornerRadius, Frame, Stroke, Ui};

pub(super) const PALETTE: Palette = Palette {
    background: Color32::from_rgb(20, 18, 14),
    panel: Color32::from_rgb(27, 24, 19),
    surface: Color32::from_rgb(35, 30, 24),
    border: Color32::from_rgb(104, 91, 68),
    text: Color32::from_rgb(232, 220, 197),
    muted: Color32::from_rgb(182, 165, 139),
    accent: Color32::from_rgb(166, 190, 123),
    secondary: Color32::from_rgb(224, 158, 117),
    heading: Color32::from_rgb(218, 194, 148),
    primary: Color32::from_rgb(166, 190, 123),
    on_primary: Color32::from_rgb(30, 35, 23),
    positive: Color32::from_rgb(166, 190, 123),
    warning: Color32::from_rgb(232, 189, 109),
    negative: Color32::from_rgb(244, 142, 119),
};

pub(super) fn configure(style: &mut egui::Style) {
    let visuals = &mut style.visuals;
    let radius = CornerRadius::same(4);
    visuals.window_corner_radius = radius;
    visuals.menu_corner_radius = radius;
    visuals.window_stroke = Stroke::new(1.0_f32, PALETTE.border);
    visuals.selection.bg_fill = Color32::from_rgb(45, 48, 31);
    visuals.selection.stroke = Stroke::new(1.0_f32, PALETTE.accent);
    visuals.window_shadow = egui::epaint::Shadow {
        offset: [0, 3],
        blur: 8,
        spread: 0,
        color: Color32::from_black_alpha(140),
    };
    visuals.popup_shadow = visuals.window_shadow;
    for widget in [
        &mut visuals.widgets.noninteractive,
        &mut visuals.widgets.inactive,
        &mut visuals.widgets.hovered,
        &mut visuals.widgets.active,
        &mut visuals.widgets.open,
    ] {
        widget.corner_radius = radius;
    }
    visuals.widgets.inactive.bg_stroke.color = PALETTE.border;
    visuals.widgets.hovered.bg_fill = Color32::from_rgb(46, 43, 32);
    visuals.widgets.hovered.weak_bg_fill = visuals.widgets.hovered.bg_fill;
    visuals.widgets.hovered.fg_stroke.color = PALETTE.text;
    visuals.widgets.active.bg_fill = Color32::from_rgb(45, 42, 29);
    visuals.widgets.active.weak_bg_fill = visuals.widgets.active.bg_fill;
    visuals.widgets.active.fg_stroke.color = PALETTE.text;
    visuals.widgets.open = visuals.widgets.hovered;
}

pub(super) fn card(style: &egui::Style, _accent: Color32) -> Frame {
    Frame::group(style)
        .fill(PALETTE.surface)
        .corner_radius(4)
        .stroke(Stroke::new(1.0_f32, super::card_border(&PALETTE)))
        .shadow(egui::epaint::Shadow {
            offset: [0, 2],
            blur: 4,
            spread: 0,
            color: Color32::from_black_alpha(60),
        })
}

pub(super) fn card_edges(ui: &Ui, response: &egui::Response, _accent: Color32) {
    let rect = response.rect.shrink(1.5);
    ui.painter().line_segment(
        [
            rect.left_top() + egui::vec2(5.0, 0.0),
            rect.right_top() - egui::vec2(5.0, 0.0),
        ],
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(232, 220, 197, 20)),
    );
}

pub(super) fn heading(ui: &mut Ui, text: &str, size: f32, color: Color32) {
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), egui::FontId::monospace(size), color);
    let (rect, response) = ui.allocate_exact_size(galley.size(), egui::Sense::hover());
    response
        .widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, ui.is_enabled(), text));
    ui.painter().galley(rect.min, galley, color);
}

pub(super) fn backdrop(ui: &Ui) {
    let rect = ui.max_rect().intersect(ui.clip_rect());
    let painter = ui.painter().with_clip_rect(rect);
    painter.rect_filled(rect, 0, PALETTE.background);
    for index in 0..96 {
        let x = ((index * 37) % 97) as f32 / 97.0;
        let y = ((index * 53) % 101) as f32 / 101.0;
        let point = rect.min + egui::vec2(rect.width() * x, rect.height() * y);
        painter.line_segment(
            [point, point + egui::vec2(3.0, 0.0)],
            Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(232, 220, 197, 10)),
        );
    }
}

pub(super) fn button_edges(ui: &Ui, response: &egui::Response, primary: bool) {
    let rect = response.rect.shrink(1.5);
    let pressed = response.is_pointer_button_down_on();
    let ink = if pressed {
        Color32::from_black_alpha(90)
    } else {
        Color32::from_white_alpha(if primary { 35 } else { 24 })
    };
    ui.painter().line_segment(
        [
            rect.left_top() + egui::vec2(3.0, 0.0),
            rect.right_top() - egui::vec2(3.0, 0.0),
        ],
        Stroke::new(1.0_f32, ink),
    );
}
