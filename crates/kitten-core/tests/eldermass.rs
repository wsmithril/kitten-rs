use kitten_core::eldermass::{EldermassCheck, EldermassDate, EldermassGift};
use kitten_core::{Game, Resource, save};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
struct Fixture {
    scenarios: Vec<Scenario>,
}
#[derive(Deserialize)]
struct Scenario {
    name: String,
    initial: Game,
    steps: Vec<Step>,
}
#[derive(Deserialize)]
struct Step {
    check: Option<EldermassDate>,
    redeem: Option<EldermassDate>,
    ticks: Option<u32>,
    result: Value,
    expected: Value,
}
fn compare(actual: &Value, expected: &Value, path: &str, errors: &mut Vec<String>) {
    match (actual, expected) {
        (Value::Number(a), Value::Number(b)) => {
            let (a, b) = (a.as_f64().unwrap(), b.as_f64().unwrap());
            if (a - b).abs() > 1e-9_f64.max(b.abs() * 1e-12) {
                errors.push(format!("{path}: Rust {a}, alpha {b}"));
            }
        }
        (Value::Object(a), Value::Object(b)) => {
            for (key, value) in b {
                compare(&a[key], value, &format!("{path}.{key}"), errors);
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
fn eldermass_checks_rewards_and_timing_match_alpha() {
    let fixture: Fixture =
        serde_json::from_str(include_str!("fixtures/eldermass-alpha-r3.json")).unwrap();
    let mut errors = Vec::new();
    let mut rewards = [false; 9];
    for scenario in fixture.scenarios {
        let mut game = scenario.initial;
        for (index, step) in scenario.steps.into_iter().enumerate() {
            let path = format!("{} step {}", scenario.name, index + 1);
            if let Some(date) = step.check {
                let actual = game.check_eldermass(date).map(|check| match check {
                    EldermassCheck::Received => "received",
                    EldermassCheck::Repaired => "repaired",
                });
                assert_eq!(json!(actual), step.result, "{path}");
            }
            if let Some(date) = step.redeem {
                assert_eq!(json!(game.can_redeem_gift(date)), step.result, "{path}");
                let before = save::encode(&game).unwrap();
                let result = game.redeem_gift(date);
                assert_eq!(result.is_ok(), step.result.as_bool().unwrap(), "{path}");
                if let Ok(gift) = result {
                    let index = match gift {
                        EldermassGift::Karma { .. } => 0,
                        EldermassGift::Paragon(_) => 1,
                        EldermassGift::TimeCrystal(_) => 2,
                        EldermassGift::BlackLiquidSorrow(_) => 3,
                        EldermassGift::Epiphany(_) => 4,
                        EldermassGift::Transcendence => 5,
                        EldermassGift::Metaphysics(_) => 6,
                        EldermassGift::Compendiums { .. } => 7,
                        EldermassGift::BurnedParagon(_) => 8,
                    };
                    rewards[index] = true;
                    assert!(!gift.to_string().is_empty());
                } else {
                    assert_eq!(
                        save::encode(&game).unwrap(),
                        before,
                        "{path}: rejected gift mutates state"
                    );
                }
            }
            for _ in 0..step.ticks.unwrap_or(0) {
                game.tick(&mut || 0.5);
            }
            game.validate()
                .unwrap_or_else(|error| panic!("{path}: {error}"));
            let snapshot = json!({"resources":game.resources,"karma_kittens":game.karma_kittens,"religion":game.religion,"items":game.items,"effects":game.effects,"unlocked_tabs":game.unlocked_tabs});
            compare(&snapshot, &step.expected, &path, &mut errors);
            let encoded = save::encode(&game).unwrap();
            assert_eq!(
                save::encode(&save::decode(&encoded).unwrap()).unwrap(),
                encoded,
                "{path}"
            );
        }
    }
    assert!(errors.is_empty(), "{}", errors.join("\n"));
    assert!(
        rewards.into_iter().all(|covered| covered),
        "Every gift branch has a source characterization."
    );
}

#[test]
fn dates_are_validated_without_a_system_clock() {
    for (month, day) in [(0, 1), (13, 1), (1, 0), (2, 30), (4, 31), (12, 32)] {
        assert!(EldermassDate::new(month, day).is_none());
        assert!(serde_json::from_value::<EldermassDate>(json!({"month":month,"day":day})).is_err());
    }
    for (month, day, holiday) in [
        (2, 29, false),
        (12, 14, false),
        (12, 15, true),
        (12, 31, true),
        (1, 1, false),
    ] {
        let date = EldermassDate::new(month, day).unwrap();
        assert_eq!(date.is_eldermass(), holiday);
        assert_eq!(
            serde_json::from_value::<EldermassDate>(json!({"month":month,"day":day})).unwrap(),
            date
        );
    }
    let mut game = Game::default();
    let date = EldermassDate::new(12, 15).unwrap();
    assert_eq!(game.check_eldermass(date), Some(EldermassCheck::Received));
    assert_eq!(game.amount(Resource::ElderBox), 1.0);
    assert!(!game.resources[Resource::ElderBox].unlocked);
    assert_eq!(game.check_eldermass(date), None);
}
