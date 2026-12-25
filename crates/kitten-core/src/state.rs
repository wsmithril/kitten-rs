use crate::content::{
    Building, BuildingStage, Craft, Effect, Job, KittenTrait, Resource, ResourceEffect, catalog,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::ops::{Index, IndexMut};

pub use crate::progress::{Progression, Technologies as Research};
pub type Effects = BTreeMap<Effect, f64>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Biome {
    Village,
    Plains,
    Hills,
    Forest,
    BoneForest,
    RainForest,
    Mountain,
    Volcano,
    Desert,
    BloodDesert,
    Swamp,
    Cath,
    Redmoon,
}
impl Biome {
    pub const ALL: [Self; 13] = [
        Self::Village,
        Self::Plains,
        Self::Hills,
        Self::Forest,
        Self::BoneForest,
        Self::RainForest,
        Self::Mountain,
        Self::Volcano,
        Self::Desert,
        Self::BloodDesert,
        Self::Swamp,
        Self::Cath,
        Self::Redmoon,
    ];
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ResourceState {
    pub amount: f64,
    pub capacity: Option<f64>,
    pub rate: f64,
    pub conversion_rate: f64,
    pub job_production: f64,
    pub unlocked: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Resources(#[serde(with = "fixed_array")] [ResourceState; Resource::ALL.len()]);
impl Default for Resources {
    fn default() -> Self {
        Self(std::array::from_fn(|index| {
            let resource = Resource::ALL[index];
            let capacity = resource
                .effect(ResourceEffect::Max)
                .and_then(|effect| catalog().base_effects.get(&effect))
                .copied()
                .filter(|capacity| *capacity > 0.0);
            ResourceState {
                capacity,
                ..ResourceState::default()
            }
        }))
    }
}
impl Index<Resource> for Resources {
    type Output = ResourceState;
    fn index(&self, id: Resource) -> &Self::Output {
        &self.0[id as usize]
    }
}
impl IndexMut<Resource> for Resources {
    fn index_mut(&mut self, id: Resource) -> &mut Self::Output {
        &mut self.0[id as usize]
    }
}
impl Resources {
    pub fn iter(&self) -> impl Iterator<Item = &ResourceState> {
        self.0.iter()
    }
    pub fn iter_mut(&mut self) -> impl Iterator<Item = &mut ResourceState> {
        self.0.iter_mut()
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BuildingState {
    pub count: u32,
    pub active: u32,
    pub unlocked: bool,
    pub available: bool,
    pub stage: BuildingStage,
    pub unlocked_stages: crate::flags::StageSet,
    pub conversion: f64,
    pub automation: Option<bool>,
    pub jammed: bool,
    pub effects: Option<Effects>,
}
impl Default for BuildingState {
    fn default() -> Self {
        Self {
            count: 0,
            active: 0,
            unlocked: false,
            available: false,
            stage: BuildingStage::Base,
            unlocked_stages: Default::default(),
            conversion: 1.0,
            automation: None,
            jammed: false,
            effects: None,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Buildings(#[serde(with = "fixed_array")] [BuildingState; Building::ALL.len()]);
impl Default for Buildings {
    fn default() -> Self {
        Self(std::array::from_fn(|index| BuildingState {
            available: catalog().buildings[index].flags.default_unlockable,
            unlocked_stages: catalog().buildings[index]
                .stages
                .iter()
                .enumerate()
                .filter(|(_, stage)| stage.flags.stage_unlocked)
                .map(|(index, _)| BuildingStage::ALL[index])
                .collect(),
            ..BuildingState::default()
        }))
    }
}
impl Index<Building> for Buildings {
    type Output = BuildingState;
    fn index(&self, id: Building) -> &Self::Output {
        &self.0[id as usize]
    }
}
impl IndexMut<Building> for Buildings {
    fn index_mut(&mut self, id: Building) -> &mut Self::Output {
        &mut self.0[id as usize]
    }
}
impl Buildings {
    pub fn iter(&self) -> impl Iterator<Item = &BuildingState> {
        self.0.iter()
    }
    pub fn iter_mut(&mut self) -> impl Iterator<Item = &mut BuildingState> {
        self.0.iter_mut()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct KittenId(pub u64);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Leadership {
    #[default]
    Vacant,
    Appointed(KittenId),
    Retained(KittenId),
}
impl Leadership {
    pub fn kitten(self) -> Option<KittenId> {
        match self {
            Self::Vacant => None,
            Self::Appointed(id) | Self::Retained(id) => Some(id),
        }
    }
    pub fn is_appointed(self, id: KittenId) -> bool {
        self == Self::Appointed(id)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Village {
    pub loadouts: crate::loadouts::Loadouts,
    pub had_hunters: bool,
    pub fauna: crate::flags::BiomeSet,
    pub food_advisor_rate: f64,
    pub next_kitten_id: u64,
    pub leader: Leadership,
    pub housing_limit: i64,
    pub base_housing_limit: i64,
    pub happiness: f64,
    pub kittens: Vec<crate::Kitten>,
    pub growth_progress: f64,
    pub death_timeout: i32,
    pub dead_kittens: u64,
    pub unlocked_jobs: crate::flags::JobSet,
    pub engineer_production: [f64; Craft::ALL.len()],
}
impl Default for Village {
    fn default() -> Self {
        Self {
            loadouts: Default::default(),
            had_hunters: false,
            fauna: Default::default(),
            food_advisor_rate: 0.0,
            next_kitten_id: 0,
            leader: Leadership::Vacant,
            housing_limit: 0,
            base_housing_limit: 0,
            happiness: 1.0,
            kittens: Vec::new(),
            growth_progress: 0.0,
            death_timeout: 0,
            dead_kittens: 0,
            engineer_production: [0.0; Craft::ALL.len()],
            unlocked_jobs: Job::ALL
                .into_iter()
                .filter(|id| id.definition().flags.default_unlocked)
                .collect(),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorkshopCapacities {
    pub oil: f64,
    pub science: f64,
    pub culture: f64,
    pub faith: f64,
}
impl Village {
    pub fn add_kitten(&mut self, seed: u32) -> Option<KittenId> {
        let next = self.next_kitten_id.checked_add(1)?;
        let id = KittenId(self.next_kitten_id);
        self.kittens.push(Kitten::from_seed(id, seed));
        self.next_kitten_id = next;
        Some(id)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pollution {
    pub housing_price_penalty: u32,
    pub amount: f64,
    pub per_tick: f64,
    pub effects: PollutionEffects,
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PollutionEffects {
    pub catnip_ratio: f64,
    pub happiness: f64,
    pub arrival_slowdown: f64,
    pub solar_revolution_ratio: f64,
    pub dissipation_ratio: f64,
}
impl Default for PollutionEffects {
    fn default() -> Self {
        Self {
            catnip_ratio: 0.0,
            happiness: 0.0,
            arrival_slowdown: 0.0,
            solar_revolution_ratio: 0.0,
            dissipation_ratio: 1e-7,
        }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Energy {
    pub production: f64,
    pub consumption: f64,
}

pub(crate) mod fixed_array {
    use serde::{Deserialize, Deserializer, Serialize, Serializer, de};
    pub fn serialize<T: Serialize, S: Serializer, const N: usize>(
        values: &[T; N],
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        values.as_slice().serialize(serializer)
    }
    pub fn deserialize<'de, T: Deserialize<'de>, D: Deserializer<'de>, const N: usize>(
        deserializer: D,
    ) -> Result<[T; N], D::Error> {
        let values = Vec::<T>::deserialize(deserializer)?;
        values.try_into().map_err(|values: Vec<T>| {
            de::Error::invalid_length(
                values.len(),
                &format!("exactly {N} baseline entries").as_str(),
            )
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FurColor {
    DarkBrown,
    Golden,
    Black,
    Auburn,
    White,
    Cream,
}
impl FurColor {
    pub const ALL: [Self; 6] = [
        Self::DarkBrown,
        Self::Golden,
        Self::Black,
        Self::Auburn,
        Self::White,
        Self::Cream,
    ];
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FurPattern {
    Tabby,
    Torbie,
    Calico,
    Spotted,
}
impl FurPattern {
    pub const ALL: [Self; 4] = [Self::Tabby, Self::Torbie, Self::Calico, Self::Spotted];
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KittenRarity {
    Uncommon,
    Rare,
    Exceptional,
}
impl KittenRarity {
    pub const ALL: [Self; 3] = [Self::Uncommon, Self::Rare, Self::Exceptional];
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Kitten {
    pub id: KittenId,
    pub name: String,
    pub surname: String,
    pub aptitude: KittenTrait,
    pub age: u16,
    pub fur_color: Option<FurColor>,
    pub fur_pattern: Option<FurPattern>,
    pub rarity: Option<KittenRarity>,
    pub rank: u32,
    pub favorite: bool,
    pub job: Option<Job>,
    pub experience: f64,
    pub engineer_specialty: Option<Craft>,
    pub skills: [f64; Job::ALL.len()],
}

impl Default for Kitten {
    fn default() -> Self {
        Self::from_seed(KittenId(0), 0)
    }
}
impl Kitten {
    pub fn from_seed(id: KittenId, seed: u32) -> Self {
        let mut state = u64::from(seed.min(999999)) + 1;
        let mut rand = |ratio: usize| {
            state = state * 16807 % 2147483647;
            (((state - 1) as f64 / 2147483646.0) * ratio as f64).floor() as usize
        };
        let data = catalog();
        let name = data.kitten_names[rand(data.kitten_names.len())].clone();
        let surname = data.kitten_surnames[rand(data.kitten_surnames.len())].clone();
        let aptitude = KittenTrait::ALL[rand(KittenTrait::ALL.len())];
        let mut age = 5 + rand(10);
        if rand(100) < 30 {
            age += rand(30);
        }
        let mut fur_color = None;
        let mut fur_pattern = None;
        if rand(100) <= 10 {
            fur_color = Some(FurColor::ALL[rand(6)]);
            if rand(100) <= 10 {
                fur_pattern = Some(FurPattern::ALL[rand(4)]);
            }
        }
        let mut rarity = None;
        if rand(100) <= 5 {
            let mut level = rand(2);
            if rand(100) <= 10 {
                level += 1;
            }
            rarity = Some(KittenRarity::ALL[level]);
        }
        Self {
            id,
            name,
            surname,
            aptitude,
            age: age as u16,
            fur_color,
            fur_pattern,
            rarity,
            rank: 0,
            favorite: false,
            job: None,
            experience: 0.0,
            engineer_specialty: None,
            skills: [0.0; Job::ALL.len()],
        }
    }
}
