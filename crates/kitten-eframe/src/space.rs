use crate::model::{BuildingTarget, CardKind, Entry, number, prices_text};
use kitten_core::{
    Game,
    content::{Effect, Mission, Planet, SpaceBuilding},
    space::MissionStatus,
};

pub fn entries(game: &Game) -> Vec<Entry> {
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
            title: mission.label().to_owned(),
            details: format!(
                "{}\n\n{}\n\nStatus: {state}\nCost: {}",
                mission.label(),
                mission.definition().description,
                prices_text(&prices)
            ),
            kind: CardKind::Mission(mission),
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
            title: planet.label().to_owned(),
            details: format!(
                "{}\n\n{}\n\n{status}",
                planet.label(),
                planet.definition().description
            ),
            kind: CardKind::Info { status },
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
                title: format!("{}: {}", planet.label(), building.label()),
                details: format!(
                    "{}\n\n{}\n\nOwned: {} / active: {}\nCost: {}{}",
                    building.label(),
                    building.definition().description,
                    state.count,
                    state.active,
                    prices_text(&prices),
                    hashing_details(game, building)
                ),
                kind: CardKind::Building(BuildingTarget::Space(building)),
            });
        }
    }
    entries
}

pub fn header(game: &Game) -> String {
    format!(
        "Energy: {:.2} / {:.2}\nSpace production: +{:.2}%",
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
