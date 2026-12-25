use crate::{
    ActionError, Game,
    content::{
        Challenge, ChronoforgeUpgrade, Craft, Item, Mission, Pact, Perk, Planet, Policy, Purchase,
        ReligionUpgrade, SpaceBuilding, Tech, TranscendenceUpgrade, Upgrade, VoidUpgrade,
        ZebraUpgrade, ZigguratUpgrade,
    },
    flags::{MissionSet, PerkSet, PolicySet, TechSet, UpgradeSet, ZebraUpgradeSet},
};
use serde::{Deserialize, Serialize};

macro_rules! research_progress {
    ($name:ident,$set:ty,$id:ty,$researched:ident) => {
        #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
        #[serde(deny_unknown_fields)]
        pub struct $name {
            pub unlocked: $set,
            pub $researched: $set,
        }
        impl Default for $name {
            fn default() -> Self {
                Self {
                    unlocked: <$id>::ALL
                        .into_iter()
                        .filter(|id| id.definition().flags.unlocked)
                        .collect(),
                    $researched: <$id>::ALL
                        .into_iter()
                        .filter(|id| id.definition().flags.researched)
                        .collect(),
                }
            }
        }
    };
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Upgrades {
    pub unlocked: UpgradeSet,
    pub researched: UpgradeSet,
    pub effects: crate::upgrades::WorkshopUpgradeEffects,
}
impl Default for Upgrades {
    fn default() -> Self {
        Self {
            unlocked: Upgrade::ALL
                .into_iter()
                .filter(|id| id.definition().flags.unlocked)
                .collect(),
            researched: Upgrade::ALL
                .into_iter()
                .filter(|id| id.definition().flags.researched)
                .collect(),
            effects: Default::default(),
        }
    }
}
research_progress!(Perks, PerkSet, Perk, researched);
research_progress!(ZebraUpgrades, ZebraUpgradeSet, ZebraUpgrade, researched);
research_progress!(Technologies, TechSet, Tech, researched);
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Missions {
    pub unlocked: MissionSet,
    pub statuses: [crate::space::MissionStatus; Mission::ALL.len()],
}
impl Default for Missions {
    fn default() -> Self {
        Self {
            unlocked: Mission::ALL
                .into_iter()
                .filter(|id| id.definition().flags.unlocked)
                .collect(),
            statuses: [crate::space::MissionStatus::Unlaunched; Mission::ALL.len()],
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Policies {
    pub unlocked: PolicySet,
    pub researched: PolicySet,
    pub blocked: PolicySet,
    #[serde(with = "crate::state::fixed_array")]
    pub cached_effects: [Option<crate::state::Effects>; Policy::ALL.len()],
}
impl Default for Policies {
    fn default() -> Self {
        Self {
            unlocked: Default::default(),
            researched: Default::default(),
            blocked: Default::default(),
            cached_effects: std::array::from_fn(|_| None),
        }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CountedState {
    pub unlocked: bool,
    pub count: u32,
    pub active: u32,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VoidSpaceState {
    pub unlocked: bool,
    pub count: i64,
    pub active: i64,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReligiousLevel {
    pub count: u32,
    pub active: u32,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CraftState {
    pub unlocked: bool,
    pub storage_limited: bool,
    pub progress: f64,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChallengeState {
    pub unlocked: bool,
    pub pending: bool,
    pub active: bool,
    pub completions: u32,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlanetState {
    pub unlocked: bool,
    pub reached: bool,
    pub route_days: f64,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ZigguratState {
    pub unlocked: bool,
    pub count: u32,
    pub active: u32,
    pub jammed: bool,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChronoforgeState {
    pub unlocked: bool,
    pub count: u32,
    pub active: u32,
    pub heat: f64,
    pub delay_ticks: u64,
    pub automation: Option<bool>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Progression {
    pub upgrades: Upgrades,
    pub perks: Perks,
    pub policies: Policies,
    pub zebra_upgrades: ZebraUpgrades,
    pub missions: Missions,
    #[serde(with = "crate::state::fixed_array")]
    pub crafts: [CraftState; Craft::ALL.len()],
    #[serde(with = "crate::state::fixed_array")]
    pub religion: [ReligiousLevel; ReligionUpgrade::ALL.len()],
    #[serde(with = "crate::state::fixed_array")]
    pub ziggurat: [ZigguratState; ZigguratUpgrade::ALL.len()],
    #[serde(with = "crate::state::fixed_array")]
    pub transcendence: [CountedState; TranscendenceUpgrade::ALL.len()],
    #[serde(with = "crate::state::fixed_array")]
    pub pacts: [CountedState; Pact::ALL.len()],
    #[serde(with = "crate::state::fixed_array")]
    pub planets: [PlanetState; Planet::ALL.len()],
    #[serde(with = "crate::state::fixed_array")]
    pub space: [CountedState; SpaceBuilding::ALL.len()],
    #[serde(with = "crate::state::fixed_array")]
    pub chronoforge: [ChronoforgeState; ChronoforgeUpgrade::ALL.len()],
    #[serde(with = "crate::state::fixed_array")]
    pub void_space: [VoidSpaceState; VoidUpgrade::ALL.len()],
    #[serde(with = "crate::state::fixed_array")]
    pub challenges: [ChallengeState; Challenge::ALL.len()],
}
impl Default for Progression {
    fn default() -> Self {
        Self {
            upgrades: Upgrades::default(),
            perks: Perks::default(),
            policies: Policies::default(),
            zebra_upgrades: ZebraUpgrades::default(),
            missions: Missions::default(),
            crafts: std::array::from_fn(|i| CraftState {
                unlocked: Craft::ALL[i].definition().flags.unlocked,
                ..CraftState::default()
            }),
            religion: [ReligiousLevel::default(); ReligionUpgrade::ALL.len()],
            ziggurat: std::array::from_fn(|i| ZigguratState {
                unlocked: ZigguratUpgrade::ALL[i].definition().flags.unlocked,
                ..ZigguratState::default()
            }),
            transcendence: std::array::from_fn(|i| CountedState {
                unlocked: TranscendenceUpgrade::ALL[i].definition().flags.unlocked,
                ..CountedState::default()
            }),
            pacts: std::array::from_fn(|i| CountedState {
                unlocked: Pact::ALL[i].definition().flags.unlocked,
                ..CountedState::default()
            }),
            planets: std::array::from_fn(|i| PlanetState {
                unlocked: Planet::ALL[i].definition().flags.unlocked,
                route_days: Planet::ALL[i].definition().numbers.route_days,
                ..PlanetState::default()
            }),
            space: std::array::from_fn(|i| CountedState {
                unlocked: SpaceBuilding::ALL[i].definition().flags.unlocked,
                ..CountedState::default()
            }),
            chronoforge: std::array::from_fn(|i| ChronoforgeState {
                unlocked: ChronoforgeUpgrade::ALL[i].definition().flags.unlocked,
                automation: ChronoforgeUpgrade::ALL[i]
                    .definition()
                    .flags
                    .is_automation_enabled,
                ..ChronoforgeState::default()
            }),
            void_space: std::array::from_fn(|i| VoidSpaceState {
                unlocked: VoidUpgrade::ALL[i].definition().flags.unlocked,
                ..VoidSpaceState::default()
            }),
            challenges: std::array::from_fn(|i| ChallengeState {
                unlocked: Challenge::ALL[i].definition().flags.unlocked,
                ..ChallengeState::default()
            }),
        }
    }
}

pub trait UnlockProgress: Copy {
    fn is_unlocked(self, game: &Game) -> bool;
}
pub trait UnlockTarget: Copy {
    fn unlock(self, state: &mut Progression);
}
pub trait ItemProgress: Copy {
    type Count: Copy + Ord + From<u32>;
    fn count(self, state: &Progression) -> Self::Count;
    fn is_researched(self, state: &Progression) -> bool {
        self.count(state) > Self::Count::from(0)
    }
    fn active_count(self, state: &Progression) -> Self::Count {
        self.count(state)
    }
    fn is_blocked(self, _state: &Progression) -> bool {
        false
    }
}
pub trait PurchaseProgress: ItemProgress {
    fn record_purchase(self, state: &mut Progression) -> Result<(), ActionError>;
}
macro_rules! research_behavior {
    ($id:ty,$field:ident,$researched:ident) => {
        impl UnlockProgress for $id {
            fn is_unlocked(self, game: &Game) -> bool {
                let state = &game.items;
                state.$field.unlocked.contains(self)
            }
        }
        impl UnlockTarget for $id {
            fn unlock(self, state: &mut Progression) {
                state.$field.unlocked.insert(self);
            }
        }
        impl ItemProgress for $id {
            type Count = u32;
            fn count(self, state: &Progression) -> u32 {
                u32::from(state.$field.$researched.contains(self))
            }
        }
        impl PurchaseProgress for $id {
            fn record_purchase(self, state: &mut Progression) -> Result<(), ActionError> {
                state.$field.$researched.insert(self);
                Ok(())
            }
        }
    };
}
research_behavior!(Upgrade, upgrades, researched);
research_behavior!(Perk, perks, researched);
research_behavior!(ZebraUpgrade, zebra_upgrades, researched);
impl UnlockProgress for Mission {
    fn is_unlocked(self, game: &Game) -> bool {
        game.items.missions.unlocked.contains(self)
    }
}
impl UnlockTarget for Mission {
    fn unlock(self, state: &mut Progression) {
        state.missions.unlocked.insert(self);
    }
}
impl ItemProgress for Mission {
    type Count = u32;
    fn count(self, state: &Progression) -> u32 {
        u32::from(state.missions.statuses[self as usize] != crate::space::MissionStatus::Unlaunched)
    }
    fn active_count(self, state: &Progression) -> u32 {
        u32::from(state.missions.statuses[self as usize] == crate::space::MissionStatus::Complete)
    }
}
impl PurchaseProgress for Mission {
    fn record_purchase(self, state: &mut Progression) -> Result<(), ActionError> {
        state.missions.statuses[self as usize] = crate::space::MissionStatus::Travelling;
        Ok(())
    }
}
impl UnlockProgress for Policy {
    fn is_unlocked(self, game: &Game) -> bool {
        let state = &game.items;
        state.policies.unlocked.contains(self)
    }
}
impl UnlockTarget for Policy {
    fn unlock(self, state: &mut Progression) {
        state.policies.unlocked.insert(self);
    }
}
impl ItemProgress for Policy {
    type Count = u32;
    fn count(self, state: &Progression) -> u32 {
        u32::from(state.policies.researched.contains(self))
    }
    fn is_blocked(self, state: &Progression) -> bool {
        state.policies.blocked.contains(self)
    }
}
impl PurchaseProgress for Policy {
    fn record_purchase(self, state: &mut Progression) -> Result<(), ActionError> {
        state.policies.researched.insert(self);
        Ok(())
    }
}

macro_rules! counted_behavior {
    ($id:ty,$field:ident,$count:ty) => {
        impl UnlockProgress for $id {
            fn is_unlocked(self, game: &Game) -> bool {
                let state = &game.items;
                state.$field[self as usize].unlocked
            }
        }
        impl UnlockTarget for $id {
            fn unlock(self, state: &mut Progression) {
                state.$field[self as usize].unlocked = true;
            }
        }
        impl ItemProgress for $id {
            type Count = $count;
            fn count(self, state: &Progression) -> $count {
                state.$field[self as usize].count
            }
            fn active_count(self, state: &Progression) -> $count {
                state.$field[self as usize].active
            }
        }
        impl PurchaseProgress for $id {
            fn record_purchase(self, state: &mut Progression) -> Result<(), ActionError> {
                let row = &mut state.$field[self as usize];
                let count = row.count.checked_add(1).ok_or(ActionError::ItemLimit)?;
                let active = row.active.checked_add(1).ok_or(ActionError::ItemLimit)?;
                row.count = count;
                row.active = active;
                Ok(())
            }
        }
    };
}
impl UnlockProgress for ReligionUpgrade {
    fn is_unlocked(self, game: &Game) -> bool {
        game.religion_upgrade_visible(self)
    }
}
impl ItemProgress for ReligionUpgrade {
    type Count = u32;
    fn count(self, state: &Progression) -> u32 {
        state.religion[self as usize].count
    }
    fn active_count(self, state: &Progression) -> u32 {
        state.religion[self as usize].active
    }
}
impl PurchaseProgress for ReligionUpgrade {
    fn record_purchase(self, state: &mut Progression) -> Result<(), ActionError> {
        let row = &mut state.religion[self as usize];
        let count = row.count.checked_add(1).ok_or(ActionError::ItemLimit)?;
        let active = row.active.checked_add(1).ok_or(ActionError::ItemLimit)?;
        row.count = count;
        row.active = active;
        Ok(())
    }
}
counted_behavior!(ZigguratUpgrade, ziggurat, u32);
counted_behavior!(TranscendenceUpgrade, transcendence, u32);
counted_behavior!(Pact, pacts, u32);
counted_behavior!(SpaceBuilding, space, u32);
counted_behavior!(ChronoforgeUpgrade, chronoforge, u32);
counted_behavior!(VoidUpgrade, void_space, i64);
impl UnlockProgress for Craft {
    fn is_unlocked(self, game: &Game) -> bool {
        let state = &game.items;
        state.crafts[self as usize].unlocked
    }
}
impl UnlockTarget for Craft {
    fn unlock(self, state: &mut Progression) {
        state.crafts[self as usize].unlocked = true;
    }
}
impl UnlockProgress for Planet {
    fn is_unlocked(self, game: &Game) -> bool {
        let state = &game.items;
        state.planets[self as usize].unlocked
    }
}
impl UnlockTarget for Planet {
    fn unlock(self, state: &mut Progression) {
        state.planets[self as usize].unlocked = true;
    }
}
impl UnlockProgress for Challenge {
    fn is_unlocked(self, game: &Game) -> bool {
        let state = &game.items;
        state.challenges[self as usize].unlocked
    }
}
impl UnlockTarget for Challenge {
    fn unlock(self, state: &mut Progression) {
        state.challenges[self as usize].unlocked = true;
    }
}
macro_rules! delegate_unlocks {
    ($target:ty; $($variant:ident),+)=>{impl UnlockProgress for $target {
        fn is_unlocked(self,game:&Game)->bool {match self {$(Self::$variant(id)=>id.is_unlocked(game),)+}}


    }}
}
delegate_unlocks!(Item;
    Upgrade,
    Craft,
    Policy,
    Perk,
    Religion,
    Ziggurat,
    Transcendence,
    Pact,
    Mission,
    Planet,
    Space,
    Chronoforge,
    VoidSpace,
    Challenge,
    ZebraUpgrade
);

delegate_unlocks!(Purchase;Upgrade,Policy,Perk,Religion,Ziggurat,Transcendence,Pact,Mission,Space,Chronoforge,VoidSpace,ZebraUpgrade);
impl ItemProgress for Purchase {
    type Count = i64;
    fn count(self, state: &Progression) -> i64 {
        match self {
            Self::Upgrade(id) => id.count(state).into(),
            Self::Policy(id) => id.count(state).into(),
            Self::Perk(id) => id.count(state).into(),
            Self::Religion(id) => id.count(state).into(),
            Self::Ziggurat(id) => id.count(state).into(),
            Self::Transcendence(id) => id.count(state).into(),
            Self::Pact(id) => id.count(state).into(),
            Self::Mission(id) => id.count(state).into(),
            Self::Space(id) => id.count(state).into(),
            Self::Chronoforge(id) => id.count(state).into(),
            Self::VoidSpace(id) => id.count(state),
            Self::ZebraUpgrade(id) => id.count(state).into(),
        }
    }
    fn active_count(self, state: &Progression) -> i64 {
        match self {
            Self::Upgrade(id) => id.active_count(state).into(),
            Self::Policy(id) => id.active_count(state).into(),
            Self::Perk(id) => id.active_count(state).into(),
            Self::Religion(id) => id.active_count(state).into(),
            Self::Ziggurat(id) => id.active_count(state).into(),
            Self::Transcendence(id) => id.active_count(state).into(),
            Self::Pact(id) => id.active_count(state).into(),
            Self::Mission(id) => id.active_count(state).into(),
            Self::Space(id) => id.active_count(state).into(),
            Self::Chronoforge(id) => id.active_count(state).into(),
            Self::VoidSpace(id) => id.active_count(state),
            Self::ZebraUpgrade(id) => id.active_count(state).into(),
        }
    }
    fn is_blocked(self, state: &Progression) -> bool {
        match self {
            Self::Policy(id) => id.is_blocked(state),
            _ => false,
        }
    }
}
impl PurchaseProgress for Purchase {
    fn record_purchase(self, state: &mut Progression) -> Result<(), ActionError> {
        match self {
            Self::Upgrade(id) => id.record_purchase(state),
            Self::Policy(id) => id.record_purchase(state),
            Self::Perk(id) => id.record_purchase(state),
            Self::Religion(id) => id.record_purchase(state),
            Self::Ziggurat(id) => id.record_purchase(state),
            Self::Transcendence(id) => id.record_purchase(state),
            Self::Pact(id) => id.record_purchase(state),
            Self::Mission(id) => id.record_purchase(state),
            Self::Space(id) => id.record_purchase(state),
            Self::Chronoforge(id) => id.record_purchase(state),
            Self::VoidSpace(id) => id.record_purchase(state),
            Self::ZebraUpgrade(id) => id.record_purchase(state),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn research_and_counted_progress_share_behavior_and_keep_their_state() {
        let mut state = Progression::default();
        let perk = Perk::Engeneering;
        assert!(perk.is_unlocked(&Game::default()));
        assert!(!perk.is_researched(&state));
        perk.record_purchase(&mut state).unwrap();
        assert!(perk.is_researched(&state));
        assert_eq!(perk.count(&state), 1);

        let upgrade = ReligionUpgrade::ALL[0];

        upgrade.record_purchase(&mut state).unwrap();
        upgrade.record_purchase(&mut state).unwrap();
        assert_eq!(upgrade.count(&state), 2);
        assert_eq!(upgrade.active_count(&state), 2);
        state.religion[upgrade as usize].count = u32::MAX;
        let original = state.clone();
        assert_eq!(
            upgrade.record_purchase(&mut state),
            Err(ActionError::ItemLimit)
        );
        assert_eq!(state, original);
    }
}
