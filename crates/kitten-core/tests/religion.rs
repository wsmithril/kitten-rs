#![recursion_limit = "256"]
#[macro_use]
mod support;
use kitten_core::content::{ReligionUpgrade as R, TranscendenceUpgrade as T, ZigguratUpgrade as Z};
use kitten_core::{Action, Game, ReligionBehavior, ReligiousUpgrade, Resource};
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
    let upgrades = R::ALL.into_iter().map(ReligiousUpgrade::Sun)
        .chain(Z::ALL.into_iter().map(ReligiousUpgrade::Ziggurat))
        .chain(T::ALL.into_iter().map(ReligiousUpgrade::Cryptotheology))
        .map(|upgrade| {
            let effects = match upgrade {
                ReligiousUpgrade::Sun(id) => id.effects(game),
                ReligiousUpgrade::Ziggurat(id) => id.effects(game),
                ReligiousUpgrade::Cryptotheology(id) => id.effects(game),
            };
            json!({"upgrade":upgrade,"prices":game.religious_prices(upgrade).iter().map(|p|p.amount).collect::<Vec<_>>(),"effects":effects})
        }).collect::<Vec<_>>();
    json!({"statistics":game.statistics,"achievements":game.achievements,"religion":game.religion,"levels":game.items.religion,"ziggurat":game.items.ziggurat,"transcendence":game.items.transcendence,"pacts":game.items.pacts,
        "resources":Resource::ALL.map(|id|game.amount(id)).as_slice(),"rates":Resource::ALL.map(|id|game.resources[id].rate).as_slice(),"capacities":Resource::ALL.map(|id|game.capacity(id)).as_slice(),
        "policies":game.items.policies,"queue":game.queue,"queue_eta":game.queue_eta_days(),"diplomacy":game.diplomacy,"skills":game.village.kittens.iter().map(|cat|cat.skills).collect::<Vec<_>>(),"pollution":game.pollution.amount,
        "queries":{"solar":game.solar_revolution_ratio(),"apocrypha":game.apocrypha_bonus(),"adore":game.adore_gain(1.01),"transcend":game.transcendence_price(),"debt_penalty":game.debt_penalty_ratio(),"corruption":game.corruption_rate(),"upgrades":upgrades}})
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
                if key != "pyramidRecoveryRatio" {
                    compare(&a[key], value, &format!("{path}.{key}"), errors);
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
fn religion_actions_caches_and_daily_rules_match_hosted_alpha() {
    let fixtures: Fixtures =
        serde_json::from_str(include_str!("fixtures/religion-alpha-r3.json")).unwrap();
    let mut errors = Vec::new();
    for scenario in fixtures.scenarios {
        let mut game = scenario.initial;
        let mut consumed = 0;
        for (index, step) in scenario.steps.into_iter().enumerate() {
            let label = format!("{} step {}", scenario.name, index + 1);
            let mut random = || {
                let value = scenario.draws[consumed % scenario.draws.len()];
                consumed += 1;
                value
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
fn religion_caches_resume_and_invalid_values_are_rejected() {
    let fixtures: Fixtures =
        serde_json::from_str(include_str!("fixtures/religion-alpha-r3.json")).unwrap();
    for prefix in [
        "pact_payment_quote",
        "corruption_leaves",
        "solar_revolution",
    ] {
        let mut game = fixtures
            .scenarios
            .iter()
            .find(|case| case.name.starts_with(prefix))
            .unwrap()
            .initial
            .clone();
        game.tick(&mut || 0.5);
        let mut resumed =
            kitten_core::save::decode(&kitten_core::save::encode(&game).unwrap()).unwrap();
        for _ in 0..61 {
            game.tick(&mut || 0.5);
            resumed.tick(&mut || 0.5);
            assert_persistent_eq!(game, resumed, "{prefix}");
        }
        for invalid in [f64::NAN, f64::INFINITY, -1.0] {
            let mut bad = game.clone();
            bad.religion.necrocorn_debt = invalid;
            assert!(kitten_core::save::encode(&bad).is_err());
            let mut bad = game.clone();
            bad.religion.corruption.as_mut().unwrap().per_tick = invalid;
            assert!(kitten_core::save::encode(&bad).is_err());
            let mut bad = game.clone();
            bad.religion.epiphany = invalid;
            assert!(kitten_core::save::encode(&bad).is_err());
        }
        let mut bad = game.clone();
        bad.religion.ziggurat_effects[0] = Some(std::collections::BTreeMap::from([(
            kitten_core::content::Effect::FaithMax,
            f64::NAN,
        )]));
        assert!(kitten_core::save::encode(&bad).is_err());
        let mut value = serde_json::to_value(&game).unwrap();
        value["religion"]["pact_effects"]
            .as_array_mut()
            .unwrap()
            .pop();
        assert!(serde_json::from_value::<Game>(value).is_err());
    }
}
