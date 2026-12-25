use crate::{Game, Job, Resource, content::Upgrade};

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ResourceRate {
    pub resource: Resource,
    pub per_tick: f64,
}

pub trait JobBehavior {
    fn resource_production(self, game: &Game) -> Vec<ResourceRate>;
    fn worker_limit(self, game: &Game) -> usize;
}

impl JobBehavior for Job {
    fn worker_limit(self, game: &Game) -> usize {
        match self {
            Self::Engineer => game.count(crate::Building::Factory) as usize,
            Self::Priest if game.challenge_active(crate::content::Challenge::Atheism) => 0,
            Self::Ambassador => {
                if !game.perk(crate::content::Perk::Ambassadors) {
                    return 0;
                }
                let countries = crate::content::Race::ALL
                    .into_iter()
                    .filter(|race| {
                        if *race == crate::content::Race::Leviathans {
                            game.diplomacy.elders.energy > 0.0
                        } else {
                            game.diplomacy.discovered.contains(*race)
                        }
                    })
                    .count();
                let divisor = game.effect(crate::content::Effect::EmbassiesPerAmbassadorSlot);
                countries
                    + if divisor > 0.0 {
                        (game.diplomacy.total_embassies() as f64 / divisor).floor() as usize
                    } else {
                        0
                    }
            }
            _ => 100000,
        }
    }

    fn resource_production(self, game: &Game) -> Vec<ResourceRate> {
        let (resource, per_tick) = match self {
            Self::Woodcutter => (Resource::Wood, 0.018),
            Self::Farmer => (Resource::Catnip, 1.0),
            Self::Scholar => {
                let mut production = vec![ResourceRate {
                    resource: Resource::Science,
                    per_tick: 0.035,
                }];
                if game.upgrade(Upgrade::Astrophysicists) {
                    production.push(ResourceRate {
                        resource: Resource::Starchart,
                        per_tick: 0.0001,
                    });
                }
                return production;
            }
            Self::Hunter => (Resource::Manpower, 0.06),
            Self::Miner => (Resource::Minerals, 0.05),
            Self::Priest => (Resource::Faith, 0.0015),
            Self::Geologist => {
                let mut coal = 0.015;
                let mut gold = 0.0;
                if game.upgrade(Upgrade::MiningDrill) {
                    coal += 0.010;
                    gold += 0.0005;
                }
                if game.upgrade(Upgrade::UnobtainiumDrill) {
                    coal += 0.015;
                    gold += 0.0005;
                }
                if game.upgrade(Upgrade::Geodesy) {
                    coal += 0.0075;
                    gold += 0.0008;
                } else {
                    gold = 0.0;
                }
                let mut production = vec![ResourceRate {
                    resource: Resource::Coal,
                    per_tick: coal,
                }];
                if gold > 0.0 {
                    production.push(ResourceRate {
                        resource: Resource::Gold,
                        per_tick: gold,
                    });
                }
                return production;
            }
            Self::Engineer | Self::Ambassador => return Vec::new(),
        };
        vec![ResourceRate { resource, per_tick }]
    }
}
