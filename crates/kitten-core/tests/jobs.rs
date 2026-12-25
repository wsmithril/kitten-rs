use kitten_core::{Game, Job, JobBehavior, ResourceRate, content::Upgrade};
use serde::Deserialize;

#[derive(Deserialize)]
struct Scenario {
    upgrades: Vec<Upgrade>,
    jobs: Vec<Expected>,
}
#[derive(Deserialize)]
struct Expected {
    job: Job,
    production: Vec<ResourceRate>,
}

#[test]
fn resource_production_matches_all_alpha_job_upgrade_combinations() {
    let scenarios: Vec<Scenario> =
        serde_json::from_str(include_str!("fixtures/jobs-alpha-r3.json")).unwrap();
    for scenario in scenarios {
        let mut game = Game::default();
        game.items
            .upgrades
            .researched
            .extend(scenario.upgrades.iter().copied());
        for expected in scenario.jobs {
            assert_eq!(
                expected.job.resource_production(&game),
                expected.production,
                "{:?} with {:?}",
                expected.job,
                scenario.upgrades
            );
        }
    }
}
