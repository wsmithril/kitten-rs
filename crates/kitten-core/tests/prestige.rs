#![recursion_limit = "256"]
#[macro_use]
mod support;
use kitten_core::content::{Challenge, Effect};
use kitten_core::{Action, Building, Game, Resource};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
struct Fixtures {
    ratios: Vec<RatioContext>,
    rewards: Vec<RewardCase>,
    scenarios: Vec<Scenario>,
}
#[derive(Deserialize)]
struct RatioContext {
    name: String,
    initial: Game,
    cases: Vec<RatioCase>,
}
#[derive(Deserialize)]
struct RatioCase {
    paragon: f64,
    burned: f64,
    year: u64,
    expected: Value,
}
#[derive(Deserialize)]
struct RewardCase {
    anarchy: bool,
    scaling: f64,
    kittens: f64,
    karma_kittens: f64,
    previous_karma: f64,
    expected: Value,
    bonus: Value,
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
fn query(game: &Game) -> Value {
    json!({"production":game.paragon_production_ratio(),"storage":game.paragon_storage_ratio(),"rewards":game.reset_rewards(),"bonus":game.reset_bonus()})
}
fn snapshot(game: &Game) -> Value {
    json!({"statistics":game.statistics,"achievements":game.achievements,"queries":query(game),"resources":game.resources,"rates":Resource::ALL.map(|id|game.resources[id].rate).as_slice(),"perks":game.items.perks,"policies":game.items.policies,
    "buildings":game.buildings,"workshop_capacities":game.workshop_capacities,"queue":game.queue,"religion":game.religion,"karma_kittens":game.karma_kittens,
    "building_prices":Building::ALL.map(|id|game.building_prices(id).iter().map(|p|p.amount).collect::<Vec<_>>()).as_slice()})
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
fn paragon_reset_rewards_and_metaphysics_match_alpha() {
    let fixtures: Fixtures =
        serde_json::from_str(include_str!("fixtures/prestige-alpha-r3.json")).unwrap();
    let mut errors = Vec::new();
    for context in fixtures.ratios {
        let mut game = context.initial;
        for case in context.cases {
            game.resources[Resource::Paragon].amount = case.paragon;
            game.resources[Resource::BurnedParagon].amount = case.burned;
            game.calendar.year = case.year;
            compare(
                &query(&game),
                &case.expected,
                &format!(
                    "{} Paragon {} Burned {} year {}",
                    context.name, case.paragon, case.burned, case.year
                ),
                &mut errors,
            );
        }
    }
    for case in fixtures.rewards {
        let mut game = Game::default();
        game.resources[Resource::Paragon].amount = 199.0;
        game.resources[Resource::BurnedParagon].amount = 100.0;
        game.resources[Resource::Kittens].amount = case.kittens;
        game.resources[Resource::Karma].amount = case.previous_karma;
        game.karma_kittens = case.karma_kittens;
        game.items.challenges[Challenge::Anarchy as usize].completions = u32::from(case.anarchy);
        game.effects.insert(Effect::SimScalingRatio, case.scaling);
        let label = format!(
            "Reset {} kittens {} Karma anarchy {} scaling {}",
            case.kittens, case.karma_kittens, case.anarchy, case.scaling
        );
        compare(
            &serde_json::to_value(game.reset_rewards()).unwrap(),
            &case.expected,
            &label,
            &mut errors,
        );
        compare(
            &serde_json::to_value(game.reset_bonus()).unwrap(),
            &case.bonus,
            &format!("{label} bonus"),
            &mut errors,
        );
    }
    for scenario in fixtures.scenarios {
        let mut game = scenario.initial;
        for (index, step) in scenario.steps.into_iter().enumerate() {
            let label = format!("{} step {}", scenario.name, index + 1);
            if let Some(ticks) = step.ticks {
                for _ in 0..ticks {
                    game.tick(&mut || 0.5);
                }
            } else {
                let result = game.execute(step.action.unwrap(), &mut || 0.5);
                assert_eq!(
                    result.is_ok(),
                    step.succeeds.unwrap_or(true),
                    "{label} {result:?}"
                );
            }
            compare(&snapshot(&game), &step.expected, &label, &mut errors);
            game.validate()
                .unwrap_or_else(|error| panic!("{label}: {error}"));
        }
    }
    assert!(errors.is_empty(), "{}", errors.join("\n"));
}

#[test]
fn perk_purchase_resumes_without_refreshing_saved_effect_caches() {
    use kitten_core::content::{Perk, Purchase};
    let fixtures: Fixtures =
        serde_json::from_str(include_str!("fixtures/prestige-alpha-r3.json")).unwrap();
    let mut game = fixtures
        .scenarios
        .into_iter()
        .find(|case| case.name == "purchase_malkuth")
        .unwrap()
        .initial;
    game.execute(Action::Purchase(Purchase::Perk(Perk::Malkuth)), &mut || 0.5)
        .unwrap();
    let mut resumed =
        kitten_core::save::decode(&kitten_core::save::encode(&game).unwrap()).unwrap();
    assert_persistent_eq!(game, resumed);
    let before = game.clone();
    assert!(
        game.execute(Action::Purchase(Purchase::Perk(Perk::Malkuth)), &mut || 0.5)
            .is_err()
    );
    assert_eq!(game, before);
    for _ in 0..61 {
        game.tick(&mut || 0.5);
        resumed.tick(&mut || 0.5);
        assert_persistent_eq!(game, resumed);
    }
}

#[test]
fn paragon_burn_rejects_overflow_before_spending() {
    let mut game = Game::default();
    game.resources[Resource::Paragon].amount = f64::MAX;
    game.resources[Resource::BurnedParagon].amount = f64::MAX;
    let before = game.clone();
    assert!(game.execute(Action::BurnParagon, &mut || 0.5).is_err());
    assert_eq!(game, before);
    assert!(kitten_core::save::encode(&game).is_ok());
}
