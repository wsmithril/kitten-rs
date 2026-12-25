#[macro_use]
mod support;
use kitten_core::{
    Game, UpgradeBehavior, content::Upgrade, flags::QueueSourceSet, save, state::Effects,
};
use serde::Deserialize;

#[derive(Deserialize)]
struct Fixtures {
    cases: Vec<Case>,
}
#[derive(Deserialize)]
struct Case {
    name: String,
    initial: Game,
    expected: Vec<Expected>,
    sources: QueueSourceSet,
}
#[derive(Deserialize)]
struct Expected {
    upgrade: Upgrade,
    can_unlock: bool,
    effects: Effects,
}

#[test]
fn workshop_upgrade_effects_gates_and_cache_roundtrip_match_alpha() {
    let fixtures: Fixtures =
        serde_json::from_str(include_str!("fixtures/upgrades-alpha-r3.json")).unwrap();
    for case in fixtures.cases {
        let mut game = case.initial;
        for expected in case.expected {
            assert_eq!(
                expected.upgrade.can_unlock(&game),
                expected.can_unlock,
                "{} {:?}",
                case.name,
                expected.upgrade
            );
            expected.upgrade.recalculate(&mut game);
            assert_eq!(
                expected.upgrade.effects(&game).as_ref(),
                &expected.effects,
                "{} {:?}",
                case.name,
                expected.upgrade
            );
        }
        assert_eq!(game.queue.sources, case.sources, "{}", case.name);
        game.validate()
            .unwrap_or_else(|error| panic!("{}: {error}", case.name));
        assert_persistent_eq!(save::decode(&save::encode(&game).unwrap()).unwrap(), game);
    }
    let mut game = Game::default();
    game.items.upgrades.effects.composite_bow_production = f64::NAN;
    assert!(game.validate().is_err());
    assert!(save::encode(&game).is_err());
}
