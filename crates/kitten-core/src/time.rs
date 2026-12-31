use crate::content::{
    Badge, Challenge, ChronoforgeUpgrade, Effect, Mission, Policy, Price, Purchase, ResourceEffect,
    TranscendenceUpgrade, Upgrade, VoidUpgrade,
};
use crate::math::{limited_dr, unlimited_dr};
use crate::progress::PurchaseProgress;
use crate::queue::QueueSource;
use crate::state::Effects;
use crate::{
    ActionError, BuildAmount, Building, Game, HousingTarget, Outcome, Resource, Season, Tech,
};
use serde::{Deserialize, Serialize};
use std::borrow::Cow;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShatterMode {
    #[default]
    Sequential,
    GroupedCycles,
    LegacyCycles,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Time {
    pub heat: f64,
    pub accelerated: bool,
    pub last_update_ms: Option<u64>,
    pub pause_started_ms: Option<u64>,
    pub redshift_enabled: bool,
    pub redshift_gflops_enabled: bool,
    #[serde(with = "crate::state::fixed_array")]
    chronoforge_effects: [Option<Effects>; ChronoforgeUpgrade::ALL.len()],
    #[serde(with = "crate::state::fixed_array")]
    void_effects: [Option<Effects>; VoidUpgrade::ALL.len()],
    pub shatter_mode: ShatterMode,
    temporal_press_price_ratio: f64,
    cryochamber_limit: u64,
}
impl Default for Time {
    fn default() -> Self {
        Self {
            heat: 0.0,
            accelerated: false,
            last_update_ms: None,
            pause_started_ms: None,
            redshift_enabled: false,
            redshift_gflops_enabled: false,
            chronoforge_effects: std::array::from_fn(|_| None),
            void_effects: std::array::from_fn(|_| None),
            shatter_mode: ShatterMode::Sequential,
            temporal_press_price_ratio: 1.1,
            cryochamber_limit: 0,
        }
    }
}
impl Time {
    pub(crate) fn is_valid(&self) -> bool {
        self.heat.is_finite()
            && self.heat >= 0.0
            && self
                .chronoforge_effects
                .iter()
                .chain(&self.void_effects)
                .flatten()
                .all(|effects| effects.values().all(|value| value.is_finite()))
            && self.temporal_press_price_ratio.is_finite()
            && (1.01..=1.1).contains(&self.temporal_press_price_ratio)
            && self.cryochamber_limit <= 2 * u64::from(u32::MAX)
    }
    pub fn cryochamber_limit(&self) -> u64 {
        self.cryochamber_limit
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TimeUpgrade {
    Chronoforge(ChronoforgeUpgrade),
    VoidSpace(VoidUpgrade),
}
impl TimeUpgrade {
    pub fn purchase(self) -> Purchase {
        match self {
            Self::Chronoforge(id) => Purchase::Chronoforge(id),
            Self::VoidSpace(id) => Purchase::VoidSpace(id),
        }
    }
    fn recalculate(self, game: &mut Game) {
        match self {
            Self::Chronoforge(id) => id.recalculate(game),
            Self::VoidSpace(id) => id.recalculate(game),
        }
    }
    fn set_active(self, game: &mut Game, active: i64) {
        match self {
            Self::Chronoforge(id) => {
                game.items.chronoforge[id as usize].active =
                    active.try_into().expect("chronoforge active count")
            }
            Self::VoidSpace(id) => game.items.void_space[id as usize].active = active,
        }
    }
    pub fn label(self) -> &'static str {
        &self.purchase().definition().label
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShatterPrice {
    #[serde(rename = "timeCrystal")]
    pub time_crystals: f64,
    pub void: f64,
}

pub trait TimeUpgradeBehavior: Copy {
    fn effects(self, game: &Game) -> Cow<'_, Effects>;
    fn recalculate(self, game: &mut Game);
    fn effect_contribution(self, game: &Game, effect: Effect) -> f64;
}
impl TimeUpgradeBehavior for ChronoforgeUpgrade {
    fn effects(self, game: &Game) -> Cow<'_, Effects> {
        Cow::Borrowed(
            game.time.chronoforge_effects[self as usize]
                .as_ref()
                .unwrap_or(&self.definition().effects),
        )
    }

    fn effect_contribution(self, game: &Game, effect: Effect) -> f64 {
        if !game.upgrade(Upgrade::Chronoforge) {
            return 0.0;
        }
        self.effects(game).get(&effect).copied().unwrap_or(0.0) * game.item_on(self) as f64
    }

    fn recalculate(self, game: &mut Game) {
        use Effect::*;
        let mut effects = self.effects(game).into_owned();
        match self {
            Self::BlastFurnace => {
                effects.insert(HeatMax, 100.0 + game.effect(HeatMaxExpansion));
            }
            Self::TimeBoiler => {
                let active = f64::from(game.item_on(self));
                effects.insert(HeatMaxExpansion, 10.0 * active);
                effects.insert(EnergyConsumption, active);
            }
            Self::ControlledDelay => {
                game.items.chronoforge[self as usize]
                    .automation
                    .get_or_insert(false);
            }
            Self::TemporalAccelerator => {
                let grouped = game.time.shatter_mode == ShatterMode::GroupedCycles;
                let enabled = *game.items.chronoforge[self as usize]
                    .automation
                    .get_or_insert(grouped);
                game.time.shatter_mode = if enabled {
                    ShatterMode::GroupedCycles
                } else {
                    ShatterMode::Sequential
                };
            }
            Self::TemporalImpedance => {
                effects.insert(
                    TimeImpedance,
                    (1000.0 * (1.0 + game.effect(TimeRatio))).round(),
                );
            }
            Self::TemporalPress => {
                let completions = game.items.challenges
                    [crate::content::Challenge::N1000Years as usize]
                    .completions;
                let state = &mut game.items.chronoforge[self as usize];
                if completions > 1
                    || game.items.transcendence[TranscendenceUpgrade::Blazar as usize].count > 2
                {
                    state.automation.get_or_insert(false);
                } else {
                    state.automation = None;
                }
                effects.insert(
                    ShatterYearBoost,
                    if state.automation == Some(true) {
                        25.0
                    } else {
                        5.0
                    },
                );
                game.time.temporal_press_price_ratio =
                    (1.1 - f64::from(completions) * 0.001).max(1.01);
            }
            Self::TemporalBattery | Self::RessourceRetrieval => return,
        }
        game.time.chronoforge_effects[self as usize] =
            (effects != self.definition().effects).then_some(effects);
    }
}
impl ChronoforgeUpgrade {
    pub fn price_ratio(self, game: &Game) -> f64 {
        if self == Self::TemporalPress {
            game.time.temporal_press_price_ratio
        } else {
            self.definition().price_ratio(0)
        }
    }
}

impl TimeUpgradeBehavior for VoidUpgrade {
    fn effects(self, game: &Game) -> Cow<'_, Effects> {
        Cow::Borrowed(
            game.time.void_effects[self as usize]
                .as_ref()
                .unwrap_or(&self.definition().effects),
        )
    }

    fn effect_contribution(self, game: &Game, effect: Effect) -> f64 {
        self.effects(game).get(&effect).copied().unwrap_or(0.0) * game.item_on(self) as f64
    }

    fn recalculate(self, game: &mut Game) {
        match self {
            Self::Cryochambers => {
                game.time.cryochamber_limit = u64::from(game.active(Building::Chronosphere))
                    .saturating_add(game.effect(Effect::CryochamberSupport).max(0.0) as u64);
                let state = &mut game.items.void_space[self as usize];
                state.active = state.count.min(game.time.cryochamber_limit as i64);
            }
            Self::UsedCryochambers => {
                if game.item_count(self) > 0 {
                    game.queue.sources.insert(QueueSource::VoidSpace);
                }
            }
            Self::Chronocontrol => {
                let mut effects = self.effects(game).into_owned();
                effects.insert(
                    Effect::TemporalParadoxDay,
                    1.0 + game.effect(Effect::TemporalParadoxDayBonus),
                );
                game.time.void_effects[self as usize] =
                    (effects != self.definition().effects).then_some(effects);
            }
            Self::VoidHoover | Self::VoidRift | Self::VoidResonator => {}
        }
    }
}

impl Game {
    pub fn shatter_time_crystals(
        &mut self,
        amount: u64,
        random: &mut impl FnMut() -> f64,
    ) -> Result<Outcome, ActionError> {
        if !self.upgrade(Upgrade::Chronoforge) || !self.resources[Resource::TimeCrystal].unlocked {
            return Err(ActionError::ItemLocked);
        }
        self.shatter_amount_check(amount)?;
        let cost = self.shatter_prices(amount);
        let prices = [
            Price {
                resource: Resource::TimeCrystal,
                amount: cost.time_crystals,
            },
            Price {
                resource: Resource::Void,
                amount: cost.void,
            },
        ];
        if !self.can_afford(&prices) {
            return Err(ActionError::InsufficientResources);
        }
        self.pay(&prices);
        let mut outcome = Outcome::default();
        if self.calendar.day < 0.0 && amount >= 500 {
            if !self.achievements.badges.contains(Badge::WhatYearIsIt) {
                self.add(Resource::Void, 3.0);
                self.award_badge(Badge::WhatYearIsIt);
            }
            if let Some(leader) = self.village.leader.kitten() {
                let _ = random();
                let color = crate::state::FurColor::ALL[(random() * 6.0).floor() as usize];
                if (random() * 100.0).floor() <= 0.0 {
                    let _ = random();
                }
                if let Some(kitten) = self
                    .village
                    .kittens
                    .iter_mut()
                    .find(|kitten| kitten.id == leader)
                {
                    kitten.fur_color = Some(color);
                }
            }
        }
        if self.item_count(Mission::OrbitalLaunch) == 0 {
            self.award_badge(Badge::Tardis);
        }
        let factor = if self.items.challenges[Challenge::N1000Years as usize].completions > 0 {
            5.0
        } else {
            10.0
        };
        let compressed = 1.0 - 1.0 / (1.0 + self.effect(Effect::HeatCompression));
        self.time.heat += amount as f64 * factor * (1.0 - compressed);
        self.items.chronoforge[ChronoforgeUpgrade::BlastFurnace as usize].heat +=
            amount as f64 * factor * compressed * (1.0 + self.effect(Effect::HeatEfficiency));
        outcome.housing_confirmation = self.shatter_years(amount, random, &mut outcome.messages);
        Ok(outcome)
    }

    pub fn shatter_using_heat(
        &mut self,
        amount: u64,
        random: &mut impl FnMut() -> f64,
    ) -> Result<Outcome, ActionError> {
        if !self.upgrade(Upgrade::Chronoforge) || !self.upgrade(Upgrade::TachyonModerator) {
            return Err(ActionError::ItemLocked);
        }
        self.shatter_amount_check(amount)?;
        let price = 100.0 * amount as f64;
        let furnace = &mut self.items.chronoforge[ChronoforgeUpgrade::BlastFurnace as usize];
        if furnace.heat < price {
            return Err(ActionError::InsufficientResources);
        }
        furnace.heat -= price;
        let mut outcome = Outcome::default();
        outcome.housing_confirmation = self.shatter_years(amount, random, &mut outcome.messages);
        Ok(outcome)
    }

    fn shatter_amount_check(&self, amount: u64) -> Result<(), ActionError> {
        if amount == 0 {
            return Err(ActionError::InvalidBuildingAmount);
        }
        if self.calendar.year.checked_add(amount).is_none() {
            return Err(ActionError::ItemLimit);
        }
        Ok(())
    }

    fn shatter_years(
        &mut self,
        amount: u64,
        random: &mut impl FnMut() -> f64,
        events: &mut Vec<String>,
    ) -> Option<HousingTarget> {
        let remaining = 400.0 - self.calendar.season.index() as f64 * 100.0 - self.calendar.day;
        self.calendar.day = 0.0;
        self.calendar.season = Season::Spring;
        if self.time.shatter_mode == ShatterMode::GroupedCycles && amount > 1 {
            self.shatter_grouped_cycles(amount, remaining, random, events);
        } else {
            let route_speed = if self.effect(Effect::RouteSpeed) == 0.0 {
                1.0
            } else {
                self.effect(Effect::RouteSpeed)
            };
            for year in 0..amount {
                let days = if year == 0 { remaining } else { 400.0 };
                for planet in &mut self.items.planets {
                    if planet.unlocked && !planet.reached {
                        planet.route_days = (planet.route_days - days * route_speed).max(0.0);
                    }
                }
                self.recover_shattered_resources(days * 10.0, None);
                if self.effect(Effect::VoidResonance) > 0.0 {
                    self.trigger_order_of_void(days * 10.0);
                }
                self.calendar.year += 1;
                self.calendar_new_year(random, events);
            }
        }
        self.calendar.time_offset_years += amount as f64 - 1.0 + remaining / 400.0;
        self.items.challenges[Challenge::N1000Years as usize].unlocked = true;
        if self.challenge_active(Challenge::N1000Years) && self.calendar.year >= 1000 {
            self.complete_challenge(Challenge::N1000Years, events);
        }
        self.apply_upgrades(&Some(crate::content::EffectUpdates(vec![
            crate::content::EffectUpdate::Buildings(vec![Building::Pasture]),
        ])));
        events.push(format!("Shattered {amount} years."));
        self.update_queue(random, events)
    }

    pub(crate) fn add_unlimited(&mut self, resource: Resource, amount: f64) -> f64 {
        let capacity = self.resources[resource].capacity.take();
        let added = self.add(resource, amount);
        self.resources[resource].capacity = capacity;
        added
    }

    fn recover_shattered_resources(&mut self, ticks: f64, apocalypse: Option<(u64, f64)>) {
        let recovery = self.effect(Effect::ShatterTCGain) * (1.0 + self.effect(Effect::RrRatio));
        if recovery <= 0.0 {
            return;
        }
        let limits =
            Resource::ALL.map(|id| self.amount(id).max(self.capacity(id).unwrap_or(f64::MAX)));
        let mut deltas = [0.0; Resource::ALL.len()];
        for resource in Resource::ALL {
            let rate = if resource.definition().flags.calculate_per_tick {
                self.net_rate(resource)
            } else {
                0.0
            };
            deltas[resource as usize] = self.add_unlimited(resource, rate * ticks * recovery);
        }
        if self.upgrade(Upgrade::ChronoEngineers) {
            self.craft_by_engineers(ticks * recovery);
        }
        for resource in Resource::ALL {
            if let Some((years, level)) = apocalypse
                && self.capacity(resource).is_none()
                && resource.definition().flags.ai_can_destroy
            {
                let modifier = -(level * 0.01).min(1.0);
                let old = self.amount(resource) - deltas[resource as usize];
                let delta = (deltas[resource as usize] / years as f64).max(0.0);
                let decrease =
                    -delta * (1.0 - modifier.powf(years as f64).abs()) / (1.0 - modifier).abs();
                self.add(
                    resource,
                    decrease - old * (1.0 - (1.0 + modifier).powf(years as f64)),
                );
            }

            self.resources[resource].amount = self.amount(resource).min(limits[resource as usize]);
        }
        self.pollution_fast_forward(ticks * recovery);
    }

    fn shatter_grouped_cycles(
        &mut self,
        amount: u64,
        first_days: f64,
        random: &mut impl FnMut() -> f64,
        events: &mut Vec<String>,
    ) {
        let start_year = self.calendar.year;
        let end_year = start_year + amount;
        let route_speed = if self.effect(Effect::RouteSpeed) == 0.0 {
            1.0
        } else {
            self.effect(Effect::RouteSpeed)
        };
        let total_days = first_days + (amount - 1) as f64 * 400.0;
        for planet in &mut self.items.planets {
            if planet.unlocked && !planet.reached {
                planet.route_days = (planet.route_days - total_days * route_speed).max(0.0);
            }
        }
        let mut cycle_years = [amount / 50 * 5; 10];
        let mut left = amount % 50;
        let start_cycle = self.calendar.cycle as usize;
        let current = left.min(5 - u64::from(self.calendar.cycle_year));
        cycle_years[start_cycle] += current;
        left -= current;
        for offset in 1..10 {
            let years = left.min(5);
            cycle_years[(start_cycle + offset) % 10] += years;
            left -= years;
        }
        let mut remaining_years = amount;
        let ai = self.buildings[Building::AiCore]
            .effects
            .as_ref()
            .and_then(|effects| effects.get(&Effect::AiLevel))
            .copied()
            .unwrap_or(0.0);
        let mut apocalypse = if ai > 14.0 && !self.policy(Policy::Transkittenism) {
            ai - 14.0
        } else {
            0.0
        };
        let mut first = first_days;
        for offset in 0..10 {
            let years = cycle_years[(start_cycle + offset) % 10];
            if years == 0 {
                continue;
            }
            let ticks = ((years - 1) as f64 * 400.0 + first) * 10.0;
            if years == 1 {
                apocalypse = 0.0;
            }
            self.recover_shattered_resources(
                ticks,
                (apocalypse > 0.0).then_some((years, apocalypse)),
            );
            if self.effect(Effect::VoidResonance) > 0.0 {
                self.trigger_order_of_void(ticks);
            }
            let step = remaining_years.min(5);
            self.calendar.year += step;
            self.calendar_new_years(step, false, random, events);
            remaining_years -= step;
            first = 400.0;
        }
        self.calendar.year += remaining_years;
        self.calendar_new_years(remaining_years, false, random, events);
        self.calendar_millennia(end_year / 1000 - start_year / 1000);
    }

    pub(crate) fn update_time_runtime(
        &mut self,
        random: &mut impl FnMut() -> f64,
        events: &mut Vec<String>,
    ) -> Option<HousingTarget> {
        if self.time.accelerated && self.amount(Resource::TemporalFlux) > 0.0 {
            self.add(Resource::TemporalFlux, -1.0);
        }
        if self.amount(Resource::TemporalFlux) == 0.0 {
            self.time.accelerated = false;
        }
        if self.time.heat > 0.0 {
            let transferred = self.effect(Effect::HeatPerTick).min(self.time.heat);
            let efficiency = 1.0 + self.effect(Effect::HeatEfficiency);
            self.items.chronoforge[ChronoforgeUpgrade::BlastFurnace as usize].heat +=
                transferred * efficiency;
            self.time.heat = (self.time.heat - transferred).max(0.0);
        }
        ChronoforgeUpgrade::BlastFurnace.recalculate(self);
        let furnace = &mut self.items.chronoforge[ChronoforgeUpgrade::BlastFurnace as usize];
        furnace.automation.get_or_insert(false);
        furnace.active = furnace.active.max(furnace.count);
        let delay =
            &mut self.items.chronoforge[ChronoforgeUpgrade::ControlledDelay as usize].delay_ticks;
        let waiting = *delay > 0;
        if waiting {
            *delay -= 1;
        }
        let mut housing = None;
        let furnace = self.items.chronoforge[ChronoforgeUpgrade::BlastFurnace as usize];
        if !waiting
            && furnace.active > 0
            && furnace.automation == Some(true)
            && furnace.heat >= 100.0
        {
            let limit = if self.time.shatter_mode == ShatterMode::GroupedCycles
                && self.items.chronoforge[ChronoforgeUpgrade::TemporalPress as usize].automation
                    == Some(true)
            {
                self.effect(Effect::ShatterYearBoost).max(5.0)
            } else {
                5.0
            };
            let amount = (furnace.heat / 100.0).floor().min(limit) as u64;
            if amount > 0 && self.shatter_amount_check(amount).is_ok() {
                self.items.chronoforge[ChronoforgeUpgrade::BlastFurnace as usize].heat -=
                    100.0 * amount as f64;
                self.items.chronoforge[ChronoforgeUpgrade::ControlledDelay as usize].delay_ticks =
                    u64::from(self.item_on(ChronoforgeUpgrade::ControlledDelay));
                housing = self.shatter_years(amount, random, events);
            }
        }
        ChronoforgeUpgrade::TimeBoiler.recalculate(self);
        housing
    }

    pub(crate) fn update_time_clock(
        &mut self,
        now_ms: u64,
        random: &mut impl FnMut() -> f64,
        events: &mut Vec<String>,
    ) -> Option<HousingTarget> {
        let Some(previous) = self.time.last_update_ms else {
            self.time.last_update_ms = Some(now_ms);
            return None;
        };
        if !self.time.redshift_enabled || now_ms <= previous {
            self.time.last_update_ms = Some(now_ms);
            return None;
        }
        let days = ((now_ms - previous) as f64 / 2000.0).round();
        if days < 3.0 {
            self.time.last_update_ms = Some(now_ms);
            return None;
        }
        let mut next = self.clone();
        let mut settled_events = Vec::new();
        match next.settle_redshift(days, random, &mut settled_events) {
            Ok(housing) => {
                next.time.last_update_ms = Some(now_ms);
                *self = next;
                events.extend(settled_events);
                housing
            }
            Err(crate::fast_forward::SettlementError::Stalled) => {
                events.push(
                    "Offline settlement stalled; state and timestamp are unchanged.".to_owned(),
                );
                None
            }
            Err(crate::fast_forward::SettlementError::InvalidState(error)) => {
                events.push(format!(
                    "Offline settlement rejected: {error} State and timestamp are unchanged."
                ));
                None
            }
        }
    }

    fn settle_redshift(
        &mut self,
        days: f64,
        random: &mut impl FnMut() -> f64,
        events: &mut Vec<String>,
    ) -> Result<Option<HousingTarget>, crate::fast_forward::SettlementError> {
        let maximum = if self.calendar.year >= 1000 || self.amount(Resource::Paragon) > 0.0 {
            16000.0
        } else {
            4000.0
        };
        let days = days.min(maximum);
        let mut remaining = days;
        let mut housing = None;
        while remaining > 0.0 {
            let Some(eta) = self.queue_eta_days() else {
                let request = self.apply_redshift(remaining, random, events)?;
                housing = housing.or(request);
                break;
            };
            let needed = (eta.max(1.0) / 400.0).ceil() * 400.0;
            let advance = needed.min(remaining);
            let request = self.apply_redshift(advance, random, events)?;
            housing = housing.or(request);
            remaining -= advance;
            let request = self.update_queue(random, events);
            housing = housing.or(request);
        }
        self.calendar_fast_forward(days, random, events);
        self.validate()
            .map_err(crate::fast_forward::SettlementError::InvalidState)?;
        events.push(format!("Redshifted {days:.0} days."));
        Ok(housing)
    }

    pub(crate) fn transfer_redshift_heat(
        &mut self,
        days: f64,
        random: &mut impl FnMut() -> f64,
        events: &mut Vec<String>,
    ) -> Option<HousingTarget> {
        if self.time.heat <= 0.0 {
            return None;
        }
        let transferred = self
            .time
            .heat
            .min(days * 10.0 * self.effect(Effect::HeatPerTick));
        self.time.heat -= transferred;
        self.items.chronoforge[ChronoforgeUpgrade::BlastFurnace as usize].heat +=
            transferred * (1.0 + self.effect(Effect::HeatEfficiency));
        let furnace = self.items.chronoforge[ChronoforgeUpgrade::BlastFurnace as usize];
        if furnace.active > 0 && furnace.automation == Some(true) && furnace.heat >= 100.0 {
            let amount = (furnace.heat / 100.0).floor() as u64;
            if amount > 0 && self.shatter_amount_check(amount).is_ok() {
                self.items.chronoforge[ChronoforgeUpgrade::BlastFurnace as usize].heat -=
                    100.0 * amount as f64;
                return self.shatter_years(amount, random, events);
            }
        }
        None
    }

    pub fn toggle_time_acceleration(&mut self) -> String {
        if self.amount(Resource::TemporalFlux) <= 0.0 {
            self.time.accelerated = false;
            self.resources[Resource::TemporalFlux].amount = 0.0;
        } else {
            self.time.accelerated = !self.time.accelerated;
        }
        if self.time.accelerated {
            "Time acceleration enabled."
        } else {
            "Time acceleration disabled."
        }
        .to_owned()
    }

    pub fn gain_temporal_flux(&mut self, elapsed_ms: u64) -> f64 {
        if elapsed_ms == 0 || !self.research.researched.contains(Tech::Calendar) {
            return 0.0;
        }
        self.refresh_rates();
        let capacity = self.effect(Effect::TemporalFluxMax).min(f64::MAX);
        self.resources[Resource::TemporalFlux].capacity = (capacity > 0.0).then_some(capacity);
        let ratio = ChronoforgeUpgrade::TemporalAccelerator
            .effects(self)
            .get(&Effect::TimeRatio)
            .copied()
            .unwrap_or(0.0);
        let energy =
            1.0 + f64::from(self.item_count(ChronoforgeUpgrade::TemporalAccelerator)) * ratio;
        let gained = (elapsed_ms as f64 / 60000.0 * (5.0 * energy)).round();
        self.add(Resource::TemporalFlux, gained)
    }

    pub fn resume_saved_time(&mut self, now_ms: u64) -> f64 {
        let previous = self.time.pause_started_ms.or(self.time.last_update_ms);
        let gained = previous.map_or(0.0, |previous| {
            self.gain_temporal_flux(now_ms.saturating_sub(previous))
        });
        if self.paused {
            self.time.pause_started_ms = Some(now_ms);
        }
        gained
    }

    pub fn toggle_pause_at(&mut self, now_ms: u64) {
        self.paused = !self.paused;
        if self.paused {
            self.time.pause_started_ms = Some(now_ms);
        } else if let Some(start) = self.time.pause_started_ms.take() {
            self.gain_temporal_flux(now_ms.saturating_sub(start));
        }
    }

    pub fn time_upgrade_prices(&self, upgrade: TimeUpgrade) -> Vec<Price> {
        self.time_upgrade_prices_at_count(upgrade, self.item_count(upgrade.purchase()))
    }

    pub(crate) fn time_upgrade_prices_at_count(
        &self,
        upgrade: TimeUpgrade,
        count: i64,
    ) -> Vec<Price> {
        let item = upgrade.purchase();
        let row = item.definition();
        let ratio = match upgrade {
            TimeUpgrade::Chronoforge(id) => id.price_ratio(self),
            TimeUpgrade::VoidSpace(_) => row.price_ratio(0),
        };
        let mut prices: Vec<_> = row
            .prices
            .iter()
            .map(|price| Price {
                resource: price.resource,
                amount: price.amount
                    * ratio.powf(count as f64)
                    * (1.0
                        - limited_dr(
                            self.resource_effect(price.resource, ResourceEffect::CostReduction),
                            1.0,
                        )),
            })
            .collect();
        if upgrade == TimeUpgrade::VoidSpace(VoidUpgrade::Cryochambers) {
            let burned = unlimited_dr(self.amount(Resource::BurnedParagon), 500.0);
            for price in &mut prices {
                if price.resource == Resource::Karma {
                    price.amount -= price.amount * limited_dr(0.01 * burned, 1.0);
                }
            }
        }
        prices
    }

    pub fn time_upgrade_available(&self, upgrade: TimeUpgrade) -> bool {
        let panel = match upgrade {
            TimeUpgrade::Chronoforge(_) => self.upgrade(Upgrade::Chronoforge),
            TimeUpgrade::VoidSpace(_) => {
                self.research.researched.contains(Tech::VoidSpace)
                    || self.item_count(VoidUpgrade::UsedCryochambers) > 0
            }
        };
        panel && self.item_unlocked(upgrade.purchase())
    }

    pub fn time_upgrade_togglable(&self, upgrade: TimeUpgrade) -> bool {
        upgrade
            .purchase()
            .definition()
            .flags
            .togglable
            .unwrap_or(false)
    }

    pub fn requires_time_housing_confirmation(&self, upgrade: TimeUpgrade) -> bool {
        !self.settings.skip_confirmations
            && self.iron_will
            && self.research.researched.contains(Tech::Archery)
            && upgrade == TimeUpgrade::VoidSpace(VoidUpgrade::Cryochambers)
    }

    pub fn time_upgrade_purchase_check(&self, upgrade: TimeUpgrade) -> Result<(), ActionError> {
        if !self.time_upgrade_available(upgrade) {
            return Err(ActionError::ItemLocked);
        }
        let item = upgrade.purchase();
        let limit = if upgrade == TimeUpgrade::VoidSpace(VoidUpgrade::Cryochambers) {
            self.time.cryochamber_limit() as f64
        } else {
            item.definition()
                .numbers
                .limit_build
                .unwrap_or(f64::INFINITY)
        };
        if self.item_count(item) as f64 >= limit {
            return Err(ActionError::ItemLimit);
        }
        if !self.can_afford(&self.time_upgrade_prices(upgrade)) {
            return Err(ActionError::InsufficientResources);
        }
        Ok(())
    }

    pub fn build_time_upgrade(
        &mut self,
        upgrade: TimeUpgrade,
        amount: BuildAmount,
    ) -> Result<String, ActionError> {
        if !self.time_upgrade_available(upgrade) {
            return Err(ActionError::ItemLocked);
        }
        let maximum = match amount {
            BuildAmount::Count(count) => count,
            BuildAmount::All if self.requires_time_housing_confirmation(upgrade) => 1,
            BuildAmount::All => 10000,
        };
        if maximum == 0 {
            return Err(ActionError::InvalidBuildingAmount);
        }
        let item = upgrade.purchase();
        let row = item.definition();
        let mut completed = 0;
        while completed < maximum {
            if let Err(error) = self.time_upgrade_purchase_check(upgrade) {
                if completed == 0 {
                    return Err(error);
                }
                break;
            }
            let prices = self.time_upgrade_prices(upgrade);
            let all_off = self.item_count(item) > 0 && self.item_on(item) == 0;
            if let Err(error) = item.record_purchase(&mut self.items) {
                if completed == 0 {
                    return Err(error);
                }
                break;
            }
            if self.time_upgrade_togglable(upgrade) && all_off {
                upgrade.set_active(self, self.item_on(item) - 1);
            }
            self.pay(&prices);
            completed += 1;
        }
        if row.flags.break_iron_will {
            self.leave_iron_will();
        }
        self.apply_unlocks(&row.unlocks);
        upgrade.recalculate(self);
        self.apply_upgrades(&row.upgrades);
        let target = match upgrade {
            TimeUpgrade::Chronoforge(id) => crate::undo::UndoTarget::Chronoforge(id),
            TimeUpgrade::VoidSpace(id) => crate::undo::UndoTarget::VoidSpace(id),
        };
        self.record_undo(crate::undo::UndoAction::RemoveBuilt {
            target,
            count: completed,
        });
        Ok(format!("Built {} x{completed}.", upgrade.label()))
    }

    pub fn toggle_time_upgrade(&mut self, upgrade: TimeUpgrade) -> Result<String, ActionError> {
        let active = if self.item_on(upgrade.purchase()) == 0 {
            self.item_count(upgrade.purchase())
        } else {
            0
        };
        self.set_time_upgrade_active(upgrade, active)
    }

    pub fn adjust_time_upgrade(
        &mut self,
        upgrade: TimeUpgrade,
        delta: i32,
    ) -> Result<String, ActionError> {
        if delta == 0 {
            return Err(ActionError::InvalidBuildingAmount);
        }
        let old = self.item_on(upgrade.purchase());
        let active = if delta > 0 {
            old.saturating_add(i64::from(delta.unsigned_abs()))
                .min(self.item_count(upgrade.purchase()))
        } else {
            old.saturating_sub(i64::from(delta.unsigned_abs())).max(0)
        };
        self.set_time_upgrade_active(upgrade, active)
    }

    fn set_time_upgrade_active(
        &mut self,
        upgrade: TimeUpgrade,
        active: i64,
    ) -> Result<String, ActionError> {
        if !self.time_upgrade_available(upgrade) {
            return Err(ActionError::ItemLocked);
        }
        if !self.time_upgrade_togglable(upgrade) {
            return Err(ActionError::NoProductionSwitch);
        }
        let count = self.item_count(upgrade.purchase());
        if count == 0 {
            return Err(ActionError::NoBuildingToToggle);
        }
        upgrade.set_active(self, active.min(count));
        if upgrade != TimeUpgrade::Chronoforge(ChronoforgeUpgrade::TimeBoiler) {
            upgrade.recalculate(self);
        }
        self.apply_upgrades(&upgrade.purchase().definition().upgrades);
        Ok(format!("Toggled {}.", upgrade.label()))
    }

    pub fn automate_time_upgrade(
        &mut self,
        upgrade: ChronoforgeUpgrade,
    ) -> Result<String, ActionError> {
        if !self.time_upgrade_available(TimeUpgrade::Chronoforge(upgrade)) {
            return Err(ActionError::ItemLocked);
        }
        let automation = &mut self.items.chronoforge[upgrade as usize].automation;
        let enabled = automation.as_mut().ok_or(ActionError::NoAutomation)?;
        *enabled = !*enabled;
        self.apply_upgrades(&Some(crate::content::EffectUpdates(vec![
            crate::content::EffectUpdate::Chronoforge(vec![upgrade]),
        ])));
        Ok(format!("Toggled {} automation.", upgrade.label()))
    }

    pub fn fix_cryochamber_prices(&self) -> [Price; 3] {
        [
            (Resource::TemporalFlux, 3000.0),
            (Resource::TimeCrystal, 100.0),
            (Resource::Void, 500.0),
        ]
        .map(|(resource, amount)| Price { resource, amount })
    }

    pub fn fix_cryochambers(&mut self, amount: BuildAmount) -> Result<String, ActionError> {
        if !self.upgrade(Upgrade::Chronoforge)
            || self.item_count(VoidUpgrade::UsedCryochambers) <= 0
        {
            return Err(ActionError::ItemLocked);
        }
        let maximum = match amount {
            BuildAmount::Count(count) => count,
            BuildAmount::All => 1000,
        };
        if maximum == 0 {
            return Err(ActionError::InvalidBuildingAmount);
        }
        let mut fixed = 0;
        while fixed < maximum && self.item_count(VoidUpgrade::UsedCryochambers) > 0 {
            let prices = self.fix_cryochamber_prices();
            if !self.can_afford(&prices) {
                if fixed == 0 {
                    return Err(ActionError::InsufficientResources);
                }
                break;
            }
            let used = self.items.void_space[VoidUpgrade::UsedCryochambers as usize];
            let cryo = self.items.void_space[VoidUpgrade::Cryochambers as usize];
            if cryo.count == i64::MAX || cryo.active == i64::MAX || used.active == 0 {
                if fixed == 0 {
                    return Err(ActionError::ItemLimit);
                }
                break;
            }
            self.pay(&prices);
            let used = &mut self.items.void_space[VoidUpgrade::UsedCryochambers as usize];
            used.count -= 1;
            used.active -= 1;
            if used.active == 0 {
                used.unlocked = false;
            }
            let cryo = &mut self.items.void_space[VoidUpgrade::Cryochambers as usize];
            cryo.count += 1;
            cryo.active += 1;
            fixed += 1;
        }
        VoidUpgrade::Cryochambers.recalculate(self);
        self.record_undo(crate::undo::UndoAction::FixCryochambers { count: fixed });
        Ok(format!("Fixed {fixed} cryochambers."))
    }

    pub fn shatter_prices(&self, amount: u64) -> ShatterPrice {
        let amount = amount as f64;
        let heat_max = self.effect(Effect::HeatMax);
        let heat_per_shatter = if self.items.challenges
            [crate::content::Challenge::N1000Years as usize]
            .completions
            > 0
        {
            5.0
        } else {
            10.0
        };
        let heat = self.time.heat;
        let before_heat = ((heat_max - heat) / heat_per_shatter)
            .ceil()
            .clamp(0.0, amount);
        let after_heat = amount - before_heat;
        let dark_years = self.calendar.dark_future_years() - self.effect(Effect::TimeImpedance);
        let before_dark = (-dark_years).clamp(0.0, amount);
        let after_dark = amount - before_dark;
        let constant = before_dark.min(before_heat);
        let linear_heat = (before_dark - constant).max(0.0);
        let linear_dark = (before_heat - constant).max(0.0);
        let quadratic = after_dark.min(after_heat);
        let slope_heat = 0.01 * heat_per_shatter;
        let slope_dark = 0.00001;
        let intercept_heat = 1.0 + (heat + heat_per_shatter * before_heat - heat_max) * 0.01;
        let intercept_dark = 1.0 + (dark_years + before_dark) * slope_dark;
        let heat_total =
            slope_heat * linear_heat * (linear_heat - 1.0) / 2.0 + intercept_heat * linear_heat;
        let dark_total =
            slope_dark * linear_dark * (linear_dark - 1.0) / 2.0 + intercept_dark * linear_dark;
        let intercept_heat =
            1.0 + (heat + heat_per_shatter * (amount - quadratic) - heat_max) * 0.01;
        let intercept_dark = 1.0 + (dark_years + amount - quadratic) * slope_dark;
        let a = slope_heat * slope_dark;
        let b = slope_heat * intercept_dark + slope_dark * intercept_heat;
        let c = intercept_heat * intercept_dark;
        let product = quadratic * (quadratic - 1.0);
        let total = constant
            + heat_total
            + dark_total
            + a * product * (2.0 * quadratic - 1.0) / 6.0
            + b * product / 2.0
            + c * quadratic;
        ShatterPrice {
            time_crystals: total
                * (1.0
                    + self.effect(Effect::ShatterCostReduction)
                    + self.effect(Effect::ShatterCostIncreaseChallenge)),
            void: (self.effect(Effect::ShatterVoidCost) * total * 1000.0).round() / 1000.0,
        }
    }
}
