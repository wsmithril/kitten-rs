use kitten_core::{Action, Building, Game, Resource, Tech};
use serde::Deserialize;
use serde_json::Value;
use serde_json::json;

#[derive(Deserialize)]
struct Fixtures {
    baseline: String,
    scenarios: Vec<Scenario>,
}

#[derive(Deserialize)]
struct Scenario {
    name: String,
    random: f64,
    initial: Game,
    steps: Vec<Step>,
}

#[derive(Deserialize)]
struct Step {
    ticks: Option<u32>,
    action: Option<Action>,
    repeat: Option<u32>,
    succeeds: Option<bool>,
    expected: Value,
}

fn compare(actual: &Value, expected: &Value, field: &str, failures: &mut Vec<String>) {
    match (actual, expected) {
        (Value::Number(a), Value::Number(b)) => {
            if a.is_u64() && b.is_u64() {
                if a != b {
                    failures.push(format!("{field}: Rust {a}, alpha {b}"));
                }
                return;
            }
            let (a, b) = (a.as_f64().unwrap(), b.as_f64().unwrap());
            if (a - b).abs() > 1e-9_f64.max(b.abs() * 1e-12) {
                failures.push(format!("{field}: Rust {a}, alpha {b}"));
            }
        }
        (Value::Object(a), Value::Object(b)) => {
            for (key, value) in b {
                compare(&a[key], value, &format!("{field}.{key}"), failures);
            }
        }
        (Value::Array(a), Value::Array(b)) if a.len() >= b.len() => {
            for (index, (a, b)) in a.iter().zip(b).enumerate() {
                compare(a, b, &format!("{field}[{index}]"), failures);
            }
        }
        _ if actual != expected => {
            failures.push(format!("{field}: Rust {actual}, alpha {expected}"))
        }
        _ => {}
    }
}

fn snapshot(game: &Game) -> Value {
    let resources = [Resource::Catnip, Resource::Wood, Resource::Science];
    let buildings = [
        Building::Field,
        Building::Hut,
        Building::Library,
        Building::Barn,
    ];
    json!({
        "resources":resources.map(|id|game.resources[id].amount),
        "capacities":resources.map(|id|game.resources[id].capacity.unwrap_or(0.0)),
        "rates":resources.map(|id|game.resources[id].rate),
        "job_production":resources.map(|id|game.job_production(id)),
        "buildings":buildings.map(|id|game.buildings[id].count),
        "cached_buildings":[
            game.effect(kitten_core::content::Effect::CatnipPerTickBase) / 0.125,
            game.effect(kitten_core::content::Effect::MaxKittens) / 2.0,
            (game.effect(kitten_core::content::Effect::ScienceRatio) / 0.1).round(),
            (game.effect(kitten_core::content::Effect::CatnipMax) - 5000.0) / 5000.0,
        ],
        "building_unlocked":buildings.map(|id|game.buildings[id].unlocked),
        "researched":([Tech::Calendar,Tech::Agriculture].map(|id|game.research.researched.contains(id))),
        "kittens":game.village.kittens,"kitten_progress":game.village.growth_progress,
        "death_timeout":game.village.death_timeout,"dead_kittens":game.village.dead_kittens,
        "calendar":game.calendar,"ticks":game.ticks,"paused":game.paused,"observe_remaining":game.observe_remaining,
    })
}

#[test]
fn opening_actions_and_ticks_match_the_archived_alpha_engine() {
    let fixtures: Fixtures = serde_json::from_str(include_str!("fixtures/alpha-r3.json")).unwrap();
    assert_eq!(fixtures.baseline, "alpha-1.6.1.2-r3");
    let mut failures = Vec::new();
    for scenario in fixtures.scenarios {
        let mut game = scenario.initial;
        for (index, step) in scenario.steps.into_iter().enumerate() {
            let field = format!("{} step {}", scenario.name, index + 1);
            if let Some(ticks) = step.ticks {
                for _ in 0..ticks {
                    game.tick(&mut || scenario.random);
                }
            } else if let Some(action) = step.action {
                for _ in 0..step.repeat.unwrap_or(1) {
                    assert_eq!(
                        game.execute(action, &mut || 0.5).is_ok(),
                        step.succeeds.unwrap_or(true),
                        "{field}"
                    );
                }
            }
            compare(&snapshot(&game), &step.expected, &field, &mut failures);
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
