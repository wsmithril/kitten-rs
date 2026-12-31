use crate::model::{BuildingTarget, number};
use kitten_core::{
    Game, Resource, SpaceBuildingBehavior, TimeUpgrade, TimeUpgradeBehavior,
    content::{Craft, Effect, ResourceEffect},
    state::Effects,
};

pub const BUILDING_SCOPE: &str = "Base summary: the current contribution from this building category, before manager-wide diminishing returns and resource-specific storage or production multipliers.";

#[derive(Clone, Copy)]
enum Unit {
    Amount,
    Percent,
    PerSecond,
}

struct Focus {
    effect: Effect,
    label: &'static str,
    unit: Unit,
}

const FOCUS: &[Focus] = &[
    Focus {
        effect: Effect::MaxKittens,
        label: "housing",
        unit: Unit::Amount,
    },
    Focus {
        effect: Effect::EnergyProduction,
        label: "energy",
        unit: Unit::Amount,
    },
    Focus {
        effect: Effect::HeatMax,
        label: "heat storage",
        unit: Unit::Amount,
    },
    Focus {
        effect: Effect::TemporalFluxMax,
        label: "flux storage",
        unit: Unit::Amount,
    },
    Focus {
        effect: Effect::CraftRatio,
        label: "craft bonus",
        unit: Unit::Percent,
    },
    Focus {
        effect: Effect::WoodRatio,
        label: "wood bonus",
        unit: Unit::Percent,
    },
    Focus {
        effect: Effect::MineralsRatio,
        label: "mineral bonus",
        unit: Unit::Percent,
    },
    Focus {
        effect: Effect::ScienceRatio,
        label: "science bonus",
        unit: Unit::Percent,
    },
    Focus {
        effect: Effect::CatnipDemandRatio,
        label: "catnip demand",
        unit: Unit::Percent,
    },
    Focus {
        effect: Effect::ShatterTCGain,
        label: "resource retrieval",
        unit: Unit::Percent,
    },
    Focus {
        effect: Effect::HeatPerTick,
        label: "heat transfer",
        unit: Unit::PerSecond,
    },
    Focus {
        effect: Effect::TimeImpedance,
        label: "time impedance",
        unit: Unit::Amount,
    },
    Focus {
        effect: Effect::EnergyConsumption,
        label: "energy use",
        unit: Unit::Amount,
    },
];

pub fn building(game: &Game, target: BuildingTarget) -> Option<String> {
    match target {
        BuildingTarget::Bonfire(id) => {
            let state = &game.buildings[id];
            if state.count == 0 {
                return None;
            }
            let effects = state
                .effects
                .as_ref()
                .unwrap_or_else(|| id.definition().stage_effects(state.stage.index()));
            select(effects, |effect| {
                game.building_effect_contribution(id, effect)
            })
        }
        BuildingTarget::Space(id) => {
            if game.item_count(id) == 0 {
                return None;
            }
            select(&id.effects(game), |effect| {
                id.effect_contribution(game, effect)
            })
        }
        BuildingTarget::Time(id) => {
            if game.item_count(id.purchase()) <= 0 {
                return None;
            }
            match id {
                TimeUpgrade::Chronoforge(id) => select(&id.effects(game), |effect| {
                    id.effect_contribution(game, effect)
                }),
                TimeUpgrade::VoidSpace(id) => select(&id.effects(game), |effect| {
                    id.effect_contribution(game, effect)
                }),
            }
        }
    }
}

fn select(effects: &Effects, contribution: impl Fn(Effect) -> f64) -> Option<String> {
    for focus in FOCUS {
        if let Some(unit_value) = effects.get(&focus.effect) {
            let value = contribution(focus.effect);
            if *unit_value != 0.0 || value != 0.0 {
                return Some(format_effect(focus.label, value, focus.unit));
            }
        }
    }
    for resource in Resource::ALL {
        for (kind, unit, suffix) in [
            (ResourceEffect::Max, Unit::Amount, " storage"),
            (ResourceEffect::PerTickBase, Unit::PerSecond, ""),
        ] {
            if let Some(effect) = resource.effect(kind)
                && let Some(unit_value) = effects.get(&effect)
            {
                let value = contribution(effect);
                if *unit_value != 0.0 || value != 0.0 {
                    return Some(format_effect(
                        &format!("{}{suffix}", resource.label()),
                        value,
                        unit,
                    ));
                }
            }
        }
    }
    None
}

fn format_effect(label: &str, value: f64, unit: Unit) -> String {
    let (value, suffix) = match unit {
        Unit::Amount => (value, ""),
        Unit::Percent => (value * 100.0, "%"),
        Unit::PerSecond => (value * f64::from(kitten_core::TICKS_PER_SECOND), "/s"),
    };
    let sign = if value < 0.0 { "−" } else { "+" };
    let value = if matches!(unit, Unit::Percent) {
        number(value.abs())
    } else {
        crate::formatting::number(value.abs())
    };
    format!("Base {label} {sign}{value}{suffix}")
}

pub fn craft(game: &Game, craft: Craft) -> String {
    format!(
        "Yield / craft: {}",
        crate::formatting::number(1.0 + game.craft_ratio(craft))
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use kitten_core::{
        Action, Building,
        content::{BuildingStage, ChronoforgeUpgrade, SpaceBuilding, Upgrade},
    };

    #[test]
    fn bonfire_uses_owned_capacity_active_output_and_current_stage() {
        let mut game = Game::default();
        assert!(building(&game, BuildingTarget::Bonfire(Building::Barn)).is_none());
        game.buildings[Building::Barn].count = 3;
        game.buildings[Building::Barn].active = 0;
        let before = game.clone();
        let summary = building(&game, BuildingTarget::Bonfire(Building::Barn)).unwrap();
        assert_eq!(summary, "Base catnip storage +15.00K");
        assert_eq!(game, before);

        game.buildings[Building::Field].count = 4;
        game.buildings[Building::Field].active = 2;
        assert_eq!(
            building(&game, BuildingTarget::Bonfire(Building::Field)).unwrap(),
            "Base catnip +1.25/s"
        );
        assert_eq!(
            format_effect("heat transfer", 0.02, Unit::PerSecond),
            "Base heat transfer +0.10/s"
        );

        game.buildings[Building::Pasture].count = 4;
        game.buildings[Building::Pasture].active = 2;
        game.buildings[Building::Pasture].unlocked = true;
        assert_eq!(
            building(&game, BuildingTarget::Bonfire(Building::Pasture)).unwrap(),
            "Base catnip demand −1%"
        );
        game.buildings[Building::Pasture]
            .unlocked_stages
            .insert(BuildingStage::Upgraded);
        game.execute(
            Action::SetStage {
                building: Building::Pasture,
                stage: BuildingStage::Upgraded,
            },
            &mut || 0.5,
        )
        .unwrap();
        game.buildings[Building::Pasture].count = 4;
        game.buildings[Building::Pasture].active = 2;
        let expected =
            game.building_effect_contribution(Building::Pasture, Effect::EnergyProduction);
        assert!(expected > 0.0);
        assert_eq!(
            building(&game, BuildingTarget::Bonfire(Building::Pasture)).unwrap(),
            format_effect("energy", expected, Unit::Amount)
        );
    }

    #[test]
    fn space_and_time_follow_native_active_counts_and_research_gate() {
        let mut game = Game::default();
        let space = SpaceBuilding::Sunlifter;
        game.items.space[space as usize].count = 4;
        game.items.space[space as usize].active = 1;
        space.recalculate(&mut game);
        assert_eq!(
            building(&game, BuildingTarget::Space(space)).unwrap(),
            "Base energy +30.00"
        );

        let time = ChronoforgeUpgrade::TemporalBattery;
        game.items.chronoforge[time as usize].count = 4;
        game.items.chronoforge[time as usize].active = 2;
        let target = BuildingTarget::Time(TimeUpgrade::Chronoforge(time));
        assert_eq!(building(&game, target).unwrap(), "Base flux storage +0.00");
        game.items.upgrades.researched.insert(Upgrade::Chronoforge);
        let before = game.clone();
        assert_eq!(building(&game, target).unwrap(), "Base flux storage +1.50K");
        assert_eq!(game, before);
    }

    #[test]
    fn craft_yield_keeps_refinement_separate_from_workshop_crafting() {
        let mut game = Game {
            iron_will: false,
            ..Default::default()
        };
        game.effects.insert(Effect::CraftRatio, 0.5);
        game.effects.insert(Effect::RefineRatio, 0.25);
        let before = game.clone();
        assert_eq!(craft(&game, Craft::Beam), "Yield / craft: 1.50");
        assert_eq!(craft(&game, Craft::Wood), "Yield / craft: 1.25");
        assert_eq!(game, before);
    }
}
