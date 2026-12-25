use crate::Calendar;
use crate::buildings::BuildingBehavior;
use crate::content::{Building, Job, Resource, Tech, catalog};
use crate::error::StateError;
use serde::{Deserialize, Serialize};

pub const TICKS_PER_SECOND: u32 = 5;

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Outcome {
    pub messages: Vec<String>,
    pub housing_confirmation: Option<HousingTarget>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HousingTarget {
    Bonfire(Building),
    Space(crate::content::SpaceBuilding),
    VoidSpace(crate::content::VoidUpgrade),
}
impl HousingTarget {
    pub fn action(self) -> crate::Action {
        match self {
            Self::Bonfire(building) => crate::Action::BuildBatch {
                building,
                amount: crate::BuildAmount::Count(1),
            },
            Self::Space(building) => crate::Action::BuildSpace {
                building,
                amount: crate::BuildAmount::Count(1),
            },
            Self::VoidSpace(id) => crate::Action::BuildTime {
                upgrade: crate::TimeUpgrade::VoidSpace(id),
                amount: crate::BuildAmount::Count(1),
            },
        }
    }
    pub fn label(self, game: &Game) -> &'static str {
        match self {
            Self::Bonfire(id) => game.building_label(id),
            Self::Space(id) => &id.definition().label,
            Self::VoidSpace(id) => &id.definition().label,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Game {
    pub settings: crate::settings::GameplaySettings,
    pub cosmic_radiation: crate::settings::CosmicRadiation,
    pub market: crate::market::BlackcoinMarket,
    #[serde(skip)]
    pub undo: crate::undo::UndoSession,
    pub time: crate::time::Time,
    pub space: crate::space::Space,
    pub challenges: crate::challenges::Challenges,
    pub statistics: crate::statistics::Statistics,
    pub achievements: crate::achievements::Achievements,
    pub religion: crate::religion::Religion,
    pub diplomacy: crate::diplomacy::Diplomacy,
    pub run_origin: crate::diplomacy::RunOrigin,
    pub resources: crate::state::Resources,
    pub buildings: crate::state::Buildings,
    pub research: crate::state::Research,
    pub village: crate::state::Village,
    pub workshop_capacities: crate::state::WorkshopCapacities,
    pub queue: crate::queue::BuildQueue,
    pub items: crate::state::Progression,
    pub effects: crate::state::Effects,
    pub unlocked_tabs: crate::flags::TabSet,
    pub pollution: crate::state::Pollution,
    pub energy: crate::state::Energy,
    pub iron_will: bool,
    pub karma_kittens: f64,
    pub karma_zebras: f64,
    pub calendar: Calendar,
    pub ticks: u64,
    pub model_timer_phase: u8,
    pub paused: bool,
    pub observe_remaining: u16,
}

impl Default for Game {
    fn default() -> Self {
        Self {
            settings: Default::default(),
            cosmic_radiation: Default::default(),
            market: Default::default(),
            undo: Default::default(),
            time: Default::default(),
            space: Default::default(),
            challenges: Default::default(),
            statistics: Default::default(),
            achievements: Default::default(),
            religion: Default::default(),
            diplomacy: Default::default(),
            run_origin: Default::default(),
            resources: Default::default(),
            buildings: Default::default(),
            research: Default::default(),
            village: Default::default(),
            workshop_capacities: Default::default(),
            queue: Default::default(),
            items: Default::default(),
            effects: catalog()
                .base_effects
                .iter()
                .chain(&catalog().time_base_effects)
                .chain(&catalog().religion_base_effects)
                .chain(&catalog().science_base_effects)
                .chain(
                    Building::Steamworks
                        .definition()
                        .effects
                        .iter()
                        .filter(|(effect, _)| **effect == crate::content::Effect::CoalRatioGlobal),
                )
                .map(|(&key, &value)| (key, value))
                .collect(),
            unlocked_tabs: Default::default(),
            pollution: Default::default(),
            energy: Default::default(),
            iron_will: true,
            karma_kittens: 0.0,
            karma_zebras: 0.0,
            calendar: Calendar::default(),
            ticks: 0,
            model_timer_phase: 0,
            paused: false,
            observe_remaining: 0,
        }
    }
}

impl Game {
    pub fn amount(&self, resource: Resource) -> f64 {
        self.resources[resource].amount
    }

    pub fn count(&self, building: Building) -> u32 {
        self.buildings[building].count
    }

    pub fn capacity(&self, resource: Resource) -> Option<f64> {
        self.resources[resource].capacity
    }

    pub fn workers(&self, job: Job) -> usize {
        self.village
            .kittens
            .iter()
            .filter(|kitten| kitten.job == Some(job))
            .count()
    }

    pub fn job_unlocked(&self, job: Job) -> bool {
        self.village.unlocked_jobs.contains(job)
    }
    pub fn job_production(&self, resource: Resource) -> f64 {
        let mut production = self.resources[resource].job_production;
        if resource == Resource::Manpower {
            let zebras = self.amount(Resource::Zebras);
            if zebras > 0.0 {
                production += 0.15;
            }
            if zebras > 1.0 {
                production += crate::math::limited_dr(
                    (zebras - 1.0) * 0.05,
                    2.0 + self
                        .effect(crate::content::Effect::ZebraPreparations)
                        .floor()
                        * 0.05,
                );
            }
        }
        production
    }
    pub fn tech_unlocked(&self, tech: Tech) -> bool {
        self.count(Building::Library) > 0 && self.research.unlocked.contains(tech)
    }

    pub fn tick(&mut self, random: &mut impl FnMut() -> f64) -> Outcome {
        self.tick_with_clock(None, random)
    }

    pub fn tick_at(&mut self, now_ms: u64, random: &mut impl FnMut() -> f64) -> Outcome {
        self.tick_with_clock(Some(now_ms), random)
    }

    fn tick_with_clock(
        &mut self,
        now_ms: Option<u64>,
        random: &mut impl FnMut() -> f64,
    ) -> Outcome {
        self.advance_undo_tick();
        if self.paused {
            return Outcome::default();
        }
        let mut events = Vec::new();
        let mut housing_confirmation = self.update_model(random, &mut events);
        if self.time.accelerated && self.ticks.is_multiple_of(2) {
            let next = self.update_model(random, &mut events);
            housing_confirmation = housing_confirmation.or(next);
        }
        housing_confirmation =
            housing_confirmation.or(self.update_time_runtime(random, &mut events));
        if let Some(now_ms) = now_ms {
            let clock_housing = self.update_time_clock(now_ms, random, &mut events);
            housing_confirmation = housing_confirmation.or(clock_housing);
        }
        self.advance_calendar(random, &mut events);
        self.ticks = self.ticks.saturating_add(1);
        Outcome {
            messages: events,
            housing_confirmation,
        }
    }

    fn update_model(
        &mut self,
        random: &mut impl FnMut() -> f64,
        events: &mut Vec<String>,
    ) -> Option<HousingTarget> {
        self.update_resource_pool();
        for building in Building::ALL {
            building.update(self);
        }
        self.unlock_buildings();
        self.update_pollution_effects();
        self.update_village(random, events);
        self.update_workshop();
        self.update_diplomacy(random, events);
        self.update_religion(events);
        self.update_space(events);
        self.update_challenges(events);
        for resource in Resource::ALL {
            let state = &mut self.resources[resource];
            if state
                .capacity
                .is_some_and(|capacity| capacity + state.conversion_rate <= state.amount)
                && state.conversion_rate < 0.0
                && state.rate + state.conversion_rate > 0.0
            {
                state.amount -= state.conversion_rate;
            }
        }
        self.pollution.amount = (self.pollution.amount + self.pollution.per_tick).max(0.0);
        self.resources[Resource::Kittens].amount = self.village.kittens.len() as f64;
        self.resources[Resource::Kittens].capacity =
            (self.housing() != 0).then_some(self.housing() as f64);
        if self.model_timer_phase.is_multiple_of(10) {
            self.refresh_jobs();
        }
        if self.model_timer_phase.is_multiple_of(5) {
            self.refresh_rates();
        }
        if self.model_timer_phase.is_multiple_of(50) {
            self.update_achievements(random, events);
        }
        if self.model_timer_phase.is_multiple_of(25) {
            self.village.food_advisor_rate = self.food_advisor_rate();
        }
        let housing_confirmation = if self.model_timer_phase.is_multiple_of(10) {
            self.update_queue(random, events)
        } else {
            None
        };
        self.model_timer_phase = (self.model_timer_phase + 1) % 50;
        housing_confirmation
    }

    pub(crate) fn update_resource_pool(&mut self) {
        self.update_capacities();
        for resource in Resource::ALL {
            if resource == Resource::Sorrow {
                continue;
            }
            if self.amount(resource) > 0.0 {
                self.resources[resource].unlocked = true;
            } else if matches!(
                resource,
                Resource::Zebras | Resource::Paragon | Resource::ElderBox
            ) {
                self.resources[resource].unlocked = false;
            }
            if resource.definition().flags.calculate_per_tick {
                self.apply_resource_flow(resource, self.resources[resource].rate);
            }
        }
        self.update_karma();
    }

    fn unlock_buildings(&mut self) {
        for building in Building::ALL {
            if !self.buildings[building].available {
                self.buildings[building].unlocked = false;
                continue;
            }
            let definition = building.definition();
            let stage = self.buildings[building].stage.index();
            let threshold = definition.unlock_ratio(stage);
            if definition
                .stage_prices(stage)
                .iter()
                .all(|price| self.amount(price.resource) >= price.amount * threshold)
            {
                self.buildings[building].unlocked = true;
            }
        }
    }

    pub(crate) fn add(&mut self, resource: Resource, delta: f64) -> f64 {
        if delta == 0.0 {
            return 0.0;
        }
        let previous = self.amount(resource);
        let limit = self
            .capacity(resource)
            .map_or(f64::MAX, |maximum| maximum.max(previous));
        let mut value = (previous + delta).min(f64::MAX).min(limit);
        if resource == Resource::Void {
            value = value.floor();
        }
        if value < 1e-10 {
            value = 0.0;
        }
        if resource == Resource::Karma {
            self.karma_kittens = (2.5 * value * (value + 1.0)).round();
            value = crate::math::unlimited_dr(self.karma_kittens, 5.0);
        }
        self.resources[resource].amount = value;
        if value == previous + delta {
            delta
        } else {
            value - previous
        }
    }

    pub(crate) fn apply_resource_flow(&mut self, resource: Resource, delta: f64) -> f64 {
        if self.calendar.day < 0.0 {
            0.0
        } else {
            self.add(resource, delta)
        }
    }

    pub(crate) fn refresh_rates(&mut self) {
        self.rebuild_effects();
        self.update_rates();
    }

    pub fn validate(&self) -> Result<(), StateError> {
        if !self.statistics.is_valid()
            || !self.village.loadouts.is_valid()
            || !self.items.upgrades.effects.is_valid()
            || !self.queue.is_valid()
            || !self.diplomacy.is_valid()
            || !self.religion.is_valid()
            || !self.challenges.is_valid()
            || !self.space.is_valid()
            || !self.time.is_valid()
            || !self.market.is_valid()
        {
            return Err(StateError::InvalidProgression);
        }
        if [
            self.workshop_capacities.oil,
            self.workshop_capacities.science,
            self.workshop_capacities.culture,
            self.workshop_capacities.faith,
        ]
        .into_iter()
        .any(|value| !value.is_finite() || value < 0.0)
            || self
                .village
                .engineer_production
                .iter()
                .any(|value| !value.is_finite())
        {
            return Err(StateError::InvalidProgression);
        }
        let mut ids = std::collections::BTreeSet::new();
        if self
            .village
            .kittens
            .iter()
            .any(|kitten| kitten.id.0 >= self.village.next_kitten_id || !ids.insert(kitten.id))
            || self
                .village
                .leader
                .kitten()
                .is_some_and(|id| !ids.contains(&id))
            || self
                .challenges
                .reserves
                .kittens
                .iter()
                .any(|kitten| kitten.id.0 >= self.village.next_kitten_id || !ids.insert(kitten.id))
        {
            return Err(StateError::InvalidState);
        }
        if self
            .items
            .policies
            .cached_effects
            .iter()
            .flatten()
            .any(|effects| effects.values().any(|value| !value.is_finite()))
        {
            return Err(StateError::InvalidProgression);
        }
        if self.effects.values().any(|value| !value.is_finite())
            || self.buildings.iter().any(|state| {
                state
                    .effects
                    .as_ref()
                    .is_some_and(|effects| effects.values().any(|value| !value.is_finite()))
                    || !state.conversion.is_finite()
                    || !(0.0..=1.0).contains(&state.conversion)
                    || state.active > state.count
            })
            || [
                self.pollution.amount,
                self.pollution.per_tick,
                self.energy.production,
                self.energy.consumption,
                self.pollution.effects.catnip_ratio,
                self.pollution.effects.happiness,
                self.pollution.effects.arrival_slowdown,
                self.pollution.effects.solar_revolution_ratio,
                self.pollution.effects.dissipation_ratio,
            ]
            .iter()
            .any(|value| !value.is_finite())
            || Building::ALL.into_iter().any(|building| {
                let state = &self.buildings[building];
                let count = building.definition().stages.len().max(1);
                state.stage.index() >= count
                    || state
                        .unlocked_stages
                        .iter()
                        .any(|stage| stage.index() >= count)
            })
            || crate::content::Purchase::ALL
                .into_iter()
                .any(|item| self.item_on(item) > self.item_count(item))
            || crate::content::VoidUpgrade::ALL.into_iter().any(|id| {
                let state = self.items.void_space[id as usize];
                state.active > state.count
                    || state.count < 0 && id != crate::content::VoidUpgrade::UsedCryochambers
                    || state.active < 0
                        && !matches!(
                            id,
                            crate::content::VoidUpgrade::Cryochambers
                                | crate::content::VoidUpgrade::UsedCryochambers
                        )
            })
            || self
                .items
                .crafts
                .iter()
                .any(|state| !state.progress.is_finite())
            || self
                .items
                .planets
                .iter()
                .any(|state| !state.route_days.is_finite())
            || self
                .items
                .chronoforge
                .iter()
                .any(|state| !state.heat.is_finite() || state.heat < 0.0)
        {
            return Err(StateError::InvalidProgression);
        }
        if self.model_timer_phase >= 50
            || self.calendar.cycle_year >= 5
            || !self.calendar.time_offset_years.is_finite()
            || !self.calendar.day.is_finite()
            || self.calendar.day >= 100.0
            || !self.calendar.crypto_price.is_finite()
            || self.calendar.crypto_price <= 0.0
            || !self.village.growth_progress.is_finite()
            || !(0.0..1.0).contains(&self.village.growth_progress)
            || !self.karma_kittens.is_finite()
            || self.karma_kittens < 0.0
            || !self.karma_zebras.is_finite()
            || self.karma_zebras < 0.0
            || !self.village.happiness.is_finite()
            || !self.village.food_advisor_rate.is_finite()
            || self.village.happiness < 0.25
            || self.pollution.amount < 0.0 && self.pollution.effects.dissipation_ratio != 0.0
            || !(-0.75..=0.0).contains(&self.pollution.effects.catnip_ratio)
            || !(-1.0..=0.0).contains(&self.pollution.effects.solar_revolution_ratio)
            || self.pollution.effects.arrival_slowdown < 0.0
            || self.pollution.effects.dissipation_ratio < 0.0
            || self.observe_remaining > 600
            || self.village.death_timeout > 25
            || Resource::ALL.into_iter().any(|resource| {
                let state = &self.resources[resource];
                !state.amount.is_finite()
                    || state.amount < 0.0
                    || state.capacity.is_some_and(|capacity| {
                        !capacity.is_finite()
                            || capacity == 0.0
                            || capacity < 0.0 && resource != Resource::Kittens
                    })
                    || !state.rate.is_finite()
                    || !state.conversion_rate.is_finite()
                    || !state.job_production.is_finite()
                    || state.job_production < 0.0
            })
            || self.village.kittens.len() > 20000
            || self.challenges.reserves.kittens.len() > 20000
            || self
                .village
                .kittens
                .iter()
                .chain(&self.challenges.reserves.kittens)
                .any(|kitten| {
                    kitten.fur_pattern.is_some() && kitten.fur_color.is_none()
                        || kitten.name.len() > 100
                        || kitten.surname.len() > 100
                        || kitten
                            .name
                            .chars()
                            .chain(kitten.surname.chars())
                            .any(char::is_control)
                        || !kitten.experience.is_finite()
                        || kitten.experience < 0.0
                        || kitten.engineer_specialty.is_some() && kitten.job != Some(Job::Engineer)
                        || kitten
                            .skills
                            .iter()
                            .any(|value| !value.is_finite() || !(0.0..=20001.0).contains(value))
                })
        {
            return Err(StateError::InvalidState);
        }
        if self.research.researched.contains(Tech::Agriculture)
            && !self.research.researched.contains(Tech::Calendar)
        {
            return Err(StateError::AgricultureRequiresCalendar);
        }
        if self.count(Building::Barn) > 0 && !self.research.researched.contains(Tech::Agriculture) {
            return Err(StateError::BarnRequiresAgriculture);
        }
        if self
            .village
            .kittens
            .iter()
            .any(|kitten| kitten.job.is_some_and(|job| !self.job_unlocked(job)))
        {
            return Err(StateError::LockedJob);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finite_and_unbounded_storage_preserve_overflow_and_deductions() {
        let mut game = Game::default();
        let resource = Resource::Wood;
        game.resources[resource].capacity = Some(10.0);
        assert_eq!(game.add(resource, 12.0), 10.0);
        assert_eq!(game.add(resource, 1.0), 0.0);
        game.resources[resource].amount = 15.0;
        assert_eq!(game.add(resource, 1.0), 0.0);
        assert_eq!(game.add(resource, -2.0), -2.0);
        assert_eq!(game.amount(resource), 13.0);
        game.resources[resource].capacity = None;
        assert_eq!(game.add(resource, 1000.0), 1000.0);
        assert_eq!(game.add(resource, -2000.0), -1013.0);
        assert_eq!(game.amount(resource), 0.0);
    }

    #[test]
    fn karma_resource_changes_update_the_persistent_counter() {
        let mut game = Game::default();
        assert_eq!(game.add(Resource::Karma, 3.0), 3.0);
        assert_eq!(game.karma_kittens, 30.0);
        assert_eq!(game.add(Resource::Karma, -1.0), -1.0);
        assert_eq!(game.karma_kittens, 15.0);
        game.tick(&mut || 0.5);
        assert_eq!(game.amount(Resource::Karma), 2.0);
    }
}
