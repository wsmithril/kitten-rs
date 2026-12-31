use crate::{
    Building, EmbassyNation, Game, ReligiousUpgrade, Resource, TimeUpgrade,
    content::{Price, SpaceBuilding, Upgrade, VoidUpgrade},
    resources::adjust_resource_balance,
};

struct BudgetBalance {
    resource: Resource,
    amount: f64,
}

struct PurchaseBudget<'a> {
    game: &'a Game,
    balances: Vec<BudgetBalance>,
}

impl PurchaseBudget<'_> {
    fn purchase(&mut self, prices: &[Price]) -> bool {
        if !prices.iter().all(|price| {
            price.amount.is_finite()
                && price.amount >= 0.0
                && self
                    .balances
                    .iter()
                    .find(|balance| balance.resource == price.resource)
                    .map_or_else(
                        || self.game.amount(price.resource),
                        |balance| balance.amount,
                    )
                    >= price.amount
        }) {
            return false;
        }
        for price in prices {
            let index = self
                .balances
                .iter()
                .position(|balance| balance.resource == price.resource)
                .unwrap_or_else(|| {
                    self.balances.push(BudgetBalance {
                        resource: price.resource,
                        amount: self.game.amount(price.resource),
                    });
                    self.balances.len() - 1
                });
            let balance = &mut self.balances[index];
            balance.amount = adjust_resource_balance(
                price.resource,
                balance.amount,
                self.game.capacity(price.resource),
                -price.amount,
            )
            .amount;
        }
        true
    }
}

impl Game {
    fn affordable_bulk_quantity(
        &self,
        maximum: u32,
        mut prices_at: impl FnMut(u32) -> Option<Vec<Price>>,
    ) -> u32 {
        let mut budget = PurchaseBudget {
            game: self,
            balances: Vec::new(),
        };
        for offset in 0..maximum {
            let Some(prices) = prices_at(offset) else {
                return offset;
            };
            if !budget.purchase(&prices) {
                return offset;
            }
        }
        maximum
    }

    /// Executable quantity for the native Bonfire All operation.
    pub fn building_all_quantity(&self, building: Building) -> u32 {
        if !self.buildings[building].unlocked {
            return 0;
        }
        let definition = building.definition();
        let current = self.count(building);
        let maximum = if definition.flags.no_stackable {
            1
        } else {
            10000
        };
        self.affordable_bulk_quantity(maximum, |offset| {
            let count = current.checked_add(offset)?;
            if count == u32::MAX
                || f64::from(count) >= definition.numbers.limit_build.unwrap_or(f64::INFINITY)
                || definition.flags.no_stackable && count > 0
            {
                return None;
            }
            Some(self.building_prices_at_count(building, true, count))
        })
    }

    /// Executable quantity for the native Space All operation.
    pub fn space_building_all_quantity(&self, building: SpaceBuilding) -> u32 {
        if !self.space_visible() || !self.items.space[building as usize].unlocked {
            return 0;
        }
        let maximum = if self.requires_space_housing_confirmation(building) {
            1
        } else {
            10000
        };
        self.affordable_bulk_quantity(maximum, |offset| {
            let count = self.item_count(building).checked_add(offset)?;
            (count < u32::MAX).then(|| self.space_building_prices_at_count(building, count))
        })
    }

    /// Executable quantity for the native Time All operation.
    pub fn time_upgrade_all_quantity(&self, upgrade: TimeUpgrade) -> u32 {
        if !self.time_upgrade_available(upgrade) {
            return 0;
        }
        let item = upgrade.purchase();
        let current = self.item_count(item);
        let active = self.item_on(item);
        let maximum = if self.requires_time_housing_confirmation(upgrade) {
            1
        } else {
            10000
        };
        let integer_limit = match upgrade {
            TimeUpgrade::Chronoforge(_) => i64::from(u32::MAX),
            TimeUpgrade::VoidSpace(_) => i64::MAX,
        };
        let limit = if upgrade == TimeUpgrade::VoidSpace(VoidUpgrade::Cryochambers) {
            self.time.cryochamber_limit() as f64
        } else {
            item.definition()
                .numbers
                .limit_build
                .unwrap_or(f64::INFINITY)
        };
        let all_off = current > 0 && active == 0 && self.time_upgrade_togglable(upgrade);
        self.affordable_bulk_quantity(maximum, |offset| {
            let count = current.checked_add(i64::from(offset))?;
            let active = if all_off {
                active
            } else {
                active.checked_add(i64::from(offset))?
            };
            if count >= integer_limit || active >= integer_limit || count as f64 >= limit {
                return None;
            }
            Some(self.time_upgrade_prices_at_count(upgrade, count))
        })
    }

    /// Executable quantity for the native religious All operation.
    pub fn religious_upgrade_all_quantity(&self, upgrade: ReligiousUpgrade) -> u32 {
        if !self.religious_upgrade_available(upgrade) {
            return 0;
        }
        let item = upgrade.purchase();
        let current = self.item_count(item) as u32;
        let active = self.item_on(item) as u32;
        let repeatable = self.religious_upgrade_repeatable(upgrade);
        if !repeatable && current > 0 {
            return 0;
        }
        self.affordable_bulk_quantity(if repeatable { 10000 } else { 1 }, |offset| {
            let count = current.checked_add(offset)?;
            let active = active.checked_add(offset)?;
            if count == u32::MAX || active == u32::MAX {
                return None;
            }
            Some(self.religious_prices_at_count(upgrade, count))
        })
    }

    /// Executable quantity for the native embassy All operation.
    pub fn embassy_all_quantity(&self, nation: EmbassyNation) -> u32 {
        if !self.embassy_available(nation) {
            return 0;
        }
        let current = self.diplomacy.embassy_level(nation);
        self.affordable_bulk_quantity(10000, |offset| {
            let level = current.checked_add(offset)?;
            (level < u32::MAX).then(|| self.embassy_prices_at_level(nation, level))
        })
    }

    /// Executable quantity for the native cryochamber repair All operation.
    pub fn fix_cryochamber_all_quantity(&self) -> u32 {
        let used = &self.items.void_space[VoidUpgrade::UsedCryochambers as usize];
        let cryo = &self.items.void_space[VoidUpgrade::Cryochambers as usize];
        if !self.upgrade(Upgrade::Chronoforge) || used.count <= 0 {
            return 0;
        }
        self.affordable_bulk_quantity(1000, |offset| {
            let offset = i64::from(offset);
            if offset >= used.count
                || used.active.checked_sub(offset)? == 0
                || cryo.count.checked_add(offset)? == i64::MAX
                || cryo.active.checked_add(offset)? == i64::MAX
            {
                return None;
            }
            Some(self.fix_cryochamber_prices().to_vec())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Action, BuildAmount, SpaceBuildingBehavior, TimeUpgradeBehavior,
        content::{BuildingStage, Challenge, ChronoforgeUpgrade, ReligionUpgrade, Tech},
        queue::{QueueAmount, QueueSource, QueueTarget},
    };

    fn funded() -> Game {
        let mut game = Game::default();
        for resource in Resource::ALL {
            game.resources[resource].amount = 1000000.75;
        }
        game
    }

    #[test]
    fn bonfire_all_matches_native_special_prices_and_keeps_game_unchanged() {
        for challenge in [
            None,
            Some(Challenge::BlackSky),
            Some(Challenge::Pacifism),
            Some(Challenge::PostApocalypse),
            Some(Challenge::UnicornTears),
        ] {
            for (building, stage) in [
                (Building::Field, BuildingStage::Base),
                (Building::Warehouse, BuildingStage::Upgraded),
                (Building::Harbor, BuildingStage::Base),
                (Building::Calciner, BuildingStage::Base),
                (Building::Steamworks, BuildingStage::Base),
            ] {
                let mut game = funded();
                if let Some(challenge) = challenge {
                    game.items.challenges[challenge as usize].active = true;
                }
                game.buildings[building].unlocked = true;
                game.buildings[building].stage = stage;
                game.pollution.amount = 1e12;
                let before = game.clone();
                let quantity = game.building_all_quantity(building);
                assert_eq!(game, before);
                let _ = game.execute(
                    Action::BuildBatch {
                        building,
                        amount: BuildAmount::All,
                    },
                    &mut || 0.5,
                );
                assert_eq!(quantity, game.count(building), "{building:?} {challenge:?}");
            }
        }
    }

    #[test]
    fn space_and_time_all_match_confirmation_limits_and_signed_counts() {
        for housing_confirmation in [false, true] {
            let mut initial = funded();
            initial.research.researched.insert(Tech::Rocketry);
            initial.research.researched.insert(Tech::VoidSpace);
            initial
                .items
                .upgrades
                .researched
                .insert(Upgrade::Chronoforge);
            if housing_confirmation {
                initial.research.researched.insert(Tech::Archery);
            }
            for space in [SpaceBuilding::Sattelite, SpaceBuilding::SpaceStation] {
                let mut game = initial.clone();
                game.items.space[space as usize].unlocked = true;
                game.items.challenges[Challenge::BlackSky as usize].active = true;
                space.recalculate(&mut game);
                let quantity = game.space_building_all_quantity(space);
                let _ = game.execute(
                    Action::BuildSpace {
                        building: space,
                        amount: BuildAmount::All,
                    },
                    &mut || 0.5,
                );
                assert_eq!(quantity, game.item_count(space));
                if housing_confirmation && space == SpaceBuilding::SpaceStation {
                    assert_eq!(quantity, 1);
                }
            }
            for upgrade in [
                TimeUpgrade::Chronoforge(ChronoforgeUpgrade::TemporalBattery),
                TimeUpgrade::VoidSpace(VoidUpgrade::Cryochambers),
                TimeUpgrade::VoidSpace(VoidUpgrade::UsedCryochambers),
            ] {
                let mut game = initial.clone();
                game.buildings[Building::Chronosphere].count = 8;
                game.buildings[Building::Chronosphere].active = 8;
                VoidUpgrade::Cryochambers.recalculate(&mut game);
                match upgrade {
                    TimeUpgrade::Chronoforge(id) => {
                        game.items.chronoforge[id as usize].unlocked = true
                    }
                    TimeUpgrade::VoidSpace(id) => {
                        game.items.void_space[id as usize].unlocked = true
                    }
                }
                if upgrade == TimeUpgrade::VoidSpace(VoidUpgrade::UsedCryochambers) {
                    let state = &mut game.items.void_space[VoidUpgrade::UsedCryochambers as usize];
                    state.count = -2;
                    state.active = -2;
                }
                let before = game.clone();
                let quantity = game.time_upgrade_all_quantity(upgrade);
                assert_eq!(game, before);
                let count = game.item_count(upgrade.purchase());
                let _ = game.execute(
                    Action::BuildTime {
                        upgrade,
                        amount: BuildAmount::All,
                    },
                    &mut || 0.5,
                );
                assert_eq!(
                    i64::from(quantity),
                    game.item_count(upgrade.purchase()) - count,
                    "{upgrade:?}"
                );
                if housing_confirmation
                    && upgrade == TimeUpgrade::VoidSpace(VoidUpgrade::Cryochambers)
                {
                    assert_eq!(quantity, 1);
                }
            }
        }
    }

    #[test]
    fn religion_embassies_and_repairs_match_native_payments() {
        let mut game = funded();
        game.religion.worship = 1e9;
        let upgrade = ReligiousUpgrade::Sun(ReligionUpgrade::Solarchant);
        game.religion.repeatable.insert(ReligionUpgrade::Solarchant);
        let quantity = game.religious_upgrade_all_quantity(upgrade);
        let mut bought = game.clone();
        bought
            .execute(
                Action::BuyReligious {
                    upgrade,
                    amount: BuildAmount::All,
                },
                &mut || 0.5,
            )
            .unwrap();
        assert_eq!(i64::from(quantity), bought.item_count(upgrade.purchase()));

        let nation = EmbassyNation::Lizards;
        game.diplomacy.discovered.insert(nation.race());
        game.research.researched.insert(Tech::Writing);
        let quantity = game.embassy_all_quantity(nation);
        let mut built = game.clone();
        built
            .execute(
                Action::BuildEmbassy {
                    nation,
                    amount: BuildAmount::All,
                },
                &mut || 0.5,
            )
            .unwrap();
        assert_eq!(quantity, built.diplomacy.embassy_level(nation));

        game.items.upgrades.researched.insert(Upgrade::Chronoforge);
        game.items.void_space[VoidUpgrade::UsedCryochambers as usize].count = 3;
        game.items.void_space[VoidUpgrade::UsedCryochambers as usize].active = 2;
        game.resources[Resource::Void].amount = 1500.75;
        let quantity = game.fix_cryochamber_all_quantity();
        let mut fixed = game.clone();
        fixed
            .execute(Action::FixCryochambers(BuildAmount::All), &mut || 0.5)
            .unwrap();
        assert_eq!(quantity, 2);
        assert_eq!(
            i64::from(quantity),
            game.item_count(VoidUpgrade::UsedCryochambers)
                - fixed.item_count(VoidUpgrade::UsedCryochambers)
        );
    }

    #[test]
    fn native_all_cap_and_queue_single_purchase_limits_are_explicit() {
        let mut game = funded();
        game.effects
            .insert(crate::content::Effect::PriceRatio, -1e20);
        game.buildings[Building::Field].unlocked = true;
        assert_eq!(game.building_all_quantity(Building::Field), 10000);
        game.execute(
            Action::BuildBatch {
                building: Building::Field,
                amount: BuildAmount::All,
            },
            &mut || 0.5,
        )
        .unwrap();
        assert_eq!(game.count(Building::Field), 10000);

        game.queue.capacity = 5;
        game.queue.entries.clear();
        game.queue.sources.insert(QueueSource::Technologies);
        game.research.unlocked.insert(Tech::Calendar);
        let target = QueueTarget::Research(Tech::Calendar);
        assert_eq!(game.queue_quantity(target, QueueAmount::Fill), 1);
        game.execute(
            Action::Enqueue {
                target,
                amount: QueueAmount::Fill,
            },
            &mut || 0.5,
        )
        .unwrap();
        assert_eq!(game.queue_quantity(target, QueueAmount::Fill), 0);
        assert_eq!(game.queue.len(), 1);
    }
}
