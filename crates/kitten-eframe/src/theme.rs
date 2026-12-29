use eframe::egui::{self, Color32, CornerRadius, Frame, Margin, RichText, Stroke, Ui};

mod dashboard;
mod hud;
mod nature;
mod neubrutalism;
mod pixel;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    #[default]
    RetroFuturism,
    PixelArt,
    HudSciFi,
    Neubrutalism,
    DataDenseDashboard,
    NatureDistilled,
}

impl Theme {
    pub const ALL: [Self; 6] = [
        Self::RetroFuturism,
        Self::PixelArt,
        Self::HudSciFi,
        Self::Neubrutalism,
        Self::DataDenseDashboard,
        Self::NatureDistilled,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::RetroFuturism => "Retro Futurism",
            Self::PixelArt => "Pixel Art",
            Self::HudSciFi => "HUD / Sci-Fi FUI",
            Self::Neubrutalism => "Neubrutalism",
            Self::DataDenseDashboard => "Data-Dense Dashboard",
            Self::NatureDistilled => "Nature Distilled",
        }
    }

    pub fn palette(self) -> &'static Palette {
        match self {
            Self::RetroFuturism => &RETRO,
            Self::PixelArt => &pixel::PALETTE,
            Self::HudSciFi => &hud::PALETTE,
            Self::Neubrutalism => &neubrutalism::PALETTE,
            Self::DataDenseDashboard => &dashboard::PALETTE,
            Self::NatureDistilled => &nature::PALETTE,
        }
    }
}

pub struct Palette {
    pub background: Color32,
    pub panel: Color32,
    pub surface: Color32,
    pub border: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub accent: Color32,
    pub secondary: Color32,
    pub heading: Color32,
    pub primary: Color32,
    pub on_primary: Color32,
    pub positive: Color32,
    pub warning: Color32,
    pub negative: Color32,
}

const RETRO: Palette = Palette {
    background: Color32::from_rgb(26, 26, 46),
    panel: Color32::from_rgb(20, 18, 37),
    surface: Color32::from_rgb(31, 27, 52),
    border: Color32::from_rgb(58, 57, 89),
    text: Color32::from_rgb(192, 192, 192),
    muted: Color32::from_rgb(157, 151, 181),
    accent: Color32::from_rgb(0, 255, 255),
    secondary: Color32::from_rgb(255, 16, 240),
    heading: Color32::from_rgb(255, 16, 240),
    primary: Color32::from_rgb(255, 0, 110),
    on_primary: Color32::BLACK,
    positive: Color32::from_rgb(135, 245, 176),
    warning: Color32::from_rgb(255, 215, 0),
    negative: Color32::from_rgb(255, 61, 139),
};

pub fn current(ctx: &egui::Context) -> Theme {
    ctx.data(|data| data.get_temp(egui::Id::new("kitten-theme")))
        .unwrap_or_default()
}

pub fn palette(ui: &Ui) -> &'static Palette {
    current(ui.ctx()).palette()
}

pub fn text_input(text: &mut String) -> egui::TextEdit<'_> {
    egui::TextEdit::singleline(text).vertical_align(egui::Align::Center)
}

pub fn configure(ctx: &egui::Context, theme: Theme) {
    ctx.set_theme(egui::Theme::Dark);
    ctx.data_mut(|data| data.insert_temp(egui::Id::new("kitten-theme"), theme));
    let p = theme.palette();
    ctx.all_styles_mut(|style| {
        let text_styles = style.text_styles.clone();
        *style = egui::Style {
            text_styles,
            ..Default::default()
        };
        let visuals = &mut style.visuals;
        *visuals = egui::Visuals::dark();
        visuals.panel_fill = p.panel;
        visuals.window_fill = p.surface.blend(Color32::from_white_alpha(5));
        visuals.extreme_bg_color = p.background;
        visuals.faint_bg_color = p.surface;
        visuals.code_bg_color = p.background;
        visuals.weak_text_color = Some(p.muted);
        visuals.hyperlink_color = p.accent;
        visuals.warn_fg_color = p.warning;
        visuals.error_fg_color = p.negative;
        visuals.selection.bg_fill = p.surface;
        visuals.selection.stroke = Stroke::new(1.0_f32, p.accent);
        visuals.window_corner_radius = CornerRadius::ZERO;
        visuals.menu_corner_radius = CornerRadius::ZERO;
        visuals.window_stroke = Stroke::new(1.0_f32, p.border);
        visuals.text_cursor.stroke = Stroke::new(1.5_f32, p.accent);
        visuals.window_shadow = egui::epaint::Shadow {
            offset: [0, 3],
            blur: 12,
            spread: 0,
            color: Color32::from_black_alpha(125),
        };
        visuals.popup_shadow = visuals.window_shadow;
        for widget in [
            &mut visuals.widgets.noninteractive,
            &mut visuals.widgets.inactive,
            &mut visuals.widgets.hovered,
            &mut visuals.widgets.active,
            &mut visuals.widgets.open,
        ] {
            widget.corner_radius = CornerRadius::ZERO;
            widget.expansion = 0.0;
            widget.bg_fill = p.surface;
            widget.weak_bg_fill = p.surface;
            widget.bg_stroke = Stroke::new(1.0_f32, p.border);
            widget.fg_stroke = Stroke::new(1.0_f32, p.text);
        }
        visuals.widgets.inactive.bg_stroke.color = p.border;
        visuals.widgets.hovered.bg_fill = p.panel;
        visuals.widgets.hovered.weak_bg_fill = p.panel;
        visuals.widgets.hovered.bg_stroke.color = p.accent;
        visuals.widgets.hovered.fg_stroke.color = p.accent;
        visuals.widgets.active.bg_fill = p.surface;
        visuals.widgets.active.weak_bg_fill = p.surface;
        visuals.widgets.active.bg_stroke.color = p.warning;
        // egui also uses the active foreground for strong labels.
        visuals.widgets.active.fg_stroke.color = p.text;
        visuals.widgets.open = visuals.widgets.hovered;
        style.spacing.item_spacing = egui::vec2(6.0, 6.0);
        style.spacing.button_padding = egui::vec2(6.0, 3.0);
        match theme {
            Theme::RetroFuturism => {}
            Theme::PixelArt => pixel::configure(style),
            Theme::HudSciFi => hud::configure(style),
            Theme::Neubrutalism => neubrutalism::configure(style),
            Theme::DataDenseDashboard => dashboard::configure(style),
            Theme::NatureDistilled => nature::configure(style),
        }
        style.visuals.selection.stroke.width = 1.5;
        style.visuals.widgets.active.bg_stroke = Stroke::new(1.5_f32, p.accent);
    });
    ctx.request_repaint();
}

fn card_border(p: &Palette) -> Color32 {
    p.surface.blend(Color32::from_rgba_unmultiplied(
        p.border.r(),
        p.border.g(),
        p.border.b(),
        96,
    ))
}

pub fn panel(ctx: &egui::Context) -> Frame {
    let p = current(ctx).palette();
    Frame::new()
        .fill(p.panel)
        .inner_margin(Margin::symmetric(8, 6))
        .stroke(Stroke::new(1.0_f32, p.border))
}

pub fn card(ui: &Ui, accent: Color32) -> Frame {
    match current(ui.ctx()) {
        Theme::PixelArt => return pixel::card(ui.style(), accent),
        Theme::HudSciFi => return hud::card(ui.style(), accent),
        Theme::Neubrutalism => return neubrutalism::card(ui.style(), accent),
        Theme::DataDenseDashboard => return dashboard::card(ui.style()),
        Theme::NatureDistilled => return nature::card(ui.style(), accent),
        Theme::RetroFuturism => {}
    }
    let p = palette(ui);
    let style = ui.style();
    Frame::group(style)
        .fill(p.surface)
        .corner_radius(0)
        .stroke(Stroke::new(1.0_f32, card_border(p)))
        .shadow(egui::epaint::Shadow {
            offset: [0, 0],
            blur: 6,
            spread: 0,
            color: Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 8),
        })
}

pub fn card_edges(ui: &Ui, response: &egui::Response, accent: Color32) {
    let theme = current(ui.ctx());
    if response.contains_pointer() {
        let radius = match theme {
            Theme::NatureDistilled => 4,
            Theme::DataDenseDashboard => 2,
            _ => 0,
        };
        let width = match theme {
            Theme::PixelArt | Theme::Neubrutalism => 2.0,
            _ => 1.0,
        };
        let rect = response.rect.shrink(width / 2.0);
        let ink = Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 120);
        ui.painter().rect_stroke(
            rect,
            radius,
            Stroke::new(width, ink),
            egui::StrokeKind::Inside,
        );
        ui.painter().line_segment(
            [
                rect.left_top() + egui::vec2(5.0, width),
                rect.right_top() + egui::vec2(-5.0, width),
            ],
            Stroke::new(1.0_f32, Color32::from_white_alpha(18)),
        );
    }
    match theme {
        Theme::PixelArt => return pixel::card_edges(ui, response, accent),
        Theme::HudSciFi => return hud::card_edges(ui, response, accent),
        Theme::Neubrutalism => return,
        Theme::DataDenseDashboard => return,
        Theme::NatureDistilled => return nature::card_edges(ui, response, accent),
        Theme::RetroFuturism => {}
    }
    let rect = response.rect.shrink(0.5);
    let painter = ui.painter();
    let accent = Color32::from_rgba_unmultiplied(
        accent.r(),
        accent.g(),
        accent.b(),
        if response.contains_pointer() { 165 } else { 75 },
    );
    let length = 12.0;
    painter.line_segment(
        [rect.left_top(), rect.left_top() + egui::vec2(length, 0.0)],
        Stroke::new(1.5_f32, accent),
    );
    painter.line_segment(
        [rect.left_top(), rect.left_top() + egui::vec2(0.0, length)],
        Stroke::new(1.5_f32, accent),
    );
    painter.line_segment(
        [
            rect.right_bottom() - egui::vec2(length, 0.0),
            rect.right_bottom(),
        ],
        Stroke::new(1.5_f32, accent.gamma_multiply(0.5)),
    );
    let mut y = rect.top();
    while y < rect.bottom() {
        painter.hline(
            rect.x_range(),
            y,
            Stroke::new(1.0_f32, Color32::from_black_alpha(6)),
        );
        y += 4.0;
    }
}

pub fn heading(ui: &mut Ui, text: &str, size: f32, color: Color32) {
    match current(ui.ctx()) {
        Theme::PixelArt => return pixel::heading(ui, text, size, color),
        Theme::HudSciFi => return hud::heading(ui, text, size, color),
        Theme::Neubrutalism => return neubrutalism::heading(ui, text, size, color),
        Theme::DataDenseDashboard => return dashboard::heading(ui, text, size, color),
        Theme::NatureDistilled => return nature::heading(ui, text, size, color),
        Theme::RetroFuturism => {}
    }
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), egui::FontId::monospace(size), color);
    let (rect, response) = ui.allocate_exact_size(galley.size(), egui::Sense::hover());
    response
        .widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, ui.is_enabled(), text));
    for (radius, alpha) in [(3.0, 12), (1.0, 28)] {
        let glow = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha);
        for offset in [
            egui::vec2(-radius, 0.0),
            egui::vec2(radius, 0.0),
            egui::vec2(0.0, -radius),
            egui::vec2(0.0, radius),
        ] {
            ui.painter()
                .galley_with_override_text_color(rect.min + offset, galley.clone(), glow);
        }
    }
    ui.painter().galley(rect.min, galley, color);
}

pub fn section(ui: &mut Ui, index: usize, title: &str, accent: Color32) {
    let p = palette(ui);
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(format!("{index:02} //"))
                .small()
                .color(accent),
        );
        heading(ui, &title.to_uppercase(), 18.0, p.heading);
    });
    let (rect, _) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 3.0), egui::Sense::hover());
    ui.painter().line_segment(
        [rect.left_center(), rect.right_center()],
        Stroke::new(1.0_f32, p.border),
    );
    ui.painter().line_segment(
        [
            rect.left_center(),
            rect.left_center() + egui::vec2(36.0, 0.0),
        ],
        Stroke::new(2.0_f32, accent),
    );
}

pub fn backdrop(ui: &Ui) {
    match current(ui.ctx()) {
        Theme::PixelArt => return pixel::backdrop(ui),
        Theme::HudSciFi => return hud::backdrop(ui),
        Theme::Neubrutalism => return neubrutalism::backdrop(ui),
        Theme::DataDenseDashboard => {
            ui.painter()
                .rect_filled(ui.max_rect(), 0, palette(ui).background);
            return;
        }
        Theme::NatureDistilled => return nature::backdrop(ui),
        Theme::RetroFuturism => {}
    }
    let p = palette(ui);
    let rect = ui.max_rect().intersect(ui.clip_rect());
    let painter = ui.painter();
    painter.rect_filled(rect, 0, p.background);
    let horizon = rect.top() + rect.height() * 0.65;
    let center = rect.center().x;
    for index in 0..=16 {
        let t = index as f32 / 16.0;
        let y = horizon + (rect.bottom() - horizon) * t * t;
        let line = Color32::from_rgba_unmultiplied(255, 16, 240, (12.0 + t * 56.0) as u8);
        painter.hline(rect.x_range(), y, Stroke::new(1.0_f32, line));
        let x = rect.left() + rect.width() * t;
        painter.line_segment(
            [
                egui::pos2(center + (x - center) * 0.12, horizon),
                egui::pos2(x, rect.bottom()),
            ],
            Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(0, 255, 255, 34)),
        );
    }
}

pub fn capacity_meter(ui: &mut Ui, amount: f64, capacity: f64, color: Color32) {
    let p = palette(ui);
    let (rect, _) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 2.0), egui::Sense::hover());
    ui.painter().rect_filled(rect, 0, p.border);
    let width = rect.width() * (amount / capacity).clamp(0.0, 1.0) as f32;
    ui.painter().rect_filled(
        egui::Rect::from_min_size(rect.min, egui::vec2(width, rect.height())),
        0,
        color,
    );
}

pub fn button_edges(ui: &Ui, response: &egui::Response, primary: bool) {
    match current(ui.ctx()) {
        Theme::RetroFuturism => {}
        Theme::PixelArt => pixel::button_edges(ui, response, primary),
        Theme::HudSciFi => hud::button_edges(ui, response, primary),
        Theme::Neubrutalism => neubrutalism::button_edges(ui, response, primary),
        Theme::DataDenseDashboard => {}
        Theme::NatureDistilled => nature::button_edges(ui, response, primary),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn singleline_text_hints_and_carets_are_centered_and_multiline_stays_top_aligned() {
        for theme in Theme::ALL {
            for pixels_per_point in [1.0, 2.0] {
                let ctx = egui::Context::default();
                crate::icons::configure_fonts(&ctx);
                configure(&ctx, theme);
                ctx.set_pixels_per_point(pixels_per_point);
                for height in [24.0, 40.0] {
                    for initial in ["", "Catnip 123"] {
                        for focused in [false, true] {
                            let mut text = initial.to_owned();
                            let mut geometry = None;
                            let frame = ctx.run(Default::default(), |ctx| {
                                egui::CentralPanel::default().show(ctx, |ui| {
                                    let id = ui.make_persistent_id("input-geometry");
                                    ui.memory_mut(|memory| {
                                        if focused {
                                            memory.request_focus(id);
                                        } else {
                                            memory.surrender_focus(id);
                                        }
                                    });
                                    let layout = egui::Layout::centered_and_justified(
                                        ui.layout().main_dir(),
                                    );
                                    let output = ui
                                        .allocate_ui_with_layout(
                                            egui::vec2(240.0, height),
                                            layout,
                                            |ui| {
                                                text_input(&mut text)
                                                    .id(id)
                                                    .hint_text("Find resource")
                                                    .desired_width(f32::INFINITY)
                                                    .show(ui)
                                            },
                                        )
                                        .inner;
                                    assert_eq!(output.response.has_focus(), focused);
                                    geometry = Some((
                                        output.response.rect,
                                        output.text_clip_rect,
                                        output.galley_pos,
                                        output.galley.size(),
                                    ));
                                });
                            });
                            let (rect, clip, position, text_size) = geometry.unwrap();
                            let tolerance = 0.5 / pixels_per_point;
                            let centered = |y: f32| {
                                assert!(
                                    (y - rect.center().y).abs() <= tolerance,
                                    "{theme:?}, {pixels_per_point}x, {height}px, {initial:?}, focused={focused}: {y} vs {}",
                                    rect.center().y,
                                );
                            };
                            assert!((rect.height() - height).abs() <= tolerance);
                            centered(position.y + text_size.y / 2.0);
                            assert!((position.x - clip.left()).abs() <= tolerance);
                            if initial.is_empty() {
                                let hint = frame
                                    .shapes
                                    .iter()
                                    .find_map(|shape| match &shape.shape {
                                        egui::Shape::Text(text)
                                            if text.galley.text() == "Find resource" =>
                                        {
                                            Some(text)
                                        }
                                        _ => None,
                                    })
                                    .expect("painted input hint");
                                centered(hint.pos.y + hint.galley.size().y / 2.0);
                                assert!((hint.pos.x - clip.left()).abs() <= tolerance);
                            }
                            if focused {
                                centered(
                                    frame
                                        .platform_output
                                        .ime
                                        .expect("focused input caret")
                                        .cursor_rect
                                        .center()
                                        .y,
                                );
                            }
                        }
                    }
                }
                let mut text = "First line\nSecond line".to_owned();
                let _ = ctx.run(Default::default(), |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        let output = egui::TextEdit::multiline(&mut text)
                            .desired_rows(6)
                            .show(ui);
                        assert_eq!(output.galley_pos.y, output.text_clip_rect.top());
                        assert!(
                            output.galley_pos.y + output.galley.size().y / 2.0
                                < output.response.rect.center().y
                        );
                    });
                });
            }
        }
    }

    fn contrast(a: Color32, b: Color32) -> f64 {
        let luminance = |color: Color32| {
            [color.r(), color.g(), color.b()]
                .into_iter()
                .zip([0.2126, 0.7152, 0.0722])
                .map(|(channel, weight)| {
                    let channel = f64::from(channel) / 255.0;
                    weight
                        * if channel <= 0.04045 {
                            channel / 12.92
                        } else {
                            ((channel + 0.055) / 1.055).powf(2.4)
                        }
                })
                .sum::<f64>()
        };
        let (a, b) = (luminance(a), luminance(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    #[test]
    fn card_borders_are_quiet_and_focus_and_popups_have_visible_layers() {
        let ctx = egui::Context::default();
        for theme in Theme::ALL {
            configure(&ctx, theme);
            let p = theme.palette();
            let visuals = ctx.style().visuals.clone();
            assert_ne!(visuals.window_fill, p.surface, "{theme:?}: popup layer");
            assert!(
                contrast(card_border(p), p.surface) < 3.0,
                "{theme:?}: card border"
            );
            assert!(visuals.widgets.active.bg_stroke.width >= 1.5);
            assert!(contrast(visuals.widgets.active.bg_stroke.color, p.surface) >= 4.5);
            for text in [p.text, p.muted] {
                assert!(
                    contrast(text, visuals.window_fill) >= 4.5,
                    "{theme:?}: popup text"
                );
            }
            if matches!(theme, Theme::PixelArt | Theme::Neubrutalism) {
                assert_eq!(visuals.popup_shadow.blur, 0);
                assert_eq!(visuals.popup_shadow.offset, [4, 4]);
            }
        }
    }

    #[test]
    fn theme_text_and_new_theme_progress_keep_readable_contrast() {
        let ctx = egui::Context::default();
        for theme in Theme::ALL {
            configure(&ctx, theme);
            let p = theme.palette();
            let selection = ctx.style().visuals.selection;
            for background in [p.panel, selection.bg_fill] {
                assert!(
                    contrast(selection.stroke.color, background) >= 4.5,
                    "{theme:?}: selected tab"
                );
            }
            for background in [p.background, p.panel, p.surface] {
                for text in [
                    p.text,
                    p.muted,
                    p.heading,
                    p.accent,
                    p.secondary,
                    p.positive,
                    p.warning,
                    p.negative,
                ] {
                    assert!(
                        contrast(text, background) >= 4.5,
                        "{theme:?}: {text:?} on {background:?}"
                    );
                }
                for resource in kitten_core::Resource::ALL {
                    let text = crate::icons::resource(resource).color;
                    assert!(
                        contrast(text, background) >= 4.5,
                        "{theme:?}: {resource:?} on {background:?}"
                    );
                }
            }
            if matches!(
                theme,
                Theme::Neubrutalism | Theme::DataDenseDashboard | Theme::NatureDistilled
            ) {
                for resource in kitten_core::Resource::ALL {
                    let text = crate::icons::resource(resource).color;
                    let filled = p.background.blend(Color32::from_rgba_unmultiplied(
                        text.r(),
                        text.g(),
                        text.b(),
                        48,
                    ));
                    assert!(
                        contrast(text, filled) >= 4.5,
                        "{theme:?}: {resource:?} cost progress"
                    );
                }
            }
            assert!(
                contrast(p.on_primary, p.primary) >= 4.5,
                "{theme:?}: primary button"
            );
        }
    }
}
