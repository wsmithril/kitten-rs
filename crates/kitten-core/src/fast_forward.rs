use crate::{
    Building, Game, HousingTarget, Resource,
    content::{Craft, Effect, Upgrade},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SettlementError {
    Stalled,
    InvalidState(crate::StateError),
}

impl Game {
    pub(crate) fn apply_redshift(
        &mut self,
        days: f64,
        random: &mut impl FnMut() -> f64,
        events: &mut Vec<String>,
    ) -> Result<Option<HousingTarget>, SettlementError> {
        self.update_resource_pool();
        self.update_space(events);
        self.update_rates();
        let mut limits = [None; Resource::ALL.len()];
        for resource in Resource::ALL {
            let rate = self.resources[resource].rate;
            if rate != 0.0 && (resource != Resource::Catnip || rate >= 0.0) {
                if let Some(cap) = self.capacity(resource).filter(|cap| *cap != 0.0) {
                    limits[resource as usize] = Some(self.amount(resource).max(cap));
                }
                self.add_unlimited(resource, rate * days * 10.0);
            }
        }
        self.buildings_fast_forward(days);
        self.workshop_fast_forward(days);
        self.village_fast_forward(days, random, events);
        self.space_fast_forward(days);
        self.religion_fast_forward(days, events)?;
        for resource in Resource::ALL {
            if self.capacity(resource).is_some_and(|cap| cap != 0.0)
                && let Some(limit) = limits[resource as usize]
            {
                self.resources[resource].amount = self.amount(resource).min(limit);
            }
        }
        Ok(self.transfer_redshift_heat(days, random, events))
    }

    fn buildings_fast_forward(&mut self, days: f64) {
        self.pollution_fast_forward(days * 10.0);
        if self.time.redshift_gflops_enabled {
            let produced = Building::AiCore
                .effects(self)
                .get(&Effect::GflopsPerTickBase)
                .copied()
                .unwrap_or(0.0)
                * f64::from(self.active(Building::AiCore))
                * days
                * 10.0;
            self.resources[Resource::Gflops].amount += produced;
        }
        let active = self.active(Building::Steamworks);
        if active == 0 || !self.upgrade(Upgrade::FactoryAutomation) {
            return;
        }
        self.buildings[Building::Steamworks]
            .automation
            .get_or_insert(true);
        if self.capacity(Resource::Wood).unwrap_or(0.0) == 0.0
            || self.capacity(Resource::Minerals).unwrap_or(0.0) == 0.0
        {
            return;
        }
        let rate = (0.02 * (f64::from(active) + 1.0)).min(0.9);
        let interval = if self.upgrade(Upgrade::AdvancedAutomation) {
            200.0
        } else {
            400.0
        };
        let count = (days / interval).floor() as u64;
        let crafts = [Craft::Beam, Craft::Slab, Craft::Plate].map(|craft| {
            if craft == Craft::Plate && !self.upgrade(Upgrade::PneumaticPress) {
                return 0.0;
            }
            let price = &craft.definition().prices[0];
            let mut quantity = self.amount(price.resource);
            let cap = self.capacity(price.resource).unwrap_or(0.0);
            let mut total = 0.0;
            for _ in 0..count {
                if quantity < cap * 0.98 {
                    break;
                }
                let amount = (quantity.min(cap) * rate / price.amount).floor();
                if amount <= 0.0 {
                    break;
                }
                total += amount;
                quantity -= amount * price.amount;
            }
            total
        });
        if crafts.iter().all(|count| *count == 0.0) {
            return;
        }
        self.buildings[Building::Steamworks].jammed = true;
        if self.buildings[Building::Steamworks].automation != Some(true) {
            return;
        }
        for (craft, amount) in [Craft::Plate, Craft::Slab, Craft::Beam]
            .into_iter()
            .zip(crafts.into_iter().rev())
        {
            if amount > 0.0 {
                let _ = self.craft_units(craft, amount);
            }
        }
    }
}
