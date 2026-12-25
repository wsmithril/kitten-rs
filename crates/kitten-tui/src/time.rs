use crate::app::{Entry, number, prices_text};
use kitten_core::{
    Action, BuildAmount, Game, Resource, Tech,
    content::{ChronoforgeUpgrade as C, Effect, Price, Upgrade, VoidUpgrade as V},
    time::TimeUpgrade,
};

pub fn visible(game: &Game) -> bool {
    game.research.researched.contains(Tech::Calendar) || game.item_count(V::UsedCryochambers) > 0
}
pub fn entries(game: &Game, batch: u32) -> Vec<Entry> {
    let mut entries = vec![Entry {
        label: format!(
            "Time acceleration: {}",
            if game.time.accelerated { "On" } else { "Off" }
        ),
        details: format!(
            "Temporal flux: {} / {}\nTime acceleration spends Temporal Flux while the game runs.",
            number(game.amount(Resource::TemporalFlux)),
            game.capacity(Resource::TemporalFlux)
                .map_or_else(|| "∞".to_owned(), number)
        ),
        action: Some(Action::ToggleTimeAcceleration),
        ready: true,
    }];
    let custom = game.effect(Effect::ShatterYearBoost);
    let custom = (custom >= 1.0 && custom.fract() == 0.0).then_some(custom as u64);
    if game.upgrade(Upgrade::Chronoforge) && game.resources[Resource::TimeCrystal].unlocked {
        let mut quantities = vec![1, 5, 45, 500];
        if let Some(amount) = custom
            && !quantities.contains(&amount)
        {
            quantities.push(amount);
        }
        for amount in quantities {
            let price = game.shatter_prices(amount);
            let prices: Vec<_> = [
                Price {
                    resource: Resource::TimeCrystal,
                    amount: price.time_crystals,
                },
                Price {
                    resource: Resource::Void,
                    amount: price.void,
                },
            ]
            .into_iter()
            .filter(|price| price.amount != 0.0)
            .collect();
            entries.push(Entry {
                label:format!("Shatter time crystals x{amount} [{}]",prices_text(&prices)),
                details:format!("Advance {amount} years using Time Crystals.\n\nCost: {}\nHeat: {}\nThe action executes immediately; queue housing requests still require confirmation.",prices_text(&prices),number(game.time.heat)),
                action:Some(Action::ShatterTimeCrystals(amount)),ready:game.can_afford(&prices),
            });
        }
    }
    if game.upgrade(Upgrade::Chronoforge) && game.upgrade(Upgrade::TachyonModerator) {
        let heat = game.items.chronoforge[C::BlastFurnace as usize].heat;
        let all = (heat / 100.0).floor().max(2.0) as u64;
        let mut quantities = vec![1, all];
        if let Some(amount) = custom
            && !quantities.contains(&amount)
        {
            quantities.push(amount);
        }
        for amount in quantities {
            entries.push(Entry {
                label:format!("Shatter using heat x{amount} [{} furnace heat]",number(amount as f64*100.0)),
                details:format!("Advance {amount} years using stored Chrono Furnace heat.\nStored heat: {}\nThe action executes immediately; queue housing requests still require confirmation.",number(heat)),
                action:Some(Action::ShatterUsingHeat(amount)),ready:heat>=amount as f64*100.0,
            });
        }
    }
    for upgrade in C::ALL
        .into_iter()
        .map(TimeUpgrade::Chronoforge)
        .chain(V::ALL.into_iter().map(TimeUpgrade::VoidSpace))
    {
        if !game.time_upgrade_available(upgrade) {
            continue;
        }
        let item = upgrade.purchase();
        let prices = game.time_upgrade_prices(upgrade);
        let section = match upgrade {
            TimeUpgrade::Chronoforge(_) => "Chronoforge",
            TimeUpgrade::VoidSpace(_) => "Void Space",
        };
        let mut details = format!(
            "{}\n\n{}\n\nOwned: {} / active: {}\nCost: {}\nBatch: x{batch}",
            upgrade.label(),
            item.definition().description,
            game.item_count(item),
            game.item_on(item),
            prices_text(&prices)
        );
        if let TimeUpgrade::Chronoforge(id) = upgrade {
            let state = game.items.chronoforge[id as usize];
            details.push_str(&format!(
                "\nStored heat: {}\nDelay: {} ticks\nAutomation: {}",
                number(state.heat),
                state.delay_ticks,
                state
                    .automation
                    .map_or("Unavailable", |enabled| if enabled { "On" } else { "Off" })
            ));
        }
        if upgrade == TimeUpgrade::VoidSpace(V::Cryochambers) {
            details.push_str(&format!(
                "\nCryochamber limit: {}",
                game.time.cryochamber_limit()
            ));
        }
        details.push_str(
            "\n\nEnter Build | A Build all\nt Toggle | u/d Active +1/-1\na Chronoforge automation",
        );
        entries.push(Entry {
            label: format!(
                "{section}: {} ({}/{}) [{}]",
                upgrade.label(),
                game.item_on(item),
                game.item_count(item),
                prices_text(&prices)
            ),
            details,
            action: (upgrade != TimeUpgrade::VoidSpace(V::UsedCryochambers)).then_some(
                Action::BuildTime {
                    upgrade,
                    amount: BuildAmount::Count(1),
                },
            ),
            ready: game.time_upgrade_purchase_check(upgrade).is_ok(),
        });
    }
    if game.upgrade(Upgrade::Chronoforge) && game.item_count(V::UsedCryochambers) > 0 {
        let prices = game.fix_cryochamber_prices();
        entries.push(Entry {
            label:format!("Fix cryochambers x{batch} [{} each]",prices_text(&prices)),
            details:format!("Restore used cryochambers.\nUsed: {}\nCost per chamber: {}\n\nEnter Fix batch | A Fix all",game.item_count(V::UsedCryochambers),prices_text(&prices)),
            action:Some(Action::FixCryochambers(BuildAmount::Count(1))),ready:game.can_afford(&prices),
        });
    }
    entries
}
pub fn header(game: &Game) -> String {
    format!(
        "Temporal Flux: {} / {}\nHeat: {} / {} | Furnace: {}\nEnter Build | t Toggle | a Automation",
        number(game.amount(Resource::TemporalFlux)),
        game.capacity(Resource::TemporalFlux)
            .map_or_else(|| "∞".to_owned(), number),
        number(game.time.heat),
        number(game.effect(Effect::HeatMax)),
        number(game.items.chronoforge[C::BlastFurnace as usize].heat),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cryochamber_rows_preserve_signed_source_counts_and_active_values() {
        let mut game = Game::default();
        game.research.researched.insert(Tech::Calendar);
        game.research.researched.insert(Tech::VoidSpace);
        game.items.void_space[V::Cryochambers as usize].unlocked = true;
        game.items.void_space[V::Cryochambers as usize].active = -1;
        game.items.void_space[V::UsedCryochambers as usize].unlocked = true;
        game.items.void_space[V::UsedCryochambers as usize].count = -2;
        game.items.void_space[V::UsedCryochambers as usize].active = -2;
        let rows = entries(&game, 1);
        assert!(rows.iter().any(|row| row.label.contains("(-1/0)")));
        assert!(rows.iter().any(|row| row.label.contains("(-2/-2)")));
        assert!(
            !rows
                .iter()
                .any(|row| matches!(row.action, Some(Action::FixCryochambers(_))))
        );
    }
}
