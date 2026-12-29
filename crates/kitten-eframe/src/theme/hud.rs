use super::Palette;
use eframe::egui::{self, Color32, Frame, Stroke, Ui};

pub(super) const PALETTE: Palette = Palette {
    background: Color32::from_rgb(10, 15, 28),
    panel: Color32::from_rgb(10, 20, 34),
    surface: Color32::from_rgb(13, 27, 42),
    border: Color32::from_rgb(29, 76, 91),
    text: Color32::from_rgb(202, 233, 241),
    muted: Color32::from_rgb(125, 172, 190),
    accent: Color32::from_rgb(0, 255, 255),
    secondary: Color32::from_rgb(0, 128, 255),
    heading: Color32::from_rgb(0, 255, 255),
    primary: Color32::from_rgb(0, 255, 255),
    on_primary: Color32::from_rgb(10, 15, 28),
    positive: Color32::from_rgb(105, 244, 159),
    warning: Color32::from_rgb(255, 212, 117),
    negative: Color32::from_rgb(255, 109, 125),
};

pub(super) fn configure(style: &mut egui::Style) {
    let visuals = &mut style.visuals;
    visuals.widgets.inactive.bg_stroke =
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(0, 255, 255, 115));
    visuals.widgets.inactive.weak_bg_fill = Color32::from_rgb(12, 34, 47);
    let hovered = &mut visuals.widgets.hovered;
    hovered.bg_fill = PALETTE.accent;
    hovered.weak_bg_fill = PALETTE.accent;
    hovered.bg_stroke = Stroke::new(1.0_f32, PALETTE.accent);
    hovered.fg_stroke = Stroke::new(1.0_f32, PALETTE.on_primary);
    visuals.widgets.open = visuals.widgets.hovered;
    visuals.window_stroke = Stroke::new(1.0_f32, PALETTE.border);
    visuals.window_shadow = egui::epaint::Shadow {
        offset: [0, 3],
        blur: 10,
        spread: 0,
        color: Color32::from_black_alpha(140),
    };
    visuals.popup_shadow = visuals.window_shadow;
}

pub(super) fn card(style: &egui::Style, _accent: Color32) -> Frame {
    Frame::group(style)
        .fill(PALETTE.surface)
        .corner_radius(0)
        .stroke(Stroke::new(1.0_f32, super::card_border(&PALETTE)))
        .shadow(egui::epaint::Shadow::NONE)
}

pub(super) fn card_edges(ui: &Ui, response: &egui::Response, _accent: Color32) {
    let rect = response.rect.shrink(0.5);
    let painter = ui.painter();
    let ink = if response.contains_pointer() {
        Color32::from_rgba_unmultiplied(0, 255, 255, 165)
    } else {
        Color32::from_rgba_unmultiplied(0, 255, 255, 75)
    };
    let stroke = Stroke::new(1.0_f32, ink);
    let length = 10.0;
    for (corner, horizontal, vertical) in [
        (
            rect.left_top(),
            egui::vec2(length, 0.0),
            egui::vec2(0.0, length),
        ),
        (
            rect.right_bottom(),
            egui::vec2(-length, 0.0),
            egui::vec2(0.0, -length),
        ),
    ] {
        painter.line_segment([corner, corner + horizontal], stroke);
        painter.line_segment([corner, corner + vertical], stroke);
    }
}

pub(super) fn heading(ui: &mut Ui, text: &str, size: f32, color: Color32) {
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), egui::FontId::monospace(size), color);
    let (rect, response) = ui.allocate_exact_size(galley.size(), egui::Sense::hover());
    response
        .widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, ui.is_enabled(), text));
    ui.painter().galley_with_override_text_color(
        rect.min + egui::vec2(1.0, 0.0),
        galley.clone(),
        Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 25),
    );
    ui.painter().galley(rect.min, galley, color);
}

pub(super) fn backdrop(ui: &Ui) {
    let rect = ui.max_rect().intersect(ui.clip_rect());
    let painter = ui.painter().with_clip_rect(rect);
    painter.rect_filled(rect, 0, PALETTE.background);
    let grid = Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(0, 255, 255, 12));
    let mut x = rect.left();
    while x < rect.right() {
        painter.vline(x, rect.y_range(), grid);
        x += 50.0;
    }
    let mut y = rect.top();
    while y < rect.bottom() {
        painter.hline(rect.x_range(), y, grid);
        y += 50.0;
    }
    let radius = rect.width().min(rect.height()) * 0.2;
    let center = egui::pos2(rect.right() - radius * 0.65, rect.bottom() - radius * 0.65);
    let reticle = Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(0, 128, 255, 35));
    for scale in [0.5, 0.75, 1.0] {
        painter.circle_stroke(center, radius * scale, reticle);
    }
    painter.line_segment(
        [
            center - egui::vec2(radius, 0.0),
            center + egui::vec2(radius, 0.0),
        ],
        reticle,
    );
    painter.line_segment(
        [
            center - egui::vec2(0.0, radius),
            center + egui::vec2(0.0, radius),
        ],
        reticle,
    );
}

pub(super) fn button_edges(ui: &Ui, response: &egui::Response, primary: bool) {
    if response.hovered() && response.enabled() {
        ui.painter().rect_stroke(
            response.rect.expand(1.5),
            0,
            Stroke::new(
                2.0_f32,
                Color32::from_rgba_unmultiplied(0, 255, 255, if primary { 90 } else { 55 }),
            ),
            egui::StrokeKind::Outside,
        );
    }
}
