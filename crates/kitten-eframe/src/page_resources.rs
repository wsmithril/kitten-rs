use crate::{
    formatting::{self, ResourceHorizon},
    icons,
    model::Page,
    resource_panel::{ResourceHistory, compact_number, discovered},
    theme,
};
use eframe::egui::{self, Color32, FontId, RichText, Stroke, Ui};
#[cfg(test)]
use kitten_core::TICKS_PER_SECOND;
use kitten_core::{Game, Resource, ResourceRateOperation, ResourceRateStep};

fn resources(page: Page) -> &'static [Resource] {
    use Resource::*;
    match page {
        Page::Science => &[Science, Manuscript, Compedium, Blueprint],
        Page::Policies => &[Culture, Science, Manpower, Necrocorn],
        Page::Trade => &[Manpower, Gold, Relic, Blackcoin],
        Page::Religion => &[
            Faith,
            Unicorns,
            Tears,
            Alicorn,
            Necrocorn,
            Sorrow,
            Relic,
            TimeCrystal,
            Void,
        ],
        Page::Metaphysics => &[Paragon, BurnedParagon],
        Page::Space => &[Science, Starchart, Oil, Kerosene, Antimatter, Unobtainium],
        Page::Time => &[TemporalFlux, TimeCrystal, Void, Relic],
        Page::Bonfire
        | Page::Village
        | Page::Workshop
        | Page::Census
        | Page::Queue
        | Page::Stats
        | Page::Achievements
        | Page::Challenges
        | Page::Settings
        | Page::Loadouts => &[],
    }
}

pub fn show(ui: &mut Ui, game: &Game, page: Page, column: usize, history: &ResourceHistory) {
    let visible = resources(page)
        .iter()
        .copied()
        .filter(|resource| discovered(game, *resource))
        .collect::<Vec<_>>();
    if visible.is_empty() {
        return;
    }
    let palette = theme::palette(ui);
    egui::Frame::new()
        .fill(palette.background)
        .inner_margin(6)
        .stroke(Stroke::new(1.0_f32, palette.border.gamma_multiply(0.45)))
        .show(ui, |ui| {
            ui.label(RichText::new("Resources").size(11.0).color(palette.muted));
            for resource in visible {
                let id = ui.make_persistent_id((
                    "page-resource",
                    column,
                    page.name(),
                    resource as usize,
                ));
                let mut expanded = ui
                    .ctx()
                    .data(|data| data.get_temp::<bool>(id).unwrap_or(false));
                let response = row(ui, game, resource, history, expanded);
                if response.clicked() {
                    expanded = !expanded;
                    ui.ctx().data_mut(|data| data.insert_temp(id, expanded));
                }
                response.on_hover_text(if expanded {
                    "Hide resource rates"
                } else {
                    "Show production, consumption and modifiers"
                });
                if let Some(horizon) = formatting::resource_horizon(game, resource) {
                    let color = match horizon {
                        ResourceHorizon::Fill { .. } => palette.positive,
                        ResourceHorizon::Empty { .. } => palette.negative,
                        ResourceHorizon::Paused => palette.muted,
                    };
                    ui.label(RichText::new(horizon.label()).size(10.0).color(color));
                }
                if expanded {
                    details(ui, game, resource);
                }
            }
        });
}

fn row(
    ui: &mut Ui,
    game: &Game,
    resource: Resource,
    history: &ResourceHistory,
    expanded: bool,
) -> egui::Response {
    let palette = theme::palette(ui);
    let emblem = icons::resource(resource);
    let state = &game.resources[resource];
    let rate = formatting::resource_rate_per_second(game, resource);
    let mut texts = [
        format!("{} {}", emblem.glyph, resource.label()),
        format!(
            "{}/{}",
            compact_number(state.amount),
            state
                .capacity
                .map_or_else(|| "∞".to_owned(), compact_number),
        ),
        format!(
            "{}{}/s",
            if rate < 0.0 { "−" } else { "+" },
            compact_number(rate.abs()),
        ),
    ];
    let rate_color = if rate < 0.0 {
        palette.negative
    } else if rate > 0.0 {
        palette.positive
    } else {
        palette.muted
    };
    let colors = [emblem.color, palette.text, rate_color];
    let available = ui.available_width();
    let natural_width = |texts: &[String; 3]| {
        ui.fonts_mut(|fonts| {
            texts
                .iter()
                .map(|text| {
                    fonts
                        .layout_no_wrap(text.clone(), FontId::monospace(11.0), palette.text)
                        .size()
                        .x
                })
                .sum::<f32>()
        })
    };
    let mut width = natural_width(&texts);
    let dense = 11.0 * (available - 20.0) / width < 9.0;
    let padding = if dense { 2.0 } else { 3.0 };
    let gap = if dense { 3.0 } else { 7.0 };
    let content_width = available - 2.0 * (padding + gap);
    if 11.0 * content_width / width < 8.0 {
        texts[0] = resource.label().to_owned();
        width = natural_width(&texts);
    }
    let font_size = (11.0 * content_width / width).clamp(8.0, 11.0);
    let galleys = std::array::from_fn::<_, 3, _>(|index| {
        ui.painter().layout_no_wrap(
            texts[index].clone(),
            FontId::monospace(font_size),
            colors[index],
        )
    });
    let height = 24.0;
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(available, height), egui::Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::WidgetType::Button,
            ui.is_enabled(),
            format!(
                "{}: {}; capacity {}; net {rate} per second; {} rate details",
                resource.label(),
                state.amount,
                state
                    .capacity
                    .map_or_else(|| "unlimited".to_owned(), |value| value.to_string()),
                if expanded { "hide" } else { "show" },
            ),
        )
    });
    let painter = ui.painter_at(rect);
    if response.hovered() || expanded {
        painter.rect_filled(rect, 1, palette.surface);
    }
    if let Some(capacity) = state.capacity.filter(|capacity| *capacity > 0.0) {
        let ratio = (state.amount / capacity).clamp(0.0, 1.0) as f32;
        painter.rect_filled(
            egui::Rect::from_min_size(rect.min, egui::vec2(rect.width() * ratio, rect.height())),
            1,
            Color32::from_rgba_unmultiplied(
                emblem.color.r(),
                emblem.color.g(),
                emblem.color.b(),
                15,
            ),
        );
    }
    let points = history.points(resource, rect.shrink2(egui::vec2(3.0, 4.0)));
    if points.len() >= 2 {
        painter.add(egui::Shape::line(
            points,
            Stroke::new(
                1.0_f32,
                Color32::from_rgba_unmultiplied(
                    emblem.color.r(),
                    emblem.color.g(),
                    emblem.color.b(),
                    45,
                ),
            ),
        ));
    }
    let right = rect.right() - padding;
    let positions = [
        rect.left() + padding,
        right - galleys[2].size().x - gap - galleys[1].size().x,
        right - galleys[2].size().x,
    ];
    for (index, galley) in galleys.into_iter().enumerate() {
        painter.galley(
            egui::pos2(positions[index], rect.center().y - galley.size().y / 2.0),
            galley,
            colors[index],
        );
    }
    if response.has_focus() {
        painter.rect_stroke(
            rect,
            1,
            ui.visuals().selection.stroke,
            egui::StrokeKind::Inside,
        );
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn precise(value: f64) -> String {
    if value == 0.0 {
        return "0".to_owned();
    }
    if !value.is_finite() {
        return value.to_string();
    }
    if value.abs() >= 1.0e9 || value.abs() < 1.0e-6 {
        let scientific = format!("{value:.6e}");
        let (mantissa, exponent) = scientific.split_once('e').unwrap();
        format!(
            "{}e{exponent}",
            mantissa.trim_end_matches('0').trim_end_matches('.')
        )
    } else {
        format!("{value:.6}")
            .trim_end_matches('0')
            .trim_end_matches('.')
            .to_owned()
    }
}

fn signed(value: f64) -> String {
    format!(
        "{}{}",
        if value < 0.0 { "−" } else { "+" },
        precise(value.abs())
    )
}

fn signed_number(value: f64) -> String {
    format!(
        "{}{}",
        if value < 0.0 { "−" } else { "+" },
        formatting::number(value.abs())
    )
}

fn rates_differ(a: f64, b: f64) -> bool {
    (a - b).abs() > 1.0e-15_f64.max(a.abs().max(b.abs()) * 1.0e-12)
}

fn step_text(step: &ResourceRateStep, updates_per_second: f64) -> String {
    let multiplier = step.lane.is_multiplier();
    let scale = if multiplier { 1.0 } else { updates_per_second };
    let unit = if multiplier { "" } else { "/s" };
    let quantity = |value| {
        if multiplier {
            precise(value)
        } else {
            formatting::number(value)
        }
    };
    let signed_quantity = |value| {
        if multiplier {
            signed(value)
        } else {
            signed_number(value)
        }
    };
    let value = match step.operation {
        ResourceRateOperation::Set => format!("{}{}", quantity(step.after * scale), unit),
        ResourceRateOperation::Add => format!("{}{}", signed_quantity(step.input * scale), unit),
        ResourceRateOperation::Multiply => format!(
            "×{} ({}%); {}{}",
            precise(step.input),
            signed((step.input - 1.0) * 100.0),
            signed_quantity((step.after - step.before) * scale),
            unit,
        ),
        ResourceRateOperation::Transform => format!(
            "{}{} → {}{}",
            quantity(step.before * scale),
            unit,
            quantity(step.after * scale),
            unit,
        ),
    };
    format!("{}: {value}", step.source.label())
}

fn details(ui: &mut Ui, game: &Game, resource: Resource) {
    let palette = theme::palette(ui);
    let state = &game.resources[resource];
    let breakdown = game.resource_rate_breakdown(resource);
    let scale = formatting::production_updates_per_second(game);
    let time_flow = formatting::temporal_flux_flow_per_second(game, resource);
    let label = |ui: &mut Ui, text: String, color: Color32| {
        ui.add(egui::Label::new(RichText::new(text).size(11.0).color(color)).wrap());
    };
    egui::Frame::new()
        .inner_margin(egui::Margin::symmetric(4, 3))
        .show(ui, |ui| {
            label(
                ui,
                format!(
                    "Stock: {} / {}",
                    formatting::number(state.amount),
                    state
                        .capacity
                        .map_or_else(|| "unlimited".to_owned(), formatting::number)
                ),
                palette.text,
            );
            label(
                ui,
                format!(
                    "Production: {}/s",
                    signed_number(breakdown.production_per_tick * scale)
                ),
                palette.positive,
            );
            label(
                ui,
                format!(
                    "Consumption: {}/s",
                    signed_number(breakdown.consumption_per_tick * scale)
                ),
                palette.negative,
            );
            if !breakdown.rate_enabled {
                label(
                    ui,
                    "Continuous production: inactive".to_owned(),
                    palette.muted,
                );
            }
            if breakdown.cached_conversion_per_tick != 0.0 {
                label(
                    ui,
                    format!(
                        "Conversions (last update): {}/s",
                        signed_number(breakdown.cached_conversion_per_tick * scale)
                    ),
                    palette.muted,
                );
            }
            if time_flow != 0.0 {
                label(
                    ui,
                    format!("Time acceleration: {}/s", signed_number(time_flow)),
                    palette.negative,
                );
            }
            label(
                ui,
                format!(
                    "Net (last update): {}/s",
                    signed_number(breakdown.cached_total_per_tick * scale + time_flow)
                ),
                palette.text,
            );
            if rates_differ(
                breakdown.cached_rate_per_tick,
                breakdown.projected_rate_per_tick,
            ) {
                label(
                    ui,
                    format!(
                        "Rate cache difference: {}/s",
                        signed_number(
                            (breakdown.cached_rate_per_tick - breakdown.projected_rate_per_tick)
                                * scale
                        )
                    ),
                    palette.muted,
                );
                label(
                    ui,
                    format!(
                        "Current formula total: {}/s",
                        signed_number(breakdown.projected_total_per_tick * scale + time_flow)
                    ),
                    palette.muted,
                );
            }
            let mut lane = None;
            for step in &breakdown.steps {
                if step.lane.is_multiplier()
                    && step.operation == ResourceRateOperation::Set
                    && step.after == 1.0
                {
                    continue;
                }
                if step.before == step.after
                    && !(step.operation == ResourceRateOperation::Multiply && step.input != 1.0)
                {
                    continue;
                }
                if lane != Some(step.lane) {
                    lane = Some(step.lane);
                    label(ui, step.lane.label().to_owned(), palette.muted);
                }
                let color = if step.after < step.before {
                    palette.negative
                } else {
                    palette.positive
                };
                label(ui, step_text(step, scale), color);
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn draw(
        ctx: &egui::Context,
        game: &Game,
        history: &ResourceHistory,
        width: f32,
        column: usize,
        events: Vec<egui::Event>,
    ) -> egui::FullOutput {
        ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(width, 1800.0),
                )),
                events,
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    show(ui, game, Page::Science, column, history);
                });
            },
        )
    }

    fn click(position: egui::Pos2) -> Vec<egui::Event> {
        let mut events = vec![egui::Event::PointerMoved(position)];
        events.extend([true, false].map(|pressed| egui::Event::PointerButton {
            pos: position,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        }));
        events
    }

    fn has_text(output: &egui::FullOutput, prefix: &str) -> bool {
        output.shapes.iter().any(|shape| {
            matches!(&shape.shape, egui::Shape::Text(text) if text.galley.text().starts_with(prefix))
        })
    }

    #[test]
    fn overview_fits_and_toggles_scoped_rate_details_with_real_history_in_every_theme() {
        for selected in theme::Theme::ALL {
            for width in [250.0, 290.0, 420.0] {
                for pixels_per_point in [1.0, 2.0] {
                    let ctx = egui::Context::default();
                    icons::configure_fonts(&ctx);
                    theme::configure(&ctx, selected);
                    ctx.set_pixels_per_point(pixels_per_point);
                    let _ = ctx.run(Default::default(), |_| {});
                    let mut game = Game {
                        paused: false,
                        ..Default::default()
                    };
                    for resource in Resource::ALL {
                        game.resources[resource].unlocked = false;
                        game.resources[resource].amount = 0.0;
                        game.resources[resource].rate = 0.0;
                        game.resources[resource].conversion_rate = 0.0;
                    }
                    let resource = Resource::Science;
                    game.resources[resource].unlocked = true;
                    game.resources[resource].amount = 2.5e307;
                    game.resources[resource].capacity = Some(1.0e308);
                    game.resources[resource].rate = -200_000.0;
                    let mut history = ResourceHistory::default();
                    history.sample(&game);
                    game.ticks = TICKS_PER_SECOND as u64;
                    game.resources[resource].amount = 5.0e307;
                    history.sample(&game);
                    let initial = draw(&ctx, &game, &history, width, 0, Vec::new());
                    let horizon =
                        formatting::resource_horizon(&game, resource).map(|value| value.label());
                    assert!(!has_text(&initial, "Production:"));
                    for hidden in [
                        Resource::Manuscript,
                        Resource::Compedium,
                        Resource::Blueprint,
                    ] {
                        assert!(!has_text(
                            &initial,
                            &format!("{} {}", icons::resource(hidden).glyph, hidden.label())
                        ));
                    }
                    let label = format!("{} {}", icons::resource(resource).glyph, resource.label());
                    let mut text_rects = Vec::new();
                    let mut position = None;
                    for shape in &initial.shapes {
                        if let egui::Shape::Text(text) = &shape.shape {
                            let rect = egui::Rect::from_min_size(text.pos, text.galley.size());
                            assert!(
                                rect.left() >= 7.5 && rect.right() <= width - 7.5,
                                "{selected:?}, {width}px, {pixels_per_point}x: {:?} at {rect:?}",
                                text.galley.text(),
                            );
                            assert!(!text.galley.text().contains('…'));
                            if text.galley.text() == label {
                                position = Some(rect.center());
                            }
                            if text.galley.text() != "Resources"
                                && horizon.as_deref() != Some(text.galley.text())
                            {
                                text_rects.push(rect);
                            }
                        }
                    }
                    assert_eq!(text_rects.len(), 3);
                    assert!(text_rects[0].right() + 3.0 <= text_rects[1].left());
                    assert!(text_rects[1].right() + 3.0 <= text_rects[2].left());
                    assert!((text_rects[0].center().y - text_rects[2].center().y).abs() < 0.1);
                    assert!(initial.shapes.iter().any(|shape| {
                        matches!(&shape.shape, egui::Shape::Path(path)
                            if path.points.len() == 2
                            && path.points[0].x < path.points[1].x
                            && path.points[0].y > path.points[1].y)
                    }));
                    let expanded = draw(&ctx, &game, &history, width, 0, click(position.unwrap()));
                    assert!(has_text(&expanded, "Production:"));
                    assert!(has_text(&expanded, "Net (last update):"));
                    let other_column = draw(&ctx, &game, &history, width, 1, Vec::new());
                    assert!(!has_text(&other_column, "Production:"));
                    let collapsed = draw(&ctx, &game, &history, width, 0, click(position.unwrap()));
                    assert!(!has_text(&collapsed, "Production:"));
                }
            }
        }
    }

    #[test]
    fn horizons_are_visible_with_direction_colors_and_bounded_geometry() {
        for selected in theme::Theme::ALL {
            for width in [250.0, 290.0] {
                for pixels_per_point in [1.0, 2.0] {
                    let ctx = egui::Context::default();
                    icons::configure_fonts(&ctx);
                    theme::configure(&ctx, selected);
                    ctx.set_pixels_per_point(pixels_per_point);
                    let _ = ctx.run(Default::default(), |_| {});
                    for (rate, paused) in [(10.0, false), (-10.0, false), (10.0, true)] {
                        let mut game = Game {
                            paused,
                            ..Default::default()
                        };
                        game.resources[Resource::Science].amount = 50.0;
                        game.resources[Resource::Science].capacity = Some(100.0);
                        game.resources[Resource::Science].rate = rate;
                        let horizon = formatting::resource_horizon(&game, Resource::Science)
                            .expect("capped changing resource horizon");
                        let palette = selected.palette();
                        let expected_color = match horizon {
                            ResourceHorizon::Fill { .. } => {
                                assert!(rate > 0.0 && !paused);
                                palette.positive
                            }
                            ResourceHorizon::Empty { .. } => {
                                assert!(rate < 0.0 && !paused);
                                palette.negative
                            }
                            ResourceHorizon::Paused => {
                                assert!(paused);
                                palette.muted
                            }
                        };
                        let label = horizon.label();
                        let output = draw(
                            &ctx,
                            &game,
                            &ResourceHistory::default(),
                            width,
                            0,
                            Vec::new(),
                        );
                        let text = output
                            .shapes
                            .iter()
                            .find_map(|shape| {
                                if let egui::Shape::Text(text) = &shape.shape
                                    && text.galley.text() == label
                                {
                                    Some(text)
                                } else {
                                    None
                                }
                            })
                            .expect("visible resource horizon");
                        let rect = egui::Rect::from_min_size(text.pos, text.galley.size());
                        assert!(
                            rect.left() >= 7.5 && rect.right() <= width - 7.5,
                            "{selected:?}: {label} at {rect:?}"
                        );
                        assert_eq!(text.galley.job.sections[0].format.color, expected_color);
                        if !paused {
                            assert!(label.starts_with(if rate < 0.0 { "−" } else { "+" }));
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn long_names_and_extreme_numbers_fit_narrow_resource_rows() {
        for selected in theme::Theme::ALL {
            for pixels_per_point in [1.0, 2.0] {
                let ctx = egui::Context::default();
                icons::configure_fonts(&ctx);
                theme::configure(&ctx, selected);
                ctx.set_pixels_per_point(pixels_per_point);
                let _ = ctx.run(Default::default(), |_| {});
                let resource = Page::ALL
                    .into_iter()
                    .flat_map(resources)
                    .copied()
                    .max_by_key(|resource| resource.label().len())
                    .unwrap();
                let mut game = Game::default();
                game.resources[resource].amount = f64::MAX / 2.0;
                game.resources[resource].capacity = Some(f64::MAX);
                game.resources[resource].rate = -f64::MAX / 10.0;
                let output = ctx.run(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(230.0, 200.0),
                        )),
                        ..Default::default()
                    },
                    |ctx| {
                        egui::CentralPanel::default().show(ctx, |ui| {
                            row(ui, &game, resource, &ResourceHistory::default(), false);
                        });
                    },
                );
                let text_rects = output
                    .shapes
                    .iter()
                    .filter_map(|shape| {
                        if let egui::Shape::Text(text) = &shape.shape {
                            Some(egui::Rect::from_min_size(text.pos, text.galley.size()))
                        } else {
                            None
                        }
                    })
                    .collect::<Vec<_>>();
                assert_eq!(text_rects.len(), 3);
                for pair in text_rects.windows(2) {
                    assert!(
                        pair[0].right() + 3.0 <= pair[1].left(),
                        "{selected:?}: {text_rects:?}"
                    );
                }
                assert!(text_rects[0].left() >= 8.0);
                assert!(
                    text_rects[2].right() <= 222.0,
                    "{selected:?}, {pixels_per_point}x: {text_rects:?}"
                );
            }
        }
    }

    #[test]
    fn temporal_flux_details_include_outer_tick_spending_in_the_visible_net() {
        let ctx = egui::Context::default();
        icons::configure_fonts(&ctx);
        theme::configure(&ctx, theme::Theme::default());
        let mut game = Game::default();
        game.time.accelerated = true;
        game.resources[Resource::TemporalFlux].amount = 100.0;
        game.resources[Resource::TemporalFlux].capacity = Some(3000.0);
        let output = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                show(ui, &game, Page::Time, 0, &ResourceHistory::default());
                details(ui, &game, Resource::TemporalFlux);
            });
        });
        assert!(has_text(&output, "−5.00/s"));
        assert!(has_text(&output, "Time acceleration: −5.00/s"));
        assert!(has_text(&output, "Net (last update): −5.00/s"));
    }

    #[test]
    fn precise_factors_trim_roundoff_and_preserve_small_nonzero_modifiers() {
        assert_eq!(precise(0.44999999999999996), "0.45");
        assert_eq!(precise(-0.0), "0");
        assert_eq!(precise(42.0), "42");
        assert_eq!(precise(0.000001), "0.000001");
        assert_eq!(precise(1.25e-12), "1.25e-12");
        assert_eq!(precise(1.25e12), "1.25e12");
        assert!(!rates_differ(0.45, 0.44999999999999996));
        assert!(!rates_differ(1.0e6, 1.0e6 + 1.0e-8));
        assert!(rates_differ(1.0e-12, 0.0));
        assert!(rates_differ(0.45, 0.46));
    }

    #[test]
    fn multiplier_steps_keep_dimensionless_inputs_and_rate_deltas_use_seconds() {
        use kitten_core::{ResourceRateLane, ResourceRateSource};
        let step = ResourceRateStep {
            lane: ResourceRateLane::Production,
            source: ResourceRateSource::Paragon,
            operation: ResourceRateOperation::Multiply,
            input: 1.5,
            before: 2.0,
            after: 3.0,
        };
        assert_eq!(step_text(&step, 5.0), "Paragon: ×1.5 (+50%); +5.00/s");
        assert_eq!(step_text(&step, 7.5), "Paragon: ×1.5 (+50%); +7.50/s");
        assert_eq!(
            step_text(
                &ResourceRateStep {
                    lane: ResourceRateLane::SpaceMultiplier,
                    ..step
                },
                7.5
            ),
            "Paragon: ×1.5 (+50%); +1",
        );
    }
}
