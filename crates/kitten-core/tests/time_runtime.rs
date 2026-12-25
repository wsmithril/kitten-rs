#[macro_use]
mod support;
use kitten_core::{
    BuildAmount, Game, HousingTarget, content::ChronoforgeUpgrade, save, time::TimeUpgrade,
};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
struct Fixtures {
    shatter_prices: Vec<ShatterContext>,
    upgrade_prices: Vec<UpgradeContext>,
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
    operation: Operation,
    succeeds: bool,
    expected: Value,
    housing_confirmation: Value,
}
#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Operation {
    Build {
        upgrade: TimeUpgrade,
        amount: BuildAmount,
    },
    Toggle(TimeUpgrade),
    Automate(ChronoforgeUpgrade),
    Fix(BuildAmount),
    Acceleration,
    GainFlux(u64),
    PauseAt(u64),
    ShatterTc(u64),
    ShatterHeat(u64),
    Ticks(u64),
    ClockAt(u64),
}
#[derive(Deserialize)]
struct ShatterContext {
    name: String,
    initial: Game,
    cases: Vec<PriceCase>,
}
#[derive(Deserialize)]
struct PriceCase {
    heat: f64,
    amount: u64,
    expected: Value,
}
#[derive(Deserialize)]
struct UpgradeContext {
    name: String,
    initial: Game,
    expected: Vec<UpgradeCase>,
}
#[derive(Deserialize)]
struct UpgradeCase {
    upgrade: TimeUpgrade,
    prices: Value,
    togglable: bool,
    can_sell: bool,
}
fn fixtures() -> Fixtures {
    serde_json::from_str(include_str!("fixtures/time-runtime-alpha-r3.json")).unwrap()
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
        (Value::Array(a), Value::Array(b)) if a.len() == b.len() => {
            for (i, (a, b)) in a.iter().zip(b).enumerate() {
                compare(a, b, &format!("{path}[{i}]"), errors);
            }
        }
        (Value::Object(a), Value::Object(b)) => {
            for (key, b) in b {
                compare(
                    a.get(key).unwrap_or(&Value::Null),
                    b,
                    &format!("{path}.{key}"),
                    errors,
                );
            }
        }
        _ if actual != expected => errors.push(format!("{path}: Rust {actual}, alpha {expected}")),
        _ => {}
    }
}

#[test]
fn shatter_price_includes_heat_dark_future_and_challenge_costs() {
    let mut errors = Vec::new();
    for context in fixtures().shatter_prices {
        let mut game = context.initial;
        for case in context.cases {
            game.time.heat = case.heat;
            compare(
                &serde_json::to_value(game.shatter_prices(case.amount)).unwrap(),
                &case.expected,
                &format!("{} heat {} amount {}", context.name, case.heat, case.amount),
                &mut errors,
            );
        }
    }
    assert!(errors.is_empty(), "{}", errors.join("\n"));
}

#[test]
fn time_upgrade_prices_flags_and_burned_paragon_discount_match_alpha() {
    let mut errors = Vec::new();
    for context in fixtures().upgrade_prices {
        for case in context.expected {
            compare(
                &serde_json::to_value(context.initial.time_upgrade_prices(case.upgrade)).unwrap(),
                &case.prices,
                &format!("{} {:?}", context.name, case.upgrade),
                &mut errors,
            );
            assert_eq!(
                context.initial.time_upgrade_togglable(case.upgrade),
                case.togglable,
                "{} {:?}",
                context.name,
                case.upgrade
            );
            assert!(!case.can_sell, "Time upgrades have no sell link.");
        }
    }
    assert!(errors.is_empty(), "{}", errors.join("\n"));
}

#[test]
fn time_building_controls_repair_flux_and_pause_match_alpha() {
    let mut errors = Vec::new();
    for scenario in fixtures().scenarios {
        let mut game = scenario.initial;
        game.validate()
            .unwrap_or_else(|error| panic!("{} initial: {error}", scenario.name));
        for (index, step) in scenario.steps.into_iter().enumerate() {
            let mut housing = None;
            let success = match step.operation {
                Operation::Build { upgrade, amount } => {
                    game.build_time_upgrade(upgrade, amount).is_ok()
                }
                Operation::Toggle(upgrade) => game.toggle_time_upgrade(upgrade).is_ok(),
                Operation::Automate(upgrade) => game.automate_time_upgrade(upgrade).is_ok(),
                Operation::Fix(amount) => game.fix_cryochambers(amount).is_ok(),
                Operation::Acceleration => {
                    game.toggle_time_acceleration();
                    true
                }
                Operation::GainFlux(elapsed) => {
                    game.gain_temporal_flux(elapsed);
                    true
                }
                Operation::PauseAt(now) => {
                    game.toggle_pause_at(now);
                    true
                }
                Operation::ShatterTc(amount) => {
                    match game.shatter_time_crystals(amount, &mut || 0.5) {
                        Ok(outcome) => {
                            housing = outcome.housing_confirmation;
                            true
                        }
                        Err(_) => false,
                    }
                }
                Operation::ShatterHeat(amount) => {
                    match game.shatter_using_heat(amount, &mut || 0.5) {
                        Ok(outcome) => {
                            housing = outcome.housing_confirmation;
                            true
                        }
                        Err(_) => false,
                    }
                }
                Operation::ClockAt(now) => {
                    let outcome = game.tick_at(now, &mut || 0.5);
                    housing = outcome.housing_confirmation;
                    true
                }
                Operation::Ticks(ticks) => {
                    for _ in 0..ticks {
                        let outcome = game.tick(&mut || 0.5);
                        housing = outcome.housing_confirmation.or(housing);
                    }
                    true
                }
            };
            let label = format!("{} step {}", scenario.name, index + 1);
            assert_eq!(success, step.succeeds, "{label}");
            let housing = match housing {
                Some(HousingTarget::Bonfire(id)) => json!({"bonfire":id}),
                Some(HousingTarget::Space(id)) => json!({"space":id}),
                Some(HousingTarget::VoidSpace(id)) => json!({"void_space":id}),
                None => Value::Null,
            };
            compare(
                &housing,
                &step.housing_confirmation,
                &format!("{label}.housing_confirmation"),
                &mut errors,
            );
            compare(
                &serde_json::to_value(&game).unwrap(),
                &step.expected,
                &label,
                &mut errors,
            );
            if let Err(error) = game.validate() {
                errors.push(format!("{label}: {error}"));
                break;
            }
            assert_persistent_eq!(
                save::decode(&save::encode(&game).unwrap()).unwrap(),
                game,
                "{label}"
            );
        }
    }
    assert!(errors.is_empty(), "{}", errors.join("\n"));
}

#[test]
fn time_heat_is_validated_and_clock_state_round_trips() {
    let mut game = Game::default();
    game.time.last_update_ms = Some(1_798_070_400_000);
    game.time.pause_started_ms = Some(1_798_070_399_000);
    game.time.redshift_enabled = true;
    game.time.redshift_gflops_enabled = true;
    game.time.heat = 123.5;
    assert_persistent_eq!(save::decode(&save::encode(&game).unwrap()).unwrap(), game);
    for invalid in [-1.0, f64::INFINITY, f64::NAN] {
        game.time.heat = invalid;
        assert!(game.validate().is_err());
    }
}

#[test]
fn stalled_offline_settlement_keeps_the_completed_frame_and_old_timestamp() {
    use kitten_core::{Resource, content::Effect};
    let mut game = Game {
        model_timer_phase: 1,
        ..Game::default()
    };
    game.calendar.day = 1.0;
    game.time.last_update_ms = Some(1_000_000);
    game.time.redshift_enabled = true;
    game.resources[Resource::Alicorn].amount = 1.0;
    game.religion.corruption_progress = 1.0;
    game.effects.insert(Effect::CorruptionRatio, 0.0001);
    game.effects.insert(Effect::NecrocornPerDay, -0.01);
    let mut frame_only = game.clone();
    frame_only.tick(&mut || 0.5);
    let outcome = game.tick_at(1_800_000, &mut || 0.5);
    assert_eq!(game, frame_only);
    assert!(
        outcome
            .messages
            .iter()
            .any(|message| message.contains("settlement stalled"))
    );
    game.validate().unwrap();
}

#[test]
fn loading_a_paused_game_awards_elapsed_flux_once_and_keeps_redshift_timestamp() {
    use kitten_core::{Resource, Tech};
    let mut game = Game::default();
    game.research.researched.insert(Tech::Calendar);
    game.time.last_update_ms = Some(10_000);
    game.paused = true;
    game.time.pause_started_ms = Some(20_000);
    assert_eq!(game.resume_saved_time(80_000), 5.0);
    assert_eq!(game.time.last_update_ms, Some(10_000));
    assert_eq!(game.time.pause_started_ms, Some(80_000));
    assert!(game.paused);
    let mut loaded = save::decode(&save::encode(&game).unwrap()).unwrap();
    assert_eq!(loaded.resume_saved_time(80_000), 0.0);
    loaded.toggle_pause_at(140_000);
    assert_eq!(loaded.amount(Resource::TemporalFlux), 10.0);
    assert_eq!(loaded.time.last_update_ms, Some(10_000));
    assert_eq!(loaded.time.pause_started_ms, None);
    assert!(!loaded.paused);
}

#[test]
fn loading_without_a_clock_or_with_a_future_clock_awards_no_flux() {
    use kitten_core::{Resource, Tech};
    let mut game = Game::default();
    game.research.researched.insert(Tech::Calendar);
    assert_eq!(game.resume_saved_time(10_000), 0.0);
    assert_eq!(game.time.last_update_ms, None);
    game.time.last_update_ms = Some(20_000);
    assert_eq!(game.resume_saved_time(10_000), 0.0);
    assert_eq!(game.amount(Resource::TemporalFlux), 0.0);
    assert_eq!(game.time.last_update_ms, Some(20_000));
}
