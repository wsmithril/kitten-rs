use crate::content::{
    Badge, Challenge, ChronoforgeUpgrade, Effect, Pact, Perk, ReligionUpgrade, Tech,
    TranscendenceUpgrade, Upgrade, VoidUpgrade,
};
use crate::diplomacy::RunOrigin;
use crate::math::limited_dr;
use crate::state::{KittenId, Leadership, ResourceState};
use crate::{ActionError, Building, Game, Kitten, ReligionBehavior, Resource, StateError};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResetMode {
    Normal,
    Challenges,
    IronWill,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResourceRetention {
    Discard,
    Chronosphere,
    Persistent,
}
impl Resource {
    pub fn reset_retention(self) -> ResourceRetention {
        match self.definition().persists {
            Some(false) => ResourceRetention::Discard,
            Some(true) => ResourceRetention::Persistent,
            None => ResourceRetention::Chronosphere,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Reserves {
    pub resources: BTreeMap<Resource, f64>,
    pub kittens: Vec<Kitten>,
    pub cryochambers: i64,
}
impl Reserves {
    pub fn exists(&self) -> bool {
        !self.resources.is_empty() || !self.kittens.is_empty()
    }
    pub(crate) fn is_valid(&self) -> bool {
        self.resources
            .values()
            .all(|amount| amount.is_finite() && *amount >= 0.0)
            && self.kittens.len() <= 20000
            && self
                .kittens
                .iter()
                .all(|kitten| kitten.job.is_none() && kitten.engineer_specialty.is_none())
    }
}

impl Game {
    pub fn prepare_reset_at(&self, mode: ResetMode, now_ms: u64) -> Result<Self, StateError> {
        let mut next = self.prepare_reset(mode)?;
        next.time.last_update_ms = Some(now_ms);
        next.time.pause_started_ms = None;
        Ok(next)
    }

    pub fn challenges_visible(&self) -> bool {
        self.perk(Perk::AdjustmentBureau)
    }

    pub fn can_claim_reserves(&self) -> bool {
        !self.iron_will
            && !self
                .items
                .challenges
                .iter()
                .any(|challenge| challenge.active)
            && self.challenges.reserves.exists()
    }

    pub fn claim_reserves(&mut self) -> Result<String, ActionError> {
        if !self.can_claim_reserves() {
            return Err(ActionError::ItemLocked);
        }
        let used = &self.items.void_space[VoidUpgrade::UsedCryochambers as usize];
        let count = used
            .count
            .checked_add(self.challenges.reserves.cryochambers)
            .ok_or(ActionError::ItemLimit)?;
        let active = used
            .active
            .checked_add(self.challenges.reserves.cryochambers)
            .ok_or(ActionError::ItemLimit)?;
        if self.village.kittens.len() + self.challenges.reserves.kittens.len() > 20000 {
            return Err(ActionError::ItemLimit);
        }
        for (&resource, &amount) in &self.challenges.reserves.resources {
            if resource == Resource::TimeCrystal {
                continue;
            }
            self.resources[resource].amount = if self.capacity(resource).is_some() {
                self.amount(resource).max(amount)
            } else {
                (self.amount(resource) + amount).min(f64::MAX)
            };
        }
        self.challenges.reserves.resources.clear();
        self.village
            .kittens
            .append(&mut self.challenges.reserves.kittens);
        let used = &mut self.items.void_space[VoidUpgrade::UsedCryochambers as usize];
        used.count = count;
        used.active = active;
        if count > 0 {
            used.unlocked = true;
        }
        self.challenges.reserves.cryochambers = 0;
        self.run_origin = RunOrigin::Inherited;
        Ok("Reclaimed reserves.".to_owned())
    }

    pub fn prepare_reset(&self, mode: ResetMode) -> Result<Self, StateError> {
        self.validate()?;
        let mut previous = self.clone();
        previous.complete_reset_challenges();
        if mode == ResetMode::Normal {
            if previous.calendar.day < 0.0 {
                previous.award_badge(Badge::AbOwo);
            }
            for challenge in &mut previous.items.challenges {
                challenge.pending = false;
            }
            if previous.village.loadouts.entries.is_empty() {
                previous.village.loadouts.toggle_defaults();
            }
        } else {
            previous.reserve_for_challenges(mode == ResetMode::IronWill)?;
            previous.buildings[Building::Chronosphere].count = 0;
            previous.buildings[Building::Chronosphere].active = 0;
            if !previous.items.challenges[Challenge::PostApocalypse as usize].pending
                || mode == ResetMode::IronWill
            {
                previous.items.void_space[VoidUpgrade::Cryochambers as usize].count = 0;
                previous.items.void_space[VoidUpgrade::Cryochambers as usize].active = 0;
            } else if previous.items.challenges[Challenge::Anarchy as usize].pending {
                previous.village.leader = Leadership::Vacant;
            }
        }
        previous.reset_run()
    }

    fn complete_reset_challenges(&mut self) {
        for challenge in Challenge::ALL {
            if !self.challenge_active(challenge) {
                continue;
            }
            let complete = match challenge {
                Challenge::Atheism => {
                    self.item_on(VoidUpgrade::Cryochambers) > 0
                        || self.active(Building::StasisPod) > 0
                }
                Challenge::Pacifism => {
                    if !matches!(
                        self.diplomacy.terms,
                        crate::diplomacy::TradeTerms::BlackSkyIronWill {
                            free_catpower: true,
                            ..
                        }
                    ) && !self.village.had_hunters
                        && self.statistics.current_run.trades > 0.0
                    {
                        self.award_badge(Badge::CleanPaws);
                    }
                    self.policy(crate::content::Policy::OuterSpaceTreaty)
                }
                _ => false,
            };
            if complete {
                self.complete_challenge(challenge, &mut Vec::new());
            }
        }
    }

    fn chronosphere_ratio(&self) -> f64 {
        if self.count(Building::Chronosphere) > 0 {
            self.effect(Effect::ResStasisRatio)
        } else {
            0.0
        }
    }

    fn chronosphere_resource(&self, resource: Resource, ratio: f64) -> f64 {
        let amount = self.amount(resource);
        let definition = resource.definition();
        if definition.flags.craftable && resource != Resource::Wood {
            if self.upgrade(Upgrade::FluxCondensator) && amount > 0.0 {
                amount.sqrt() * ratio * 100.0
            } else {
                0.0
            }
        } else {
            let amount = amount * ratio;
            if resource == Resource::Void {
                amount.floor()
            } else {
                amount
            }
        }
    }

    fn reserve_for_challenges(&mut self, iron_will: bool) -> Result<(), StateError> {
        let ratio = self.chronosphere_ratio();
        if ratio != 0.0 {
            for resource in Resource::ALL {
                if resource == Resource::TimeCrystal
                    || resource.reset_retention() != ResourceRetention::Chronosphere
                {
                    continue;
                }
                let amount = self.chronosphere_resource(resource, ratio).min(f64::MAX);
                if amount > 0.0 {
                    let entry = self
                        .challenges
                        .reserves
                        .resources
                        .entry(resource)
                        .or_default();
                    *entry = entry.max(amount);
                }
            }
        }
        if !self.items.challenges[Challenge::PostApocalypse as usize].pending || iron_will {
            let chambers = self.item_on(VoidUpgrade::Cryochambers);
            self.challenges.reserves.cryochambers = self
                .challenges
                .reserves
                .cryochambers
                .checked_add(chambers)
                .ok_or(StateError::InvalidProgression)?;
            if chambers > 0 {
                sort_by_experience(&mut self.village.kittens);
                let from = self.village.kittens.len().saturating_sub(chambers as usize);
                for mut kitten in self.village.kittens[from..].iter().cloned() {
                    kitten.job = None;
                    kitten.engineer_specialty = None;
                    self.challenges.reserves.kittens.push(kitten);
                }
            }
        }
        Ok(())
    }

    fn reset_run(mut self) -> Result<Self, StateError> {
        let rewards = self.reset_rewards();
        let ratio = self.chronosphere_ratio();
        if ratio > 1.0 {
            self.award_badge(Badge::WheredThisComeFrom);
        }
        let chambers = self.item_on(VoidUpgrade::Cryochambers);
        let mut next = Game {
            settings: self.settings,
            market: crate::market::BlackcoinMarket {
                mode: self.market.mode,
                ..Default::default()
            },
            ..Game::default()
        };
        next.village.loadouts = std::mem::take(&mut self.village.loadouts);
        for loadout in &mut next.village.loadouts.entries {
            loadout.jobs.retain(|job| job.weight > 0);
            loadout.engineers.retain(|job| job.weight > 0);
        }
        next.cosmic_radiation.suppressed = self.cosmic_radiation.suppressed;
        next.calendar.crypto_price = self.calendar.crypto_price;
        next.time.redshift_enabled = self.time.redshift_enabled;
        next.time.redshift_gflops_enabled = self.time.redshift_gflops_enabled;
        next.time.shatter_mode = self.time.shatter_mode;
        for id in [
            ChronoforgeUpgrade::ControlledDelay,
            ChronoforgeUpgrade::TemporalAccelerator,
        ] {
            next.items.chronoforge[id as usize].automation = None;
        }
        next.karma_kittens = rewards.karma_kittens;
        next.karma_zebras = parsed_zebra_counter(self.karma_zebras);
        if self.amount(Resource::Zebras) > 0.0 && self.iron_will {
            next.karma_zebras += self.zebra_reset_reward();
        }
        next.iron_will = !(ratio > 0.0 || chambers > 0);
        next.run_origin = if ratio == 0.0 && chambers == 0 {
            RunOrigin::Fresh
        } else {
            RunOrigin::Inherited
        };
        next.statistics.lifetime = self.statistics.lifetime.clone();
        next.statistics.lifetime.resets += 1.0;
        next.statistics.lifetime.paragon += rewards.paragon;
        next.achievements = self.achievements.clone();
        next.achievements.hourglass_title = false;
        next.achievements.system_shock = false;
        next.achievements.visible = next.achievements.earned.iter().next().is_some();
        next.items.perks = self.items.perks.clone();
        next.items.transcendence = self.items.transcendence;
        next.religion.transcendence_tier = self.religion.transcendence_tier;
        next.religion.epiphany = self.religion.epiphany
            + if self.item_on(ReligionUpgrade::Apocripha) > 0 {
                self.adore_gain(1.0)
            } else {
                0.0
            };
        next.religion.active_holy_genocide = self.item_on(TranscendenceUpgrade::HolyGenocide);
        next.items.challenges = self.items.challenges;
        for challenge in &mut next.items.challenges {
            challenge.active = challenge.pending;
            challenge.pending = false;
        }
        next.challenges.reserves = std::mem::take(&mut self.challenges.reserves);

        for resource in Resource::ALL {
            next.resources[resource] = ResourceState::default();
            let definition = resource.definition();
            if resource.reset_retention() == ResourceRetention::Discard
                || definition.flags.craftable
                    && resource != Resource::Wood
                    && !self.upgrade(Upgrade::FluxCondensator)
            {
                continue;
            }
            let mut amount = if resource == Resource::TimeCrystal {
                if self.perk(Perk::Anachronomancy) {
                    self.amount(resource)
                } else {
                    0.0
                }
            } else if resource.reset_retention() == ResourceRetention::Persistent {
                self.amount(resource)
            } else {
                self.chronosphere_resource(resource, ratio)
            };
            if resource == Resource::Paragon {
                amount += rewards.paragon;
            }
            if amount > 0.0 {
                next.resources[resource].amount = amount.min(f64::MAX);
            }
        }

        if chambers > 0 {
            sort_by_experience(&mut self.village.kittens);
            self.village.kittens.sort_by_key(|kitten| kitten.favorite);
            let from = self.village.kittens.len().saturating_sub(chambers as usize);
            next.village.kittens = self.village.kittens[from..].to_vec();
            next.village.leader = self.village.leader;
            for kitten in &mut next.village.kittens {
                kitten.job = None;
                kitten.engineer_specialty = None;
                kitten.favorite = true;
            }
            if !next
                .village
                .kittens
                .iter()
                .any(|kitten| Some(kitten.id) == next.village.leader.kitten())
            {
                next.village.leader = Leadership::Vacant;
            } else if let Leadership::Retained(_) = next.village.leader {
                next.village.leader = Leadership::Vacant;
            }
        }
        let used = &mut next.items.void_space[VoidUpgrade::UsedCryochambers as usize];
        used.count = if chambers > 0 { chambers } else { 0 };
        used.active = used.count;
        used.unlocked = chambers > 0;
        if next.challenge_active(Challenge::PostApocalypse) {
            if !next.village.kittens.is_empty() {
                next.resources[Resource::Catnip].capacity = self.capacity(Resource::Catnip);
                next.resources[Resource::Catnip].unlocked =
                    self.resources[Resource::Catnip].unlocked;
                next.resources[Resource::Catnip].amount = next.village.kittens.len() as f64
                    * 1000.0
                    * (1.0 + self.amount(Resource::Karma) / 100.0);
            }
            next.pollution.amount =
                (f64::from(self.items.challenges[Challenge::PostApocalypse as usize].completions)
                    + next.village.kittens.len() as f64)
                    * 1e8
                    + 1e11;
        }
        next.items.chronoforge[ChronoforgeUpgrade::TemporalImpedance as usize].unlocked =
            self.items.chronoforge[ChronoforgeUpgrade::TemporalImpedance as usize].unlocked;
        let press = self.items.chronoforge[ChronoforgeUpgrade::TemporalPress as usize];
        let count = f64::from(press.count)
            .min(self.effect(Effect::TemporalPressCap))
            .max(0.0) as u32;
        let saved_press = &mut next.items.chronoforge[ChronoforgeUpgrade::TemporalPress as usize];
        saved_press.count = count;
        saved_press.active = press.active.min(count);
        saved_press.automation = if count > 0 { press.automation } else { None };
        if self.perk(Perk::Anachronomancy) {
            let researched = self.research.researched.contains(Tech::Chronophysics);
            if researched {
                next.research.researched.insert(Tech::Chronophysics);
            }
            if self.research.unlocked.contains(Tech::Chronophysics) {
                next.research.unlocked.insert(Tech::Chronophysics);
            }
        }
        next.rebuild_after_reset_load();
        next.renumber_reset_kittens()?;
        next.update_village_visibility();
        next.validate()?;
        Ok(next)
    }

    fn rebuild_after_reset_load(&mut self) {
        for perk in Perk::ALL {
            if self.perk(perk) {
                self.apply_unlocks(&perk.definition().unlocks);
            }
        }
        for challenge in Challenge::ALL {
            let state = self.items.challenges[challenge as usize];
            if state.completions > 0 && !state.active {
                self.apply_unlocks(&challenge.definition().unlocks);
            }
        }
        self.unlock_cryptotheology();
        for id in TranscendenceUpgrade::ALL {
            if self.item_count(id) > 0 {
                self.apply_unlocks(&id.definition().unlocks);
            }
        }
        for pact in Pact::ALL {
            pact.recalculate(self);
        }
        self.cache_pyramid_bonuses();
        for tech in Tech::ALL.into_iter().rev() {
            if self.research.researched.contains(tech) {
                self.apply_unlocks(&tech.definition().unlocks);
            }
        }
        self.update_pollution_effects();
        self.recalculate_all_effects();
        self.religion.visible = self.amount(Resource::Faith) > 0.0
            || self.challenge_active(Challenge::Atheism) && self.count(Building::Ziggurat) > 0;
        self.update_happiness();
        self.refresh_jobs();
        self.refresh_rates();
    }

    fn renumber_reset_kittens(&mut self) -> Result<(), StateError> {
        let leader = self.village.leader.kitten();
        let mut next = 0_u64;
        for kitten in &mut self.village.kittens {
            let id = KittenId(next);
            next = next.checked_add(1).ok_or(StateError::InvalidState)?;
            if Some(kitten.id) == leader {
                self.village.leader = Leadership::Appointed(id);
            }
            kitten.id = id;
        }
        for kitten in &mut self.challenges.reserves.kittens {
            kitten.id = KittenId(next);
            next = next.checked_add(1).ok_or(StateError::InvalidState)?;
        }
        self.village.next_kitten_id = next;
        Ok(())
    }

    pub fn zebra_reset_reward(&self) -> f64 {
        let mut science = 0.0;
        for tech in Tech::ALL {
            if !self.research.researched.contains(tech)
                || tech == Tech::Chronophysics && self.perk(Perk::Anachronomancy)
            {
                continue;
            }
            if let Some(price) = tech
                .definition()
                .prices
                .iter()
                .find(|price| price.resource == Resource::Science)
            {
                science += price.amount;
            }
        }
        (if self.research.researched.contains(Tech::Archery) && self.karma_zebras < 10.0 {
            1.0
        } else {
            0.0
        }) + limited_dr(science / 10000.0, 100.0).floor()
    }
}

fn sort_by_experience(kittens: &mut [Kitten]) {
    kittens.sort_by(|a, b| {
        a.rank
            .cmp(&b.rank)
            .then_with(|| a.experience.total_cmp(&b.experience))
    });
}

fn parsed_zebra_counter(value: f64) -> f64 {
    // JS parseInt(String(value)) reads the first mantissa digit in exponent notation.
    if value >= 1e21 || value > 0.0 && value < 1e-6 {
        format!("{value:e}").as_bytes()[0].saturating_sub(b'0') as f64
    } else {
        value.trunc()
    }
}
