use crate::{
    Building, Game, SpaceBuildingBehavior,
    content::{BuildingStage, Challenge, Effect, SpaceBuilding},
    math::limited_dr,
    state::PollutionEffects,
};

impl Game {
    pub(crate) fn cache_pollution_per_tick(&mut self) {
        self.pollution.per_tick = self.effect(Effect::CathPollutionPerTickProd)
            * self.pollution_production_ratio()
            * (1.0 + self.effect(Effect::CathPollutionRatio))
            + self.effect(Effect::CathPollutionPerTickCon)
            - self.pollution.amount * self.pollution.effects.dissipation_ratio;
    }

    pub(crate) fn pollution_fast_forward(&mut self, ticks: f64) {
        self.cache_pollution_per_tick();
        let rate = self.pollution.effects.dissipation_ratio;
        if rate == 0.0 {
            self.pollution.amount += self.pollution.per_tick * ticks;
        } else {
            let decay = -rate;
            let produced = self.effect(Effect::CathPollutionPerTickProd)
                * self.pollution_production_ratio()
                * (1.0 + self.effect(Effect::CathPollutionRatio))
                + self.effect(Effect::CathPollutionPerTickCon);
            let exponential = (decay * ticks).exp();
            self.pollution.amount =
                (((self.pollution.amount * decay + produced) * exponential - produced) / decay)
                    .max(0.0);
        }
    }

    pub(crate) fn energy_shortage_multiplier(&self) -> f64 {
        let ratio = (self.energy.production / self.energy.consumption).max(0.25);
        let challenge = &self.items.challenges[Challenge::Energy as usize];
        if challenge.completions > 0 && !challenge.active {
            1.0 - (1.0 - ratio) / 2.0
        } else {
            ratio
        }
    }

    pub(crate) fn pollution_production_ratio(&self) -> f64 {
        let energy = |building: Building| {
            building
                .effects(self)
                .get(&Effect::EnergyProduction)
                .copied()
                .unwrap_or(0.0)
                * f64::from(self.active(building))
        };
        let mut clean = energy(Building::Reactor) / 2.0;
        for building in [Building::Pasture, Building::Aqueduct] {
            if self.buildings[building].stage == BuildingStage::Upgraded {
                clean += energy(building);
            }
        }
        clean += SpaceBuilding::Sattelite
            .effects(self)
            .get(&Effect::EnergyProduction)
            .copied()
            .unwrap_or(0.0)
            * f64::from(self.item_on(SpaceBuilding::Sattelite));
        let total = clean + energy(Building::Magneto) + energy(Building::Steamworks);
        if total == 0.0 {
            1.0
        } else {
            1.0 - clean / total / 2.0
        }
    }

    pub(crate) fn pollution_level(&self) -> u32 {
        let amount = self.pollution.amount;
        if amount > 0.0 {
            (amount * 10.0 / 1e7).log10().floor().max(0.0) as u32
        } else {
            0
        }
    }

    pub(crate) fn update_pollution_effects(&mut self) {
        let amount = self.pollution.amount;
        let level = self.pollution_level();
        let mut effects = PollutionEffects::default();
        if self.challenge_active(Challenge::PostApocalypse) {
            effects.dissipation_ratio = 0.0;
            self.pollution.housing_price_penalty = level.saturating_sub(8);
        }
        if level >= 2 {
            effects.catnip_ratio = limited_dr(-0.5 - 0.1 * amount.ln(), 10.0) / 10.0;
            effects.happiness = -amount.ln()
                * match level {
                    2 => 1.08,
                    3 => 1.18,
                    _ => 1.2,
                };
            effects.arrival_slowdown = match level {
                2 => {
                    if amount >= 5e8 {
                        1.0 + 1.68e-8 * (amount - 5e8)
                    } else {
                        0.0
                    }
                }
                3 => amount.log10() * 1.11,
                _ => amount.log10() * 1.2,
            };
            if level >= 4 {
                effects.solar_revolution_ratio = -(1e-10 * (amount - 1e10) / 9.0).min(1.0);
            }
        } else if level == 1 {
            effects.catnip_ratio = -0.2 - (amount - 1e7) * 0.05 / 1e8;
            if amount >= 5e7 {
                effects.happiness = -3.2e-7 * (amount - 5e7);
            }
        } else if amount >= 5e6 {
            effects.catnip_ratio = -0.2 * (amount - 5e6) / 5e6;
        }
        effects.catnip_ratio = effects.catnip_ratio.max(-0.75);
        self.pollution.effects = effects;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn energy_shortages_keep_the_floor_and_completed_challenge_reward() {
        let mut game = Game::default();
        game.energy.consumption = 100.0;
        for (production, expected) in [(0.0, 0.25), (10.0, 0.25), (50.0, 0.5)] {
            game.energy.production = production;
            assert_eq!(game.energy_shortage_multiplier(), expected);
        }
        game.items.challenges[Challenge::Energy as usize].completions = 1;
        assert_eq!(game.energy_shortage_multiplier(), 0.75);
        game.items.challenges[Challenge::Energy as usize].active = true;
        assert_eq!(game.energy_shortage_multiplier(), 0.5);
    }
}
