use super::Palette;
use eframe::egui::{self, Color32, CornerRadius, Frame, Stroke, Ui};

pub(super) const PALETTE: Palette = Palette {
    background: Color32::from_rgb(15, 15, 35),
    panel: Color32::from_rgb(18, 21, 49),
    surface: Color32::from_rgb(22, 34, 83),
    border: Color32::from_rgb(207, 220, 255),
    text: Color32::WHITE,
    muted: Color32::from_rgb(185, 193, 225),
    accent: Color32::YELLOW,
    secondary: Color32::from_rgb(112, 255, 112),
    heading: Color32::YELLOW,
    primary: Color32::YELLOW,
    on_primary: Color32::BLACK,
    positive: Color32::from_rgb(112, 255, 112),
    warning: Color32::YELLOW,
    negative: Color32::from_rgb(255, 133, 133),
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
    visuals.selection.bg_fill = Color32::from_rgb(43, 65, 122);
    visuals.selection.stroke = Stroke::new(1.0_f32, Color32::YELLOW);
    for widget in [
        &mut visuals.widgets.noninteractive,
        &mut visuals.widgets.inactive,
        &mut visuals.widgets.hovered,
        &mut visuals.widgets.active,
        &mut visuals.widgets.open,
    ] {
        widget.corner_radius = CornerRadius::ZERO;
        widget.expansion = 0.0;
        widget.bg_stroke = Stroke::new(1.0_f32, PALETTE.border);
    }
    visuals.widgets.hovered.bg_fill = PALETTE.positive;
    visuals.widgets.hovered.weak_bg_fill = PALETTE.positive;
    visuals.widgets.hovered.fg_stroke.color = Color32::BLACK;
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

pub(super) fn card_edges(ui: &Ui, response: &egui::Response, accent: Color32) {
    let rect = response.rect.shrink(3.0);
    ui.painter().line_segment(
        [rect.left_bottom(), rect.right_bottom()],
        Stroke::new(2.0_f32, Color32::from_black_alpha(130)),
    );
    ui.painter().line_segment(
        [rect.right_top(), rect.right_bottom()],
        Stroke::new(2.0_f32, Color32::from_black_alpha(130)),
    );
    ui.painter().rect_filled(
        egui::Rect::from_min_size(response.rect.left_top(), egui::vec2(4.0, 4.0)),
        0,
        Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 145),
    );
}

pub(super) fn heading(ui: &mut Ui, text: &str, size: f32, color: Color32) {
    let font = egui::FontId::new(
        (size * 2.0 / 3.0).round(),
        egui::FontFamily::Name("Pixel".into()),
    );
    let galley = ui.painter().layout_no_wrap(text.to_owned(), font, color);
    let (rect, response) = ui.allocate_exact_size(galley.size(), egui::Sense::hover());
    response
        .widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, ui.is_enabled(), text));
    ui.painter().galley_with_override_text_color(
        rect.min + egui::vec2(2.0, 2.0),
        galley.clone(),
        Color32::from_rgb(192, 35, 56),
    );
    ui.painter().galley(rect.min, galley, color);
}

pub(super) fn backdrop(ui: &Ui) {
    let rect = ui.max_rect().intersect(ui.clip_rect());
    let painter = ui.painter();
    painter.rect_filled(rect, 0, PALETTE.background);
    for (x, y) in [(0.08, 0.18), (0.72, 0.12), (0.91, 0.53), (0.4, 0.78)] {
        let point = rect.min + egui::vec2(rect.width() * x, rect.height() * y);
        painter.rect_filled(
            egui::Rect::from_min_size(point, egui::vec2(3.0, 3.0)),
            0,
            Color32::from_white_alpha(35),
        );
    }
    let mut x = rect.left();
    let heights = [1.0, 2.0, 1.0, 3.0, 2.0, 1.0, 2.0, 4.0];
    let mut column = 0;
    while x < rect.right() {
        let height = 8.0 * heights[column % heights.len()];
        painter.rect_filled(
            egui::Rect::from_min_max(
                egui::pos2(x, rect.bottom() - height),
                egui::pos2((x + 16.0).min(rect.right()), rect.bottom()),
            ),
            0,
            Color32::from_rgb(28, 31, 65),
        );
        x += 16.0;
        column += 1;
    }
}

pub(super) fn button_edges(ui: &Ui, response: &egui::Response, primary: bool) {
    let rect = response.rect.shrink(1.0);
    let pressed = response.is_pointer_button_down_on();
    if !pressed {
        let outer = response.rect;
        for shadow in [
            egui::Rect::from_min_max(
                outer.right_top() + egui::vec2(0.0, 3.0),
                outer.right_bottom() + egui::vec2(3.0, 3.0),
            ),
            egui::Rect::from_min_max(
                outer.left_bottom() + egui::vec2(3.0, 0.0),
                outer.right_bottom() + egui::vec2(3.0, 3.0),
            ),
        ] {
            ui.painter().rect_filled(shadow, 0, Color32::BLACK);
        }
    }
    let (light, dark) = if pressed {
        (
            Color32::from_black_alpha(120),
            Color32::from_white_alpha(130),
        )
    } else {
        (
            Color32::from_white_alpha(130),
            Color32::from_black_alpha(120),
        )
    };
    let width: f32 = if primary { 2.0 } else { 1.0 };
    for edge in [
        [rect.left_bottom(), rect.left_top()],
        [rect.left_top(), rect.right_top()],
    ] {
        ui.painter().line_segment(edge, Stroke::new(width, light));
    }
    for edge in [
        [rect.right_top(), rect.right_bottom()],
        [rect.right_bottom(), rect.left_bottom()],
    ] {
        ui.painter().line_segment(edge, Stroke::new(width, dark));
    }
}
