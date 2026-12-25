//! Interchange with the archived hosted alpha's version 15 web saves.
use crate::content::{
    Achievement, Badge, BuildingStage, Challenge, ChronoforgeUpgrade, Craft, Job, KittenTrait,
    Mission, Pact, Perk, Planet, Policy, Purchase, Race, ReligionUpgrade, Resource, SpaceBuilding,
    Tech, TranscendenceUpgrade, Upgrade, VoidUpgrade, ZebraUpgrade, ZigguratUpgrade,
};
use crate::{
    Building, Game, Kitten, KittenId, Leadership, ReligionBehavior, ResearchBehavior, Season,
    StateError, Weather,
};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, fmt, num::NonZeroU64};

const MAX_BYTES: usize = 16 * 1024 * 1024;
const WEB_VERSION: u32 = 15;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WebSaveNotice {
    BaselineInterpretation,
    WebPresentationPreferences,
    RuntimeStateRebuilt,
    PendingChallengesCleared,
    PauseCleared,
    FurnaceAutomationStopped,
    KittenIdentifiersReassigned,
    KittenPrecisionOnWebSave,
    ZeroLoadoutWeightsOmitted,
}
impl fmt::Display for WebSaveNotice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::BaselineInterpretation => "Version 15 saves are interpreted using the archived alpha 1.6.1.2 rev 3 rules; the web format does not identify its host or revision.",
            Self::WebPresentationPreferences => "Web presentation preferences use the local frontend's settings.",
            Self::RuntimeStateRebuilt => "Web loading rebuilds effect caches and resets frame phase, observations, fauna, undo history and transient trade state.",
            Self::PendingChallengesCleared => "Pending challenges are not stored in web saves.",
            Self::PauseCleared => "Web saves load with time unpaused.",
            Self::FurnaceAutomationStopped => "Web saves load with Blast Furnace automation stopped.",
            Self::KittenIdentifiersReassigned => "Web saves assign local kitten identifiers in population and reserve order.",
            Self::KittenPrecisionOnWebSave => "Subsequent saves in the web game round kitten skills and experience to one decimal place.",
            Self::ZeroLoadoutWeightsOmitted => "Web saves omit zero weight loadout entries, which can affect leader job filtering after reload.",
        })
    }
}
#[derive(Debug)]
pub enum InteropError {
    TooLarge,
    InvalidCompression,
    Json(serde_json::Error),
    UnsupportedVersion(u32),
    UnsupportedState(&'static str),
    InvalidState(StateError),
}
impl fmt::Display for InteropError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooLarge => f.write_str("Web save exceeds 16 MiB."),
            Self::InvalidCompression => f.write_str("Invalid or truncated LZ-String web save."),
            Self::Json(error) => write!(f, "Invalid web save JSON: {error}"),
            Self::UnsupportedVersion(version) => {
                write!(f, "Unsupported web save version {version}; expected 15.")
            }
            Self::UnsupportedState(message) => write!(f, "Unsupported web save state: {message}"),
            Self::InvalidState(error) => write!(f, "Invalid imported game: {error}"),
        }
    }
}
impl std::error::Error for InteropError {}
impl From<serde_json::Error> for InteropError {
    fn from(value: serde_json::Error) -> Self {
        Self::Json(value)
    }
}
#[derive(Clone, Debug)]
pub struct WebImport {
    pub game: Game,
    pub notices: Vec<WebSaveNotice>,
}
#[derive(Clone, Debug)]
pub struct WebExport {
    pub data: String,
    pub notices: Vec<WebSaveNotice>,
}

mod lz {
    use super::{BTreeMap, InteropError, MAX_BYTES};
    const BASE64: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/=";
    struct Writer {
        width: u8,
        value: u16,
        occupied: u8,
        output: Vec<u16>,
    }
    impl Writer {
        fn new(width: u8) -> Self {
            Self {
                width,
                value: 0,
                occupied: 0,
                output: Vec::new(),
            }
        }
        fn write(&mut self, mut value: usize, bits: u8) {
            for _ in 0..bits {
                self.value = (self.value << 1) | (value as u16 & 1);
                value >>= 1;
                self.occupied += 1;
                if self.occupied == self.width {
                    self.output.push(self.value);
                    self.value = 0;
                    self.occupied = 0;
                }
            }
        }
        fn finish(mut self) -> Vec<u16> {
            loop {
                self.write(0, 1);
                if self.occupied == 0 {
                    return self.output;
                }
            }
        }
    }
    fn emit(
        word: &[u16],
        dictionary: &BTreeMap<Vec<u16>, usize>,
        pending: &mut std::collections::BTreeSet<Vec<u16>>,
        writer: &mut Writer,
        remaining: &mut usize,
        bits: &mut u8,
    ) {
        if pending.remove(word) {
            let value = usize::from(word[0]);
            writer.write(usize::from(value >= 256), *bits);
            writer.write(value, if value < 256 { 8 } else { 16 });
            *remaining -= 1;
            if *remaining == 0 {
                *remaining = 1 << *bits;
                *bits += 1;
            }
        } else {
            writer.write(dictionary[word], *bits);
        }
        *remaining -= 1;
        if *remaining == 0 {
            *remaining = 1 << *bits;
            *bits += 1;
        }
    }
    pub(super) fn base64(text: &str) -> String {
        let mut dictionary = BTreeMap::new();
        let mut pending = std::collections::BTreeSet::new();
        let (mut next, mut remaining, mut bits) = (3, 2, 2);
        let mut writer = Writer::new(6);
        let mut word = Vec::new();
        for unit in text.encode_utf16() {
            let character = vec![unit];
            if !dictionary.contains_key(&character) {
                dictionary.insert(character.clone(), next);
                next += 1;
                pending.insert(character);
            }
            let mut combined = word.clone();
            combined.push(unit);
            if dictionary.contains_key(&combined) {
                word = combined;
            } else {
                emit(
                    &word,
                    &dictionary,
                    &mut pending,
                    &mut writer,
                    &mut remaining,
                    &mut bits,
                );
                dictionary.insert(combined, next);
                next += 1;
                word = vec![unit];
            }
        }
        if !word.is_empty() {
            emit(
                &word,
                &dictionary,
                &mut pending,
                &mut writer,
                &mut remaining,
                &mut bits,
            );
        }
        writer.write(2, bits);
        let mut result: String = writer
            .finish()
            .into_iter()
            .map(|unit| BASE64[unit as usize] as char)
            .collect();
        while !result.len().is_multiple_of(4) {
            result.push('=');
        }
        result
    }
    struct Reader {
        data: Vec<u16>,
        width: u8,
        index: usize,
        used: u8,
    }
    impl Reader {
        fn read(&mut self, bits: u8) -> Result<usize, InteropError> {
            if bits > usize::BITS as u8 {
                return Err(InteropError::InvalidCompression);
            }
            let mut result = 0;
            for shift in 0..bits {
                let unit = *self
                    .data
                    .get(self.index)
                    .ok_or(InteropError::InvalidCompression)?;
                result |= usize::from(unit >> (self.width - self.used - 1) & 1) << shift;
                self.used += 1;
                if self.used == self.width {
                    self.used = 0;
                    self.index += 1;
                }
            }
            Ok(result)
        }
    }
    fn decompress(data: Vec<u16>, width: u8) -> Result<String, InteropError> {
        let mut reader = Reader {
            data,
            width,
            index: 0,
            used: 0,
        };
        let first = match reader.read(2)? {
            0 => reader.read(8)?,
            1 => reader.read(16)?,
            2 => return Ok(String::new()),
            _ => return Err(InteropError::InvalidCompression),
        };
        let mut word = vec![first as u16];
        let mut dictionary = vec![Vec::new(), Vec::new(), Vec::new(), word.clone()];
        let mut output = word.clone();
        let (mut remaining, mut bits) = (4_usize, 3_u8);
        let mut dictionary_units = 1;
        loop {
            let mut code = reader.read(bits)?;
            if code < 2 {
                let character = reader.read(if code == 0 { 8 } else { 16 })? as u16;
                dictionary.push(vec![character]);
                dictionary_units += 1;
                code = dictionary.len() - 1;
                remaining -= 1;
            } else if code == 2 {
                let result =
                    String::from_utf16(&output).map_err(|_| InteropError::InvalidCompression)?;
                return if result.len() > MAX_BYTES {
                    Err(InteropError::TooLarge)
                } else {
                    Ok(result)
                };
            }
            if remaining == 0 {
                remaining = 1_usize
                    .checked_shl(u32::from(bits))
                    .ok_or(InteropError::TooLarge)?;
                bits += 1;
            }
            let entry = if let Some(entry) = dictionary.get(code) {
                entry.clone()
            } else if code == dictionary.len() {
                let mut entry = word.clone();
                entry.push(word[0]);
                entry
            } else {
                return Err(InteropError::InvalidCompression);
            };
            if entry.is_empty() {
                return Err(InteropError::InvalidCompression);
            }
            if output.len() + entry.len() > MAX_BYTES {
                return Err(InteropError::TooLarge);
            }
            output.extend_from_slice(&entry);
            word.push(entry[0]);
            dictionary_units += word.len();
            if dictionary_units > MAX_BYTES * 4 {
                return Err(InteropError::TooLarge);
            }
            dictionary.push(word);
            remaining -= 1;
            word = entry;
            if remaining == 0 {
                remaining = 1_usize
                    .checked_shl(u32::from(bits))
                    .ok_or(InteropError::TooLarge)?;
                bits += 1;
            }
        }
    }
    #[test]
    fn decompression_stops_at_the_output_budget() {
        let mut writer = Writer::new(6);
        writer.write(0, 2);
        writer.write(usize::from(b'a'), 8);
        let (mut length, mut word, mut code, mut remaining, mut bits) = (1, 1, 4, 4, 3);
        while length <= MAX_BYTES {
            writer.write(code, bits);
            code += 1;
            word += 1;
            length += word;
            remaining -= 1;
            if remaining == 0 {
                remaining = 1 << bits;
                bits += 1;
            }
        }
        writer.write(2, bits);
        let text: String = writer
            .finish()
            .into_iter()
            .map(|unit| BASE64[unit as usize] as char)
            .collect();
        assert!(matches!(decode(&text), Err(InteropError::TooLarge)));
    }

    pub(super) fn decode(text: &str) -> Result<String, InteropError> {
        let base64: Option<Vec<u16>> = text
            .bytes()
            .filter(|byte| !byte.is_ascii_whitespace())
            .map(|byte| {
                BASE64
                    .iter()
                    .position(|item| *item == byte)
                    .map(|index| index as u16)
            })
            .collect();
        if let Some(data) = base64 {
            match decompress(data, 6) {
                Ok(json) if json.starts_with('{') => return Ok(json),
                Err(InteropError::TooLarge) => return Err(InteropError::TooLarge),
                _ => {}
            }
        }
        let data = text
            .trim_matches(['\r', '\n'])
            .encode_utf16()
            .map(|unit| {
                if (32..32800).contains(&unit) {
                    Ok(unit - 32)
                } else {
                    Err(InteropError::InvalidCompression)
                }
            })
            .collect::<Result<Vec<_>, _>>()?;
        decompress(data, 15)
    }
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct WebSave {
    save_version: u32,
    #[serde(default)]
    resources: Vec<WebResource>,
    #[serde(default)]
    buildings: Vec<WebBuilding>,
    #[serde(default)]
    village: Option<WebVillage>,
    #[serde(default)]
    calendar: Option<WebCalendar>,
    #[serde(default)]
    challenges: Option<WebChallenges>,
    #[serde(default)]
    workshop: Option<WebWorkshop>,
    #[serde(default)]
    diplomacy: Option<WebDiplomacy>,
    #[serde(default)]
    science: Option<WebScience>,
    #[serde(default)]
    achievements: Vec<WebAchievement>,
    #[serde(default)]
    ach: Option<WebBadges>,
    #[serde(default)]
    religion: Option<WebReligion>,
    #[serde(default)]
    space: Option<WebSpace>,
    #[serde(default)]
    time: Option<WebTime>,
    #[serde(default)]
    prestige: Option<WebPrestige>,
    #[serde(default)]
    stats: Vec<WebStat>,
    #[serde(default)]
    stats_current: Vec<WebStat>,
    #[serde(default)]
    game: Option<WebGame>,
    #[serde(default)]
    server: Option<WebServer>,
    #[serde(default)]
    cath_pollution: f64,
    #[serde(default, rename = "void")]
    void_content: Option<WebVoid>,
}
#[derive(Debug, Serialize, Deserialize)]
struct WebResource {
    name: Resource,
    value: f64,
    #[serde(default)]
    unlocked: bool,
}
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct WebBuilding {
    name: Building,
    #[serde(default)]
    val: u32,
    #[serde(default)]
    on: u32,
    #[serde(default)]
    unlocked: bool,
    #[serde(default)]
    stage: u8,
    #[serde(default)]
    jammed: bool,
    #[serde(default)]
    is_automation_enabled: Option<bool>,
}
#[derive(Debug, Serialize, Deserialize)]
struct ResearchRow<I> {
    name: I,
    #[serde(default)]
    unlocked: bool,
    #[serde(default)]
    researched: bool,
    #[serde(default)]
    blocked: bool,
}
#[derive(Debug, Serialize, Deserialize)]
struct CountRow<I, N = u32> {
    name: I,
    #[serde(default)]
    val: N,
    #[serde(default)]
    on: N,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    unlocked: Option<bool>,
}
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct WebVillage {
    #[serde(default)]
    kittens: Vec<WebKitten>,
    #[serde(default)]
    max_kittens: i64,
    #[serde(default)]
    jobs: Vec<WebJob>,
    #[serde(default)]
    next_kitten_progress: f64,
    #[serde(default)]
    had_kitten_hunters: Option<bool>,
    #[serde(default)]
    biomes: Vec<WebBiome>,
    #[serde(default)]
    current_biome: Option<String>,
    #[serde(default)]
    last_biome: Option<String>,
    #[serde(default)]
    map: Option<WebMap>,
    #[serde(default)]
    loadouts: Vec<WebLoadout>,
}
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct WebLoadout {
    title: Box<serde_json::value::RawValue>,
    #[serde(default)]
    jobs: WebIndexedRows<WebJobWeight>,
    #[serde(default)]
    engineer_jobs: WebIndexedRows<WebCraftWeight>,
    #[serde(default)]
    leader_trait: Option<WebTrait>,
    #[serde(default)]
    leader_job: Option<Job>,
    #[serde(default)]
    pinned: bool,
    #[serde(default)]
    is_default: bool,
    #[serde(default)]
    last_selected: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(transparent)]
struct WebRowIndex(usize);
impl<'de> Deserialize<'de> for WebRowIndex {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let key = String::deserialize(deserializer)?;
        let index = key.parse::<usize>().map_err(serde::de::Error::custom)?;
        if key != index.to_string() {
            return Err(serde::de::Error::custom("noncanonical loadout entry index"));
        }
        Ok(Self(index))
    }
}
#[derive(Debug, Serialize, Deserialize)]
#[serde(untagged)]
enum WebIndexedRows<T> {
    Sparse(BTreeMap<WebRowIndex, T>),
    Array(Vec<T>),
}
impl<T> Default for WebIndexedRows<T> {
    fn default() -> Self {
        Self::Sparse(BTreeMap::new())
    }
}
impl<T> WebIndexedRows<T> {
    fn into_values(self) -> Vec<T> {
        match self {
            Self::Sparse(rows) => rows.into_values().collect(),
            Self::Array(rows) => rows,
        }
    }
}
#[derive(Debug, Serialize, Deserialize)]
struct WebJobWeight {
    name: Job,
    value: u32,
}
#[derive(Debug, Serialize, Deserialize)]
struct WebCraftWeight {
    craft: Craft,
    value: u32,
}
#[derive(Debug, Serialize, Deserialize)]
struct WebJob {
    name: Job,
    #[serde(default)]
    unlocked: bool,
    #[serde(default)]
    value: u32,
}
#[derive(Debug, Serialize, Deserialize)]
struct WebBiome {
    name: WebBiomeId,
    #[serde(default)]
    val: f64,
    #[serde(default)]
    on: f64,
    #[serde(default)]
    cp: f64,
}
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
enum WebBiomeId {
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
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct WebMap {
    #[serde(default)]
    hq_level: f64,
    #[serde(default)]
    explorers_level: f64,
}
#[derive(Debug, Serialize, Deserialize)]
#[serde(untagged)]
enum WebSkills {
    Uniform(f64),
    Compressed(Vec<f64>),
    Named(BTreeMap<Job, f64>),
}
impl Default for WebSkills {
    fn default() -> Self {
        Self::Uniform(0.0)
    }
}
#[derive(Debug, Serialize, Deserialize)]
struct WebTrait {
    name: KittenTrait,
}
#[derive(Debug, Serialize, Deserialize)]
#[serde(untagged)]
enum WebJobId {
    Index(usize),
    Name(Job),
}
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct WebKitten {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    seed: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    ssn: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    surname: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    age: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none", rename = "trait")]
    aptitude: Option<WebTrait>,
    #[serde(default)]
    color: u8,
    #[serde(default)]
    variety: u8,
    #[serde(default)]
    rarity: u8,
    #[serde(default)]
    skills: WebSkills,
    #[serde(default)]
    exp: f64,
    #[serde(default)]
    job: Option<WebJobId>,
    #[serde(default)]
    engineer_speciality: Option<Craft>,
    #[serde(default)]
    rank: u32,
    #[serde(default)]
    is_leader: bool,
    #[serde(default)]
    favorite: bool,
    #[serde(default)]
    combat_exp: f64,
    #[serde(default)]
    is_adopted: bool,
}
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct WebCalendar {
    #[serde(default)]
    year: u64,
    #[serde(default)]
    day: f64,
    #[serde(default)]
    season: u8,
    #[serde(default)]
    weather: Option<Weather>,
    #[serde(default)]
    festival_days: u64,
    #[serde(default)]
    cycle: u8,
    #[serde(default)]
    cycle_year: u8,
    #[serde(default)]
    crypto_price: Option<f64>,
}
#[derive(Debug, Serialize, Deserialize)]
struct WebChallenge {
    name: Challenge,
    #[serde(default)]
    unlocked: bool,
    #[serde(default)]
    researched: bool,
    #[serde(default)]
    on: u32,
    #[serde(default)]
    active: bool,
}
#[derive(Debug, Serialize, Deserialize)]
struct WebChallenges {
    #[serde(default)]
    challenges: Vec<WebChallenge>,
    #[serde(default)]
    reserves: Option<WebReserves>,
}
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct WebReserves {
    #[serde(default)]
    reserve_resources: BTreeMap<Resource, f64>,
    #[serde(default)]
    reserve_kittens: Vec<WebKitten>,
    #[serde(default)]
    reserve_cryochambers: Option<i64>,
}
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct WebWorkshop {
    #[serde(default)]
    upgrades: Vec<ResearchRow<Upgrade>>,
    #[serde(default)]
    crafts: Vec<WebCraft>,
    #[serde(default)]
    zebra_upgrades: Vec<ResearchRow<ZebraUpgrade>>,
}
#[derive(Debug, Serialize, Deserialize)]
struct WebCraft {
    name: Craft,
    #[serde(default)]
    unlocked: bool,
    #[serde(default)]
    value: u32,
    #[serde(default)]
    progress: f64,
}
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct WebDiplomacy {
    #[serde(default)]
    races: Vec<WebRace>,
    #[serde(default)]
    auto_pin_leviathans: bool,
}
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct WebRace {
    name: Race,
    #[serde(default)]
    embassy_level: u32,
    #[serde(default)]
    unlocked: bool,
    #[serde(default)]
    energy: f64,
    #[serde(default)]
    duration: u64,
    #[serde(default)]
    pinned: bool,
}
#[derive(Debug, Serialize, Deserialize)]
struct WebScience {
    #[serde(default)]
    techs: Vec<ResearchRow<Tech>>,
    #[serde(default)]
    policies: Vec<ResearchRow<Policy>>,
}
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct WebAchievement {
    name: Achievement,
    #[serde(default)]
    unlocked: bool,
    #[serde(default)]
    star_unlocked: bool,
}
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct WebBadges {
    #[serde(default)]
    badges_unlocked: bool,
    #[serde(default)]
    badges: Vec<WebBadge>,
}
#[derive(Debug, Serialize, Deserialize)]
struct WebBadge {
    name: Badge,
    #[serde(default)]
    unlocked: bool,
}
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct WebReligion {
    #[serde(default)]
    faith: f64,
    #[serde(default)]
    corruption: f64,
    #[serde(default)]
    faith_ratio: f64,
    #[serde(default)]
    transcendence_tier: u32,
    #[serde(default)]
    active_holy_genocide: u32,
    #[serde(default)]
    necrocorn_deficit: f64,
    #[serde(default)]
    zu: Vec<CountRow<ZigguratUpgrade>>,
    #[serde(default)]
    ru: Vec<CountRow<ReligionUpgrade>>,
    #[serde(default)]
    tu: Vec<CountRow<TranscendenceUpgrade>>,
    #[serde(default)]
    pact: Vec<CountRow<Pact>>,
}
#[derive(Debug, Serialize, Deserialize)]
struct WebSpace {
    #[serde(default)]
    programs: Vec<CountRow<Mission>>,
    #[serde(default)]
    planets: Vec<WebPlanet>,
}
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct WebPlanet {
    name: Planet,
    #[serde(default)]
    reached: bool,
    #[serde(default)]
    unlocked: bool,
    #[serde(default)]
    route_days: f64,
    #[serde(default)]
    buildings: Vec<CountRow<SpaceBuilding>>,
}
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct WebTime {
    #[serde(default)]
    timestamp: Option<u64>,
    #[serde(default)]
    flux: f64,
    #[serde(default)]
    heat: f64,
    #[serde(default)]
    test_shatter: u8,
    #[serde(default)]
    is_accelerated: bool,
    #[serde(default)]
    cfu: Vec<WebChronoforge>,
    #[serde(default)]
    vsu: Vec<CountRow<VoidUpgrade, i64>>,
    #[serde(default)]
    used_cryochambers: Vec<CountRow<VoidUpgrade, i64>>,
    #[serde(default)]
    queue_items: Vec<WebQueueEntry>,
    #[serde(default)]
    queue_sources: WebQueueSources,
}
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct WebChronoforge {
    name: ChronoforgeUpgrade,
    #[serde(default)]
    val: u32,
    #[serde(default)]
    on: u32,
    #[serde(default)]
    unlocked: bool,
    #[serde(default)]
    heat: f64,
    #[serde(default)]
    delay_ticks: u64,
    #[serde(default)]
    is_automation_enabled: Option<bool>,
}
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct WebQueueSources {
    #[serde(default)]
    buildings: Option<bool>,
    #[serde(default)]
    tech: Option<bool>,
    #[serde(default)]
    upgrades: Option<bool>,
    #[serde(default)]
    policies: Option<bool>,
    #[serde(default)]
    embassies: Option<bool>,
    #[serde(default)]
    religion: Option<bool>,
    #[serde(default)]
    zebra_upgrades: Option<bool>,
    #[serde(default)]
    space_mission: Option<bool>,
    #[serde(default)]
    space_building: Option<bool>,
    #[serde(default)]
    ziggurat_upgrades: Option<bool>,
    #[serde(default)]
    transcendence_upgrades: Option<bool>,
    #[serde(default)]
    chronoforge: Option<bool>,
    #[serde(default)]
    void_space: Option<bool>,
}
impl WebQueueSources {
    fn into_sources(self) -> crate::flags::QueueSourceSet {
        use crate::queue::QueueSource::*;
        if self.buildings.is_none() {
            return [Buildings].into_iter().collect();
        }
        [
            (Buildings, self.buildings),
            (Technologies, self.tech),
            (Workshop, self.upgrades),
            (Policies, self.policies),
            (Embassies, self.embassies),
            (Religion, self.religion),
            (ZebraUpgrades, self.zebra_upgrades),
            (Missions, self.space_mission),
            (Space, self.space_building),
            (Ziggurat, self.ziggurat_upgrades),
            (Transcendence, self.transcendence_upgrades),
            (Chronoforge, self.chronoforge),
            (VoidSpace, self.void_space),
        ]
        .into_iter()
        .filter_map(|(source, enabled)| enabled.unwrap_or(false).then_some(source))
        .collect()
    }
    fn from_game(game: &Game) -> Self {
        use crate::queue::QueueSource::*;
        let enabled = |source| Some(game.queue.sources.contains(source));
        Self {
            buildings: enabled(Buildings),
            tech: enabled(Technologies),
            upgrades: enabled(Workshop),
            policies: enabled(Policies),
            embassies: enabled(Embassies),
            religion: enabled(Religion),
            zebra_upgrades: enabled(ZebraUpgrades),
            space_mission: enabled(Missions),
            space_building: enabled(Space),
            ziggurat_upgrades: enabled(Ziggurat),
            transcendence_upgrades: enabled(Transcendence),
            chronoforge: enabled(Chronoforge),
            void_space: enabled(VoidSpace),
        }
    }
}
#[derive(Debug, Serialize, Deserialize)]
struct WebQueueEntry {
    name: String,
    #[serde(rename = "type")]
    source: crate::queue::QueueSource,
    #[serde(default)]
    value: Option<NonZeroU64>,
}
#[derive(Debug, Serialize, Deserialize)]
struct WebPrestige {
    #[serde(default)]
    perks: Vec<ResearchRow<Perk>>,
}
#[derive(Debug, Serialize, Deserialize)]
struct WebStat {
    name: WebStatistic,
    #[serde(default)]
    val: f64,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
enum WebStatistic {
    #[serde(rename = "totalKittens")]
    KittensBorn,
    #[serde(rename = "kittensDead")]
    KittensDead,
    #[serde(rename = "totalYears")]
    Years,
    #[serde(rename = "totalResets")]
    Resets,
    #[serde(rename = "totalParagon")]
    Paragon,
    #[serde(rename = "eventsObserved")]
    Observations,
    #[serde(rename = "unicornsSacrificed")]
    UnicornsSacrificed,
    #[serde(rename = "buildingsConstructed")]
    BuildingsConstructed,
    #[serde(rename = "totalClicks")]
    Clicks,
    #[serde(rename = "totalTrades")]
    Trades,
    #[serde(rename = "totalCrafts")]
    Crafts,
    #[serde(rename = "averageKittens")]
    AverageKittens,
    #[serde(rename = "transcendenceTier")]
    TranscendenceTier,
    #[serde(rename = "totalChallengesCompleted")]
    ChallengesCompleted,
    #[serde(rename = "timePlayed")]
    TimePlayed,
}
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct WebGame {
    #[serde(default)]
    karma_kittens: f64,
    #[serde(default)]
    karma_zebras: f64,
    #[serde(default)]
    iron_will: Option<bool>,
    #[serde(default)]
    dead_kittens: u64,
    #[serde(default)]
    cheat_mode: bool,
    #[serde(default)]
    started_without_chronospheres: bool,
    #[serde(default, rename = "isCMBREnabled")]
    cosmic_radiation: Option<bool>,
    #[serde(default)]
    opts: Option<WebOptions>,
}
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct WebOptions {
    #[serde(default)]
    enable_redshift: bool,
    #[serde(default)]
    enable_redshift_gflops: bool,
    #[serde(default)]
    #[serde(rename = "disableCMBR")]
    disable_cmbr: bool,
    #[serde(default)]
    hodl: bool,
    #[serde(default, rename = "IWSmelter")]
    iw_smelter: Option<bool>,
    #[serde(default)]
    no_confirm: bool,
}
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct WebServer {
    #[serde(default)]
    bcoin_price: Option<f64>,
}
#[derive(Debug, Serialize, Deserialize)]
struct WebVoid {
    #[serde(default)]
    faction: Option<String>,
    #[serde(default)]
    vu: Vec<WebVoidRow>,
}
#[derive(Debug, Serialize, Deserialize)]
struct WebVoidRow {
    name: WebVoidUpgrade,
    #[serde(default)]
    val: u32,
    #[serde(default)]
    on: u32,
}

#[derive(Debug, Serialize, Deserialize)]
enum WebVoidUpgrade {
    #[serde(rename = "spaceCathedral")]
    SpaceCathedral,
}

pub fn import_web_save(text: &str, now_ms: u64) -> Result<WebImport, InteropError> {
    if text.len() > MAX_BYTES {
        return Err(InteropError::TooLarge);
    }
    let decoded;
    let json = if text.trim_start().starts_with('{') {
        text
    } else {
        decoded = lz::decode(text)?;
        &decoded
    };
    if json.len() > MAX_BYTES {
        return Err(InteropError::TooLarge);
    }
    let web: WebSave = serde_json::from_str(json)?;
    if web.save_version != WEB_VERSION {
        return Err(InteropError::UnsupportedVersion(web.save_version));
    }
    let game = web.into_game(now_ms)?;
    Ok(WebImport {
        game,
        notices: vec![
            WebSaveNotice::BaselineInterpretation,
            WebSaveNotice::WebPresentationPreferences,
            WebSaveNotice::RuntimeStateRebuilt,
        ],
    })
}

impl WebKitten {
    fn into_kitten(self, id: KittenId) -> Result<(Kitten, bool), InteropError> {
        if self.combat_exp != 0.0 || self.is_adopted {
            return Err(InteropError::UnsupportedState(
                "Village Map kitten combat and adoption data",
            ));
        }
        let mut kitten = if let Some(seed) = self.seed {
            if !seed.is_finite() {
                return Err(InteropError::UnsupportedState("non-finite kitten seed"));
            }
            Kitten::from_seed(id, seed.floor().clamp(0.0, 999999.0) as u32)
        } else {
            let mut kitten = Kitten {
                id,
                ..Kitten::default()
            };
            let (name, surname, age, aptitude, color, pattern, rarity) =
                if let Some(mut ssn) = self.ssn {
                    let mut fields = [0; 7];
                    for field in &mut fields {
                        *field = (ssn % 100) as usize;
                        ssn /= 100;
                    }
                    let data = crate::content::catalog();
                    (
                        self.name
                            .or_else(|| data.kitten_names.get(fields[0]).cloned()),
                        self.surname
                            .or_else(|| data.kitten_surnames.get(fields[1]).cloned()),
                        fields[2] as u16,
                        KittenTrait::ALL.get(fields[3]).copied(),
                        fields[4] as u8,
                        fields[5] as u8,
                        fields[6] as u8,
                    )
                } else {
                    (
                        self.name,
                        self.surname,
                        self.age.unwrap_or(0),
                        self.aptitude.map(|value| value.name),
                        self.color,
                        self.variety,
                        self.rarity,
                    )
                };
            kitten.name = name.ok_or(InteropError::UnsupportedState("kitten name is missing"))?;
            kitten.surname =
                surname.ok_or(InteropError::UnsupportedState("kitten surname is missing"))?;
            kitten.age = age;
            kitten.aptitude =
                aptitude.ok_or(InteropError::UnsupportedState("unknown kitten trait"))?;
            kitten.fur_color = indexed_optional(&crate::state::FurColor::ALL, color)?;
            kitten.fur_pattern = indexed_optional(&crate::state::FurPattern::ALL, pattern)?;
            kitten.rarity = indexed_optional(&crate::state::KittenRarity::ALL, rarity)?;
            kitten
        };
        kitten.skills = match self.skills {
            WebSkills::Uniform(value) => [value.min(20001.0); Job::ALL.len()],
            WebSkills::Compressed(values) => {
                std::array::from_fn(|index| values.get(index).copied().unwrap_or(0.0).min(20001.0))
            }
            WebSkills::Named(values) => {
                Job::ALL.map(|job| values.get(&job).copied().unwrap_or(0.0).min(20001.0))
            }
        };
        kitten.experience = self.exp;
        kitten.job = match self.job {
            Some(WebJobId::Index(index)) => Some(
                *Job::ALL
                    .get(index)
                    .ok_or(InteropError::UnsupportedState("unknown kitten job index"))?,
            ),
            Some(WebJobId::Name(job)) => Some(job),
            None => None,
        };
        kitten.engineer_specialty = self.engineer_speciality;
        kitten.rank = self.rank;
        kitten.favorite = self.favorite;
        Ok((kitten, self.is_leader))
    }
    fn from_kitten(kitten: &Kitten, leader: bool) -> Self {
        Self {
            seed: None,
            ssn: None,
            name: Some(kitten.name.clone()),
            surname: Some(kitten.surname.clone()),
            age: Some(kitten.age),
            aptitude: Some(WebTrait {
                name: kitten.aptitude,
            }),
            color: kitten.fur_color.map_or(0, |id| id as u8 + 1),
            variety: kitten.fur_pattern.map_or(0, |id| id as u8 + 1),
            rarity: kitten.rarity.map_or(0, |id| id as u8 + 1),
            skills: WebSkills::Named(
                Job::ALL
                    .into_iter()
                    .filter_map(|job| {
                        let value = kitten.skills[job as usize];
                        (value > 0.0).then_some((job, value))
                    })
                    .collect(),
            ),
            exp: kitten.experience,
            job: kitten.job.map(WebJobId::Name),
            engineer_speciality: kitten.engineer_specialty,
            rank: kitten.rank,
            is_leader: leader,
            favorite: kitten.favorite,
            combat_exp: 0.0,
            is_adopted: false,
        }
    }
}
fn indexed_optional<I: Copy>(ids: &[I], index: u8) -> Result<Option<I>, InteropError> {
    if index == 0 {
        Ok(None)
    } else {
        ids.get(index as usize - 1)
            .copied()
            .map(Some)
            .ok_or(InteropError::UnsupportedState("unknown kitten appearance"))
    }
}

macro_rules! set_research {
    ($state:expr,$row:expr) => {{
        let row = $row;
        if row.unlocked {
            $state.unlocked.insert(row.name);
        } else {
            $state.unlocked.remove(row.name);
        }
        if row.researched {
            $state.researched.insert(row.name);
        } else {
            $state.researched.remove(row.name);
        }
    }};
}
macro_rules! set_count {
    ($states:expr,$row:expr) => {{
        let row = $row;
        let state = &mut $states[row.name as usize];
        state.count = row.val;
        state.active = row.on;
        if let Some(unlocked) = row.unlocked {
            state.unlocked = unlocked;
        }
    }};
}

impl WebSave {
    fn into_game(self, now_ms: u64) -> Result<Game, InteropError> {
        let mut game = Game::default();
        game.effects.clear();
        for building in Building::ALL {
            game.buildings[building].effects = Some(building.definition().effects.clone());
        }
        for state in game.resources.iter_mut() {
            state.capacity = None;
        }
        game.time.last_update_ms = Some(now_ms);
        for row in self.resources {
            game.resources[row.name].amount = row.value;
            game.resources[row.name].unlocked = row.unlocked;
        }
        if let Some(village) = self.village {
            for row in village.loadouts {
                let (entry, selected) = row.into_entry()?;
                if selected {
                    if game.village.loadouts.selected.is_some() {
                        return Err(InteropError::UnsupportedState("multiple selected loadouts"));
                    }
                    game.village.loadouts.selected = Some(game.village.loadouts.entries.len());
                }
                game.village.loadouts.entries.push(entry);
            }
            if village.current_biome.is_some()
                || village.last_biome.is_some()
                || village
                    .map
                    .is_some_and(|map| map.hq_level != 0.0 || map.explorers_level != 0.0)
                || village
                    .biomes
                    .iter()
                    .any(|biome| biome.val != 0.0 || biome.on != 0.0 || biome.cp != 0.0)
            {
                return Err(InteropError::UnsupportedState("Village Map progress"));
            }
            if village.kittens.len() > 20000 {
                return Err(InteropError::UnsupportedState("more than 20000 kittens"));
            }
            for row in village.kittens {
                let (kitten, leader) = row.into_kitten(KittenId(game.village.next_kitten_id))?;
                game.village.next_kitten_id += 1;
                if leader && game.village.leader == Leadership::Vacant {
                    game.village.leader = Leadership::Appointed(kitten.id);
                }
                game.village.kittens.push(kitten);
            }
            game.village.base_housing_limit = village.max_kittens;
            game.village.had_hunters = village.had_kitten_hunters.unwrap_or(true);
            game.village.growth_progress = village.next_kitten_progress;
            for row in village.jobs {
                if row.unlocked {
                    game.village.unlocked_jobs.insert(row.name);
                } else {
                    game.village.unlocked_jobs.remove(row.name);
                }
            }
            game.refresh_jobs();
        }
        if let Some(calendar) = self.calendar {
            game.calendar.year = calendar.year;
            game.calendar.day = calendar.day;
            game.calendar.season = *[
                Season::Spring,
                Season::Summer,
                Season::Autumn,
                Season::Winter,
            ]
            .get(calendar.season as usize)
            .ok_or(InteropError::UnsupportedState("unknown season"))?;
            game.calendar.weather = calendar.weather;
            game.calendar.festival_days = calendar.festival_days;
            game.calendar.cycle = *crate::space::Cycle::ALL
                .get(calendar.cycle as usize)
                .ok_or(InteropError::UnsupportedState("unknown calendar cycle"))?;
            game.calendar.cycle_year = calendar.cycle_year;
            game.calendar.crypto_price = calendar
                .crypto_price
                .filter(|price| *price != 0.0)
                .unwrap_or(1000.0);
        }
        if let Some(challenges) = self.challenges {
            for row in challenges.challenges {
                let state = &mut game.items.challenges[row.name as usize];
                state.unlocked = row.unlocked;
                state.active = row.active;
                state.completions = if row.researched && row.on == 0 {
                    1
                } else {
                    row.on
                };
            }
            for id in Challenge::ALL {
                if game.items.challenges[id as usize].completions > 0 && !game.challenge_active(id)
                {
                    game.apply_unlocks(&id.definition().unlocks);
                }
            }
            if let Some(reserves) = challenges.reserves {
                if reserves.reserve_kittens.len() > 20000 {
                    return Err(InteropError::UnsupportedState(
                        "more than 20000 reserve kittens",
                    ));
                }
                game.challenges.reserves.cryochambers = reserves
                    .reserve_cryochambers
                    .filter(|value| *value != 0)
                    .unwrap_or(reserves.reserve_kittens.len() as i64);
                game.challenges.reserves.resources = reserves.reserve_resources;
                for row in reserves.reserve_kittens {
                    let (kitten, _) = row.into_kitten(KittenId(game.village.next_kitten_id))?;
                    game.village.next_kitten_id += 1;
                    game.challenges.reserves.kittens.push(kitten);
                }
            }
        }
        if let Some(workshop) = self.workshop {
            for row in workshop.upgrades {
                set_research!(game.items.upgrades, row);
            }
            for row in workshop.zebra_upgrades {
                set_research!(game.items.zebra_upgrades, row);
            }
            for row in workshop.crafts {
                let state = &mut game.items.crafts[row.name as usize];
                state.unlocked = row.unlocked;
                state.progress = row.progress;
            }
            for id in Upgrade::ALL {
                if game.upgrade(id) {
                    game.apply_unlocks(&id.definition().unlocks);
                }
            }
            for id in ZebraUpgrade::ALL {
                if game.item_researched(id) {
                    game.apply_unlocks(&id.definition().unlocks);
                }
            }
        }
        if let Some(diplomacy) = self.diplomacy {
            for row in diplomacy.races {
                if row.unlocked {
                    game.diplomacy.discovered.insert(row.name);
                } else {
                    game.diplomacy.discovered.remove(row.name);
                }
                if row.pinned {
                    game.diplomacy.pinned.insert(row.name);
                } else {
                    game.diplomacy.pinned.remove(row.name);
                }
                if let Some(nation) = row.name.embassy_nation() {
                    game.diplomacy.embassies[nation as usize] = row.embassy_level;
                }
                if row.name == Race::Leviathans {
                    game.diplomacy.elders.energy = row.energy;
                    game.diplomacy.elders.remaining_days = row.duration;
                }
            }
            game.diplomacy.elders.auto_pin = diplomacy.auto_pin_leviathans;
        }
        for row in self.buildings {
            let state = &mut game.buildings[row.name];
            state.count = row.val;
            state.active = row.on;
            state.unlocked = row.unlocked;
            state.stage = match row.stage {
                0 => BuildingStage::Base,
                1 => BuildingStage::Upgraded,
                _ => return Err(InteropError::UnsupportedState("unknown building stage")),
            };
            if state.stage != BuildingStage::Base {
                state.effects = Some(
                    row.name
                        .definition()
                        .stage_effects(state.stage.index())
                        .clone(),
                );
            }
            state.jammed = row.jammed;
            state.automation = row.is_automation_enabled;
        }
        game.pollution.amount = self.cath_pollution;
        game.update_pollution_effects();
        if let Some(science) = self.science {
            for row in science.techs {
                if row.unlocked {
                    game.research.unlocked.insert(row.name);
                } else {
                    game.research.unlocked.remove(row.name);
                }
                if row.researched {
                    game.research.researched.insert(row.name);
                } else {
                    game.research.researched.remove(row.name);
                }
            }
            for row in science.policies {
                if row.blocked {
                    game.items.policies.blocked.insert(row.name);
                } else {
                    game.items.policies.blocked.remove(row.name);
                }
                set_research!(game.items.policies, row);
            }
        }
        for row in self.achievements {
            if row.unlocked {
                game.achievements.earned.insert(row.name);
            }
            if row.star_unlocked {
                game.achievements.stars.insert(row.name);
            }
        }
        if let Some(ach) = self.ach {
            game.achievements.badges_visible = ach.badges_unlocked;
            for row in ach.badges {
                if row.unlocked {
                    game.achievements.badges.insert(row.name);
                }
            }
        }
        if let Some(religion) = self.religion {
            game.religion.worship = religion.faith;
            game.religion.epiphany = religion.faith_ratio;
            game.religion.corruption_progress = religion.corruption;
            game.religion.transcendence_tier = religion.transcendence_tier;
            game.religion.active_holy_genocide = religion.active_holy_genocide;
            game.religion.necrocorn_debt = religion.necrocorn_deficit;
            for row in religion.zu {
                set_count!(game.items.ziggurat, row);
            }
            for row in religion.ru {
                let state = &mut game.items.religion[row.name as usize];
                state.count = row.val;
                state.active = row.on;
            }
            for row in religion.tu {
                set_count!(game.items.transcendence, row);
            }
            for row in religion.pact {
                set_count!(game.items.pacts, row);
            }
        }
        if let Some(space) = self.space {
            for row in space.programs {
                if let Some(unlocked) = row.unlocked {
                    if unlocked {
                        game.items.missions.unlocked.insert(row.name);
                    } else {
                        game.items.missions.unlocked.remove(row.name);
                    }
                }
                game.items.missions.statuses[row.name as usize] = match (row.val, row.on) {
                    (0, 0) => crate::space::MissionStatus::Unlaunched,
                    (1, 0) => crate::space::MissionStatus::Travelling,
                    (1, 1) => crate::space::MissionStatus::Complete,
                    _ => {
                        return Err(InteropError::UnsupportedState(
                            "invalid space mission status",
                        ));
                    }
                };
            }
            for row in space.planets {
                let state = &mut game.items.planets[row.name as usize];
                state.unlocked = row.unlocked;
                state.reached = row.reached;
                state.route_days = row.route_days;
                for building in row.buildings {
                    set_count!(game.items.space, building);
                }
            }
            for id in Mission::ALL.into_iter().rev() {
                if game.item_count(id) > 0 {
                    game.apply_unlocks(&id.definition().unlocks);
                }
            }
            for planet in Planet::ALL.into_iter().rev() {
                for id in SpaceBuilding::ALL
                    .into_iter()
                    .rev()
                    .filter(|id| id.planet() == planet)
                {
                    if game.item_count(id) > 0 {
                        game.apply_unlocks(&id.definition().unlocks);
                    }
                }
            }
        }
        if let Some(time) = self.time {
            game.calendar.time_offset_years = time.flux;
            game.time.heat = time.heat;
            game.time.accelerated = time.is_accelerated;
            game.time.shatter_mode = match time.test_shatter {
                0 => crate::time::ShatterMode::Sequential,
                1 => crate::time::ShatterMode::GroupedCycles,
                2 => crate::time::ShatterMode::LegacyCycles,
                _ => return Err(InteropError::UnsupportedState("unknown shatter mode")),
            };
            for row in time.cfu {
                let state = &mut game.items.chronoforge[row.name as usize];
                state.count = row.val;
                state.active = row.on;
                state.unlocked = row.unlocked;
                state.heat = row.heat;
                state.delay_ticks = row.delay_ticks;
                state.automation = row.is_automation_enabled;
            }
            for row in time.vsu.into_iter().chain(time.used_cryochambers) {
                set_count!(game.items.void_space, row);
            }
            game.items.chronoforge[ChronoforgeUpgrade::TimeBoiler as usize].unlocked =
                game.item_count(ChronoforgeUpgrade::BlastFurnace) > 0;
            if game.item_count(VoidUpgrade::UsedCryochambers) > 0 {
                game.items.void_space[VoidUpgrade::UsedCryochambers as usize].unlocked = true;
            }
            let timestamp = time
                .timestamp
                .filter(|timestamp| *timestamp != 0)
                .unwrap_or(now_ms);
            game.time.last_update_ms = Some(timestamp);
            game.gain_temporal_flux(now_ms.saturating_sub(timestamp));
            game.queue.entries = time
                .queue_items
                .into_iter()
                .map(WebQueueEntry::into_entry)
                .collect::<Result<_, _>>()?;
            game.queue.sources = time.queue_sources.into_sources();
        }
        if let Some(prestige) = self.prestige {
            for row in prestige.perks {
                set_research!(game.items.perks, row);
            }
            for id in Perk::ALL {
                if game.perk(id) {
                    game.apply_unlocks(&id.definition().unlocks);
                }
            }
        }
        for row in self.stats {
            apply_stat(&mut game, row, false)?;
        }
        for row in self.stats_current {
            apply_stat(&mut game, row, true)?;
        }
        if let Some(void) = self.void_content
            && (void.faction.is_some() || void.vu.iter().any(|row| row.val != 0 || row.on != 0))
        {
            return Err(InteropError::UnsupportedState("Void faction or upgrades"));
        }
        // Source afterLoad runs once all managers have loaded, before game flags.
        for id in Tech::ALL.into_iter().rev() {
            if game.research.researched.contains(id) {
                id.on_research(&mut game, &mut || 0.5);
                game.apply_unlocks(&id.definition().unlocks);
            }
        }
        for id in Policy::ALL.into_iter().rev() {
            if game.policy(id) {
                game.apply_unlocks(&id.definition().unlocks);
            }
        }
        game.unlock_cryptotheology();
        for id in TranscendenceUpgrade::ALL {
            if game.item_count(id) > 0 {
                game.apply_unlocks(&id.definition().unlocks);
            }
        }
        for id in Pact::ALL {
            id.recalculate(&mut game);
        }
        game.cache_pyramid_bonuses();
        if game.item_count(ZigguratUpgrade::BlackPyramid) > 0
            && (game.item_count(TranscendenceUpgrade::Mausoleum) > 0
                || game.policy(Policy::RadicalXenophobia))
        {
            for id in [
                Pact::PactOfCleansing,
                Pact::PactOfDestruction,
                Pact::PactOfExtermination,
                Pact::PactOfPurity,
                Pact::PactOfArcane,
                Pact::PactOfChronicler,
            ] {
                game.items.pacts[id as usize].unlocked = true;
            }
        }
        if let Some(server) = self.server
            && let Some(quote) = server.bcoin_price
        {
            game.market.quote = quote;
        }
        if let Some(flags) = self.game {
            game.karma_kittens = flags.karma_kittens;
            game.karma_zebras = flags.karma_zebras;
            game.iron_will = flags.iron_will.unwrap_or(true);
            game.village.dead_kittens = flags.dead_kittens;
            game.achievements.cheating = flags.cheat_mode;
            game.run_origin = if flags.started_without_chronospheres {
                crate::diplomacy::RunOrigin::Fresh
            } else {
                crate::diplomacy::RunOrigin::Inherited
            };
            game.cosmic_radiation.eligible = flags.cosmic_radiation.unwrap_or(true);
            if let Some(options) = flags.opts {
                game.time.redshift_enabled = options.enable_redshift;
                game.time.redshift_gflops_enabled = options.enable_redshift_gflops;
                game.cosmic_radiation.suppressed = options.disable_cmbr;
                game.market.mode = if options.hodl {
                    crate::market::BlackcoinPriceMode::Quoted
                } else {
                    crate::market::BlackcoinPriceMode::Simulated
                };
                game.settings.iron_will_smelter_safety = options.iw_smelter.unwrap_or(true);
                game.settings.skip_confirmations = options.no_confirm;
            } else {
                game.market.mode = crate::market::BlackcoinPriceMode::Simulated;
            }
        }
        game.recalculate_all_effects();
        game.achievements.visible = game.achievements.earned.iter().next().is_some();
        game.religion.visible = game.amount(Resource::Faith) > 0.0
            || game.challenge_active(Challenge::Atheism) && game.count(Building::Ziggurat) > 0;
        game.update_happiness();
        game.refresh_jobs();
        game.refresh_rates();
        game.update_village_visibility();
        game.validate().map_err(InteropError::InvalidState)?;
        Ok(game)
    }
}

impl WebQueueEntry {
    fn into_entry(self) -> Result<crate::queue::QueueEntry, InteropError> {
        use crate::queue::{QueueSource as S, QueueTarget as T};
        macro_rules! id {
            ($kind:ty) => {
                <$kind>::from_id(&self.name)
                    .ok_or(InteropError::UnsupportedState("unknown queued item"))?
            };
        }
        let target = match self.source {
            S::Buildings => T::Building(id!(Building)),
            S::Technologies => T::Research(id!(Tech)),
            S::Embassies => {
                if self.name == "cheapest" {
                    T::CheapestEmbassy
                } else {
                    T::Embassy(
                        id!(Race)
                            .embassy_nation()
                            .ok_or(InteropError::UnsupportedState("unknown embassy"))?,
                    )
                }
            }
            S::Workshop => T::Purchase(Purchase::Upgrade(id!(Upgrade))),
            S::Policies => T::Purchase(Purchase::Policy(id!(Policy))),
            S::Religion => T::Purchase(Purchase::Religion(id!(ReligionUpgrade))),
            S::ZebraUpgrades => T::Purchase(Purchase::ZebraUpgrade(id!(ZebraUpgrade))),
            S::Missions => T::Purchase(Purchase::Mission(id!(Mission))),
            S::Space => T::Purchase(Purchase::Space(id!(SpaceBuilding))),
            S::Ziggurat => T::Purchase(Purchase::Ziggurat(id!(ZigguratUpgrade))),
            S::Transcendence => T::Purchase(Purchase::Transcendence(id!(TranscendenceUpgrade))),
            S::Chronoforge => T::Purchase(Purchase::Chronoforge(id!(ChronoforgeUpgrade))),
            S::VoidSpace => T::Purchase(Purchase::VoidSpace(id!(VoidUpgrade))),
        };
        Ok(crate::queue::QueueEntry {
            target,
            count: self.value.unwrap_or(NonZeroU64::MIN),
        })
    }
    fn from_entry(entry: &crate::queue::QueueEntry) -> Result<Self, InteropError> {
        use crate::queue::QueueTarget as T;
        let name = match entry.target {
            T::Building(id) => id.id(),
            T::Research(id) => id.id(),
            T::Embassy(id) => id.race().id(),
            T::CheapestEmbassy => "cheapest",
            T::Purchase(id) => &id.definition().name,
        }
        .to_owned();
        Ok(Self {
            name,
            source: entry.target.source().ok_or(InteropError::UnsupportedState(
                "queued item has no web source",
            ))?,
            value: Some(entry.count),
        })
    }
}
fn apply_stat(game: &mut Game, row: WebStat, current: bool) -> Result<(), InteropError> {
    let stat = if current {
        match row.name {
            WebStatistic::Trades => &mut game.statistics.current_run.trades,
            WebStatistic::Crafts => &mut game.statistics.current_run.crafts,
            WebStatistic::AverageKittens | WebStatistic::TimePlayed => return Ok(()),
            _ => {
                return Err(InteropError::UnsupportedState(
                    "unknown current-run statistic",
                ));
            }
        }
    } else {
        let s = &mut game.statistics.lifetime;
        match row.name {
            WebStatistic::KittensBorn => &mut s.kittens_born,
            WebStatistic::KittensDead => &mut s.kittens_dead,
            WebStatistic::Years => &mut s.years,
            WebStatistic::Resets => &mut s.resets,
            WebStatistic::Paragon => &mut s.paragon,
            WebStatistic::Observations => &mut s.observations,
            WebStatistic::UnicornsSacrificed => &mut s.unicorns_sacrificed,
            WebStatistic::BuildingsConstructed => &mut s.buildings_constructed,
            WebStatistic::Clicks => &mut s.clicks,
            WebStatistic::Trades => &mut s.trades,
            WebStatistic::Crafts => &mut s.crafts,
            WebStatistic::AverageKittens
            | WebStatistic::TranscendenceTier
            | WebStatistic::ChallengesCompleted => return Ok(()),
            _ => return Err(InteropError::UnsupportedState("unknown lifetime statistic")),
        }
    };
    *stat = row.val;
    Ok(())
}

pub fn export_web_json(game: &Game, now_ms: u64) -> Result<WebExport, InteropError> {
    game.validate().map_err(InteropError::InvalidState)?;
    let snapshot = crate::save::snapshot_at(game, now_ms);
    let web = WebSave::from_game(&snapshot)?;
    let data = serde_json::to_string(&web)?;
    if data.len() > MAX_BYTES {
        return Err(InteropError::TooLarge);
    }
    Ok(WebExport {
        data,
        notices: export_notices(game),
    })
}
pub fn export_web_save(game: &Game, now_ms: u64) -> Result<WebExport, InteropError> {
    let WebExport { data, notices } = export_web_json(game, now_ms)?;
    let data = lz::base64(&data);
    if data.len() > MAX_BYTES {
        return Err(InteropError::TooLarge);
    }
    Ok(WebExport { data, notices })
}
fn export_notices(game: &Game) -> Vec<WebSaveNotice> {
    let mut notices = vec![
        WebSaveNotice::RuntimeStateRebuilt,
        WebSaveNotice::KittenIdentifiersReassigned,
        WebSaveNotice::WebPresentationPreferences,
    ];
    if game.village.loadouts.entries.iter().any(|entry| {
        entry.jobs.iter().any(|row| row.weight == 0)
            || entry.engineers.iter().any(|row| row.weight == 0)
    }) {
        notices.push(WebSaveNotice::ZeroLoadoutWeightsOmitted);
    }
    if !game.village.kittens.is_empty() || !game.challenges.reserves.kittens.is_empty() {
        notices.push(WebSaveNotice::KittenPrecisionOnWebSave);
    }
    if game.items.challenges.iter().any(|state| state.pending) {
        notices.push(WebSaveNotice::PendingChallengesCleared);
    }
    if game.paused {
        notices.push(WebSaveNotice::PauseCleared);
    }
    if game.items.chronoforge[ChronoforgeUpgrade::BlastFurnace as usize].automation == Some(true) {
        notices.push(WebSaveNotice::FurnaceAutomationStopped);
    }
    notices
}
impl WebSave {
    fn from_game(game: &Game) -> Result<Self, InteropError> {
        macro_rules! research_rows {
            ($ids:expr,$state:expr) => {
                $ids.into_iter()
                    .map(|id| ResearchRow {
                        name: id,
                        unlocked: $state.unlocked.contains(id),
                        researched: $state.researched.contains(id),
                        blocked: false,
                    })
                    .collect()
            };
        }
        macro_rules! count_rows {
            ($ids:expr,$states:expr) => {
                $ids.into_iter()
                    .map(|id| {
                        let state = $states[id as usize];
                        CountRow {
                            name: id,
                            val: state.count,
                            on: state.active,
                            unlocked: Some(state.unlocked),
                        }
                    })
                    .collect()
            };
        }
        let life = &game.statistics.lifetime;
        let stats = [
            (WebStatistic::KittensBorn, life.kittens_born),
            (WebStatistic::KittensDead, life.kittens_dead),
            (WebStatistic::Years, life.years),
            (WebStatistic::Resets, life.resets),
            (WebStatistic::Paragon, life.paragon),
            (WebStatistic::Observations, life.observations),
            (WebStatistic::UnicornsSacrificed, life.unicorns_sacrificed),
            (
                WebStatistic::BuildingsConstructed,
                life.buildings_constructed,
            ),
            (WebStatistic::Clicks, life.clicks),
            (WebStatistic::Trades, life.trades),
            (WebStatistic::Crafts, life.crafts),
        ]
        .into_iter()
        .map(|(name, val)| WebStat { name, val })
        .collect();
        Ok(Self {
            save_version: WEB_VERSION,
            resources: Resource::ALL
                .into_iter()
                .map(|name| WebResource {
                    name,
                    value: game.amount(name),
                    unlocked: game.resources[name].unlocked,
                })
                .collect(),
            buildings: Building::ALL
                .into_iter()
                .map(|name| {
                    let state = &game.buildings[name];
                    WebBuilding {
                        name,
                        val: state.count,
                        on: state.active,
                        unlocked: state.unlocked,
                        stage: state.stage.index() as u8,
                        jammed: state.jammed,
                        is_automation_enabled: state.automation,
                    }
                })
                .collect(),
            village: Some(WebVillage {
                kittens: game
                    .village
                    .kittens
                    .iter()
                    .map(|kitten| {
                        WebKitten::from_kitten(kitten, game.village.leader.is_appointed(kitten.id))
                    })
                    .collect(),
                max_kittens: game.village.base_housing_limit,
                jobs: Job::ALL
                    .into_iter()
                    .map(|name| WebJob {
                        name,
                        unlocked: game.job_unlocked(name),
                        value: game.workers(name) as u32,
                    })
                    .collect(),
                next_kitten_progress: game.village.growth_progress,
                had_kitten_hunters: Some(game.village.had_hunters),
                biomes: Vec::new(),
                current_biome: None,
                last_biome: None,
                map: None,
                loadouts: game
                    .village
                    .loadouts
                    .entries
                    .iter()
                    .enumerate()
                    .map(|(index, entry)| {
                        WebLoadout::from_entry(entry, game.village.loadouts.selected == Some(index))
                    })
                    .collect::<Result<_, _>>()?,
            }),
            calendar: Some(WebCalendar {
                year: game.calendar.year,
                day: game.calendar.day,
                season: game.calendar.season.index() as u8,
                weather: game.calendar.weather,
                festival_days: game.calendar.festival_days,
                cycle: game.calendar.cycle as u8,
                cycle_year: game.calendar.cycle_year,
                crypto_price: Some(game.calendar.crypto_price),
            }),
            challenges: Some(WebChallenges {
                challenges: Challenge::ALL
                    .into_iter()
                    .map(|name| {
                        let state = game.items.challenges[name as usize];
                        WebChallenge {
                            name,
                            unlocked: state.unlocked,
                            researched: state.completions > 0,
                            on: state.completions,
                            active: state.active,
                        }
                    })
                    .collect(),
                reserves: Some(WebReserves {
                    reserve_resources: game.challenges.reserves.resources.clone(),
                    reserve_kittens: game
                        .challenges
                        .reserves
                        .kittens
                        .iter()
                        .map(|kitten| WebKitten::from_kitten(kitten, false))
                        .collect(),
                    reserve_cryochambers: Some(game.challenges.reserves.cryochambers),
                }),
            }),
            workshop: Some(WebWorkshop {
                upgrades: research_rows!(Upgrade::ALL, game.items.upgrades),
                zebra_upgrades: research_rows!(ZebraUpgrade::ALL, game.items.zebra_upgrades),
                crafts: Craft::ALL
                    .into_iter()
                    .map(|name| {
                        let state = game.items.crafts[name as usize];
                        WebCraft {
                            name,
                            unlocked: state.unlocked,
                            value: game.craft_engineers(name) as u32,
                            progress: state.progress,
                        }
                    })
                    .collect(),
            }),
            diplomacy: Some(WebDiplomacy {
                auto_pin_leviathans: game.diplomacy.elders.auto_pin,
                races: Race::ALL
                    .into_iter()
                    .map(|name| WebRace {
                        name,
                        embassy_level: name
                            .embassy_nation()
                            .map_or(0, |nation| game.diplomacy.embassy_level(nation)),
                        unlocked: game.diplomacy.discovered.contains(name),
                        energy: if name == Race::Leviathans {
                            game.diplomacy.elders.energy
                        } else {
                            0.0
                        },
                        duration: if name == Race::Leviathans {
                            game.diplomacy.elders.remaining_days
                        } else {
                            0
                        },
                        pinned: game.diplomacy.pinned.contains(name),
                    })
                    .collect(),
            }),
            science: Some(WebScience {
                techs: research_rows!(Tech::ALL, game.research),
                policies: Policy::ALL
                    .into_iter()
                    .map(|name| ResearchRow {
                        name,
                        unlocked: game.items.policies.unlocked.contains(name),
                        researched: game.policy(name),
                        blocked: game.items.policies.blocked.contains(name),
                    })
                    .collect(),
            }),
            achievements: Achievement::ALL
                .into_iter()
                .map(|name| WebAchievement {
                    name,
                    unlocked: game.achievements.earned.contains(name),
                    star_unlocked: game.achievements.stars.contains(name),
                })
                .collect(),
            ach: Some(WebBadges {
                badges_unlocked: game.achievements.badges_visible,
                badges: Badge::ALL
                    .into_iter()
                    .map(|name| WebBadge {
                        name,
                        unlocked: game.achievements.badges.contains(name),
                    })
                    .collect(),
            }),
            religion: Some(WebReligion {
                faith: game.religion.worship,
                corruption: game.religion.corruption_progress,
                faith_ratio: game.religion.epiphany,
                transcendence_tier: game.religion.transcendence_tier,
                active_holy_genocide: game.religion.active_holy_genocide,
                necrocorn_deficit: game.religion.necrocorn_debt,
                zu: count_rows!(ZigguratUpgrade::ALL, game.items.ziggurat),
                ru: ReligionUpgrade::ALL
                    .into_iter()
                    .map(|name| {
                        let state = game.items.religion[name as usize];
                        CountRow {
                            name,
                            val: state.count,
                            on: state.active,
                            unlocked: None,
                        }
                    })
                    .collect(),
                tu: count_rows!(TranscendenceUpgrade::ALL, game.items.transcendence),
                pact: count_rows!(Pact::ALL, game.items.pacts),
            }),
            space: Some(WebSpace {
                programs: Mission::ALL
                    .into_iter()
                    .map(|name| CountRow {
                        name,
                        val: u32::from(
                            game.items.missions.statuses[name as usize]
                                != crate::space::MissionStatus::Unlaunched,
                        ),
                        on: u32::from(
                            game.items.missions.statuses[name as usize]
                                == crate::space::MissionStatus::Complete,
                        ),
                        unlocked: Some(game.items.missions.unlocked.contains(name)),
                    })
                    .collect(),
                planets: Planet::ALL
                    .into_iter()
                    .map(|name| {
                        let state = game.items.planets[name as usize];
                        WebPlanet {
                            name,
                            reached: state.reached,
                            unlocked: state.unlocked,
                            route_days: state.route_days,
                            buildings: count_rows!(
                                SpaceBuilding::ALL
                                    .into_iter()
                                    .filter(|building| building.planet() == name),
                                game.items.space
                            ),
                        }
                    })
                    .collect(),
            }),
            time: Some(WebTime {
                timestamp: game.time.last_update_ms,
                flux: game.calendar.time_offset_years,
                heat: game.time.heat,
                is_accelerated: game.time.accelerated,
                test_shatter: match game.time.shatter_mode {
                    crate::time::ShatterMode::Sequential => 0,
                    crate::time::ShatterMode::GroupedCycles => 1,
                    crate::time::ShatterMode::LegacyCycles => 2,
                },
                cfu: ChronoforgeUpgrade::ALL
                    .into_iter()
                    .map(|name| {
                        let state = game.items.chronoforge[name as usize];
                        WebChronoforge {
                            name,
                            val: state.count,
                            on: state.active,
                            unlocked: state.unlocked,
                            heat: state.heat,
                            delay_ticks: state.delay_ticks,
                            is_automation_enabled: state.automation,
                        }
                    })
                    .collect(),
                vsu: VoidUpgrade::ALL
                    .into_iter()
                    .map(|name| {
                        let state = game.items.void_space[name as usize];
                        CountRow {
                            name,
                            val: state.count,
                            on: state.active,
                            unlocked: None,
                        }
                    })
                    .collect(),
                used_cryochambers: Vec::new(),
                queue_items: game
                    .queue
                    .entries
                    .iter()
                    .map(WebQueueEntry::from_entry)
                    .collect::<Result<_, _>>()?,
                queue_sources: WebQueueSources::from_game(game),
            }),
            prestige: Some(WebPrestige {
                perks: research_rows!(Perk::ALL, game.items.perks),
            }),
            stats,
            stats_current: vec![
                WebStat {
                    name: WebStatistic::Trades,
                    val: game.statistics.current_run.trades,
                },
                WebStat {
                    name: WebStatistic::Crafts,
                    val: game.statistics.current_run.crafts,
                },
            ],
            game: Some(WebGame {
                karma_kittens: game.karma_kittens,
                karma_zebras: game.karma_zebras,
                iron_will: Some(game.iron_will),
                dead_kittens: game.village.dead_kittens,
                cheat_mode: game.achievements.cheating,
                started_without_chronospheres: game.run_origin
                    == crate::diplomacy::RunOrigin::Fresh,
                cosmic_radiation: Some(game.cosmic_radiation.eligible),
                opts: Some(WebOptions {
                    enable_redshift: game.time.redshift_enabled,
                    enable_redshift_gflops: game.time.redshift_gflops_enabled,
                    disable_cmbr: game.cosmic_radiation.suppressed,
                    hodl: game.market.mode == crate::market::BlackcoinPriceMode::Quoted,
                    iw_smelter: Some(game.settings.iron_will_smelter_safety),
                    no_confirm: game.settings.skip_confirmations,
                }),
            }),
            server: Some(WebServer {
                bcoin_price: Some(game.market.quote),
            }),
            cath_pollution: game.pollution.amount,
            void_content: Some(WebVoid {
                faction: None,
                vu: vec![WebVoidRow {
                    name: WebVoidUpgrade::SpaceCathedral,
                    val: 0,
                    on: 0,
                }],
            }),
        })
    }
}

fn parse_json_utf16_string(raw: &serde_json::value::RawValue) -> Result<Vec<u16>, InteropError> {
    let text = raw.get();
    let content = text
        .strip_prefix('"')
        .and_then(|text| text.strip_suffix('"'))
        .ok_or(InteropError::UnsupportedState(
            "loadout title must be a JSON string",
        ))?;
    let mut units = Vec::new();
    let mut characters = content.chars();
    while let Some(character) = characters.next() {
        if character != '\\' {
            let mut encoded = [0; 2];
            units.extend_from_slice(character.encode_utf16(&mut encoded));
            continue;
        }
        let escaped = characters.next().ok_or(InteropError::UnsupportedState(
            "truncated loadout title escape",
        ))?;
        let unit = match escaped {
            '"' => 34,
            '\\' => 92,
            '/' => 47,
            'b' => 8,
            'f' => 12,
            'n' => 10,
            'r' => 13,
            't' => 9,
            'u' => {
                let mut value = 0;
                for _ in 0..4 {
                    value = (value << 4)
                        | characters.next().and_then(|ch| ch.to_digit(16)).ok_or(
                            InteropError::UnsupportedState("invalid loadout title escape"),
                        )? as u16;
                }
                value
            }
            _ => {
                return Err(InteropError::UnsupportedState(
                    "invalid loadout title escape",
                ));
            }
        };
        units.push(unit);
    }
    Ok(units)
}
fn serialize_json_utf16_string(
    units: &[u16],
) -> Result<Box<serde_json::value::RawValue>, InteropError> {
    use std::fmt::Write;
    let mut text = String::with_capacity(units.len() * 6 + 2);
    text.push('"');
    for unit in units {
        write!(text, "\\u{unit:04x}").expect("writing a String succeeds");
    }
    text.push('"');
    Ok(serde_json::value::RawValue::from_string(text)?)
}

impl WebLoadout {
    fn into_entry(self) -> Result<(crate::loadouts::Loadout, bool), InteropError> {
        use crate::loadouts::{
            CraftWeight, JobWeight, LeaderPreference, Loadout, LoadoutOrigin, LoadoutTitle,
        };
        if self.leader_trait.is_none() && self.leader_job.is_some() {
            return Err(InteropError::UnsupportedState(
                "loadout leader job has no preferred trait",
            ));
        }
        Ok((
            Loadout {
                title: LoadoutTitle::from_units(parse_json_utf16_string(&self.title)?),
                jobs: self
                    .jobs
                    .into_values()
                    .into_iter()
                    .map(|row| JobWeight {
                        job: row.name,
                        weight: row.value,
                    })
                    .collect(),
                engineers: self
                    .engineer_jobs
                    .into_values()
                    .into_iter()
                    .map(|row| CraftWeight {
                        craft: row.craft,
                        weight: row.value,
                    })
                    .collect(),
                leader: self.leader_trait.map(|aptitude| LeaderPreference {
                    aptitude: aptitude.name,
                    job: self.leader_job,
                }),
                pinned: self.pinned,
                origin: if self.is_default {
                    LoadoutOrigin::Default
                } else {
                    LoadoutOrigin::Custom
                },
            },
            self.last_selected,
        ))
    }
    fn from_entry(entry: &crate::loadouts::Loadout, selected: bool) -> Result<Self, InteropError> {
        Ok(Self {
            title: serialize_json_utf16_string(entry.title.units())?,
            jobs: WebIndexedRows::Sparse(
                entry
                    .jobs
                    .iter()
                    .enumerate()
                    .filter_map(|(index, row)| {
                        (row.weight > 0).then_some((
                            WebRowIndex(index),
                            WebJobWeight {
                                name: row.job,
                                value: row.weight,
                            },
                        ))
                    })
                    .collect(),
            ),
            engineer_jobs: WebIndexedRows::Sparse(
                entry
                    .engineers
                    .iter()
                    .enumerate()
                    .filter_map(|(index, row)| {
                        (row.weight > 0).then_some((
                            WebRowIndex(index),
                            WebCraftWeight {
                                craft: row.craft,
                                value: row.weight,
                            },
                        ))
                    })
                    .collect(),
            ),
            leader_trait: entry.leader.map(|leader| WebTrait {
                name: leader.aptitude,
            }),
            leader_job: entry.leader.and_then(|leader| leader.job),
            pinned: entry.pinned,
            is_default: entry.origin == crate::loadouts::LoadoutOrigin::Default,
            last_selected: selected,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[derive(Deserialize)]
    struct Vectors {
        vectors: Vec<Vector>,
    }
    #[derive(Deserialize)]
    struct Vector {
        text: String,
        base64: String,
        utf16: String,
    }
    #[test]
    fn loadout_title_literals_preserve_all_utf16_units() {
        for units in [
            vec![65, 0xd83d],
            vec![0xdc00, 0xd800, 0, 10, 34, 92],
            vec![0xd83d, 0xde38, 0x732b],
        ] {
            let raw = serialize_json_utf16_string(&units).unwrap();
            assert_eq!(parse_json_utf16_string(&raw).unwrap(), units);
        }
        let raw = serde_json::value::RawValue::from_string(r#""A\n😸\uD800""#.to_owned()).unwrap();
        assert_eq!(
            parse_json_utf16_string(&raw).unwrap(),
            vec![65, 10, 0xd83d, 0xde38, 0xd800]
        );
    }

    #[test]
    fn lz_bit_streams_match_the_archived_javascript_including_utf16_surrogates() {
        let fixtures: Vectors =
            serde_json::from_str(include_str!("../tests/fixtures/interop-alpha-r3.json")).unwrap();
        for vector in fixtures.vectors {
            assert_eq!(lz::base64(&vector.text), vector.base64);
            if !vector.text.is_empty() {
                assert_eq!(lz::decode(&vector.base64).unwrap(), vector.text);
                assert_eq!(lz::decode(&vector.utf16).unwrap(), vector.text);
            }
        }
    }
}
