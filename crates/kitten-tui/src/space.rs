use crate::app::{Entry, number, prices_text};
use kitten_core::{
    Action, BuildAmount, Game,
    content::{Effect, Mission, Planet, SpaceBuilding},
    space::MissionStatus,
};

pub fn entries(game: &Game, batch: u32) -> Vec<Entry> {
    let mut entries = Vec::new();
    for mission in Mission::ALL {
        if !game.items.missions.unlocked.contains(mission) {
            continue;
        }
        let status = game.mission_status(mission);
        let state = match status {
            MissionStatus::Unlaunched => "Ready to launch",
            MissionStatus::Travelling => "In progress",
            MissionStatus::Complete => "Complete",
        };
        let prices = game.mission_prices(mission);
        entries.push(Entry {
            label: format!(
                "{} [{state}]{}",
                mission.label(),
                if status == MissionStatus::Unlaunched {
                    format!(" [{}]", prices_text(&prices))
                } else {
                    String::new()
                }
            ),
            details: format!(
                "{}\n\n{}\n\nStatus: {state}\nCost: {}",
                mission.label(),
                mission.definition().description,
                prices_text(&prices)
            ),
            action: (status == MissionStatus::Unlaunched).then_some(Action::LaunchMission(mission)),
            ready: game.mission_purchase_check(mission).is_ok(),
        });
    }
    for planet in Planet::ALL {
        let state = game.items.planets[planet as usize];
        if !state.unlocked {
            continue;
        }
        let status = if state.reached {
            "Reached".to_owned()
        } else if state.route_days <= 0.0 {
            "Arriving".to_owned()
        } else {
            format!(
                "ETA {} days",
                number((state.route_days / game.space_route_speed()).round())
            )
        };
        entries.push(Entry {
            label: format!("{} | {status}", planet.label()),
            details: format!(
                "{}\n\n{}\n\n{status}",
                planet.label(),
                planet.definition().description
            ),
            action: None,
            ready: state.reached,
        });
        if !state.reached {
            continue;
        }
        for building in SpaceBuilding::ALL
            .into_iter()
            .filter(|building| building.planet() == planet)
        {
            let state = game.items.space[building as usize];
            if !state.unlocked {
                continue;
            }
            let prices = game.space_building_prices(building);
            entries.push(Entry {
                label:format!("{}: {} ({}/{}) [{}]",planet.label(),building.label(),state.active,state.count,prices_text(&prices)),
                details:format!("{}\n\n{}\n\nOwned: {} / active: {}\nCost: {}\nBatch: x{batch}{}\n\nEnter Build | A Build all\nt Toggle | u/d Active +1/-1\nDelete Sell one | D Sell all",building.label(),building.definition().description,state.count,state.active,prices_text(&prices),hashing_details(game,building)),
                action:Some(Action::BuildSpace{building,amount:BuildAmount::Count(1)}),
                ready:game.space_building_purchase_check(building).is_ok(),
            });
        }
    }
    entries
}

pub fn header(game: &Game) -> String {
    format!(
        "Energy: {:.2} / {:.2}\nSpace production: +{:.2}%\nEnter Build/Launch | t Toggle | u/d Active",
        game.energy.production,
        game.energy.consumption,
        game.effect(Effect::SpaceRatio) * 100.0
    )
}

fn hashing_details(game: &Game, building: SpaceBuilding) -> String {
    if building != SpaceBuilding::Entangler {
        return String::new();
    }
    use kitten_core::space::HashThreshold;
    let hash = &game.space.hashing;
    let threshold = hash
        .next_threshold
        .map(|threshold| match threshold {
            HashThreshold::Finite(value) => number(value),
            HashThreshold::Overflow => "∞".to_owned(),
        })
        .map_or_else(String::new, |threshold| {
            format!("\nNext threshold: {threshold}")
        });
    format!(
        "\nHash level: {}\nAccumulated: {}{threshold}\nProgress: {:.2}%",
        hash.level,
        number(hash.accumulated),
        hash.progress * 100.0
    )
}
