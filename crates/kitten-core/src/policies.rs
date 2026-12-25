use crate::content::{
    Challenge, Effect, Pact, Perk, Policy, Price, SpaceBuilding, TranscendenceUpgrade, VoidUpgrade,
    ZigguratUpgrade,
};
use crate::math::unlimited_dr;
use crate::state::Effects;
use crate::{ActionError, Building, Game, Resource, Tech};
use std::borrow::Cow;

pub trait PolicyBehavior {
    fn can_unlock(self, game: &Game) -> bool;
    fn effects(self, game: &Game) -> Cow<'_, Effects>;
    fn recalculate(self, game: &mut Game);
}

impl PolicyBehavior for Policy {
    fn can_unlock(self, game: &Game) -> bool {
        if self.definition().flags.is_relation {
            use crate::EmbassyNation as N;
            let (nation, minimum) = match self {
                Self::LizardRelationsEcologists
                | Self::LizardRelationsPriests
                | Self::LizardRelationsDiplomats => (N::Lizards, 20),
                Self::SharkRelationsScribes
                | Self::SharkRelationsMerchants
                | Self::SharkRelationsBotanists => (N::Sharks, 20),
                Self::GriffinRelationsScouts
                | Self::GriffinRelationsMachinists
                | Self::GriffinRelationsMetallurgists => (N::Griffins, 20),
                Self::NagaRelationsMasons
                | Self::NagaRelationsCultists
                | Self::NagaRelationsArchitects => (N::Nagas, 20),
                Self::SpiderRelationsGeologists
                | Self::SpiderRelationsChemists
                | Self::SpiderRelationsPaleontologists => (N::Spiders, 10),
                Self::DragonRelationsPhysicists
                | Self::DragonRelationsAstrologers
                | Self::DragonRelationsDynamicists => (N::Dragons, 10),
                _ => return false,
            };
            return game.diplomacy.embassy_level(nation) >= minimum;
        }
        match self {
            Self::ScientificCommunism => {
                game.count(Building::Workshop) < 2
                    && game.count(Building::Factory) < 1
                    && game.policy(Self::Socialism)
            }
            Self::Liberalism => {
                (game.policy(Self::Monarchy) || game.policy(Self::Republic))
                    && game.count(Building::Factory) > 0
            }
            Self::Communism => {
                (game.policy(Self::Republic) || game.policy(Self::Authocracy))
                    && game.count(Building::Factory) > 0
            }
            Self::Fascism => {
                (game.policy(Self::Monarchy) || game.policy(Self::Authocracy))
                    && game.count(Building::Factory) > 0
            }
            Self::KnowledgeSharing | Self::CulturalExchange => {
                game.policy(Self::Diplomacy) && game.research.researched.contains(Tech::Astronomy)
            }
            Self::BigStickPolicy => {
                game.policy(Self::Isolationism)
                    && game.research.researched.contains(Tech::Astronomy)
                    && !game.challenge_active(Challenge::Pacifism)
            }
            Self::CityOnAHill => {
                game.policy(Self::Isolationism)
                    && game.research.researched.contains(Tech::Astronomy)
            }
            Self::OuterSpaceTreaty => game.item_count(SpaceBuilding::Sattelite) > 0,
            Self::MilitarizeSpace => {
                game.item_count(SpaceBuilding::Sattelite) > 0
                    && !game.challenge_active(Challenge::Pacifism)
            }
            Self::Sustainability | Self::FullIndustrialization => {
                (game.policy(Self::StripMining) || game.policy(Self::ClearCutting))
                    && game.research.researched.contains(Tech::Industrialization)
            }
            Self::Conservation | Self::OpenWoodlands => {
                game.policy(Self::Environmentalism)
                    && game.research.researched.contains(Tech::Ecology)
            }
            Self::Siphoning | Self::FeedingFrenzy | Self::UpfrontPayment => {
                game.item_count(TranscendenceUpgrade::Mausoleum) > 0
                    && game.item_count(ZigguratUpgrade::Marker) > 0
            }
            _ => true,
        }
    }

    fn effects(self, game: &Game) -> Cow<'_, Effects> {
        Cow::Borrowed(
            game.items.policies.cached_effects[self as usize]
                .as_ref()
                .unwrap_or(&self.definition().effects),
        )
    }

    fn recalculate(self, game: &mut Game) {
        let mut effects = self.effects(game).into_owned();
        match self {
            Self::Liberty => {
                effects.insert(Effect::MaxKittens, if game.iron_will { 0.0 } else { 1.0 });
            }
            Self::Authocracy => {
                let uncapped = [Building::Hut, Building::LogHouse, Building::Mansion]
                    .into_iter()
                    .filter(|&building| !game.storage_limited(&game.building_prices(building)))
                    .count();
                effects.insert(Effect::RankLeaderBonusConversion, uncapped as f64 * 0.004);
            }
            Self::Socialism => effects.clear(),
            Self::RadicalXenophobia => {
                effects.insert(
                    Effect::PactsAvailable,
                    if game.item_on(Pact::Fractured) > 0 {
                        0.0
                    } else {
                        5.0
                    },
                );
            }
            Self::LizardRelationsPriests => {
                if game.perk(Perk::Diplomacy) {
                    for policy in Policy::ALL {
                        if policy.definition().flags.is_relation && policy.can_unlock(game) {
                            game.items.policies.unlocked.insert(policy);
                        }
                    }
                }
            }
            Self::SharkRelationsBotanists => {
                effects.insert(
                    Effect::RefinePolicyRatio,
                    if game.iron_will { 0.0 } else { 0.25 },
                );
                effects.insert(Effect::WoodRatio, if game.iron_will { 0.25 } else { 0.0 });
            }
            Self::DragonRelationsAstrologers => {
                let cycle = f64::from(game.calendar.cycle_year) + 1.0;
                effects.insert(Effect::StarEventChance, cycle * 0.004);
                effects.insert(Effect::StarchartPolicyRatio, cycle * 0.03);
            }
            Self::FeedingFrenzy => {
                effects.insert(
                    Effect::FeedEldersEfficiencyRatio,
                    unlimited_dr(game.effect(Effect::PactsAvailable), 50.0),
                );
            }
            Self::NagaRelationsArchitects => {
                let embassies =
                    f64::from(game.diplomacy.embassy_level(crate::EmbassyNation::Nagas));
                effects.insert(
                    Effect::NagaBlueprintTradeChance,
                    (embassies * 0.0025).min(0.1),
                );
                effects.insert(
                    Effect::BlueprintCraftRatio,
                    ((embassies - 40.0) * 0.02).max(0.0),
                );
            }
            Self::SpiderRelationsGeologists => {
                let bonus = (0.002
                    * f64::from(game.diplomacy.embassy_level(crate::EmbassyNation::Spiders)))
                .min(0.15);
                for effect in [
                    Effect::MineralsPolicyRatio,
                    Effect::CoalPolicyRatio,
                    Effect::GoldPolicyRatio,
                ] {
                    effects.insert(effect, bonus);
                }
            }
            Self::SpiderRelationsChemists => {
                game.diplomacy.spider_kerosene = game.policy(self);
                return;
            }
            _ => return,
        }
        game.items.policies.cached_effects[self as usize] =
            (effects != self.definition().effects).then_some(effects);
        if self == Self::RadicalXenophobia {
            game.refresh_rates();
        }
    }
}

impl Game {
    pub fn policy_prices(&self, policy: Policy) -> Vec<Price> {
        let ratio = 1.25_f64.powf(self.effect(Effect::PolicyFakeBought));
        policy
            .definition()
            .prices
            .iter()
            .map(|price| Price {
                resource: price.resource,
                amount: price.amount * ratio,
            })
            .collect()
    }

    pub fn policy_purchase_check(&self, policy: Policy) -> Result<(), ActionError> {
        if !self.items.policies.unlocked.contains(policy) {
            return Err(ActionError::ItemLocked);
        }
        if self.policy(policy) {
            return Err(ActionError::AlreadyResearched);
        }
        if !self.can_afford(&self.policy_prices(policy)) {
            return Err(ActionError::InsufficientResources);
        }
        if let Some(job) = policy.definition().required_leader_job
            && self.leader().is_some_and(|leader| leader.job != Some(job))
        {
            return Err(ActionError::WrongLeaderJob);
        }
        if policy == Policy::Transkittenism
            && Building::AiCore
                .effects(self)
                .get(&Effect::AiLevel)
                .copied()
                .unwrap_or(0.0)
                >= 15.0
        {
            return Err(ActionError::AiPolicyLocked);
        }
        if policy == Policy::UpfrontPayment
            && self.amount(Resource::Necrocorn)
                < self.policy_prices(policy)[0].amount + self.pact_upfront_payment()
        {
            return Err(ActionError::PactPayment);
        }
        if self.items.policies.blocked.contains(policy)
            || policy
                .definition()
                .blocks
                .iter()
                .any(|&block| self.policy(block))
        {
            return Err(ActionError::ConflictingPolicy);
        }
        if policy == Policy::CryochamberExtraction {
            let state = &self.items.void_space[VoidUpgrade::UsedCryochambers as usize];
            if state.count == i64::MAX || state.active == i64::MAX {
                return Err(ActionError::ItemLimit);
            }
        }
        Ok(())
    }

    fn pact_upfront_payment(&self) -> f64 {
        if self.item_on(Pact::Fractured) > 0 {
            return 0.0;
        }
        let active = Pact::ALL
            .into_iter()
            .filter(|pact| !pact.definition().flags.special)
            .map(|pact| u64::from(self.item_on(pact)))
            .sum::<u64>();
        Policy::UpfrontPayment
            .effects(self)
            .get(&Effect::PactNecrocornUpfrontCost)
            .copied()
            .unwrap_or(0.0)
            * active as f64
    }

    pub(crate) fn purchase_policy(&mut self, policy: Policy) -> Result<String, ActionError> {
        if let Err(error) = self.policy_purchase_check(policy) {
            if error == ActionError::ConflictingPolicy {
                self.items.policies.blocked.insert(policy);
            }
            return Err(error);
        }
        let prices = self.policy_prices(policy);
        self.pay(&prices);
        self.items.policies.researched.insert(policy);
        let definition = policy.definition();
        self.apply_unlocks(&definition.unlocks);
        self.apply_upgrades(&definition.upgrades);
        self.items
            .policies
            .blocked
            .extend(definition.blocks.iter().copied());
        match policy {
            Policy::CryochamberExtraction => {
                let state = &mut self.items.void_space[VoidUpgrade::UsedCryochambers as usize];
                state.count += 1;
                state.active += 1;
            }
            Policy::UpfrontPayment => {
                self.add(Resource::Necrocorn, -self.pact_upfront_payment());
            }
            _ => {}
        }
        policy.recalculate(self);
        Ok(format!("Adopted {}.", definition.label))
    }

    pub(crate) fn storage_limited(&self, prices: &[Price]) -> bool {
        prices.iter().any(|price| {
            price.amount == f64::INFINITY
                || self.capacity(price.resource).is_some_and(|limit| {
                    price.amount > limit && price.amount > self.amount(price.resource)
                })
                || price.amount > self.amount(price.resource)
                    && price.resource.definition().flags.craftable
                    && price.resource.craft().is_some_and(|craft| {
                        self.items.crafts[craft as usize].unlocked
                            && self.items.crafts[craft as usize].storage_limited
                    })
        })
    }
}
