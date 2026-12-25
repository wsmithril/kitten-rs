use kitten_core::{
    Action, Game, Resource,
    content::{Pact, VoidUpgrade},
    save,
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
    steps: Vec<Step>,
}
#[derive(Deserialize)]
struct Step {
    ticks: Option<u32>,
    op: Option<Value>,
    succeeds: Option<bool>,
    expected: Value,
    draws_consumed: usize,
}

fn snapshot(game: &Game) -> Value {
    let resources: Vec<_> = Resource::ALL
        .into_iter()
        .map(|id| {
            let row = &game.resources[id];
            json!({"amount":row.amount,"capacity":row.capacity,"rate":row.rate})
        })
        .collect();
    let mut buildings = serde_json::to_value(&game.buildings).unwrap();
    for row in buildings.as_array_mut().unwrap() {
        row.as_object_mut().unwrap().remove("cached_count");
        row["effects"]
            .as_object_mut()
            .unwrap()
            .retain(|_, value| value.as_f64() != Some(0.0));
    }
    json!({
        "resources":resources,"buildings":buildings,"items":game.items,
        "effects":game.effects.iter().filter(|(_,v)|**v!=0.0).collect::<std::collections::BTreeMap<_,_>>(),"energy":game.energy,"religion":game.religion,
        "diplomacy":game.diplomacy,"time":game.time,"space":game.space,
        "statistics":game.statistics,"iron_will":game.iron_will,"queue":game.queue,"challenges":game.challenges,"run_origin":game.run_origin,
        "housing":{"base":game.village.base_housing_limit,"sim":game.village.housing_limit},
        "remaining_ticks":game.undo.remaining_ticks(),
    })
}
fn compare(actual: &Value, expected: &Value, label: &str, errors: &mut Vec<String>) {
    match (actual, expected) {
        (Value::Number(a), Value::Number(b)) => {
            let (a, b) = (a.as_f64().unwrap(), b.as_f64().unwrap());
            if (a - b).abs() > 1e-10 * a.abs().max(b.abs()).max(1.0) {
                errors.push(format!("{label}: Rust {a}, alpha {b}"));
            }
        }
        (Value::Array(a), Value::Array(b)) if a.len() == b.len() => {
            for (i, (a, b)) in a.iter().zip(b).enumerate() {
                compare(a, b, &format!("{label}[{i}]"), errors);
            }
        }
        (Value::Object(a), Value::Object(b)) => {
            for (key, b) in b {
                compare(
                    a.get(key).unwrap_or(&Value::Null),
                    b,
                    &format!("{label}.{key}"),
                    errors,
                );
            }
            for key in a.keys().filter(|key| !b.contains_key(*key)) {
                errors.push(format!("{label}.{key}: unexpected Rust {}", a[key]));
            }
        }
        _ if actual != expected => errors.push(format!("{label}: Rust {actual}, alpha {expected}")),
        _ => {}
    }
}
fn operate(game: &mut Game, op: Value, random: &mut impl FnMut() -> f64) -> bool {
    if let Some(amount) = op.get("gather_many") {
        for _ in 0..amount.as_u64().unwrap() {
            game.execute(Action::Gather, random).unwrap();
        }
        return true;
    }
    if let Some(mode) = op.get("reset") {
        *game = game
            .prepare_reset_at(
                if mode == "normal" {
                    kitten_core::ResetMode::Normal
                } else {
                    kitten_core::ResetMode::Challenges
                },
                1_798_070_400_000,
            )
            .unwrap();
        return true;
    }
    if let Some(value) = op.get("spend") {
        let id: Resource = serde_json::from_value(value["resource"].clone()).unwrap();
        game.resources[id].amount = (game.amount(id) - value["amount"].as_f64().unwrap()).max(0.0);
        return true;
    }
    if let Some(value) = op.get("set_resource") {
        let id: Resource = serde_json::from_value(value["resource"].clone()).unwrap();
        game.resources[id].amount = value["amount"].as_f64().unwrap();
        return true;
    }
    match op.as_str() {
        Some("clear_worship") => {
            game.religion.worship = 0.0;
            return true;
        }
        Some("clear_epiphany") => {
            game.religion.epiphany = 0.0;
            return true;
        }
        Some("fracture") => {
            let row = &mut game.items.pacts[Pact::Fractured as usize];
            row.count = 1;
            row.active = 1;
            return true;
        }
        _ => {}
    }
    let action: Action = serde_json::from_value(op).unwrap();
    game.execute_at(action, 1_798_070_400_000, random).is_ok()
}

#[test]
fn reversible_controllers_and_expiration_match_alpha() {
    let fixtures: Fixtures =
        serde_json::from_str(include_str!("fixtures/undo-alpha-r3.json")).unwrap();
    let mut errors = Vec::new();
    for case in fixtures.scenarios {
        let mut game = case.initial;
        let mut draws = 0;
        for (i, step) in case.steps.into_iter().enumerate() {
            let label = format!("{} step {}", case.name, i + 1);
            if let Some(ticks) = step.ticks {
                for _ in 0..ticks {
                    game.tick(&mut || {
                        draws += 1;
                        0.5
                    });
                }
            } else if let Some(op) = step.op {
                assert_eq!(
                    operate(&mut game, op, &mut || {
                        draws += 1;
                        0.5
                    }),
                    step.succeeds.unwrap_or(true),
                    "{label}"
                );
            }
            compare(&snapshot(&game), &step.expected, &label, &mut errors);
            assert_eq!(draws, step.draws_consumed, "{label} RNG draws");
            game.validate().unwrap_or_else(|e| panic!("{label}: {e}"));
            let encoded = save::encode(&game).unwrap();
            let loaded = save::decode(&encoded).unwrap();
            assert!(
                !loaded.undo.is_available(),
                "{label}: loading clears the session"
            );
            assert_eq!(
                save::encode(&loaded).unwrap(),
                encoded,
                "{label}: persistent snapshot"
            );
        }
    }
    assert!(errors.is_empty(), "{}", errors.join("\n"));
}

#[test]
fn new_game_has_no_undo_and_empty_undo_is_a_noop() {
    let mut game = Game::default();
    assert!(!game.undo.is_available());
    assert_eq!(game.undo.remaining_seconds(), 0);
    assert_eq!(game.undo.description(&game), None);
    let before = game.clone();
    assert!(game.undo_last_action().messages.is_empty());
    assert_eq!(game, before);
    assert_eq!(game.item_count(VoidUpgrade::UsedCryochambers), 0);
}

#[test]
fn signed_void_space_state_preserves_reachable_negative_values() {
    for id in [VoidUpgrade::Cryochambers, VoidUpgrade::UsedCryochambers] {
        let mut game = Game::default();
        let row = &mut game.items.void_space[id as usize];
        if id == VoidUpgrade::UsedCryochambers {
            row.count = -3;
        }
        row.active = -3;
        game.challenges.reserves.cryochambers = -5;
        let loaded = save::decode(&save::encode(&game).unwrap()).unwrap();
        assert_eq!(loaded, game);
        assert_eq!(loaded.item_on(id), -3);
        assert_eq!(
            loaded.item_count(kitten_core::content::Purchase::VoidSpace(id)),
            row_count(id)
        );
    }
    fn row_count(id: VoidUpgrade) -> i64 {
        if id == VoidUpgrade::UsedCryochambers {
            -3
        } else {
            0
        }
    }
    for id in VoidUpgrade::ALL {
        let mut game = Game::default();
        game.items.void_space[id as usize].count = -1;
        game.items.void_space[id as usize].active = -1;
        assert_eq!(
            save::encode(&game).is_ok(),
            id == VoidUpgrade::UsedCryochambers,
            "{id:?} count"
        );
        game.items.void_space[id as usize].count = 0;
        assert_eq!(
            save::encode(&game).is_ok(),
            matches!(
                id,
                VoidUpgrade::Cryochambers | VoidUpgrade::UsedCryochambers
            ),
            "{id:?} active"
        );
    }
}
