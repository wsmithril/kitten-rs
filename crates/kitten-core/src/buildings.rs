use crate::content::{
    Challenge, Item, Policy, ReligionUpgrade, SpaceBuilding, Upgrade, ZebraUpgrade,
};
use crate::content::{Craft, Effect};
use crate::math::{limited_dr, unlimited_dr};
use crate::state::Effects;
use crate::{Building, Game, Resource, Tech};
use std::borrow::Cow;

fn put(effects: &mut Effects, key: Effect, value: f64) {
    effects.insert(key, value);
}

impl Game {
    fn auto_production_ratio(&self) -> f64 {
        let steam = Building::Steamworks
            .effects(self)
            .get(&Effect::MagnetoBoostRatio)
            .copied()
            .unwrap_or(0.15);
        (1.0 + self.solar_revolution_ratio())
            * (1.0
                + self.effect(Effect::MagnetoRatio)
                    * (1.0 + steam * f64::from(self.active(Building::Steamworks))))
            * (1.0 + self.paragon_production_ratio() * 0.05)
            * (1.0 + self.effect(Effect::ProductionRatio))
    }
}

impl Building {
    pub(crate) fn effect_count(self, game: &Game, effect: Effect) -> u32 {
        if self == Self::Magneto && effect == Effect::MagnetoRatio && game.active(self) > 0 {
            let hydro = &game.buildings[Self::Aqueduct];
            let phantoms = if hydro.stage == crate::content::BuildingStage::Upgraded
                && game.policy(Policy::LizardRelationsEcologists)
            {
                (f64::from(hydro.active) / 3.0)
                    .min(f64::from(game.count(self)) * 0.8)
                    .floor() as u32
            } else {
                0
            };
            game.active(self) + phantoms.min(game.count(self) - game.active(self))
        } else if effect.kind() == crate::content::EffectKind::Capacity && self != Self::Library
            || self == Self::Biolab && effect.kind() == crate::content::EffectKind::Ratio
        {
            game.count(self)
        } else {
            game.active(self)
        }
    }

    fn consume(self, game: &mut Game, prices: &[(Resource, f64)]) -> f64 {
        let building = self;
        let on = f64::from(game.active(building));
        if on == 0.0 {
            return 0.0;
        }
        let mut amount = on;
        for (resource, quantity) in prices {
            if *quantity > 0.0 {
                amount = amount.min(game.amount(*resource) / quantity);
            }
        }
        for (resource, quantity) in prices {
            game.apply_resource_flow(*resource, -quantity * amount);
        }
        amount / on
    }

    fn conversion_effects(
        self,
        game: &mut Game,
        prices: &[(Resource, f64)],
        fields: &[Effect],
    ) -> Effects {
        let building = self;
        let fraction = building.consume(game, prices);
        game.buildings[building].conversion = 1.0;
        let mut values = building.calculate_effects(game);
        for field in fields {
            if let Some(value) = values.get_mut(field) {
                *value *= fraction;
            }
        }
        game.buildings[building].conversion = fraction;
        values
    }

    pub(crate) fn effects(self, game: &Game) -> Cow<'_, Effects> {
        match game.buildings[self].effects.as_ref() {
            Some(effects) => Cow::Borrowed(effects),
            None => Cow::Owned(self.calculate_effects(game)),
        }
    }
    pub(crate) fn refresh(self, game: &mut Game) {
        let building = self;
        let required = match building {
            Building::OilWell => Some(game.upgrade(Upgrade::Pumpjack)),
            Building::Factory => Some(game.upgrade(Upgrade::CarbonSequestration)),
            Building::Reactor => Some(game.upgrade(Upgrade::ThoriumReactors)),
            Building::Calciner => Some(game.effect(Effect::CalcinerSteelRatio) != 0.0),
            Building::Warehouse
                if game.buildings[building].stage == crate::content::BuildingStage::Upgraded =>
            {
                Some(game.upgrade(Upgrade::FreightfulExchange))
            }
            _ => None,
        };
        if let Some(enabled) = required {
            if enabled {
                game.buildings[building].automation.get_or_insert(true);
            } else {
                game.buildings[building].automation = None;
            }
        }
        if building == Building::IvoryTemple
            && game.active(building) > 0
            && game.item_researched(ZebraUpgrade::Whispers)
        {
            game.buildings[building].automation.get_or_insert(true);
        }
        let blocks_policy = match building {
            Building::Factory => game.count(building) > 0,
            Building::Workshop => game.count(building) > 1,
            _ => false,
        };
        if blocks_policy
            && !game
                .items
                .policies
                .researched
                .contains(Policy::ScientificCommunism)
        {
            game.items
                .policies
                .blocked
                .insert(Policy::ScientificCommunism);
        }
        game.buildings[building].conversion = 1.0;
        let values = building.calculate_effects(game);
        game.buildings[building].effects = Some(values);
        if game.count(building) > 0 {
            use crate::queue::QueueSource;
            let source = match building {
                Building::Library => {
                    game.queue.sources.insert(QueueSource::Policies);
                    Some(QueueSource::Technologies)
                }
                Building::Workshop => Some(QueueSource::Workshop),
                Building::Temple if !game.challenge_active(Challenge::Atheism) => {
                    Some(QueueSource::Religion)
                }
                Building::Ziggurat => Some(QueueSource::Ziggurat),
                Building::ZebraWorkshop => Some(QueueSource::ZebraUpgrades),
                _ => None,
            };
            if let Some(source) = source {
                game.queue.sources.insert(source);
            }
        }
    }

    fn calculate_effects(self, game: &Game) -> Effects {
        let building = self;
        let mut e = building.basic_effects(game);
        let stage = game.buildings[building].stage.index();
        let on = f64::from(game.active(building));
        let auto = game.buildings[building].automation;
        match building {
            Building::Library => {
                let mut science = 250.0
                    * (1.0
                        + f64::from(game.active(Building::Observatory))
                            * game.effect(Effect::LibraryRatio));
                let mut culture = 10.0;
                if stage == 1 {
                    science *= 3.0;
                    culture = 250.0;
                    let mut compendia = 1000.0;
                    if game.upgrade(Upgrade::Uplink) {
                        let bonus = 1.0
                            + f64::from(game.count(Building::Biolab))
                                * game.effect(Effect::UplinkDCRatio);
                        science *= bonus;
                        culture *= bonus;
                        compendia *= bonus;
                    }
                    if game.upgrade(Upgrade::MachineLearning) {
                        let bonus = 1.0
                            + f64::from(game.active(Building::AiCore))
                                * game.effect(Effect::DataCenterAIRatio)
                                * (1.0 + game.effect(Effect::AiCoreUpgradeBonus));
                        science *= bonus;
                        culture *= bonus;
                        compendia *= bonus;
                    }
                    put(
                        &mut e,
                        Effect::EnergyConsumption,
                        if game.upgrade(Upgrade::Cryocomputing) {
                            1.0
                        } else {
                            2.0
                        },
                    );
                    put(&mut e, Effect::ScienceMaxCompendia, compendia);
                }
                put(&mut e, Effect::ScienceRatio, 0.1);
                put(&mut e, Effect::ScienceMax, science);
                put(&mut e, Effect::CultureMax, culture);
            }
            Building::Pasture if stage == 1 => {
                let season = game.current_season();
                let mut value = 2.0 * (1.0 + game.effect(Effect::SolarFarmRatio));
                if season == crate::Season::Winter {
                    value *= 0.75;
                } else if season == crate::Season::Summer {
                    value = value / 0.75 * (1.0 + game.effect(Effect::SummerSolarFarmRatio));
                }
                let ratio = game.effect(Effect::SolarFarmSeasonRatio);
                if season == crate::Season::Winter && ratio == 1.0
                    || season != crate::Season::Summer && ratio == 2.0
                {
                    value *= 1.0 + 0.15 * ratio;
                }
                e = Effects::from([(Effect::EnergyProduction, value)]);
            }
            Building::Aqueduct if stage == 1 => {
                put(
                    &mut e,
                    Effect::EnergyProduction,
                    5.0 * (1.0 + game.effect(Effect::HydroPlantRatio)),
                );
            }
            Building::Academy => {
                put(
                    &mut e,
                    Effect::AcademyMeteorBonus,
                    if game.item_researched(ZebraUpgrade::MinerologyDepartment) {
                        0.01
                    } else {
                        0.0
                    },
                );
                put(
                    &mut e,
                    Effect::SkillXP,
                    if game.challenge_active(Challenge::Anarchy) {
                        0.0
                    } else {
                        0.0005
                    },
                );
            }
            Building::Observatory => {
                let ratio = 1.0 + game.effect(Effect::ObservatoryRatio);
                put(&mut e, Effect::ScienceRatio, 0.25 * ratio);
                put(
                    &mut e,
                    Effect::ScienceMax,
                    ratio
                        * if game.upgrade(Upgrade::Astrolabe) {
                            1500.0
                        } else {
                            1000.0
                        },
                );
            }
            Building::Biolab => {
                put(
                    &mut e,
                    Effect::CatnipPerTickCon,
                    if game.upgrade(Upgrade::Biofuel) {
                        -1.0
                    } else {
                        0.0
                    },
                );
                put(
                    &mut e,
                    Effect::OilPerTickProd,
                    if game.upgrade(Upgrade::Biofuel) {
                        0.02 * (1.0 + game.effect(Effect::BiofuelRatio))
                    } else {
                        0.0
                    },
                );
                put(
                    &mut e,
                    Effect::EnergyConsumption,
                    if game.upgrade(Upgrade::Biofuel) {
                        1.0 + game.effect(Effect::BiolabEnergyRatio)
                    } else {
                        0.0
                    },
                );
                if game.upgrade(Upgrade::Petri) {
                    put(&mut e, Effect::CompediumCraftRatio, 0.01);
                    put(&mut e, Effect::CompediumGlobalCraftRatio, 0.001);
                }
                let mut cap = 1500.0;
                if game.upgrade(Upgrade::Uplink)
                    && game.buildings[Building::Library].stage
                        == crate::content::BuildingStage::Upgraded
                {
                    cap *= 1.0
                        + f64::from(game.count(Building::Library))
                            * game.effect(Effect::UplinkLabRatio);
                }
                put(
                    &mut e,
                    Effect::ScienceMax,
                    cap * (1.0 + game.effect(Effect::BiolabBiofuelScienceMaxRatio) * on),
                );
            }
            Building::Warehouse if stage == 0 => {
                if game.upgrade(Upgrade::Silos) {
                    put(
                        &mut e,
                        Effect::CatnipMax,
                        750.0 * (1.0 + game.effect(Effect::BarnRatio) * 0.25),
                    );
                }
            }
            Building::Warehouse => {
                e = Effects::from([
                    (Effect::MoonBaseStorageBonus, 0.0085),
                    (Effect::PlanetCrackerStorageBonus, 0.0085),
                    (Effect::CryostationStorageBonus, 0.0085),
                ]);
                put(
                    &mut e,
                    Effect::EnergyConsumption,
                    if on >= 10.0 {
                        0.5 * (on - 9.0) + 45.0 / on
                    } else {
                        5.0
                    },
                );
                put(
                    &mut e,
                    Effect::TradeVolume,
                    if auto.unwrap_or(game.upgrade(Upgrade::FreightfulExchange)) {
                        0.5 + if game.upgrade(Upgrade::TransportSuperposition) {
                            0.5
                        } else {
                            0.0
                        }
                    } else {
                        0.0
                    },
                );
            }
            Building::Harbor => {
                if let Some(value) = e.get_mut(&Effect::CoalMax) {
                    *value *= 1.0 + game.effect(Effect::HarborCoalRatio);
                }
                if game.upgrade(Upgrade::CargoShips) {
                    let limit = 2.25
                        + game.effect(Effect::ShipLimit)
                            * f64::from(game.active(Building::Reactor))
                            * (1.0 + game.effect(Effect::HarborLimitRatioPolicy));
                    let ratio = 1.0
                        + limited_dr(
                            game.item_effect(
                                Item::Upgrade(Upgrade::CargoShips),
                                Effect::HarborRatio,
                            ) * game.amount(Resource::Ship),
                            limit,
                        );
                    for value in e.values_mut() {
                        *value *= ratio;
                    }
                }
            }
            Building::Quarry => {
                put(
                    &mut e,
                    Effect::UraniumPerTickBase,
                    if game.upgrade(Upgrade::OrbitalGeodesy) {
                        0.0005
                    } else {
                        0.0
                    },
                );
                put(
                    &mut e,
                    Effect::SlabCraftRatio,
                    if game.policy(Policy::NagaRelationsMasons) {
                        game.effect(Effect::QuarrySlabCraftBonus)
                    } else {
                        0.0
                    },
                );
            }
            Building::Calciner => {
                put(&mut e, Effect::MineralsPerTickCon, -1.5);
                put(&mut e, Effect::OilPerTickCon, -0.024);
                put(
                    &mut e,
                    Effect::IronPerTickAutoprod,
                    0.15 * (1.0 + game.effect(Effect::CalcinerRatio)),
                );
                put(
                    &mut e,
                    Effect::TitaniumPerTickAutoprod,
                    0.0005 * (1.0 + 3.0 * game.effect(Effect::CalcinerRatio)),
                );
                put(&mut e, Effect::CoalPerTickCon, 0.0);
                put(&mut e, Effect::IronPerTickCon, 0.0);
                put(&mut e, Effect::SteelPerTickProd, 0.0);
                let ratio = game.effect(Effect::CalcinerSteelRatio);
                if ratio > 0.0 && auto.unwrap_or(true) {
                    let difference = e[&Effect::IronPerTickAutoprod]
                        * ratio
                        * game.auto_production_ratio()
                        * (1.0
                            + game.amount(Resource::Sorrow)
                                * game.effect(Effect::BlsProductionBonus))
                        * (1.0 + game.effect(Effect::IronPolicyRatio));
                    put(&mut e, Effect::CoalPerTickCon, -difference);
                    put(&mut e, Effect::IronPerTickCon, -difference);
                    put(
                        &mut e,
                        Effect::SteelPerTickProd,
                        difference / 100.0
                            * (1.0
                                + game.effect(Effect::CraftRatio)
                                    * game.effect(Effect::CalcinerSteelCraftRatio)
                                + f64::from(game.active(Building::Reactor))
                                    * game.effect(Effect::CalcinerSteelReactorBonus)),
                    );
                }
            }
            Building::Steamworks => {
                put(
                    &mut e,
                    Effect::CoalRatioGlobal,
                    -0.8 + game.effect(Effect::CoalRatioGlobalReduction),
                );
                let mut manuscripts = if game.upgrade(Upgrade::PrintingPress) {
                    0.0005
                } else {
                    0.0
                };
                if game.upgrade(Upgrade::OffsetPress) {
                    manuscripts *= 4.0;
                }
                if game.upgrade(Upgrade::Photolithography) {
                    manuscripts *= 4.0;
                }
                put(&mut e, Effect::ManuscriptPerTickProd, manuscripts);
                put(
                    &mut e,
                    Effect::MagnetoBoostRatio,
                    0.15 + game.effect(Effect::MagnetoBoostBonusPolicy),
                );
            }
            Building::OilWell => {
                let enabled = auto.unwrap_or(game.upgrade(Upgrade::Pumpjack));
                let ratio = 1.0 + game.effect(Effect::OilWellRatio)
                    - if auto == Some(false) {
                        game.item_effect(Item::Upgrade(Upgrade::Pumpjack), Effect::OilWellRatio)
                    } else {
                        0.0
                    };
                put(&mut e, Effect::OilPerTickBase, 0.02 * ratio);
                put(&mut e, Effect::EnergyConsumption, f64::from(enabled));
                put(&mut e, Effect::CathPollutionPerTickProd, f64::from(enabled));
            }
            Building::Factory => {
                let enabled = auto.unwrap_or(game.upgrade(Upgrade::CarbonSequestration));
                put(
                    &mut e,
                    Effect::CraftRatio,
                    if game.upgrade(Upgrade::FactoryLogistics) {
                        0.06
                    } else {
                        0.05
                    } * (1.0 + game.effect(Effect::EnvironmentFactoryCraftBonus)),
                );
                put(
                    &mut e,
                    Effect::EnergyConsumption,
                    if enabled { 4.0 } else { 2.0 },
                );
                put(
                    &mut e,
                    Effect::CathPollutionPerTickProd,
                    if enabled {
                        0.0
                    } else if game.upgrade(Upgrade::CarbonSequestration) {
                        1.0
                    } else {
                        2.0
                    },
                );
                put(
                    &mut e,
                    Effect::CathPollutionPerTickCon,
                    if enabled { -2.0 } else { 0.0 },
                );
            }
            Building::Reactor => {
                put(
                    &mut e,
                    Effect::UraniumPerTick,
                    -0.001 * (1.0 - game.effect(Effect::UraniumRatio)),
                );
            }
            Building::Accelerator => {
                put(&mut e, Effect::EnergyConsumption, 2.0);
                put(
                    &mut e,
                    Effect::ScienceMax,
                    if game.upgrade(Upgrade::Lhc) {
                        2500.0
                    } else {
                        0.0
                    },
                );
                let ratio = if game.upgrade(Upgrade::EnergyRifts) {
                    1.0 + game.effect(Effect::AcceleratorRatio)
                } else {
                    0.0
                };
                for (key, value) in [
                    (Effect::CatnipMax, 30000.0),
                    (Effect::WoodMax, 20000.0),
                    (Effect::MineralsMax, 25000.0),
                    (Effect::CoalMax, 2500.0),
                    (Effect::IronMax, 7500.0),
                    (Effect::TitaniumMax, 750.0),
                    (Effect::GoldMax, 250.0),
                ] {
                    put(&mut e, key, value * ratio);
                }
            }
            Building::Tradepost => {
                put(
                    &mut e,
                    Effect::StandingRatio,
                    if game.upgrade(Upgrade::Caravanserai) {
                        0.0035
                    } else {
                        0.0
                    },
                );
            }
            Building::Mint => {
                put(
                    &mut e,
                    Effect::GoldMax,
                    100.0 * (1.0 + game.effect(Effect::WarehouseRatio)),
                );
            }
            Building::Brewery => {
                e = Effects::from([
                    (
                        Effect::CatnipPerTickCon,
                        -(1.0 + game.effect(Effect::BreweryConsumptionRatio)),
                    ),
                    (
                        Effect::SpicePerTickCon,
                        -0.1 * (1.0 + game.effect(Effect::BreweryConsumptionRatio)),
                    ),
                    (Effect::FestivalRatio, 0.01),
                    (Effect::FestivalArrivalRatio, 0.001),
                    (
                        Effect::ManpowerRatio,
                        game.effect(Effect::BreweryPolicyManpowerRatio),
                    ),
                ]);
            }
            Building::Chapel => {
                put(
                    &mut e,
                    Effect::FaithPerTickBase,
                    if game.challenge_active(Challenge::Atheism) {
                        0.0
                    } else {
                        0.005
                    },
                );
                let frescoes = f64::from(game.item_on(ReligionUpgrade::Frescoes));
                put(
                    &mut e,
                    Effect::FaithMax,
                    if game.challenge_active(Challenge::Atheism) {
                        0.0
                    } else {
                        unlimited_dr(frescoes, 1.65) * game.amount(Resource::Karma)
                    },
                );
            }
            Building::Temple => {
                e = Effects::from([(Effect::CulturePerTickBase, 0.1)]);
                if !game.challenge_active(Challenge::Atheism) {
                    put(
                        &mut e,
                        Effect::FaithPerTickBase,
                        if game.research.researched.contains(Tech::Theology) {
                            0.0015
                        } else {
                            0.0
                        },
                    );
                    let stained = f64::from(game.item_on(ReligionUpgrade::StainedGlass));
                    put(&mut e, Effect::CulturePerTickBase, 0.1 + 0.05 * stained);
                    let scholastic = f64::from(game.item_on(ReligionUpgrade::Scholasticism));
                    put(
                        &mut e,
                        Effect::ScienceMax,
                        if scholastic > 0.0 {
                            400.0 + 100.0 * scholastic
                        } else {
                            0.0
                        },
                    );
                    let altar = f64::from(game.item_on(ReligionUpgrade::SunAltar));
                    put(
                        &mut e,
                        Effect::Happiness,
                        if altar > 0.0 { 0.4 + 0.1 * altar } else { 0.0 },
                    );
                    let spire = f64::from(game.item_on(ReligionUpgrade::GoldenSpire));
                    put(
                        &mut e,
                        Effect::FaithMax,
                        (100.0 + 50.0 * altar) * if spire > 0.0 { 1.4 + 0.1 * spire } else { 1.0 },
                    );
                    let basilica = f64::from(game.item_on(ReligionUpgrade::Basilica));
                    if basilica > 0.0 {
                        put(
                            &mut e,
                            Effect::CulturePerTickBase,
                            0.1 + 0.05 * stained + 0.2 + 0.05 * (basilica - 1.0),
                        );
                        put(&mut e, Effect::CultureMax, 75.0 + 50.0 * basilica);
                    }
                    let templars = f64::from(game.item_on(ReligionUpgrade::Templars));
                    put(
                        &mut e,
                        Effect::ManpowerMax,
                        if templars > 0.0 {
                            50.0 + 25.0 * templars
                        } else {
                            0.0
                        },
                    );
                }
            }
            Building::UnicornPasture => {
                put(
                    &mut e,
                    Effect::UnicornsPerTickBase,
                    if game.challenge_active(Challenge::UnicornTears)
                        && game.challenge_active(Challenge::Atheism)
                    {
                        0.005
                    } else {
                        0.001
                    },
                );
                put(
                    &mut e,
                    Effect::UnicornsMax,
                    if game.challenge_active(Challenge::UnicornTears) {
                        50.0
                    } else {
                        0.0
                    },
                );
            }
            Building::Ziggurat => {
                if game.policy(Policy::NagaRelationsCultists) {
                    for (&key, &value) in Building::Temple.effects(game).iter() {
                        put(
                            &mut e,
                            key,
                            value * game.effect(Effect::ZigguratTempleEffectPolicy),
                        );
                    }
                }
                put(
                    &mut e,
                    Effect::CultureMaxRatio,
                    0.08 + game.effect(Effect::CultureMaxRatioBonus),
                );
                put(
                    &mut e,
                    Effect::UnicornsMax,
                    if game.challenge_active(Challenge::UnicornTears) {
                        700.0
                    } else {
                        0.0
                    },
                );
                put(
                    &mut e,
                    Effect::TearsMax,
                    if game.challenge_active(Challenge::UnicornTears) {
                        3.0
                    } else {
                        0.0
                    },
                );
            }
            Building::Chronosphere => {
                put(&mut e, Effect::EnergyConsumption, 20.0);
                put(
                    &mut e,
                    Effect::TemporalFluxProduction,
                    game.effect(Effect::TemporalFluxProductionChronosphere),
                );
            }
            Building::AiCore => {
                put(&mut e, Effect::EnergyConsumption, (3.0 * on + 5.0) / 4.0);
                put(
                    &mut e,
                    Effect::GflopsPerTickBase,
                    0.02 * (1.0 + game.effect(Effect::AiCoreProductivness)),
                );
                put(
                    &mut e,
                    Effect::AiLevel,
                    game.amount(Resource::Gflops).max(1.0).ln().round(),
                );
            }
            Building::ZebraOutpost => {
                if game.item_researched(ZebraUpgrade::DarkRevolution) {
                    put(
                        &mut e,
                        Effect::ZebraPreparations,
                        if game.iron_will { 1.0 } else { 0.1 },
                    );
                }
            }
            Building::ZebraWorkshop
                if game.item_researched(ZebraUpgrade::BloodstoneInstitute) && on > 0.0 =>
            {
                put(
                    &mut e,
                    Effect::BloodstoneRatio,
                    0.01 * limited_dr(
                        on * if game.iron_will { 1.0 } else { 0.1 },
                        game.effect(Effect::ZebraPreparations) + 40.0,
                    ) / on,
                );
            }
            _ => {}
        }
        e
    }

    fn basic_effects(self, game: &Game) -> Effects {
        let building = self;
        let mut effects = if matches!(
            building,
            Self::Biolab | Self::Reactor | Self::Accelerator | Self::Mint | Self::IvoryTemple
        ) {
            game.buildings[building].effects.clone().unwrap_or_else(|| {
                building
                    .definition()
                    .stage_effects(game.buildings[building].stage.index())
                    .clone()
            })
        } else {
            building
                .definition()
                .stage_effects(game.buildings[building].stage.index())
                .clone()
        };
        match building {
            Building::Mine => {
                effects.insert(
                    Effect::CoalPerTickBase,
                    if game.upgrade(Upgrade::DeepMining) {
                        0.003
                    } else {
                        0.0
                    },
                );
            }
            Building::LumberMill => {
                effects.insert(
                    Effect::WoodRatio,
                    0.1 + 0.1 * game.effect(Effect::LumberMillRatio),
                );
            }
            Building::Smelter => {
                let ratio = 1.0 + game.effect(Effect::SmelterRatio);
                for (key, value) in [
                    (Effect::IronPerTickAutoprod, 0.02 * ratio),
                    (
                        Effect::CoalPerTickAutoprod,
                        if game.upgrade(Upgrade::CoalFurnace) {
                            0.005 * ratio
                        } else {
                            0.0
                        },
                    ),
                    (
                        Effect::GoldPerTickAutoprod,
                        if game.upgrade(Upgrade::GoldOre) {
                            0.001
                        } else {
                            0.0
                        },
                    ),
                    (
                        Effect::TitaniumPerTickAutoprod,
                        if game.upgrade(Upgrade::NuclearSmelters) {
                            0.0015
                        } else {
                            0.0
                        },
                    ),
                    (Effect::WoodPerTickCon, -0.05),
                    (Effect::MineralsPerTickCon, -0.1),
                ] {
                    effects.insert(key, value * game.buildings[building].conversion);
                }
            }
            Building::Barn | Building::Warehouse | Building::Harbor => {
                for (key, value) in &mut effects {
                    if *key == Effect::CatnipMax && game.upgrade(Upgrade::Silos) {
                        *value *= 1.0 + 0.25 * game.effect(Effect::BarnRatio);
                    }
                    if matches!(key, Effect::WoodMax | Effect::MineralsMax | Effect::IronMax) {
                        *value *= 1.0 + game.effect(Effect::BarnRatio);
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
                        *value *= 1.0 + game.effect(Effect::WarehouseRatio);
                    }
                }
            }
            _ => {}
        }
        effects
    }
}

pub(crate) trait BuildingBehavior {
    fn on_change(self, game: &mut Game);
    fn update(self, game: &mut Game);
}
impl BuildingBehavior for Building {
    fn on_change(self, game: &mut Game) {
        match self {
            Building::Field
            | Building::Hut
            | Building::LogHouse
            | Building::Mansion
            | Building::Amphitheatre
            | Building::AiCore
            | Building::ZebraForge
            | Building::StasisPod => {}
            Building::Library
            | Building::Barn
            | Building::Pasture
            | Building::Aqueduct
            | Building::Academy
            | Building::Observatory
            | Building::Biolab
            | Building::Warehouse
            | Building::Harbor
            | Building::Mine
            | Building::Quarry
            | Building::Smelter
            | Building::Calciner
            | Building::Steamworks
            | Building::Magneto
            | Building::LumberMill
            | Building::OilWell
            | Building::Workshop
            | Building::Factory
            | Building::Reactor
            | Building::Accelerator
            | Building::Tradepost
            | Building::Mint
            | Building::Brewery
            | Building::Chapel
            | Building::Temple
            | Building::UnicornPasture
            | Building::Ziggurat
            | Building::Chronosphere
            | Building::ZebraOutpost
            | Building::ZebraWorkshop
            | Building::IvoryTemple => self.refresh(game),
        }
    }
    fn update(self, game: &mut Game) {
        let building = self;
        let on = game.active(building);
        if on == 0 && !matches!(building, Building::Biolab | Building::AiCore) {
            return;
        }
        match building {
            Building::Smelter => {
                if game.iron_will
                    && game.settings.iron_will_smelter_safety
                    && game.amount(Resource::Iron)
                        > game.capacity(Resource::Iron).unwrap_or(0.0) * 0.95
                {
                    game.buildings[building].active = 0;
                    return;
                }
                let values = building.conversion_effects(
                    game,
                    &[(Resource::Wood, 0.05), (Resource::Minerals, 0.1)],
                    &[
                        Effect::WoodPerTickCon,
                        Effect::MineralsPerTickCon,
                        Effect::CoalPerTickAutoprod,
                        Effect::IronPerTickAutoprod,
                        Effect::TitaniumPerTickAutoprod,
                        Effect::GoldPerTickAutoprod,
                    ],
                );
                game.buildings[building].effects = Some(values);
            }
            Building::Biolab if game.upgrade(Upgrade::Biofuel) => {
                let mut values = building.conversion_effects(
                    game,
                    &[(Resource::Catnip, 1.0)],
                    &[Effect::CatnipPerTickCon, Effect::OilPerTickProd],
                );
                let count = game.count(building);
                if count > 0 {
                    put(
                        &mut values,
                        Effect::ScienceRatio,
                        0.35 * (1.0 + f64::from(on) / f64::from(count)),
                    );
                }
                game.buildings[building].effects = Some(values);
            }
            Building::Calciner => {
                let mut values = building.conversion_effects(
                    game,
                    &[(Resource::Minerals, 1.5), (Resource::Oil, 0.024)],
                    &[
                        Effect::MineralsPerTickCon,
                        Effect::OilPerTickCon,
                        Effect::IronPerTickAutoprod,
                        Effect::TitaniumPerTickAutoprod,
                    ],
                );
                let ratio = game.effect(Effect::CalcinerSteelRatio);
                if ratio > 0.0 && game.buildings[building].automation.unwrap_or(true) {
                    let mut difference = values
                        .get(&Effect::IronPerTickAutoprod)
                        .copied()
                        .unwrap_or(0.0)
                        * ratio;
                    difference *= game.auto_production_ratio()
                        * (1.0
                            + game.amount(Resource::Sorrow)
                                * game.effect(Effect::BlsProductionBonus))
                        * (1.0 + game.effect(Effect::IronPolicyRatio));
                    let fraction = building.consume(
                        game,
                        &[(Resource::Coal, difference), (Resource::Iron, difference)],
                    );
                    let steel = difference / 100.0
                        * fraction
                        * (1.0
                            + game.effect(Effect::CraftRatio)
                                * game.effect(Effect::CalcinerSteelCraftRatio)
                            + f64::from(game.active(Building::Reactor))
                                * game.effect(Effect::CalcinerSteelReactorBonus))
                        * (1.0 + game.effect(Effect::CalcinerSteelRatioBonus));
                    put(&mut values, Effect::CoalPerTickCon, -difference * fraction);
                    put(&mut values, Effect::IronPerTickCon, -difference * fraction);
                    put(&mut values, Effect::SteelPerTickProd, steel);
                }
                game.buildings[building].effects = Some(values);
            }
            Building::Accelerator => {
                let mut values =
                    building.conversion_effects(game, &[(Resource::Titanium, 0.015)], &[]);
                let fraction = game.buildings[building].conversion;
                put(&mut values, Effect::TitaniumPerTickCon, -0.015 * fraction);
                put(
                    &mut values,
                    Effect::UraniumPerTickAutoprod,
                    0.0025 * fraction,
                );
                game.buildings[building].effects = Some(values);
            }
            Building::Magneto => {
                let consumption = building
                    .effects(game)
                    .get(&Effect::OilPerTick)
                    .copied()
                    .unwrap_or(0.0);
                if game.amount(Resource::Oil) + consumption <= 0.0 {
                    game.buildings[building].active = on.saturating_sub(1);
                }
            }
            Building::Reactor => {
                let mut values = building.effects(game).into_owned();
                if game.amount(Resource::Uranium)
                    + values.get(&Effect::UraniumPerTick).copied().unwrap_or(0.0)
                    <= 0.0
                {
                    game.buildings[building].active = 0;
                }
                let auto = game.buildings[building].automation;
                let stop = auto == Some(false)
                    || auto == Some(true) && game.amount(Resource::Thorium) <= 0.0;
                put(
                    &mut values,
                    Effect::ThoriumPerTick,
                    if stop {
                        0.0
                    } else {
                        game.effect(Effect::ReactorThoriumPerTick)
                    },
                );
                let ratio = 1.0 + game.effect(Effect::ReactorEnergyRatio)
                    - if stop {
                        game.item_effect(
                            Item::Upgrade(Upgrade::ThoriumReactors),
                            Effect::ReactorEnergyRatio,
                        )
                    } else {
                        0.0
                    };
                put(&mut values, Effect::EnergyProduction, 10.0 * ratio);
                if stop {
                    game.buildings[building].automation = Some(false);
                }
                game.buildings[building].effects = Some(values);
            }
            Building::Mint => {
                let ratio = game.capacity(Resource::Manpower).unwrap_or(0.0) * 0.007 / 100.0
                    * (1.0 + game.effect(Effect::MintRatio));
                let fraction =
                    building.consume(game, &[(Resource::Gold, 0.005), (Resource::Manpower, 0.75)]);
                let mut values = building.effects(game).into_owned();
                put(&mut values, Effect::GoldPerTickCon, -0.005 * fraction);
                put(&mut values, Effect::ManpowerPerTickCon, -0.75 * fraction);
                put(
                    &mut values,
                    Effect::FursPerTickProd,
                    ratio
                        * (1.0
                            + game.leader().map_or(0.0, |leader| f64::from(leader.rank))
                                * game.effect(Effect::RankLeaderBonusConversion)
                                / 2.0)
                        * 1.25
                        * fraction,
                );
                put(
                    &mut values,
                    Effect::IvoryPerTickProd,
                    ratio
                        * (1.0
                            + game.leader().map_or(0.0, |leader| f64::from(leader.rank))
                                * game.effect(Effect::RankLeaderBonusConversion)
                                / 6.0)
                        * 0.3
                        * (1.0 + game.effect(Effect::MintIvoryRatio))
                        * fraction,
                );
                game.buildings[building].effects = Some(values);
            }
            Building::Brewery => {
                let ratio = 1.0 + game.effect(Effect::BreweryConsumptionRatio);
                let values = building.conversion_effects(
                    game,
                    &[(Resource::Catnip, ratio), (Resource::Spice, 0.1 * ratio)],
                    &[
                        Effect::CatnipPerTickCon,
                        Effect::SpicePerTickCon,
                        Effect::FestivalRatio,
                        Effect::FestivalArrivalRatio,
                        Effect::ManpowerRatio,
                    ],
                );
                game.buildings[building].effects = Some(values);
            }
            Building::Steamworks => {
                if !game.upgrade(Upgrade::FactoryAutomation) {
                    game.buildings[building].automation = None;
                    return;
                }
                game.buildings[building].automation.get_or_insert(true);
                if game.buildings[building].jammed {
                    return;
                }
                let rate = (0.02 * (f64::from(on) + 1.0)).min(0.9);
                let recipes = [
                    (Resource::Wood, Craft::Beam, true),
                    (Resource::Minerals, Craft::Slab, true),
                    (
                        Resource::Iron,
                        Craft::Plate,
                        game.upgrade(Upgrade::PneumaticPress),
                    ),
                ];
                let crafts: Vec<_> = recipes
                    .into_iter()
                    .filter(|(input, _, allowed)| {
                        *allowed
                            && game
                                .capacity(*input)
                                .is_some_and(|capacity| game.amount(*input) >= capacity * 0.98)
                    })
                    .filter_map(|(input, output, _)| {
                        let price = output.definition().prices[0].amount;
                        let amount = (game.amount(input) * rate / price).floor().max(0.0);
                        (amount > 0.0).then_some((output, amount))
                    })
                    .collect();
                if !crafts.is_empty() {
                    game.buildings[building].jammed = true;
                    if game.buildings[building].automation.unwrap_or(true) {
                        for (output, amount) in crafts {
                            let _ = game.craft_units(output, amount);
                        }
                    }
                }
            }
            Building::Amphitheatre
                if game.buildings[building].stage == crate::content::BuildingStage::Upgraded =>
            {
                let energy_ratio = game.energy.production / game.energy.consumption;
                let ratio = if energy_ratio > 1.0 {
                    energy_ratio.min(1.75)
                } else {
                    1.0
                };
                let satellite = f64::from(game.item_on(SpaceBuilding::Sattelite))
                    * game.effect(Effect::BroadcastTowerRatio);
                let mut values = building.effects(game).into_owned();
                put(
                    &mut values,
                    Effect::CulturePerTickBase,
                    (ratio * 1000.0).floor() / 1000.0 * (1.0 + satellite),
                );
                put(
                    &mut values,
                    Effect::CultureMax,
                    (300000.0 * ratio).floor() / 1000.0 * (1.0 + satellite),
                );
                game.buildings[building].effects = Some(values);
            }
            Building::AiCore => {
                let rate = building
                    .effects(game)
                    .get(&Effect::GflopsPerTickBase)
                    .copied()
                    .unwrap_or(0.02);
                game.resources[Resource::Gflops].amount += rate * f64::from(on);
                building.refresh(game);
            }
            Building::ZebraOutpost if !game.buildings[building].jammed => {
                game.apply_upgrades(&building.definition().upgrades);
                game.buildings[building].jammed = true;
            }
            Building::IvoryTemple => {
                let auto = game.buildings[building].automation.unwrap_or(false);
                let fraction = building.consume(
                    game,
                    &[
                        (Resource::Ivory, if auto { 200.0 } else { 100.0 }),
                        (Resource::Titanium, if auto { 2.0 } else { 0.0 }),
                        (Resource::Alicorn, if auto { 0.00002 } else { 0.0 }),
                    ],
                );
                let mut values = Effects::new();
                for (key, value) in [
                    (Effect::IvoryPerTickCon, if auto { -200.0 } else { -100.0 }),
                    (Effect::MineralsPerTickProd, if auto { 2.0 } else { 1.0 }),
                    (Effect::TitaniumPerTickCon, if auto { -2.0 } else { 0.0 }),
                    (Effect::AlicornPerTickCon, if auto { -0.00002 } else { 0.0 }),
                    (Effect::TMythrilPerTick, if auto { 0.00005 } else { 0.0 }),
                ] {
                    put(&mut values, key, value * fraction);
                }
                put(&mut values, Effect::ManpowerMax, 10.0);
                game.buildings[building].effects = Some(values);
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Deserialize;
    #[derive(Deserialize)]
    struct Fixtures {
        scenarios: Vec<Scenario>,
    }
    #[derive(Deserialize)]
    struct Scenario {
        name: String,
        initial: Game,
        expected: Vec<Expected>,
    }
    #[derive(Deserialize)]
    struct Expected {
        building: Building,
        effects: Effects,
        recalculates_on_change: bool,
    }
    #[test]
    fn building_effects_match_archived_alpha_callbacks() {
        let fixtures: Fixtures =
            serde_json::from_str(include_str!("../tests/fixtures/buildings-alpha-r3.json"))
                .unwrap();
        let mut errors = Vec::new();
        for scenario in fixtures.scenarios {
            for expected in scenario.expected {
                let actual = expected.building.calculate_effects(&scenario.initial);
                let mut game = scenario.initial.clone();
                game.buildings[expected.building].effects = None;
                expected.building.on_change(&mut game);
                assert_eq!(
                    game.buildings[expected.building].effects.is_some(),
                    expected.recalculates_on_change,
                    "{} {} change hook",
                    scenario.name,
                    expected.building.id()
                );
                for key in actual
                    .keys()
                    .chain(expected.effects.keys())
                    .copied()
                    .collect::<std::collections::BTreeSet<_>>()
                {
                    let a = actual.get(&key).copied().unwrap_or(0.0);
                    let b = expected.effects.get(&key).copied().unwrap_or(0.0);
                    if (a - b).abs() > 1e-9_f64.max(b.abs() * 1e-12) {
                        errors.push(format!(
                            "{} {} {}: Rust {a}, alpha {b}",
                            scenario.name,
                            expected.building.id(),
                            key.id()
                        ));
                    }
                }
            }
        }
        assert!(errors.is_empty(), "{}", errors.join("\n"));
    }
}
