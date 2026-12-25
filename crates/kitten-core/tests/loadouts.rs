use kitten_core::loadouts::{CraftWeight, JobWeight, LoadoutOrigin, LoadoutTitle};
use kitten_core::{Action, Game, save};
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
    let resources: Vec<_> = kitten_core::Resource::ALL
        .into_iter()
        .map(|id| {
            let row = &game.resources[id];
            json!({"amount":row.amount,"rate":row.rate,"job_production":row.job_production})
        })
        .collect();
    json!({"visible":game.loadouts_visible(),"loadouts":game.village.loadouts,"kittens":game.village.kittens,"leader":game.village.leader,"had_hunters":game.village.had_hunters,"engineer_production":game.village.engineer_production,"resources":resources,"ambassadors":game.diplomacy.ambassadors,"achievements":game.achievements,"undo_ticks":game.undo.remaining_ticks()})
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
#[test]
fn loadout_controllers_assignment_and_caches_match_alpha() {
    let fixtures: Fixtures =
        serde_json::from_str(include_str!("fixtures/loadouts-alpha-r3.json")).unwrap();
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
                let success = if let Some(rename) = op.get("rename_loadout") {
                    let index = rename["index"].as_u64().unwrap() as usize;
                    if let Some(units) = rename.get("units") {
                        game.rename_loadout_title(
                            index,
                            &LoadoutTitle::from_units(
                                serde_json::from_value(units.clone()).unwrap(),
                            ),
                        )
                        .is_ok()
                    } else {
                        game.rename_loadout(index, rename["title"].as_str().unwrap())
                            .is_ok()
                    }
                } else {
                    game.execute(serde_json::from_value::<Action>(op).unwrap(), &mut || {
                        draws += 1;
                        0.5
                    })
                    .is_ok()
                };
                assert_eq!(success, step.succeeds.unwrap_or(true), "{label}");
            }
            compare(&snapshot(&game), &step.expected, &label, &mut errors);
            assert_eq!(draws, step.draws_consumed, "{label} RNG draws");
            game.validate().unwrap_or_else(|e| panic!("{label}: {e}"));
            let encoded = save::encode(&game).unwrap();
            let loaded = save::decode(&encoded).unwrap();
            assert_eq!(
                save::encode(&loaded).unwrap(),
                encoded,
                "{label} persistent snapshot"
            );
        }
    }
    assert!(errors.is_empty(), "{}", errors.join("\n"));
}

#[test]
fn title_units_and_ordered_profile_validation_survive_native_saving() {
    use kitten_core::{
        Building, Job,
        content::{Craft, Perk},
    };
    let mut game = Game {
        iron_will: false,
        ..Game::default()
    };
    game.buildings[Building::Hut].count = 1;
    game.buildings[Building::Hut].active = 1;
    game.items.perks.researched.insert(Perk::Engeneering);
    game.create_loadout().unwrap();
    assert!(game.rename_loadout(0, "").unwrap().is_none());
    let input = format!("{}😀", "a".repeat(24));
    game.rename_loadout(0, &input).unwrap();
    let title = &game.village.loadouts.entries[0].title;
    assert_eq!(title.units().len(), 25);
    assert_eq!(title.units()[24], 0xd83d);
    assert!(title.display_lossy().ends_with('\u{fffd}'));
    assert_eq!(save::decode(&save::encode(&game).unwrap()).unwrap(), game);
    game.village.loadouts.entries[0].title = LoadoutTitle::from_units(vec![0xdfff; 100]);
    assert!(save::encode(&game).is_ok());
    game.village.loadouts.selected = Some(1);
    assert!(save::encode(&game).is_err());
    game.village.loadouts.selected = None;
    game.village.loadouts.entries[0].jobs = vec![
        JobWeight {
            job: Job::Farmer,
            weight: 0,
        },
        JobWeight {
            job: Job::Farmer,
            weight: 1,
        },
    ];
    assert!(save::encode(&game).is_err());
    game.village.loadouts.entries[0].jobs.clear();
    game.village.loadouts.entries[0].engineers = vec![
        CraftWeight {
            craft: Craft::Beam,
            weight: 1,
        },
        CraftWeight {
            craft: Craft::Beam,
            weight: 2,
        },
    ];
    assert!(save::encode(&game).is_err());
    assert_eq!(
        game.village.loadouts.entries[0].origin,
        LoadoutOrigin::Custom
    );
}
