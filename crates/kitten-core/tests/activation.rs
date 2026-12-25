use kitten_core::{ActivationChange, Building, Game, save};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
struct Fixtures {
    scenarios: Vec<Scenario>,
}
#[derive(Deserialize)]
struct Scenario {
    name: String,
    initial: Game,
    steps: Vec<Step>,
}
#[derive(Deserialize)]
struct Operation {
    change_building_active: Change,
}
#[derive(Deserialize)]
struct Change {
    building: Building,
    change: ActivationChange,
}
#[derive(Deserialize)]
struct Step {
    ticks: Option<u32>,
    op: Option<Operation>,
    succeeds: Option<bool>,
    expected: Value,
    draws_consumed: usize,
}
fn snapshot(game: &Game) -> Value {
    let mut buildings = serde_json::to_value(&game.buildings).unwrap();
    for row in buildings.as_array_mut().unwrap() {
        row.as_object_mut().unwrap().remove("conversion");
    }
    let capabilities:Vec<_>=Building::ALL.into_iter().map(|building|json!({"partial":game.building_togglable(building),"on_off":game.building_on_off_togglable(building)})).collect();
    let global_effects: std::collections::BTreeMap<_, _> = game
        .effects
        .iter()
        .filter(|(_, value)| **value != 0.0)
        .collect();
    json!({"buildings":buildings,"resources":game.resources,"energy":game.energy,"pollution":game.pollution,"space":game.space,"space_buildings":game.items.space,"chronoforge":game.items.chronoforge,"void_space":game.items.void_space,"policies":game.items.policies,"queue":game.queue,"global_effects":global_effects,"undo_ticks":game.undo.remaining_ticks(),"capabilities":capabilities})
}
fn compare(actual: &Value, expected: &Value, label: &str, errors: &mut Vec<String>) {
    match (actual, expected) {
        (Value::Number(a), Value::Number(b)) => {
            let (a, b) = (a.as_f64().unwrap(), b.as_f64().unwrap());
            if (a - b).abs() > 1e-10 * a.abs().max(b.abs()).max(1.0) {
                errors.push(format!("{label}: Rust {a}, alpha {b}"));
            }
        }
        (Value::Array(a), Value::Array(b)) if a.len() == b.len() => {
            for (i, (a, b)) in a.iter().zip(b).enumerate() {
                compare(a, b, &format!("{label}[{i}]"), errors);
            }
        }
        (Value::Object(a), Value::Object(b)) => {
            for (key, b) in b {
                compare(
                    a.get(key).unwrap_or(&Value::Null),
                    b,
                    &format!("{label}.{key}"),
                    errors,
                );
            }
            for key in a.keys().filter(|key| !b.contains_key(*key)) {
                errors.push(format!("{label}.{key}: unexpected Rust {}", a[key]));
            }
        }
        _ if actual != expected => errors.push(format!("{label}: Rust {actual}, alpha {expected}")),
        _ => {}
    }
}
#[test]
fn bonfire_quantity_controls_and_resource_flow_match_alpha() {
    let fixtures: Fixtures =
        serde_json::from_str(include_str!("fixtures/activation-alpha-r3.json")).unwrap();
    let mut errors = Vec::new();
    for case in fixtures.scenarios {
        let mut game = case.initial;
        let mut draws = 0;
        for (i, step) in case.steps.into_iter().enumerate() {
            let label = format!("{} step {}", case.name, i + 1);
            if let Some(ticks) = step.ticks {
                for _ in 0..ticks {
                    game.tick(&mut || {
                        draws += 1;
                        0.5
                    });
                }
            } else if let Some(op) = step.op {
                assert_eq!(
                    game.change_building_active(
                        op.change_building_active.building,
                        op.change_building_active.change
                    )
                    .is_ok(),
                    step.succeeds.unwrap_or(true),
                    "{label}"
                );
            }
            compare(&snapshot(&game), &step.expected, &label, &mut errors);
            assert_eq!(draws, step.draws_consumed, "{label} RNG draws");
            game.validate()
                .unwrap_or_else(|error| panic!("{label}: {error}"));
            let encoded = save::encode(&game).unwrap();
            let loaded = save::decode(&encoded).unwrap();
            assert_eq!(
                save::encode(&loaded).unwrap(),
                encoded,
                "{label} persistence"
            );
        }
    }
    assert!(errors.is_empty(), "{}", errors.join("\n"));
}

#[test]
fn zero_requests_are_rejected_without_mutating_the_game() {
    let mut game = Game::default();
    for change in [ActivationChange::Increase(0), ActivationChange::Decrease(0)] {
        let before = game.clone();
        assert!(
            game.change_building_active(Building::Smelter, change)
                .is_err()
        );
        assert_eq!(game, before);
    }
    assert!(game.building_on_off_togglable(Building::Steamworks));
    assert!(!game.building_togglable(Building::Steamworks));
    assert!(!game.building_on_off_togglable(Building::AiCore));
}
