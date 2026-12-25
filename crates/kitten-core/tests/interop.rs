use kitten_core::{
    Game,
    interop::{self, InteropError, WebSaveNotice},
    save,
};
use serde::Deserialize;
use serde_json::Value;
use std::{
    io::Write,
    process::{Command, Stdio},
};
#[derive(Deserialize)]
struct Fixtures {
    scenarios: Vec<Scenario>,
}
#[derive(Deserialize)]
struct Scenario {
    name: String,
    initial: Game,
    json: String,
    base64: String,
    utf16: String,
    now_ms: u64,
    export_now_ms: u64,
    expected: Value,
    expected_export: Value,
    steps: Vec<Step>,
    check_export: bool,
}
#[derive(Deserialize)]
struct Step {
    ticks: u64,
    expected: Value,
}
fn fixtures() -> Fixtures {
    serde_json::from_str(include_str!("fixtures/interop-alpha-r3.json")).unwrap()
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
            for (index, (a, b)) in a.iter().zip(b).enumerate() {
                compare(a, b, &format!("{path}[{index}]"), errors)
            }
        }
        (Value::Object(a), Value::Object(b)) => {
            for (key, b) in b {
                compare(
                    a.get(key).unwrap_or(&Value::Null),
                    b,
                    &format!("{path}.{key}"),
                    errors,
                )
            }
        }
        _ if actual != expected => errors.push(format!("{path}: Rust {actual}, alpha {expected}")),
        _ => {}
    }
}
#[test]
fn web_json_base64_and_utf16_load_and_continue_like_the_archived_engine() {
    let mut errors = Vec::new();
    for scenario in fixtures().scenarios {
        let imported = interop::import_web_save(&scenario.json, scenario.now_ms)
            .unwrap_or_else(|e| panic!("{}: {e}", scenario.name));
        for encoded in [&scenario.base64, &scenario.utf16] {
            let game = interop::import_web_save(encoded, scenario.now_ms)
                .unwrap_or_else(|e| panic!("{} compressed: {e}", scenario.name))
                .game;
            assert_eq!(game, imported.game, "{} encoding", scenario.name);
        }
        let mut game = imported.game;
        compare(
            &serde_json::to_value(&game).unwrap(),
            &scenario.expected,
            &scenario.name,
            &mut errors,
        );
        assert_eq!(save::decode(&save::encode(&game).unwrap()).unwrap(), game);
        for (index, step) in scenario.steps.into_iter().enumerate() {
            for _ in 0..step.ticks {
                game.tick_at(scenario.now_ms, &mut || 0.5);
            }
            compare(
                &serde_json::to_value(&game).unwrap(),
                &step.expected,
                &format!("{} step {}", scenario.name, index + 1),
                &mut errors,
            );
        }
    }
    assert!(errors.is_empty(), "{}", errors.join("\n"));
}
fn load_in_source(text: &str, now_ms: u64) -> Value {
    let script =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/interop-fixtures.cjs");
    let mut child = Command::new("node")
        .arg(script)
        .arg("--load")
        .arg(now_ms.to_string())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("Node is required for archived-engine web export validation");
    child
        .stdin
        .take()
        .unwrap()
        .write_all(text.as_bytes())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}
#[test]
fn native_exports_are_loaded_by_a_fresh_original_engine() {
    let mut errors = Vec::new();
    for scenario in fixtures()
        .scenarios
        .into_iter()
        .filter(|scenario| scenario.check_export)
    {
        let before = scenario.initial.clone();
        let json = interop::export_web_json(&scenario.initial, scenario.export_now_ms).unwrap();
        let compressed =
            interop::export_web_save(&scenario.initial, scenario.export_now_ms).unwrap();
        assert_eq!(scenario.initial, before, "{} export is pure", scenario.name);
        for text in [&json.data, &compressed.data] {
            compare(
                &load_in_source(text, scenario.export_now_ms),
                &scenario.expected_export,
                &format!("{} export", scenario.name),
                &mut errors,
            );
        }
    }
    assert!(errors.is_empty(), "{}", errors.join("\n"));
}
#[test]
fn malformed_unknown_and_unrepresented_web_data_is_rejected() {
    for text in [
        "",
        "invalid",
        "N4Ig",
        "{}",
        r#"{"saveVersion":16}"#,
        r#"{"saveVersion":15,"resources":[{"name":"futureResource","value":1}]}"#,
        r#"{"saveVersion":15,"village":{"kittens":[],"loadouts":[{"title":17}]}}"#,
        r#"{"saveVersion":15,"village":{"map":{"hqLevel":1}}}"#,
        r#"{"saveVersion":15,"void":{"faction":"future"}}"#,
    ] {
        assert!(interop::import_web_save(text, 1000).is_err(), "{text}");
    }
    assert!(matches!(
        interop::import_web_save(&" ".repeat(16 * 1024 * 1024 + 1), 1000),
        Err(InteropError::TooLarge)
    ));
}
#[test]
fn export_notices_explain_the_web_persistence_boundary() {
    use kitten_core::content::{Challenge, ChronoforgeUpgrade};
    let mut game = Game {
        paused: true,
        ..Game::default()
    };
    game.items.challenges[Challenge::Anarchy as usize].pending = true;
    game.items.chronoforge[ChronoforgeUpgrade::BlastFurnace as usize].automation = Some(true);
    let exported = interop::export_web_json(&game, 1000).unwrap();
    for notice in [
        WebSaveNotice::PendingChallengesCleared,
        WebSaveNotice::PauseCleared,
        WebSaveNotice::FurnaceAutomationStopped,
    ] {
        assert!(exported.notices.contains(&notice));
    }
    assert!(game.paused);
    assert!(game.items.challenges[Challenge::Anarchy as usize].pending);
}

#[test]
fn web_round_trip_reassigns_gapped_kitten_ids_and_keeps_the_leader() {
    use kitten_core::Leadership;
    let scenario = fixtures()
        .scenarios
        .into_iter()
        .find(|scenario| scenario.name == "population")
        .unwrap();
    let mut game = scenario.initial;
    for kitten in &mut game.village.kittens {
        kitten.id.0 += 100;
    }
    game.village.next_kitten_id += 100;
    game.village.leader = match game.village.leader {
        Leadership::Appointed(mut id) => {
            id.0 += 100;
            Leadership::Appointed(id)
        }
        Leadership::Retained(mut id) => {
            id.0 += 100;
            Leadership::Retained(id)
        }
        Leadership::Vacant => Leadership::Vacant,
    };
    let exported = interop::export_web_json(&game, scenario.export_now_ms).unwrap();
    let imported = interop::import_web_save(&exported.data, scenario.export_now_ms)
        .unwrap()
        .game;
    assert!(
        imported
            .village
            .kittens
            .iter()
            .enumerate()
            .all(|(index, kitten)| kitten.id.0 == index as u64)
    );
    assert_eq!(
        imported
            .leader()
            .map(|kitten| (&kitten.name, &kitten.surname)),
        game.leader().map(|kitten| (&kitten.name, &kitten.surname))
    );
    let mut errors = Vec::new();
    compare(
        &serde_json::to_value(imported).unwrap(),
        &load_in_source(&exported.data, scenario.export_now_ms),
        "gapped kitten IDs",
        &mut errors,
    );
    assert!(errors.is_empty(), "{}", errors.join("\n"));
}
