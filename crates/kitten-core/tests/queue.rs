#[macro_use]
mod support;
use kitten_core::{
    Action, Building, Game,
    content::{Perk, Purchase},
    queue::{QueueAmount, QueueEntry, QueueTarget},
    save,
};
use serde::Deserialize;
use std::collections::VecDeque;
use std::num::NonZeroU64;

#[derive(Deserialize)]
struct ConfirmationFixtures {
    cases: Vec<ConfirmationCase>,
}
#[derive(Deserialize)]
struct ConfirmationCase {
    accepted: bool,
    initial: Game,
    waiting: HousingSnapshot,
    confirmed: HousingSnapshot,
    after_ten_ticks: HousingSnapshot,
}
#[derive(Debug, Deserialize, PartialEq)]
struct HousingSnapshot {
    huts: u32,
    wood: f64,
    iron_will: bool,
    entries: VecDeque<QueueEntry>,
    pending: u32,
}

#[test]
fn queued_housing_confirmation_matches_alpha_acceptance_and_denial() {
    let fixtures: ConfirmationFixtures =
        serde_json::from_str(include_str!("fixtures/housing-confirmation-alpha-r3.json")).unwrap();
    let snapshot = |game: &Game, pending| HousingSnapshot {
        huts: game.count(Building::Hut),
        wood: game.amount(kitten_core::Resource::Wood),
        iron_will: game.iron_will,
        entries: game.queue.entries.clone(),
        pending,
    };
    for case in fixtures.cases {
        let mut game = case.initial;
        assert_eq!(
            game.tick(&mut || 0.5).housing_confirmation,
            Some(kitten_core::HousingTarget::Bonfire(Building::Hut))
        );
        assert_eq!(snapshot(&game, 1), case.waiting);
        if case.accepted {
            game.execute(Action::Build(Building::Hut), &mut || 0.5)
                .unwrap();
        }
        assert_eq!(snapshot(&game, 0), case.confirmed);
        let mut pending = 0;
        for _ in 0..10 {
            if game.tick(&mut || 0.5).housing_confirmation.is_some() {
                pending += 1;
            }
        }
        assert_eq!(snapshot(&game, pending), case.after_ten_ticks);
        assert_persistent_eq!(save::decode(&save::encode(&game).unwrap()).unwrap(), game);
    }
}

#[test]
fn queues_resume_keep_oversubscribed_groups_and_validate_input() {
    let mut game = Game::default();
    game.buildings[Building::Field].unlocked = true;
    game.resources[kitten_core::Resource::Catnip].amount = 100.0;
    game.queue.capacity = 5;
    game.execute(
        Action::Enqueue {
            target: QueueTarget::Building(Building::Field),
            amount: QueueAmount::Fill,
        },
        &mut || 0.5,
    )
    .unwrap();
    game.queue.capacity = 3;
    let bytes = save::encode(&game).unwrap();
    let mut loaded = save::decode(&bytes).unwrap();
    assert_eq!(loaded.queue.len(), 5);
    for _ in 0..22 {
        game.tick(&mut || 0.5);
        loaded.tick(&mut || 0.5);
    }
    assert_persistent_eq!(game, loaded);
    let mut zero: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    zero["game"]["queue"]["entries"][0]["count"] = 0.into();
    assert!(save::decode(&serde_json::to_vec(&zero).unwrap()).is_err());
    game.queue.entries.push_back(QueueEntry {
        target: QueueTarget::Purchase(Purchase::Perk(Perk::CodexVox)),
        count: NonZeroU64::MIN,
    });
    assert!(game.validate().is_err());
    assert!(save::encode(&game).is_err());
}
