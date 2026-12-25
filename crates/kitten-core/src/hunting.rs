use crate::content::{Challenge, Effect, KittenTrait, Perk, Upgrade};
use crate::math::{binomial, geometric, irwin_hall};
use crate::{ActionError, Building, Game, Resource, Tech};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HuntAmount {
    Squads(u32),
    Fifth,
    Half,
    All,
}

impl Game {
    pub fn hunting_unlocked(&self) -> bool {
        self.research.researched.contains(Tech::Archery)
            && !self.challenge_active(Challenge::Pacifism)
    }

    pub fn hunt_cost(&self) -> f64 {
        100.0 - self.effect(Effect::HuntCatpowerDiscount)
    }

    pub fn hunt_squads(&self, amount: HuntAmount) -> f64 {
        let maximum = (self.amount(Resource::Manpower) / self.hunt_cost()).floor();
        match amount {
            HuntAmount::Squads(count) => maximum.min(f64::from(count)),
            HuntAmount::Fifth => (maximum / 5.0).floor(),
            HuntAmount::Half => (maximum / 2.0).floor(),
            HuntAmount::All => maximum,
        }
    }

    pub(crate) fn hunt(
        &mut self,
        amount: HuntAmount,
        random: &mut impl FnMut() -> f64,
    ) -> Result<String, ActionError> {
        if !self.hunting_unlocked() {
            return Err(ActionError::HuntingLocked);
        }
        let cost = self.hunt_cost();
        if !cost.is_finite() || cost <= 0.0 {
            return Err(ActionError::InvalidHuntCost);
        }
        let squads = self.hunt_squads(amount);
        if squads < 1.0 {
            return Err(ActionError::InsufficientResources);
        }
        self.add(Resource::Manpower, -squads * cost);
        if squads >= 1000.0 {
            self.items.challenges[Challenge::Pacifism as usize].unlocked = true;
        }
        let chance = if self.perk(Perk::Alicornmancy) && self.count(Building::UnicornPasture) == 0 {
            0.25
        } else {
            0.05
        };
        let unicorns = binomial(squads, chance, random);
        self.add(Resource::Unicorns, unicorns);
        if self.amount(Resource::Zebras) >= 10.0 {
            let ratio = 1.0 + self.effect(Effect::BloodstoneRatio);
            let mut remaining = squads;
            if self.amount(Resource::Bloodstone) == 0.0 {
                let first = geometric(0.05 * ratio, random);
                if first <= remaining {
                    self.add(Resource::Bloodstone, 1.0);
                }
                remaining = (remaining - first).max(0.0);
            }
            let bloodstone = binomial(remaining, 0.005 * ratio, random);
            self.add(Resource::Bloodstone, bloodstone);
        }
        let hunter =
            self.effect(Effect::HunterRatio) + self.leader_trait_bonus(KittenTrait::Manager);
        if self.iron_will && self.upgrade(Upgrade::GoldOre) {
            let gold_hunts = binomial(squads, 0.25, random);
            let gold = 5.0 * irwin_hall(gold_hunts, random)
                + 5.0 * hunter * irwin_hall(gold_hunts, random);
            self.add(Resource::Gold, gold);
        }
        let ivory_hunts = binomial(squads, 0.45 + 0.02 * hunter, random);
        let ivory = 50.0 * irwin_hall(ivory_hunts, random)
            + 40.0 * hunter * irwin_hall(ivory_hunts, random);
        self.add(Resource::Ivory, ivory);
        let furs = 80.0 * irwin_hall(squads, random) + 65.0 * hunter * irwin_hall(squads, random);
        self.add(Resource::Furs, furs);
        Ok(format!("Hunted with {squads:.0} squads."))
    }
}
