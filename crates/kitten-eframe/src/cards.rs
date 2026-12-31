use super::{Command, information};
use crate::{
    formatting::number as resource_number,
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
    let details = || condition_details(game, batch, entry);
    match &entry.kind {
        CardKind::Building(target) => {
            buildings::show(ui, game, *target, &entry.title, &details(), commands)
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
                &details(),
                &format!("{} days left", game.diplomacy.elders.remaining_days),
                None,
                |ui| {
                    controls(ui, "Controls", |ui| {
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
                    &format!("Feed {}", number(game.amount(Resource::Necrocorn).floor())),
                    true,
                    Action::FeedElders(FeedAmount::All),
                );
            });
            costs(
                ui,
                game,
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
                &details(),
                "",
                Some(icons::resource(from)),
                |_| {},
            );
            ui.horizontal_wrapped(|ui| {
                for (label, amount) in [
                    ("x1", TransformAmount::Count(1)),
                    ("20%", TransformAmount::Fifth),
                    ("50%", TransformAmount::Half),
                    ("", TransformAmount::All),
                ] {
                    let count = game.transform_quantity(*transform, amount);
                    let label = if matches!(amount, TransformAmount::All) {
                        number(count)
                    } else {
                        label.to_owned()
                    };
                    add(
                        ui,
                        commands,
                        &label,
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
                resource_number(price),
                to.label(),
                resource_number(game.transform_yield(*transform))
            ));
        }
        CardKind::Tears => {
            header(
                ui,
                &entry.title,
                &details(),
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
                &details(),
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
            costs(ui, game, &prices);
        }
        CardKind::Queue(index) => queued(ui, game, entry, *index, commands),
        CardKind::QueueOption(target) => {
            header(ui, &entry.title, &details(), "", None, |_| {});
            ui.horizontal_wrapped(|ui| {
                queue_buttons(ui, game, *target, commands);
            });
        }
        CardKind::Challenge(challenge) => {
            let state = &game.items.challenges[*challenge as usize];
            header(
                ui,
                &entry.title,
                &details(),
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
                &details(),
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
                &details(),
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
            &details(),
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
            header(ui, &entry.title, &details(), &number(value), None, |_| {});
        }
        CardKind::Mission(mission) => {
            use kitten_core::space::MissionStatus;
            let status = match game.mission_status(*mission) {
                MissionStatus::Unlaunched => "Available",
                MissionStatus::Travelling => "Travelling",
                MissionStatus::Complete => "Complete",
            };
            header(ui, &entry.title, &details(), status, None, |_| {});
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
                costs(ui, game, &game.mission_prices(*mission));
            }
        }
        CardKind::Info { status } => header(ui, &entry.title, &details(), status, None, |_| {}),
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
            header(ui, &entry.title, &details(), status, emblem, |_| {});
            ui.horizontal_wrapped(|ui| {
                add(ui, commands, &action_label(game, *action), *ready, *action);
                if matches!(action, Action::FixCryochambers(_)) {
                    add(
                        ui,
                        commands,
                        &format!("Fix {}", game.fix_cryochamber_all_quantity()),
                        game.fix_cryochamber_all_quantity() > 0,
                        Action::FixCryochambers(BuildAmount::All),
                    );
                }
            });
            if matches!(action, Action::FixCryochambers(_)) {
                ui.weak("Cost per chamber");
            }
            costs(ui, game, prices);
            if matches!(action, Action::Gather) {
                ui.weak("+1 catnip");
            }
        }
    }
}

fn action_label(game: &Game, action: Action) -> String {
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
        Action::BuyBlackcoin => format!(
            "Buy {}",
            number(game.amount(Resource::Relic) / game.blackcoin_price())
        ),
        Action::SellBlackcoin => format!("Sell {}", number(game.amount(Resource::Blackcoin))),
        Action::CrashBlackcoin => "Crash".into(),
        Action::SetBlackcoinMode(_) => "Switch mode".into(),
        Action::ToggleTimeAcceleration | Action::AutoPinElders => "Toggle".into(),
        Action::ShatterTimeCrystals(amount) | Action::ShatterUsingHeat(amount) => {
            format!("Shatter x{amount}")
        }
        Action::FixCryochambers(BuildAmount::Count(amount)) => format!("Fix x{amount}"),
        Action::FixCryochambers(BuildAmount::All) => {
            format!("Fix {}", game.fix_cryochamber_all_quantity())
        }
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

fn condition_details<'a>(game: &Game, batch: u32, entry: &'a Entry) -> std::borrow::Cow<'a, str> {
    use kitten_core::{
        ActionError as E, Building, Tech,
        content::{ChronoforgeUpgrade, Upgrade, VoidUpgrade},
        religion::ReligionBehavior,
    };
    let mut notes = Vec::new();
    let mut reason = None;
    let prices = match entry.kind {
        CardKind::Building(target) => {
            reason = target.purchase_check(game).err();
            target.prices(game)
        }
        CardKind::Research(tech) if !game.research.researched.contains(tech) => {
            if !game.tech_unlocked(tech) {
                reason = Some(E::TechnologyLocked);
            }
            game.research_prices(tech)
        }
        CardKind::Upgrade(id) if !game.upgrade(id) => {
            if !game.item_unlocked(id) {
                reason = Some(E::ItemLocked);
            }
            game.item_prices(Purchase::Upgrade(id))
        }
        CardKind::Perk(id) if !game.perk(id) => {
            if !game.item_unlocked(id) || !game.research.researched.contains(Tech::Metaphysics) {
                reason = Some(E::ItemLocked);
            }
            if !game.research.researched.contains(Tech::Metaphysics) {
                notes.push("Research Metaphysics before purchasing perks.".to_owned());
            }
            game.item_prices(Purchase::Perk(id))
        }
        CardKind::Policy(id) if !game.policy(id) => {
            reason = game.policy_purchase_check(id).err();
            if game.items.policies.blocked.contains(id) {
                notes.push(E::ConflictingPolicy.to_string());
            }
            game.policy_prices(id)
        }
        CardKind::Craft(id) => {
            if game.count(Building::Workshop) == 0 || !game.item_unlocked(id) {
                reason = Some(E::RecipeLocked);
            }
            if game.count(Building::Workshop) == 0 {
                notes.push("Build a Workshop to craft this recipe.".to_owned());
            }
            notes.push("Prices are for +1 craft. Percentage buttons use the currently affordable quantity.".to_owned());
            game.craft_prices(id)
        }
        CardKind::Mission(id)
            if game.mission_status(id) == kitten_core::space::MissionStatus::Unlaunched =>
        {
            reason = game.mission_purchase_check(id).err();
            game.mission_prices(id)
        }
        CardKind::ReligiousUpgrade(id) => {
            if !game.religious_upgrade_available(id) {
                reason = Some(E::ReligionLocked);
            }
            if !game.religious_upgrade_repeatable(id) && game.item_count(id.purchase()) > 0 {
                reason = Some(E::ItemLimit);
            }
            game.religious_prices(id)
        }
        CardKind::Pact(pact) => {
            if !game.pact_available(pact) {
                reason = Some(E::ReligionLocked);
            }
            if pact != Pact::PayDebt {
                let capacity = -pact
                    .effects(game)
                    .get(&Effect::PactsAvailable)
                    .copied()
                    .unwrap_or(0.0);
                if game.effect(Effect::PactsAvailable) < capacity {
                    reason = Some(E::NoPactCapacity);
                }
                notes.push(format!("Action batch requests up to {batch} Pacts. Prices are per Pact and can increase after each purchase."));
            }
            game.pact_prices(pact)
        }
        CardKind::Trade(race) => {
            if !game.diplomacy.discovered.contains(race) {
                reason = Some(E::TradeLocked);
            }
            notes.push("Prices are per trade. x25 / x100 request that exact quantity; percentage buttons use current affordability.".to_owned());
            if let Some(nation) = race
                .embassy_nation()
                .filter(|nation| game.embassy_available(*nation))
            {
                let shortages = resource_requirements(game, &game.embassy_prices(nation));
                if !shortages.is_empty() {
                    notes.push(format!("Embassy +1:\n{}", shortages.join("\n")));
                }
            }
            game.trade_prices(race)
        }
        CardKind::Transform(transform) => {
            if !game.transform_available(transform) {
                reason = Some(E::ReligionLocked);
            }
            let (resource, _, amount) = transform.resources();
            vec![Price { resource, amount }]
        }
        CardKind::Tears => {
            if game.amount(Resource::Sorrow) >= game.capacity(Resource::Sorrow).unwrap_or(0.0) {
                notes.push("Sorrow storage is full. Increase its capacity or spend Sorrow before refining Tears.".to_owned());
            }
            vec![Price {
                resource: Resource::Tears,
                amount: 10000.0,
            }]
        }
        CardKind::Hunt => {
            if !game.hunting_unlocked() {
                reason = Some(E::HuntingLocked);
            }
            notes.push("Prices are per hunting squad. Requested squads are capped by current affordability.".to_owned());
            vec![Price {
                resource: Resource::Manpower,
                amount: game.hunt_cost(),
            }]
        }
        CardKind::Festival => {
            if !game.research.researched.contains(Tech::Drama) {
                reason = Some(E::FestivalLocked);
            }
            notes.push("Prices are for x1 festival. x10 and x100 spend that multiple; Action batch does not affect festivals.".to_owned());
            game.festival_prices(1).to_vec()
        }
        CardKind::Job(job) => {
            if !game.job_unlocked(job) {
                notes.push(E::JobLocked.to_string());
            }
            if game.free_kittens() == 0 {
                notes.push(format!("Assign +1: {}", E::NoFreeKittens));
            }
            if game.workers(job) >= game.job_limit(job) {
                notes.push(format!("Assign +1: {}", E::JobLimit));
            }
            if game.workers(job) == 0 {
                notes.push(format!("Remove -1: {}", E::NoWorkers));
            }
            Vec::new()
        }
        CardKind::Elders => vec![Price {
            resource: Resource::Necrocorn,
            amount: 1.0,
        }],
        CardKind::Action {
            action, ref prices, ..
        } => {
            match action {
                Action::FixCryochambers(BuildAmount::Count(count)) => {
                    notes.push(format!("Action batch requests up to {count} repairs. Prices are per chamber; repairs stop when resources or used chambers run out."));
                    if !game.upgrade(Upgrade::Chronoforge)
                        || game.item_count(VoidUpgrade::UsedCryochambers) <= 0
                    {
                        reason = Some(E::ItemLocked);
                    } else if game.items.void_space[VoidUpgrade::UsedCryochambers as usize].active
                        == 0
                    {
                        reason = Some(E::ItemLimit);
                    }
                }
                Action::ShatterUsingHeat(count) => {
                    let heat =
                        game.items.chronoforge[ChronoforgeUpgrade::BlastFurnace as usize].heat;
                    let missing = (count as f64 * 100.0 - heat).max(0.0);
                    if missing > 0.0 {
                        notes.push(format!("Missing {} Chrono Furnace heat.", number(missing)));
                    }
                }
                Action::CrashBlackcoin if game.blackcoin_price() <= 550.0 => {
                    notes.push("Blackcoin price must exceed 550 before another crash.".to_owned())
                }
                Action::Transcend if !game.transcendence_price().is_finite() => {
                    reason = Some(E::InsufficientEpiphany)
                }
                _ => {}
            }
            prices.clone()
        }
        _ => Vec::new(),
    };
    if let Some(reason) = reason.filter(|reason| *reason != E::InsufficientResources) {
        let message = reason.to_string();
        if !notes.contains(&message) {
            notes.push(message);
        }
    }
    notes.extend(resource_requirements(game, &prices));
    if notes.is_empty() {
        std::borrow::Cow::Borrowed(&entry.details)
    } else {
        std::borrow::Cow::Owned(format!(
            "{}\n\nCurrent requirements:\n{}",
            entry.details,
            notes.join("\n")
        ))
    }
}

fn resource_requirements(game: &Game, prices: &[Price]) -> Vec<String> {
    prices
        .iter()
        .filter_map(|price| {
            if !price.amount.is_finite() || price.amount < 0.0 {
                return Some(format!(
                    "No finite non-negative {} price is available for this operation.",
                    price.resource.label()
                ));
            }
            let available = game.amount(price.resource);
            if available >= price.amount {
                return None;
            }
            let mut text = format!(
                "Missing {} {} (have {}; need {}).",
                resource_number(price.amount - available),
                price.resource.label(),
                resource_number(available),
                resource_number(price.amount)
            );
            if let Some(capacity) = game
                .capacity(price.resource)
                .filter(|capacity| *capacity < price.amount)
            {
                text.push_str(&format!(
                    " Storage capacity {} is below the required {}.",
                    resource_number(capacity),
                    resource_number(price.amount)
                ));
            }
            Some(text)
        })
        .collect()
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
    header(
        ui,
        &entry.title,
        &condition_details(game, 1, entry),
        status,
        None,
        |_| {},
    );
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
        costs(ui, game, &prices);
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
    let quantity = game.religious_upgrade_all_quantity(upgrade);
    let sellable = if let kitten_core::ReligiousUpgrade::Sun(id) = upgrade {
        if game.religion.repeatable.contains(id) {
            count.saturating_sub(1).max(0) as u64
        } else {
            0
        }
    } else {
        0
    };
    let queued = game.queue_quantity(QueueTarget::Purchase(upgrade.purchase()), QueueAmount::Fill);
    let right_width =
        quantity_group_width(ui, "Sell", sellable).max(quantity_group_width(ui, "Queue", queued));
    header(
        ui,
        &entry.title,
        &condition_details(game, 1, entry),
        &count.to_string(),
        None,
        |_| {},
    );
    split_row(ui, right_width, |left, right| {
        add_quantity(
            left,
            commands,
            "+1",
            &format!("Purchase 1 {}", entry.title),
            quantity > 0,
            Action::BuyReligious {
                upgrade,
                amount: BuildAmount::Count(1),
            },
        );
        if repeatable {
            add_quantity(
                left,
                commands,
                &format!("+{quantity}"),
                &format!("Purchase all {quantity} {}", entry.title),
                quantity > 0,
                Action::BuyReligious {
                    upgrade,
                    amount: BuildAmount::All,
                },
            );
        }
        if let kitten_core::ReligiousUpgrade::Sun(id) = upgrade {
            add_quantity(
                right,
                commands,
                &sellable.to_string(),
                &format!("Sell all {sellable} {}", entry.title),
                sellable > 0,
                Action::SellReligious {
                    upgrade: id,
                    amount: SaleAmount::All,
                },
            );
            add_quantity(
                right,
                commands,
                "1",
                &format!("Sell 1 {}", entry.title),
                sellable > 0,
                Action::SellReligious {
                    upgrade: id,
                    amount: SaleAmount::Count(1),
                },
            );
            right.label(RichText::new("Sell").size(12.0));
        }
    });
    split_row(ui, right_width, |left, right| {
        costs(left, game, &prices);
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
    header(
        ui,
        &entry.title,
        &condition_details(game, 1, entry),
        &status,
        None,
        |ui| {
            controls(ui, "Controls", |ui| {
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
        },
    );
    let prices = game.trade_prices(race);
    ui.horizontal_wrapped(|ui| {
        for (label, amount) in [
            ("x1", TradeAmount::Count(1)),
            ("x25", TradeAmount::Count(25)),
            ("x100", TradeAmount::Count(100)),
            ("20%", TradeAmount::Fifth),
            ("50%", TradeAmount::Half),
            ("", TradeAmount::All),
        ] {
            let count = game.trade_quantity(race, amount);
            let label = if matches!(amount, TradeAmount::All) {
                number(count)
            } else {
                label.to_owned()
            };
            let ready = count > 0.0
                && prices
                    .iter()
                    .all(|price| game.amount(price.resource) >= price.amount * count);
            add(ui, commands, &label, ready, Action::Trade { race, amount });
        }
    });
    costs(ui, game, &prices);
    if let Some(nation) = race
        .embassy_nation()
        .filter(|nation| game.embassy_available(*nation))
    {
        let prices = game.embassy_prices(nation);
        let quantity = game.embassy_all_quantity(nation);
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
                &format!("+{quantity}"),
                quantity > 0,
                Action::BuildEmbassy {
                    nation,
                    amount: BuildAmount::All,
                },
            );
            queue_buttons(right, game, QueueTarget::Embassy(nation), commands);
        });
        costs(ui, game, &prices);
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
        &condition_details(game, 1, entry),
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
    let mut font = egui::TextStyle::Body.resolve(ui.style());
    font.family = egui::FontFamily::Name("Strong".into());
    let width = if status.is_empty() {
        0.0
    } else {
        ui.painter()
            .layout_no_wrap(status.to_owned(), font, ui.visuals().text_color())
            .size()
            .x
            .min(ui.available_width() * 0.5)
    };
    header_with_status(ui, title, details, width, emblem, extras, |right| {
        if !status.is_empty() {
            right.add(egui::Label::new(icons::strong(status)).wrap());
        }
    });
}

fn header_with_status(
    ui: &mut egui::Ui,
    title: &str,
    details: &str,
    status_width: f32,
    emblem: Option<icons::Emblem>,
    extras: impl FnOnce(&mut egui::Ui),
    status: impl FnOnce(&mut egui::Ui),
) {
    split_row(ui, status_width, |left, right| {
        left.set_row_height(24.0);
        right.set_height(24.0);
        if let Some(emblem) = emblem {
            icons::show(left, emblem);
        }
        left.add(egui::Label::new(icons::strong(title)).wrap());
        information(left, details);
        extras(left);
        status(right);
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

fn controls(
    ui: &mut egui::Ui,
    label: &str,
    contents: impl FnOnce(&mut egui::Ui),
) -> egui::Response {
    let (response, _) = egui::containers::menu::MenuButton::from_button(
        Button::new("⚙").min_size(egui::vec2(24.0, 24.0)),
    )
    .ui(ui, contents);
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), label)
    });
    response.on_hover_text(label)
}

fn add(ui: &mut egui::Ui, commands: &mut Vec<Command>, label: &str, enabled: bool, action: Action) {
    add_described(ui, commands, label, label, enabled, action, false);
}

fn add_quantity(
    ui: &mut egui::Ui,
    commands: &mut Vec<Command>,
    label: &str,
    description: &str,
    enabled: bool,
    action: Action,
) {
    add_described(ui, commands, label, description, enabled, action, true);
}

fn quantity_group_width(ui: &egui::Ui, label: &str, count: u64) -> f32 {
    let text_width = |text: String| {
        ui.painter()
            .layout_no_wrap(
                text,
                egui::FontId::monospace(12.0),
                ui.visuals().text_color(),
            )
            .size()
            .x
    };
    text_width(label.to_owned())
        + text_width("1".to_owned())
        + text_width(count.to_string())
        + ui.spacing().button_padding.x * 4.0
        + ui.spacing().item_spacing.x * 2.0
}

fn add_described(
    ui: &mut egui::Ui,
    commands: &mut Vec<Command>,
    label: &str,
    description: &str,
    enabled: bool,
    action: Action,
    quantity: bool,
) {
    let primary = matches!(
        action,
        Action::Gather
            | Action::Research(_)
            | Action::Purchase(_)
            | Action::Assign(_)
            | Action::ApplyLoadout(_)
            | Action::LaunchMission(_)
            | Action::Craft(_, 1)
            | Action::BuildBatch {
                amount: BuildAmount::Count(1),
                ..
            }
            | Action::BuildSpace {
                amount: BuildAmount::Count(1),
                ..
            }
            | Action::BuildTime {
                amount: BuildAmount::Count(1),
                ..
            }
            | Action::BuyReligious {
                amount: BuildAmount::Count(1),
                ..
            }
    );
    let palette = crate::theme::palette(ui);
    let text = if quantity {
        RichText::new(label).size(12.0)
    } else {
        RichText::new(label)
    };
    let button = if primary {
        Button::new(text.color(palette.on_primary))
            .fill(palette.primary)
            .stroke(egui::Stroke::new(1.0_f32, palette.primary))
    } else {
        Button::new(text)
    };
    let response = ui
        .push_id(format!("{action:?}"), |ui| ui.add_enabled(enabled, button))
        .inner;
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, response.enabled(), description)
    });
    if response.has_focus() {
        ui.painter().rect_stroke(
            response.rect.expand(2.0),
            0,
            egui::Stroke::new(2.0_f32, palette.warning),
            egui::StrokeKind::Outside,
        );
    }
    crate::theme::button_edges(ui, &response, primary);
    if response.clicked() {
        commands.push(Command::Action(action));
        ui.close_kind(egui::UiKind::Menu);
    }
}

fn costs(ui: &mut egui::Ui, game: &Game, prices: &[Price]) {
    if prices.is_empty() {
        return;
    }
    ui.columns(prices.len(), |columns| {
        for (ui, price) in columns.iter_mut().zip(prices) {
            let width = ui.available_width();
            let color = icons::resource(price.resource).color;
            let label = format!(
                "{} {}",
                price.resource.label(),
                resource_number(price.amount)
            );
            let available = game.amount(price.resource);
            let progress = if price.amount > 0.0 {
                (available / price.amount).clamp(0.0, 1.0) as f32
            } else {
                1.0
            };
            let text = ui.painter().layout(
                label.clone(),
                egui::TextStyle::Body.resolve(ui.style()),
                color,
                (width - 8.0).max(1.0),
            );
            let (rect, response) = ui
                .allocate_exact_size(egui::vec2(width, text.size().y + 4.0), egui::Sense::hover());
            response.widget_info(|| {
                egui::WidgetInfo::labeled(
                    egui::WidgetType::ProgressIndicator,
                    ui.is_enabled(),
                    format!(
                        "{label}; available {}; {:.0}%",
                        resource_number(available),
                        progress * 100.0
                    ),
                )
            });
            ui.painter()
                .rect_filled(rect, 0, crate::theme::palette(ui).background);
            ui.painter().rect_filled(
                egui::Rect::from_min_size(rect.min, egui::vec2(width * progress, rect.height())),
                0,
                egui::Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 48),
            );
            ui.painter()
                .galley(rect.min + egui::vec2(4.0, 2.0), text, color);
        }
    });
}

fn queue_buttons(ui: &mut egui::Ui, game: &Game, target: QueueTarget, commands: &mut Vec<Command>) {
    if !game.queue_options().contains(&target) {
        return;
    }
    let remaining = game.queue_quantity(target, QueueAmount::Fill);
    let enabled = remaining > 0;
    let title = target.label(game);
    if ui.layout().main_dir() == egui::Direction::RightToLeft {
        add_quantity(
            ui,
            commands,
            &remaining.to_string(),
            &format!("Fill queue with {remaining} {title}"),
            enabled,
            Action::Enqueue {
                target,
                amount: QueueAmount::Fill,
            },
        );
        add_quantity(
            ui,
            commands,
            "1",
            &format!("Queue 1 {title}"),
            enabled,
            Action::Enqueue {
                target,
                amount: QueueAmount::Count(1),
            },
        );
        ui.label(RichText::new("Queue").size(12.0));
    } else {
        ui.label(RichText::new("Queue").size(12.0));
        add_quantity(
            ui,
            commands,
            "1",
            &format!("Queue 1 {title}"),
            enabled,
            Action::Enqueue {
                target,
                amount: QueueAmount::Count(1),
            },
        );
        add_quantity(
            ui,
            commands,
            &remaining.to_string(),
            &format!("Fill queue with {remaining} {title}"),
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
    fn controls_have_a_24_point_target_and_keep_click_menu_behavior() {
        let ctx = egui::Context::default();
        icons::configure_fonts(&ctx);
        let draw = |events| {
            let mut response = None;
            let mut open = false;
            let _ = ctx.run(
                egui::RawInput {
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        response = Some(controls(ui, "Building controls", |_| {
                            open = true;
                        }));
                    });
                },
            );
            (response.unwrap(), open)
        };
        let (response, open) = draw(Vec::new());
        assert!(!open);
        assert!(response.rect.width() >= 24.0 && response.rect.height() >= 24.0);
        let pos = response.rect.center();
        let mut events = vec![egui::Event::PointerMoved(pos)];
        events.extend([true, false].map(|pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        }));
        draw(vec![egui::Event::PointerMoved(pos)]);
        assert!(draw(events).1);
    }

    #[test]
    fn requirements_distinguish_missing_stock_storage_and_native_gates() {
        let mut game = Game::default();
        game.resources[Resource::Wood].amount = 20.0;
        game.resources[Resource::Wood].capacity = Some(30.0);
        let prices = [Price {
            resource: Resource::Wood,
            amount: 100.0,
        }];
        let before = game.clone();
        let requirements = resource_requirements(&game, &prices).join("\n");
        assert!(requirements.contains("Missing 80.00 wood"));
        assert!(requirements.contains("Storage capacity 30.00"));
        assert_eq!(game, before);
        game.resources[Resource::Wood].amount = 120.0;
        assert!(resource_requirements(&game, &prices).is_empty());
        assert!(
            resource_requirements(
                &game,
                &[Price {
                    resource: Resource::Wood,
                    amount: 0.0
                }]
            )
            .is_empty()
        );
        assert!(
            resource_requirements(
                &game,
                &[Price {
                    resource: Resource::Wood,
                    amount: f64::INFINITY
                }]
            )[0]
            .contains("No finite")
        );

        let entry = Entry {
            title: "Library".to_owned(),
            details: "Science storage".to_owned(),
            kind: CardKind::Building(BuildingTarget::Bonfire(Building::Library)),
        };
        assert!(condition_details(&game, 1, &entry).contains("This building is locked."));
        game.buildings[Building::Library].unlocked = true;
        game.resources[Resource::Wood].amount = 1e9;
        assert!(!condition_details(&game, 1, &entry).contains("This building is locked."));
        assert!(!condition_details(&game, 1, &entry).contains("Storage capacity"));
    }

    #[test]
    fn requirements_keep_batch_and_completed_research_semantics_explicit() {
        let mut game = Game::default();
        let pact = Entry {
            title: "Pact".to_owned(),
            details: "A religious Pact".to_owned(),
            kind: CardKind::Pact(Pact::PactOfCleansing),
        };
        let before = game.clone();
        let details = condition_details(&game, 10, &pact);
        assert!(details.contains("up to 10 Pacts"));
        assert!(details.contains("Prices are per Pact"));
        assert_eq!(game, before);
        let repair = Entry {
            title: "Fix cryochambers".to_owned(),
            details: "Repair used chambers".to_owned(),
            kind: CardKind::Action {
                action: Action::FixCryochambers(BuildAmount::Count(10)),
                ready: false,
                prices: game.fix_cryochamber_prices().to_vec(),
            },
        };
        let details = condition_details(&game, 1, &repair);
        assert!(details.contains("up to 10 repairs"));
        assert!(details.contains("This item is locked."));
        let research = Entry {
            title: "Calendar".to_owned(),
            details: "Track seasons".to_owned(),
            kind: CardKind::Research(kitten_core::Tech::Calendar),
        };
        game.research.researched.insert(kitten_core::Tech::Calendar);
        assert_eq!(condition_details(&game, 10, &research), research.details);
    }

    #[test]
    fn information_icon_lines_up_with_adjacent_title() {
        let ctx = egui::Context::default();
        icons::configure_fonts(&ctx);
        for theme in crate::theme::Theme::ALL {
            crate::theme::configure(&ctx, theme);
            for (width, scale) in [(252.0, 1.0), (420.0, 1.0), (252.0, 2.0), (420.0, 2.0)] {
                ctx.set_pixels_per_point(scale);
                let output = ctx.run(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(width, 200.0),
                        )),
                        ..Default::default()
                    },
                    |ctx| {
                        egui::CentralPanel::default().show(ctx, |ui| {
                            header(
                                ui,
                                "Catnip Field",
                                "Grow catnip",
                                "48",
                                Some(icons::resource(Resource::Catnip)),
                                |_| {},
                            );
                        });
                    },
                );
                let ink_bounds = |label: &str| {
                    output
                        .shapes
                        .iter()
                        .find_map(|shape| {
                            if let egui::epaint::Shape::Text(text) = &shape.shape
                                && text.galley.job.text == label
                            {
                                Some(text.galley.mesh_bounds.translate(text.pos.to_vec2()))
                            } else {
                                None
                            }
                        })
                        .unwrap_or_else(|| panic!("{label} missing in {theme:?}"))
                };
                let title = ink_bounds("Catnip Field");
                let info = ink_bounds("ⓘ");
                let baseline = |label: &str| {
                    output
                        .shapes
                        .iter()
                        .find_map(|shape| {
                            if let egui::epaint::Shape::Text(text) = &shape.shape
                                && text.galley.job.text == label
                            {
                                let row = &text.galley.rows[0];
                                Some(text.pos.y + row.pos.y + row.glyphs[0].pos.y)
                            } else {
                                None
                            }
                        })
                        .unwrap()
                };
                assert!(
                    (baseline("Catnip Field") - baseline("48")).abs() <= 1.0,
                    "{theme:?}: title and quantity baselines"
                );
                assert!(
                    (title.center().y - info.center().y).abs() <= 1.0,
                    "{theme:?} at {width}: title {title:?}, info {info:?}"
                );
            }
        }
    }

    #[test]
    fn cost_backgrounds_share_width_and_track_each_resource_independently() {
        let ctx = egui::Context::default();
        icons::configure_fonts(&ctx);
        let prices = [
            Price {
                resource: Resource::Wood,
                amount: 100.0,
            },
            Price {
                resource: Resource::Minerals,
                amount: 200.0,
            },
            Price {
                resource: Resource::Science,
                amount: 0.0,
            },
        ];
        let mut game = Game::default();
        game.resources[Resource::Minerals].amount = 300.0;
        for selected in crate::theme::Theme::ALL {
            crate::theme::configure(&ctx, selected);
            for width in [96.0, 280.0] {
                for owned in [0.0, 25.0, 100.0, 150.0] {
                    game.resources[Resource::Wood].amount = owned;
                    let output = ctx.run(
                        egui::RawInput {
                            screen_rect: Some(egui::Rect::from_min_size(
                                egui::Pos2::ZERO,
                                egui::vec2(width + 16.0, 1200.0),
                            )),
                            ..Default::default()
                        },
                        |ctx| {
                            egui::CentralPanel::default().show(ctx, |ui| {
                                ui.set_width(width);
                                costs(ui, &game, &prices);
                            });
                        },
                    );
                    let rectangles = |color| {
                        output
                            .shapes
                            .iter()
                            .filter_map(move |shape| {
                                if let egui::epaint::Shape::Rect(rect) = &shape.shape
                                    && rect.fill == color
                                {
                                    Some(rect.rect)
                                } else {
                                    None
                                }
                            })
                            .collect::<Vec<_>>()
                    };
                    let tracks = rectangles(selected.palette().background);
                    assert_eq!(tracks.len(), prices.len());
                    for track in &tracks {
                        assert!((track.width() - tracks[0].width()).abs() < 0.1);
                        assert!((track.top() - tracks[0].top()).abs() < 0.1);
                        assert!(track.width() > 0.0);
                    }
                    assert!(
                        (tracks.last().unwrap().right() - tracks[0].left() - width).abs() <= 1.0,
                        "{selected:?}, width {width}: {tracks:?}"
                    );
                    for (index, progress) in [(owned / 100.0).min(1.0) as f32, 1.0, 1.0]
                        .into_iter()
                        .enumerate()
                    {
                        let color = icons::resource(prices[index].resource).color;
                        let fills = rectangles(egui::Color32::from_rgba_unmultiplied(
                            color.r(),
                            color.g(),
                            color.b(),
                            48,
                        ));
                        assert_eq!(fills.len(), 1);
                        assert!((fills[0].width() - tracks[index].width() * progress).abs() < 0.1);
                    }
                }
            }
        }
    }

    #[test]
    fn building_rows_keep_quantities_sales_and_queue_on_the_right() {
        let ctx = egui::Context::default();
        crate::theme::configure(&ctx, crate::theme::Theme::default());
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
        for (selected, width) in crate::theme::Theme::ALL
            .into_iter()
            .flat_map(|selected| [252.0, 290.0, 420.0].map(move |width| (selected, width)))
        {
            crate::theme::configure(&ctx, selected);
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
                            crate::theme::card(ui, selected.palette().accent).show(ui, |ui| {
                                bounds = ui.max_rect();
                                ui.set_min_width(ui.available_width());
                                show(ui, &game, 10, &entry, &mut Vec::new());
                            });
                        });
                    },
                ));
            }
            let output = output.unwrap();
            let text_rects = |label: &str| {
                output
                    .shapes
                    .iter()
                    .filter_map(|shape| {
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
                    .collect::<Vec<_>>()
            };
            let quantity = text_rects("11")[0];
            let buy = text_rects(&format!(
                "+{}",
                game.building_all_quantity(Building::Library)
            ))[0];
            let ones = text_rects("1");
            let sell = ones[0];
            let sell_all = text_rects("11")[1];
            let queue = ones[1];
            let queue_all = text_rects("30")[0];
            let sell_label = text_rects("Sell")[0];
            let queue_label = text_rects("Queue")[0];
            assert!(quantity.left() > text_rects("Library")[0].right());
            assert!(
                buy.right() < sell_label.left(),
                "buttons overlap at {width}"
            );
            assert!(sell_label.right() < sell.left() && sell.right() < sell_all.left());
            assert!(queue_label.right() < queue.left() && queue.right() < queue_all.left());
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

    #[test]
    fn repeated_numeric_labels_keep_sale_and_queue_actions_distinct() {
        let ctx = egui::Context::default();
        icons::configure_fonts(&ctx);
        let mut game = Game::default();
        game.buildings[Building::Library].unlocked = true;
        game.buildings[Building::Library].count = 1;
        game.buildings[Building::Library].active = 1;
        game.queue.sources.insert(QueueSource::Buildings);
        game.queue.capacity = 1;
        let entry = Entry {
            title: "Library".into(),
            details: String::new(),
            kind: CardKind::Building(BuildingTarget::Bonfire(Building::Library)),
        };
        let mut commands = Vec::new();
        let draw = |commands: &mut Vec<Command>, events| {
            ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(420.0, 700.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        show(ui, &game, 1, &entry, commands);
                    });
                },
            )
        };
        draw(&mut commands, Vec::new());
        let output = draw(&mut commands, Vec::new());
        let mut ones = output
            .shapes
            .iter()
            .filter_map(|shape| {
                if let egui::Shape::Text(text) = &shape.shape
                    && text.galley.text() == "1"
                {
                    Some(egui::Rect::from_min_size(text.pos, text.galley.size()))
                } else {
                    None
                }
            })
            .collect::<Vec<_>>();
        ones.sort_by(|left, right| {
            left.top()
                .total_cmp(&right.top())
                .then_with(|| left.left().total_cmp(&right.left()))
        });
        assert_eq!(ones.len(), 5);
        for (index, expected) in [
            (1, "sale-one"),
            (2, "sale-all"),
            (3, "queue-one"),
            (4, "queue-fill"),
        ] {
            let pos = ones[index].center();
            draw(&mut commands, vec![egui::Event::PointerMoved(pos)]);
            draw(
                &mut commands,
                [true, false]
                    .map(|pressed| egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: egui::Modifiers::NONE,
                    })
                    .to_vec(),
            );
            let valid = matches!(
                (expected, commands.as_slice()),
                (
                    "sale-one",
                    [Command::Action(Action::SellBatch {
                        building: Building::Library,
                        amount: SaleAmount::Count(1),
                    }),],
                ) | (
                    "sale-all",
                    [Command::Action(Action::SellBatch {
                        building: Building::Library,
                        amount: SaleAmount::All,
                    }),],
                ) | (
                    "queue-one",
                    [Command::Action(Action::Enqueue {
                        target: QueueTarget::Building(Building::Library),
                        amount: QueueAmount::Count(1),
                    }),],
                ) | (
                    "queue-fill",
                    [Command::Action(Action::Enqueue {
                        target: QueueTarget::Building(Building::Library),
                        amount: QueueAmount::Fill,
                    }),],
                )
            );
            assert!(valid, "{expected} dispatch");
            commands.clear();
        }
    }
}
