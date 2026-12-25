#[macro_use]
mod support;
use kitten_core::{
    Action, ActionError, Game, PolicyBehavior, Resource,
    content::{Effect, Policy, Price, VoidUpgrade},
    state::Effects,
};
use serde::Deserialize;

#[derive(Deserialize)]
struct Fixtures {
    cases: Vec<Case>,
}

#[test]
fn policy_cache_and_craft_limits_persist_and_validate() {
    let mut game = Game::default();
    game.items.policies.unlocked.insert(Policy::Liberty);
    game.resources[Resource::Culture].amount = 150.0;
    game.execute(
        Action::Purchase(kitten_core::content::Purchase::Policy(Policy::Liberty)),
        &mut || 0.5,
    )
    .unwrap();
    game.tick(&mut || 0.5);
    let bytes = kitten_core::save::encode(&game).unwrap();
    let mut loaded = kitten_core::save::decode(&bytes).unwrap();
    assert_persistent_eq!(game, loaded);
    for _ in 0..10 {
        game.tick(&mut || 0.5);
        loaded.tick(&mut || 0.5);
    }
    assert_persistent_eq!(game, loaded);
    loaded.items.policies.cached_effects[Policy::Liberty as usize] =
        Some([(Effect::MaxKittens, f64::NAN)].into());
    assert!(loaded.validate().is_err());
    assert!(kitten_core::save::encode(&loaded).is_err());
    let mut invalid: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    invalid["game"]["items"]["policies"]["cached_effects"]
        .as_array_mut()
        .unwrap()
        .pop();
    assert!(kitten_core::save::decode(&serde_json::to_vec(&invalid).unwrap()).is_err());
    game.calendar.cycle_year = 5;
    assert!(game.validate().is_err());
}

#[test]
fn policy_conflict_and_cryochamber_overflow_preserve_resources() {
    let mut game = Game::default();
    game.items
        .policies
        .unlocked
        .extend([Policy::Liberty, Policy::CryochamberExtraction]);
    game.items.policies.researched.insert(Policy::Tradition);
    game.resources[Resource::Culture].amount = 150.0;
    let purchase = |policy| Action::Purchase(kitten_core::content::Purchase::Policy(policy));
    assert_eq!(
        game.execute(purchase(Policy::Liberty), &mut || 0.5),
        Err(ActionError::ConflictingPolicy)
    );
    assert!(game.items.policies.blocked.contains(Policy::Liberty));
    assert_eq!(game.amount(Resource::Culture), 150.0);
    game.resources[Resource::Manpower].amount = 10000.0;
    game.items.void_space[VoidUpgrade::UsedCryochambers as usize].count = i64::MAX;
    assert_eq!(
        game.execute(purchase(Policy::CryochamberExtraction), &mut || 0.5),
        Err(ActionError::ItemLimit)
    );
    assert!(!game.policy(Policy::CryochamberExtraction));
    assert_eq!(game.amount(Resource::Manpower), 10000.0);
}
#[derive(Deserialize)]
struct Case {
    name: String,
    initial: Game,
    expected: Vec<Expected>,
}
#[derive(Deserialize)]
struct Expected {
    policy: Policy,
    can_unlock: bool,
    effects: Effects,
    prices: Vec<Price>,
}

#[test]
fn policy_gates_effects_and_prices_match_the_archived_alpha() {
    let fixtures: Fixtures =
        serde_json::from_str(include_str!("fixtures/policies-alpha-r3.json")).unwrap();
    for case in fixtures.cases {
        let mut game = case.initial;
        for expected in case.expected {
            let policy = expected.policy;
            assert_eq!(
                policy.can_unlock(&game),
                expected.can_unlock,
                "{} {policy:?}",
                case.name
            );
            policy.recalculate(&mut game);
            let actual = policy.effects(&game);
            assert_eq!(
                actual.keys().collect::<Vec<_>>(),
                expected.effects.keys().collect::<Vec<_>>(),
                "{} {policy:?}",
                case.name
            );
            for (key, amount) in actual.iter() {
                assert!(
                    (*amount - expected.effects[key]).abs() <= 1e-10,
                    "{} {policy:?} {key:?}: {amount} != {}",
                    case.name,
                    expected.effects[key]
                );
            }
            let prices = game.policy_prices(policy);
            assert_eq!(prices.len(), expected.prices.len());
            for (a, b) in prices.iter().zip(expected.prices) {
                assert_eq!(a.resource, b.resource);
                assert!(
                    (a.amount - b.amount).abs() <= 1e-9_f64.max(b.amount.abs() * 1e-12),
                    "{} {policy:?}",
                    case.name
                );
            }
        }
    }
}
