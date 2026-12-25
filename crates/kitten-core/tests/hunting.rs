#[macro_use]
mod support;
use kitten_core::{
    Action, Game, HuntAmount, Resource,
    content::{Challenge, Effect},
    save,
};
use serde::Deserialize;

#[derive(Deserialize)]
struct Fixtures {
    scenarios: Vec<Scenario>,
}
#[derive(Deserialize)]
struct Scenario {
    name: String,
    initial: Game,
    draws: Vec<f64>,
    steps: Vec<Step>,
}
#[derive(Deserialize)]
struct Step {
    action: Action,
    succeeds: Option<bool>,
    consumed: usize,
    amounts: Vec<f64>,
    pacifism_unlocked: bool,
}

#[test]
fn hunting_rewards_and_random_draw_order_match_the_archived_alpha() {
    let fixtures: Fixtures =
        serde_json::from_str(include_str!("fixtures/hunting-alpha-r3.json")).unwrap();
    for scenario in fixtures.scenarios {
        let mut game = scenario.initial;
        let mut consumed = 0;
        for step in scenario.steps {
            let result = game.execute(step.action, &mut || {
                let draw = scenario.draws[consumed % scenario.draws.len()];
                consumed += 1;
                draw
            });
            assert_eq!(
                result.is_ok(),
                step.succeeds.unwrap_or(true),
                "{} {result:?}",
                scenario.name
            );
            assert_eq!(
                consumed, step.consumed,
                "{} random draw count",
                scenario.name
            );
            assert_eq!(step.amounts.len(), Resource::ALL.len());
            for (resource, expected) in Resource::ALL.into_iter().zip(step.amounts) {
                let actual = game.amount(resource);
                assert!(
                    (actual - expected).abs() <= 1e-9_f64.max(expected.abs() * 1e-12),
                    "{} {resource:?}: {actual} != {expected}",
                    scenario.name
                );
            }
            assert_eq!(
                game.items.challenges[Challenge::Pacifism as usize].unlocked,
                step.pacifism_unlocked,
                "{}",
                scenario.name
            );
            game.validate()
                .unwrap_or_else(|error| panic!("{}: {error}", scenario.name));
            assert_persistent_eq!(save::decode(&save::encode(&game).unwrap()).unwrap(), game);
        }
    }
}

#[test]
fn invalid_hunt_cost_keeps_resources_and_does_not_draw_randomness() {
    let mut game = Game::default();
    game.research.researched.insert(kitten_core::Tech::Archery);
    game.resources[Resource::Manpower].amount = 1000.0;
    for discount in [100.0, 101.0, f64::INFINITY] {
        game.effects.insert(Effect::HuntCatpowerDiscount, discount);
        assert!(
            game.execute(Action::Hunt(HuntAmount::All), &mut || panic!(
                "unexpected draw"
            ))
            .is_err()
        );
        assert_eq!(game.amount(Resource::Manpower), 1000.0);
    }
}
