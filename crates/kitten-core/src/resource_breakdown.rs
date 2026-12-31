use crate::{Game, Resource, content::ResourceEffect, math::fix_float};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResourceRateLane {
    Production,
    Consumption,
    JobOutput,
    SpaceMultiplier,
    AutomationMultiplier,
    BuildingAutomation,
    SpaceAutomation,
    SpaceProduction,
    DirectProduction,
}

impl ResourceRateLane {
    pub const ALL: [Self; 9] = [
        Self::Production,
        Self::Consumption,
        Self::JobOutput,
        Self::SpaceMultiplier,
        Self::AutomationMultiplier,
        Self::BuildingAutomation,
        Self::SpaceAutomation,
        Self::SpaceProduction,
        Self::DirectProduction,
    ];

    pub const fn is_multiplier(self) -> bool {
        matches!(self, Self::SpaceMultiplier | Self::AutomationMultiplier)
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Production => "Production",
            Self::Consumption => "Population consumption",
            Self::JobOutput => "Job output",
            Self::SpaceMultiplier => "Space multiplier",
            Self::AutomationMultiplier => "Automation multiplier",
            Self::BuildingAutomation => "Building automation",
            Self::SpaceAutomation => "Space automation",
            Self::SpaceProduction => "Space production",
            Self::DirectProduction => "Direct resource flow",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResourceRateSource {
    BuildingBase,
    SpaceBase,
    SpaceBonus,
    SpaceManufacturing,
    Weather,
    Jobs,
    PopulationScaling,
    ResourceModifier(ResourceEffect),
    Steamworks,
    Paragon,
    Pollution,
    BuildingAutomation,
    Leader,
    Magnetos,
    Reactors,
    SolarRevolution,
    CosmicRadiation,
    DirectBuildingProduction,
    SpaceAutomation,
    ProductionTransfer,
    SpaceProduction,
    CycleFestival,
    DirectResourceFlow,
    Sorrow,
    GlobalPyramids,
    FaithPyramids,
    Kittens,
    LuxuryDemand,
    FestivalDemand,
    HappinessDemand,
}

impl ResourceRateSource {
    pub const fn label(self) -> &'static str {
        match self {
            Self::BuildingBase => "Building base production",
            Self::SpaceBase => "Space base production",
            Self::SpaceBonus => "Space production bonus",
            Self::SpaceManufacturing => "Space manufacturing",
            Self::Weather => "Season and weather",
            Self::Jobs => "Village production",
            Self::PopulationScaling => "Population scaling",
            Self::ResourceModifier(effect) => match effect {
                ResourceEffect::JobRatio => "Job upgrade bonus",
                ResourceEffect::GlobalRatio => "Resource global bonus",
                ResourceEffect::Ratio => "Resource production bonus",
                ResourceEffect::RatioReligion => "Resource religion bonus",
                ResourceEffect::SuperRatio => "Resource upgrade bonus",
                ResourceEffect::PerTickRatio => "Direct flow bonus",
                ResourceEffect::PolicyRatio => "Resource policies",
                ResourceEffect::DemandRatio => "Resource demand modifier",
                _ => "Resource modifier",
            },
            Self::Steamworks => "Steamworks coal modifier",
            Self::Paragon => "Paragon",
            Self::Pollution => "Pollution",
            Self::BuildingAutomation => "Building automated production",
            Self::Leader => "Leader conversion bonus",
            Self::Magnetos => "Magnetos and Steamworks boost",
            Self::Reactors => "Reactor production bonus",
            Self::SolarRevolution => "Solar Revolution",
            Self::CosmicRadiation => "Cosmic radiation",
            Self::DirectBuildingProduction => "Direct building production",
            Self::SpaceAutomation => "Automated space production",
            Self::ProductionTransfer => "Space production transfer",
            Self::SpaceProduction => "Space production",
            Self::CycleFestival => "Cycle and festival effects",
            Self::DirectResourceFlow => "Direct resource flow",
            Self::Sorrow => "Sorrow production bonus",
            Self::GlobalPyramids => "Global pyramid production",
            Self::FaithPyramids => "Pyramid faith production",
            Self::Kittens => "Kitten consumption",
            Self::LuxuryDemand => "Luxury demand",
            Self::FestivalDemand => "Festival luxury demand",
            Self::HappinessDemand => "Happiness and worker consumption",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResourceRateOperation {
    Set,
    Add,
    Multiply,
    Transform,
}

impl ResourceRateOperation {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Set => "Base",
            Self::Add => "Added flow",
            Self::Multiply => "Multiplier",
            Self::Transform => "Adjustment",
        }
    }
}

/// A scalar step in native formula order. Rate lanes use units per tick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ResourceRateStep {
    pub lane: ResourceRateLane,
    pub source: ResourceRateSource,
    pub operation: ResourceRateOperation,
    /// Multiplier operations use a dimensionless input in every lane.
    /// Transform operations store their resulting value as the input.
    pub input: f64,
    pub before: f64,
    pub after: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ResourceRateBreakdown {
    pub resource: Resource,
    pub rate_enabled: bool,
    pub steps: Vec<ResourceRateStep>,
    pub production_per_tick: f64,
    /// Signed population consumption in the current formula projection.
    pub consumption_per_tick: f64,
    pub formula_rate_per_tick: f64,
    /// Current formula after the native rate-enabled gate and float normalization.
    pub projected_rate_per_tick: f64,
    pub cached_rate_per_tick: f64,
    /// Existing conversion cache, including aggregated converter and ambassador flows.
    pub cached_conversion_per_tick: f64,
    /// Current normalized formula plus the existing conversion cache.
    pub projected_total_per_tick: f64,
    pub cached_total_per_tick: f64,
}

impl Game {
    /// Trace the current formula using existing effect and job caches.
    pub fn resource_rate_breakdown(&self, resource: Resource) -> ResourceRateBreakdown {
        let mut steps = Vec::new();
        let (formula_rate_per_tick, production_per_tick, consumption_per_tick) =
            self.trace_resource_rate(resource, &mut |step| steps.push(step));
        let state = &self.resources[resource];
        let rate_enabled = resource.definition().flags.calculate_per_tick;
        let projected_rate_per_tick = if rate_enabled {
            fix_float(formula_rate_per_tick)
        } else {
            0.0
        };
        ResourceRateBreakdown {
            resource,
            rate_enabled,
            steps,
            production_per_tick,
            consumption_per_tick,
            formula_rate_per_tick,
            projected_rate_per_tick,
            cached_rate_per_tick: state.rate,
            cached_conversion_per_tick: state.conversion_rate,
            projected_total_per_tick: projected_rate_per_tick + state.conversion_rate,
            cached_total_per_tick: state.rate + state.conversion_rate,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Building,
        content::{Effect, Upgrade},
    };

    #[test]
    fn trace_replays_each_lane_and_preserves_cached_state() {
        let mut game = Game::default();
        for resource in Resource::ALL {
            for (kind, value) in [
                (ResourceEffect::PerTickBase, 0.35),
                (ResourceEffect::PerTickBaseSpace, 0.12),
                (ResourceEffect::JobRatio, 0.2),
                (ResourceEffect::Ratio, 0.15),
                (ResourceEffect::RatioReligion, 0.08),
                (ResourceEffect::PerTickAutoprod, 0.17),
                (ResourceEffect::PerTickProd, 0.07),
                (ResourceEffect::PerTickAutoprodSpace, 0.03),
                (ResourceEffect::PerTickSpace, 0.02),
                (ResourceEffect::PerTick, 0.05),
                (ResourceEffect::PerTickRatio, 0.1),
                (ResourceEffect::PolicyRatio, -0.05),
            ] {
                if let Some(effect) = resource.effect(kind) {
                    game.effects.insert(effect, value);
                }
            }
            game.resources[resource].job_production = 0.04;
            game.resources[resource].rate = 42.25;
            game.resources[resource].conversion_rate = -0.75;
        }
        for (effect, value) in [
            (Effect::SpaceRatio, 0.3),
            (Effect::MagnetoRatio, 0.2),
            (Effect::MagnetoBoostRatio, 0.15),
            (Effect::ProductionRatio, 0.05),
            (Effect::ProdTransferBonus, 0.25),
            (Effect::BlsProductionBonus, 0.01),
            (Effect::PyramidGlobalProductionRatio, 0.03),
            (Effect::PyramidFaithRatio, 0.04),
        ] {
            game.effects.insert(effect, value);
        }
        game.resources[Resource::Sorrow].amount = 2.0;
        game.items
            .upgrades
            .researched
            .insert(Upgrade::SpaceManufacturing);
        for building in [Building::Magneto, Building::Steamworks, Building::Factory] {
            game.buildings[building].count = 2;
            game.buildings[building].active = 2;
        }
        game.buildings[Building::Factory].effects = Some([(Effect::CraftRatio, 0.05)].into());
        game.buildings[Building::Steamworks].effects =
            Some([(Effect::CoalRatioGlobal, -0.1)].into());
        game.village.add_kitten(7).unwrap();
        game.village.add_kitten(8).unwrap();
        let before = game.clone();
        for resource in Resource::ALL {
            let breakdown = game.resource_rate_breakdown(resource);
            for lane in ResourceRateLane::ALL {
                let mut previous: f64 = 0.0;
                for step in breakdown.steps.iter().filter(|step| step.lane == lane) {
                    if step.operation != ResourceRateOperation::Set {
                        assert_eq!(step.before.to_bits(), previous.to_bits());
                    }
                    let expected = match step.operation {
                        ResourceRateOperation::Set | ResourceRateOperation::Transform => step.input,
                        ResourceRateOperation::Add => step.before + step.input,
                        ResourceRateOperation::Multiply => step.before * step.input,
                    };
                    assert_eq!(step.after.to_bits(), expected.to_bits());
                    previous = step.after;
                }
                if lane == ResourceRateLane::Production {
                    assert_eq!(previous.to_bits(), breakdown.production_per_tick.to_bits());
                } else if lane == ResourceRateLane::Consumption {
                    assert_eq!(previous.to_bits(), breakdown.consumption_per_tick.to_bits());
                }
            }
            assert_eq!(
                breakdown.formula_rate_per_tick.to_bits(),
                game.calculate_resource_rate(resource).to_bits()
            );
            assert_eq!(
                breakdown.formula_rate_per_tick,
                breakdown.production_per_tick + breakdown.consumption_per_tick
            );
            assert_eq!(breakdown.cached_total_per_tick, game.net_rate(resource));
            assert_eq!(breakdown.cached_conversion_per_tick, -0.75);
            assert_eq!(
                breakdown.projected_total_per_tick,
                breakdown.projected_rate_per_tick - 0.75
            );
        }
        assert_eq!(game, before);
    }

    #[test]
    fn consumption_and_penalties_remain_signed_formula_steps() {
        let mut game = Game::default();
        game.village.add_kitten(7).unwrap();
        game.village.add_kitten(8).unwrap();
        game.effects.insert(Effect::CatnipPerTickBase, 3.0);
        game.effects.insert(Effect::CatnipDemandRatio, -0.2);
        game.pollution.effects.catnip_ratio = -0.1;
        let trace = game.resource_rate_breakdown(Resource::Catnip);
        assert_eq!(trace.consumption_per_tick, -1.7 * 0.8);
        let pollution = trace
            .steps
            .iter()
            .find(|step| step.source == ResourceRateSource::Pollution)
            .unwrap();
        assert_eq!(pollution.operation, ResourceRateOperation::Multiply);
        assert_eq!(pollution.input, 0.9);
        assert!(pollution.after < pollution.before);
        assert_eq!(trace.cached_rate_per_tick, 0.0);
        assert_ne!(trace.projected_rate_per_tick, trace.cached_rate_per_tick);
    }

    #[test]
    fn disabled_rate_gate_and_conversion_cache_have_distinct_totals() {
        let resource = Resource::ALL
            .into_iter()
            .find(|resource| !resource.definition().flags.calculate_per_tick)
            .unwrap();
        let mut game = Game::default();
        game.resources[resource].job_production = 0.25;
        game.resources[resource].rate = 1.5;
        game.resources[resource].conversion_rate = -0.5;
        let trace = game.resource_rate_breakdown(resource);
        assert!(!trace.rate_enabled);
        assert_ne!(trace.formula_rate_per_tick, 0.0);
        assert_eq!(trace.projected_rate_per_tick, 0.0);
        assert_eq!(trace.projected_total_per_tick, -0.5);
        assert_eq!(trace.cached_total_per_tick, 1.0);
    }
}
