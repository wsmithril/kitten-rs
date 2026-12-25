mod ids;
mod refresh;
pub use crate::catalog::{Catalog, Definition, Kind, Price, Rarity, ResourceTag, Tab, Unlocks};
pub use crate::diplomacy::RaceDefinition;
pub use ids::*;
pub use refresh::{EffectUpdate, EffectUpdates};
pub fn catalog() -> &'static Catalog {
    &crate::catalog::CATALOG
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(try_from = "usize", into = "usize")]
pub enum BuildingStage {
    #[default]
    Base,
    Upgraded,
}
impl BuildingStage {
    pub const ALL: [Self; 2] = [Self::Base, Self::Upgraded];
    pub const fn index(self) -> usize {
        self as usize
    }
}
impl From<BuildingStage> for usize {
    fn from(stage: BuildingStage) -> Self {
        stage.index()
    }
}
impl TryFrom<usize> for BuildingStage {
    type Error = &'static str;
    fn try_from(index: usize) -> Result<Self, Self::Error> {
        Self::ALL
            .get(index)
            .copied()
            .ok_or("Unknown building stage.")
    }
}

impl Building {
    pub fn description(self) -> &'static str {
        let definition = self.definition();
        if definition.description.is_empty() {
            &definition.stage(0).description
        } else {
            &definition.description
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EffectKind {
    Capacity,
    Ratio,
    Other,
}

impl Job {
    pub fn skill_bonus(value: f64) -> f64 {
        for (threshold, bonus) in [
            (100.0, 0.0),
            (500.0, 0.0125),
            (1200.0, 0.025),
            (2500.0, 0.045),
            (5000.0, 0.075),
            (9000.0, 0.125),
        ] {
            if value < threshold {
                return bonus;
            }
        }
        0.1875
    }
}
impl Tech {
    pub fn description(self) -> &'static str {
        &self.definition().description
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn catalog_ids_and_prices_are_consistent() {
        assert_eq!(catalog().baseline, "alpha-1.6.1.2-r3");
        assert_eq!(Resource::ALL.len(), catalog().resources.len());
        assert_eq!(KittenTrait::ALL.len(), catalog().kitten_traits.len());
        assert_eq!(catalog().kitten_names.len(), 35);
        assert_eq!(catalog().kitten_surnames.len(), 32);
        assert_eq!(Building::ALL.len(), catalog().buildings.len());
        assert!(serde_json::from_str::<BuildingStage>("2").is_err());
        for resource in Resource::ALL {
            assert_eq!(catalog().resources[resource as usize].name, resource.id());
        }
        for building in Building::ALL {
            assert_eq!(building.definition().name, building.id());
            assert!(building.definition().stages.len() <= BuildingStage::ALL.len());
        }
        for kind in Kind::ALL {
            for row in kind.definitions() {
                assert!(!row.name.is_empty());
                assert!(
                    row.prices
                        .iter()
                        .all(|price| price.amount.is_finite() && price.amount >= 0.0)
                );
            }
        }
    }

    #[test]
    fn typed_definitions_reject_unknown_unlock_targets_and_effects() {
        for json in [
            r#"{"unlocks":{"building":["mine"]}}"#,
            r#"{"unlocks":{"buildings":["mnie"]}}"#,
            r#"{"unlocks":{"upgrades":["mine"]}}"#,
            r#"{"effects":{"scieneMax":10}}"#,
        ] {
            assert!(serde_json::from_str::<Definition>(json).is_err(), "{json}");
        }
        let definition:Definition=serde_json::from_str(r#"{"unlocks":{"buildings":["mine"],"stages":[{"bld":"pasture","stage":1}]},"effects":{"scienceMax":10}}"#).unwrap();
        assert_eq!(definition.unlocks.buildings, [Building::Mine]);
        assert_eq!(definition.unlocks.stages[0].building, Building::Pasture);
        assert_eq!(definition.effects[&Effect::ScienceMax], 10.0);
        let item = Item::Upgrade(Upgrade::MineralAxes);
        assert_eq!(item.definition().name, "mineralAxes");
        assert_eq!(
            serde_json::to_string(&item).unwrap(),
            r#"{"upgrade":"mineralAxes"}"#
        );
        for json in [
            r#"{"purchase":{"craft":"beam"}}"#,
            r#"{"purchase":{"planet":"moon"}}"#,
            r#"{"purchase":{"challenge":"anarchy"}}"#,
        ] {
            assert!(
                serde_json::from_str::<crate::Action>(json).is_err(),
                "{json}"
            );
        }
    }
}
