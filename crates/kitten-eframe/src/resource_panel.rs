use crate::{formatting, icons, theme};
use eframe::egui::{self, Button, RichText, ScrollArea, Ui};
use kitten_core::{Game, Resource};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::{collections::VecDeque, io};

const HISTORY_LIMIT: usize = 64;
const HISTORY_INTERVAL: u64 = kitten_core::TICKS_PER_SECOND as u64;

#[derive(Clone, Copy, Debug)]
struct InventorySample {
    tick: u64,
    amount: f64,
}

/// Recent inventory observations from the running simulation, held only in memory.
pub struct ResourceHistory {
    observed_tick: Option<u64>,
    sampled_tick: Option<u64>,
    resources: [VecDeque<InventorySample>; Resource::ALL.len()],
}

impl Default for ResourceHistory {
    fn default() -> Self {
        Self {
            observed_tick: None,
            sampled_tick: None,
            resources: std::array::from_fn(|_| VecDeque::new()),
        }
    }
}

impl ResourceHistory {
    pub fn clear(&mut self) {
        self.observed_tick = None;
        self.sampled_tick = None;
        for samples in &mut self.resources {
            samples.clear();
        }
    }

    pub fn sample(&mut self, game: &Game) {
        if self.observed_tick.is_some_and(|previous| {
            game.ticks < previous
                || game.ticks.saturating_sub(previous) > HISTORY_INTERVAL * HISTORY_LIMIT as u64
        }) {
            self.clear();
        }
        self.observed_tick = Some(game.ticks);
        if game.paused
            || self
                .sampled_tick
                .is_some_and(|previous| game.ticks.saturating_sub(previous) < HISTORY_INTERVAL)
        {
            return;
        }
        self.sampled_tick = Some(game.ticks);
        for resource in Resource::ALL {
            let samples = &mut self.resources[resource as usize];
            if samples.len() == HISTORY_LIMIT {
                samples.pop_front();
            }
            samples.push_back(InventorySample {
                tick: game.ticks,
                amount: game.resources[resource].amount,
            });
        }
    }

    pub(crate) fn points(&self, resource: Resource, rect: egui::Rect) -> Vec<egui::Pos2> {
        let samples = &self.resources[resource as usize];
        let (Some(first), Some(last)) = (samples.front(), samples.back()) else {
            return Vec::new();
        };
        if samples.len() < 2 || first.tick == last.tick {
            return Vec::new();
        }
        let minimum = samples
            .iter()
            .map(|sample| sample.amount)
            .fold(f64::INFINITY, f64::min);
        let maximum = samples
            .iter()
            .map(|sample| sample.amount)
            .fold(f64::NEG_INFINITY, f64::max);
        samples
            .iter()
            .map(|sample| {
                let x = (sample.tick - first.tick) as f32 / (last.tick - first.tick) as f32;
                let y = if minimum == maximum {
                    0.5
                } else {
                    ((sample.amount - minimum) / (maximum - minimum)) as f32
                };
                egui::pos2(
                    rect.left() + x * rect.width(),
                    rect.bottom() - y * rect.height(),
                )
            })
            .collect()
    }
}

pub(crate) fn compact_number(amount: f64) -> String {
    formatting::number(amount)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ResourceFavorites([u64; Resource::ALL.len().div_ceil(64)]);

impl ResourceFavorites {
    pub fn contains(self, resource: Resource) -> bool {
        let index = resource as usize;
        self.0[index / 64] & (1_u64 << (index % 64)) != 0
    }

    pub fn toggle(&mut self, resource: Resource) {
        let index = resource as usize;
        self.0[index / 64] ^= 1_u64 << (index % 64);
    }

    pub fn iter(self) -> impl Iterator<Item = Resource> {
        Resource::ALL
            .into_iter()
            .filter(move |id| self.contains(*id))
    }
}

impl Serialize for ResourceFavorites {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_seq(self.iter())
    }
}

impl<'de> Deserialize<'de> for ResourceFavorites {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let mut favorites = Self::default();
        for resource in Vec::<Resource>::deserialize(deserializer)? {
            if !favorites.contains(resource) {
                favorites.toggle(resource);
            }
        }
        Ok(favorites)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResourceFilter {
    #[default]
    All,
    NetLoss,
    NearCapacity,
    Favorites,
}

impl ResourceFilter {
    const ALL: [Self; 4] = [
        Self::All,
        Self::NetLoss,
        Self::NearCapacity,
        Self::Favorites,
    ];

    fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::NetLoss => "Net loss",
            Self::NearCapacity => "Near capacity",
            Self::Favorites => "Favorites",
        }
    }

    fn matches(self, game: &Game, favorites: ResourceFavorites, resource: Resource) -> bool {
        let state = &game.resources[resource];
        match self {
            Self::All => true,
            Self::NetLoss => game.net_rate(resource) < 0.0,
            Self::NearCapacity => state.capacity.is_some_and(|capacity| {
                capacity.is_finite() && capacity > 0.0 && state.amount >= capacity * 0.9
            }),
            Self::Favorites => favorites.contains(resource),
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ResourcePreferences {
    pub query: String,
    pub filter: ResourceFilter,
    pub favorites: ResourceFavorites,
}

impl ResourcePreferences {
    pub fn validate(&self) -> io::Result<()> {
        if self.query.len() > 1024 || self.query.chars().count() > 256 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Resource search exceeds 256 characters.",
            ));
        }
        Ok(())
    }
}

pub(crate) fn discovered(game: &Game, resource: Resource) -> bool {
    let state = &game.resources[resource];
    resource == Resource::Catnip
        || state.unlocked
        || state.amount != 0.0
        || game.net_rate(resource) != 0.0
}

fn matching(game: &Game, preferences: &ResourcePreferences) -> (Vec<Resource>, usize) {
    let mut resources = Resource::ALL
        .into_iter()
        .filter(|id| discovered(game, *id) || preferences.favorites.contains(*id))
        .collect::<Vec<_>>();
    let total = resources.len();
    let query = preferences.query.trim().to_lowercase();
    resources.retain(|id| {
        id.label().to_lowercase().contains(&query)
            && preferences.filter.matches(game, preferences.favorites, *id)
    });
    resources.sort_by_key(|id| (!preferences.favorites.contains(*id), *id));
    (resources, total)
}

pub fn show(
    ui: &mut Ui,
    game: &Game,
    preferences: &mut ResourcePreferences,
    history: &ResourceHistory,
    feedback: &crate::feedback::ActionFeedback,
    reduce_motion: bool,
) {
    let palette = theme::palette(ui);
    ui.horizontal(|ui| {
        ui.set_height(24.0);
        let search_id = ui.make_persistent_id("resource-search");
        if ui.is_enabled()
            && !egui::Popup::is_any_open(ui.ctx())
            && ui.memory(|memory| {
                memory.has_focus(search_id) || memory.had_focus_last_frame(search_id)
            })
            && ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
        {
            preferences.query.clear();
            ui.memory_mut(|memory| memory.request_focus(search_id));
        }
        let width = (ui.available_width() - 30.0 - ui.spacing().item_spacing.x).max(1.0);
        ui.add_sized(
            [width, 24.0],
            theme::text_input(&mut preferences.query)
                .id(search_id)
                .hint_text("Find resource")
                .desired_width(f32::INFINITY)
                .char_limit(256),
        );
        let clear = ui.add_enabled(
            !preferences.query.is_empty(),
            Button::new("×").min_size(egui::vec2(24.0, 24.0)),
        );
        clear.widget_info(|| {
            egui::WidgetInfo::labeled(
                egui::WidgetType::Button,
                ui.is_enabled(),
                "Clear resource search",
            )
        });
        if clear.on_hover_text("Clear resource search").clicked() {
            preferences.query.clear();
        }
    });
    ui.horizontal(|ui| {
        ui.label("Show");
        egui::ComboBox::from_id_salt("resource-filter")
            .width(140.0)
            .selected_text(preferences.filter.label())
            .show_ui(ui, |ui| {
                for filter in ResourceFilter::ALL {
                    ui.selectable_value(&mut preferences.filter, filter, filter.label());
                }
            });
    });
    if preferences.filter == ResourceFilter::NearCapacity {
        ui.weak("At least 90% full");
    }
    let (resources, total) = matching(game, preferences);
    ui.label(
        RichText::new(format!("{} / {total} resources", resources.len()))
            .small()
            .color(palette.muted),
    );
    ScrollArea::vertical()
        .id_salt("resource-list")
        .show(ui, |ui| {
            if resources.is_empty() {
                ui.weak(
                    if preferences.filter == ResourceFilter::Favorites
                        && preferences.query.trim().is_empty()
                    {
                        "No favorites. Choose All and mark resources with ☆."
                    } else {
                        "No matching resources. Clear the search or choose All."
                    },
                );
            }
            for resource in resources {
                ui.push_id(resource as usize, |ui| {
                    let state = &game.resources[resource];
                    let emblem = icons::resource(resource);
                    ui.horizontal(|ui| {
                        let favorite = preferences.favorites.contains(resource);
                        let response = ui.add_sized(
                            [24.0, 24.0],
                            Button::new(if favorite { "★" } else { "☆" }).frame(false),
                        );
                        let label = format!(
                            "{} {}",
                            if favorite { "Unfavorite" } else { "Favorite" },
                            resource.label()
                        );
                        response.widget_info(|| {
                            egui::WidgetInfo::labeled(
                                egui::WidgetType::Button,
                                ui.is_enabled(),
                                &label,
                            )
                        });
                        if response.on_hover_text(label).clicked() {
                            preferences.favorites.toggle(resource);
                        }
                        icons::show(ui, emblem);
                        ui.add(
                            egui::Label::new(icons::strong(resource.label()).color(emblem.color))
                                .wrap(),
                        );
                    });
                    let rate = formatting::resource_rate_per_second(game, resource);
                    let stock = format!(
                        "{}/{}",
                        compact_number(state.amount),
                        state
                            .capacity
                            .map_or_else(|| "∞".to_owned(), compact_number)
                    );
                    let change = format!(
                        "{}{}/s",
                        if rate < 0.0 { "−" } else { "+" },
                        compact_number(rate.abs())
                    );
                    let font = egui::FontId::monospace(12.0);
                    let stock_galley =
                        egui::WidgetText::from(icons::strong(stock).size(12.0).color(palette.text))
                            .into_galley(
                                ui,
                                Some(egui::TextWrapMode::Extend),
                                f32::INFINITY,
                                font.clone(),
                            );
                    let rate_galley = ui.painter().layout_no_wrap(
                        change,
                        font,
                        if rate < 0.0 {
                            palette.negative
                        } else {
                            palette.positive
                        },
                    );
                    let height = stock_galley.size().y.max(rate_galley.size().y);
                    let (rect, response) = ui.allocate_exact_size(
                        egui::vec2(ui.available_width(), height),
                        egui::Sense::hover(),
                    );
                    response.widget_info(|| {
                        egui::WidgetInfo::labeled(
                            egui::WidgetType::Label,
                            ui.is_enabled(),
                            format!(
                                "{}: {}; capacity {}; net change {rate} per second",
                                resource.label(),
                                state.amount,
                                state.capacity.map_or_else(
                                    || "unlimited".to_owned(),
                                    |value| value.to_string()
                                ),
                            ),
                        )
                    });
                    ui.painter()
                        .galley(rect.left_top(), stock_galley.clone(), palette.text);
                    ui.painter().galley(
                        egui::pos2(rect.right() - rate_galley.size().x, rect.top()),
                        rate_galley,
                        palette.text,
                    );
                    if !reduce_motion {
                        let strength =
                            feedback.resource_strength(resource, std::time::Instant::now());
                        if strength > 0.0 {
                            ui.painter().line_segment(
                                [
                                    rect.left_bottom(),
                                    rect.left_bottom() + egui::vec2(stock_galley.size().x, 0.0),
                                ],
                                egui::Stroke::new(
                                    1.0_f32,
                                    emblem.color.gamma_multiply(strength * 0.55),
                                ),
                            );
                        }
                    }
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        let capacity_width = (ui.available_width() - 54.0).max(0.0);
                        ui.allocate_ui_with_layout(
                            egui::vec2(capacity_width, 12.0),
                            egui::Layout::left_to_right(egui::Align::Center),
                            |ui| {
                                ui.set_min_width(capacity_width);
                                ui.spacing_mut().item_spacing.x = 4.0;
                                if let Some(horizon) = formatting::resource_horizon(game, resource)
                                {
                                    let color = match horizon {
                                        formatting::ResourceHorizon::Fill { .. } => {
                                            palette.positive
                                        }
                                        formatting::ResourceHorizon::Empty { .. } => {
                                            palette.negative
                                        }
                                        formatting::ResourceHorizon::Paused => palette.muted,
                                    };
                                    ui.label(RichText::new(horizon.label()).size(9.0).color(color));
                                }
                                if let Some(capacity) =
                                    state.capacity.filter(|capacity| *capacity > 0.0)
                                {
                                    ui.allocate_ui_with_layout(
                                        egui::vec2(ui.available_width(), 2.0),
                                        egui::Layout::top_down(egui::Align::Min),
                                        |ui| {
                                            theme::capacity_meter(
                                                ui,
                                                state.amount,
                                                capacity,
                                                emblem.color,
                                            )
                                        },
                                    );
                                }
                            },
                        );
                        let (rect, response) =
                            ui.allocate_exact_size(egui::vec2(48.0, 10.0), egui::Sense::hover());
                        let points = history.points(resource, rect.shrink(1.0));
                        response.widget_info(|| {
                            egui::WidgetInfo::labeled(
                                egui::WidgetType::Label,
                                ui.is_enabled(),
                                format!(
                                    "{} recent inventory: {} observations",
                                    resource.label(),
                                    points.len()
                                ),
                            )
                        });
                        if points.len() >= 2 {
                            ui.painter().add(egui::Shape::line(
                                points,
                                egui::Stroke::new(1.0_f32, emblem.color.gamma_multiply(0.65)),
                            ));
                        }
                    });
                    ui.add_space(4.0);
                });
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn history_uses_real_ticks_and_stocks_without_paused_or_duplicate_samples() {
        let mut game = Game {
            paused: false,
            ..Default::default()
        };
        let mut history = ResourceHistory::default();
        history.sample(&game);
        for tick in 1..HISTORY_INTERVAL {
            game.ticks = tick;
            game.resources[Resource::Wood].amount = tick as f64;
            history.sample(&game);
        }
        game.ticks = HISTORY_INTERVAL;
        game.resources[Resource::Wood].amount = 15.0;
        history.sample(&game);
        game.resources[Resource::Wood].amount = 25.0;
        history.sample(&game);
        game.paused = true;
        game.ticks = HISTORY_INTERVAL * 2;
        game.resources[Resource::Wood].amount = 40.0;
        history.sample(&game);
        assert_eq!(history.resources[Resource::Wood as usize].len(), 2);
        game.paused = false;
        history.sample(&game);
        let samples = &history.resources[Resource::Wood as usize];
        assert_eq!(
            samples
                .iter()
                .map(|sample| (sample.tick, sample.amount))
                .collect::<Vec<_>>(),
            [(0, 0.0), (5, 15.0), (10, 40.0)]
        );
        for tick in 3..(HISTORY_LIMIT as u64 + 20) {
            game.ticks = tick * HISTORY_INTERVAL;
            history.sample(&game);
        }
        assert!(
            history
                .resources
                .iter()
                .all(|samples| samples.len() == HISTORY_LIMIT)
        );
    }

    #[test]
    fn history_clears_on_reset_replacement_and_discontinuity() {
        let mut history = ResourceHistory::default();
        let mut game = Game {
            paused: false,
            ticks: 20,
            ..Default::default()
        };
        history.sample(&game);
        game.ticks = 25;
        history.sample(&game);
        game.ticks = 2;
        history.sample(&game);
        assert!(
            history
                .resources
                .iter()
                .all(|samples| samples.len() == 1 && samples[0].tick == 2)
        );
        game.ticks += HISTORY_INTERVAL * HISTORY_LIMIT as u64 + 1;
        history.sample(&game);
        assert!(
            history
                .resources
                .iter()
                .all(|samples| samples.len() == 1 && samples[0].tick == game.ticks)
        );
        history.clear();
        assert!(history.resources.iter().all(VecDeque::is_empty));
        assert_eq!(history.observed_tick, None);
        assert_eq!(history.sampled_tick, None);
        game.paused = true;
        history.sample(&game);
        assert!(history.resources.iter().all(VecDeque::is_empty));
    }

    #[test]
    fn history_chart_preserves_tick_spacing_and_flat_stock() {
        let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(48.0, 10.0));
        let mut history = ResourceHistory::default();
        let mut game = Game {
            paused: false,
            ..Default::default()
        };
        assert!(history.points(Resource::Wood, rect).is_empty());
        history.sample(&game);
        assert!(history.points(Resource::Wood, rect).is_empty());
        game.ticks = 5;
        history.sample(&game);
        let flat = history.points(Resource::Wood, rect);
        assert_eq!(flat, [egui::pos2(0.0, 5.0), egui::pos2(48.0, 5.0)]);
        game.ticks = 17;
        game.resources[Resource::Wood].amount = 20.0;
        history.sample(&game);
        let points = history.points(Resource::Wood, rect);
        assert_eq!(points.len(), 3);
        assert!((points[1].x - 48.0 * 5.0 / 17.0).abs() < 0.001);
        assert_eq!(points[0].y, 10.0);
        assert_eq!(points[2].y, 0.0);
        assert!(
            history
                .points(Resource::Science, rect)
                .iter()
                .all(|point| point.y == 5.0)
        );
    }

    #[test]
    fn unfavorited_resources_draw_trends_with_and_without_capacity() {
        for (resource, capacity) in [(Resource::Wood, Some(100.0)), (Resource::Furs, None)] {
            let ctx = egui::Context::default();
            icons::configure_fonts(&ctx);
            let mut game = Game::default();
            game.resources[resource].unlocked = true;
            game.resources[resource].capacity = capacity;
            game.resources[resource].amount = 10.0;
            let mut history = ResourceHistory::default();
            history.sample(&game);
            game.ticks = HISTORY_INTERVAL;
            game.resources[resource].amount = 12.0;
            history.sample(&game);
            let mut preferences = ResourcePreferences {
                query: resource.label().to_owned(),
                ..Default::default()
            };
            let mut content_right = 0.0;
            let output = ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(230.0, 800.0),
                    )),
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        content_right = ui.max_rect().right();
                        show(
                            ui,
                            &game,
                            &mut preferences,
                            &history,
                            &crate::feedback::ActionFeedback::default(),
                            false,
                        );
                    });
                },
            );
            assert!(!preferences.favorites.contains(resource));
            assert!(
                output.shapes.iter().any(|shape| {
                    if let egui::Shape::Path(path) = &shape.shape
                        && let [first, last] = path.points.as_slice()
                    {
                        return (last.x - first.x - 46.0).abs() < 0.1
                            && (last.y - first.y + 8.0).abs() < 0.1
                            && (last.x + 1.0 - content_right).abs() < 0.1;
                    }
                    false
                }),
                "Missing trend for {resource:?}"
            );
        }
    }

    #[test]
    fn compact_rows_fit_large_stocks_and_long_names_in_every_theme() {
        for selected in theme::Theme::ALL {
            let ctx = egui::Context::default();
            icons::configure_fonts(&ctx);
            theme::configure(&ctx, selected);
            let resource = Resource::ALL
                .into_iter()
                .max_by_key(|id| id.label().len())
                .unwrap();
            let mut game = Game {
                paused: false,
                ..Default::default()
            };
            game.resources[resource].unlocked = true;
            game.resources[resource].amount = f64::MAX / 2.0;
            game.resources[resource].capacity = Some(f64::MAX);
            game.resources[resource].rate = -999_999.99;
            let stock_text = format!(
                "{}/{}",
                compact_number(game.resources[resource].amount),
                compact_number(game.resources[resource].capacity.unwrap())
            );
            let rate_text = format!(
                "−{}/s",
                compact_number(formatting::resource_rate_per_second(&game, resource).abs())
            );
            let mut preferences = ResourcePreferences::default();
            preferences.favorites.toggle(resource);
            let mut history = ResourceHistory::default();
            history.sample(&game);
            game.ticks = HISTORY_INTERVAL;
            history.sample(&game);
            let output = ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(230.0, 800.0),
                    )),
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        show(
                            ui,
                            &game,
                            &mut preferences,
                            &history,
                            &crate::feedback::ActionFeedback::default(),
                            false,
                        );
                    });
                },
            );
            let mut numeric_rects = Vec::new();
            for shape in &output.shapes {
                if let egui::Shape::Text(text) = &shape.shape {
                    let rect = egui::Rect::from_min_size(text.pos, text.galley.size());
                    assert!(
                        rect.right() <= 222.5,
                        "{} overflows {:?}: {:?}",
                        text.galley.job.text,
                        selected,
                        rect
                    );
                    if text.galley.job.text == stock_text || text.galley.job.text == rate_text {
                        numeric_rects.push(rect);
                    }
                }
            }
            assert_eq!(numeric_rects.len(), 2);
            assert!(numeric_rects[0].right() + 4.0 <= numeric_rects[1].left());
            assert!((numeric_rects[0].top() - numeric_rects[1].top()).abs() < 0.1);
        }
    }

    #[test]
    fn capacity_horizons_keep_direction_colors_and_fit_beside_tracks_in_every_theme() {
        for selected in theme::Theme::ALL {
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
                    let color = match horizon {
                        formatting::ResourceHorizon::Fill { .. } => palette.positive,
                        formatting::ResourceHorizon::Empty { .. } => palette.negative,
                        formatting::ResourceHorizon::Paused => palette.muted,
                    };
                    let label = horizon.label();
                    let mut preferences = ResourcePreferences {
                        query: "science".to_owned(),
                        ..Default::default()
                    };
                    let output = ctx.run(
                        egui::RawInput {
                            screen_rect: Some(egui::Rect::from_min_size(
                                egui::Pos2::ZERO,
                                egui::vec2(230.0, 500.0),
                            )),
                            ..Default::default()
                        },
                        |ctx| {
                            egui::CentralPanel::default().show(ctx, |ui| {
                                show(
                                    ui,
                                    &game,
                                    &mut preferences,
                                    &ResourceHistory::default(),
                                    &crate::feedback::ActionFeedback::default(),
                                    false,
                                );
                            });
                        },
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
                        .expect("visible sidebar horizon");
                    let rect = egui::Rect::from_min_size(text.pos, text.galley.size());
                    assert!(
                        rect.left() >= 7.5 && rect.right() < 168.0,
                        "{selected:?}: {label} at {rect:?}"
                    );
                    assert_eq!(text.galley.job.sections[0].format.color, color);
                    assert!(
                        output.shapes.iter().any(|shape| {
                            matches!(&shape.shape, egui::Shape::Rect(track)
                            if track.rect.height() == 2.0
                            && track.rect.left() >= rect.right() + 3.5
                            && track.rect.right() < 168.0)
                        }),
                        "horizon leaves room for capacity track"
                    );
                }
            }
        }
    }

    #[test]
    fn resource_search_clears_on_escape_and_favorites_are_clickable() {
        fn draw(
            ctx: &egui::Context,
            game: &Game,
            preferences: &mut ResourcePreferences,
            events: Vec<egui::Event>,
        ) -> egui::FullOutput {
            ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(230.0, 800.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        show(
                            ui,
                            game,
                            preferences,
                            &ResourceHistory::default(),
                            &crate::feedback::ActionFeedback::default(),
                            false,
                        );
                    });
                },
            )
        }
        fn position(output: &egui::FullOutput, label: &str) -> egui::Pos2 {
            output
                .shapes
                .iter()
                .find_map(|shape| {
                    if let egui::epaint::Shape::Text(text) = &shape.shape
                        && text.galley.job.text == label
                    {
                        Some(text.pos + text.galley.size() * 0.5)
                    } else {
                        None
                    }
                })
                .unwrap_or_else(|| panic!("Missing {label}"))
        }
        fn click(pos: egui::Pos2) -> Vec<egui::Event> {
            let mut events = vec![egui::Event::PointerMoved(pos)];
            events.extend([true, false].map(|pressed| egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            }));
            events
        }
        let ctx = egui::Context::default();
        icons::configure_fonts(&ctx);
        theme::configure(&ctx, theme::Theme::default());
        let mut game = Game::default();
        game.resources[Resource::Wood].unlocked = true;
        let mut preferences = ResourcePreferences::default();
        let output = draw(&ctx, &game, &mut preferences, Vec::new());
        draw(
            &ctx,
            &game,
            &mut preferences,
            click(position(&output, "Find resource")),
        );
        let focus = ctx.memory(|memory| memory.focused()).unwrap();
        let output = draw(
            &ctx,
            &game,
            &mut preferences,
            vec![egui::Event::Text("wood".to_owned())],
        );
        assert_eq!(preferences.query, "wood");
        assert_eq!(matching(&game, &preferences).0, [Resource::Wood]);
        draw(&ctx, &game, &mut preferences, click(position(&output, "☆")));
        assert!(preferences.favorites.contains(Resource::Wood));
        let saved: ResourcePreferences =
            serde_json::from_str(&serde_json::to_string(&preferences).unwrap()).unwrap();
        assert!(saved.favorites.contains(Resource::Wood));
        ctx.memory_mut(|memory| memory.request_focus(focus));
        draw(
            &ctx,
            &game,
            &mut preferences,
            vec![egui::Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
        );
        assert!(preferences.query.is_empty());
        assert!(ctx.memory(|memory| memory.has_focus(focus)));
        assert!(matching(&game, &preferences).0.contains(&Resource::Catnip));
        let longest = Resource::ALL
            .into_iter()
            .max_by_key(|id| id.label().len())
            .unwrap();
        game.resources[longest].unlocked = true;
        let output = draw(&ctx, &game, &mut preferences, Vec::new());
        let name = output
            .shapes
            .iter()
            .find_map(|shape| {
                if let egui::epaint::Shape::Text(text) = &shape.shape
                    && text.galley.job.text == longest.label()
                {
                    Some(text)
                } else {
                    None
                }
            })
            .unwrap();
        assert!(
            name.pos.x + name.galley.size().x <= 222.5,
            "{} overflows the resource sidebar",
            longest.label()
        );
    }

    #[test]
    fn favorites_search_and_status_filters_preserve_discovery_and_live_progress() {
        let mut game = Game::default();
        game.resources[Resource::Wood].unlocked = true;
        game.resources[Resource::Wood].amount = 90.0;
        game.resources[Resource::Wood].capacity = Some(100.0);
        game.resources[Resource::Science].amount = 10.0;
        game.resources[Resource::Science].rate = -1.0;
        game.resources[Resource::Gold].capacity = Some(0.0);
        game.resources[Resource::Iron].capacity = None;
        let before = game.clone();
        let mut preferences = ResourcePreferences::default();
        preferences.favorites.toggle(Resource::Science);
        preferences.favorites.toggle(Resource::Unobtainium);
        let (resources, _) = matching(&game, &preferences);
        assert_eq!(resources[0], Resource::Science);
        assert!(resources.contains(&Resource::Catnip));
        assert!(resources.contains(&Resource::Unobtainium));
        preferences.query = " WOod ".to_owned();
        assert_eq!(matching(&game, &preferences).0, [Resource::Wood]);
        preferences.query.clear();
        preferences.filter = ResourceFilter::NearCapacity;
        assert_eq!(matching(&game, &preferences).0, [Resource::Wood]);
        preferences.filter = ResourceFilter::NetLoss;
        assert_eq!(matching(&game, &preferences).0, [Resource::Science]);
        preferences.filter = ResourceFilter::Favorites;
        assert_eq!(
            matching(&game, &preferences).0,
            [Resource::Science, Resource::Unobtainium]
        );
        preferences.query = "missing".to_owned();
        assert!(matching(&game, &preferences).0.is_empty());
        assert_eq!(game, before);
    }

    #[test]
    fn favorite_bitmap_and_preferences_round_trip_with_validation() {
        let mut preferences = ResourcePreferences::default();
        for id in [Resource::Catnip, Resource::Thorium, Resource::Megalith] {
            preferences.favorites.toggle(id);
        }
        preferences.filter = ResourceFilter::Favorites;
        preferences.query = "crystal".to_owned();
        let json = serde_json::to_string(&preferences).unwrap();
        let loaded: ResourcePreferences = serde_json::from_str(&json).unwrap();
        loaded.validate().unwrap();
        assert_eq!(loaded.favorites, preferences.favorites);
        assert_eq!(loaded.filter, preferences.filter);
        assert_eq!(loaded.query, preferences.query);
        let mut invalid = serde_json::to_value(&preferences).unwrap();
        invalid["favorites"] = serde_json::json!(["unknown"]);
        assert!(serde_json::from_value::<ResourcePreferences>(invalid).is_err());
        preferences.query = "a".repeat(257);
        assert!(preferences.validate().is_err());
        preferences.query = "猫".repeat(256);
        preferences.validate().unwrap();
        preferences.favorites.toggle(Resource::Thorium);
        assert!(!preferences.favorites.contains(Resource::Thorium));
    }
}
