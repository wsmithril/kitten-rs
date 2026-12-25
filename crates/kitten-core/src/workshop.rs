use crate::content::{Craft, Effect, SpaceBuilding, Upgrade};
use crate::math::{limited_dr, unlimited_dr};
use crate::state::WorkshopCapacities;
use crate::{
    ActionError, Building, Game, Job, Resource, SpaceBuildingBehavior, TICKS_PER_SECOND, Tech,
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CraftAmount {
    Small,
    Medium,
    Large,
    All,
}

impl Game {
    pub fn craft_quantity(&self, craft: Craft, amount: CraftAmount) -> f64 {
        let maximum = self
            .craft_prices(craft)
            .iter()
            .map(|price| self.amount(price.resource) / price.amount)
            .fold(f64::MAX, f64::min)
            .floor();
        match amount {
            CraftAmount::Small => 1.0_f64.max((maximum * 0.01).floor()),
            CraftAmount::Medium => 25.0_f64.max((maximum * 0.05).floor()),
            CraftAmount::Large => 100.0_f64.max((maximum * 0.1).floor()),
            CraftAmount::All => maximum,
        }
    }

    pub fn requires_craft_confirmation(&self, craft: Craft, amount: CraftAmount) -> bool {
        let winter_days = 100.0
            - if self.current_season() == crate::Season::Winter {
                self.calendar.day
            } else {
                0.0
            };
        craft == Craft::Wood
            && amount == CraftAmount::All
            && (self.net_rate(Resource::Catnip) < 0.0
                || winter_days * self.village.food_advisor_rate * 10.0 <= 0.0)
    }

    pub(crate) fn craft_batch(
        &mut self,
        craft: Craft,
        amount: CraftAmount,
    ) -> Result<String, ActionError> {
        if self.count(Building::Workshop) == 0 || !self.items.crafts[craft as usize].unlocked {
            return Err(ActionError::RecipeLocked);
        }
        let count = self.craft_quantity(craft, amount);
        if !count.is_finite() || count <= 0.0 || count == f64::MAX {
            return Err(ActionError::InsufficientResources);
        }
        self.craft_for_player(craft, count)
    }
    pub fn free_engineers(&self) -> usize {
        self.village
            .kittens
            .iter()
            .filter(|kitten| {
                kitten.job == Some(Job::Engineer) && kitten.engineer_specialty.is_none()
            })
            .count()
    }

    pub(crate) fn specialize_engineer(
        &mut self,
        craft: Craft,
        assign: bool,
    ) -> Result<String, ActionError> {
        if !self.research.researched.contains(Tech::Mechanization)
            || self.count(Building::Workshop) == 0
            || !self.items.crafts[craft as usize].unlocked
        {
            return Err(ActionError::RecipeLocked);
        }
        self.change_craft_worker(craft, assign)?;
        Ok(format!(
            "{} engineer: {}.",
            if assign { "Assigned" } else { "Unassigned" },
            craft.resource().label()
        ))
    }

    pub(crate) fn assign_craft_worker(&mut self, craft: Craft) -> bool {
        self.change_craft_worker(craft, true).is_ok()
    }

    fn change_craft_worker(&mut self, craft: Craft, assign: bool) -> Result<(), ActionError> {
        let mut candidates: Vec<_> = self
            .village
            .kittens
            .iter()
            .enumerate()
            .rev()
            .filter(|(_, kitten)| {
                kitten.job == Some(Job::Engineer)
                    && kitten.engineer_specialty == if assign { None } else { Some(craft) }
            })
            .map(|(index, _)| index)
            .collect();
        if self.upgrade(Upgrade::Register) && self.leader().is_some() {
            candidates.sort_by(|&a, &b| {
                self.village.kittens[b].skills[Job::Engineer as usize]
                    .total_cmp(&self.village.kittens[a].skills[Job::Engineer as usize])
            });
            candidates.sort_by_key(|&index| std::cmp::Reverse(self.village.kittens[index].rank));
        }
        let index = if assign {
            candidates.first()
        } else {
            candidates.last()
        }
        .copied()
        .ok_or(ActionError::NoEngineers)?;
        self.village.kittens[index].engineer_specialty = assign.then_some(craft);
        if assign && craft == Craft::Wood {
            self.award_badge(crate::content::Badge::Evergreen);
        }
        Ok(())
    }

    pub(crate) fn population_production_multiplier(&self) -> f64 {
        let scaling = self.effect(Effect::SimScalingRatio);
        if scaling == 0.0 {
            1.0
        } else {
            1.0 / (1.0 + limited_dr(self.effect(Effect::MaxKittensRatio), 1.0)) * (1.0 + scaling)
        }
    }

    pub fn engineer_craft_rate(&self, craft: Craft) -> f64 {
        let definition = craft.definition();
        let effect = match definition.numbers.tier {
            1 => Some(Effect::T1CraftRatio),
            2 => Some(Effect::T2CraftRatio),
            3 => Some(Effect::T3CraftRatio),
            4 => Some(Effect::T4CraftRatio),
            5 => Some(Effect::T5CraftRatio),
            _ => None,
        };
        let tier = effect.map_or(0.0, |effect| self.effect(effect))
            + self.effect(Effect::UniversalKnowHow);
        let tier = if tier == 0.0 { 1.0 } else { tier };
        self.village.engineer_production[craft as usize]
            * if self.upgrade(Upgrade::NeuralNetworks) {
                2.0
            } else {
                1.0
            }
            * self.population_production_multiplier()
            * tier
            / (600.0 * f64::from(TICKS_PER_SECOND) * definition.numbers.progress_handicap)
    }

    pub(crate) fn update_workshop(&mut self) {
        self.refresh_workshop_capacities();
        self.craft_by_engineers(1.0);
    }

    pub(crate) fn workshop_fast_forward(&mut self, days: f64) {
        self.refresh_workshop_capacities();
        self.craft_by_engineers(days * 10.0);
    }

    fn refresh_workshop_capacities(&mut self) {
        let building_science = self.building_effect(Effect::ScienceMax);
        let space_science: f64 = SpaceBuilding::ALL
            .into_iter()
            .map(|id| id.effect_contribution(self, Effect::ScienceMax))
            .sum();
        let mut science_limit = (building_science
            + self.effect(Effect::PyramidSpaceCompendiumRatio) * space_science)
            * if self.iron_will { 10.0 } else { 1.0 };
        if self.perk(crate::content::Perk::CodexLeviathanianus) {
            let libraries =
                f64::from(self.item_count(crate::content::TranscendenceUpgrade::BlackLibrary));
            let bonus = 1.0
                + libraries
                    * (self.item_effect(
                        crate::content::Item::Transcendence(
                            crate::content::TranscendenceUpgrade::BlackLibrary,
                        ),
                        Effect::CompendiaTTBoostRatio,
                    ) + self.effect(Effect::BlackLibraryBonus));
            science_limit *= 1.0 + 0.05 * bonus * f64::from(self.religion.transcendence_tier);
        }
        science_limit += self.building_effect(Effect::ScienceMaxCompendia);
        let manuscripts = self.amount(Resource::Manuscript).floor();
        let faith_ratio = self.effect(Effect::FaithFromManuscripts);
        let faith = if faith_ratio > 0.0 {
            let unimpeded = 10000.0 + self.building_effect(Effect::FaithMax) * 0.15;
            let threshold = 0.02 * unimpeded * (unimpeded + 1.0) / 2.0;
            (if manuscripts > threshold {
                unimpeded * limited_dr(1.0 + 0.021715 * (manuscripts / threshold).ln(), 10.0)
            } else {
                unlimited_dr(manuscripts, 0.02)
            }) * faith_ratio
        } else {
            0.0
        };
        self.workshop_capacities = WorkshopCapacities {
            oil: (self.amount(Resource::Tanker) * 500.0).floor(),
            science: (self.amount(Resource::Compedium) * 10.0)
                .floor()
                .min(science_limit),
            culture: unlimited_dr(manuscripts, 0.01)
                * (1.0 + self.effect(Effect::CultureFromManuscripts)),
            faith,
        };
    }

    pub(crate) fn craft_by_engineers(&mut self, times: f64) {
        for craft in Craft::ALL {
            let prices = self.craft_prices(craft);
            let limited = self.storage_limited(&prices);
            self.items.crafts[craft as usize].storage_limited = limited;
            if self.craft_engineers(craft) == 0 {
                continue;
            }
            let progress = self.items.crafts[craft as usize].progress.max(0.0)
                + times * self.engineer_craft_rate(craft);
            if progress >= 1.0 {
                let available = prices
                    .iter()
                    .map(|price| self.amount(price.resource) / price.amount)
                    .fold(f64::MAX, f64::min);
                let progress = progress.min(available);
                let units = progress.floor();
                if !limited && self.craft_units(craft, units).is_ok() {
                    self.items.crafts[craft as usize].progress = progress - units;
                }
            } else if prices
                .iter()
                .all(|price| self.amount(price.resource) >= price.amount * progress)
            {
                self.items.crafts[craft as usize].progress = progress;
            }
        }
    }
}
