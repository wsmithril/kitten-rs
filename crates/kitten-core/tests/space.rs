#[macro_use]
mod support;
use kitten_core::{
    Game, SpaceBuildingBehavior,
    content::{Effect, Planet, SpaceBuilding},
    flags::QueueSourceSet,
    save,
    state::Effects,
};
use serde::Deserialize;
use serde_json::json;

#[derive(Deserialize)]
struct Fixtures {
    scenarios: Vec<Scenario>,
}
#[derive(Deserialize)]
struct Scenario {
    name: String,
    initial: Game,
    expected: Vec<Expected>,
    sources: QueueSourceSet,
}
#[derive(Deserialize)]
struct Expected {
    building: SpaceBuilding,
    effects: Effects,
    contributions: Effects,
    active: u32,
    sources: QueueSourceSet,
}

fn assert_close(actual: f64, expected: f64, label: &str) {
    assert!(
        (actual - expected).abs() <= 1e-9_f64.max(expected.abs() * 1e-12),
        "{label}: Rust {actual}, alpha {expected}"
    );
}

#[test]
fn space_effects_cycles_queue_hooks_and_providers_match_alpha() {
    let fixtures: Fixtures =
        serde_json::from_str(include_str!("fixtures/space-alpha-r3.json")).unwrap();
    for case in fixtures.scenarios {
        let mut game = case.initial;
        for expected in case.expected {
            expected.building.recalculate(&mut game);
            let actual = expected.building.effects(&game);
            assert_eq!(
                actual.len(),
                expected.effects.len(),
                "{} {:?}",
                case.name,
                expected.building
            );
            for (effect, value) in expected.effects {
                assert_close(
                    actual.get(&effect).copied().unwrap_or(0.0),
                    value,
                    &format!("{} {:?} {effect:?}", case.name, expected.building),
                );
            }
            for (effect, value) in expected.contributions {
                assert_close(
                    expected.building.effect_contribution(&game, effect),
                    value,
                    &format!("{} {:?} provider {effect:?}", case.name, expected.building),
                );
            }
            assert_eq!(
                game.item_on(expected.building),
                expected.active,
                "{} {:?}",
                case.name,
                expected.building
            );
            assert_eq!(
                game.queue.sources, expected.sources,
                "{} {:?}",
                case.name, expected.building
            );
        }
        for planet in Planet::ALL {
            planet.recalculate(&mut game);
        }
        assert_eq!(game.queue.sources, case.sources, "{}", case.name);
        game.validate()
            .unwrap_or_else(|error| panic!("{}: {error}", case.name));
        assert_persistent_eq!(save::decode(&save::encode(&game).unwrap()).unwrap(), game);
    }
}

#[test]
fn space_effect_cache_rejects_unknown_and_non_finite_values() {
    let mut game = Game::default();
    game.effects.insert(Effect::LunarOutpostRatio, f64::NAN);
    SpaceBuilding::MoonOutpost.recalculate(&mut game);
    game.effects.remove(&Effect::LunarOutpostRatio);
    assert!(save::encode(&game).is_err());
    let mut value = serde_json::to_value(Game::default()).unwrap();
    value["space"]["building_effects"][0] = json!({"unknownEffect":1});
    assert!(serde_json::from_value::<Game>(value).is_err());
}
