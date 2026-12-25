#![recursion_limit = "256"]

use kitten_core::{Action, Building, Game, Resource, Tech};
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
    random: f64,
    steps: Vec<Step>,
}
#[derive(Deserialize)]
struct Step {
    ticks: Option<u32>,
    action: Option<Action>,
    succeeds: Option<bool>,
    expected: Value,
}

fn metrics(game: &Game) -> Value {
    let selected = Resource::ALL;
    let values = |get: fn(&Game, Resource) -> f64| {
        selected
            .into_iter()
            .map(|id| (id.id().to_owned(), json!(get(game, id))))
            .collect::<serde_json::Map<_, _>>()
    };
    json!({"statistics":game.statistics,"achievements":game.achievements,"diplomacy":game.diplomacy,"leader":game.village.leader,"next_kitten_id":game.village.next_kitten_id,"used_cryochambers":game.items.void_space[kitten_core::content::VoidUpgrade::UsedCryochambers as usize],"housing":game.housing(),"happiness":game.happiness(),"free_kittens":game.free_kittens(),
      "workshop_capacities":game.workshop_capacities,"engineer_production":game.village.engineer_production,
      "queue":game.queue,
      "queue_eta":game.queue_eta_days(),
      "food_advisor_rate":game.village.food_advisor_rate,
      "building_stages":Building::ALL.map(|id|game.buildings[id].stage).as_slice(),"building_automation":Building::ALL.map(|id|game.buildings[id].automation).as_slice(),"building_jammed":Building::ALL.map(|id|game.buildings[id].jammed).as_slice(),
      "crafted_resources":kitten_core::content::Craft::ALL.into_iter().map(|craft|(craft.id(),game.amount(craft.resource()))).collect::<std::collections::BTreeMap<_,_>>(),
      "job_production":values(Game::job_production),"pollution_effects":game.pollution.effects,"death_timeout":game.village.death_timeout,"dead_kittens":game.village.dead_kittens,
      "resources":values(Game::amount),"capacities":values(|game,resource|game.capacity(resource).unwrap_or(0.0)),
      "rates":values(|g,r|g.resources[r].rate),"conversion_rates":values(|g,r|g.resources[r].conversion_rate),
      "buildings":Building::ALL.map(|id|game.buildings[id].count).as_slice(),"active_buildings":Building::ALL.map(|id|game.buildings[id].active).as_slice(),"building_unlocked":Building::ALL.map(|id|game.buildings[id].unlocked).as_slice(),
      "researched":Tech::ALL.map(|id|game.research.researched.contains(id)).as_slice(),"kittens":game.village.kittens,"kitten_progress":game.village.growth_progress,
      "pollution":game.pollution.amount,"pollution_per_tick":game.pollution.per_tick,
      "energy_production":game.energy.production,"energy_consumption":game.energy.consumption,
      "ticks":game.ticks,"calendar":game.calendar,"items":{"upgrades":game.items.upgrades,"perks":game.items.perks,"policies":game.items.policies,"zebra_upgrades":game.items.zebra_upgrades,"missions":game.items.missions,"crafts":game.items.crafts},"research":game.research,"unlocked_jobs":game.village.unlocked_jobs})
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
                compare(&a[key], value, &format!("{path}.{key}"), errors)
            }
        }
        (Value::Array(a), Value::Array(b)) if a.len() == b.len() => {
            for (index, (a, b)) in a.iter().zip(b).enumerate() {
                compare(a, b, &format!("{path}[{index}]"), errors)
            }
        }
        _ if actual != expected => errors.push(format!("{path}: Rust {actual}, alpha {expected}")),
        _ => {}
    }
}
#[test]
fn population_and_production_match_the_archived_alpha_engine() {
    let fixtures: Fixtures =
        serde_json::from_str(include_str!("fixtures/rules-alpha-r3.json")).unwrap();
    let mut errors = Vec::new();
    for scenario in fixtures.scenarios {
        let mut game = scenario.initial;
        for (index, step) in scenario.steps.into_iter().enumerate() {
            let label = format!("{} step {}", scenario.name, index + 1);
            if let Some(ticks) = step.ticks {
                for _ in 0..ticks {
                    game.tick(&mut || scenario.random);
                }
            } else if let Some(action) = step.action {
                assert_eq!(
                    game.execute(action, &mut || scenario.random).is_ok(),
                    step.succeeds.unwrap_or(true),
                    "{label}"
                );
            }
            game.validate()
                .unwrap_or_else(|error| panic!("{label}: {error}"));
            compare(&metrics(&game), &step.expected, &label, &mut errors);
        }
    }
    assert!(errors.is_empty(), "{}", errors.join("\n"));
}
