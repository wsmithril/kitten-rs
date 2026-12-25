use crate::content::ReligionUpgrade;
use crate::content::{
    Achievement, Badge, BuildingStage, Job, Mission, Perk, Policy, Race, Tab, Tech, Upgrade,
    ZebraUpgrade,
};
use crate::queue::QueueSource;
use crate::state::Biome;
use crate::statistics::Statistic;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

macro_rules! flag_set {
    ($name:ident,$id:ty) => {
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
        pub struct $name([u64; <$id>::ALL.len().div_ceil(64)]);
        impl $name {
            pub fn contains(&self, id: $id) -> bool {
                let index = id as usize;
                self.0[index / 64] & (1_u64 << (index % 64)) != 0
            }
            pub fn insert(&mut self, id: $id) -> bool {
                let changed = !self.contains(id);
                let index = id as usize;
                self.0[index / 64] |= 1_u64 << (index % 64);
                changed
            }
            pub fn remove(&mut self, id: $id) -> bool {
                let changed = self.contains(id);
                let index = id as usize;
                self.0[index / 64] &= !(1_u64 << (index % 64));
                changed
            }
            pub fn iter(&self) -> impl Iterator<Item = $id> + '_ {
                <$id>::ALL.into_iter().filter(|id| self.contains(*id))
            }
        }
        impl Extend<$id> for $name {
            fn extend<T: IntoIterator<Item = $id>>(&mut self, iter: T) {
                for id in iter {
                    self.insert(id);
                }
            }
        }
        impl FromIterator<$id> for $name {
            fn from_iter<T: IntoIterator<Item = $id>>(iter: T) -> Self {
                let mut set = Self::default();
                set.extend(iter);
                set
            }
        }
        impl Serialize for $name {
            fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                serializer.collect_seq(self.iter())
            }
        }
        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                Ok(Vec::<$id>::deserialize(deserializer)?.into_iter().collect())
            }
        }
    };
}
flag_set!(ReligionUpgradeSet, ReligionUpgrade);
flag_set!(AchievementSet, Achievement);
flag_set!(BadgeSet, Badge);
flag_set!(StatisticSet, Statistic);
flag_set!(RaceSet, Race);
flag_set!(BiomeSet, Biome);
flag_set!(UpgradeSet, Upgrade);
flag_set!(QueueSourceSet, QueueSource);
flag_set!(PerkSet, Perk);
flag_set!(PolicySet, Policy);
flag_set!(ZebraUpgradeSet, ZebraUpgrade);
flag_set!(TechSet, Tech);
flag_set!(MissionSet, Mission);
flag_set!(JobSet, Job);
flag_set!(TabSet, Tab);
flag_set!(StageSet, BuildingStage);

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn flags_span_word_boundaries_and_round_trip_as_ids() {
        let ids = [0, 63, 64, 127, 128, Upgrade::ALL.len() - 1].map(|index| Upgrade::ALL[index]);
        let mut set = UpgradeSet::default();
        for id in ids {
            assert!(set.insert(id));
            assert!(!set.insert(id));
        }
        for id in Upgrade::ALL {
            assert_eq!(set.contains(id), ids.contains(&id));
        }
        let json = serde_json::to_string(&set).unwrap();
        assert_eq!(serde_json::from_str::<UpgradeSet>(&json).unwrap(), set);
        assert!(set.remove(ids[2]));
        assert!(!set.remove(ids[2]));
        assert!(set.contains(ids[1]) && set.contains(ids[3]));
        assert!(serde_json::from_str::<UpgradeSet>(r#"["mnie"]"#).is_err());
    }
}
