#[macro_use]
mod support;
use kitten_core::{
    Game, TimeUpgradeBehavior,
    content::{Challenge, ChronoforgeUpgrade as C, Effect, TranscendenceUpgrade, VoidUpgrade as V},
    flags::QueueSourceSet,
    save,
    state::Effects,
    time::ShatterMode,
};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
struct Fixtures {
    scenarios: Vec<Scenario>,
    presses: Vec<PressContext>,
    modes: Vec<Mode>,
    runtime: Vec<Runtime>,
}
#[derive(Deserialize)]
struct Scenario {
    name: String,
    initial: Game,
    expected: Vec<Expected>,
}
#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Kind {
    Chronoforge,
    VoidSpace,
}
#[derive(Deserialize)]
struct Expected {
    kind: Kind,
    id: String,
    effects: Effects,
    contributions: Effects,
    active: i64,
    automation: Option<bool>,
    price_ratio: f64,
    sources: QueueSourceSet,
    time: Value,
}
#[derive(Deserialize)]
struct PressContext {
    initial: Game,
    cases: Vec<PressCase>,
}
#[derive(Deserialize)]
struct PressCase {
    completions: u32,
    blazar: u32,
    automation: Option<bool>,
    expected_automation: Option<bool>,
    price_ratio: f64,
    effects: Effects,
}
#[derive(Deserialize)]
struct Mode {
    initial: Game,
    expected_mode: ShatterMode,
    expected_automation: Option<bool>,
}
#[derive(Deserialize)]
struct Runtime {
    name: String,
    initial: Game,
    steps: Vec<Step>,
}
#[derive(Deserialize)]
struct Step {
    ticks: u32,
    time: Value,
    chronoforge: Value,
    void_space: Value,
}
fn fixtures() -> Fixtures {
    serde_json::from_str(include_str!("fixtures/time-alpha-r3.json")).unwrap()
}
fn close(actual: f64, expected: f64, label: &str) {
    assert!(
        (actual - expected).abs() <= 1e-9_f64.max(expected.abs() * 1e-12),
        "{label}: Rust {actual}, alpha {expected}"
    );
}
fn compare(actual: &Value, expected: &Value, label: &str) {
    match (actual, expected) {
        (Value::Number(a), Value::Number(b)) => {
            close(a.as_f64().unwrap(), b.as_f64().unwrap(), label)
        }
        (Value::Object(a), Value::Object(b)) => {
            for (key, value) in b {
                compare(&a[key], value, &format!("{label}.{key}"));
            }
        }
        (Value::Array(a), Value::Array(b)) if a.len() == b.len() => {
            for (i, (a, b)) in a.iter().zip(b).enumerate() {
                compare(a, b, &format!("{label}[{i}]"));
            }
        }
        _ => assert_eq!(actual, expected, "{label}"),
    }
}

#[test]
fn time_effects_providers_and_construction_caches_match_alpha() {
    for case in fixtures().scenarios {
        let mut game = case.initial;
        for expected in case.expected {
            let label = format!("{} {}", case.name, expected.id);
            let actual = match expected.kind {
                Kind::Chronoforge => {
                    let id: C = serde_json::from_value(json!(expected.id)).unwrap();
                    id.recalculate(&mut game);
                    assert_eq!(i64::from(game.item_on(id)), expected.active, "{label}");
                    assert_eq!(
                        game.items.chronoforge[id as usize].automation, expected.automation,
                        "{label}"
                    );
                    close(id.price_ratio(&game), expected.price_ratio, &label);
                    for (effect, value) in expected.contributions {
                        close(
                            id.effect_contribution(&game, effect),
                            value,
                            &format!("{label} {effect:?}"),
                        );
                    }
                    id.effects(&game).into_owned()
                }
                Kind::VoidSpace => {
                    let id: V = serde_json::from_value(json!(expected.id)).unwrap();
                    id.recalculate(&mut game);
                    assert_eq!(game.item_on(id), expected.active, "{label}");
                    for (effect, value) in expected.contributions {
                        close(
                            id.effect_contribution(&game, effect),
                            value,
                            &format!("{label} {effect:?}"),
                        );
                    }
                    id.effects(&game).into_owned()
                }
            };
            compare(
                &serde_json::to_value(actual).unwrap(),
                &serde_json::to_value(expected.effects).unwrap(),
                &label,
            );
            compare(
                &serde_json::to_value(&game.time).unwrap(),
                &expected.time,
                &format!("{label}.time"),
            );
            assert_eq!(game.queue.sources, expected.sources, "{label}");
        }
        game.validate()
            .unwrap_or_else(|e| panic!("{}: {e}", case.name));
        assert_persistent_eq!(save::decode(&save::encode(&game).unwrap()).unwrap(), game);
    }
}

#[test]
fn temporal_press_automation_prices_and_shatter_modes_match_alpha() {
    for context in fixtures().presses {
        let mut game = context.initial;
        for case in context.cases {
            game.items.challenges[Challenge::N1000Years as usize].completions = case.completions;
            game.items.transcendence[TranscendenceUpgrade::Blazar as usize].count = case.blazar;
            game.items.transcendence[TranscendenceUpgrade::Blazar as usize].active = case.blazar;
            game.items.chronoforge[C::TemporalPress as usize].automation = case.automation;
            C::TemporalPress.recalculate(&mut game);
            assert_eq!(
                game.items.chronoforge[C::TemporalPress as usize].automation,
                case.expected_automation
            );
            assert_eq!(C::TemporalPress.effects(&game).as_ref(), &case.effects);
            assert_eq!(C::TemporalPress.price_ratio(&game), case.price_ratio);
        }
    }
    for case in fixtures().modes {
        let mut game = case.initial;
        C::TemporalAccelerator.recalculate(&mut game);
        assert_eq!(game.time.shatter_mode, case.expected_mode);
        assert_eq!(
            game.items.chronoforge[C::TemporalAccelerator as usize].automation,
            case.expected_automation
        );
        assert_persistent_eq!(save::decode(&save::encode(&game).unwrap()).unwrap(), game);
    }
}

#[test]
fn time_per_tick_effect_updates_match_alpha_and_resume() {
    for case in fixtures().runtime {
        let mut game = case.initial;
        let mut resumed = save::decode(&save::encode(&game).unwrap()).unwrap();
        for (i, step) in case.steps.into_iter().enumerate() {
            for _ in 0..step.ticks {
                game.tick(&mut || 0.5);
                resumed.tick(&mut || 0.5);
            }
            let label = format!("{} step {}", case.name, i + 1);
            compare(
                &serde_json::to_value(&game.time).unwrap(),
                &step.time,
                &label,
            );
            compare(
                &serde_json::to_value(game.items.chronoforge).unwrap(),
                &step.chronoforge,
                &label,
            );
            compare(
                &serde_json::to_value(game.items.void_space).unwrap(),
                &step.void_space,
                &label,
            );
            game.validate().unwrap_or_else(|e| panic!("{label}: {e}"));
            assert_persistent_eq!(game, resumed, "{label}");
            resumed = save::decode(&save::encode(&game).unwrap()).unwrap();
        }
    }
}

#[test]
fn time_effect_cache_rejects_unknown_and_non_finite_values() {
    let mut game = Game::default();
    game.effects.insert(Effect::HeatMaxExpansion, f64::NAN);
    C::BlastFurnace.recalculate(&mut game);
    game.effects.remove(&Effect::HeatMaxExpansion);
    assert!(save::encode(&game).is_err());
    for bad in [json!({"unknownEffect":1}), json!({"heatMax":null})] {
        let mut value = serde_json::to_value(Game::default()).unwrap();
        value["time"]["chronoforge_effects"][0] = bad;
        assert!(serde_json::from_value::<Game>(value).is_err());
    }
    for ratio in [0.0, 1.0, 1.2] {
        let mut value = serde_json::to_value(Game::default()).unwrap();
        value["time"]["temporal_press_price_ratio"] = json!(ratio);
        let game: Game = serde_json::from_value(value).unwrap();
        assert!(save::encode(&game).is_err());
    }
}
