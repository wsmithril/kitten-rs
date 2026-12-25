#[macro_use]
mod support;
use kitten_core::{
    Action, BuildAmount, Building, CraftAmount, Game, Resource,
    content::{BuildingStage, Tech},
    save,
};
use serde_json::Value;

#[test]
fn stage_defaults_and_large_building_counts_are_valid() {
    let mut game = Game::default();
    for building in Building::ALL {
        let stages = &building.definition().stages;
        if !stages.is_empty() {
            assert!(
                game.buildings[building]
                    .unlocked_stages
                    .contains(BuildingStage::Base)
            );
        }
    }
    game.buildings[Building::Field].count = 20001;
    game.buildings[Building::Field].active = 20001;
    assert_persistent_eq!(save::decode(&save::encode(&game).unwrap()).unwrap(), game);
    game.village.food_advisor_rate = f64::NAN;
    assert!(save::encode(&game).is_err());
}

#[test]
fn stages_and_food_advisor_survive_saving_at_the_same_phase() {
    let fixture: Value =
        serde_json::from_str(include_str!("fixtures/rules-alpha-r3.json")).unwrap();
    let case = fixture["scenarios"]
        .as_array()
        .unwrap()
        .iter()
        .find(|case| case["name"] == "stage_transition_library_1")
        .unwrap();
    let mut game: Game = serde_json::from_value(case["initial"].clone()).unwrap();
    game.execute(
        Action::SetStage {
            building: Building::Library,
            stage: BuildingStage::Upgraded,
        },
        &mut || 0.5,
    )
    .unwrap();
    let mut resumed = save::decode(&save::encode(&game).unwrap()).unwrap();
    for current in [&mut game, &mut resumed] {
        current
            .execute(
                Action::BuildBatch {
                    building: Building::Library,
                    amount: BuildAmount::Count(3),
                },
                &mut || 0.5,
            )
            .unwrap();
        for _ in 0..31 {
            current.tick(&mut || 0.5);
        }
        assert_eq!(current.building_label(Building::Library), "Data Center");
        current.validate().unwrap();
    }
    assert_persistent_eq!(game, resumed);
}

#[test]
fn all_wood_confirmation_uses_current_and_cached_food_advisor_rates() {
    let mut game = Game::default();
    game.research.researched.insert(Tech::Calendar);
    game.resources[Resource::Catnip].rate = 1.0;
    assert!(game.requires_craft_confirmation(kitten_core::content::Craft::Wood, CraftAmount::All));
    game.village.food_advisor_rate = 0.5;
    assert!(!game.requires_craft_confirmation(kitten_core::content::Craft::Wood, CraftAmount::All));
    game.resources[Resource::Catnip].rate = -1.0;
    assert!(game.requires_craft_confirmation(kitten_core::content::Craft::Wood, CraftAmount::All));
    assert!(
        !game.requires_craft_confirmation(kitten_core::content::Craft::Wood, CraftAmount::Small)
    );
}

#[test]
fn industrial_effect_caches_resume_after_partial_supply() {
    let fixture: Value =
        serde_json::from_str(include_str!("fixtures/rules-alpha-r3.json")).unwrap();
    for case in fixture["scenarios"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|case| case["name"].as_str().unwrap().starts_with("industrial_"))
    {
        let mut game: Game = serde_json::from_value(case["initial"].clone()).unwrap();
        game.tick(&mut || 0.5);
        let mut resumed = save::decode(&save::encode(&game).unwrap()).unwrap();
        for _ in 0..31 {
            game.tick(&mut || 0.5);
            resumed.tick(&mut || 0.5);
            assert_persistent_eq!(game, resumed, "{}", case["name"]);
        }
        resumed.validate().unwrap();
    }
}
