use crate::content::{Challenge, Effect, Perk, Upgrade};
use crate::{Building, Game, Resource, Tech};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Season {
    #[default]
    Spring,
    Summer,
    Autumn,
    Winter,
}

impl Season {
    pub const fn index(self) -> usize {
        self as usize
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Spring => "Spring",
            Self::Summer => "Summer",
            Self::Autumn => "Autumn",
            Self::Winter => "Winter",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Weather {
    Warm,
    Cold,
}

#[derive(Clone, Copy)]
enum YearChange {
    Single,
    Grouped { settle_millennia: bool },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Calendar {
    pub crypto_price: f64,
    pub cycle: crate::space::Cycle,
    pub time_offset_years: f64,
    pub year: u64,
    pub cycle_year: u8,
    pub festival_days: u64,
    pub season: Season,
    pub day: f64,
    pub weather: Option<Weather>,
}
impl Default for Calendar {
    fn default() -> Self {
        Self {
            crypto_price: 1000.0,
            cycle: Default::default(),
            time_offset_years: 0.0,
            year: 0,
            cycle_year: 0,
            festival_days: 0,
            season: Default::default(),
            day: 0.0,
            weather: None,
        }
    }
}

impl Calendar {
    pub fn dark_future_years(&self) -> f64 {
        self.year as f64 - 40000.0
    }
}

impl Game {
    pub fn current_season(&self) -> Season {
        if self.challenge_active(Challenge::WinterIsComing) {
            Season::Winter
        } else {
            self.calendar.season
        }
    }

    pub(crate) fn catnip_weather_modifier(&self) -> f64 {
        let season = self.current_season();
        if season == Season::Winter
            && self.calendar.weather == Some(Weather::Cold)
            && self.policy(crate::content::Policy::Communism)
        {
            return 0.0;
        }
        let mut modifier = match season {
            Season::Spring => 1.5,
            Season::Summer | Season::Autumn => 1.0,
            Season::Winter => 0.25,
        } + match self.calendar.weather {
            Some(Weather::Warm) => 0.15,
            Some(Weather::Cold) => -0.15,
            None => 0.0,
        };
        if self.items.challenges[Challenge::WinterIsComing as usize].completions > 0
            && self.calendar.weather == Some(Weather::Cold)
        {
            modifier *= 1.0 + self.effect(Effect::ColdHarshness);
        }
        if season == Season::Spring {
            modifier *= 1.0 + self.effect(Effect::SpringCatnipRatio);
        }
        modifier
    }

    pub(crate) fn advance_calendar(
        &mut self,
        random: &mut impl FnMut() -> f64,
        events: &mut Vec<String>,
    ) {
        if self.observe_remaining > 0 {
            self.observe_remaining -= 1;
            if self.observe_remaining == 0
                && (random() * 100.0).floor() <= self.auto_observe_chance() * 100.0
            {
                events.push(self.finish_observation(random));
            }
        }
        let previous_day = self.calendar.day.floor();
        let acceleration = if self.time.accelerated { 0.5 } else { 0.0 };
        self.calendar.day =
            ((self.calendar.day + (1.0 + acceleration) / 10.0) * 100.0).round() / 100.0;
        if self.calendar.day < 0.0 {
            self.calendar.time_offset_years -= 1.0 / (1.0 + acceleration) / 4000.0;
        } else {
            self.calendar.time_offset_years += acceleration / 4000.0;
        }
        if self.calendar.day.floor() == previous_day {
            return;
        }
        if self.calendar.festival_days > 0 {
            self.calendar.festival_days -= 1;
            if self.effect(crate::content::Effect::FestivalLuxuryConsumptionRatio) != 0.0
                && [
                    crate::Resource::Furs,
                    crate::Resource::Ivory,
                    crate::Resource::Spice,
                ]
                .into_iter()
                .any(|resource| self.amount(resource) == 0.0)
            {
                self.calendar.festival_days = 0;
                events.push("The festival ended due to a luxury shortage.".to_owned());
            }
        }
        let new_season = self.calendar.day >= 100.0;
        if new_season {
            self.calendar.day = ((self.calendar.day - 100.0) * 100.0).round() / 100.0;
            if random() < self.effect(Effect::TemporalParadoxChance) {
                self.calendar.day = -10.0 - self.effect(Effect::TemporalParadoxDay);
            }
            self.calendar.season = match self.calendar.season {
                Season::Spring => Season::Summer,
                Season::Summer => Season::Autumn,
                Season::Autumn => Season::Winter,
                Season::Winter => {
                    if !self.challenge_active(Challenge::N1000Years) || self.calendar.year < 500 {
                        self.calendar.year = self.calendar.year.saturating_add(1);
                    }
                    Season::Spring
                }
            };
        }
        if self.calendar.day < 0.0 {
            let void = (random() * (4.0 + self.effect(Effect::TemporalParadoxVoid))).floor() - 1.0;
            self.add(Resource::Void, void);
        } else {
            self.apply_resource_flow(Resource::Relic, self.effect(Effect::RelicPerDay));
        }
        self.religion_new_day(events);
        if (self.active(Building::Library) > 0
            || self.research.researched.contains(Tech::Astronomy))
            && (random() * 10000.0).floor() < self.astronomical_chance() * 10000.0
        {
            if self.observe_remaining > 0
                && (random() * 100.0).floor() <= self.auto_observe_chance() * 100.0
            {
                let _ = self.finish_observation(random);
            }
            self.observe_remaining = 0;
            if !self.challenge_active(Challenge::BlackSky) {
                if self.upgrade(Upgrade::Seti) {
                    let _ = self.finish_observation(random);
                } else {
                    self.observe_remaining = if self.iron_will { 600 } else { 300 };
                    events.push("An astronomical event! Press o to observe.".to_owned());
                }
            }
        }
        self.daily_resource_events(random);
        self.enforce_unicorn_storage(events);
        self.diplomacy_new_day(events);
        self.adjust_crypto_price(random, events);
        self.apply_upgrades(&Some(crate::content::EffectUpdates(vec![
            crate::content::EffectUpdate::Policies(vec![crate::content::Policy::Authocracy]),
        ])));
        if new_season {
            if self.calendar.season == Season::Autumn
                && self.upgrade(crate::content::Upgrade::AdvancedAutomation)
            {
                self.buildings[Building::Steamworks].jammed = false;
            }
            self.calendar.weather = if self.calendar.year > 3 {
                let extra_cold = 1000.0 * self.effect(Effect::ColdChance);
                let warm = (175.0 - extra_cold).max(0.0);
                let cold = if self.current_season() == Season::Winter
                    && self.items.challenges[Challenge::WinterIsComing as usize].completions > 0
                    && !self.challenge_active(Challenge::WinterIsComing)
                {
                    0.0
                } else {
                    175.0 + extra_cold
                };
                let draw = (random() * 1000.0).floor();
                if draw < warm {
                    Some(Weather::Warm)
                } else if draw < warm + cold {
                    Some(Weather::Cold)
                } else {
                    None
                }
            } else {
                None
            };
            events.push(format!(
                "Year {}, {}.",
                self.calendar.year,
                self.calendar.season.name()
            ));
            self.apply_upgrades(&Some(crate::content::EffectUpdates(vec![
                crate::content::EffectUpdate::Buildings(vec![Building::Pasture]),
            ])));
        }
        if new_season && self.calendar.season == Season::Spring {
            self.calendar_new_year(random, events);
        }
    }

    fn adjust_crypto_price(&mut self, random: &mut impl FnMut() -> f64, events: &mut Vec<String>) {
        if self.research.researched.contains(Tech::Antimatter) {
            let direction = 1.0 - (random() * 10.0).floor() % 3.0;
            self.calendar.crypto_price +=
                self.calendar.crypto_price * direction * random() / 40000.0;
            if self.calendar.crypto_price > 1100.0 {
                self.calendar.crypto_price *= 0.7 + 0.1 * random();
                if self.market.mode == crate::market::BlackcoinPriceMode::Simulated {
                    events.push("The Blackcoin market corrected.".to_owned());
                }
            }
        }
    }

    pub(crate) fn calendar_fast_forward(
        &mut self,
        days: f64,
        random: &mut impl FnMut() -> f64,
        events: &mut Vec<String>,
    ) -> u64 {
        use crate::content::{EffectUpdate, EffectUpdates, ZigguratUpgrade};
        let chance = (if self.perk(Perk::Chronomancy) {
            1.1
        } else {
            1.0
        }) * (1.0 + self.effect(Effect::TimeRatio) * 0.25);
        let unicorn_chance = (if self.perk(Perk::Unicornmancy) {
            1.1
        } else {
            1.0
        }) * (1.0 + self.effect(Effect::TimeRatio) * 0.25);
        let mut total = 0.0;
        if (self.active(Building::Library) > 0
            || self.research.researched.contains(Tech::Astronomy))
            && !self.challenge_active(Challenge::BlackSky)
        {
            let count = (days * self.astronomical_chance() * self.auto_observe_chance()).round();
            if count != 0.0 && self.research.researched.contains(Tech::Astronomy) {
                self.add(Resource::Starchart, count);
            }
            let celestial = if self.upgrade(Upgrade::CelestialMechanics) {
                if self.iron_will { 1.6 } else { 1.2 }
            } else {
                1.0
            };
            self.add(
                Resource::Science,
                count * 25.0 * celestial * (1.0 + self.effect(Effect::ScienceRatio)),
            );
            total += count;
        }
        if self.research.researched.contains(Tech::Mining) {
            let count = (days * (10.0 * chance + if self.iron_will { 40.0 } else { 0.0 })
                / 10000.0)
                .round();
            let mut minerals = 50.0 + 25.0 * self.effect(Effect::MineralsRatio);
            if self.iron_will {
                minerals *= 1.1;
                minerals *= 1.0 + self.effect(Effect::MineralsPolicyRatio) / 3.0;
            }
            minerals *= 1.0 + self.effect(Effect::AcademyMeteorBonus);
            self.add(Resource::Minerals, count * minerals);
            if self.upgrade(Upgrade::CelestialMechanics) {
                self.add(
                    Resource::Science,
                    count * 15.0 * (1.0 + self.effect(Effect::ScienceRatio)),
                );
            }
            if self.upgrade(Upgrade::Prospecting) {
                self.add(Resource::Iron, count * 5.0);
            }
            total += count;
        }
        if self.iron_will {
            if self.amount(Resource::Unicorns) < 2.0
                && self.research.researched.contains(Tech::Archery)
            {
                let count = (days * 17.0 * unicorn_chance / 100000.0).round();
                self.add(Resource::Unicorns, count);
                total += count;
            }
            if self.amount(Resource::Zebras) > 0.0
                && self
                    .capacity(Resource::Zebras)
                    .is_some_and(|cap| self.amount(Resource::Zebras) < cap)
            {
                let count = (days * 500.0 / 100000.0).round();
                self.add(Resource::Zebras, count);
                total += count;
            }
        }
        if self.challenge_active(Challenge::Pacifism)
            && self.amount(Resource::Unicorns) < 2.0
            && self.research.researched.contains(Tech::Animal)
        {
            let count = (days * 17.0 * unicorn_chance / 100000.0).round();
            self.add(Resource::Unicorns, count);
            total += count;
        }
        let rifts = (days * self.effect(Effect::RiftChance) * unicorn_chance).round();
        self.add(Resource::Unicorns, rifts * 500.0);
        total += rifts;
        let alicorns = (days
            * self.effect(Effect::AlicornChance)
            * (1.0 + crate::math::limited_dr(self.effect(Effect::AlicornPerTickRatio), 1.2)))
        .round();
        if alicorns >= 1.0 {
            self.add(Resource::Alicorn, alicorns);
            self.apply_upgrades(&Some(EffectUpdates(vec![EffectUpdate::Ziggurat(vec![
                ZigguratUpgrade::SkyPalace,
                ZigguratUpgrade::UnicornUtopia,
                ZigguratUpgrade::Sunspire,
            ])])));
        }
        total += alicorns;
        let ivory_meteors =
            (days * self.effect(Effect::IvoryMeteorChance) * unicorn_chance).round();
        if ivory_meteors != 0.0 {
            let ivory =
                250.0 + (random() * 1500.0).floor() * (1.0 + self.effect(Effect::IvoryMeteorRatio));
            self.add(Resource::Ivory, ivory * ivory_meteors);
        }
        total += ivory_meteors;
        let mut years = (days / 400.0).floor().max(0.0) as u64;
        self.add(
            Resource::Antimatter,
            self.resource_per_year(Resource::Antimatter) * years as f64,
        );
        self.update_space_beacons();
        self.refresh_rates();
        self.apply_resource_flow(Resource::Relic, self.effect(Effect::RelicPerDay) * days);
        let paradox_chance = self.effect(Effect::TemporalParadoxChance);
        if paradox_chance > 0.0 {
            let paradox_days = 10.0 + self.effect(Effect::TemporalParadoxDay);
            let fraction = paradox_days / (paradox_days + 100.0 * (1.0 / paradox_chance).max(1.0));
            let average_void = (self.effect(Effect::TemporalParadoxVoid) + 1.0) / 2.0;
            self.add(Resource::Void, (average_void * days * fraction).floor());
        }
        if self.research.researched.contains(Tech::Antimatter) {
            let trials = days - 1.0;
            let mean = trials * 1.249_927_083_463_528e-6;
            let deviation = (trials * 1.442_706_250_444_877_7e-10).sqrt();
            let lower = trials * crate::math::log1p(-1.0 / 40000.0);
            let upper = trials * crate::math::log1p(1.0 / 40000.0);
            let log_increase = if trials < 100.0
                || mean - 5.0 * deviation < lower
                || mean + 5.0 * deviation > upper
            {
                let mut result = 0.0;
                let mut remaining = trials;
                while remaining > 0.0 {
                    let y = random();
                    result += if y < 0.3 {
                        crate::math::log1p((y - 0.3) / (0.3 * 40000.0))
                    } else if y < 0.6 {
                        0.0
                    } else {
                        crate::math::log1p((y - 0.6) / (0.4 * 40000.0))
                    };
                    remaining -= 1.0;
                }
                result
            } else {
                loop {
                    let value = deviation * crate::math::gaussian(random) + mean;
                    if (lower..=upper).contains(&value) {
                        break value;
                    }
                }
            };
            self.calendar.crypto_price *= log_increase.exp();
            self.adjust_crypto_price(random, events);
        }
        if self.challenge_active(Challenge::N1000Years) {
            years = years.min(500_u64.saturating_sub(self.calendar.year));
        }
        let old_year = self.calendar.year;
        let next_year = old_year.saturating_add(years);
        self.calendar_millennia(next_year / 1000 - old_year / 1000);
        self.calendar.year = next_year;
        self.statistics.lifetime.years += years as f64;
        let periods = next_year / 2 - old_year / 2;
        if periods > 0 {
            self.alicornmancy_years(periods, events);
        }
        total.max(0.0) as u64
    }

    pub(crate) fn calendar_new_year(
        &mut self,
        random: &mut impl FnMut() -> f64,
        events: &mut Vec<String>,
    ) {
        self.process_new_years(1, YearChange::Single, random, events);
    }

    pub(crate) fn calendar_new_years(
        &mut self,
        years: u64,
        settle_millennia: bool,
        random: &mut impl FnMut() -> f64,
        events: &mut Vec<String>,
    ) {
        self.process_new_years(
            years,
            YearChange::Grouped { settle_millennia },
            random,
            events,
        );
    }

    pub(crate) fn calendar_millennia(&mut self, millennia: u64) {
        self.add(Resource::Paragon, millennia as f64);
        self.statistics.lifetime.paragon += millennia as f64;
        self.millennium_prestige(millennia);
    }

    fn process_new_years(
        &mut self,
        years: u64,
        change: YearChange,
        random: &mut impl FnMut() -> f64,
        events: &mut Vec<String>,
    ) {
        use crate::content::{
            ChronoforgeUpgrade, EffectUpdate, EffectUpdates, Policy, SpaceBuilding,
        };
        self.statistics.lifetime.years =
            (self.statistics.lifetime.years + years as f64).max(self.calendar.year as f64);
        if self.calendar.dark_future_years() >= 0.0 {
            self.items.chronoforge[ChronoforgeUpgrade::TemporalImpedance as usize].unlocked = true;
        }
        self.buildings[Building::Steamworks].jammed = false;
        let millennia = match change {
            YearChange::Single => self.calendar.year.is_multiple_of(1000).then_some(1),
            YearChange::Grouped {
                settle_millennia: true,
            } => Some(self.calendar.year / 1000 - self.calendar.year.saturating_sub(years) / 1000),
            YearChange::Grouped {
                settle_millennia: false,
            } => None,
        };
        if let Some(millennia) = millennia {
            self.calendar_millennia(millennia);
        }
        self.religious_visitors_new_years(years, random, events);
        let cycle_years = u64::from(self.calendar.cycle_year) + years % 5;
        let cycles = years / 5 + cycle_years / 5;
        self.calendar.cycle_year = (cycle_years % 5) as u8;
        self.calendar.cycle =
            crate::space::Cycle::ALL[(self.calendar.cycle as usize + (cycles % 10) as usize) % 10];
        self.apply_upgrades(&Some(EffectUpdates(vec![EffectUpdate::SpaceBuildings(
            SpaceBuilding::ALL.to_vec(),
        )])));
        self.space_new_year(years);
        let ai = Building::AiCore
            .effects(self)
            .get(&Effect::AiLevel)
            .copied()
            .unwrap_or(0.0);
        if ai > 14.0 && !self.policy(Policy::Transkittenism) {
            let loss = match change {
                YearChange::Single => 0.01 * (ai - 14.0),
                YearChange::Grouped { .. } if self.effect(Effect::ShatterTCGain) == 0.0 => {
                    1.0 - (1.0 - 0.01 * (ai - 14.0)).powf(years as f64)
                }
                YearChange::Grouped { .. } => 0.0,
            };
            for resource in Resource::ALL {
                if resource.definition().flags.ai_can_destroy {
                    self.add(resource, -self.amount(resource) * loss);
                }
            }
            if matches!(change, YearChange::Single) {
                events.push(format!("AI apocalypse level {:.0}.", ai - 14.0));
            }
        }
        if matches!(change, YearChange::Single) {
            self.alicornmancy_new_year(events);
        }
        self.apply_upgrades(&Some(EffectUpdates(vec![EffectUpdate::Policies(vec![
            Policy::Authocracy,
            Policy::DragonRelationsAstrologers,
            Policy::LizardRelationsEcologists,
        ])])));
    }
    pub(crate) fn astronomical_chance(&self) -> f64 {
        (0.0025 + self.effect(Effect::StarEventChance))
            * (if self.perk(Perk::Chronomancy) {
                1.1
            } else {
                1.0
            })
            * (1.0 + self.effect(Effect::TimeRatio) * 0.25)
            * if self.perk(Perk::Astromancy) {
                2.0
            } else {
                1.0
            }
    }
    fn auto_observe_chance(&self) -> f64 {
        if self.upgrade(Upgrade::Seti) {
            return 1.0;
        }
        (self.effect(Effect::StarAutoSuccessChance)
            * if self.perk(Perk::Astromancy) {
                2.0
            } else {
                1.0
            })
        .max(if self.iron_will { 0.25 } else { 0.0 })
        .min(1.0)
    }
    fn daily_resource_events(&mut self, random: &mut impl FnMut() -> f64) {
        let time = 1.0 + self.effect(Effect::TimeRatio) * 0.25;
        let chance = (if self.perk(Perk::Chronomancy) {
            1.1
        } else {
            1.0
        }) * time;
        let unicorn_chance = (if self.perk(Perk::Unicornmancy) {
            1.1
        } else {
            1.0
        }) * time;
        if (random() * 10000.0).floor() < 10.0 * chance + if self.iron_will { 40.0 } else { 0.0 }
            && self.research.researched.contains(Tech::Mining)
        {
            let mut minerals = 50.0 + 25.0 * self.effect(Effect::MineralsRatio);
            let academy = 1.0 + self.effect(Effect::AcademyMeteorBonus);
            if self.iron_will {
                minerals *= 1.1;
                minerals *= 1.0 + self.effect(Effect::MineralsPolicyRatio) / 3.0;
            }
            self.add(Resource::Minerals, minerals * academy);
            if self.upgrade(Upgrade::CelestialMechanics) {
                self.add(
                    Resource::Science,
                    15.0 * (1.0 + self.effect(Effect::ScienceRatio)) * academy,
                );
            }
            if self.upgrade(Upgrade::Prospecting) {
                self.add(Resource::Iron, 5.0);
            }
        }
        if self.challenge_active(Challenge::Pacifism)
            && (random() * 100000.0).floor() <= 17.0 * unicorn_chance
            && self.amount(Resource::Unicorns) < 2.0
            && self.research.researched.contains(Tech::Animal)
        {
            self.add(Resource::Unicorns, 1.0);
        }
        if self.iron_will {
            if (random() * 100000.0).floor() <= 17.0 * unicorn_chance
                && self.amount(Resource::Unicorns) < 2.0
                && self.research.researched.contains(Tech::Archery)
            {
                self.add(Resource::Unicorns, 1.0);
            }
            if self.amount(Resource::Zebras) == 0.0
                && self.research.researched.contains(Tech::Archery)
            {
                self.add(Resource::Zebras, 1.0);
            } else if self.amount(Resource::Zebras) > 0.0
                && self
                    .capacity(Resource::Zebras)
                    .is_some_and(|cap| self.amount(Resource::Zebras) < cap)
            {
                let festival = if self.item_researched(crate::content::ZebraUpgrade::DarkBrew)
                    && self.calendar.festival_days > 0
                {
                    2.0 + self.effect(Effect::FestivalArrivalRatio)
                } else {
                    1.0
                };
                if (random() * 100000.0).floor() <= 500.0 * festival {
                    self.add(Resource::Zebras, 1.0);
                }
            }
        } else {
            let retained = if self.perk(Perk::ZebraCovenant) {
                0.5
            } else if self.perk(Perk::ZebraDiplomacy) {
                0.1
            } else {
                0.0
            };
            let threshold = (retained * self.capacity(Resource::Zebras).unwrap_or(0.0)).floor();
            if self.amount(Resource::Zebras) > threshold {
                self.resources[Resource::Zebras].amount = threshold;
            }
        }
        if (random() * 10000.0).floor() < self.effect(Effect::RiftChance) * 10000.0 * unicorn_chance
        {
            self.add(
                Resource::Unicorns,
                500.0 * (1.0 + self.effect(Effect::UnicornsRatioReligion) * 0.1),
            );
        }
        if (random() * 100000.0).floor()
            < self.effect(Effect::AlicornChance)
                * 100000.0
                * (1.0 + crate::math::limited_dr(self.effect(Effect::AlicornPerTickRatio), 1.2))
        {
            self.add(Resource::Alicorn, 1.0);
            self.apply_upgrades(&Some(crate::content::EffectUpdates(vec![
                crate::content::EffectUpdate::Ziggurat(vec![
                    crate::content::ZigguratUpgrade::SkyPalace,
                    crate::content::ZigguratUpgrade::UnicornUtopia,
                    crate::content::ZigguratUpgrade::Sunspire,
                ]),
            ])));
        }
        if (random() * 10000.0).floor()
            < self.effect(Effect::IvoryMeteorChance) * 10000.0 * unicorn_chance
        {
            self.add(
                Resource::Ivory,
                250.0 + (random() * 1500.0).floor() * (1.0 + self.effect(Effect::IvoryMeteorRatio)),
            );
        }
    }
}
