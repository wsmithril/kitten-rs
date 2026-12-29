use crate::model::number;
use kitten_core::{
    Action, BuildAmount, CraftAmount, Game, Resource, SaleAmount, content::VoidUpgrade,
};

pub fn bulk_details(game: &Game, action: Action) -> Option<String> {
    let before_count = count(game, action);
    let craft_operations = match action {
        Action::CraftBatch {
            craft,
            amount: CraftAmount::All,
        } => Some(game.craft_quantity(craft, CraftAmount::All)),
        _ => None,
    };
    if before_count.is_none() && craft_operations.is_none() {
        return None;
    }
    let sale_quantity = match action {
        Action::SellBatch { .. } | Action::SellSpace { .. } => before_count,
        Action::SellReligious { .. } => before_count.map(|count| (count - 1).max(0)),
        _ => None,
    };
    // shortcut: large native sales iterate each unit; add a core aggregate refund query if needed.
    if let Some(quantity) = sale_quantity.filter(|count| *count > 10_000) {
        return Some(format!(
            "Quantity: {quantity}\nInventory preview unavailable for sales above 10,000 units.\n{}",
            SNAPSHOT
        ));
    }
    let mut projected = game.clone();
    let mut random_used = false;
    let result = projected.execute(action, &mut || {
        random_used = true;
        0.5
    });
    if random_used {
        return Some("Preview unavailable for an operation that uses randomness.".to_owned());
    }
    let mut lines = vec![if let Some(before) = before_count {
        let quantity = (count(&projected, action)? - before).unsigned_abs();
        format!("Quantity: {quantity}")
    } else {
        format!(
            "Craft operations: {}",
            number(if result.is_ok() {
                craft_operations?
            } else {
                0.0
            })
        )
    }];
    if let Err(error) = result {
        lines.push(format!("Current result: {error}"));
    }
    for (decrease, heading) in [
        (true, "Total net inventory decreases:"),
        (
            false,
            "Total net inventory increases (after storage limits):",
        ),
    ] {
        let changes: Vec<_> = Resource::ALL
            .into_iter()
            .filter_map(|resource| {
                let change = if decrease {
                    game.amount(resource) - projected.amount(resource)
                } else {
                    projected.amount(resource) - game.amount(resource)
                };
                (change > 0.0).then(|| format!("  {} {}", resource.label(), number(change)))
            })
            .collect();
        if !changes.is_empty() {
            lines.push(heading.to_owned());
            lines.extend(changes);
        }
    }
    if Resource::ALL
        .into_iter()
        .all(|id| game.amount(id) == projected.amount(id))
    {
        lines.push("No inventory change.".to_owned());
    }
    lines.push("Totals show how inventory changes, including storage limits.".to_owned());
    lines.push(SNAPSHOT.to_owned());
    Some(lines.join("\n"))
}

const SNAPSHOT: &str =
    "Snapshot of current progress. Confirming uses current resources and quantities.";

fn count(game: &Game, action: Action) -> Option<i128> {
    Some(match action {
        Action::BuildBatch {
            building,
            amount: BuildAmount::All,
        }
        | Action::SellBatch {
            building,
            amount: SaleAmount::All,
        } => game.count(building).into(),
        Action::BuildSpace {
            building,
            amount: BuildAmount::All,
        }
        | Action::SellSpace {
            building,
            amount: SaleAmount::All,
        } => game.item_count(building).into(),
        Action::BuildTime {
            upgrade,
            amount: BuildAmount::All,
        } => game.item_count(upgrade.purchase()).into(),
        Action::BuyReligious {
            upgrade,
            amount: BuildAmount::All,
        } => game.item_count(upgrade.purchase()).into(),
        Action::SellReligious {
            upgrade,
            amount: SaleAmount::All,
        } => game.item_count(upgrade).into(),
        Action::BuildEmbassy {
            nation,
            amount: BuildAmount::All,
        } => game.diplomacy.embassy_level(nation).into(),
        Action::FixCryochambers(BuildAmount::All) => {
            game.item_count(VoidUpgrade::Cryochambers).into()
        }
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use kitten_core::{
        Building, ReligiousUpgrade,
        content::{Craft, ReligionUpgrade},
    };

    #[test]
    fn purchase_and_sale_previews_follow_native_bulk_prices_without_mutating_progress() {
        let mut game = Game::default();
        game.buildings[Building::Field].unlocked = true;
        game.resources[Resource::Catnip].amount = 100.0;
        let before = game.clone();
        let buy = Action::BuildBatch {
            building: Building::Field,
            amount: BuildAmount::All,
        };
        let preview = bulk_details(&game, buy).unwrap();
        let mut actual = game.clone();
        actual
            .execute(buy, &mut || {
                panic!("Bulk construction must not use random draws")
            })
            .unwrap();
        assert!(preview.contains(&format!("Quantity: {}", actual.count(Building::Field))));
        assert!(preview.contains(&format!(
            "catnip {}",
            number(100.0 - actual.amount(Resource::Catnip))
        )));
        assert!(preview.contains("Total net inventory decreases:"));
        assert_eq!(game, before);

        let sell = Action::SellBatch {
            building: Building::Field,
            amount: SaleAmount::All,
        };
        let owned = actual.count(Building::Field);
        let before = actual.clone();
        let preview = bulk_details(&actual, sell).unwrap();
        let mut sold = actual.clone();
        sold.execute(sell, &mut || panic!("Bulk sales must not use random draws"))
            .unwrap();
        assert!(preview.contains(&format!("Quantity: {owned}")));
        assert!(preview.contains("Total net inventory increases (after storage limits):"));
        assert!(preview.contains(&format!(
            "catnip {}",
            number(sold.amount(Resource::Catnip) - before.amount(Resource::Catnip))
        )));
        assert_eq!(actual, before);
    }

    #[test]
    fn unavailable_and_nonbulk_actions_do_not_change_the_game() {
        let game = Game::default();
        let before = game.clone();
        let preview = bulk_details(
            &game,
            Action::BuildBatch {
                building: Building::Field,
                amount: BuildAmount::All,
            },
        )
        .unwrap();
        assert!(preview.contains("Quantity: 0"));
        assert!(preview.contains("Current result:"));
        assert!(preview.contains("No inventory change."));
        assert!(bulk_details(&game, Action::Hunt(kitten_core::HuntAmount::All)).is_none());
        assert!(bulk_details(&game, Action::Build(Building::Field)).is_none());
        assert_eq!(game, before);
    }

    #[test]
    fn space_time_embassy_and_repair_previews_query_their_own_counts() {
        use kitten_core::{
            EmbassyNation, Tech, TimeUpgrade,
            content::{ChronoforgeUpgrade, SpaceBuilding, Upgrade},
        };
        let mut space = Game::default();
        let building = SpaceBuilding::Sattelite;
        space.research.researched.insert(Tech::Rocketry);
        space.items.space[building as usize].unlocked = true;
        for price in space.space_building_prices(building) {
            space.resources[price.resource].amount = price.amount;
        }
        let before = space.clone();
        let buy = Action::BuildSpace {
            building,
            amount: BuildAmount::All,
        };
        assert!(bulk_details(&space, buy).unwrap().contains("Quantity: 1"));
        assert_eq!(space, before);
        space
            .execute(buy, &mut || {
                panic!("Space construction must not use random draws")
            })
            .unwrap();
        assert_eq!(space.item_count(building), 1);
        assert!(
            bulk_details(
                &space,
                Action::SellSpace {
                    building,
                    amount: SaleAmount::All
                }
            )
            .unwrap()
            .contains("Quantity: 1")
        );

        let mut time = Game::default();
        let id = ChronoforgeUpgrade::TemporalBattery;
        let upgrade = TimeUpgrade::Chronoforge(id);
        time.items.upgrades.researched.insert(Upgrade::Chronoforge);
        time.items.chronoforge[id as usize].unlocked = true;
        for price in time.time_upgrade_prices(upgrade) {
            time.resources[price.resource].amount = price.amount;
        }
        let before = time.clone();
        let buy = Action::BuildTime {
            upgrade,
            amount: BuildAmount::All,
        };
        assert!(bulk_details(&time, buy).unwrap().contains("Quantity: 1"));
        assert_eq!(time, before);
        time.execute(buy, &mut || {
            panic!("Time construction must not use random draws")
        })
        .unwrap();
        assert_eq!(time.item_count(id), 1);

        let mut embassy = Game::default();
        let nation = EmbassyNation::Lizards;
        embassy.research.researched.insert(Tech::Writing);
        embassy.diplomacy.discovered.insert(nation.race());
        for price in embassy.embassy_prices(nation) {
            embassy.resources[price.resource].amount = price.amount;
        }
        let before = embassy.clone();
        let buy = Action::BuildEmbassy {
            nation,
            amount: BuildAmount::All,
        };
        assert!(bulk_details(&embassy, buy).unwrap().contains("Quantity: 1"));
        assert_eq!(embassy, before);
        embassy
            .execute(buy, &mut || {
                panic!("Embassy construction must not use random draws")
            })
            .unwrap();
        assert_eq!(embassy.diplomacy.embassy_level(nation), 1);

        let mut repair = Game::default();
        repair
            .items
            .upgrades
            .researched
            .insert(Upgrade::Chronoforge);
        repair.items.void_space[VoidUpgrade::UsedCryochambers as usize].count = 3;
        repair.items.void_space[VoidUpgrade::UsedCryochambers as usize].active = 3;
        for price in repair.fix_cryochamber_prices() {
            repair.resources[price.resource].amount = price.amount * 2.0;
        }
        let before = repair.clone();
        let fix = Action::FixCryochambers(BuildAmount::All);
        let preview = bulk_details(&repair, fix).unwrap();
        assert!(preview.contains("Quantity: 2"));
        assert!(preview.contains("temporal flux 6000"));
        assert_eq!(repair, before);
        repair
            .execute(fix, &mut || {
                panic!("Cryochamber repair must not use random draws")
            })
            .unwrap();
        assert_eq!(repair.item_count(VoidUpgrade::Cryochambers), 2);
        assert_eq!(repair.item_count(VoidUpgrade::UsedCryochambers), 1);
    }

    #[test]
    fn religious_sales_retain_the_final_level_and_respect_refund_storage() {
        let mut game = Game::default();
        let id = ReligionUpgrade::Solarchant;
        game.items.religion[id as usize].count = 4;
        game.items.religion[id as usize].active = 4;
        game.religion.repeatable.insert(id);
        game.resources[Resource::Faith].amount = 100.0;
        game.resources[Resource::Faith].capacity = Some(100.0);
        let before = game.clone();
        let action = Action::SellReligious {
            upgrade: id,
            amount: SaleAmount::All,
        };
        let preview = bulk_details(&game, action).unwrap();
        assert!(preview.contains("Quantity: 3"));
        let mut actual = game.clone();
        actual
            .execute(action, &mut || {
                panic!("Religious sales must not use random draws")
            })
            .unwrap();
        assert_eq!(actual.item_count(id), 1);
        assert!(!preview.contains("  faith "));
        assert_eq!(game, before);
        assert!(
            bulk_details(
                &game,
                Action::BuyReligious {
                    upgrade: ReligiousUpgrade::Sun(id),
                    amount: BuildAmount::All
                }
            )
            .unwrap()
            .contains("Quantity: 0")
        );
    }

    #[test]
    fn crafting_reports_operations_and_actual_gains_without_live_random_draws() {
        let mut game = Game::default();
        game.buildings[Building::Workshop].count = 1;
        game.buildings[Building::Workshop].active = 1;
        game.items.crafts[Craft::Wood as usize].unlocked = true;
        game.resources[Resource::Catnip].amount = 1000.0;
        let before = game.clone();
        let action = Action::CraftBatch {
            craft: Craft::Wood,
            amount: CraftAmount::All,
        };
        let preview = bulk_details(&game, action).unwrap();
        assert!(preview.contains("Craft operations: 10"));
        assert!(preview.contains("catnip 1000"));
        assert!(preview.contains("wood 10"));
        assert_eq!(game, before);
    }

    #[test]
    fn large_sales_report_exact_quantity_without_iterating_the_native_sale() {
        let mut game = Game::default();
        game.buildings[Building::Field].count = u32::MAX;
        let before = game.clone();
        let preview = bulk_details(
            &game,
            Action::SellBatch {
                building: Building::Field,
                amount: SaleAmount::All,
            },
        )
        .unwrap();
        assert!(preview.contains(&format!("Quantity: {}", u32::MAX)));
        assert!(preview.contains("Inventory preview unavailable"));
        assert_eq!(game, before);
    }
}
