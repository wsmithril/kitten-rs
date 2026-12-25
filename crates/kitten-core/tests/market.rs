use kitten_core::{Action, Building, Game, save};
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
    action: Option<Action>,
    ticks: Option<u32>,
    succeeds: Option<bool>,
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
            for (index, (a, b)) in a.iter().zip(b).enumerate() {
                compare(a, b, &format!("{path}[{index}]"), errors);
            }
        }
        _ if actual != expected => errors.push(format!("{path}: Rust {actual}, alpha {expected}")),
        _ => {}
    }
}

#[test]
fn market_cosmic_radiation_and_smelter_safety_match_alpha() {
    let fixture: Fixture =
        serde_json::from_str(include_str!("fixtures/market-alpha-r3.json")).unwrap();
    let mut errors = Vec::new();
    for scenario in fixture.scenarios {
        let mut game = scenario.initial;
        for (index, step) in scenario.steps.into_iter().enumerate() {
            let path = format!("{} step {}", scenario.name, index + 1);
            if let Some(ticks) = step.ticks {
                for _ in 0..ticks {
                    game.tick(&mut || 0.5);
                }
            }
            if let Some(action) = step.action {
                assert_eq!(
                    game.execute(action, &mut || 0.5).is_ok(),
                    step.succeeds.unwrap_or(true),
                    "{path}"
                );
            }
            game.validate()
                .unwrap_or_else(|error| panic!("{path}: {error}"));
            let snapshot = json!({"resources":game.resources,"settings":game.settings,"cosmic_radiation":game.cosmic_radiation,"market":game.market,
                "calendar":game.calendar,"smelter_active":game.active(Building::Smelter),"price":game.blackcoin_price(),"crash_price":game.blackcoin_crash_price()});
            compare(&snapshot, &step.expected, &path, &mut errors);
            let saved = save::encode(&game).unwrap();
            assert_eq!(
                save::encode(&save::decode(&saved).unwrap()).unwrap(),
                saved,
                "{path}"
            );
        }
    }
    assert!(errors.is_empty(), "{}", errors.join("\n"));
}

#[test]
fn invalid_cached_quotes_are_rejected_at_the_save_boundary() {
    for quote in [0.0, -1.0, f64::INFINITY, f64::NAN] {
        let mut game = Game::default();
        game.market.quote = quote;
        assert!(game.validate().is_err());
        assert!(save::encode(&game).is_err());
    }
}
