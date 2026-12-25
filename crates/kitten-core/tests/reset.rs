#[macro_use]
mod support;
use kitten_core::{
    Game, ResetMode, Resource,
    content::{Challenge, VoidUpgrade},
    save,
};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
struct Fixtures {
    scenarios: Vec<Scenario>,
}
#[derive(Deserialize)]
struct Scenario {
    name: String,
    mode: ResetMode,
    now_ms: u64,
    initial: Game,
    expected: Value,
    steps: Vec<Step>,
}
#[derive(Deserialize)]
struct Step {
    ticks: Option<u32>,
    claim: Option<bool>,
    reset: Option<ResetMode>,
    expected: Value,
}

fn compare(actual: &Value, expected: &Value, path: &str, errors: &mut Vec<String>) {
    if actual.is_null()
        && expected.as_f64() == Some(0.0)
        && path.contains(".buildings[")
        && path.contains(".effects.")
    {
        return;
    }
    match (actual, expected) {
        (Value::Number(a), Value::Number(b)) => {
            let (a, b) = (a.as_f64().unwrap(), b.as_f64().unwrap());
            if (a - b).abs() > 1e-9_f64.max(b.abs() * 1e-12) {
                errors.push(format!("{path}: Rust {a}, alpha {b}"));
            }
        }
        (Value::Object(a), Value::Object(b)) => {
            for (key, value) in b {
                compare(
                    a.get(key).unwrap_or(&Value::Null),
                    value,
                    &format!("{path}.{key}"),
                    errors,
                );
            }
            if path.ends_with(".effects") && !path.contains(".buildings[") {
                for (key, value) in a {
                    if !b.contains_key(key) && value.as_f64().is_some_and(|v| v.abs() > 1e-9) {
                        errors.push(format!("{path}.{key}: Rust {value}, alpha 0"));
                    }
                }
            }
        }
        (Value::Array(a), Value::Array(b)) if a.len() == b.len() => {
            for (i, (a, b)) in a.iter().zip(b).enumerate() {
                compare(a, b, &format!("{path}[{i}]"), errors);
            }
        }
        _ if actual != expected => errors.push(format!("{path}: Rust {actual}, alpha {expected}")),
        _ => {}
    }
}

#[test]
fn reset_and_challenge_entry_match_a_fresh_alpha_reload() {
    let fixtures: Fixtures =
        serde_json::from_str(include_str!("fixtures/reset-alpha-r3.json")).unwrap();
    let mut errors = Vec::new();
    for case in fixtures.scenarios {
        let previous = case.initial.clone();
        let mut game = case
            .initial
            .prepare_reset_at(case.mode, case.now_ms)
            .unwrap_or_else(|e| panic!("{}: {e}", case.name));
        assert_eq!(
            case.initial, previous,
            "{} original run preserved",
            case.name
        );
        compare(
            &serde_json::to_value(&game).unwrap(),
            &case.expected,
            &case.name,
            &mut errors,
        );
        let mut resumed = save::decode(&save::encode(&game).unwrap()).unwrap();
        for (i, step) in case.steps.into_iter().enumerate() {
            if let Some(ticks) = step.ticks {
                for _ in 0..ticks {
                    game.tick(&mut || 0.5);
                    resumed.tick(&mut || 0.5);
                }
            } else if step.claim == Some(true) {
                game.claim_reserves().unwrap();
                resumed.claim_reserves().unwrap();
            } else if let Some(mode) = step.reset {
                game = game.prepare_reset_at(mode, case.now_ms).unwrap();
                resumed = resumed.prepare_reset_at(mode, case.now_ms).unwrap();
            }
            let label = format!("{} step {}", case.name, i + 1);
            compare(
                &serde_json::to_value(&game).unwrap(),
                &step.expected,
                &label,
                &mut errors,
            );
            game.validate().unwrap_or_else(|e| panic!("{label}: {e}"));
            assert_persistent_eq!(game, resumed, "{label}");
            resumed = save::decode(&save::encode(&game).unwrap()).unwrap();
        }
    }
    assert!(errors.is_empty(), "{}", errors.join("\n"));
}

#[test]
fn reserve_claim_respects_capacity_and_rejects_invalid_state_without_changes() {
    let mut game = Game {
        iron_will: false,
        ..Game::default()
    };
    game.resources[Resource::Wood].capacity = Some(200.0);
    game.resources[Resource::Wood].amount = 100.0;
    game.resources[Resource::Beam].amount = 5.0;
    game.challenges.reserves.resources.extend([
        (Resource::Wood, 250.0),
        (Resource::Beam, 10.0),
        (Resource::TimeCrystal, 100.0),
    ]);
    game.challenges.reserves.cryochambers = 3;
    game.claim_reserves().unwrap();
    assert_eq!(game.amount(Resource::Wood), 250.0);
    assert_eq!(game.amount(Resource::Beam), 15.0);
    assert_eq!(game.amount(Resource::TimeCrystal), 0.0);
    assert_eq!(game.item_count(VoidUpgrade::UsedCryochambers), 3);
    assert!(!game.challenges.reserves.exists());
    assert!(!game.can_claim_reserves());
    assert_persistent_eq!(save::decode(&save::encode(&game).unwrap()).unwrap(), game);
    for resource in [Resource::Wood, Resource::Beam] {
        game.challenges
            .reserves
            .resources
            .insert(resource, f64::NAN);
        assert!(save::encode(&game).is_err());
        game.challenges.reserves.resources.clear();
    }
    game.challenges
        .reserves
        .resources
        .insert(Resource::Wood, 10.0);
    game.items.challenges[Challenge::Anarchy as usize].active = true;
    let before = game.clone();
    assert!(game.claim_reserves().is_err());
    assert_eq!(game, before);
    game.items.challenges[Challenge::Anarchy as usize].active = false;
    game.items.void_space[VoidUpgrade::UsedCryochambers as usize].count = i64::MAX;
    game.challenges.reserves.cryochambers = 1;
    let before = game.clone();
    assert!(game.claim_reserves().is_err());
    assert_eq!(game, before);
    let mut bad = serde_json::to_value(&game).unwrap();
    bad["challenges"]["reserves"]["resources"] = json!({"unknownResource":1});
    assert!(serde_json::from_value::<Game>(bad).is_err());
}

#[test]
fn failed_reset_preparation_preserves_the_current_run() {
    let mut game = Game::default();
    game.resources[Resource::Kittens].amount = f64::MAX;
    let previous = game.clone();
    assert!(game.prepare_reset(ResetMode::Normal).is_err());
    assert_eq!(game, previous);

    let mut game = Game::default();
    game.challenges.reserves.cryochambers = i64::MAX;
    game.items.void_space[VoidUpgrade::Cryochambers as usize].count = 1;
    game.items.void_space[VoidUpgrade::Cryochambers as usize].active = 1;
    let previous = game.clone();
    assert!(game.prepare_reset(ResetMode::Challenges).is_err());
    assert_eq!(game, previous);
}
