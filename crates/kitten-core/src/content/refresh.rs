use super::*;
use crate::catalog::StageUnlock;
use serde::{
    Deserialize, Deserializer,
    de::{MapAccess, Visitor},
};
use std::fmt;

macro_rules! effect_updates {
    ($($variant:ident($id:ty) => $name:literal),* $(,)?) => {
        #[derive(Clone, Debug)]
        pub enum EffectUpdate { $($variant(Vec<$id>)),* }
        impl EffectUpdate {
            pub fn is_empty(&self) -> bool { match self { $(Self::$variant(rows) => rows.is_empty()),* } }
        }
        #[derive(Deserialize)]
        enum UpdateKind { $(#[serde(rename = $name)] $variant),* }
        #[derive(Clone, Debug, Default)]
        pub struct EffectUpdates(pub Vec<EffectUpdate>);
        impl<'de> Deserialize<'de> for EffectUpdates {
            fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                struct UpdatesVisitor;
                impl<'de> Visitor<'de> for UpdatesVisitor {
                    type Value = EffectUpdates;
                    fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result { formatter.write_str("ordered effect update groups") }
                    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
                        let mut groups = Vec::new();
                        while let Some(kind) = map.next_key::<UpdateKind>()? {
                            groups.push(match kind { $(UpdateKind::$variant => EffectUpdate::$variant(map.next_value()?)),* });
                        }
                        Ok(EffectUpdates(groups))
                    }
                }
                deserializer.deserialize_map(UpdatesVisitor)
            }
        }
    }
}
effect_updates! {
    Buildings(Building) => "buildings", Policies(Policy) => "policies",
    Upgrades(Upgrade) => "upgrades", Jobs(Job) => "jobs", SpaceBuildings(SpaceBuilding) => "spaceBuilding",
    Challenges(Challenge) => "challenges", VoidSpace(VoidUpgrade) => "voidSpace", Planets(Planet) => "planet",
    Stages(StageUnlock) => "stages", Transcendence(TranscendenceUpgrade) => "transcendenceUpgrades",
    Pacts(Pact) => "pacts", Ziggurat(ZigguratUpgrade) => "zigguratUpgrades",
    Religion(ReligionUpgrade) => "religion", Chronoforge(ChronoforgeUpgrade) => "chronoforge",
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn imported_update_groups_keep_order_and_reject_unknown_content() {
        let groups: EffectUpdates = serde_json::from_str(
            r#"{"upgrades":["bolas"],"policies":["liberty"],"buildings":["hut"]}"#,
        )
        .unwrap();
        assert!(matches!(
            groups.0.as_slice(),
            [
                EffectUpdate::Upgrades(_),
                EffectUpdate::Policies(_),
                EffectUpdate::Buildings(_)
            ]
        ));
        assert!(serde_json::from_str::<EffectUpdates>(r#"{"unknown":[]}"#).is_err());
        assert!(serde_json::from_str::<EffectUpdates>(r#"{"upgrades":["unknown"]}"#).is_err());
    }
}
