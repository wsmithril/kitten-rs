#[macro_use]
mod support;
use kitten_core::{
    BuildAmount, Game, SaleAmount,
    content::{Mission, SpaceBuilding},
    save,
};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
struct Fixtures {
    scenarios: Vec<Scenario>,
    hash_queries: HashQueries,
}
#[derive(Deserialize)]
struct HashQueries {
    initial: Game,
    cases: Vec<HashQuery>,
}
#[derive(Deserialize)]
struct HashQuery {
    accumulated: f64,
    previous: u32,
    expected: Value,
}
#[derive(Deserialize)]
struct Scenario {
    name: String,
    initial: Game,
    steps: Vec<Step>,
}
#[derive(Deserialize)]
struct Step {
    ticks: Option<u32>,
    op: Option<Operation>,
    succeeds: Option<bool>,
    expected: Value,
}
#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Operation {
    LaunchMission(Mission),
    BuildSpace {
        building: SpaceBuilding,
        amount: BuildAmount,
    },
    SellSpace {
        building: SpaceBuilding,
        amount: SaleAmount,
    },
    ToggleSpaceBuilding(SpaceBuilding),
    ChangeSpaceActive {
        building: SpaceBuilding,
        delta: i64,
    },
    FastForward(f64),
}
fn operate(game: &mut Game, op: &Operation) -> bool {
    match *op {
        Operation::LaunchMission(id) => game.launch_mission(id).is_ok(),
        Operation::BuildSpace { building, amount } => {
            game.build_space_buildings(building, amount).is_ok()
        }
        Operation::SellSpace { building, amount } => {
            game.sell_space_buildings(building, amount).is_ok()
        }
        Operation::ToggleSpaceBuilding(id) => game.toggle_space_building(id).is_ok(),
        Operation::ChangeSpaceActive { building, delta } => {
            game.change_space_active(building, delta).is_ok()
        }
        Operation::FastForward(days) => {
            game.space_fast_forward(days);
            true
        }
    }
}
fn snapshot(g: &Game, draws: usize) -> Value {
    json!({"draws":draws,"space":g.space,"missions":g.items.missions,"buildings":g.items.space,"planets":g.items.planets,
        "resources":g.resources,"energy":g.energy,"calendar":g.calendar,"statistics":g.statistics,"achievements":g.achievements,
        "queue":g.queue,"iron_will":g.iron_will,"policies":g.items.policies,"upgrades":g.items.upgrades,"village_housing":g.village.housing_limit,
        "space_prices":SpaceBuilding::ALL.map(|id|g.space_building_prices(id)).as_slice(),
        "mission_prices":Mission::ALL.map(|id|g.mission_prices(id)).as_slice()})
}
fn compare(actual: &Value, expected: &Value, label: &str, errors: &mut Vec<String>) {
    match (actual, expected) {
        (Value::Number(a), Value::Number(b)) => {
            let (a, b) = (a.as_f64().unwrap(), b.as_f64().unwrap());
            if (a - b).abs() > 1e-9_f64.max(b.abs() * 1e-12) {
                errors.push(format!("{label}: Rust {a}, alpha {b}"));
            }
        }
        (Value::Object(a), Value::Object(b)) => {
            for (key, value) in b {
                compare(&a[key], value, &format!("{label}.{key}"), errors);
            }
        }
        (Value::Array(a), Value::Array(b)) if a.len() == b.len() => {
            for (i, (a, b)) in a.iter().zip(b).enumerate() {
                compare(a, b, &format!("{label}[{i}]"), errors);
            }
        }
        _ if actual != expected => errors.push(format!("{label}: Rust {actual}, alpha {expected}")),
        _ => {}
    }
}
#[test]
fn space_missions_travel_building_actions_and_cycles_match_alpha_and_resume() {
    let fixtures: Fixtures =
        serde_json::from_str(include_str!("fixtures/space-runtime-alpha-r3.json")).unwrap();
    let mut errors = Vec::new();
    for case in fixtures.scenarios {
        let mut game = case.initial;
        let mut resumed = save::decode(&save::encode(&game).unwrap()).unwrap();
        let mut draws = 0;
        for (i, step) in case.steps.into_iter().enumerate() {
            let label = format!("{} step {}", case.name, i + 1);
            if let Some(ticks) = step.ticks {
                for _ in 0..ticks {
                    game.tick(&mut || {
                        draws += 1;
                        0.5
                    });
                    resumed.tick(&mut || 0.5);
                }
            } else if let Some(op) = step.op {
                assert_eq!(
                    operate(&mut game, &op),
                    step.succeeds.unwrap_or(true),
                    "{label}"
                );
                operate(&mut resumed, &op);
            }
            compare(&snapshot(&game, draws), &step.expected, &label, &mut errors);
            game.validate().unwrap_or_else(|e| panic!("{label}: {e}"));
            assert_persistent_eq!(game, resumed, "{label}");
            resumed = save::decode(&save::encode(&game).unwrap()).unwrap();
        }
    }
    assert!(errors.is_empty(), "{}", errors.join("\n"));
}

#[test]
fn hashing_overflow_has_a_typed_threshold_and_survives_saving() {
    use kitten_core::{Resource, space::HashThreshold};
    let mut game = Game::default();
    game.resources[Resource::Hashrates].amount = f64::MAX;
    game.tick(&mut || 0.5);
    game.tick(&mut || 0.5);
    assert_eq!(
        game.space.hashing.next_threshold,
        Some(HashThreshold::Overflow)
    );
    assert_eq!(game.space.hashing.progress, 0.0);
    assert_persistent_eq!(save::decode(&save::encode(&game).unwrap()).unwrap(), game);
    for threshold in [json!({"finite":0}), json!({"finite":-1})] {
        let mut value = serde_json::to_value(&game).unwrap();
        value["space"]["hashing"]["next_threshold"] = threshold;
        let invalid: Game = serde_json::from_value(value).unwrap();
        assert!(save::encode(&invalid).is_err());
    }
}

#[test]
fn hash_levels_and_threshold_lag_match_alpha_at_power_boundaries() {
    use kitten_core::Resource;
    let fixtures: Fixtures =
        serde_json::from_str(include_str!("fixtures/space-runtime-alpha-r3.json")).unwrap();
    let mut errors = Vec::new();
    for case in fixtures.hash_queries.cases {
        let mut game = fixtures.hash_queries.initial.clone();
        game.resources[Resource::Hashrates].amount = case.accumulated;
        game.space.hashing.level = case.previous;
        game.tick(&mut || 0.5);
        compare(
            &serde_json::to_value(&game.space.hashing).unwrap(),
            &case.expected,
            &format!("hashes {} prior {}", case.accumulated, case.previous),
            &mut errors,
        );
    }
    assert!(errors.is_empty(), "{}", errors.join("\n"));
}
