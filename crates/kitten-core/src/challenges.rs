use crate::content::{
    Badge, BuildingStage, Challenge, Effect, Planet, Policy, SpaceBuilding, Upgrade,
};
use crate::math::limited_dr;
use crate::state::Effects;
use crate::{Building, Game, Resource};
use serde::{Deserialize, Serialize};
use std::borrow::Cow;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Challenges {
    pub reserves: crate::reset::Reserves,
    effects: [Option<Effects>; Challenge::ALL.len()],
}
impl Default for Challenges {
    fn default() -> Self {
        Self {
            reserves: Default::default(),
            effects: std::array::from_fn(|_| None),
        }
    }
}
impl Challenges {
    pub(crate) fn is_valid(&self) -> bool {
        self.reserves.is_valid()
            && self
                .effects
                .iter()
                .flatten()
                .all(|effects| effects.values().all(|value| value.is_finite()))
    }
}

pub trait ChallengeBehavior: Copy {
    fn effects(self, game: &Game) -> Cow<'_, Effects>;
    fn effect_contribution(self, game: &Game, effect: Effect) -> f64;
    fn recalculate(self, game: &mut Game);
    fn completion_reached(self, game: &Game) -> bool;
}
impl ChallengeBehavior for Challenge {
    fn effects(self, game: &Game) -> Cow<'_, Effects> {
        Cow::Borrowed(
            game.challenges.effects[self as usize]
                .as_ref()
                .unwrap_or(&self.definition().effects),
        )
    }

    fn effect_contribution(self, game: &Game, effect: Effect) -> f64 {
        use Effect::*;
        let amount = self.effects(game).get(&effect).copied().unwrap_or(0.0);
        if matches!(
            (self, effect),
            (Self::Anarchy, KittenLaziness)
                | (Self::Pacifism, TradeKnowledgeRatio)
                | (
                    Self::UnicornTears,
                    BonfireTearsPriceRatioChallenge
                        | CathPollutionPerTearOvercapped
                        | UnicornsMax
                        | TearsMax
                        | AlicornMax
                )
        ) {
            return amount;
        }
        let amount = amount * f64::from(game.items.challenges[self as usize].completions);
        let amount = match (self, effect) {
            (Self::WinterIsComing, SpringCatnipRatio | SummerSolarFarmRatio)
            | (Self::BlackSky, CorruptionBoostRatioChallenge) => limited_dr(amount, 2.0),
            (Self::WinterIsComing, ColdChance) => limited_dr(amount, 0.825),
            (Self::WinterIsComing, ColdHarshness)
            | (Self::Energy, EnergyConsumptionRatio)
            | (Self::N1000Years, ShatterCostReduction)
            | (Self::UnicornTears, WorkshopTearsPricesChallenge) => limited_dr(amount, 1.0),
            (Self::Anarchy, MasterSkillMultiplier) | (Self::Atheism, FaithSolarRevolutionBoost) => {
                limited_dr(amount, 4.0)
            }
            (Self::BlackSky, BskSattelitePenalty) => limited_dr(amount, 30.0),
            (Self::UnicornTears, ScienceTearsPricesChallenge) => limited_dr(amount, 75.0),
            (Self::UnicornTears, ZigguratIvoryPriceRatio) => limited_dr(amount, 0.075),
            _ => amount,
        };
        match (self, effect) {
            (Self::N1000Years, HeatEfficiency) => amount.clamp(-3.0, 3.0),
            (Self::Pacifism, WeaponEfficency) => amount.clamp(-1.0, 1.0),
            _ => amount,
        }
    }

    fn recalculate(self, game: &mut Game) {
        use Effect::*;
        let state = game.items.challenges[self as usize];
        let active = state.active;
        let count = f64::from(state.completions);
        let values: &[(Effect, f64)] = match self {
            Self::IronWill => return,
            Self::WinterIsComing => &[
                (SpringCatnipRatio, if active { 0.0 } else { 0.05 }),
                (SummerSolarFarmRatio, if active { 0.0 } else { 0.05 }),
                (ColdChance, if active { 0.05 } else { 0.0 }),
                (ColdHarshness, if active { -0.02 } else { 0.0 }),
            ],
            Self::Anarchy => &[
                (MasterSkillMultiplier, if active { 0.0 } else { 0.2 }),
                (
                    KittenLaziness,
                    if active {
                        0.5 + limited_dr(0.05 * count, 0.25)
                    } else {
                        0.0
                    },
                ),
            ],
            Self::Energy => &[
                (EnergyConsumptionRatio, if active { 0.0 } else { -0.02 }),
                (EnergyConsumptionIncrease, if active { 0.1 } else { 0.0 }),
            ],
            Self::Atheism => &[
                (FaithSolarRevolutionBoost, if active { 0.0 } else { 0.1 }),
                (CultureMaxChallenge, if active { -250.0 } else { 0.0 }),
                (ScienceMaxChallenge, if active { -500.0 } else { 0.0 }),
                (ManpowerMaxChallenge, if active { -125.0 } else { 0.0 }),
                (ChallengeHappiness, if active { -0.5 } else { 0.0 }),
            ],
            Self::N1000Years => &[
                (ShatterCostReduction, if active { 0.0 } else { -0.02 }),
                (ShatterCostIncreaseChallenge, if active { 0.5 } else { 0.0 }),
                (ShatterVoidCost, if active { 0.4 } else { 0.0 }),
                (TemporalPressCap, if active { 0.0 } else { 10.0 }),
                (HeatEfficiency, if active { 0.0 } else { 0.1 }),
                (HeatCompression, if active { 0.0 } else { 0.05 }),
            ],
            Self::BlackSky => &[
                (
                    CorruptionBoostRatioChallenge,
                    if active { 0.0 } else { 0.1 },
                ),
                (
                    BskSattelitePenalty,
                    if active && !game.iron_will {
                        0.1 * count
                    } else {
                        0.0
                    },
                ),
            ],
            Self::Pacifism => &[
                (AlicornPerTickRatio, if active { 0.0 } else { 0.1 }),
                (TradeKnowledge, if active { 0.0 } else { 1.0 }),
                (WeaponEfficency, if active { -0.1 } else { 0.0 }),
                (PolicyFakeBought, if active { 1.0 } else { 0.0 }),
                (EmbassyFakeBought, if active { 1.0 } else { 0.0 }),
                (
                    SteamworksFakeBought,
                    if active {
                        (1.5 * count).max(1.0).floor() / count.max(1.0)
                    } else {
                        0.0
                    },
                ),
                (
                    TradeKnowledgeRatio,
                    if active {
                        0.0
                    } else {
                        game.pacifist_trade_bonus()
                    },
                ),
            ],
            Self::UnicornTears => &[
                (
                    BonfireTearsPriceRatioChallenge,
                    if active {
                        limited_dr(1.2 + 0.03 * count, 2.5)
                    } else {
                        0.0
                    },
                ),
                (ScienceTearsPricesChallenge, if active { 0.25 } else { 0.0 }),
                (
                    WorkshopTearsPricesChallenge,
                    if active { 0.01 } else { 0.0 },
                ),
                (
                    CathPollutionPerTearOvercapped,
                    if active { 3.0 } else { 0.0 },
                ),
                (UnicornsMax, if active { 10.0 } else { 0.0 }),
                (TearsMax, if active { 1.0 } else { 0.0 }),
                (AlicornMax, if active { 0.2 } else { 0.0 }),
                (ZigguratIvoryPriceRatio, if active { 0.0 } else { -0.003 }),
            ],
            Self::PostApocalypse => &[
                (ArrivalSlowdown, if active { 10.0 } else { 0.0 }),
                (CryochamberSupport, 1.0),
            ],
        };
        let mut effects = self.definition().effects.clone();
        effects.extend(values.iter().copied());
        game.challenges.effects[self as usize] =
            (effects != self.definition().effects).then_some(effects);
        if matches!(self, Self::N1000Years | Self::BlackSky | Self::Pacifism) {
            game.apply_upgrades(&self.definition().upgrades);
        }
    }

    fn completion_reached(self, game: &Game) -> bool {
        match self {
            Self::WinterIsComing => game.items.planets[Planet::Helios as usize].reached,
            Self::Anarchy => game.count(Building::AiCore) > 0,
            Self::Energy => {
                [Building::Pasture, Building::Aqueduct]
                    .into_iter()
                    .all(|id| {
                        game.count(id) > 0 && game.buildings[id].stage == BuildingStage::Upgraded
                    })
                    && [Building::Steamworks, Building::Magneto, Building::Reactor]
                        .into_iter()
                        .all(|id| game.count(id) > 0)
                    && game.upgrade(Upgrade::SolarSatellites)
                    && [
                        SpaceBuilding::Sattelite,
                        SpaceBuilding::Sunlifter,
                        SpaceBuilding::Tectonic,
                        SpaceBuilding::HrHarvester,
                    ]
                    .into_iter()
                    .all(|id| game.item_count(id) > 0)
            }
            Self::BlackSky => {
                game.item_count(SpaceBuilding::SpaceBeacon)
                    > game.items.challenges[self as usize].completions
            }
            Self::UnicornTears => game.amount(Resource::Necrocorn) >= 1.0,
            Self::PostApocalypse => game.pollution.amount == 0.0,
            Self::IronWill | Self::Atheism | Self::N1000Years | Self::Pacifism => false,
        }
    }
}

impl Game {
    pub(crate) fn toggle_challenge(&mut self, id: Challenge) -> Result<String, crate::ActionError> {
        if id == Challenge::IronWill
            || !self.challenges_visible()
            || !self.items.challenges[id as usize].unlocked
        {
            return Err(crate::ActionError::ItemLocked);
        }
        let state = &mut self.items.challenges[id as usize];
        state.pending = !state.pending;
        Ok(format!(
            "{} selected: {}.",
            id.definition().label,
            state.pending
        ))
    }

    pub(crate) fn enforce_unicorn_storage(&mut self, events: &mut Vec<String>) {
        if !self.challenge_active(Challenge::UnicornTears) {
            return;
        }
        for resource in [Resource::Unicorns, Resource::Tears, Resource::Alicorn] {
            let excess = self.amount(resource) - self.capacity(resource).unwrap_or(0.0);
            if excess > 0.0 {
                let lost = if resource == Resource::Tears {
                    excess
                } else {
                    excess.ceil()
                };
                self.add(resource, -lost);
                if resource == Resource::Unicorns {
                    self.add(Resource::TMythril, lost * 0.00075);
                } else if resource == Resource::Tears {
                    self.pollution.amount +=
                        lost * self.effect(Effect::CathPollutionPerTearOvercapped);
                }
                events.push(format!(
                    "Lost {lost:.3} {} above storage capacity.",
                    resource.definition().label
                ));
            }
        }
    }

    fn pacifist_trade_bonus(&self) -> f64 {
        let challenge = self.items.challenges[Challenge::Pacifism as usize];
        if challenge.completions == 0 || challenge.active {
            return 0.0;
        }
        let knowledge = self.effect(Effect::TradeKnowledge);
        let limit = (7.0 + knowledge * 3.0) * (0.99 + knowledge * 0.01);
        let ratio = limited_dr(0.099 + knowledge * 0.0075, 0.25);
        self.buildings[Building::Tradepost]
            .effects
            .as_ref()
            .unwrap_or(&Building::Tradepost.definition().effects)
            .get(&Effect::TradeRatio)
            .copied()
            .unwrap_or(0.0)
            * limit.min(f64::from(self.count(Building::Tradepost)) * ratio)
    }

    pub(crate) fn update_challenges(&mut self, events: &mut Vec<String>) {
        use crate::progress::UnlockTarget;
        if self.challenge_active(Challenge::UnicornTears) && self.amount(Resource::Alicorn) >= 15.0
        {
            Upgrade::AlicornStable.unlock(&mut self.items);
        }
        self.items.challenges[Challenge::IronWill as usize].active = self.iron_will;
        for id in Challenge::ALL {
            if self.challenge_active(id) && id.completion_reached(self) {
                self.complete_challenge(id, events);
            }
        }
    }

    pub(crate) fn complete_challenge(&mut self, id: Challenge, events: &mut Vec<String>) {
        if !self.challenge_active(id) {
            return;
        }
        let state = &mut self.items.challenges[id as usize];
        // shortcut: native completion counts use u32, widen when a reachable baseline run needs more.
        state.completions = state.completions.saturating_add(1);
        state.active = false;
        events.push(format!("{} challenge completed.", id.definition().label));
        match id {
            Challenge::Atheism if self.iron_will => {
                self.award_badge(Badge::IvoryTower);
            }
            Challenge::PostApocalypse => {
                self.pollution.housing_price_penalty = 0;
                self.pollution.effects.dissipation_ratio = 1e-7;
                self.items
                    .policies
                    .unlocked
                    .insert(Policy::TerraformingInsight);
                self.items
                    .policies
                    .unlocked
                    .insert(Policy::CryochamberExtraction);
            }
            _ => {}
        }
        self.apply_unlocks(&id.definition().unlocks);
        self.recalculate_all_effects();
    }
}

pub(crate) fn weighted_price(prices: &[crate::content::Price]) -> f64 {
    let total: f64 = prices
        .iter()
        .map(|price| {
            let weight = match price.resource {
                Resource::Catnip => 0.0,
                Resource::Wood => 0.5,
                Resource::Minerals => 0.35,
                Resource::Iron => 1.0,
                Resource::Titanium | Resource::Starchart => 200.0,
                Resource::Uranium | Resource::Tanker => 150000.0,
                Resource::Unobtainium => 1e6,
                Resource::Antimatter => 1e10,
                Resource::Spice => 250.0,
                Resource::Beam | Resource::Slab => 0.75,
                Resource::Plate => 5.0,
                Resource::Concrate => 25.0,
                Resource::Gear | Resource::Compedium => 20.0,
                Resource::Alloy => 300.0,
                Resource::Eludium => 1e8,
                Resource::Ship => 1500.0,
                Resource::Kerosene => 7000.0,
                Resource::Parchment => 2.0,
                Resource::Blueprint => 50.0,
                Resource::Thorium => 180000.0,
                Resource::Unicorns | Resource::Alicorn | Resource::Tears | Resource::Megalith => {
                    f64::NEG_INFINITY
                }
                _ => 10.0,
            };
            let line = weight * price.amount;
            if line.is_nan() { 0.0 } else { line }
        })
        .sum();
    if total.is_nan() { 0.0 } else { total }
}
