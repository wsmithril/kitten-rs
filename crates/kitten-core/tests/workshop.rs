#[macro_use]
mod support;
use kitten_core::{Game, content::Craft, save};
use serde_json::Value;

#[test]
fn workshop_caches_and_engineer_progress_resume_and_validate() {
    let fixtures: Value =
        serde_json::from_str(include_str!("fixtures/rules-alpha-r3.json")).unwrap();
    let scenario = fixtures["scenarios"]
        .as_array()
        .unwrap()
        .iter()
        .find(|scenario| scenario["name"] == "engineers_recipe_beam")
        .unwrap();
    let mut game: Game = serde_json::from_value(scenario["initial"].clone()).unwrap();
    game.tick(&mut || 0.5);
    let bytes = save::encode(&game).unwrap();
    let mut loaded = save::decode(&bytes).unwrap();
    assert_persistent_eq!(game, loaded);
    for _ in 0..20 {
        game.tick(&mut || 0.5);
        loaded.tick(&mut || 0.5);
    }
    assert_persistent_eq!(game, loaded);
    game.workshop_capacities.science = -1.0;
    assert!(save::encode(&game).is_err());
    loaded.village.engineer_production[Craft::Beam as usize] = f64::NAN;
    assert!(loaded.validate().is_err());
    let mut invalid: Value = serde_json::from_slice(&bytes).unwrap();
    invalid["game"]["village"]["engineer_production"]
        .as_array_mut()
        .unwrap()
        .pop();
    assert!(save::decode(&serde_json::to_vec(&invalid).unwrap()).is_err());
}
