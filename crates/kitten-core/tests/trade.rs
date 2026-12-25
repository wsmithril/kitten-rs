#![recursion_limit = "256"]
#[macro_use]
mod support;
use kitten_core::{Action, Game, Job, JobBehavior, Resource, content::Race};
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
    draws: Vec<f64>,
    steps: Vec<Step>,
}
#[derive(Deserialize)]
struct Step {
    action: Option<Action>,
    ticks: Option<u32>,
    succeeds: Option<bool>,
    expected: Value,
    draws_consumed: usize,
}
fn snapshot(game: &Game) -> Value {
    json!({"statistics":game.statistics,"achievements":game.achievements,"unicorn_tears_unlocked":game.items.challenges[kitten_core::content::Challenge::UnicornTears as usize].unlocked,"diplomacy":game.diplomacy,"resources":Resource::ALL.map(|id|game.amount(id)).as_slice(),"conversions":Resource::ALL.map(|id|game.resources[id].conversion_rate).as_slice(),"rates":Resource::ALL.map(|id|game.resources[id].rate).as_slice(),"policies":game.items.policies,"queue":game.queue,"queue_eta":game.queue_eta_days(),"queue_sources":game.queue.sources,"ambassador_limit":Job::Ambassador.worker_limit(game),"jobs":game.village.kittens.iter().map(|cat|cat.job).collect::<Vec<_>>(),
 "queries":Race::ALL.map(|race|json!({"race":race,"standing":game.trade_standing(race),"volume":game.trade_volume(),"prices":game.trade_prices(race).iter().map(|price|price.amount).collect::<Vec<_>>(),"maximum":game.max_trades(race),"chances":game.trade_offers(race).iter().map(|offer|game.resource_trade_chance(race,*offer)).collect::<Vec<_>>()}))})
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
fn trade_embassies_and_ambassadors_match_alpha_and_random_draw_order() {
    let fixtures: Fixtures =
        serde_json::from_str(include_str!("fixtures/trade-alpha-r3.json")).unwrap();
    let mut errors = Vec::new();
    for scenario in fixtures.scenarios {
        let mut game = scenario.initial;
        let mut consumed = 0;
        for (index, step) in scenario.steps.into_iter().enumerate() {
            let label = format!("{} step {}", scenario.name, index + 1);
            let mut random = || {
                let draw = scenario.draws[consumed % scenario.draws.len()];
                consumed += 1;
                draw
            };
            if let Some(ticks) = step.ticks {
                for _ in 0..ticks {
                    game.tick(&mut random);
                }
            } else {
                let result = game.execute(step.action.unwrap(), &mut random);
                assert_eq!(
                    result.is_ok(),
                    step.succeeds.unwrap_or(true),
                    "{label} {result:?}"
                );
            }
            compare(&snapshot(&game), &step.expected, &label, &mut errors);
            if consumed != step.draws_consumed {
                errors.push(format!(
                    "{label}: draws Rust {consumed}, alpha {}",
                    step.draws_consumed
                ));
            }
            game.validate()
                .unwrap_or_else(|error| panic!("{label}: {error}"));
        }
    }
    assert!(errors.is_empty(), "{}", errors.join("\n"));
}

#[test]
fn diplomacy_caches_and_background_draw_state_resume_and_validate() {
    let fixture: Value =
        serde_json::from_str(include_str!("fixtures/trade-alpha-r3.json")).unwrap();
    let case = fixture["scenarios"]
        .as_array()
        .unwrap()
        .iter()
        .find(|case| {
            case["name"]
                .as_str()
                .unwrap()
                .starts_with("ambassador_many_workers")
        })
        .unwrap();
    let mut game: Game = serde_json::from_value(case["initial"].clone()).unwrap();
    game.tick(&mut || 0.01);
    assert!(game.village.fauna.iter().next().is_some());
    game.diplomacy.non_random_trades = 5.0;
    game.diplomacy.penalty_reset_days = 45;
    let mut resumed =
        kitten_core::save::decode(&kitten_core::save::encode(&game).unwrap()).unwrap();
    for _ in 0..61 {
        game.tick(&mut || 0.5);
        resumed.tick(&mut || 0.5);
        assert_persistent_eq!(game, resumed);
    }
    resumed.validate().unwrap();
    for invalid in [f64::NAN, f64::INFINITY, -1.0] {
        let mut bad = game.clone();
        bad.diplomacy.elders.energy = invalid;
        assert!(kitten_core::save::encode(&bad).is_err());
        let mut bad = game.clone();
        bad.diplomacy.ambassadors.effective.spice_chance = invalid;
        assert!(kitten_core::save::encode(&bad).is_err());
    }
    game.diplomacy.penalty_reset_days = 46;
    assert!(game.validate().is_err());
    assert!(
        serde_json::from_str::<Action>(
            r#"{"build_embassy":{"nation":"leviathans","amount":"all"}}"#
        )
        .is_err()
    );
}
