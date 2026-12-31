use crate::content::{
    Challenge, Effect, Mission, Perk, Planet, Price, ResourceEffect, SpaceBuilding, Upgrade,
};
use crate::math::{limited_dr, unlimited_dr};
use crate::queue::QueueSource;
use crate::state::Effects;
use crate::{
    ActionError, BuildAmount, Building, Game, Resource, ResourceBehavior, SaleAmount, Tech,
};
use serde::{Deserialize, Serialize};
use std::borrow::Cow;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MissionStatus {
    #[default]
    Unlaunched,
    Travelling,
    Complete,
}
impl Mission {
    pub fn destination(self) -> Option<Planet> {
        self.definition().unlocks.planets.first().copied()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HashThreshold {
    Finite(f64),
    Overflow,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Hashing {
    pub accumulated: f64,
    pub level: u32,
    pub next_threshold: Option<HashThreshold>,
    pub progress: f64,
}
impl Hashing {
    fn is_valid(&self) -> bool {
        self.accumulated.is_finite()
            && self.accumulated >= 0.0
            && self.progress.is_finite()
            && self.progress >= 0.0
            && self.next_threshold.is_none_or(|next| match next {
                HashThreshold::Finite(value) => value.is_finite() && value > 0.0,
                HashThreshold::Overflow => true,
            })
    }
    fn effect(&self, effect: Effect) -> f64 {
        match effect {
            Effect::Hashrate => self.accumulated,
            Effect::HashRateLevel => f64::from(self.level),
            Effect::NextHashLevelAt => match self.next_threshold {
                Some(HashThreshold::Finite(value)) => value,
                _ => 0.0,
            },
            Effect::HrProgress => self.progress,
            _ => 0.0,
        }
    }
}
const HASH_EFFECTS: [Effect; 4] = [
    Effect::Hashrate,
    Effect::HashRateLevel,
    Effect::NextHashLevelAt,
    Effect::HrProgress,
];
const HASH_DIFFICULTY: f64 = 1000.0;
const HASH_LEVEL_RATIO: f64 = 1.6;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Cycle {
    #[default]
    Charon,
    Umbra,
    Yarn,
    Helios,
    Cath,
    Redmoon,
    Dune,
    Piscine,
    Terminus,
    Kairo,
}
impl Cycle {
    pub const ALL: [Self; 10] = [
        Self::Charon,
        Self::Umbra,
        Self::Yarn,
        Self::Helios,
        Self::Cath,
        Self::Redmoon,
        Self::Dune,
        Self::Piscine,
        Self::Terminus,
        Self::Kairo,
    ];
    pub fn next(self) -> Self {
        Self::ALL[(self as usize + 1) % Self::ALL.len()]
    }

    fn building_multiplier(self, building: SpaceBuilding, effect: Effect) -> f64 {
        use Effect::*;
        use SpaceBuilding::*;
        match (self, building, effect) {
            (Self::Charon, MoonOutpost, UnobtainiumPerTickSpace) => 0.9,
            (Self::Charon, Entangler, GflopsConsumption) => 2.0,
            (Self::Umbra, Hydrofracturer, OilPerTickAutoprodSpace)
            | (Self::Dune, HrHarvester, EnergyProduction)
            | (Self::Kairo, SpaceStation, ScienceRatio)
            | (Self::Kairo, Sattelite, ObservatoryRatio | StarchartPerTickBaseSpace) => 0.75,
            (Self::Umbra, PlanetCracker, UraniumPerTickSpace) => 0.9,
            (Self::Umbra, HrHarvester, EnergyProduction)
            | (Self::Helios, Sunlifter, EnergyProduction)
            | (Self::Cath, SpaceStation, ScienceRatio)
            | (Self::Dune, Hydrofracturer, OilPerTickAutoprodSpace)
            | (Self::Piscine, ResearchVessel, StarchartPerTickBaseSpace) => 1.5,
            (Self::Yarn, Hydroponics, CatnipRatio)
            | (Self::Cath, Sattelite, ObservatoryRatio | StarchartPerTickBaseSpace)
            | (Self::Cath, SpaceElevator, ProdTransferBonus) => 2.0,
            (Self::Yarn, ResearchVessel, StarchartPerTickBaseSpace)
            | (Self::Redmoon, Entangler, GflopsConsumption)
            | (Self::Piscine, Hydroponics, CatnipRatio)
            | (Self::Terminus, Sunlifter, EnergyProduction)
            | (Self::Kairo, SpaceElevator, ProdTransferBonus) => 0.5,
            (Self::Cath, SpaceBeacon, StarchartPerTickBaseSpace) => 0.1,
            (Self::Redmoon, MoonOutpost, UnobtainiumPerTickSpace) => 1.2,
            (Self::Dune, PlanetCracker, UraniumPerTickSpace) => 1.1,
            (
                Self::Helios,
                Cryostation,
                WoodMax | MineralsMax | CoalMax | IronMax | TitaniumMax | OilMax | UraniumMax
                | UnobtainiumMax,
            ) => 0.9,
            (
                Self::Terminus,
                Cryostation,
                WoodMax | MineralsMax | CoalMax | IronMax | TitaniumMax | OilMax | UraniumMax
                | UnobtainiumMax,
            ) => 1.2,
            (Self::Kairo, SpaceBeacon, StarchartPerTickBaseSpace) => 5.0,
            _ => 1.0,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Space {
    #[serde(with = "crate::state::fixed_array")]
    building_effects: [Option<Effects>; SpaceBuilding::ALL.len()],
    pub hashing: Hashing,
}
impl Default for Space {
    fn default() -> Self {
        Self {
            building_effects: std::array::from_fn(|_| None),
            hashing: Hashing::default(),
        }
    }
}
impl Space {
    pub(crate) fn is_valid(&self) -> bool {
        self.hashing.is_valid()
            && self
                .building_effects
                .iter()
                .flatten()
                .all(|effects| effects.values().all(|value| value.is_finite()))
    }
    fn store(&mut self, id: SpaceBuilding, mut effects: Effects) {
        let mut baseline = id.definition().effects.clone();
        if id == SpaceBuilding::Entangler {
            for effect in HASH_EFFECTS {
                effects.remove(&effect);
                baseline.remove(&effect);
            }
        }
        self.building_effects[id as usize] = (effects != baseline).then_some(effects);
    }
}

pub trait SpaceBuildingBehavior: Copy {
    fn effects(self, game: &Game) -> Cow<'_, Effects>;
    fn recalculate(self, game: &mut Game);
    fn effect_contribution(self, game: &Game, effect: Effect) -> f64;
}
impl SpaceBuildingBehavior for SpaceBuilding {
    fn effects(self, game: &Game) -> Cow<'_, Effects> {
        let effects = game.space.building_effects[self as usize]
            .as_ref()
            .unwrap_or(&self.definition().effects);
        if self == Self::Entangler {
            let mut effects = effects.clone();
            for effect in HASH_EFFECTS {
                effects.insert(effect, game.space.hashing.effect(effect));
            }
            Cow::Owned(effects)
        } else {
            Cow::Borrowed(effects)
        }
    }

    fn effect_contribution(self, game: &Game, effect: Effect) -> f64 {
        let value = self.effects(game).get(&effect).copied().unwrap_or(0.0);
        if matches!(
            effect,
            Effect::Hashrate | Effect::HashRateLevel | Effect::NextHashLevelAt | Effect::HrProgress
        ) {
            return value;
        }
        value
            * f64::from(game.item_on(self))
            * if effect == Effect::SpaceRatio && game.energy.consumption > game.energy.production {
                game.energy_shortage_multiplier()
            } else {
                1.0
            }
    }

    fn recalculate(self, game: &mut Game) {
        if self.refresh_effects(game) {
            self.apply_cycle_effects(game);
        }
    }
}
impl SpaceBuilding {
    fn refresh_effects(self, game: &mut Game) -> bool {
        use Effect::*;
        let effects: Effects = match self {
            Self::SpaceElevator => [
                (OilReductionRatio, 0.05),
                (SpaceRatio, 0.01),
                (ProdTransferBonus, 0.001),
            ]
            .into(),
            Self::Sattelite => {
                if game.item_count(self) > 0 {
                    game.queue.sources.insert(QueueSource::Space);
                }
                let solar = game.upgrade(Upgrade::SolarSatellites);
                if solar {
                    game.items.space[self as usize].active = game.item_count(self);
                }
                let effects = [
                    (
                        ObservatoryRatio,
                        0.05 * (1.0 + game.effect(SatelliteSynergyBonus)),
                    ),
                    (StarchartPerTickBaseSpace, 0.001),
                    (EnergyConsumption, if solar { 0.0 } else { 1.0 }),
                    (EnergyProduction, if solar { 1.0 } else { 0.0 }),
                ]
                .into();
                game.space.store(self, effects);
                game.apply_upgrades(&self.definition().upgrades);
                let mut effects = self.effects(game).into_owned();
                if game.challenge_active(Challenge::BlackSky) {
                    *effects.entry(StarchartPerTickBaseSpace).or_default() *=
                        1.0 / (1.0 + game.effect(BskSattelitePenalty));
                }
                effects
            }
            Self::SpaceStation => [
                (ScienceRatio, 0.5),
                (MaxKittens, 2.0),
                (EnergyConsumption, 10.0),
            ]
            .into(),
            Self::MoonOutpost => [
                (UraniumPerTickCon, -0.35),
                (
                    UnobtainiumPerTickSpace,
                    0.007 * (1.0 + game.effect(LunarOutpostRatio)),
                ),
                (EnergyConsumption, 5.0),
            ]
            .into(),
            Self::MoonBase => {
                let storage = 1.0 + game.effect(MoonBaseStorageBonus);
                let mut effects: Effects = [
                    (CatnipMax, 45000.0),
                    (WoodMax, 25000.0),
                    (MineralsMax, 30000.0),
                    (CoalMax, 3500.0),
                    (IronMax, 9000.0),
                    (TitaniumMax, 1250.0),
                    (OilMax, 3500.0),
                    (UnobtainiumMax, 150.0),
                ]
                .into_iter()
                .map(|(key, value)| (key, value * storage))
                .collect();
                if game.upgrade(Upgrade::AiBases) {
                    let bonus = 1.0
                        + f64::from(game.active(Building::AiCore))
                            * 0.1
                            * (1.0 + game.effect(AiCoreUpgradeBonus));
                    for value in effects.values_mut() {
                        *value *= bonus;
                    }
                }
                effects.insert(
                    EnergyConsumption,
                    if game.upgrade(Upgrade::AmBases) {
                        5.0
                    } else {
                        10.0
                    },
                );
                effects
            }
            Self::PlanetCracker => [
                (UraniumPerTickSpace, 0.3 * (1.0 + game.effect(CrackerRatio))),
                (
                    UraniumMax,
                    1750.0 * (1.0 + game.effect(PlanetCrackerStorageBonus)),
                ),
            ]
            .into(),
            Self::Hydrofracturer => [(OilPerTickAutoprodSpace, 0.5)].into(),
            Self::SpiceRefinery => [(SpicePerTickAutoprodSpace, 0.025)].into(),
            Self::ResearchVessel => [
                (ScienceMax, 10000.0 * (1.0 + game.effect(SpaceScienceRatio))),
                (
                    StarchartPerTickBaseSpace,
                    if game.challenge_active(Challenge::BlackSky) {
                        0.0
                    } else {
                        0.01
                    },
                ),
            ]
            .into(),
            Self::OrbitalArray => [(SpaceRatio, 0.02), (EnergyConsumption, 20.0)].into(),
            Self::Sunlifter => [(AntimatterProduction, 1.0), (EnergyProduction, 30.0)].into(),
            Self::ContainmentChamber => {
                let heatsinks = f64::from(game.item_count(Self::Heatsink));
                [
                    (AntimatterMax, 100.0 * (1.0 + heatsinks * 0.02)),
                    (EnergyConsumption, 50.0 * (1.0 + heatsinks * 0.01)),
                ]
                .into()
            }
            Self::Cryostation => {
                let ratio = 1.0 + game.effect(CryostationStorageBonus);
                [
                    (WoodMax, 200000.0),
                    (MineralsMax, 200000.0),
                    (CoalMax, 25000.0),
                    (IronMax, 50000.0),
                    (TitaniumMax, 7500.0),
                    (OilMax, 7500.0),
                    (UraniumMax, 5000.0),
                    (UnobtainiumMax, 750.0),
                ]
                .into_iter()
                .map(|(key, value)| (key, value * ratio))
                .collect()
            }
            Self::TerraformingStation => {
                let mut effects = self.effects(game).into_owned();
                effects.insert(MaxKittens, 1.0 + game.effect(TerraformingMaxKittensRatio));
                effects
            }
            Self::Hydroponics => {
                let mut effects = self.effects(game).into_owned();
                let active = f64::from(game.item_on(self));
                effects.insert(
                    TerraformingMaxKittensRatio,
                    if active == 0.0 {
                        0.0
                    } else {
                        unlimited_dr(active, 100.0) / active
                    },
                );
                effects.insert(CatnipRatio, 0.025);
                effects
            }
            Self::HrHarvester => {
                let mut effects = self.effects(game).into_owned();
                effects.insert(
                    EnergyProduction,
                    (1.0 + unlimited_dr(game.calendar.dark_future_years().max(0.0), 0.075) * 0.01)
                        * (1.0 + game.effect(UmbraBoostRatio)),
                );
                effects
            }
            Self::Tectonic => {
                [(EnergyProduction, 25.0 * (1.0 + game.effect(TectonicBonus)))].into()
            }
            Self::Heatsink | Self::Sunforge => self.effects(game).into_owned(),
            Self::SpaceBeacon
            | Self::NavigationRelay
            | Self::SpaceShuttle
            | Self::Entangler
            | Self::MoltenCore => return false,
        };
        game.space.store(self, effects);
        true
    }
    pub(crate) fn apply_cycle_effects(self, game: &mut Game) {
        if game.perk(Perk::Numerology) {
            let mut effects = self.effects(game).into_owned();
            for (key, value) in &mut effects {
                *value *= game.calendar.cycle.building_multiplier(self, *key);
            }
            game.space.store(self, effects);
        }
        if self == Self::Sattelite {
            game.apply_upgrades(&Some(crate::content::EffectUpdates(vec![
                crate::content::EffectUpdate::Buildings(vec![Building::Observatory]),
            ])));
        }
    }
}
impl Planet {
    pub fn recalculate(self, game: &mut Game) {
        if self == Self::Cath && game.research.researched.contains(Tech::Rocketry) {
            game.queue.sources.insert(QueueSource::Missions);
        }
    }
}

impl SpaceBuilding {
    pub fn planet(self) -> Planet {
        match self {
            Self::SpaceElevator | Self::Sattelite | Self::SpaceStation => Planet::Cath,
            Self::MoonOutpost | Self::MoonBase => Planet::Moon,
            Self::PlanetCracker | Self::Hydrofracturer | Self::SpiceRefinery => Planet::Dune,
            Self::ResearchVessel | Self::OrbitalArray => Planet::Piscine,
            Self::Sunlifter | Self::ContainmentChamber | Self::Heatsink | Self::Sunforge => {
                Planet::Helios
            }
            Self::Cryostation => Planet::Terminus,
            Self::SpaceBeacon => Planet::Kairo,
            Self::TerraformingStation | Self::Hydroponics => Planet::Yarn,
            Self::HrHarvester | Self::NavigationRelay | Self::SpaceShuttle => Planet::Umbra,
            Self::Entangler => Planet::Charon,
            Self::Tectonic | Self::MoltenCore => Planet::CentaurusSystem,
        }
    }

    fn can_unlock(self, game: &Game) -> bool {
        let technologies: &[Tech] = match self {
            Self::SpaceElevator => &[Tech::OrbitalEngineering, Tech::Nanotechnology],
            Self::Sattelite => &[Tech::Sattelites],
            Self::SpaceStation => &[Tech::OrbitalEngineering],
            Self::TerraformingStation | Self::Tectonic => &[Tech::Terraformation],
            Self::Hydroponics => &[Tech::Hydroponics],
            Self::Entangler => &[Tech::QuantumCryptography],
            Self::MoltenCore => &[Tech::Exogeophysics],
            Self::NavigationRelay | Self::SpaceShuttle => return false,
            _ => &[],
        };
        technologies
            .iter()
            .all(|technology| game.research.researched.contains(*technology))
    }

    pub(crate) fn refresh_after_count_change(self, game: &mut Game) {
        if !matches!(self, Self::TerraformingStation | Self::Hydroponics) {
            self.recalculate(game);
        }
    }

    fn update(self, game: &mut Game) {
        match self {
            Self::MoonOutpost => {
                let active = f64::from(game.item_on(self));
                let fraction = if active == 0.0 {
                    0.0
                } else {
                    let amount = active.min(game.amount(Resource::Uranium) / 0.35);
                    game.apply_resource_flow(Resource::Uranium, -0.35 * amount);
                    amount / active
                };
                let mut effects = self.effects(game).into_owned();
                effects.insert(Effect::UraniumPerTickCon, -0.35 * fraction);
                effects.insert(
                    Effect::UnobtainiumPerTickSpace,
                    0.007 * (1.0 + game.effect(Effect::LunarOutpostRatio)) * fraction,
                );
                game.space.store(self, effects);
            }
            Self::SpaceBeacon => {
                game.update_space_beacons();
            }
            Self::TerraformingStation | Self::Hydroponics => {
                self.refresh_effects(game);
            }
            Self::Entangler => {
                let available = game.amount(Resource::Gflops);
                let consumption = self
                    .effects(game)
                    .get(&Effect::GflopsConsumption)
                    .copied()
                    .unwrap_or(0.0)
                    * f64::from(game.item_on(self));
                let consumption = if available < consumption && available > 0.0 {
                    available
                } else {
                    consumption
                };
                if available != 0.0 {
                    game.add(Resource::Gflops, -consumption);
                    game.add(Resource::Hashrates, consumption);
                }
                let accumulated = game.amount(Resource::Hashrates);
                let threshold = HASH_DIFFICULTY
                    * HASH_LEVEL_RATIO.powf(f64::from(game.space.hashing.level) + 1.0);
                let progress = accumulated / threshold;
                game.space.hashing = if accumulated == 0.0 {
                    Hashing::default()
                } else {
                    Hashing {
                        accumulated,
                        level: if accumulated > HASH_DIFFICULTY {
                            // Reference log rounding determines the whole level at power boundaries.
                            (libm::log(accumulated / HASH_DIFFICULTY) / libm::log(HASH_LEVEL_RATIO))
                                .floor() as u32
                        } else {
                            0
                        },
                        next_threshold: Some(if threshold.is_finite() {
                            HashThreshold::Finite(threshold)
                        } else {
                            HashThreshold::Overflow
                        }),
                        progress,
                    }
                };
                let mut effects = self.effects(game).into_owned();
                effects.insert(Effect::GflopsConsumption, 0.1);
                game.space.store(self, effects);
            }
            _ => return,
        }
        self.apply_cycle_effects(game);
    }
}

impl Cycle {
    fn festival_multiplier(self, resource: Resource) -> Option<f64> {
        match (self, resource) {
            (Self::Charon, Resource::Catnip | Resource::Wood | Resource::Minerals)
            | (
                Self::Umbra,
                Resource::Coal | Resource::Iron | Resource::Titanium | Resource::Gold,
            ) => Some(1.5),
            (Self::Helios, Resource::Unicorns) => Some(1.25),
            (Self::Kairo, Resource::Starchart) => Some(5.0),
            (Self::Yarn, Resource::Culture)
            | (Self::Helios, Resource::Faith)
            | (Self::Cath, Resource::Manpower)
            | (Self::Redmoon, Resource::Unobtainium)
            | (Self::Dune, Resource::Uranium)
            | (Self::Piscine, Resource::Science)
            | (Self::Terminus, Resource::Oil) => Some(2.0),
            _ => None,
        }
    }
}

impl Game {
    pub(crate) fn update_space_beacons(&mut self) {
        let mut ratio =
            1.0 + self.effect(Effect::RelicRefineRatio) * self.effective_black_pyramids() * 0.1;
        let antimatter_max = self.capacity(Resource::Antimatter).unwrap_or(0.0);
        if antimatter_max < 5000.0 {
            ratio *= antimatter_max / 5000.0;
        }
        let entanglers = 1.0 + f64::from(self.space.hashing.level) * 0.25;
        self.space.store(
            SpaceBuilding::SpaceBeacon,
            [
                (
                    Effect::ScienceMax,
                    25000.0 * (1.0 + self.effect(Effect::SpaceScienceRatio)),
                ),
                (Effect::StarchartPerTickBaseSpace, 0.025),
                (
                    Effect::RelicPerDay,
                    self.effect(Effect::BeaconRelicsPerDay) * ratio * entanglers,
                ),
            ]
            .into(),
        );
    }
    pub fn space_visible(&self) -> bool {
        self.research.researched.contains(Tech::Rocketry)
            || self.unlocked_tabs.contains(crate::content::Tab::Space)
    }
    pub fn mission_status(&self, mission: Mission) -> MissionStatus {
        self.items.missions.statuses[mission as usize]
    }
    pub fn mission_prices(&self, mission: Mission) -> Vec<Price> {
        let mut prices = mission.definition().prices.clone();
        for price in &mut prices {
            if price.resource == Resource::Oil {
                price.amount *= 1.0 - limited_dr(self.effect(Effect::OilReductionRatio), 0.75);
            }
            if price.resource == Resource::Manpower {
                price.amount *= 1.0 - limited_dr(self.effect(Effect::CatpowerReductionRatio), 0.75);
            }
            if mission == Mission::OrbitalLaunch && self.challenge_active(Challenge::BlackSky) {
                price.amount *= if price.resource == Resource::Starchart {
                    0.0
                } else {
                    11.0
                };
            }
        }
        prices
    }
    pub fn mission_purchase_check(&self, mission: Mission) -> Result<(), ActionError> {
        if !self.space_visible() || !self.items.missions.unlocked.contains(mission) {
            return Err(ActionError::ItemLocked);
        }
        if self.mission_status(mission) != MissionStatus::Unlaunched {
            return Err(ActionError::AlreadyResearched);
        }
        let prices = self.mission_prices(mission);
        if !self.can_afford(&prices) {
            return Err(ActionError::InsufficientResources);
        }
        Ok(())
    }
    pub fn launch_mission(&mut self, mission: Mission) -> Result<String, ActionError> {
        self.mission_purchase_check(mission)?;
        let prices = self.mission_prices(mission);
        self.items.missions.statuses[mission as usize] = MissionStatus::Travelling;
        self.pay(&prices);
        self.apply_unlocks(&mission.definition().unlocks);
        if mission == Mission::RorschachMission {
            self.items.missions.statuses[mission as usize] = MissionStatus::Complete;
        }
        Ok(format!("Launched {}.", mission.label()))
    }

    pub fn space_building_prices(&self, building: SpaceBuilding) -> Vec<Price> {
        self.space_building_prices_at_count(building, self.item_count(building))
    }

    pub(crate) fn space_building_prices_at_count(
        &self,
        building: SpaceBuilding,
        count: u32,
    ) -> Vec<Price> {
        let ratio = building.definition().numbers.price_ratio.unwrap_or(1.15);
        let count = f64::from(count);
        building
            .definition()
            .prices
            .iter()
            .map(|price| {
                let mut amount = if price.resource == Resource::Oil {
                    price.amount
                        * 1.05_f64.powf(count)
                        * (1.0 - limited_dr(self.effect(Effect::OilReductionRatio), 0.75))
                } else {
                    price.amount * ratio.powf(count)
                };
                amount *= 1.0
                    - limited_dr(
                        self.resource_effect(price.resource, ResourceEffect::CostReduction),
                        1.0,
                    );
                if building == SpaceBuilding::Sattelite
                    && count == 0.0
                    && self.challenge_active(Challenge::BlackSky)
                {
                    amount *= if price.resource == Resource::Starchart {
                        0.0
                    } else {
                        14.0
                    };
                }
                Price {
                    resource: price.resource,
                    amount,
                }
            })
            .collect()
    }
    pub fn space_building_purchase_check(
        &self,
        building: SpaceBuilding,
    ) -> Result<(), ActionError> {
        if !self.space_visible() || !self.items.space[building as usize].unlocked {
            return Err(ActionError::ItemLocked);
        }
        if self.item_count(building) == u32::MAX {
            return Err(ActionError::ItemLimit);
        }
        if !self.can_afford(&self.space_building_prices(building)) {
            return Err(ActionError::InsufficientResources);
        }
        Ok(())
    }
    pub fn requires_space_housing_confirmation(&self, building: SpaceBuilding) -> bool {
        !self.settings.skip_confirmations
            && self.iron_will
            && self.research.researched.contains(Tech::Archery)
            && building
                .effects(self)
                .get(&Effect::MaxKittens)
                .is_some_and(|value| *value > 0.0)
    }
    pub fn build_space_buildings(
        &mut self,
        building: SpaceBuilding,
        amount: BuildAmount,
    ) -> Result<String, ActionError> {
        let maximum = match amount {
            BuildAmount::Count(count) => count,
            BuildAmount::All if self.requires_space_housing_confirmation(building) => 1,
            BuildAmount::All => 10000,
        };
        if maximum == 0 {
            return Err(ActionError::InvalidBuildingAmount);
        }
        self.space_building_purchase_check(building)?;
        let mut built = 0;
        for _ in 0..maximum {
            let prices = self.space_building_prices(building);
            if !self.can_afford(&prices) || self.item_count(building) == u32::MAX {
                break;
            }
            let state = self.items.space[building as usize];
            let all_off = state.count > 0 && state.active == 0;
            self.items.space[building as usize].count += 1;
            if !(self.space_building_togglable(building) && all_off) {
                self.items.space[building as usize].active += 1;
            }
            self.pay(&prices);
            built += 1;
        }
        if building.definition().flags.break_iron_will {
            self.leave_iron_will();
        }
        self.apply_unlocks(&building.definition().unlocks);
        building.refresh_after_count_change(self);
        if building.definition().upgrades.is_some() {
            if building == SpaceBuilding::Hydroponics {
                building.refresh_effects(self);
            }
            self.apply_upgrades(&building.definition().upgrades);
        }
        self.record_undo(crate::undo::UndoAction::RemoveBuilt {
            target: crate::undo::UndoTarget::Space(building),
            count: built,
        });
        Ok(format!("Built {} x{built}.", building.label()))
    }

    fn refresh_space_targets(&mut self, building: SpaceBuilding) {
        if building.definition().upgrades.is_some() {
            self.apply_upgrades(&building.definition().upgrades);
        } else {
            self.refresh_rates();
            self.refresh_rates();
        }
    }
    pub fn sell_space_buildings(
        &mut self,
        building: SpaceBuilding,
        amount: SaleAmount,
    ) -> Result<String, ActionError> {
        let count = self.item_count(building);
        if count == 0 {
            return Err(ActionError::NoBuildingToSell);
        }
        let sold = match amount {
            SaleAmount::Count(requested) => requested.min(count),
            SaleAmount::All => count,
        };
        if sold == 0 {
            return Err(ActionError::InvalidBuildingAmount);
        }
        for _ in 0..sold {
            let state = &mut self.items.space[building as usize];
            state.count -= 1;
            state.active = state.active.min(state.count);
            for price in self.space_building_prices(building) {
                if price.resource.is_refundable(self) {
                    self.add(price.resource, price.amount * 0.5);
                }
            }
        }
        building.refresh_after_count_change(self);
        self.refresh_space_targets(building);
        self.record_undo(crate::undo::UndoAction::RestoreSold {
            target: crate::undo::UndoTarget::Space(building),
            count: sold,
        });
        Ok(format!("Sold {} x{sold}.", building.label()))
    }
    pub fn space_building_togglable(&self, building: SpaceBuilding) -> bool {
        !(building == SpaceBuilding::Sattelite && self.upgrade(Upgrade::SolarSatellites))
            && building.definition().flags.togglable.unwrap_or(false)
    }
    pub fn change_space_active(
        &mut self,
        building: SpaceBuilding,
        change: i64,
    ) -> Result<String, ActionError> {
        if !self.space_building_togglable(building) {
            return Err(ActionError::NoProductionSwitch);
        }
        let state = &mut self.items.space[building as usize];
        if state.count == 0 {
            return Err(ActionError::NoBuildingToToggle);
        }
        if change == 0 {
            return Err(ActionError::InvalidBuildingAmount);
        }
        state.active = i64::from(state.active)
            .saturating_add(change)
            .clamp(0, i64::from(state.count)) as u32;
        building.refresh_after_count_change(self);
        self.refresh_space_targets(building);
        Ok(format!(
            "{}: {}/{} active.",
            building.label(),
            self.item_on(building),
            self.item_count(building)
        ))
    }
    pub fn toggle_space_building(
        &mut self,
        building: SpaceBuilding,
    ) -> Result<String, ActionError> {
        if !self.space_building_togglable(building) {
            return Err(ActionError::NoProductionSwitch);
        }
        let state = &mut self.items.space[building as usize];
        if state.count == 0 {
            return Err(ActionError::NoBuildingToToggle);
        }
        state.active = if state.active == 0 { state.count } else { 0 };
        building.refresh_after_count_change(self);
        self.refresh_space_targets(building);
        Ok(format!(
            "{}: {}/{} active.",
            building.label(),
            self.item_on(building),
            self.item_count(building)
        ))
    }

    pub fn space_route_speed(&self) -> f64 {
        let speed = self.effect(Effect::RouteSpeed);
        if speed != 0.0 { speed } else { 1.0 }
    }
    pub(crate) fn update_space(&mut self, events: &mut Vec<String>) {
        for planet in Planet::ALL {
            let state = &self.items.planets[planet as usize];
            if !state.reached && state.unlocked {
                if state.route_days > 0.0 {
                    self.items.planets[planet as usize].route_days -=
                        self.space_route_speed() / 10.0;
                } else {
                    self.items.planets[planet as usize].route_days = 0.0;
                    self.items.planets[planet as usize].reached = true;
                    self.queue.sources.insert(QueueSource::Space);
                    events.push(format!("Arrived at {}.", planet.label()));
                }
            }
            for building in SpaceBuilding::ALL
                .into_iter()
                .filter(|building| building.planet() == planet)
            {
                if !self.items.space[building as usize].unlocked
                    && self.items.planets[planet as usize].reached
                    && building.can_unlock(self)
                {
                    self.items.space[building as usize].unlocked = true;
                }
                if self.item_count(building) > 0 || building == SpaceBuilding::Entangler {
                    building.update(self);
                }
            }
        }
        for mission in Mission::ALL {
            if self.mission_status(mission) == MissionStatus::Travelling
                && mission
                    .destination()
                    .is_none_or(|planet| self.items.planets[planet as usize].reached)
            {
                self.items.missions.statuses[mission as usize] = MissionStatus::Complete;
            }
        }
    }
    pub fn space_fast_forward(&mut self, days: f64) {
        let ticks = days * 10.0;
        let speed = self.space_route_speed();
        for state in &mut self.items.planets {
            if !state.reached && state.unlocked && state.route_days > 0.0 {
                state.route_days -= ticks * speed / 10.0;
            }
        }
        let consumption = SpaceBuilding::Entangler
            .effects(self)
            .get(&Effect::GflopsConsumption)
            .copied()
            .unwrap_or(0.0)
            * f64::from(self.item_on(SpaceBuilding::Entangler))
            * ticks;
        let consumption = self.amount(Resource::Gflops).min(consumption);
        if consumption > 0.0 {
            self.add(Resource::Gflops, -consumption);
            self.add(Resource::Hashrates, consumption);
        }
    }

    pub fn cycle_festival_production(&self, resource: Resource, production: f64) -> f64 {
        if self.perk(Perk::Numeromancy)
            && self.calendar.festival_days > 0
            && let Some(multiplier) = self.calendar.cycle.festival_multiplier(resource)
        {
            production * multiplier * (1.0 + self.effect(Effect::FestivalRatio))
        } else {
            production
        }
    }
    pub fn resource_per_year(&self, resource: Resource) -> f64 {
        if resource != Resource::Antimatter || self.energy.production < self.energy.consumption {
            return 0.0;
        }
        self.effect(Effect::AntimatterProduction)
            * (1.0 + self.resource_effect(resource, ResourceEffect::PolicyRatio))
            * (1.0 + self.effect(Effect::PyramidPerYearRatio))
    }
    pub(crate) fn space_new_year(&mut self, years: u64) {
        self.add(
            Resource::Antimatter,
            self.resource_per_year(Resource::Antimatter) * years as f64,
        );
        self.add(
            Resource::TemporalFlux,
            self.resource_per_year(Resource::TemporalFlux) * years as f64,
        );
    }
}
