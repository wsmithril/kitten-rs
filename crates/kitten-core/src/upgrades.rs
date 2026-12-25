use crate::content::{Challenge, Effect, Tech, Upgrade};
use crate::queue::QueueSource;
use crate::state::Effects;
use crate::{Game, ResearchBehavior};
use serde::{Deserialize, Serialize};
use std::borrow::Cow;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorkshopUpgradeEffects {
    pub composite_bow_production: f64,
    pub composite_bow_capacity: f64,
    pub crossbow_production: f64,
    pub railgun_production: f64,
    pub bolas_capacity: f64,
    pub hunting_armor_capacity: f64,
    pub unicorn_capacity_ratio: f64,
    pub alicorn_capacity: f64,
}
impl Default for WorkshopUpgradeEffects {
    fn default() -> Self {
        Self {
            composite_bow_production: 0.5,
            composite_bow_capacity: 100.0,
            crossbow_production: 0.25,
            railgun_production: 0.25,
            bolas_capacity: 200.0,
            hunting_armor_capacity: 600.0,
            unicorn_capacity_ratio: 0.0,
            alicorn_capacity: 0.0,
        }
    }
}
impl WorkshopUpgradeEffects {
    pub(crate) fn is_valid(self) -> bool {
        [
            self.composite_bow_production,
            self.composite_bow_capacity,
            self.crossbow_production,
            self.railgun_production,
            self.bolas_capacity,
            self.hunting_armor_capacity,
            self.unicorn_capacity_ratio,
            self.alicorn_capacity,
        ]
        .into_iter()
        .all(f64::is_finite)
    }
}

pub trait UpgradeBehavior {
    fn can_unlock(self, game: &Game) -> bool;
    fn effects(self, game: &Game) -> Cow<'_, Effects>;
    fn recalculate(self, game: &mut Game);
}
impl UpgradeBehavior for Upgrade {
    fn can_unlock(self, game: &Game) -> bool {
        self != Self::TransportSuperposition
            || game.upgrade(Self::FreightfulExchange)
                && game.research.researched.contains(Tech::DimensionalPhysics)
    }
    fn effects(self, game: &Game) -> Cow<'_, Effects> {
        let cache = game.items.upgrades.effects;
        let mut effects: Cow<'_, Effects> = Cow::Borrowed(&self.definition().effects);
        let (key, value) = match self {
            Self::CompositeBow => {
                effects
                    .to_mut()
                    .insert(Effect::ManpowerMax, cache.composite_bow_capacity);
                (Effect::ManpowerJobRatio, cache.composite_bow_production)
            }
            Self::Crossbow => (Effect::ManpowerJobRatio, cache.crossbow_production),
            Self::Railgun => (Effect::ManpowerJobRatio, cache.railgun_production),
            Self::Bolas => (Effect::ManpowerMax, cache.bolas_capacity),
            Self::HuntingArmor => (Effect::ManpowerMax, cache.hunting_armor_capacity),
            Self::UnicornSelection => (Effect::UnicornsMaxRatio, cache.unicorn_capacity_ratio),
            Self::AlicornStable => (Effect::AlicornMax, cache.alicorn_capacity),
            _ => return effects,
        };
        effects.to_mut().insert(key, value);
        effects
    }
    fn recalculate(self, game: &mut Game) {
        let weapon = 1.0 + game.effect(Effect::WeaponEfficency);
        let iron_will = game.iron_will;
        let tears = game.challenge_active(Challenge::UnicornTears);
        let effects = &mut game.items.upgrades.effects;
        match self {
            Self::CompositeBow => {
                effects.composite_bow_production = 0.5 * weapon;
                effects.composite_bow_capacity = if iron_will { 100.0 } else { 0.0 };
            }
            Self::Crossbow => effects.crossbow_production = 0.25 * weapon,
            Self::Railgun => effects.railgun_production = 0.25 * weapon,
            Self::Bolas => effects.bolas_capacity = if iron_will { 200.0 } else { 0.0 },
            Self::HuntingArmor => {
                effects.hunting_armor_capacity = if iron_will { 600.0 } else { 0.0 }
            }
            Self::UnicornSelection => {
                effects.unicorn_capacity_ratio = if tears { 0.5 } else { 0.0 }
            }
            Self::AlicornStable => effects.alicorn_capacity = if tears { 0.2 } else { 0.0 },
            Self::Chronoforge if game.upgrade(self) => {
                game.queue.sources.insert(QueueSource::Chronoforge);
            }
            _ => {}
        }
    }
}
impl ResearchBehavior for Upgrade {
    fn on_research(self, game: &mut Game, random: &mut impl FnMut() -> f64) {
        if self == Self::CarbonSequestration && game.pollution.amount == 0.0 {
            use crate::{achievements::AchievementTier, content::Achievement};
            let _ =
                game.award_achievement(Achievement::BetterSafeThanSorry, AchievementTier::Ordinary);
            if game.run_origin == crate::diplomacy::RunOrigin::Fresh {
                let _ =
                    game.award_achievement(Achievement::BetterSafeThanSorry, AchievementTier::Star);
            }
        }
        if self == Self::Seti && game.observe_remaining > 0 {
            let _ = game.observe(random);
        }
    }
}
