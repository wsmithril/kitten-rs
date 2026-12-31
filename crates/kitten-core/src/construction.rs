use crate::buildings::BuildingBehavior;
use crate::content::{
    BuildingEffect, BuildingStage, Effect, Policy, Price, ResourceEffect, Upgrade,
};
use crate::math::limited_dr;
use crate::{ActionError, Building, Game, PolicyBehavior, Resource, ResourceBehavior, Tech};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BuildAmount {
    Count(u32),
    All,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SaleAmount {
    Count(u32),
    All,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActivationChange {
    Increase(u32),
    Decrease(u32),
    EnableAll,
    DisableAll,
}

impl Game {
    pub(crate) fn leave_iron_will(&mut self) {
        self.iron_will = false;
        Policy::Liberty.recalculate(self);
        Building::ZebraOutpost.refresh(self);
        self.buildings[Building::ZebraOutpost].jammed = false;
        use crate::content::{EffectUpdate, EffectUpdates};
        self.apply_upgrades(&Some(EffectUpdates(vec![
            EffectUpdate::Policies(vec![Policy::SharkRelationsBotanists]),
            EffectUpdate::Upgrades(vec![
                Upgrade::HuntingArmor,
                Upgrade::Bolas,
                Upgrade::CompositeBow,
            ]),
        ])));
        self.diplomacy.terms = crate::diplomacy::TradeTerms::Standard;
    }

    pub fn building_label(&self, building: Building) -> &'static str {
        &building
            .definition()
            .stage(self.buildings[building].stage.index())
            .label
    }

    pub fn building_description(&self, building: Building) -> &'static str {
        &building
            .definition()
            .stage(self.buildings[building].stage.index())
            .description
    }

    pub fn building_togglable(&self, building: Building) -> bool {
        match building {
            Building::Mine | Building::Quarry => {
                return self.research.researched.contains(Tech::Ecology);
            }
            Building::OilWell => return self.upgrade(Upgrade::Pumpjack),
            Building::Biolab => return self.upgrade(Upgrade::Biofuel),
            _ => {}
        }
        let row = building.definition();
        row.stage(self.buildings[building].stage.index())
            .flags
            .togglable
            .or(row.flags.togglable)
            .unwrap_or(false)
    }

    pub fn building_on_off_togglable(&self, building: Building) -> bool {
        let row = building.definition();
        row.flags.togglable_on_off
            || row
                .stage(self.buildings[building].stage.index())
                .flags
                .togglable_on_off
    }

    pub fn change_building_active(
        &mut self,
        building: Building,
        change: ActivationChange,
    ) -> Result<String, ActionError> {
        if matches!(
            change,
            ActivationChange::Increase(0) | ActivationChange::Decrease(0)
        ) {
            return Err(ActionError::InvalidBuildingAmount);
        }
        if !self.building_togglable(building) {
            return Err(ActionError::NoProductionSwitch);
        }
        let previous = self.active(building);
        let count = self.count(building);
        let active = match change {
            ActivationChange::Increase(amount) => previous.saturating_add(amount).min(count),
            ActivationChange::Decrease(amount) => previous.saturating_sub(amount),
            ActivationChange::EnableAll => count,
            ActivationChange::DisableAll => 0,
        };
        let partial = matches!(
            change,
            ActivationChange::Increase(_) | ActivationChange::Decrease(_)
        );
        if partial || active != previous {
            self.buildings[building].active = active;
            building.on_change(self);
            self.refresh_upgrade_targets(&building.definition().upgrades);
        }
        Ok(format!(
            "{}: {}/{} active.",
            self.building_label(building),
            self.active(building),
            count
        ))
    }

    pub fn stage_change_check(
        &self,
        building: Building,
        stage: BuildingStage,
    ) -> Result<(), ActionError> {
        let state = &self.buildings[building];
        if !state.unlocked
            || building.definition().stages.get(stage.index()).is_none()
            || state.stage == stage
            || stage.index() > state.stage.index() && !state.unlocked_stages.contains(stage)
        {
            return Err(ActionError::StageUnavailable);
        }
        Ok(())
    }

    pub(crate) fn change_building_stage(
        &mut self,
        building: Building,
        stage: BuildingStage,
    ) -> Result<String, ActionError> {
        self.stage_change_check(building, stage)?;
        let previous = self.buildings[building].stage;
        let sold = self.count(building);
        if self.count(building) > 0 {
            self.sell_buildings(building, SaleAmount::All)?;
        }
        self.buildings[building].stage = stage;
        self.buildings[building].count = 0;
        self.buildings[building].active = 0;
        building.refresh(self);
        self.refresh_upgrade_targets(&building.definition().upgrades);
        let mut undo = vec![crate::undo::UndoAction::RestoreStage { building, previous }];
        if sold > 0 {
            undo.push(crate::undo::UndoAction::RestoreSold {
                target: crate::undo::UndoTarget::Building(building),
                count: sold,
            });
        }
        self.record_undo_group(undo);
        Ok(format!(
            "Changed building stage to {}.",
            self.building_label(building)
        ))
    }

    fn refresh_upgrade_targets(&mut self, targets: &Option<crate::content::EffectUpdates>) {
        if targets.is_some() {
            self.apply_upgrades(targets);
        } else {
            self.refresh_rates();
            self.refresh_rates();
        }
    }
    fn building_modifier(&self, building: Building, effect: BuildingEffect) -> f64 {
        building
            .effect(effect)
            .map_or(0.0, |effect| self.effect(effect))
    }
    pub fn building_prices(&self, building: Building) -> Vec<Price> {
        self.building_prices_with_temporary(building, true)
    }

    pub(crate) fn building_prices_with_temporary(
        &self,
        building: Building,
        temporary: bool,
    ) -> Vec<Price> {
        self.building_prices_at_count(building, temporary, self.count(building))
    }

    pub(crate) fn building_prices_at_count(
        &self,
        building: Building,
        temporary: bool,
        count: u32,
    ) -> Vec<Price> {
        let row = building.definition();
        let stage = self.buildings[building].stage.index();
        let base_ratio = row.price_ratio(stage);
        let ratio = base_ratio
            + limited_dr(
                self.building_modifier(building, BuildingEffect::PriceRatio)
                    + self.effect(Effect::PriceRatio)
                    + self.effect(Effect::MapPriceReduction),
                base_ratio - 1.0,
            );
        let exponent =
            f64::from(count) + self.building_modifier(building, BuildingEffect::FakeBought);
        let discount = 1.0
            - limited_dr(
                self.building_modifier(building, BuildingEffect::CostReduction),
                1.0,
            );
        let mut prices: Vec<_> = row
            .stage_prices(stage)
            .iter()
            .map(|price| Price {
                resource: price.resource,
                amount: price.amount
                    * ratio.powf(exponent)
                    * if building == Building::Warehouse
                        && stage == BuildingStage::Upgraded.index()
                        && price.resource == Resource::Starchart
                    {
                        1.35_f64.powf(f64::from(count))
                    } else {
                        1.0
                    }
                    * discount
                    * (1.0
                        - limited_dr(
                            self.resource_effect(price.resource, ResourceEffect::CostReduction),
                            1.0,
                        )),
            })
            .collect();
        if building == Building::Calciner
            && count == 0
            && self.challenge_active(crate::content::Challenge::BlackSky)
        {
            for price in &mut prices {
                price.amount *= if price.resource == Resource::Titanium {
                    0.0
                } else {
                    11.0
                };
            }
        }
        let count = f64::from(count);
        if self.challenge_active(crate::content::Challenge::Pacifism)
            && building == Building::Steamworks
            && count == 0.0
        {
            for price in &mut prices {
                if price.resource == Resource::Blueprint {
                    price.amount = f64::from(
                        self.items.challenges[crate::content::Challenge::Pacifism as usize]
                            .completions,
                    ) * 5.0
                        + 1.0;
                }
            }
        }
        if temporary
            && self.challenge_active(crate::content::Challenge::PostApocalypse)
            && building == Building::Field
        {
            let level = self.pollution_level();
            let cryo = self.item_count(crate::content::VoidUpgrade::UsedCryochambers) as f64;
            if level >= 5
                && count
                    >= (95.0 - cryo - f64::from(level)).max(if self.iron_will { 15.0 } else { 7.0 })
            {
                prices.push(Price {
                    resource: Resource::Unobtainium,
                    amount: 15.0 * ratio.powf((count + cryo - 100.0).max(0.0)),
                });
            }
        }
        if temporary
            && self.challenge_active(crate::content::Challenge::UnicornTears)
            && count > 0.0
        {
            let extra = if building == Building::Warehouse && stage == 0 {
                Some((Resource::Unicorns, 2.0 * count))
            } else if building == Building::Harbor {
                Some((Resource::Tears, 2.0 * count))
            } else {
                let mut weight = crate::challenges::weighted_price(row.stage_prices(stage));
                if weight > 0.0 {
                    weight *= self
                        .effect(Effect::BonfireTearsPriceRatioChallenge)
                        .powf(count - 1.0);
                }
                if weight > 1e9 {
                    Some((Resource::Alicorn, weight.ln() - 19.7232))
                } else if weight > 100000.0 {
                    Some((Resource::Tears, weight / 100000.0))
                } else if weight >= 100.0 {
                    Some((Resource::Unicorns, weight / 100.0))
                } else {
                    None
                }
            };
            if let Some((resource, amount)) = extra {
                prices.push(Price {
                    resource,
                    amount: amount * discount,
                });
            }
        }
        prices
    }

    pub fn requires_housing_confirmation(&self, building: Building) -> bool {
        !self.settings.skip_confirmations
            && self.iron_will
            && self.research.researched.contains(Tech::Archery)
            && building
                .effects(self)
                .get(&Effect::MaxKittens)
                .is_some_and(|&amount| amount > 0.0)
    }

    pub fn building_purchase_check(&self, building: Building) -> Result<(), ActionError> {
        if !self.buildings[building].unlocked {
            return Err(ActionError::BuildingLocked);
        }
        let row = building.definition();
        let current = self.count(building);
        if f64::from(current) >= row.numbers.limit_build.unwrap_or(f64::INFINITY)
            || row.flags.no_stackable && current > 0
        {
            return Err(ActionError::BuildingLimit);
        }
        let prices = self.building_prices(building);
        if !self.can_afford(&prices) {
            return Err(ActionError::InsufficientResources);
        }
        Ok(())
    }

    pub(crate) fn build(&mut self, building: Building) -> Result<String, ActionError> {
        self.build_buildings(building, BuildAmount::Count(1))
    }

    pub(crate) fn build_buildings(
        &mut self,
        building: Building,
        amount: BuildAmount,
    ) -> Result<String, ActionError> {
        let maximum = match amount {
            BuildAmount::Count(count) => count,
            BuildAmount::All => 10000,
        };
        if maximum == 0 {
            return Err(ActionError::InvalidBuildingAmount);
        }
        self.building_purchase_check(building)?;
        let row = building.definition();
        let maximum = if row.flags.no_stackable { 1 } else { maximum };
        let mut completed = 0;
        while completed < maximum {
            if f64::from(self.count(building)) >= row.numbers.limit_build.unwrap_or(f64::INFINITY) {
                break;
            }
            let prices = self.building_prices(building);
            if !self.can_afford(&prices) {
                break;
            }
            let current = self.count(building);
            let Some(next) = current.checked_add(1) else {
                if completed == 0 {
                    return Err(ActionError::BuildingLimit);
                }
                break;
            };
            let all_off = current > 0 && self.active(building) == 0;
            self.buildings[building].count = next;
            if !(self.building_togglable(building) && all_off
                || row.flags.togglable_on_off
                    && (all_off || current == 0 && self.amount(Resource::Paragon) == 0.0))
            {
                self.buildings[building].active += 1;
            }
            self.pay(&prices);
            completed += 1;
        }
        if row.flags.break_iron_will {
            self.leave_iron_will();
        }
        self.apply_unlocks(&row.unlocks);
        building.on_change(self);
        if building == Building::AiCore && row.upgrades.is_some() {
            building.refresh(self);
        }
        self.apply_upgrades(&row.upgrades);
        self.statistics.lifetime.buildings_constructed += f64::from(completed);
        self.record_undo(crate::undo::UndoAction::RemoveBuilt {
            target: crate::undo::UndoTarget::Building(building),
            count: completed,
        });
        Ok(format!(
            "Built {} x{completed}.",
            self.building_label(building)
        ))
    }

    pub(crate) fn toggle(&mut self, building: Building) -> Result<String, ActionError> {
        let row = building.definition();
        if !self.building_togglable(building)
            && !row.flags.togglable_on_off
            && !(building == Building::Mine && self.research.researched.contains(Tech::Ecology))
        {
            return Err(ActionError::NoProductionSwitch);
        }
        if self.count(building) == 0 {
            return Err(ActionError::NoBuildingToToggle);
        }
        let index = building;
        self.buildings[index].active = if self.active(building) > 0 {
            0
        } else {
            self.count(building)
        };
        self.buildings[index].conversion = 1.0;
        building.on_change(self);
        if row.upgrades.is_none() {
            self.refresh_rates();
        } else {
            self.apply_upgrades(&row.upgrades);
        }
        Ok(format!(
            "{}: {}/{} active.",
            self.building_label(building),
            self.active(building),
            self.count(building)
        ))
    }

    pub(crate) fn sell(&mut self, building: Building) -> Result<String, ActionError> {
        self.sell_buildings(building, SaleAmount::Count(1))
    }

    pub(crate) fn sell_buildings(
        &mut self,
        building: Building,
        amount: SaleAmount,
    ) -> Result<String, ActionError> {
        if self.count(building) == 0 {
            return Err(ActionError::NoBuildingToSell);
        }
        let count = match amount {
            SaleAmount::Count(count) => count.min(self.count(building)),
            SaleAmount::All => self.count(building),
        };
        if count == 0 {
            return Err(ActionError::InvalidBuildingAmount);
        }
        for _ in 0..count {
            self.buildings[building].count -= 1;
            self.buildings[building].active = self.active(building).min(self.count(building));
            for price in self.building_prices_with_temporary(building, false) {
                if price.resource.is_refundable(self) {
                    self.add(price.resource, price.amount * 0.5);
                }
            }
        }
        building.on_change(self);
        self.refresh_upgrade_targets(&building.definition().upgrades);
        self.record_undo(crate::undo::UndoAction::RestoreSold {
            target: crate::undo::UndoTarget::Building(building),
            count,
        });
        Ok(format!(
            "Sold {} x{count} for a 50% refund.",
            self.building_label(building)
        ))
    }

    pub(crate) fn toggle_building_automation(
        &mut self,
        building: Building,
    ) -> Result<String, ActionError> {
        let enabled = self.buildings[building]
            .automation
            .filter(|_| self.count(building) > 0)
            .ok_or(ActionError::NoAutomation)?;
        self.buildings[building].automation = Some(!enabled);
        use crate::content::{EffectUpdate, EffectUpdates};
        self.apply_upgrades(&Some(EffectUpdates(vec![EffectUpdate::Buildings(vec![
            building,
        ])])));
        Ok(format!(
            "{} automation: {}.",
            self.building_label(building),
            !enabled
        ))
    }
}
