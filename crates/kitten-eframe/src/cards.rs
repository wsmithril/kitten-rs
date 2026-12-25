use super::{Command, information};
use crate::{
    icons,
    model::{CardKind, Entry, number},
};
use eframe::egui::{self, Button, RichText};
use kitten_core::{
    Action, BuildAmount, Game, Resource, SaleAmount, TradeAmount, TransformAmount,
    content::{Challenge, Effect, Pact, Price, Purchase, Race},
    diplomacy::FeedAmount,
    queue::{QueueAmount, QueueDirection, QueueTarget},
};

#[path = "cards/buildings.rs"]
mod buildings;
#[path = "cards/village.rs"]
mod village;

pub(super) fn id(entry: &Entry, index: usize) -> egui::Id {
    match &entry.kind {
        CardKind::Action { action, .. } => egui::Id::new(format!("{action:?}")),
        CardKind::Info { .. } => egui::Id::new(("info", index)),
        kind => egui::Id::new(format!("{kind:?}")),
    }
}

pub(super) fn show(
    ui: &mut egui::Ui,
    game: &Game,
    batch: u32,
    entry: &Entry,
    commands: &mut Vec<Command>,
) {
    match &entry.kind {
        CardKind::Building(target) => {
            buildings::show(ui, game, *target, &entry.title, &entry.details, commands)
        }
        CardKind::Craft(_)
        | CardKind::Job(_)
        | CardKind::Kitten(_)
        | CardKind::Hunt
        | CardKind::Festival
        | CardKind::Loadout(_) => village::show(ui, game, entry, commands),
        CardKind::Research(_) | CardKind::Upgrade(_) | CardKind::Policy(_) | CardKind::Perk(_) => {
            research(ui, game, entry, commands)
        }
        CardKind::Trade(race) => trade(ui, game, entry, *race, commands),
        CardKind::Elders => {
            header(
                ui,
                &entry.title,
                &entry.details,
                &format!("{} days left", game.diplomacy.elders.remaining_days),
                None,
                |ui| {
                    controls(ui, |ui| {
                        add(
                            ui,
                            commands,
                            "Pin / unpin Elders",
                            true,
                            Action::PinTradePartner(Race::Leviathans),
                        );
                    });
                },
            );
            ui.horizontal_wrapped(|ui| {
                add(
                    ui,
                    commands,
                    "Feed x1",
                    true,
                    Action::FeedElders(FeedAmount::Count(1)),
                );
                add(
                    ui,
                    commands,
                    "Feed All",
                    true,
                    Action::FeedElders(FeedAmount::All),
                );
            });
            costs(
                ui,
                &[Price {
                    resource: Resource::Necrocorn,
                    amount: 1.0,
                }],
            );
        }
        CardKind::ReligiousUpgrade(upgrade) => religion(ui, game, entry, *upgrade, commands),
        CardKind::Transform(transform) => {
            let (from, to, price) = transform.resources();
            header(
                ui,
                &entry.title,
                &entry.details,
                "",
                Some(icons::resource(from)),
                |_| {},
            );
            ui.horizontal_wrapped(|ui| {
                for (label, amount) in [
                    ("x1", TransformAmount::Count(1)),
                    ("20%", TransformAmount::Fifth),
                    ("50%", TransformAmount::Half),
                    ("All", TransformAmount::All),
                ] {
                    let count = game.transform_quantity(*transform, amount);
                    add(
                        ui,
                        commands,
                        label,
                        count > 0.0 && game.amount(from) >= price * count,
                        Action::ReligiousTransform {
                            transform: *transform,
                            amount,
                        },
                    );
                }
            });
            ui.label(format!(
                "{} {} → {} {}",
                from.label(),
                number(price),
                to.label(),
                number(game.transform_yield(*transform))
            ));
        }
        CardKind::Tears => {
            header(
                ui,
                &entry.title,
                &entry.details,
                "",
                Some(icons::resource(Resource::Tears)),
                |_| {},
            );
            ui.horizontal_wrapped(|ui| {
                for amount in [1, 5, 25, 100] {
                    add(
                        ui,
                        commands,
                        &format!("x{amount}"),
                        game.amount(Resource::Tears) >= 10000.0
                            && game.amount(Resource::Sorrow)
                                < game.capacity(Resource::Sorrow).unwrap_or(0.0),
                        Action::RefineTears(amount),
                    );
                }
            });
            ui.label("tears 10,000 → sorrow 1 (per batch)");
        }
        CardKind::Pact(pact) => {
            let prices = game.pact_prices(*pact);
            header(
                ui,
                &entry.title,
                &entry.details,
                &game.item_count(*pact).to_string(),
                None,
                |_| {},
            );
            let (label, action) = if *pact == Pact::PayDebt {
                ("Repay debt".to_owned(), Action::RepayPactDebt)
            } else {
                (
                    format!("Purchase x{batch}"),
                    Action::SignPact {
                        pact: *pact,
                        amount: BuildAmount::Count(batch),
                    },
                )
            };
            add(
                ui,
                commands,
                &label,
                game.can_afford(&prices)
                    && (*pact == Pact::PayDebt || game.effect(Effect::PactsAvailable) >= 1.0),
                action,
            );
            if *pact != Pact::PayDebt && batch > 1 {
                ui.weak("Cost per pact");
            }
            costs(ui, &prices);
        }
        CardKind::Queue(index) => queued(ui, game, entry, *index, commands),
        CardKind::QueueOption(target) => {
            header(ui, &entry.title, &entry.details, "", None, |_| {});
            ui.horizontal_wrapped(|ui| {
                queue_buttons(ui, game, *target, commands);
            });
        }
        CardKind::Challenge(challenge) => {
            let state = &game.items.challenges[*challenge as usize];
            header(
                ui,
                &entry.title,
                &entry.details,
                &format!("Completed {}", state.completions),
                None,
                |_| {},
            );
            split_row(ui, 90.0, |left, right| {
                let label = if *challenge == Challenge::IronWill {
                    "Restart"
                } else if state.pending {
                    "Deselect"
                } else {
                    "Select"
                };
                add(
                    left,
                    commands,
                    label,
                    true,
                    Action::ToggleChallenge(*challenge),
                );
                if state.active {
                    right.label("Active");
                } else if state.pending {
                    right.label("Selected");
                }
            });
        }
        CardKind::Setting(setting) => {
            let enabled = game.setting(*setting);
            header(
                ui,
                &entry.title,
                &entry.details,
                if enabled { "ON" } else { "OFF" },
                None,
                |_| {},
            );
            add(
                ui,
                commands,
                if enabled { "Disable" } else { "Enable" },
                true,
                Action::SetSetting {
                    setting: *setting,
                    enabled: !enabled,
                },
            );
        }
        CardKind::Achievement(achievement) => {
            let earned = game.achievements.earned.contains(*achievement);
            let star = game.achievements.stars.contains(*achievement);
            header(
                ui,
                &entry.title,
                &entry.details,
                if star {
                    "Achieved ★"
                } else if earned {
                    "Achieved"
                } else {
                    "Locked"
                },
                None,
                |_| {},
            );
        }
        CardKind::Badge(badge) => header(
            ui,
            &entry.title,
            &entry.details,
            if game.achievements.badges.contains(*badge) {
                "Achieved"
            } else {
                "Locked"
            },
            None,
            |_| {},
        ),
        CardKind::Statistic { scope, id } => {
            let value = id.value(game, *scope).unwrap_or(0.0)
                + if *id == kitten_core::statistics::Statistic::Resets {
                    1.0
                } else {
                    0.0
                };
            header(
                ui,
                &entry.title,
                &entry.details,
                &number(value),
                None,
                |_| {},
            );
        }
        CardKind::Mission(mission) => {
            use kitten_core::space::MissionStatus;
            let status = match game.mission_status(*mission) {
                MissionStatus::Unlaunched => "Available",
                MissionStatus::Travelling => "Travelling",
                MissionStatus::Complete => "Complete",
            };
            header(ui, &entry.title, &entry.details, status, None, |_| {});
            if game.mission_status(*mission) == MissionStatus::Unlaunched {
                split_row(ui, 124.0, |left, right| {
                    add(
                        left,
                        commands,
                        "Launch",
                        game.mission_purchase_check(*mission).is_ok(),
                        Action::LaunchMission(*mission),
                    );
                    queue_buttons(
                        right,
                        game,
                        QueueTarget::Purchase(Purchase::Mission(*mission)),
                        commands,
                    );
                });
                costs(ui, &game.mission_prices(*mission));
            }
        }
        CardKind::Info { status } => header(ui, &entry.title, &entry.details, status, None, |_| {}),
        CardKind::Action {
            action,
            ready,
            prices,
        } => {
            let status = match action {
                Action::ToggleTimeAcceleration => {
                    if game.time.accelerated {
                        "ON"
                    } else {
                        "OFF"
                    }
                }
                Action::AutoPinElders => {
                    if game.diplomacy.elders.auto_pin {
                        "ON"
                    } else {
                        "OFF"
                    }
                }
                Action::SetBlackcoinMode(_) => match game.market.mode {
                    kitten_core::market::BlackcoinPriceMode::Simulated => "Simulated",
                    kitten_core::market::BlackcoinPriceMode::Quoted => "HODL (cached)",
                },
                _ => "",
            };
            let emblem = match action {
                Action::ShatterTimeCrystals(_) => Some(icons::resource(Resource::TimeCrystal)),
                _ => None,
            };
            header(ui, &entry.title, &entry.details, status, emblem, |_| {});
            ui.horizontal_wrapped(|ui| {
                add(ui, commands, &action_label(*action), *ready, *action);
                if matches!(action, Action::FixCryochambers(_)) {
                    add(
                        ui,
                        commands,
                        "Fix All",
                        game.can_afford(&game.fix_cryochamber_prices()),
                        Action::FixCryochambers(BuildAmount::All),
                    );
                }
            });
            if matches!(action, Action::FixCryochambers(_)) {
                ui.weak("Cost per chamber");
            }
            costs(ui, prices);
            if matches!(action, Action::Gather) {
                ui.weak("+1 catnip");
            }
        }
    }
}

fn action_label(action: Action) -> String {
    match action {
        Action::Gather => "Gather".into(),
        Action::Refine => "Refine".into(),
        Action::RefineBatch => "Refine x100".into(),
        Action::Explore => "Explore".into(),
        Action::ClearJobs => "Clear jobs".into(),
        Action::RedeemGift(_) => "Unwrap".into(),
        Action::CreateLoadout => "Save assignment".into(),
        Action::ToggleDefaultLoadouts => "Show / hide defaults".into(),
        Action::DeleteAllLoadouts => "Delete all".into(),
        Action::BuyBlackcoin => "Buy All".into(),
        Action::SellBlackcoin => "Sell All".into(),
        Action::CrashBlackcoin => "Crash".into(),
        Action::SetBlackcoinMode(_) => "Switch mode".into(),
        Action::ToggleTimeAcceleration | Action::AutoPinElders => "Toggle".into(),
        Action::ShatterTimeCrystals(amount) | Action::ShatterUsingHeat(amount) => {
            format!("Shatter x{amount}")
        }
        Action::FixCryochambers(BuildAmount::Count(amount)) => format!("Fix x{amount}"),
        Action::FixCryochambers(BuildAmount::All) => "Fix All".into(),
        Action::ClaimReserves => "Reclaim".into(),
        Action::BurnParagon => "Burn paragon".into(),
        Action::Praise => "Praise".into(),
        Action::Adore => "Adore".into(),
        Action::Transcend => "Transcend".into(),
        Action::DisableHolyGenocide => "Disable".into(),
        Action::OptimizeJobs => "Optimize jobs".into(),
        Action::PromoteAll => "Promote kittens".into(),
        Action::PromoteRepeatedly => "Promote repeatedly".into(),
        _ => "Execute".into(),
    }
}

fn research(ui: &mut egui::Ui, game: &Game, entry: &Entry, commands: &mut Vec<Command>) {
    let (purchased, blocked, action, prices, target) = match entry.kind {
        CardKind::Research(tech) => (
            game.research.researched.contains(tech),
            false,
            Action::Research(tech),
            game.research_prices(tech),
            Some(QueueTarget::Research(tech)),
        ),
        CardKind::Upgrade(id) => (
            game.upgrade(id),
            false,
            Action::Purchase(Purchase::Upgrade(id)),
            game.item_prices(Purchase::Upgrade(id)),
            Some(QueueTarget::Purchase(Purchase::Upgrade(id))),
        ),
        CardKind::Policy(id) => (
            game.policy(id),
            game.items.policies.blocked.contains(id),
            Action::Purchase(Purchase::Policy(id)),
            game.policy_prices(id),
            Some(QueueTarget::Purchase(Purchase::Policy(id))),
        ),
        CardKind::Perk(id) => (
            game.perk(id),
            false,
            Action::Purchase(Purchase::Perk(id)),
            game.item_prices(Purchase::Perk(id)),
            None,
        ),
        _ => unreachable!(),
    };
    let status = if purchased {
        "Researched"
    } else if blocked {
        "Blocked"
    } else {
        "Available"
    };
    header(ui, &entry.title, &entry.details, status, None, |_| {});
    if !purchased {
        split_row(ui, 124.0, |left, right| {
            let ready = if let CardKind::Policy(policy) = entry.kind {
                game.policy_purchase_check(policy).is_ok()
            } else {
                !blocked && game.can_afford(&prices)
            };
            add(
                left,
                commands,
                if matches!(entry.kind, CardKind::Policy(_)) {
                    "Adopt"
                } else {
                    "Research"
                },
                ready,
                action,
            );
            if let Some(target) = target {
                queue_buttons(right, game, target, commands);
            }
        });
        costs(ui, &prices);
    }
}

fn religion(
    ui: &mut egui::Ui,
    game: &Game,
    entry: &Entry,
    upgrade: kitten_core::ReligiousUpgrade,
    commands: &mut Vec<Command>,
) {
    let count = game.item_count(upgrade.purchase());
    let repeatable = game.religious_upgrade_repeatable(upgrade);
    let prices = game.religious_prices(upgrade);
    header(
        ui,
        &entry.title,
        &entry.details,
        &count.to_string(),
        None,
        |_| {},
    );
    split_row(ui, 110.0, |left, right| {
        add(
            left,
            commands,
            "+1",
            (repeatable || count == 0) && game.can_afford(&prices),
            Action::BuyReligious {
                upgrade,
                amount: BuildAmount::Count(1),
            },
        );
        if repeatable {
            add(
                left,
                commands,
                "+All",
                true,
                Action::BuyReligious {
                    upgrade,
                    amount: BuildAmount::All,
                },
            );
        }
        if let kitten_core::ReligiousUpgrade::Sun(id) = upgrade {
            add(
                right,
                commands,
                "ALL",
                count > 1,
                Action::SellReligious {
                    upgrade: id,
                    amount: SaleAmount::All,
                },
            );
            add(
                right,
                commands,
                "Sell 1",
                count > 1,
                Action::SellReligious {
                    upgrade: id,
                    amount: SaleAmount::Count(1),
                },
            );
        }
    });
    split_row(ui, 124.0, |left, right| {
        costs(left, &prices);
        queue_buttons(
            right,
            game,
            QueueTarget::Purchase(upgrade.purchase()),
            commands,
        );
    });
}

fn trade(ui: &mut egui::Ui, game: &Game, entry: &Entry, race: Race, commands: &mut Vec<Command>) {
    let status = race
        .embassy_nation()
        .filter(|nation| game.embassy_available(*nation))
        .map_or_else(String::new, |nation| {
            format!("Embassy {}", game.diplomacy.embassy_level(nation))
        });
    header(ui, &entry.title, &entry.details, &status, None, |ui| {
        controls(ui, |ui| {
            add(
                ui,
                commands,
                if game.diplomacy.pinned.contains(race) {
                    "Unpin partner"
                } else {
                    "Pin partner"
                },
                true,
                Action::PinTradePartner(race),
            );
        });
    });
    let prices = game.trade_prices(race);
    ui.horizontal_wrapped(|ui| {
        for (label, amount) in [
            ("x1", TradeAmount::Count(1)),
            ("x25", TradeAmount::Count(25)),
            ("x100", TradeAmount::Count(100)),
            ("20%", TradeAmount::Fifth),
            ("50%", TradeAmount::Half),
            ("All", TradeAmount::All),
        ] {
            let count = game.trade_quantity(race, amount);
            let ready = count > 0.0
                && prices
                    .iter()
                    .all(|price| game.amount(price.resource) >= price.amount * count);
            add(ui, commands, label, ready, Action::Trade { race, amount });
        }
    });
    costs(ui, &prices);
    if let Some(nation) = race
        .embassy_nation()
        .filter(|nation| game.embassy_available(*nation))
    {
        let prices = game.embassy_prices(nation);
        split_row(ui, 124.0, |left, right| {
            add(
                left,
                commands,
                "Embassy +1",
                game.can_afford(&prices),
                Action::BuildEmbassy {
                    nation,
                    amount: BuildAmount::Count(1),
                },
            );
            add(
                left,
                commands,
                "+All",
                game.can_afford(&prices),
                Action::BuildEmbassy {
                    nation,
                    amount: BuildAmount::All,
                },
            );
            queue_buttons(right, game, QueueTarget::Embassy(nation), commands);
        });
        costs(ui, &prices);
    }
}

fn queued(
    ui: &mut egui::Ui,
    game: &Game,
    entry: &Entry,
    index: usize,
    commands: &mut Vec<Command>,
) {
    let Some(queued) = game.queue.entries.get(index) else {
        return;
    };
    header(
        ui,
        &entry.title,
        &entry.details,
        &format!("x{}", queued.count),
        None,
        |_| {},
    );
    split_row(ui, 105.0, |left, right| {
        add(
            left,
            commands,
            "-1",
            true,
            Action::RemoveQueued { index, count: 1 },
        );
        add(
            left,
            commands,
            "Remove",
            true,
            Action::RemoveQueued {
                index,
                count: queued.count.get(),
            },
        );
        add(
            right,
            commands,
            "Down",
            index + 1 < game.queue.entries.len(),
            Action::MoveQueued {
                index,
                direction: QueueDirection::Later,
            },
        );
        add(
            right,
            commands,
            "Up",
            index > 0,
            Action::MoveQueued {
                index,
                direction: QueueDirection::Earlier,
            },
        );
    });
    if index == 0 {
        ui.weak(game.queue_eta_days().map_or_else(
            || "Waiting for resources".to_owned(),
            |days| format!("ETA {} days", number(days)),
        ));
    } else {
        ui.weak("Waiting in queue");
    }
}

fn header(
    ui: &mut egui::Ui,
    title: &str,
    details: &str,
    status: &str,
    emblem: Option<icons::Emblem>,
    extras: impl FnOnce(&mut egui::Ui),
) {
    let font = egui::TextStyle::Body.resolve(ui.style());
    let width = if status.is_empty() {
        0.0
    } else {
        ui.painter()
            .layout_no_wrap(status.to_owned(), font, ui.visuals().text_color())
            .size()
            .x
            .min(ui.available_width() * 0.5)
    };
    split_row(ui, width, |left, right| {
        if let Some(emblem) = emblem {
            icons::show(left, emblem);
        }
        left.add(egui::Label::new(RichText::new(title).strong()).wrap());
        information(left, details);
        extras(left);
        if !status.is_empty() {
            right.add(egui::Label::new(status).wrap());
        }
    });
}

fn split_row(
    ui: &mut egui::Ui,
    right_width: f32,
    contents: impl FnOnce(&mut egui::Ui, &mut egui::Ui),
) {
    let width = ui.available_width();
    let right_width = right_width.min(width * 0.6);
    let gap = if right_width > 0.0 {
        ui.spacing().item_spacing.x
    } else {
        0.0
    };
    ui.allocate_ui_with_layout(
        egui::vec2(width, 0.0),
        egui::Layout::top_down(egui::Align::Min),
        |ui| {
            let rect = ui.available_rect_before_wrap();
            let left_rect = egui::Rect::from_min_max(
                rect.min,
                egui::pos2(rect.max.x - right_width - gap, rect.max.y),
            );
            let right_rect = egui::Rect::from_min_max(
                egui::pos2(rect.max.x - right_width, rect.min.y),
                rect.max,
            );
            let mut left = ui.new_child(
                egui::UiBuilder::new()
                    .id_salt("left")
                    .max_rect(left_rect)
                    .layout(egui::Layout::left_to_right(egui::Align::Center).with_main_wrap(true)),
            );
            let mut right = ui.new_child(
                egui::UiBuilder::new()
                    .id_salt("right")
                    .max_rect(right_rect)
                    .layout(egui::Layout::right_to_left(egui::Align::Center)),
            );
            contents(&mut left, &mut right);
            let height = left.min_rect().height().max(right.min_rect().height());
            ui.allocate_space(egui::vec2(width, height));
        },
    );
}

fn controls(ui: &mut egui::Ui, contents: impl FnOnce(&mut egui::Ui)) {
    ui.menu_button("⚙", contents)
        .response
        .on_hover_text("Controls");
}

fn add(ui: &mut egui::Ui, commands: &mut Vec<Command>, label: &str, enabled: bool, action: Action) {
    if ui.add_enabled(enabled, Button::new(label)).clicked() {
        commands.push(Command::Action(action));
        ui.close_kind(egui::UiKind::Menu);
    }
}

fn costs(ui: &mut egui::Ui, prices: &[Price]) {
    if prices.is_empty() {
        return;
    }
    ui.horizontal_wrapped(|ui| {
        for price in prices {
            ui.label(
                RichText::new(format!(
                    "{} {}",
                    price.resource.label(),
                    number(price.amount)
                ))
                .color(icons::resource(price.resource).color),
            );
        }
    });
}

fn queue_buttons(ui: &mut egui::Ui, game: &Game, target: QueueTarget, commands: &mut Vec<Command>) {
    if !game.queue_options().contains(&target) {
        return;
    }
    let enabled = game.queue.len() < game.queue.capacity;
    if ui.layout().main_dir() == egui::Direction::RightToLeft {
        add(
            ui,
            commands,
            "all",
            enabled,
            Action::Enqueue {
                target,
                amount: QueueAmount::Fill,
            },
        );
        add(
            ui,
            commands,
            "Queue 1",
            enabled,
            Action::Enqueue {
                target,
                amount: QueueAmount::Count(1),
            },
        );
    } else {
        add(
            ui,
            commands,
            "Queue 1",
            enabled,
            Action::Enqueue {
                target,
                amount: QueueAmount::Count(1),
            },
        );
        add(
            ui,
            commands,
            "all",
            enabled,
            Action::Enqueue {
                target,
                amount: QueueAmount::Fill,
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::BuildingTarget;
    use kitten_core::{Building, queue::QueueSource};

    #[test]
    fn building_rows_keep_quantities_sales_and_queue_on_the_right() {
        let ctx = egui::Context::default();
        icons::configure_fonts(&ctx);
        let mut game = Game::default();
        game.buildings[Building::Library].unlocked = true;
        game.buildings[Building::Library].count = 11;
        game.buildings[Building::Library].active = 11;
        game.resources[Resource::Wood].amount = 1e6;
        game.queue.capacity = 30;
        game.queue.sources.insert(QueueSource::Buildings);
        let entry = Entry {
            title: "Library".into(),
            details: "Science storage".into(),
            kind: CardKind::Building(BuildingTarget::Bonfire(Building::Library)),
        };
        for width in [252.0, 290.0, 420.0] {
            let mut output = None;
            let mut bounds = egui::Rect::NOTHING;
            for _ in 0..2 {
                output = Some(ctx.run(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(width, 700.0),
                        )),
                        ..Default::default()
                    },
                    |ctx| {
                        egui::CentralPanel::default().show(ctx, |ui| {
                            egui::Frame::group(ui.style()).show(ui, |ui| {
                                bounds = ui.max_rect();
                                ui.set_min_width(ui.available_width());
                                show(ui, &game, 10, &entry, &mut Vec::new());
                            });
                        });
                    },
                ));
            }
            let output = output.unwrap();
            let text_rect = |label: &str| {
                output
                    .shapes
                    .iter()
                    .find_map(|shape| {
                        if let egui::epaint::Shape::Text(text) = &shape.shape
                            && text.galley.job.text == label
                        {
                            let size = text.galley.size();
                            let offset = match text.galley.job.halign {
                                egui::Align::Min => 0.0,
                                egui::Align::Center => -size.x * 0.5,
                                egui::Align::Max => -size.x,
                            };
                            Some(egui::Rect::from_min_size(
                                text.pos + egui::vec2(offset, 0.0),
                                size,
                            ))
                        } else {
                            None
                        }
                    })
                    .unwrap_or_else(|| panic!("{label} missing at {width}"))
            };
            let quantity = text_rect("11");
            let buy = text_rect("+All");
            let sell = text_rect("Sell 1");
            let sell_all = text_rect("ALL");
            let queue = text_rect("Queue 1");
            let queue_all = text_rect("all");
            assert!(quantity.left() > text_rect("Library").right());
            assert!(buy.right() < sell.left(), "buttons overlap at {width}");
            assert!(sell.right() < sell_all.left());
            assert!(queue.right() < queue_all.left());
            assert!(sell.top() > quantity.top());
            assert!(queue.top() > sell.top());
            for right in [quantity.right(), sell_all.right(), queue_all.right()] {
                assert!(
                    right <= bounds.right() + 0.5,
                    "control right={right} exceeds content bounds={bounds:?} at width={width}"
                );
                assert!(
                    (right - quantity.right()).abs() <= 8.0,
                    "right alignment at {width}"
                );
            }
        }
    }
}
