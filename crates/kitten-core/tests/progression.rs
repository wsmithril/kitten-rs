#[macro_use]
mod support;
use kitten_core::{Action, Building, Game, Job, Tech, save};

fn advance(game: &mut Game, ticks: usize) {
    for _ in 0..ticks {
        game.tick(&mut || 0.5);
    }
}

#[test]
fn a_fresh_game_reaches_agriculture_and_a_barn_through_normal_actions() {
    let mut game = Game::default();
    for _ in 0..12000 {
        game.execute(Action::Gather, &mut || 0.5).unwrap();
    }
    advance(&mut game, 1);
    for _ in 0..20 {
        game.execute(Action::Build(Building::Field), &mut || 0.5)
            .unwrap();
    }
    for _ in 0..80 {
        game.execute(Action::Refine, &mut || 0.5).unwrap();
    }
    advance(&mut game, 1);
    game.execute(Action::Build(Building::Hut), &mut || 0.5)
        .unwrap();
    game.execute(Action::Build(Building::Library), &mut || 0.5)
        .unwrap();
    assert!(
        game.execute(Action::Build(Building::Barn), &mut || 0.5)
            .is_err()
    );
    advance(&mut game, 100);
    game.execute(Action::Assign(Job::Scholar), &mut || 0.5)
        .unwrap();
    advance(&mut game, 1000);
    game.execute(Action::Research(Tech::Calendar), &mut || 0.5)
        .unwrap();
    let mut resumed = save::decode(&save::encode(&game).unwrap()).unwrap();
    for current in [&mut game, &mut resumed] {
        advance(current, 3000);
        current
            .execute(Action::Research(Tech::Agriculture), &mut || 0.5)
            .unwrap();
        current
            .execute(Action::Assign(Job::Farmer), &mut || 0.5)
            .unwrap();
        advance(current, 1);
        current
            .execute(Action::Build(Building::Barn), &mut || 0.5)
            .unwrap();
        advance(current, 10);
        assert_eq!(current.count(Building::Barn), 1);
        assert_eq!(current.village.dead_kittens, 0);
        assert_eq!(current.village.kittens.len(), 2);
        current.validate().unwrap();
    }
    assert_persistent_eq!(
        resumed,
        game,
        "Saving and resuming preserves timer phase, caches and skills."
    );
}
