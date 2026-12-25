#[macro_use]
mod support;
use kitten_core::{
    Action, Building, ChallengeBehavior, Game, Resource, Tech,
    content::{Challenge, Effect, Purchase, Upgrade},
    save,
    state::Effects,
};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
struct Fixtures {
    effects: Vec<EffectContext>,
    prices: Vec<PriceContext>,
    scenarios: Vec<Scenario>,
}
#[derive(Deserialize)]
struct EffectContext {
    name: String,
    initial: Game,
    cases: Vec<EffectCase>,
}
#[derive(Deserialize)]
struct EffectCase {
    challenge: Challenge,
    active: bool,
    count: u32,
    effects: Effects,
    contributions: Effects,
}
#[derive(Deserialize)]
struct PriceContext {
    name: String,
    initial: Game,
    expected: Value,
}
#[derive(Deserialize)]
struct Scenario {
    name: String,
    draw: f64,
    initial: Game,
    steps: Vec<Step>,
}
#[derive(Deserialize)]
struct Step {
    ticks: Option<u32>,
    action: Option<Action>,
    expected: Value,
}
fn fixtures() -> Fixtures {
    serde_json::from_str(include_str!("fixtures/challenges-alpha-r3.json")).unwrap()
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
fn challenge_effect_callbacks_and_stacking_match_alpha() {
    let mut errors = Vec::new();
    for context in fixtures().effects {
        let mut game = context.initial;
        for case in context.cases {
            let state = &mut game.items.challenges[case.challenge as usize];
            state.active = case.active;
            state.completions = case.count;
            case.challenge.recalculate(&mut game);
            let label = format!(
                "{} {:?} {} {}",
                context.name, case.challenge, case.active, case.count
            );
            compare(
                &serde_json::to_value(case.challenge.effects(&game).as_ref()).unwrap(),
                &serde_json::to_value(case.effects).unwrap(),
                &label,
                &mut errors,
            );
            for (effect, expected) in case.contributions {
                compare(
                    &json!(case.challenge.effect_contribution(&game, effect)),
                    &json!(expected),
                    &format!("{label} {effect:?}"),
                    &mut errors,
                );
            }
        }
        game.validate().unwrap();
        assert_persistent_eq!(save::decode(&save::encode(&game).unwrap()).unwrap(), game);
    }
    assert!(errors.is_empty(), "{}", errors.join("\n"));
}

#[test]
fn challenge_prices_match_all_technology_and_workshop_recipes() {
    let mut errors = Vec::new();
    for case in fixtures().prices {
        let g = case.initial;
        let expected_buildings = case.expected["buildings"].as_array().unwrap();
        let buildings: Vec<_> = expected_buildings
            .iter()
            .map(|row| {
                let id: Building = serde_json::from_value(row["id"].clone()).unwrap();
                json!({"id":id,"prices":g.building_prices(id)})
            })
            .collect();
        let actual = json!({
            "buildings":buildings,
            "science":Tech::ALL.map(|id|g.research_prices(id)).as_slice(),
            "workshop":Upgrade::ALL.map(|id|g.item_prices(Purchase::Upgrade(id))).as_slice(),
        });
        compare(&actual, &case.expected, &case.name, &mut errors);
    }
    assert!(errors.is_empty(), "{}", errors.join("\n"));
}

fn snapshot(g: &Game) -> Value {
    json!({"challenges":g.challenges,"progress":g.items.challenges,"resources":g.resources,
        "achievements":g.achievements,"had_hunters":g.village.had_hunters,"pollution":g.pollution,
        "policies":g.items.policies,"upgrades":g.items.upgrades,
        "season":g.current_season().name().to_lowercase(),"weather":g.calendar.weather,"happiness":g.village.happiness})
}

#[test]
fn challenge_completion_prices_and_daily_limits_match_alpha_and_resume() {
    let mut errors = Vec::new();
    for case in fixtures().scenarios {
        let mut game = case.initial;
        let mut resumed = save::decode(&save::encode(&game).unwrap()).unwrap();
        for (i, step) in case.steps.into_iter().enumerate() {
            if let Some(ticks) = step.ticks {
                for _ in 0..ticks {
                    game.tick(&mut || case.draw);
                    resumed.tick(&mut || case.draw);
                }
            } else if let Some(action) = step.action {
                let copy: Action =
                    serde_json::from_value(serde_json::to_value(action).unwrap()).unwrap();
                game.execute(action, &mut || case.draw)
                    .unwrap_or_else(|e| panic!("{}: {e}", case.name));
                resumed.execute(copy, &mut || case.draw).unwrap();
            }
            let label = format!("{} step {}", case.name, i + 1);
            compare(&snapshot(&game), &step.expected, &label, &mut errors);
            game.validate().unwrap_or_else(|e| panic!("{label}: {e}"));
            assert_persistent_eq!(game, resumed, "{label}");
            resumed = save::decode(&save::encode(&game).unwrap()).unwrap();
        }
    }
    assert!(errors.is_empty(), "{}", errors.join("\n"));
}

#[test]
fn challenge_cache_rejects_non_finite_effects_and_unknown_identifiers() {
    for value in [f64::INFINITY, f64::NEG_INFINITY, f64::NAN] {
        let mut game = Game::default();
        game.items.challenges[Challenge::Pacifism as usize].completions = 1;
        game.buildings[Building::Tradepost].effects = Some([(Effect::TradeRatio, value)].into());
        Challenge::Pacifism.recalculate(&mut game);
        assert!(save::encode(&game).is_err());
    }
    let mut value = serde_json::to_value(Game::default()).unwrap();
    value["challenges"]["effects"][0] = json!({"unknownEffect":1});
    assert!(serde_json::from_value::<Game>(value).is_err());
    let mut game = Game::default();
    game.resources[Resource::Paragon].amount = 1.0;
    Challenge::UnicornTears.recalculate(&mut game);
    assert_persistent_eq!(save::decode(&save::encode(&game).unwrap()).unwrap(), game);
}
