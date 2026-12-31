use crate::content::{Challenge, Craft, Item, Perk, Policy, Purchase, SpaceBuilding, Upgrade};
use crate::content::{Effect, ResourceEffect};
use crate::content::{Price, catalog};
use crate::error::ActionError;
use crate::math::{fix_float, limited_dr};
use crate::progress::{ItemProgress, PurchaseProgress, UnlockProgress, UnlockTarget};
use crate::{Building, Game, Resource, Tech};
use crate::{
    ChallengeBehavior, PolicyBehavior, ReligionBehavior, SpaceBuildingBehavior,
    TimeUpgradeBehavior, UpgradeBehavior,
};
use std::collections::BTreeMap;

pub trait ResearchBehavior: Copy {
    fn on_research(self, game: &mut Game, random: &mut impl FnMut() -> f64);
}

impl ResearchBehavior for Tech {
    fn on_research(self, game: &mut Game, _random: &mut impl FnMut() -> f64) {
        use crate::queue::QueueSource;
        match self {
            Self::Cryptotheology => {
                game.queue.sources.insert(QueueSource::Transcendence);
            }
            Self::VoidSpace => {
                game.queue.sources.insert(QueueSource::VoidSpace);
            }
            _ => {}
        }
    }
}

impl Game {
    pub fn item_unlocked(&self, item: impl UnlockProgress) -> bool {
        item.is_unlocked(self)
    }
    pub fn item_count<T: ItemProgress>(&self, item: T) -> T::Count {
        item.count(&self.items)
    }
    pub fn item_on<T: ItemProgress>(&self, item: T) -> T::Count {
        item.active_count(&self.items)
    }
    pub fn policy(&self, id: Policy) -> bool {
        self.item_researched(id)
    }
    pub fn perk(&self, id: Perk) -> bool {
        self.item_researched(id)
    }
    pub fn challenge_active(&self, id: Challenge) -> bool {
        self.items.challenges[id as usize].active
    }
    pub fn item_effect(&self, item: Item, effect: Effect) -> f64 {
        let effects = match item {
            Item::Space(id) => id.effects(self),
            Item::Chronoforge(id) => id.effects(self),
            Item::VoidSpace(id) => id.effects(self),
            _ => std::borrow::Cow::Borrowed(&item.definition().effects),
        };
        effects.get(&effect).copied().unwrap_or(0.0)
    }

    pub fn effect(&self, key: Effect) -> f64 {
        self.effects.get(&key).copied().unwrap_or(0.0)
    }
    /// Current Bonfire source contribution before manager-wide diminishing returns.
    pub fn building_effect_contribution(&self, building: Building, effect: Effect) -> f64 {
        let value = building.effects(self).get(&effect).copied().unwrap_or(0.0);
        if effect == Effect::CoalRatioGlobal {
            return if building == Building::Steamworks {
                value
            } else {
                0.0
            };
        }
        if self.count(building) == 0 {
            return 0.0;
        }
        let mut contribution = value * f64::from(building.effect_count(self, effect));
        if matches!(effect, Effect::ProductionRatio | Effect::MagnetoRatio)
            && self.energy.consumption > self.energy.production
        {
            contribution *= self.energy_shortage_multiplier();
        }
        contribution
    }
    pub(crate) fn building_effect(&self, key: Effect) -> f64 {
        Building::ALL
            .into_iter()
            .map(|building| {
                building.effects(self).get(&key).copied().unwrap_or(0.0)
                    * f64::from(building.effect_count(self, key))
            })
            .sum()
    }
    pub fn resource_effect(&self, resource: Resource, effect: ResourceEffect) -> f64 {
        resource
            .effect(effect)
            .map_or(0.0, |effect| self.effect(effect))
    }
    pub fn active(&self, building: Building) -> u32 {
        self.buildings[building].active
    }
    pub fn item_researched(&self, item: impl ItemProgress) -> bool {
        item.is_researched(&self.items)
    }
    pub fn upgrade(&self, id: Upgrade) -> bool {
        self.item_researched(id)
    }
    pub fn net_rate(&self, resource: Resource) -> f64 {
        self.resources[resource].rate + self.resources[resource].conversion_rate
    }

    pub fn can_afford(&self, prices: &[Price]) -> bool {
        prices.iter().all(|price| {
            price.amount.is_finite()
                && price.amount >= 0.0
                && self.amount(price.resource) >= price.amount
        })
    }

    pub(crate) fn pay(&mut self, prices: &[Price]) {
        for price in prices {
            self.add(price.resource, -price.amount);
        }
    }

    pub fn item_prices(&self, item: Purchase) -> Vec<Price> {
        if let Purchase::Policy(policy) = item {
            return self.policy_prices(policy);
        }
        match item {
            Purchase::Religion(id) => {
                return self.religious_prices(crate::ReligiousUpgrade::Sun(id));
            }
            Purchase::Ziggurat(id) => {
                return self.religious_prices(crate::ReligiousUpgrade::Ziggurat(id));
            }
            Purchase::Transcendence(id) => {
                return self.religious_prices(crate::ReligiousUpgrade::Cryptotheology(id));
            }
            Purchase::Pact(id) => return self.pact_prices(id),
            Purchase::Mission(id) => return self.mission_prices(id),
            Purchase::Space(id) => return self.space_building_prices(id),
            Purchase::Chronoforge(id) => {
                return self.time_upgrade_prices(crate::TimeUpgrade::Chronoforge(id));
            }
            Purchase::VoidSpace(id) => {
                return self.time_upgrade_prices(crate::TimeUpgrade::VoidSpace(id));
            }
            _ => {}
        }
        let row = item.definition();
        let ratio = row.price_ratio(0);
        let mut prices: Vec<_> = row
            .stage_prices(0)
            .iter()
            .map(|price| Price {
                resource: price.resource,
                amount: price.amount
                    * ratio.powf(item.count(&self.items) as f64)
                    * (1.0
                        - limited_dr(
                            self.resource_effect(price.resource, ResourceEffect::CostReduction),
                            1.0,
                        )),
            })
            .collect();
        match item {
            Purchase::Upgrade(_) if self.challenge_active(Challenge::UnicornTears) => {
                let multiplier = self.effect(Effect::WorkshopTearsPricesChallenge);
                if multiplier > 0.0 {
                    let weight = crate::challenges::weighted_price(&prices);
                    let extra = if weight < 1e6 {
                        (weight > 0.0).then(|| {
                            (
                                Resource::Unicorns,
                                (weight.powf(2.0 / 3.0) * multiplier).ceil(),
                            )
                        })
                    } else if weight < 1e8 {
                        Some((
                            Resource::Tears,
                            ((weight - 990000.0) / 1000.0 * multiplier).ceil(),
                        ))
                    } else {
                        Some((
                            Resource::Tears,
                            ((weight.log10() - 7.0) * 100000.0 * multiplier).ceil(),
                        ))
                    };
                    if let Some((resource, amount)) = extra {
                        prices.push(Price { resource, amount });
                    }
                }
            }
            _ => {}
        }
        match item {
            Purchase::Upgrade(_) | Purchase::ZebraUpgrade(_) => {
                self.leader_discount(&mut prices, crate::content::KittenTrait::Scientist)
            }
            _ => {}
        }
        prices
    }

    pub(crate) fn purchase(
        &mut self,
        item: Purchase,
        random: &mut impl FnMut() -> f64,
    ) -> Result<String, ActionError> {
        if let Purchase::Policy(policy) = item {
            return self.purchase_policy(policy);
        }
        match item {
            Purchase::Religion(id) => {
                return self.buy_religious_upgrade(
                    crate::ReligiousUpgrade::Sun(id),
                    crate::BuildAmount::Count(1),
                );
            }
            Purchase::Ziggurat(id) => {
                return self.buy_religious_upgrade(
                    crate::ReligiousUpgrade::Ziggurat(id),
                    crate::BuildAmount::Count(1),
                );
            }
            Purchase::Transcendence(id) => {
                return self.buy_religious_upgrade(
                    crate::ReligiousUpgrade::Cryptotheology(id),
                    crate::BuildAmount::Count(1),
                );
            }
            Purchase::Pact(crate::content::Pact::PayDebt) => return self.repay_pact_debt(),
            Purchase::Pact(id) => return self.sign_pact(id, crate::BuildAmount::Count(1)),
            Purchase::Mission(id) => return self.launch_mission(id),
            Purchase::Space(id) => {
                return self.build_space_buildings(id, crate::BuildAmount::Count(1));
            }
            Purchase::Chronoforge(id) => {
                return self.build_time_upgrade(
                    crate::TimeUpgrade::Chronoforge(id),
                    crate::BuildAmount::Count(1),
                );
            }
            Purchase::VoidSpace(id) => {
                return self.build_time_upgrade(
                    crate::TimeUpgrade::VoidSpace(id),
                    crate::BuildAmount::Count(1),
                );
            }
            _ => {}
        }
        let row = item.definition();
        if matches!(item, Purchase::Perk(_))
            && !self.research.researched.contains(Tech::Metaphysics)
        {
            return Err(ActionError::ItemLocked);
        }
        if !item.is_unlocked(self) {
            return Err(ActionError::ItemLocked);
        }
        if item.is_blocked(&self.items) {
            return Err(ActionError::ConflictingPolicy);
        }
        let single = matches!(
            item,
            Purchase::Upgrade(_)
                | Purchase::Policy(_)
                | Purchase::Perk(_)
                | Purchase::Mission(_)
                | Purchase::ZebraUpgrade(_)
        );
        if single && item.is_researched(&self.items) {
            return Err(ActionError::AlreadyResearched);
        }
        let limit = match item {
            Purchase::VoidSpace(crate::content::VoidUpgrade::Cryochambers) => {
                self.time.cryochamber_limit() as f64
            }
            _ => row.numbers.limit_build.unwrap_or(f64::INFINITY),
        };
        if item.count(&self.items) as f64 >= limit {
            return Err(ActionError::ItemLimit);
        }
        let prices = self.item_prices(item);
        if !self.can_afford(&prices) {
            return Err(ActionError::InsufficientResources);
        }
        item.record_purchase(&mut self.items)?;
        self.pay(&prices);
        match item {
            Purchase::Upgrade(upgrade) => upgrade.on_research(self, random),
            Purchase::Perk(perk) => perk.on_research(self, random),
            _ => {}
        }
        self.apply_unlocks(&row.unlocks);
        self.apply_upgrades(&row.upgrades);
        Ok(format!("Purchased {}.", row.label))
    }

    pub(crate) fn research_technology(
        &mut self,
        tech: Tech,
        random: &mut impl FnMut() -> f64,
    ) -> Result<String, ActionError> {
        if self.research.researched.contains(tech) {
            return Err(ActionError::AlreadyResearched);
        }
        if !self.research.unlocked.contains(tech) {
            return Err(ActionError::TechnologyLocked);
        }
        let prices = self.research_prices(tech);
        if !self.can_afford(&prices) {
            return Err(ActionError::InsufficientResources);
        }
        self.pay(&prices);
        self.research.researched.insert(tech);
        tech.on_research(self, random);
        let definition = tech.definition();
        self.apply_unlocks(&definition.unlocks);
        self.apply_upgrades(&definition.upgrades);
        Ok(format!("Researched {}.", tech.label()))
    }

    pub fn craft_prices(&self, craft: Craft) -> Vec<Price> {
        let resource = craft.resource();
        let mut prices = craft.definition().prices.clone();
        if resource == Resource::Wood && self.upgrade(Upgrade::AdvancedRefinement) {
            prices = vec![Price {
                resource: Resource::Catnip,
                amount: 50.0,
            }];
        }
        if resource == Resource::Manuscript && self.item_researched(Policy::Tradition) {
            prices = vec![
                Price {
                    resource: Resource::Parchment,
                    amount: 20.0,
                },
                Price {
                    resource: Resource::Culture,
                    amount: 300.0,
                },
            ];
        }
        if resource == Resource::Ship {
            let satellites = SpaceBuilding::Sattelite.active_count(&self.items);
            for price in &mut prices {
                if price.resource == Resource::Starchart {
                    price.amount *= 1.0
                        - limited_dr(
                            self.effect(Effect::SatnavRatio) * f64::from(satellites),
                            0.75,
                        );
                }
            }
        }
        prices
    }

    pub fn craft_ratio(&self, craft: Craft) -> f64 {
        let resource = craft.resource();
        if resource == Resource::Wood {
            let policy = self.effect(Effect::RefinePolicyRatio);
            let refine = policy + (1.0 + policy) * self.effect(Effect::RefineRatio);
            return if self.iron_will {
                (1.0 + refine)
                    * (1.0
                        + self.effect(Effect::WoodRatio)
                        + self.effect(Effect::WoodPolicyRatio) / 3.0)
                    - 1.0
            } else {
                refine
            };
        }
        let mut ratio = self.effect(Effect::CraftRatio)
            + self.leader_trait_bonus(crate::content::KittenTrait::Engineer);
        match resource.definition().tag {
            Some(crate::content::ResourceTag::Metallurgist) => {
                ratio += self.leader_trait_bonus(crate::content::KittenTrait::Metallurgist)
            }
            Some(crate::content::ResourceTag::Chemist) => {
                ratio += self.leader_trait_bonus(crate::content::KittenTrait::Chemist)
            }
            _ => {}
        }
        if resource == Resource::Blueprint {
            ratio += f64::from(
                self.count(Building::Library)
                    + self.count(Building::Academy)
                    + self.count(Building::Observatory)
                    + self.count(Building::Biolab),
            ) * self.effect(Effect::CadBlueprintCraftRatio);
        }
        if resource == Resource::Kerosene {
            ratio *= 1.0
                + f64::from(self.active(Building::Factory))
                    * 0.75
                    * self.effect(Effect::FactoryRefineRatio);
        }
        (ratio + self.resource_effect(resource, ResourceEffect::CraftRatio))
            * (1.0 + self.resource_effect(resource, ResourceEffect::GlobalCraftRatio))
    }

    pub(crate) fn craft(&mut self, craft: Craft, amount: u32) -> Result<String, ActionError> {
        if amount == 0 {
            return Err(ActionError::InvalidCraftAmount);
        }
        if self.count(Building::Workshop) == 0 || !craft.is_unlocked(self) {
            return Err(ActionError::RecipeLocked);
        }
        self.craft_for_player(craft, f64::from(amount))
    }

    pub(crate) fn craft_for_player(
        &mut self,
        craft: Craft,
        amount: f64,
    ) -> Result<String, ActionError> {
        let before = self.amount(craft.resource());
        let spent = self
            .craft_prices(craft)
            .into_iter()
            .map(|mut price| {
                price.amount *= amount;
                price
            })
            .collect();
        let message = self.craft_units(craft, amount)?;
        self.record_undo(crate::undo::UndoAction::Craft {
            output: craft.resource(),
            gained: self.amount(craft.resource()) - before,
            spent,
        });
        Ok(message)
    }

    pub(crate) fn craft_units(&mut self, craft: Craft, amount: f64) -> Result<String, ActionError> {
        let resource = craft.resource();
        let mut prices = self.craft_prices(craft);
        for price in &mut prices {
            price.amount *= amount;
        }
        if !self.can_afford(&prices) {
            return Err(ActionError::InsufficientResources);
        }
        let produced = amount * (1.0 + self.craft_ratio(craft));
        self.pay(&prices);
        let produced = self.add(resource, produced);
        self.apply_upgrades(&craft.definition().upgrades);
        self.statistics.record_craft();
        Ok(format!("Crafted {produced:.3} {}.", resource.label()))
    }

    pub(crate) fn apply_unlocks(&mut self, unlocks: &crate::content::Unlocks) {
        for target in &unlocks.buildings {
            self.buildings[*target].available = true;
        }
        for target in &unlocks.techs {
            self.research.unlocked.insert(*target);
        }
        for target in &unlocks.jobs {
            self.village.unlocked_jobs.insert(*target);
        }
        self.unlocked_tabs.extend(unlocks.tabs.iter().copied());
        for target in &unlocks.stages {
            self.buildings[target.building]
                .unlocked_stages
                .insert(target.stage);
        }
        for target in &unlocks.upgrades {
            if target.can_unlock(self) {
                target.unlock(&mut self.items);
            }
        }
        for target in &unlocks.crafts {
            target.unlock(&mut self.items);
        }
        for target in &unlocks.policies {
            if target.can_unlock(self) {
                target.unlock(&mut self.items);
            }
        }
        for target in &unlocks.perks {
            target.unlock(&mut self.items);
        }
        for target in &unlocks.ziggurat {
            target.unlock(&mut self.items);
        }
        for target in &unlocks.transcendence {
            target.unlock(&mut self.items);
        }
        for target in &unlocks.pacts {
            target.unlock(&mut self.items);
        }
        for target in &unlocks.missions {
            target.unlock(&mut self.items);
        }
        for target in &unlocks.planets {
            target.unlock(&mut self.items);
        }
        for target in &unlocks.space_buildings {
            target.unlock(&mut self.items);
        }
        for target in &unlocks.chronoforge {
            target.unlock(&mut self.items);
        }
        for target in &unlocks.void_space {
            target.unlock(&mut self.items);
        }
        for target in &unlocks.challenges {
            target.unlock(&mut self.items);
        }
        for target in &unlocks.zebra_upgrades {
            target.unlock(&mut self.items);
        }
    }

    pub(crate) fn apply_upgrades(&mut self, upgrades: &Option<crate::content::EffectUpdates>) {
        use crate::content::EffectUpdate;
        let Some(upgrades) = upgrades else {
            return;
        };
        self.refresh_rates();
        for group in &upgrades.0 {
            if group.is_empty() {
                return;
            }
            match group {
                EffectUpdate::Buildings(rows) => {
                    for building in rows.iter().rev() {
                        building.refresh(self);
                    }
                }
                EffectUpdate::Policies(rows) => {
                    for policy in rows.iter().rev() {
                        policy.recalculate(self);
                    }
                }
                EffectUpdate::Upgrades(rows) => {
                    for upgrade in rows.iter().rev() {
                        upgrade.recalculate(self);
                    }
                }
                EffectUpdate::Jobs(rows) => {
                    for job in rows.iter().rev() {
                        if *job == crate::Job::Ambassador {
                            self.recalculate_ambassadors();
                        }
                    }
                }
                EffectUpdate::Religion(rows) => {
                    for id in rows.iter().rev() {
                        id.recalculate(self);
                    }
                }
                EffectUpdate::Ziggurat(rows) => {
                    for id in rows.iter().rev() {
                        id.recalculate(self);
                    }
                }
                EffectUpdate::Transcendence(rows) => {
                    for id in rows.iter().rev() {
                        id.recalculate(self);
                    }
                }
                EffectUpdate::Pacts(rows) => {
                    for id in rows.iter().rev() {
                        id.recalculate(self);
                    }
                }
                EffectUpdate::Challenges(rows) => {
                    for id in rows.iter().rev() {
                        id.recalculate(self);
                    }
                }
                EffectUpdate::SpaceBuildings(rows) => {
                    for id in rows.iter().rev() {
                        id.recalculate(self);
                    }
                }
                EffectUpdate::Planets(rows) => {
                    for id in rows.iter().rev() {
                        id.recalculate(self);
                    }
                }
                EffectUpdate::Chronoforge(rows) => {
                    for id in rows.iter().rev() {
                        id.recalculate(self);
                    }
                }
                EffectUpdate::VoidSpace(rows) => {
                    for id in rows.iter().rev() {
                        id.recalculate(self);
                    }
                }
                EffectUpdate::Stages(rows) => {
                    for target in rows.iter().rev() {
                        target.building.refresh(self);
                    }
                }
            }
        }
        self.refresh_rates();
    }

    pub(crate) fn update_capacities(&mut self) {
        for resource in Resource::ALL {
            let mut cap = self.resource_effect(resource, ResourceEffect::Max);
            if resource == Resource::Sorrow {
                cap = 17.0 + self.effect(Effect::BlsLimit);
                self.resources[resource].amount = self.amount(resource).min(cap);
                self.resources[resource].capacity = Some(cap);
                continue;
            }
            if resource == Resource::Zebras {
                cap += self.karma_zebras + 1.0;
            }
            if self.challenge_active(Challenge::UnicornTears)
                && matches!(
                    resource,
                    Resource::Unicorns | Resource::Tears | Resource::Alicorn
                )
            {
                cap *= 1.0 + self.resource_effect(resource, ResourceEffect::MaxRatio);
                self.resources[resource].capacity = (cap > 0.0).then_some(cap.min(f64::MAX));
                continue;
            }
            cap = self.storage_with_ratios(resource, cap).min(f64::MAX);
            let challenge_effect = match resource {
                Resource::Culture => self.effect(Effect::CultureMaxChallenge),
                Resource::Science => self.effect(Effect::ScienceMaxChallenge),
                Resource::Manpower => self.effect(Effect::ManpowerMaxChallenge),
                _ => 0.0,
            };
            if challenge_effect != 0.0 {
                let base = resource
                    .effect(ResourceEffect::Max)
                    .and_then(|key| catalog().base_effects.get(&key))
                    .copied()
                    .unwrap_or(0.0);
                cap += limited_dr(
                    self.storage_with_ratios(resource, challenge_effect),
                    cap - 1.0 - base,
                );
            }
            self.resources[resource].capacity = (cap > 0.0).then_some(cap.min(f64::MAX));
        }
        self.energy.production = self.effect(Effect::EnergyProduction)
            * (1.0 + self.effect(Effect::EnergyProductionRatio));
        self.energy.consumption = self.effect(Effect::EnergyConsumption)
            * (1.0
                + self.effect(Effect::EnergyConsumptionRatio)
                + self.effect(Effect::EnergyConsumptionIncrease));
    }

    fn storage_with_ratios(&self, resource: Resource, mut cap: f64) -> f64 {
        if !matches!(resource, Resource::TemporalFlux | Resource::Zebras) {
            cap *= 1.0 + self.paragon_storage_ratio();
            cap *= 1.0 + self.cosmic_radiation.bonus();
            cap *= 1.0 + self.resource_effect(resource, ResourceEffect::MaxRatio);
            let definition = resource.definition();
            if !definition.flags.transient
                && (!definition.flags.craftable || resource == Resource::Wood)
            {
                cap *= 1.0 + self.effect(Effect::GlobalResourceRatio);
                cap *= 1.0 + self.effect(Effect::PyramidGlobalResourceRatio);
            }
            if definition.tag == Some(crate::content::ResourceTag::BaseMetal) {
                cap *= 1.0 + self.effect(Effect::BaseMetalMaxRatio);
            }
            if resource == Resource::Science {
                cap *= 1.0 + self.effect(Effect::TechnocracyScienceCap);
            }
            if resource == Resource::Culture {
                cap *= 1.0 + self.effect(Effect::OnAHillCultureCap);
            }
        }
        cap
    }

    pub(crate) fn rebuild_effects(&mut self) {
        let mut effects = catalog().base_effects.clone();
        for key in [
            Effect::HutFakeBought,
            Effect::LogHouseFakeBought,
            Effect::MansionFakeBought,
        ] {
            effects.insert(key, f64::from(self.pollution.housing_price_penalty));
        }
        for (key, value) in &mut effects {
            if *key == Effect::CatnipMax && self.upgrade(Upgrade::Silos) {
                *value *= 1.0 + 0.25 * self.effect(Effect::BarnRatio);
            }
            if matches!(key, Effect::WoodMax | Effect::MineralsMax | Effect::IronMax) {
                *value *= 1.0 + self.effect(Effect::BarnRatio);
            }
            if matches!(
                key,
                Effect::WoodMax
                    | Effect::MineralsMax
                    | Effect::CoalMax
                    | Effect::IronMax
                    | Effect::TitaniumMax
                    | Effect::GoldMax
            ) {
                *value *= 1.0 + self.effect(Effect::WarehouseRatio);
            }
        }
        let mut science = catalog().science_base_effects.clone();
        let mut workshop = BTreeMap::new();
        workshop.extend([
            (Effect::OilMax, self.workshop_capacities.oil),
            (Effect::ScienceMax, self.workshop_capacities.science),
            (Effect::CultureMax, self.workshop_capacities.culture),
            (Effect::FaithMax, self.workshop_capacities.faith),
        ]);
        let mut prestige = BTreeMap::new();
        let mut religion = catalog().religion_base_effects.clone();
        let mut space = BTreeMap::new();
        let mut time = catalog().time_base_effects.clone();
        for tech in Tech::ALL {
            if self.research.researched.contains(tech) {
                add_effects(&mut science, &tech.definition().effects, 1.0);
            }
        }
        for item in Purchase::ALL {
            if let Purchase::Space(id) = item {
                for &effect in id.effects(self).keys() {
                    *space.entry(effect).or_default() += id.effect_contribution(self, effect);
                }
                continue;
            }
            match item {
                Purchase::Chronoforge(id) => {
                    for &effect in id.effects(self).keys() {
                        *time.entry(effect).or_default() += id.effect_contribution(self, effect);
                    }
                    continue;
                }
                Purchase::VoidSpace(id) => {
                    for &effect in id.effects(self).keys() {
                        *time.entry(effect).or_default() += id.effect_contribution(self, effect);
                    }
                    continue;
                }
                _ => {}
            }
            let count = if item
                == Purchase::Transcendence(crate::content::TranscendenceUpgrade::HolyGenocide)
            {
                i64::from(self.religion.active_holy_genocide)
            } else {
                item.active_count(&self.items)
            };
            let target = match item {
                Purchase::Policy(_) => &mut science,
                Purchase::Upgrade(_) | Purchase::ZebraUpgrade(_) => &mut workshop,
                Purchase::Perk(_) => &mut prestige,
                Purchase::Religion(_)
                | Purchase::Ziggurat(_)
                | Purchase::Transcendence(_)
                | Purchase::Pact(_) => &mut religion,
                Purchase::Mission(_) | Purchase::Space(_) => &mut space,
                Purchase::Chronoforge(_) | Purchase::VoidSpace(_) => &mut time,
            };
            if count > 0
                || item == Purchase::Ziggurat(crate::content::ZigguratUpgrade::BlackPyramid)
                    && self.effective_black_pyramids() > 0.0
            {
                match item {
                    Purchase::Policy(policy) => {
                        add_effects(target, &policy.effects(self), count as f64)
                    }
                    Purchase::Upgrade(upgrade) => {
                        add_effects(target, &upgrade.effects(self), count as f64)
                    }
                    Purchase::Religion(id) => add_effects(target, &id.effects(self), count as f64),
                    Purchase::Ziggurat(id) => add_effects(
                        target,
                        &id.effects(self),
                        if id == crate::content::ZigguratUpgrade::BlackPyramid {
                            self.effective_black_pyramids()
                        } else {
                            count as f64
                        },
                    ),
                    Purchase::Transcendence(crate::content::TranscendenceUpgrade::HolyGenocide) => {
                        for (&key, &value) in &crate::content::TranscendenceUpgrade::HolyGenocide
                            .definition()
                            .effects
                        {
                            *target.entry(key).or_default() += if key == Effect::ActiveHG {
                                count as f64
                            } else {
                                value * count as f64
                            };
                        }
                    }
                    Purchase::Transcendence(id) => {
                        add_effects(target, &id.effects(self), count as f64)
                    }
                    Purchase::Pact(id) => add_effects(target, &id.effects(self), count as f64),
                    _ => add_effects(target, &item.definition().effects, count as f64),
                }
            }
        }
        for building in Building::ALL {
            let count = self.count(building);
            if building == Building::Steamworks {
                *effects.entry(Effect::CoalRatioGlobal).or_default() += building
                    .effects(self)
                    .get(&Effect::CoalRatioGlobal)
                    .copied()
                    .unwrap_or(0.0);
            }
            if count == 0 {
                continue;
            }
            let row = building.effects(self);
            for (&key, &value) in row.iter() {
                if key == Effect::CoalRatioGlobal {
                    continue;
                }
                let amount = building.effect_count(self, key);
                let mut contribution = value * f64::from(amount);
                if matches!(key, Effect::ProductionRatio | Effect::MagnetoRatio)
                    && self.energy.consumption > self.energy.production
                {
                    contribution *= self.energy_shortage_multiplier();
                }
                *effects.entry(key).or_default() += contribution;
            }
        }
        diminish_manager_effects(&mut effects);
        for mut manager in [science, workshop, prestige, religion, space, time] {
            diminish_manager_effects(&mut manager);
            add_effects(&mut effects, &manager, 1.0);
        }
        for id in Challenge::ALL {
            for &effect in id.effects(self).keys() {
                *effects.entry(effect).or_default() += id.effect_contribution(self, effect);
            }
        }
        self.effects = effects;
        self.pollution.per_tick = self.effect(Effect::CathPollutionPerTickProd)
            * self.pollution_production_ratio()
            * (1.0 + self.effect(Effect::CathPollutionRatio))
            + self.effect(Effect::CathPollutionPerTickCon)
            - self.pollution.amount * self.pollution.effects.dissipation_ratio;
    }

    pub(crate) fn update_rates(&mut self) {
        for resource in Resource::ALL {
            self.resources[resource].conversion_rate = fix_float(
                self.resource_effect(resource, ResourceEffect::PerTickCon)
                    - match resource {
                        Resource::Culture => {
                            self.diplomacy.ambassadors.effective.culture_consumption
                        }
                        Resource::Spice => self.diplomacy.ambassadors.effective.spice_consumption,
                        _ => 0.0,
                    },
            );
            self.resources[resource].rate = if resource.definition().flags.calculate_per_tick {
                fix_float(self.calculate_resource_rate(resource))
            } else {
                0.0
            };
        }
    }

    pub(crate) fn food_advisor_rate(&self) -> f64 {
        self.calculate_resource_rate(Resource::Catnip)
    }

    pub(crate) fn calculate_resource_rate(&self, resource: Resource) -> f64 {
        self.trace_resource_rate(resource, &mut |_| {}).0
    }

    pub(crate) fn trace_resource_rate(
        &self,
        resource: Resource,
        trace: &mut impl FnMut(crate::ResourceRateStep),
    ) -> (f64, f64, f64) {
        use crate::{
            ResourceRateLane as Lane, ResourceRateOperation as Operation,
            ResourceRateSource as Source, ResourceRateStep,
        };

        macro_rules! start {
            ($lane:ident, $source:expr, $value:expr) => {{
                let value = $value;
                trace(ResourceRateStep {
                    lane: Lane::$lane,
                    source: $source,
                    operation: Operation::Set,
                    input: value,
                    before: 0.0,
                    after: value,
                });
                value
            }};
        }
        macro_rules! step {
            ($lane:ident, $source:expr, $operation:ident, $target:ident, $assign:tt, $value:expr) => {{
                let before = $target;
                let input = $value;
                $target $assign input;
                trace(ResourceRateStep { lane: Lane::$lane, source: $source, operation: Operation::$operation, input, before, after: $target });
            }};
        }

        let mut space_ratio = start!(
            SpaceMultiplier,
            Source::SpaceBonus,
            1.0 + self.effect(Effect::SpaceRatio)
        );
        if self.upgrade(Upgrade::SpaceManufacturing) && resource != Resource::Uranium {
            step!(SpaceMultiplier, Source::SpaceManufacturing, Multiply, space_ratio, *=, 1.0
                + f64::from(self.active(Building::Factory))
                    * Building::Factory
                        .effects(self)
                        .get(&Effect::CraftRatio)
                        .copied()
                        .unwrap_or(0.0)
                    * 0.75);
        }
        let mut rate = start!(
            Production,
            Source::BuildingBase,
            self.resource_effect(resource, ResourceEffect::PerTickBase)
        );
        step!(Production, Source::SpaceBase, Add, rate, +=, self.resource_effect(resource, ResourceEffect::PerTickBaseSpace) * space_ratio);
        if resource == Resource::Catnip {
            step!(Production, Source::Weather, Multiply, rate, *=, self.catnip_weather_modifier());
        }
        let mut jobs = start!(JobOutput, Source::Jobs, self.job_production(resource));
        step!(JobOutput, Source::PopulationScaling, Multiply, jobs, *=, self.population_production_multiplier());
        step!(Production, Source::Jobs, Add, rate, +=, jobs);
        step!(Production, Source::ResourceModifier(ResourceEffect::JobRatio), Add, rate, +=, jobs * self.resource_effect(resource, ResourceEffect::JobRatio));
        for suffix in [
            ResourceEffect::GlobalRatio,
            ResourceEffect::Ratio,
            ResourceEffect::RatioReligion,
            ResourceEffect::SuperRatio,
        ] {
            step!(Production, Source::ResourceModifier(suffix), Multiply, rate, *=, 1.0 + self.resource_effect(resource, suffix));
        }
        if resource == Resource::Coal && self.active(Building::Steamworks) > 0 {
            step!(Production, Source::Steamworks, Multiply, rate, *=, 1.0
                + Building::Steamworks
                    .effects(self)
                    .get(&Effect::CoalRatioGlobal)
                    .copied()
                    .unwrap_or(0.0));
        }
        let paragon =
            if resource == Resource::Catnip && self.challenge_active(Challenge::WinterIsComing) {
                0.0
            } else {
                self.paragon_production_ratio()
            };
        step!(Production, Source::Paragon, Multiply, rate, *=, 1.0 + paragon);
        let mut space_production =
            start!(AutomationMultiplier, Source::Paragon, 1.0 + paragon * 0.05);
        if resource == Resource::Catnip {
            step!(Production, Source::Pollution, Multiply, rate, *=, 1.0 + self.pollution.effects.catnip_ratio);
        }
        let mut automated = start!(
            BuildingAutomation,
            Source::BuildingAutomation,
            self.resource_effect(resource, ResourceEffect::PerTickAutoprod)
        );
        step!(BuildingAutomation, Source::Paragon, Multiply, automated, *=, space_production);
        step!(BuildingAutomation, Source::Leader, Multiply, automated, *=, 1.0
        + self.leader().map_or(0.0, |leader| {
            f64::from(leader.rank) * self.effect(Effect::RankLeaderBonusConversion)
        }));
        step!(Production, Source::BuildingAutomation, Add, rate, +=, automated);
        if !resource.definition().flags.transient
            && resource != Resource::Catnip
            && self.active(Building::Magneto) > 0
        {
            let boost = if self.active(Building::Steamworks) > 0 {
                1.0 + self.effect(Effect::MagnetoBoostRatio)
            } else {
                1.0
            };
            if resource != Resource::Oil {
                step!(Production, Source::Magnetos, Multiply, rate, *=, 1.0 + self.effect(Effect::MagnetoRatio) * boost);
            }
            step!(AutomationMultiplier, Source::Magnetos, Add, space_production, +=, space_production * self.effect(Effect::MagnetoRatio) * boost);
        }
        if !resource.definition().flags.transient
            && !matches!(resource, Resource::Catnip | Resource::Uranium)
        {
            step!(Production, Source::Reactors, Multiply, rate, *=, 1.0 + self.effect(Effect::ProductionRatio));
            step!(AutomationMultiplier, Source::Reactors, Add, space_production, +=, space_production * self.effect(Effect::ProductionRatio));
        }
        step!(Production, Source::SolarRevolution, Multiply, rate, *=, 1.0
        + self.solar_revolution_ratio()
            * (1.0
                + if matches!(resource, Resource::Wood | Resource::Catnip) {
                    self.pollution.effects.solar_revolution_ratio
                } else {
                    0.0
                }));
        if resource != Resource::Coal {
            step!(Production, Source::CosmicRadiation, Multiply, rate, *=, 1.0 + self.cosmic_radiation.bonus());
        }
        step!(Production, Source::DirectBuildingProduction, Add, rate, +=, self.resource_effect(resource, ResourceEffect::PerTickProd));
        step!(AutomationMultiplier, Source::SolarRevolution, Multiply, space_production, *=, 1.0 + self.solar_revolution_ratio());
        let mut automated_space = start!(
            SpaceAutomation,
            Source::SpaceAutomation,
            self.resource_effect(resource, ResourceEffect::PerTickAutoprodSpace)
        );
        step!(SpaceAutomation, Source::SpaceBonus, Multiply, automated_space, *=, space_ratio);
        step!(SpaceAutomation, Source::ProductionTransfer, Multiply, automated_space, *=, 1.0 + (space_production - 1.0) * self.effect(Effect::ProdTransferBonus));
        step!(Production, Source::SpaceAutomation, Add, rate, +=, automated_space);
        let mut space = start!(
            SpaceProduction,
            Source::SpaceProduction,
            self.resource_effect(resource, ResourceEffect::PerTickSpace)
        );
        step!(SpaceProduction, Source::SpaceBonus, Multiply, space, *=, space_ratio);
        step!(Production, Source::SpaceProduction, Add, rate, +=, space);
        step!(Production, Source::CycleFestival, Transform, rate, =, self.cycle_festival_production(resource, rate));
        let mut direct = start!(
            DirectProduction,
            Source::DirectResourceFlow,
            self.resource_effect(resource, ResourceEffect::PerTick)
        );
        step!(DirectProduction, Source::ResourceModifier(ResourceEffect::PerTickRatio), Multiply, direct, *=, 1.0 + self.resource_effect(resource, ResourceEffect::PerTickRatio));
        step!(Production, Source::DirectResourceFlow, Add, rate, +=, direct);
        step!(Production, Source::Sorrow, Multiply, rate, *=, 1.0 + self.amount(Resource::Sorrow) * self.effect(Effect::BlsProductionBonus));
        step!(Production, Source::GlobalPyramids, Multiply, rate, *=, 1.0 + self.effect(Effect::PyramidGlobalProductionRatio));
        if resource == Resource::Faith {
            step!(Production, Source::FaithPyramids, Multiply, rate, *=, 1.0 + self.effect(Effect::PyramidFaithRatio));
        }
        step!(Production, Source::ResourceModifier(ResourceEffect::PolicyRatio), Multiply, rate, *=, 1.0 + self.resource_effect(resource, ResourceEffect::PolicyRatio));
        let mut consumption = start!(
            Consumption,
            Source::Kittens,
            match resource {
                Resource::Catnip => -0.85,
                Resource::Furs => -0.01,
                Resource::Ivory => -0.007,
                Resource::Spice => -0.001,
                _ => 0.0,
            } * self.village.kittens.len() as f64
        );
        if matches!(resource, Resource::Furs | Resource::Ivory | Resource::Spice) {
            step!(Consumption, Source::LuxuryDemand, Multiply, consumption, *=, 1.0 + self.effect(Effect::LuxuryDemandRatio));
            if self.calendar.festival_days > 0 {
                step!(Consumption, Source::FestivalDemand, Multiply, consumption, *=, 1.0 + self.effect(Effect::FestivalLuxuryConsumptionRatio));
            }
        }
        step!(Consumption, Source::ResourceModifier(ResourceEffect::DemandRatio), Multiply, consumption, *=, 1.0 + self.resource_effect(resource, ResourceEffect::DemandRatio));
        if resource == Resource::Catnip
            && !self.village.kittens.is_empty()
            && self.happiness() > 1.0
        {
            let extra = (self.happiness() * (1.0 + self.effect(Effect::HapinnessConsumptionRatio))
                - 1.0)
                .max(0.0);
            let workers = if self.challenge_active(Challenge::Anarchy) {
                1.0
            } else {
                1.0 - self.free_kittens() as f64 / self.village.kittens.len() as f64
            };
            step!(Consumption, Source::HappinessDemand, Add, consumption, +=, consumption
                * extra
                * (1.0 + self.effect(Effect::CatnipDemandWorkerRatioGlobal))
                * workers);
        }
        let production = rate;
        rate += consumption;
        (rate, production, consumption)
    }
}

fn add_effects(target: &mut BTreeMap<Effect, f64>, source: &BTreeMap<Effect, f64>, count: f64) {
    for (key, value) in source {
        *target.entry(*key).or_default() += value * count;
    }
}

fn diminish_manager_effects(effects: &mut BTreeMap<Effect, f64>) {
    for effect in [
        Effect::CatnipDemandRatio,
        Effect::FursDemandRatio,
        Effect::IvoryDemandRatio,
        Effect::SpiceDemandRatio,
        Effect::UnhappinessRatio,
    ] {
        if let Some(value) = effects.get_mut(&effect) {
            *value = limited_dr(*value, 1.0);
        }
    }
}

#[cfg(test)]
mod effect_projection_tests {
    use super::*;

    #[test]
    fn bonfire_contribution_keeps_capacity_and_manager_exceptions() {
        let mut game = Game::default();
        for (building, count, active, effect, value) in [
            (Building::Barn, 3, 0, Effect::CatnipMax, 5000.0),
            (Building::Library, 5, 2, Effect::ScienceMax, 250.0),
            (Building::Steamworks, 5, 4, Effect::CoalRatioGlobal, -0.2),
            (Building::Magneto, 4, 2, Effect::MagnetoRatio, 0.2),
        ] {
            let state = &mut game.buildings[building];
            state.count = count;
            state.active = active;
            state.effects = Some([(effect, value)].into());
        }
        game.energy.production = 10.0;
        game.energy.consumption = 20.0;
        let before = game.clone();
        assert_eq!(
            game.building_effect_contribution(Building::Barn, Effect::CatnipMax),
            15000.0
        );
        assert_eq!(
            game.building_effect_contribution(Building::Library, Effect::ScienceMax),
            500.0
        );
        assert_eq!(
            game.building_effect_contribution(Building::Steamworks, Effect::CoalRatioGlobal),
            -0.2
        );
        assert_eq!(
            game.building_effect_contribution(Building::Magneto, Effect::MagnetoRatio),
            0.4 * game.energy_shortage_multiplier()
        );
        assert_eq!(game, before);
    }
}
