#[macro_use]
mod support;
use kitten_core::{
    Game,
    achievements::AwardCondition,
    content::{Achievement, Badge},
    statistics::{Statistic, StatisticScope},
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
    initial: Game,
    queries: Value,
    draw: f64,
    steps: Vec<Step>,
}
#[derive(Deserialize)]
struct Step {
    ticks: u32,
    achievements: Value,
    statistics: Value,
    queries: Value,
}
fn queries(game: &Game) -> Value {
    json!({"awards":Achievement::ALL.map(|id|json!({"id":id,"ordinary":id.is_earned(game),"star":id.star_is_earned(game)})),"badges":Badge::ALL.map(|id|json!({"id":id,"earned":id.is_earned(game)})),"lifetime":Statistic::LIFETIME.map(|id|id.value(game,StatisticScope::Lifetime).unwrap()),"current":Statistic::CURRENT_RUN.map(|id|id.value(game,StatisticScope::CurrentRun).unwrap())})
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
            for (key, v) in b {
                compare(&a[key], v, &format!("{path}.{key}"), errors);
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
fn achievements_badges_statistics_and_timer_match_alpha() {
    let fixtures: Fixtures =
        serde_json::from_str(include_str!("fixtures/achievements-alpha-r3.json")).unwrap();
    let mut errors = Vec::new();
    for case in fixtures.scenarios {
        let mut game = case.initial;
        compare(&queries(&game), &case.queries, &case.name, &mut errors);
        for (i, step) in case.steps.into_iter().enumerate() {
            for _ in 0..step.ticks {
                game.tick(&mut || case.draw);
            }
            let label = format!("{} step {}", case.name, i + 1);
            compare(
                &serde_json::to_value(&game.achievements).unwrap(),
                &step.achievements,
                &format!("{label}.awards"),
                &mut errors,
            );
            compare(
                &serde_json::to_value(&game.statistics).unwrap(),
                &step.statistics,
                &format!("{label}.statistics"),
                &mut errors,
            );
            compare(
                &queries(&game),
                &step.queries,
                &format!("{label}.queries"),
                &mut errors,
            );
            game.validate().unwrap_or_else(|e| panic!("{label}: {e}"));
        }
    }
    assert!(errors.is_empty(), "{}", errors.join("\n"));
}
#[test]
fn awards_and_statistics_resume_and_reject_invalid_values() {
    let mut game = Game::default();
    game.achievements.stars.insert(Achievement::SpaceOddity);
    game.achievements.visible = true;
    game.statistics.lifetime.resets = 50.0;
    game.tick(&mut || 0.01);
    assert!(game.achievements.hourglass_title);
    assert!(game.achievements.badges.contains(Badge::Lotus));
    let mut resumed =
        kitten_core::save::decode(&kitten_core::save::encode(&game).unwrap()).unwrap();
    for _ in 0..51 {
        game.tick(&mut || 0.5);
        resumed.tick(&mut || 0.5);
        assert_persistent_eq!(game, resumed);
    }
    assert!(!game.achievements.earned.contains(Achievement::SpaceOddity));
    for invalid in [f64::NAN, f64::INFINITY, -1.0] {
        let mut bad = game.clone();
        bad.statistics.lifetime.kittens_born = invalid;
        assert!(kitten_core::save::encode(&bad).is_err());
        let mut bad = game.clone();
        bad.statistics.current_run.trades = invalid;
        assert!(kitten_core::save::encode(&bad).is_err());
    }
    let mut value = serde_json::to_value(&game).unwrap();
    value["achievements"]["earned"] = json!(["unknown-award"]);
    assert!(serde_json::from_value::<Game>(value).is_err());
}
