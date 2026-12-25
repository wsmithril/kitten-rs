use super::content::{
    Building, BuildingStage, Challenge, ChronoforgeUpgrade, Craft, Effect, Job, Mission, Pact,
    Perk, Planet, Policy, SpaceBuilding, Tech, TranscendenceUpgrade, Upgrade, VoidUpgrade,
    ZebraUpgrade, ZigguratUpgrade,
};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, sync::LazyLock};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Price {
    #[serde(rename = "name")]
    pub resource: super::Resource,
    #[serde(rename = "val")]
    pub amount: f64,
}

/// Static metadata imported from the archived content catalog.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Definition {
    pub name: String,
    pub label: String,
    pub description: String,
    #[serde(rename = "effectDesc")]
    pub effect_description: String,
    pub persists: Option<bool>,
    #[serde(rename = "starDescription")]
    pub star_description: String,
    pub prices: Vec<Price>,
    pub effects: BTreeMap<Effect, f64>,
    pub stages: Vec<Definition>,
    pub unlocks: Unlocks,
    pub upgrades: Option<crate::content::EffectUpdates>,
    #[serde(flatten)]
    pub flags: DefinitionFlags,
    #[serde(flatten)]
    pub numbers: DefinitionNumbers,
    pub blocks: Vec<Policy>,
    #[serde(rename = "requiredLeaderJob")]
    pub required_leader_job: Option<Job>,
    #[serde(rename = "type")]
    pub rarity: Rarity,
    pub tag: Option<ResourceTag>,
}

impl Definition {
    pub fn stage(&self, stage: usize) -> &Self {
        self.stages.get(stage).unwrap_or(self)
    }
    pub fn price_ratio(&self, stage: usize) -> f64 {
        self.stage(stage)
            .numbers
            .price_ratio
            .or(self.numbers.price_ratio)
            .unwrap_or(1.0)
    }
    pub fn unlock_ratio(&self, stage: usize) -> f64 {
        self.stage(stage)
            .numbers
            .unlock_ratio
            .or(self.numbers.unlock_ratio)
            .unwrap_or(0.0)
    }
    pub fn stage_prices(&self, stage: usize) -> &[Price] {
        let active = self.stage(stage);
        if active.prices.is_empty() {
            &self.prices
        } else {
            &active.prices
        }
    }
    pub fn stage_effects(&self, stage: usize) -> &BTreeMap<Effect, f64> {
        let active = self.stage(stage);
        if active.effects.is_empty() {
            &self.effects
        } else {
            &active.effects
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Rarity {
    #[default]
    Common,
    Uncommon,
    Rare,
    Exotic,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ResourceTag {
    BaseMetal,
    Chemist,
    Metallurgist,
}
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct DefinitionFlags {
    pub visible: bool,
    pub transient: bool,
    pub craftable: bool,
    pub is_not_refundable: bool,
    pub ai_can_destroy: bool,
    pub calculate_per_tick: bool,
    pub calculate_per_day: bool,
    pub calculate_on_year: bool,
    pub calculate_per_tick_and_day: bool,
    pub default_unlockable: bool,
    pub default_unlocked: bool,
    pub unlocked: bool,
    pub researched: bool,
    pub unlockable: bool,
    pub stage_unlocked: bool,
    pub blocked: bool,
    pub break_iron_will: bool,
    pub no_stackable: bool,
    pub togglable: Option<bool>,
    pub togglable_on_off: bool,
    pub ignore_bonuses: bool,
    pub is_automation_enabled: Option<bool>,
    pub hidden: bool,
    pub fully_hidden: bool,
    pub special: bool,
    pub is_relation: bool,
    pub reached: bool,
    pub no_stack: bool,
    pub pending: bool,
    pub active: bool,
    pub not_add_deficit: bool,
}
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct DefinitionNumbers {
    pub price_ratio: Option<f64>,
    pub unlock_ratio: Option<f64>,
    pub limit_build: Option<f64>,
    pub progress_handicap: f64,
    pub tier: u32,
    pub faith: f64,
    pub route_days: f64,
    pub route_days_default: f64,
    pub heat: f64,
    pub delay_ticks: u64,
    pub zebra_required: u32,
    pub levi_energy_to_unlock: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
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
    ZebraUpgrade,
}

impl Kind {
    pub const ALL: [Self; 15] = [
        Self::Upgrade,
        Self::Craft,
        Self::Policy,
        Self::Perk,
        Self::Religion,
        Self::Ziggurat,
        Self::Transcendence,
        Self::Pact,
        Self::Mission,
        Self::Planet,
        Self::Space,
        Self::Chronoforge,
        Self::VoidSpace,
        Self::Challenge,
        Self::ZebraUpgrade,
    ];
    pub fn definitions(self) -> &'static [Definition] {
        let c = super::content::catalog();
        match self {
            Self::Upgrade => &c.upgrades,
            Self::Craft => &c.crafts,
            Self::Policy => &c.policies,
            Self::Perk => &c.perks,
            Self::Religion => &c.religion,
            Self::Ziggurat => &c.ziggurat,
            Self::Transcendence => &c.transcendence,
            Self::Pact => &c.pacts,
            Self::Mission => &c.missions,
            Self::Planet => &c.planets,
            Self::Space => &c.space,
            Self::Chronoforge => &c.chronoforge,
            Self::VoidSpace => &c.void_space,
            Self::Challenge => &c.challenges,
            Self::ZebraUpgrade => &c.zebra_upgrades,
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct Catalog {
    pub races: Vec<crate::diplomacy::RaceDefinition>,
    pub baseline: String,
    pub kitten_names: Vec<String>,
    pub kitten_surnames: Vec<String>,
    pub kitten_traits: Vec<Definition>,
    pub base_effects: BTreeMap<Effect, f64>,
    pub science_base_effects: BTreeMap<Effect, f64>,
    pub time_base_effects: BTreeMap<Effect, f64>,
    pub religion_base_effects: BTreeMap<Effect, f64>,
    pub resources: Vec<Definition>,
    pub buildings: Vec<Definition>,
    pub jobs: Vec<Definition>,
    pub techs: Vec<Definition>,
    pub upgrades: Vec<Definition>,
    pub crafts: Vec<Definition>,
    pub policies: Vec<Definition>,
    pub perks: Vec<Definition>,
    pub religion: Vec<Definition>,
    pub ziggurat: Vec<Definition>,
    pub transcendence: Vec<Definition>,
    pub pacts: Vec<Definition>,
    pub missions: Vec<Definition>,
    pub planets: Vec<Definition>,
    pub space: Vec<Definition>,
    pub chronoforge: Vec<Definition>,
    pub void_space: Vec<Definition>,
    pub challenges: Vec<Definition>,
    pub zebra_upgrades: Vec<Definition>,
    pub achievements: Vec<Definition>,
    pub badges: Vec<Definition>,
}

pub(super) static CATALOG: LazyLock<Catalog> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../data/alpha-r3.json"))
        .expect("Bundled alpha content is valid")
});

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Tab {
    Village,
    Science,
    Workshop,
    Time,
    Queue,
    Stats,
    Space,
    Challenges,
}

impl Tab {
    pub const ALL: [Self; 8] = [
        Self::Village,
        Self::Science,
        Self::Workshop,
        Self::Time,
        Self::Queue,
        Self::Stats,
        Self::Space,
        Self::Challenges,
    ];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StageUnlock {
    #[serde(rename = "bld")]
    pub building: Building,
    pub stage: BuildingStage,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Unlocks {
    pub tabs: Vec<Tab>,
    pub policies: Vec<Policy>,
    pub jobs: Vec<Job>,
    pub buildings: Vec<Building>,
    #[serde(rename = "spaceBuilding")]
    pub space_buildings: Vec<SpaceBuilding>,
    pub upgrades: Vec<Upgrade>,
    pub challenges: Vec<Challenge>,
    #[serde(rename = "zebraUpgrades")]
    pub zebra_upgrades: Vec<ZebraUpgrade>,
    #[serde(rename = "voidSpace")]
    pub void_space: Vec<VoidUpgrade>,
    pub crafts: Vec<Craft>,
    #[serde(rename = "tech")]
    pub techs: Vec<Tech>,
    pub stages: Vec<StageUnlock>,
    #[serde(rename = "planet")]
    pub planets: Vec<Planet>,
    pub chronoforge: Vec<ChronoforgeUpgrade>,
    #[serde(rename = "transcendenceUpgrades")]
    pub transcendence: Vec<TranscendenceUpgrade>,
    pub pacts: Vec<Pact>,
    pub perks: Vec<Perk>,
    #[serde(rename = "zigguratUpgrades")]
    pub ziggurat: Vec<ZigguratUpgrade>,
    #[serde(rename = "spaceMission")]
    pub missions: Vec<Mission>,
}
impl Unlocks {
    pub fn is_empty(&self) -> bool {
        self.tabs.is_empty()
            && self.policies.is_empty()
            && self.jobs.is_empty()
            && self.buildings.is_empty()
            && self.space_buildings.is_empty()
            && self.upgrades.is_empty()
            && self.challenges.is_empty()
            && self.zebra_upgrades.is_empty()
            && self.void_space.is_empty()
            && self.crafts.is_empty()
            && self.techs.is_empty()
            && self.stages.is_empty()
            && self.planets.is_empty()
            && self.chronoforge.is_empty()
            && self.transcendence.is_empty()
            && self.pacts.is_empty()
            && self.perks.is_empty()
            && self.ziggurat.is_empty()
            && self.missions.is_empty()
    }
}
