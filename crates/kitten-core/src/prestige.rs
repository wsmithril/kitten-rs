use crate::content::{Challenge, Effect, Perk, ReligionUpgrade};
use crate::math::{limited_dr, unlimited_dr};
use crate::{Building, Game, ReligionBehavior, ResearchBehavior, Resource};
use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct ResetRewards {
    pub karma_kittens: f64,
    pub paragon: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct ResetBonus {
    pub happiness: f64,
    pub storage: f64,
    pub production: f64,
}

impl ResearchBehavior for Perk {
    fn on_research(self, game: &mut Game, _random: &mut impl FnMut() -> f64) {
        if self == Self::Diplomacy {
            game.unlock_relations();
        }
    }
}

impl Game {
    pub(crate) fn burn_paragon(&mut self) -> Result<String, crate::ActionError> {
        let paragon = self.amount(Resource::Paragon);
        if paragon <= 0.0 {
            return Err(crate::ActionError::InsufficientResources);
        }
        let burned = self.amount(Resource::BurnedParagon) + paragon;
        if !burned.is_finite() {
            return Err(crate::ActionError::ItemLimit);
        }
        self.resources[Resource::BurnedParagon].amount = burned;
        self.resources[Resource::Paragon].amount = 0.0;
        self.iron_will = self.iron_will
            && self
                .achievements
                .stars
                .contains(crate::content::Achievement::SpaceOddity);
        Ok(format!("Burned {paragon:.3} paragon."))
    }
    pub fn metaphysics_visible(&self) -> bool {
        self.research.researched.contains(crate::Tech::Metaphysics)
            && self.amount(Resource::Paragon) > 0.0
            || self.items.perks.researched.iter().next().is_some()
    }
    pub fn paragon_multiplier(&self) -> f64 {
        1.0 + self.effect(Effect::ParagonRatio)
    }

    pub fn paragon_production_ratio(&self) -> f64 {
        let multiplier = self.paragon_multiplier();
        let paragon = limited_dr(
            self.amount(Resource::Paragon) * 0.01 * multiplier,
            2.0 * multiplier,
        );
        let burned_limit = if self.calendar.dark_future_years() >= 0.0 {
            4.0
        } else {
            1.0
        };
        let burned = limited_dr(
            self.amount(Resource::BurnedParagon) * 0.01 * multiplier,
            burned_limit * multiplier,
        );
        paragon + burned
    }

    pub fn paragon_storage_ratio(&self) -> f64 {
        let multiplier = self.paragon_multiplier();
        let burned_divisor = if self.calendar.dark_future_years() >= 0.0 {
            500.0
        } else {
            2000.0
        };
        self.amount(Resource::Paragon) / 1000.0 * multiplier
            + self.amount(Resource::BurnedParagon) / burned_divisor * multiplier
    }

    pub fn karma_earned_by_kittens(&self, mut kittens: f64) -> f64 {
        if self.items.challenges[Challenge::Anarchy as usize].completions > 0 {
            kittens *= 2.0;
        }
        [
            (35.0, 1.0),
            (60.0, 3.0),
            (100.0, 4.0),
            (150.0, 5.0),
            (300.0, 10.0),
            (750.0, 15.0),
        ]
        .into_iter()
        .map(|(threshold, multiplier)| (kittens - threshold).max(0.0) * multiplier)
        .sum()
    }

    pub fn reset_rewards(&self) -> ResetRewards {
        let kittens =
            (self.amount(Resource::Kittens) * (1.0 + self.effect(Effect::SimScalingRatio))).round();
        ResetRewards {
            karma_kittens: self.karma_kittens
                + if kittens > 35.0 {
                    self.karma_earned_by_kittens(kittens)
                } else {
                    0.0
                },
            paragon: (kittens - 70.0).max(0.0),
        }
    }

    pub fn reset_bonus(&self) -> ResetBonus {
        let rewards = self.reset_rewards();
        let extra_karma = unlimited_dr(rewards.karma_kittens, 5.0) - self.amount(Resource::Karma);
        let multiplier = self.paragon_multiplier();
        let paragon = self.amount(Resource::Paragon);
        ResetBonus {
            happiness: extra_karma / 100.0,
            storage: rewards.paragon / 1000.0 * multiplier,
            production: limited_dr(
                (paragon + rewards.paragon) * 0.01 * multiplier,
                2.0 * multiplier,
            ) - limited_dr(paragon * 0.01 * multiplier, 2.0 * multiplier),
        }
    }

    pub(crate) fn update_karma(&mut self) {
        let karma = unlimited_dr(self.karma_kittens, 5.0);
        if karma != self.amount(Resource::Karma) {
            self.resources[Resource::Karma].amount = karma;
            Building::Chapel.refresh(self);
            ReligionUpgrade::Frescoes.recalculate(self);
        }
    }

    pub(crate) fn millennium_prestige(&mut self, millennia: u64) {
        let kittens =
            (self.amount(Resource::Kittens) * (1.0 + self.effect(Effect::SimScalingRatio))).round();
        if kittens > 35.0 && self.effect(Effect::PactsAvailable) > 0.0 {
            self.karma_kittens += millennia as f64
                * self.karma_earned_by_kittens(kittens)
                * unlimited_dr(
                    self.effect(Effect::KittensKarmaPerMinneliaRatio)
                        * (1.0 + 0.1 * (f64::from(self.religion.transcendence_tier) - 25.0))
                            .max(1.0)
                        * self.effect(Effect::PactsAvailable),
                    100.0,
                );
            self.update_karma();
        }
    }
}
