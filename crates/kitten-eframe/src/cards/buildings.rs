use super::{
    Command, add, add_quantity, costs, header, quantity_group_width, queue_buttons, split_row,
};
use crate::{icons, model::BuildingTarget, summary};
use eframe::egui;
use kitten_core::{
    Action, ActivationChange, BuildAmount, Game, SaleAmount, TimeUpgrade,
    content::{BuildingStage, Price, Purchase, VoidUpgrade},
    queue::QueueTarget,
};

impl BuildingTarget {
    fn count(self, game: &Game) -> i64 {
        match self {
            Self::Bonfire(id) => i64::from(game.count(id)),
            Self::Space(id) => i64::from(game.item_count(id)),
            Self::Time(id) => game.item_count(id.purchase()),
        }
    }

    pub(super) fn prices(self, game: &Game) -> Vec<Price> {
        match self {
            Self::Bonfire(id) => game.building_prices(id),
            Self::Space(id) => game.space_building_prices(id),
            Self::Time(id) => game.time_upgrade_prices(id),
        }
    }

    fn purchase(self, amount: BuildAmount) -> Option<Action> {
        match self {
            Self::Bonfire(building) => Some(Action::BuildBatch { building, amount }),
            Self::Space(building) => Some(Action::BuildSpace { building, amount }),
            Self::Time(TimeUpgrade::VoidSpace(VoidUpgrade::UsedCryochambers)) => None,
            Self::Time(upgrade) => Some(Action::BuildTime { upgrade, amount }),
        }
    }

    fn all_quantity(self, game: &Game) -> u32 {
        match self {
            Self::Bonfire(id) => game.building_all_quantity(id),
            Self::Space(id) => game.space_building_all_quantity(id),
            Self::Time(id) => game.time_upgrade_all_quantity(id),
        }
    }

    pub(super) fn purchase_check(self, game: &Game) -> Result<(), kitten_core::ActionError> {
        match self {
            Self::Bonfire(id) => game.building_purchase_check(id),
            Self::Space(id) => game.space_building_purchase_check(id),
            Self::Time(id) => game.time_upgrade_purchase_check(id),
        }
    }

    fn sale(self, amount: SaleAmount) -> Option<Action> {
        match self {
            Self::Bonfire(building) => Some(Action::SellBatch { building, amount }),
            Self::Space(building) => Some(Action::SellSpace { building, amount }),
            Self::Time(_) => None,
        }
    }

    fn queue_target(self) -> QueueTarget {
        match self {
            Self::Bonfire(id) => QueueTarget::Building(id),
            Self::Space(id) => QueueTarget::Purchase(Purchase::Space(id)),
            Self::Time(id) => QueueTarget::Purchase(id.purchase()),
        }
    }

    fn has_controls(self, game: &Game) -> bool {
        match self {
            Self::Bonfire(id) => {
                let state = &game.buildings[id];
                game.building_togglable(id)
                    || game.building_on_off_togglable(id)
                    || state.automation.is_some()
                    || [BuildingStage::Base, BuildingStage::Upgraded]
                        .into_iter()
                        .any(|stage| {
                            id.definition().stages.get(stage.index()).is_some()
                                && stage != state.stage
                        })
            }
            Self::Space(id) => game.space_building_togglable(id),
            Self::Time(id) => {
                game.time_upgrade_togglable(id)
                    || matches!(id, TimeUpgrade::Chronoforge(id) if game.items.chronoforge[id as usize].automation.is_some())
            }
        }
    }
}

pub(super) fn show(
    ui: &mut egui::Ui,
    game: &Game,
    target: BuildingTarget,
    title: &str,
    details: &str,
    commands: &mut Vec<Command>,
) {
    let count = target.count(game);
    let summary = summary::building(game, target);
    let details = if summary.is_some() {
        std::borrow::Cow::Owned(format!("{details}\n\n{}", summary::BUILDING_SCOPE))
    } else {
        std::borrow::Cow::Borrowed(details)
    };
    let emblem = match target {
        BuildingTarget::Bonfire(id) => icons::building(id, game.buildings[id].stage),
        BuildingTarget::Space(id) => icons::space(id),
        BuildingTarget::Time(id) => icons::time(id),
    };
    header(
        ui,
        title,
        &details,
        &count.to_string(),
        Some(emblem),
        |ui| {
            if target.has_controls(game) {
                super::controls(ui, "Building controls", |ui| {
                    let before = commands.len();
                    controls(ui, game, target, commands);
                    if commands.len() > before {
                        ui.close();
                    }
                });
            }
        },
    );
    let Some(one) = target.purchase(BuildAmount::Count(1)) else {
        if let Some(summary) = summary {
            ui.weak(egui::RichText::new(summary).small());
        }
        return;
    };
    let ready = target.purchase_check(game).is_ok();
    let all_quantity = target.all_quantity(game);
    let queued = game.queue_quantity(target.queue_target(), kitten_core::queue::QueueAmount::Fill);
    let right_width =
        quantity_group_width(ui, "Queue", queued).max(if target.sale(SaleAmount::All).is_some() {
            quantity_group_width(ui, "Sell", count.max(0) as u64)
        } else {
            0.0
        });
    split_row(ui, right_width, |left, right| {
        add_quantity(
            left,
            commands,
            "+1",
            &format!("Build 1 {title}"),
            ready,
            one,
        );
        if let Some(all) = target.purchase(BuildAmount::All) {
            add_quantity(
                left,
                commands,
                &format!("+{all_quantity}"),
                &format!("Build all {all_quantity} {title}"),
                all_quantity > 0,
                all,
            );
        }
        if let Some(all) = target.sale(SaleAmount::All) {
            add_quantity(
                right,
                commands,
                &count.max(0).to_string(),
                &format!("Sell all {} {title}", count.max(0)),
                count > 0,
                all,
            );
        }
        if let Some(one) = target.sale(SaleAmount::Count(1)) {
            add_quantity(
                right,
                commands,
                "1",
                &format!("Sell 1 {title}"),
                count > 0,
                one,
            );
            right.label(egui::RichText::new("Sell").size(12.0));
        }
    });
    split_row(ui, right_width, |left, right| {
        costs(left, game, &target.prices(game));
        queue_buttons(right, game, target.queue_target(), commands);
    });
    if let Some(summary) = summary {
        ui.weak(egui::RichText::new(summary).small());
    }
}

fn controls(ui: &mut egui::Ui, game: &Game, target: BuildingTarget, commands: &mut Vec<Command>) {
    match target {
        BuildingTarget::Bonfire(building) => {
            let state = &game.buildings[building];
            if game.building_togglable(building) || game.building_on_off_togglable(building) {
                ui.label(format!("Active {} / {}", state.active, state.count));
                add(
                    ui,
                    commands,
                    "Toggle",
                    state.count > 0,
                    Action::Toggle(building),
                );
            }
            if game.building_togglable(building) {
                ui.horizontal(|ui| {
                    for (label, change) in [
                        ("−1", ActivationChange::Decrease(1)),
                        ("+1", ActivationChange::Increase(1)),
                        ("−25", ActivationChange::Decrease(25)),
                        ("+25", ActivationChange::Increase(25)),
                    ] {
                        add(
                            ui,
                            commands,
                            label,
                            true,
                            Action::ChangeBuildingActive { building, change },
                        );
                    }
                });
                ui.horizontal(|ui| {
                    for (label, change) in [
                        ("Disable all", ActivationChange::DisableAll),
                        ("Enable all", ActivationChange::EnableAll),
                    ] {
                        add(
                            ui,
                            commands,
                            label,
                            true,
                            Action::ChangeBuildingActive { building, change },
                        );
                    }
                });
            }
            if let Some(enabled) = state.automation {
                add(
                    ui,
                    commands,
                    if enabled { "Auto: on" } else { "Auto: off" },
                    true,
                    Action::Automate(building),
                );
            }
            for stage in [BuildingStage::Base, BuildingStage::Upgraded] {
                if building.definition().stages.get(stage.index()).is_some() && stage != state.stage
                {
                    add(
                        ui,
                        commands,
                        if stage == BuildingStage::Base {
                            "Downgrade"
                        } else {
                            "Upgrade"
                        },
                        game.stage_change_check(building, stage).is_ok(),
                        Action::SetStage { building, stage },
                    );
                }
            }
        }
        BuildingTarget::Space(building) => {
            let count = game.item_count(building);
            let active = game.item_on(building);
            if game.space_building_togglable(building) {
                ui.label(format!("Active {active} / {count}"));
                add(
                    ui,
                    commands,
                    "Toggle",
                    count > 0,
                    Action::ToggleSpaceBuilding(building),
                );
                ui.horizontal(|ui| {
                    add(
                        ui,
                        commands,
                        "−1",
                        active > 0,
                        Action::ChangeSpaceActive {
                            building,
                            delta: -1,
                        },
                    );
                    add(
                        ui,
                        commands,
                        "+1",
                        active < count,
                        Action::ChangeSpaceActive { building, delta: 1 },
                    );
                });
            }
        }
        BuildingTarget::Time(upgrade) => {
            let count = game.item_count(upgrade.purchase());
            let active = game.item_on(upgrade.purchase());
            if game.time_upgrade_togglable(upgrade) {
                ui.label(format!("Active {active} / {count}"));
                add(
                    ui,
                    commands,
                    "Toggle",
                    count > 0,
                    Action::ToggleTimeUpgrade(upgrade),
                );
                ui.horizontal(|ui| {
                    add(
                        ui,
                        commands,
                        "−1",
                        active > 0,
                        Action::ChangeTimeActive { upgrade, delta: -1 },
                    );
                    add(
                        ui,
                        commands,
                        "+1",
                        active < count,
                        Action::ChangeTimeActive { upgrade, delta: 1 },
                    );
                });
            }
            if let TimeUpgrade::Chronoforge(id) = upgrade
                && let Some(enabled) = game.items.chronoforge[id as usize].automation
            {
                add(
                    ui,
                    commands,
                    if enabled { "Auto: on" } else { "Auto: off" },
                    true,
                    Action::AutomateTimeUpgrade(id),
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kitten_core::content::{Building, ChronoforgeUpgrade, SpaceBuilding};

    #[test]
    fn building_card_actions_keep_their_explicit_quantities_and_domain() {
        let bonfire = BuildingTarget::Bonfire(Building::Library);
        assert!(matches!(
            bonfire.purchase(BuildAmount::Count(1)),
            Some(Action::BuildBatch {
                building: Building::Library,
                amount: BuildAmount::Count(1)
            })
        ));
        assert!(matches!(
            bonfire.sale(SaleAmount::Count(1)),
            Some(Action::SellBatch {
                building: Building::Library,
                amount: SaleAmount::Count(1)
            })
        ));
        assert_eq!(
            bonfire.queue_target(),
            QueueTarget::Building(Building::Library)
        );
        let space = BuildingTarget::Space(SpaceBuilding::MoonBase);
        assert!(matches!(
            space.purchase(BuildAmount::All),
            Some(Action::BuildSpace {
                building: SpaceBuilding::MoonBase,
                amount: BuildAmount::All
            })
        ));
        assert!(matches!(
            space.sale(SaleAmount::All),
            Some(Action::SellSpace {
                building: SpaceBuilding::MoonBase,
                amount: SaleAmount::All
            })
        ));
        assert_eq!(
            space.queue_target(),
            QueueTarget::Purchase(Purchase::Space(SpaceBuilding::MoonBase))
        );
        let time = BuildingTarget::Time(TimeUpgrade::Chronoforge(ChronoforgeUpgrade::BlastFurnace));
        assert!(matches!(
            time.purchase(BuildAmount::Count(1)),
            Some(Action::BuildTime {
                amount: BuildAmount::Count(1),
                ..
            })
        ));
        assert!(time.sale(SaleAmount::Count(1)).is_none());
        let used = BuildingTarget::Time(TimeUpgrade::VoidSpace(VoidUpgrade::UsedCryochambers));
        assert!(used.purchase(BuildAmount::Count(1)).is_none());
        assert!(used.purchase(BuildAmount::All).is_none());
    }

    #[test]
    fn controls_follow_the_buildings_actual_capabilities_and_signed_counts() {
        let mut game = Game::default();
        assert!(!BuildingTarget::Bonfire(Building::Field).has_controls(&game));
        assert!(BuildingTarget::Bonfire(Building::Library).has_controls(&game));
        assert!(BuildingTarget::Bonfire(Building::Steamworks).has_controls(&game));
        let id = VoidUpgrade::UsedCryochambers;
        game.items.void_space[id as usize].count = -2;
        assert_eq!(
            BuildingTarget::Time(TimeUpgrade::VoidSpace(id)).count(&game),
            -2
        );
    }
}
