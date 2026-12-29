use super::Palette;
use eframe::egui::{self, Color32, Frame, Stroke, Ui};

pub(super) const PALETTE: Palette = Palette {
    background: Color32::from_rgb(18, 19, 23),
    panel: Color32::from_rgb(24, 25, 31),
    surface: Color32::from_rgb(30, 31, 38),
    border: Color32::from_rgb(210, 211, 205),
    text: Color32::from_rgb(245, 244, 238),
    muted: Color32::from_rgb(177, 178, 174),
    accent: Color32::from_rgb(255, 235, 59),
    secondary: Color32::from_rgb(255, 155, 139),
    heading: Color32::from_rgb(255, 235, 59),
    primary: Color32::from_rgb(255, 235, 59),
    on_primary: Color32::from_rgb(24, 24, 24),
    positive: Color32::from_rgb(136, 224, 154),
    warning: Color32::from_rgb(255, 208, 102),
    negative: Color32::from_rgb(255, 137, 137),
};

pub(super) fn configure(style: &mut egui::Style) {
    let visuals = &mut style.visuals;
    visuals.window_shadow = egui::epaint::Shadow {
        offset: [4, 4],
        blur: 0,
        spread: 0,
        color: Color32::BLACK,
    };
    visuals.popup_shadow = visuals.window_shadow;
    visuals.window_stroke = Stroke::new(2.0_f32, PALETTE.border);
    visuals.selection.bg_fill = PALETTE.surface;
    visuals.selection.stroke = Stroke::new(1.0_f32, PALETTE.accent);
    for widget in [
        &mut visuals.widgets.noninteractive,
        &mut visuals.widgets.inactive,
        &mut visuals.widgets.hovered,
        &mut visuals.widgets.active,
        &mut visuals.widgets.open,
    ] {
        widget.bg_stroke = Stroke::new(1.5_f32, PALETTE.border);
    }
    visuals.widgets.hovered.bg_fill = PALETTE.primary;
    visuals.widgets.hovered.weak_bg_fill = PALETTE.primary;
    visuals.widgets.hovered.fg_stroke.color = PALETTE.on_primary;
    visuals.widgets.active.bg_fill = PALETTE.panel;
    visuals.widgets.active.weak_bg_fill = PALETTE.panel;
    visuals.widgets.active.fg_stroke.color = PALETTE.text;
    visuals.widgets.open = visuals.widgets.hovered;
    style.animation_time = 0.0;
}

pub(super) fn card(style: &egui::Style, _accent: Color32) -> Frame {
    Frame::group(style)
        .fill(PALETTE.surface)
        .corner_radius(0)
        .stroke(Stroke::new(2.0_f32, super::card_border(&PALETTE)))
        .shadow(egui::epaint::Shadow {
            offset: [3, 3],
            blur: 0,
            spread: 0,
            color: Color32::BLACK,
        })
}

pub(super) fn heading(ui: &mut Ui, text: &str, size: f32, _color: Color32) {
    let galley = ui.painter().layout_no_wrap(
        text.to_owned(),
        egui::FontId::monospace(size),
        PALETTE.on_primary,
    );
    let (rect, response) =
        ui.allocate_exact_size(galley.size() + egui::vec2(4.0, 2.0), egui::Sense::hover());
    response
        .widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, ui.is_enabled(), text));
    ui.painter().rect_filled(rect, 0, PALETTE.primary);
    ui.painter()
        .galley(rect.min + egui::vec2(2.0, 1.0), galley, PALETTE.on_primary);
}

pub(super) fn backdrop(ui: &Ui) {
    let rect = ui.max_rect().intersect(ui.clip_rect());
    let painter = ui.painter().with_clip_rect(rect);
    painter.rect_filled(rect, 0, PALETTE.background);
    for (index, color) in [
        Color32::from_rgb(255, 235, 59),
        Color32::from_rgb(255, 82, 82),
        Color32::from_rgb(33, 150, 243),
    ]
    .into_iter()
    .enumerate()
    {
        let left = rect.right() - 58.0 + index as f32 * 18.0;
        let tile = egui::Rect::from_min_size(
            egui::pos2(left, rect.bottom() - 18.0),
            egui::vec2(14.0, 14.0),
        );
        painter.rect_filled(tile, 0, color);
        painter.rect_stroke(
            tile,
            0,
            Stroke::new(1.0_f32, PALETTE.border),
            egui::StrokeKind::Inside,
        );
    }
}

pub(super) fn button_edges(ui: &Ui, response: &egui::Response, primary: bool) {
    let rect = response.rect;
    let ink = if response.enabled() {
        PALETTE.border
    } else {
        Color32::from_rgba_unmultiplied(210, 211, 205, 65)
    };
    if !response.is_pointer_button_down_on() {
        let offset = egui::vec2(2.0, 2.0);
        for edge in [
            [rect.right_top() + offset, rect.right_bottom() + offset],
            [rect.left_bottom() + offset, rect.right_bottom() + offset],
        ] {
            ui.painter()
                .line_segment(edge, Stroke::new(2.0_f32, Color32::BLACK));
        }
    }
    ui.painter().rect_stroke(
        rect,
        0,
        Stroke::new(if primary { 1.5_f32 } else { 1.0_f32 }, ink),
        egui::StrokeKind::Inside,
    );
}
