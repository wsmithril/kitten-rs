use crate::content::{
    Challenge, Effect, EffectUpdate, EffectUpdates, Pact, Perk, Price, Purchase,
    ReligionUpgrade as R, TranscendenceUpgrade as T, ZigguratUpgrade as Z,
};
use crate::math::{limited_dr, unlimited_dr};
use crate::progress::PurchaseProgress;
use crate::state::Effects;
use crate::{ActionError, BuildAmount, Building, Game, Resource};
use serde::{Deserialize, Serialize};
use std::borrow::Cow;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReligiousUpgrade {
    Sun(R),
    Ziggurat(Z),
    Cryptotheology(T),
}
impl ReligiousUpgrade {
    pub fn purchase(self) -> Purchase {
        match self {
            Self::Sun(id) => Purchase::Religion(id),
            Self::Ziggurat(id) => Purchase::Ziggurat(id),
            Self::Cryptotheology(id) => Purchase::Transcendence(id),
        }
    }
    pub fn label(self) -> &'static str {
        &self.purchase().definition().label
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReligiousTransform {
    Unicorns,
    Alicorns,
    TimeCrystals,
}
impl ReligiousTransform {
    pub fn label(self) -> &'static str {
        match self {
            Self::Unicorns => "Sacrifice unicorns",
            Self::Alicorns => "Sacrifice alicorns",
            Self::TimeCrystals => "Refine time crystals",
        }
    }
    pub fn resources(self) -> (Resource, Resource, f64) {
        match self {
            Self::Unicorns => (Resource::Unicorns, Resource::Tears, 2500.0),
            Self::Alicorns => (Resource::Alicorn, Resource::TimeCrystal, 25.0),
            Self::TimeCrystals => (Resource::TimeCrystal, Resource::Relic, 25.0),
        }
    }
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TransformAmount {
    Count(u32),
    All,
    Half,
    Fifth,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CorruptionProduction {
    pub base: f64,
    pub existing_multiplier: f64,
    pub sorrow_multiplier: f64,
    pub interference_multiplier: f64,
    pub per_tick: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PyramidBonuses {
    pub storage: f64,
    pub production: f64,
    pub faith: f64,
    pub space_compendia: f64,
    pub yearly: f64,
    pub crafting: f64,
    pub engineers: f64,
    pub time: f64,
    pub debt_recovery: f64,
    pub black_library: f64,
}
impl PyramidBonuses {
    fn entries(self) -> [(Effect, f64); 10] {
        [
            (Effect::PyramidGlobalResourceRatio, self.storage),
            (Effect::PyramidGlobalProductionRatio, self.production),
            (Effect::PyramidFaithRatio, self.faith),
            (Effect::PyramidSpaceCompendiumRatio, self.space_compendia),
            (Effect::PyramidPerYearRatio, self.yearly),
            (Effect::CraftRatio, self.crafting),
            (Effect::UniversalKnowHow, self.engineers),
            (Effect::TimeRatio, self.time),
            (Effect::DeficitRecoveryRatio, self.debt_recovery),
            (Effect::BlackLibraryBonus, self.black_library),
        ]
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Religion {
    pub visible: bool,
    pub worship: f64,
    pub epiphany: f64,
    pub transcendence_tier: u32,
    pub corruption_progress: f64,
    pub corruption: Option<CorruptionProduction>,
    pub active_holy_genocide: u32,
    pub repeatable: crate::flags::ReligionUpgradeSet,
    pub solar_revolution_cache: f64,
    pub necrocorn_debt: f64,
    pub debt_payment_price: f64,
    pub pyramid_before_debt: Option<PyramidBonuses>,
    #[serde(with = "crate::state::fixed_array")]
    pub ziggurat_effects: [Option<Effects>; Z::ALL.len()],
    #[serde(with = "crate::state::fixed_array")]
    pub transcendence_effects: [Option<Effects>; T::ALL.len()],
    #[serde(with = "crate::state::fixed_array")]
    pub pact_effects: [Option<Effects>; Pact::ALL.len()],
}
impl Default for Religion {
    fn default() -> Self {
        Self {
            visible: false,
            worship: 0.0,
            epiphany: 0.0,
            transcendence_tier: 0,
            corruption_progress: 0.0,
            corruption: None,
            active_holy_genocide: 0,
            repeatable: Default::default(),
            solar_revolution_cache: 0.0,
            necrocorn_debt: 0.0,
            debt_payment_price: 0.0,
            pyramid_before_debt: None,
            ziggurat_effects: std::array::from_fn(|_| None),
            transcendence_effects: std::array::from_fn(|_| None),
            pact_effects: std::array::from_fn(|_| None),
        }
    }
}
impl Religion {
    pub(crate) fn is_valid(&self) -> bool {
        [
            self.worship,
            self.epiphany,
            self.corruption_progress,
            self.solar_revolution_cache,
            self.necrocorn_debt,
            self.debt_payment_price,
        ]
        .into_iter()
        .all(|v| v.is_finite() && v >= 0.0)
            && self.corruption.is_none_or(|c| {
                [
                    c.base,
                    c.existing_multiplier,
                    c.sorrow_multiplier,
                    c.interference_multiplier,
                    c.per_tick,
                ]
                .into_iter()
                .all(|v| v.is_finite() && v >= 0.0)
            })
            && self
                .pyramid_before_debt
                .is_none_or(|p| p.entries().into_iter().all(|(_, v)| v.is_finite()))
            && self
                .ziggurat_effects
                .iter()
                .chain(&self.transcendence_effects)
                .chain(&self.pact_effects)
                .flatten()
                .all(|effects| effects.values().all(|v| v.is_finite()))
    }
}

pub trait ReligionBehavior: Copy {
    fn effects(self, game: &Game) -> Cow<'_, Effects>;
    fn recalculate(self, game: &mut Game);
}
impl ReligionBehavior for R {
    fn effects(self, game: &Game) -> Cow<'_, Effects> {
        if self == Self::SolarRevolution {
            Cow::Owned(Effects::from([(
                Effect::SolarRevolutionRatio,
                game.religion.solar_revolution_cache,
            )]))
        } else {
            Cow::Borrowed(&self.definition().effects)
        }
    }
    fn recalculate(self, game: &mut Game) {
        match self {
            Self::SolarRevolution => {
                game.religion.solar_revolution_cache = game.solar_revolution_ratio()
            }
            Self::Apocripha | Self::Transcendence => {}
            _ => {
                if game.item_on(Self::Transcendence) > 0 {
                    game.religion.repeatable.insert(self);
                } else {
                    game.religion.repeatable.remove(self);
                }
            }
        }
    }
}
impl ReligionBehavior for Z {
    fn effects(self, game: &Game) -> Cow<'_, Effects> {
        Cow::Borrowed(
            game.religion.ziggurat_effects[self as usize]
                .as_ref()
                .unwrap_or(&self.definition().effects),
        )
    }
    fn recalculate(self, game: &mut Game) {
        let mut effects = self.effects(game).into_owned();
        let tears = game.challenge_active(Challenge::UnicornTears);
        let mut put = |key, value| {
            effects.insert(key, value);
        };
        match self {
            Self::UnicornTomb => {
                put(Effect::TearsMax, if tears { 1.0 } else { 0.0 });
                let tier = f64::from(game.religion.transcendence_tier);
                let faith = if tears
                    || game.items.challenges[Challenge::UnicornTears as usize].completions == 0
                {
                    0.0
                } else if tier < 1.0 {
                    5.0
                } else if tier < 100.0 {
                    5.0 + 3.0 * tier.powf(1.5)
                } else {
                    3000.0
                };
                put(Effect::FaithMax, faith * 2.0);
            }
            Self::IvoryTower => put(Effect::TearsMax, if tears { 20.0 } else { 0.0 }),
            Self::IvoryCitadel => {
                put(Effect::UnicornsMax, if tears { 2000.0 } else { 0.0 });
                put(Effect::TearsMax, if tears { 5.0 } else { 0.0 });
            }
            Self::SkyPalace | Self::UnicornUtopia | Self::Sunspire => {
                let (ratio, chance, production, refine, ivory, unicorn_cap, tear_cap, alicorn_cap) =
                    match self {
                        Self::SkyPalace => (0.5, 0.0001, 0.00002, 0.0, 0.05, 50.0, 275.0, 0.2),
                        Self::UnicornUtopia => {
                            (2.5, 0.00015, 0.000025, 0.05, 0.15, 5500.0, 1800.0, 0.6)
                        }
                        _ => (5.0, 0.0003, 0.00005, 0.1, 0.5, 0.1, 10000.0, 1.0),
                    };
                put(Effect::UnicornsRatioReligion, ratio);
                put(Effect::AlicornChance, chance);
                put(
                    Effect::AlicornPerTick,
                    if game.perk(Perk::Alicornmancy) || game.amount(Resource::Alicorn) > 0.0 {
                        production
                    } else {
                        0.0
                    },
                );
                put(Effect::IvoryMeteorRatio, ivory);
                if self == Self::SkyPalace {
                    put(Effect::GoldMaxRatio, 0.01);
                } else {
                    put(Effect::TcRefineRatio, refine);
                }
                put(
                    if self == Self::Sunspire {
                        Effect::UnicornsMaxRatio
                    } else {
                        Effect::UnicornsMax
                    },
                    if tears { unicorn_cap } else { 0.0 },
                );
                put(Effect::TearsMax, if tears { tear_cap } else { 0.0 });
                put(Effect::AlicornMax, if tears { alicorn_cap } else { 0.0 });
            }
            Self::Marker => {
                put(
                    Effect::CorruptionRatio,
                    0.000001 * (1.0 + game.effect(Effect::CorruptionBoostRatioChallenge)),
                );
                if game.item_count(self) > 0 && tears {
                    game.resources[Resource::Necrocorn].unlocked = true;
                }
            }
            Self::BlackPyramid | Self::UnicornGraveyard | Self::UnicornNecropolis => return,
        }
        game.religion.ziggurat_effects[self as usize] =
            (effects != self.definition().effects).then_some(effects);
    }
}
impl ReligionBehavior for T {
    fn effects(self, game: &Game) -> Cow<'_, Effects> {
        Cow::Borrowed(
            game.religion.transcendence_effects[self as usize]
                .as_ref()
                .unwrap_or(&self.definition().effects),
        )
    }
    fn recalculate(self, game: &mut Game) {
        let mut effects = self.effects(game).into_owned();
        match self {
            Self::BlackObelisk => {
                effects.insert(
                    Effect::SolarRevolutionLimit,
                    0.05 * f64::from(game.religion.transcendence_tier),
                );
            }
            Self::Mausoleum => {
                effects = Effects::from([(
                    Effect::PactsAvailable,
                    if game.item_on(Pact::Fractured) > 0 {
                        0.0
                    } else {
                        1.0 + game.effect(Effect::MausoleumBonus)
                    },
                )]);
            }
            Self::HolyGenocide => {
                effects.insert(
                    Effect::ActiveHG,
                    f64::from(game.religion.active_holy_genocide),
                );
            }
            Self::DarkParacosm => {
                game.items.transcendence[self as usize].unlocked = false;
                return;
            }
            _ => return,
        }
        game.religion.transcendence_effects[self as usize] =
            (effects != self.definition().effects).then_some(effects);
        if self == Self::Mausoleum {
            game.refresh_rates();
        }
    }
}
impl ReligionBehavior for Pact {
    fn effects(self, game: &Game) -> Cow<'_, Effects> {
        Cow::Borrowed(
            game.religion.pact_effects[self as usize]
                .as_ref()
                .unwrap_or(&self.definition().effects),
        )
    }
    fn recalculate(self, game: &mut Game) {
        match self {
            Self::PayDebt => {
                game.refresh_debt_payment();
                if game.item_count(self) > 0 {
                    let row = &mut game.items.pacts[self as usize];
                    row.count = 0;
                    row.active = 0;
                    row.unlocked = false;
                    game.religion.necrocorn_debt = 0.0;
                }
            }
            Self::Fractured => {
                if game.item_on(self) > 0 {
                    for row in &mut game.items.pacts {
                        row.count = 0;
                        row.active = 0;
                        row.unlocked = false;
                    }
                    let row = &mut game.items.pacts[self as usize];
                    row.count = 1;
                    row.active = 1;
                    row.unlocked = true;
                }
            }
            _ => {
                let mut effects = self.effects(game).into_owned();
                effects.insert(
                    Effect::NecrocornPerDay,
                    game.effect(Effect::PactNecrocornConsumption),
                );
                game.religion.pact_effects[self as usize] =
                    (effects != self.definition().effects).then_some(effects);
                if matches!(
                    self,
                    Self::PactOfPurity | Self::PactOfArcane | Self::PactOfChronicler
                ) {
                    game.items.ziggurat[Z::BlackPyramid as usize].jammed = false;
                }
            }
        }
    }
}

impl Game {
    pub fn religion_visible(&self) -> bool {
        self.religion.visible
    }
    pub fn religion_upgrade_visible(&self, upgrade: R) -> bool {
        self.item_on(upgrade) > 0 || self.religion.worship >= upgrade.definition().numbers.faith
    }
    pub fn religious_upgrade_available(&self, upgrade: ReligiousUpgrade) -> bool {
        match upgrade {
            ReligiousUpgrade::Sun(id) => {
                !self.challenge_active(Challenge::Atheism) && self.religion_upgrade_visible(id)
            }
            ReligiousUpgrade::Ziggurat(id) => {
                self.active(Building::Ziggurat) > 0 && self.items.ziggurat[id as usize].unlocked
            }
            ReligiousUpgrade::Cryptotheology(id) => {
                self.research
                    .researched
                    .contains(crate::Tech::Cryptotheology)
                    && self.items.transcendence[id as usize].unlocked
            }
        }
    }
    pub fn apocrypha_bonus(&self) -> f64 {
        unlimited_dr(self.religion.epiphany, 0.1) * 0.1
    }
    pub fn solar_revolution_ratio(&self) -> f64 {
        let uncapped = if self.item_on(R::SolarRevolution) > 0 {
            unlimited_dr(self.religion.worship, 1000.0) / 100.0
        } else {
            0.0
        };
        limited_dr(
            uncapped,
            10.0 + self.effect(Effect::SolarRevolutionLimit)
                + if self.items.challenges[Challenge::Atheism as usize].completions > 0 {
                    f64::from(self.religion.transcendence_tier)
                } else {
                    0.0
                },
        ) * (1.0 + self.effect(Effect::FaithSolarRevolutionBoost))
    }
    pub fn adore_gain(&self, ratio: f64) -> f64 {
        let tier = if self.item_on(R::Transcendence) > 0 {
            f64::from(self.religion.transcendence_tier)
        } else {
            0.0
        };
        self.religion.worship / 1000000.0 * (tier + 1.0) * (tier + 1.0) * ratio
    }
    pub fn transcendence_price(&self) -> f64 {
        let total = |tier: f64| {
            let ratio = tier.exp() / 10.0;
            ratio * (ratio + 1.0) * 0.1 / 2.0
        };
        let tier = f64::from(self.religion.transcendence_tier);
        total(tier + 1.0) - total(tier)
    }
    pub(crate) fn praise(&mut self) -> Result<String, ActionError> {
        if !self.religion.visible || self.challenge_active(Challenge::Atheism) {
            return Err(ActionError::ReligionLocked);
        }
        let faith = self.amount(Resource::Faith);
        let worship_gained = faith * (1.0 + self.apocrypha_bonus());
        self.religion.worship = (self.religion.worship + worship_gained).min(f64::MAX);
        self.resources[Resource::Faith].amount = 0.0001;
        self.record_undo(crate::undo::UndoAction::Praise {
            faith_spent: faith,
            worship_gained,
        });
        Ok(format!("Praised the sun with {faith:.3} faith."))
    }
    pub(crate) fn adore(&mut self) -> Result<String, ActionError> {
        if !self.religion.visible
            || self.challenge_active(Challenge::Atheism)
            || self.item_on(R::Apocripha) == 0
        {
            return Err(ActionError::ReligionLocked);
        }
        let gained = self.adore_gain(1.01);
        let worship_before = self.religion.worship;
        let epiphany_before = self.religion.epiphany;
        self.religion.epiphany = (self.religion.epiphany + gained).min(f64::MAX);
        self.religion.worship = 0.01;
        self.record_undo(crate::undo::UndoAction::Adore {
            worship_before,
            epiphany_gained: self.religion.epiphany - epiphany_before,
        });
        Ok(format!("Adored the galaxy: +{gained:.6} epiphany."))
    }
    pub(crate) fn transcend(&mut self) -> Result<String, ActionError> {
        self.prepare_transcendence()?;
        let price = self.transcendence_price();
        if self.religion.epiphany <= price {
            return Err(ActionError::InsufficientEpiphany);
        }
        let next = self
            .religion
            .transcendence_tier
            .checked_add(1)
            .ok_or(ActionError::ItemLimit)?;
        self.religion.epiphany -= price;
        self.religion.transcendence_tier = next;
        self.recalculate_all_effects();
        if self.item_count(T::Mausoleum) > 0 {
            self.cache_pyramid_bonuses();
        }
        Ok(format!("Transcended to tier {next}."))
    }
    pub fn prepare_transcendence(&mut self) -> Result<(), ActionError> {
        if self.item_on(R::Transcendence) == 0 || self.challenge_active(Challenge::Atheism) {
            return Err(ActionError::ReligionLocked);
        }
        if !self.transcendence_price().is_finite() {
            return Err(ActionError::InsufficientEpiphany);
        }
        self.unlock_cryptotheology();
        Ok(())
    }
    pub(crate) fn unlock_cryptotheology(&mut self) {
        for id in T::ALL {
            if id != T::DarkParacosm
                && self.religion.transcendence_tier >= id.definition().numbers.tier
            {
                self.items.transcendence[id as usize].unlocked = true;
            }
        }
    }
    pub(crate) fn disable_holy_genocide(&mut self) -> Result<String, ActionError> {
        if self.religion.active_holy_genocide == 0 && self.item_on(T::HolyGenocide) == 0 {
            return Err(ActionError::ReligionLocked);
        }
        self.religion.active_holy_genocide = 0;
        self.items.transcendence[T::HolyGenocide as usize].active = 0;
        Ok("Holy Genocide is disabled for this run.".to_owned())
    }
    pub fn debt_penalty_ratio(&self) -> f64 {
        let debt = self.religion.necrocorn_debt;
        if self.item_on(Pact::Fractured) > 0 || debt >= 50.0 {
            return 0.0;
        }
        let exemption = self.effect(Effect::SmallDebtPunishmentExemption);
        if debt <= exemption {
            1.0
        } else {
            1.0 - (debt - exemption) / (50.0 - exemption)
        }
    }
    pub fn corruption_production(&self, existing: Option<bool>) -> CorruptionProduction {
        let base = if self.amount(Resource::Alicorn) > 0.0 {
            self.effect(Effect::CorruptionRatio)
        } else {
            0.0
        };
        let threshold = if self.policy(crate::content::Policy::FeedingFrenzy) {
            1.0
        } else {
            0.0
        };
        let existing = existing.unwrap_or(self.amount(Resource::Necrocorn) > threshold);
        let multiplier = if existing {
            0.25 * (1.0 + self.effect(Effect::CorruptionBoostRatio))
        } else {
            1.0
        };
        let sorrow =
            1.0 + (self.amount(Resource::Sorrow) * self.effect(Effect::BlsCorruptionRatio)).sqrt();
        let interference = 1.0 + self.effect(Effect::NecrocornCorruptionInterference);
        CorruptionProduction {
            base,
            existing_multiplier: multiplier,
            sorrow_multiplier: sorrow,
            interference_multiplier: interference,
            per_tick: base * multiplier * sorrow * interference,
        }
    }
    pub fn corruption_rate(&self) -> f64 {
        self.religion
            .corruption
            .unwrap_or_else(|| self.corruption_production(None))
            .per_tick
    }
    pub(crate) fn update_religion(&mut self, events: &mut Vec<String>) {
        if self.amount(Resource::Faith) > 0.0
            || self.challenge_active(Challenge::Atheism) && self.count(Building::Ziggurat) > 0
        {
            self.religion.visible = true;
        }
        self.religion.corruption = Some(self.corruption_production(None));
        if self.amount(Resource::Alicorn) > 0.0 {
            self.religion.corruption_progress += self.corruption_rate();
        } else {
            self.religion.corruption_progress = 0.0;
        }
        let converted = self.corrupt_necrocorns(events);
        if converted > 0.0 {
            events.push(format!(
                "Corrupted {converted:.0} alicorns into necrocorns."
            ));
        }
        if self.calendar.day >= 0.0 {
            self.trigger_order_of_void(1.0);
        }
    }

    fn corrupt_necrocorns(&mut self, events: &mut Vec<String>) -> f64 {
        let mut gained = 0.0;
        if self.religion.corruption_progress >= 1.0 {
            let convertible = self.amount(Resource::Alicorn).ceil() - 1.0;
            let mut converted = self.religion.corruption_progress.min(convertible).floor();
            if converted > 0.0 {
                self.religion.corruption_progress -= converted;
                self.resources[Resource::Alicorn].amount -= converted;
                if self.effect(Effect::RepayDebtOnNecrocornGeneration) != 0.0 {
                    let paid = self.religion.necrocorn_debt.floor().min(converted);
                    self.religion.necrocorn_debt -= paid;
                    converted -= paid;
                    if paid > 0.0 {
                        events.push(format!("Siphoned {paid:.0} necrocorns to repay Pact debt."));
                    }
                }
                self.resources[Resource::Necrocorn].amount += converted;
                gained = converted;
                self.apply_upgrades(&Some(EffectUpdates(vec![EffectUpdate::Ziggurat(vec![
                    Z::SkyPalace,
                    Z::UnicornUtopia,
                    Z::Sunspire,
                ])])));
            }
            if self.religion.corruption_progress >= 1.0 {
                self.religion.corruption_progress = 1.0;
            }
        }
        gained
    }

    pub(crate) fn religion_fast_forward(
        &mut self,
        mut days: f64,
        events: &mut Vec<String>,
    ) -> Result<(), crate::fast_forward::SettlementError> {
        let times = days * 10.0;
        let chance = self.effect(Effect::TemporalParadoxChance);
        if chance > 0.0 {
            let paradox_days = 10.0 + self.effect(Effect::TemporalParadoxDay);
            let interval = paradox_days + 100.0 * (1.0 / chance).max(1.0);
            days -= (days * paradox_days / interval).floor();
        }
        let ticks_per_day = times / days;
        let threshold = f64::from(self.policy(crate::content::Policy::FeedingFrenzy));
        let consumption = self.effect(Effect::NecrocornPerDay);
        let siphoning = self.effect(Effect::RepayDebtOnNecrocornGeneration) != 0.0;
        let mut remaining_days = days;
        let mut remaining_ticks = times;
        while remaining_days > 0.0 || remaining_ticks > 0.0 {
            let mut edge = f64::INFINITY;
            if !siphoning && consumption < 0.0 {
                let stock = self.amount(Resource::Necrocorn);
                edge = if stock > threshold {
                    let mut modifier = if self.religion.necrocorn_debt > 0.0 {
                        1.0 + 0.15 * (1.0 + self.effect(Effect::DeficitRecoveryRatio) / 2.0)
                    } else {
                        1.0
                    };
                    if stock + consumption * modifier < 0.0 {
                        modifier = ((consumption * modifier + stock) / consumption).max(0.0);
                    }
                    ((stock - threshold) / (-consumption * modifier)).ceil()
                } else {
                    let ticks = ((1.0 + (threshold - stock).floor()
                        - self.religion.corruption_progress)
                        / self.corruption_production(Some(false)).per_tick)
                        .ceil();
                    (ticks / ticks_per_day).ceil()
                };
            }
            if edge.is_nan() {
                edge = f64::INFINITY;
            }
            let part_days = remaining_days.min(edge);
            let part_ticks = if part_days < 1.0 {
                remaining_ticks
            } else {
                (part_days * ticks_per_day).ceil().min(remaining_ticks)
            };
            if part_days == 0.0 && part_ticks == 0.0 {
                return Err(crate::fast_forward::SettlementError::Stalled);
            }
            self.necrocorns_fast_forward_segment(
                part_days, part_ticks, threshold, siphoning, events,
            );
            remaining_days -= part_days;
            remaining_ticks -= part_ticks;
        }
        self.trigger_order_of_void(times);
        Ok(())
    }

    fn necrocorns_fast_forward_segment(
        &mut self,
        days: f64,
        times: f64,
        threshold: f64,
        siphoning: bool,
        events: &mut Vec<String>,
    ) {
        if self.amount(Resource::Alicorn) <= 0.0 {
            self.consume_necrocorns(days);
            return;
        }
        let unpenalized = self.corruption_production(Some(false)).per_tick;
        let penalized = self.corruption_production(Some(true)).per_tick;
        let target = 1.0 + (threshold - self.amount(Resource::Necrocorn)).floor();
        if !siphoning {
            if unpenalized > 0.0 {
                let ticks = ((target - self.religion.corruption_progress) / unpenalized)
                    .ceil()
                    .clamp(0.0, times);
                self.religion.corruption_progress +=
                    unpenalized * ticks + penalized * (times - ticks);
            }
            self.corrupt_necrocorns(events);
            self.consume_necrocorns(days);
            return;
        }
        let ticks_per_day = times / days;
        let debt_per_tick = -self.effect(Effect::NecrocornPerDay) / ticks_per_day;
        let mut unpenalized_ticks = 0.0;
        if self.amount(Resource::Necrocorn) <= threshold && times > 0.0 {
            let mut number = target;
            let mut elapsed = 0.0;
            while elapsed < times {
                elapsed = ((number - self.religion.corruption_progress) / unpenalized).ceil();
                let debt = self.religion.necrocorn_debt + elapsed * debt_per_tick;
                let needed = target + debt.floor();
                if number >= needed {
                    break;
                }
                number = needed;
                if debt_per_tick >= unpenalized
                    && number > (target + self.religion.necrocorn_debt) * 2.0
                {
                    number = f64::INFINITY;
                    break;
                }
            }
            unpenalized_ticks = ((number - self.religion.corruption_progress) / unpenalized)
                .ceil()
                .clamp(0.0, times);
        }
        let unpenalized_days = (unpenalized_ticks / ticks_per_day).floor();
        let unpenalized_days = if unpenalized_days.is_nan() {
            0.0
        } else {
            unpenalized_days
        };
        let penalized_days = days - unpenalized_days;
        if unpenalized_days > 0.0 {
            self.consume_necrocorns(unpenalized_days);
        }
        if unpenalized_ticks > 0.0 {
            self.religion.corruption_progress += unpenalized * unpenalized_ticks;
            self.corrupt_necrocorns(events);
        }
        if penalized_days > 0.0 {
            self.consume_necrocorns(penalized_days);
        }
        if times > unpenalized_ticks {
            self.religion.corruption_progress += penalized * (times - unpenalized_ticks);
        }
        self.corrupt_necrocorns(events);
    }

    pub(crate) fn trigger_order_of_void(&mut self, times: f64) {
        if self.perk(Perk::VoidOrder) {
            let converted = times
                * self.calculate_resource_rate(Resource::Faith)
                * 0.1
                * (1.0 + self.effect(Effect::VoidResonance));
            self.religion.worship += converted * (1.0 + self.apocrypha_bonus() / 4.0);
        }
    }
    pub(crate) fn refresh_debt_payment(&mut self) {
        self.religion.debt_payment_price = self.religion.necrocorn_debt.ceil();
        self.items.pacts[Pact::PayDebt as usize].unlocked = self.religion.necrocorn_debt > 0.0;
    }
    pub fn effective_black_pyramids(&self) -> f64 {
        f64::from(self.item_count(Z::BlackPyramid))
            + f64::from(
                self.items.challenges[Challenge::BlackSky as usize].completions > 0
                    && !self.challenge_active(Challenge::BlackSky),
            )
    }
    pub fn religious_upgrade_repeatable(&self, upgrade: ReligiousUpgrade) -> bool {
        match upgrade {
            ReligiousUpgrade::Sun(id) => self.religion.repeatable.contains(id),
            _ => true,
        }
    }
    pub fn religious_prices(&self, upgrade: ReligiousUpgrade) -> Vec<Price> {
        self.religious_prices_at_count(upgrade, self.item_count(upgrade.purchase()) as u32)
    }

    pub(crate) fn religious_prices_at_count(
        &self,
        upgrade: ReligiousUpgrade,
        count: u32,
    ) -> Vec<Price> {
        let item = upgrade.purchase();
        let row = item.definition();
        let count = f64::from(count);
        let mut prices: Vec<_> = row
            .prices
            .iter()
            .map(|price| {
                let ratio = if matches!(upgrade, ReligiousUpgrade::Ziggurat(_))
                    && price.resource == Resource::Ivory
                {
                    (row.price_ratio(0) + self.effect(Effect::ZigguratIvoryPriceRatio)).max(1.0)
                } else {
                    row.price_ratio(0)
                };
                Price {
                    resource: price.resource,
                    amount: price.amount
                        * ratio.powf(count)
                        * (1.0
                            - limited_dr(
                                self.resource_effect(
                                    price.resource,
                                    crate::content::ResourceEffect::CostReduction,
                                ),
                                1.0,
                            )),
                }
            })
            .collect();
        if matches!(upgrade, ReligiousUpgrade::Sun(_)) {
            for price in &mut prices {
                if matches!(price.resource, Resource::Faith | Resource::Gold) {
                    price.amount *= 1.0 + self.effect(Effect::ReligionUpgradesDiscount);
                }
            }
            self.leader_discount(&mut prices, crate::content::KittenTrait::Wise);
        }
        prices
    }
    pub(crate) fn buy_religious_upgrade(
        &mut self,
        upgrade: ReligiousUpgrade,
        amount: BuildAmount,
    ) -> Result<String, ActionError> {
        if !self.religious_upgrade_available(upgrade) {
            return Err(ActionError::ReligionLocked);
        }
        let maximum = match amount {
            BuildAmount::Count(count) => count,
            BuildAmount::All => 10000,
        };
        if maximum == 0 {
            return Err(ActionError::InvalidBuildingAmount);
        }
        let item = upgrade.purchase();
        let repeatable = self.religious_upgrade_repeatable(upgrade);
        if !repeatable && self.item_count(item) > 0 {
            return Err(ActionError::ItemLimit);
        }
        let maximum = if repeatable { maximum } else { 1 };
        let mut bought = 0;
        for _ in 0..maximum {
            let prices = self.religious_prices(upgrade);
            if !self.can_afford(&prices) {
                break;
            }
            item.record_purchase(&mut self.items)?;
            self.pay(&prices);
            bought += 1;
        }
        if bought == 0 {
            return Err(ActionError::InsufficientResources);
        }
        self.apply_unlocks(&item.definition().unlocks);
        match upgrade {
            ReligiousUpgrade::Sun(id) => id.recalculate(self),
            ReligiousUpgrade::Ziggurat(id) => id.recalculate(self),
            ReligiousUpgrade::Cryptotheology(id) => id.recalculate(self),
        }
        if matches!(upgrade, ReligiousUpgrade::Ziggurat(Z::BlackPyramid)) {
            self.update_pyramid();
        }
        self.apply_upgrades(&item.definition().upgrades);
        let target = match upgrade {
            ReligiousUpgrade::Sun(id) => Some(crate::undo::UndoTarget::Religion(id)),
            ReligiousUpgrade::Ziggurat(id) => Some(crate::undo::UndoTarget::Ziggurat(id)),
            ReligiousUpgrade::Cryptotheology(_) => None,
        };
        if let Some(target) = target {
            self.record_undo(crate::undo::UndoAction::RemoveBuilt {
                target,
                count: bought,
            });
        }
        Ok(format!("Purchased {} x{bought}.", upgrade.label()))
    }
    pub(crate) fn sell_religion_upgrade(
        &mut self,
        upgrade: R,
        amount: crate::SaleAmount,
    ) -> Result<String, ActionError> {
        if !self.religion.repeatable.contains(upgrade) || self.item_count(upgrade) <= 1 {
            return Err(ActionError::ReligionLocked);
        }
        let undo_count =
            if matches!(amount, crate::SaleAmount::All) && self.settings.skip_confirmations {
                self.item_count(upgrade)
            } else {
                0
            };
        let count = match amount {
            crate::SaleAmount::Count(count) => count.min(self.item_count(upgrade) - 1),
            crate::SaleAmount::All => self.item_count(upgrade) - 1,
        };
        if count == 0 {
            return Err(ActionError::InvalidBuildingAmount);
        }
        use crate::ResourceBehavior;
        for _ in 0..count {
            let row = &mut self.items.religion[upgrade as usize];
            row.count -= 1;
            row.active = row.active.min(row.count);
            for price in self.religious_prices(ReligiousUpgrade::Sun(upgrade)) {
                if price.resource.is_refundable(self) {
                    self.add(price.resource, price.amount * 0.5);
                }
            }
        }
        upgrade.recalculate(self);
        if upgrade.definition().upgrades.is_some() {
            self.apply_upgrades(&upgrade.definition().upgrades);
        } else {
            self.refresh_rates();
            self.refresh_rates();
        }
        self.record_undo(crate::undo::UndoAction::RestoreSold {
            target: crate::undo::UndoTarget::Religion(upgrade),
            count: if undo_count > 0 { undo_count } else { count },
        });
        Ok(format!("Sold {} x{count}.", upgrade.label()))
    }
    pub fn pact_prices(&self, pact: Pact) -> Vec<Price> {
        if pact == Pact::PayDebt {
            return vec![Price {
                resource: Resource::Necrocorn,
                amount: self.religion.debt_payment_price,
            }];
        }
        let mut prices = pact.definition().prices.clone();
        for price in &mut prices {
            price.amount *= 1.0
                - limited_dr(
                    self.resource_effect(
                        price.resource,
                        crate::content::ResourceEffect::CostReduction,
                    ),
                    1.0,
                );
        }
        let upfront = self.effect(Effect::PactNecrocornUpfrontCost);
        if !pact.definition().flags.special && upfront > 0.0 {
            prices.push(Price {
                resource: Resource::Necrocorn,
                amount: upfront,
            });
        }
        prices
    }
    pub fn pact_available(&self, pact: Pact) -> bool {
        self.items.pacts[pact as usize].unlocked
    }
    pub fn pacts_visible(&self) -> bool {
        self.item_count(Z::BlackPyramid) > 0
            && (self.item_count(T::Mausoleum) > 0
                || self.policy(crate::content::Policy::RadicalXenophobia))
    }
    pub(crate) fn sign_pact(
        &mut self,
        pact: Pact,
        amount: BuildAmount,
    ) -> Result<String, ActionError> {
        if pact.definition().flags.special || !self.pact_available(pact) {
            return Err(ActionError::ReligionLocked);
        }
        self.refresh_rates();
        let cost = -pact
            .effects(self)
            .get(&Effect::PactsAvailable)
            .copied()
            .unwrap_or(0.0);
        if self.effect(Effect::PactsAvailable) < cost {
            return Err(ActionError::NoPactCapacity);
        }
        let requested = match amount {
            BuildAmount::Count(count) => count,
            // The hosted Pact controller forwards All through its single-purchase path.
            BuildAmount::All => 1,
        };
        if requested == 0 {
            return Err(ActionError::InvalidBuildingAmount);
        }
        let maximum = if cost > 0.0 {
            requested.min((self.effect(Effect::PactsAvailable) / cost).ceil() as u32)
        } else {
            requested
        };
        let mut bought = 0;
        for _ in 0..maximum {
            let prices = self.pact_prices(pact);
            if !self.can_afford(&prices) {
                break;
            }
            pact.record_purchase(&mut self.items)?;
            self.pay(&prices);
            bought += 1;
        }
        if bought == 0 {
            return Err(ActionError::InsufficientResources);
        }
        if self.effect(Effect::PactNecrocornUpfrontCost) <= 0.0 {
            self.religion.necrocorn_debt += 0.5 * f64::from(bought);
        }
        self.apply_unlocks(&pact.definition().unlocks);
        self.apply_upgrades(&pact.definition().upgrades);
        self.apply_upgrades(&Some(EffectUpdates(vec![
            EffectUpdate::Policies(vec![crate::content::Policy::FeedingFrenzy]),
            EffectUpdate::Pacts(vec![Pact::PayDebt]),
        ])));
        self.items.ziggurat[Z::BlackPyramid as usize].jammed = false;
        self.record_undo(crate::undo::UndoAction::RemoveBuilt {
            target: crate::undo::UndoTarget::Pact(pact),
            count: bought,
        });
        Ok(format!("Signed {} x{bought}.", pact.label()))
    }
    pub(crate) fn repay_pact_debt(&mut self) -> Result<String, ActionError> {
        if !self.pact_available(Pact::PayDebt) {
            return Err(ActionError::ReligionLocked);
        }
        self.refresh_rates();
        let prices = self.pact_prices(Pact::PayDebt);
        if !self.can_afford(&prices) {
            return Err(ActionError::InsufficientResources);
        }
        Pact::PayDebt.record_purchase(&mut self.items)?;
        self.pay(&prices);
        self.apply_upgrades(&Some(EffectUpdates(vec![EffectUpdate::Pacts(vec![
            Pact::PayDebt,
        ])])));
        Ok("Repaid Pact debt.".to_owned())
    }
    fn consume_necrocorns(&mut self, days: f64) {
        let consumption = self.effect(Effect::NecrocornPerDay);
        if self.effect(Effect::RepayDebtOnNecrocornGeneration) != 0.0 {
            self.religion.necrocorn_debt -= consumption * days;
        } else {
            let mut multiplier = if self.religion.necrocorn_debt > 0.0 {
                1.0 + 0.15 * (1.0 + self.effect(Effect::DeficitRecoveryRatio) / 2.0)
            } else {
                1.0
            };
            if self.amount(Resource::Necrocorn) + consumption * days * multiplier < 0.0 {
                self.religion.necrocorn_debt +=
                    (-consumption * days - self.amount(Resource::Necrocorn)).max(0.0);
                multiplier = 1.0;
            } else if self.religion.necrocorn_debt > 0.0 {
                self.religion.necrocorn_debt = (self.religion.necrocorn_debt
                    + consumption
                        * days
                        * 0.15
                        * (1.0 + self.effect(Effect::DeficitRecoveryRatio)))
                .max(0.0);
            }
            self.apply_resource_flow(Resource::Necrocorn, consumption * days * multiplier);
        }
    }

    pub(crate) fn religion_new_day(&mut self, events: &mut Vec<String>) {
        self.consume_necrocorns(1.0);
        self.update_pyramid();
        self.refresh_debt_payment();
        if self.religion.necrocorn_debt >= 50.0 {
            for cat in &mut self.village.kittens {
                cat.skills.fill(0.0);
            }
            let fractured = &mut self.items.pacts[Pact::Fractured as usize];
            fractured.count = 1;
            fractured.active = 1;
            self.apply_upgrades(&Some(EffectUpdates(vec![
                EffectUpdate::Transcendence(vec![T::Mausoleum]),
                EffectUpdate::Policies(vec![
                    crate::content::Policy::RadicalXenophobia,
                    crate::content::Policy::FeedingFrenzy,
                ]),
                EffectUpdate::Pacts(vec![Pact::Fractured]),
            ])));
            self.religion.necrocorn_debt = 0.0;
            events
                .push("The Pacts have fractured. Alicorns and kitten skills are lost.".to_owned());
            self.resources[Resource::Alicorn].amount = 0.0;
            if self.religion.pyramid_before_debt.is_some() {
                self.religion.pyramid_before_debt = Some(PyramidBonuses::default());
            }
            self.update_pyramid();
        }
    }
    pub(crate) fn religious_visitors_new_years(
        &mut self,
        years: u64,
        random: &mut impl FnMut() -> f64,
        events: &mut Vec<String>,
    ) {
        use crate::content::Race;
        let pyramids = self.effective_black_pyramids();
        let markers = f64::from(self.item_count(Z::Marker))
            * (1.0 + self.effect(Effect::CorruptionBoostRatioChallenge));
        if pyramids > 0.0
            && (random() * 1000.0).floor() < 35.0 * pyramids * years as f64 * (1.0 + 0.1 * markers)
            && self.diplomacy.elders.remaining_days == 0
            && self.diplomacy.discovered.iter().next().is_some()
        {
            self.diplomacy.discovered.insert(Race::Leviathans);
            self.diplomacy.elders.remaining_days =
                (400.0 * (5.0 + self.diplomacy.elders.energy.floor())) as u64;
            if self.diplomacy.elders.auto_pin {
                self.diplomacy.pinned.insert(Race::Leviathans);
            }
            events.push("The Elders have arrived.".to_owned());
        }
        if self.diplomacy.discovered.contains(Race::Leviathans) {
            self.items.challenges[Challenge::BlackSky as usize].unlocked = true;
        }
    }

    pub(crate) fn alicornmancy_new_year(&mut self, events: &mut Vec<String>) {
        if self.calendar.year.is_multiple_of(2) {
            self.alicornmancy_years(1, events);
        }
    }

    pub(crate) fn alicornmancy_years(&mut self, two_year_periods: u64, events: &mut Vec<String>) {
        if self.perk(Perk::Alicornmancy)
            && self.challenge_active(Challenge::Pacifism)
            && self.research.researched.contains(crate::Tech::Animal)
            && self.amount(Resource::Unicorns) < 2.0
        {
            self.add(
                Resource::Unicorns,
                (2.0 - self.amount(Resource::Unicorns)).min(two_year_periods as f64),
            );
            events.push("A unicorn has joined the village.".to_owned());
        }
    }
    pub fn transform_yield(&self, transform: ReligiousTransform) -> f64 {
        match transform {
            ReligiousTransform::Unicorns => f64::from(self.active(Building::Ziggurat)),
            ReligiousTransform::Alicorns => 1.0 + self.effect(Effect::TcRefineRatio),
            ReligiousTransform::TimeCrystals => {
                1.0 + self.effect(Effect::RelicRefineRatio) * self.effective_black_pyramids()
            }
        }
    }
    pub fn transform_limit(&self, transform: ReligiousTransform) -> f64 {
        let (from, to, price) = transform.resources();
        let mut count = (self.amount(from) / price).floor();
        if let Some(cap) = self.capacity(to)
            && count > 1.0
        {
            count = count
                .min(((cap - self.amount(to)) / self.transform_yield(transform)).ceil())
                .max(1.0);
        }
        count
    }
    pub fn transform_quantity(
        &self,
        transform: ReligiousTransform,
        amount: TransformAmount,
    ) -> f64 {
        match amount {
            TransformAmount::Count(count) => f64::from(count),
            TransformAmount::All => self.transform_limit(transform),
            TransformAmount::Half => (self.transform_limit(transform) / 2.0).floor(),
            TransformAmount::Fifth => (self.transform_limit(transform) / 5.0).floor(),
        }
    }
    pub fn transform_available(&self, transform: ReligiousTransform) -> bool {
        if !self.religion.visible || self.active(Building::Ziggurat) == 0 {
            return false;
        }
        match transform {
            ReligiousTransform::Unicorns => true,
            ReligiousTransform::Alicorns => {
                self.amount(Resource::Alicorn) >= 25.0
                    || self.amount(Resource::Alicorn) > 0.0
                        && self.resources[Resource::TimeCrystal].unlocked
            }
            ReligiousTransform::TimeCrystals => self.amount(Resource::TimeCrystal) >= 25.0,
        }
    }
    pub(crate) fn transform_religious_resource(
        &mut self,
        transform: ReligiousTransform,
        amount: TransformAmount,
    ) -> Result<String, ActionError> {
        if !self.transform_available(transform) {
            return Err(ActionError::ReligionLocked);
        }
        let count = self.transform_quantity(transform, amount);
        let (from, to, price) = transform.resources();
        let paid = price * count;
        if count <= 0.0 || !paid.is_finite() || self.amount(from) < paid {
            return Err(ActionError::InsufficientResources);
        }
        let attempted = self.transform_yield(transform) * count;
        self.add(from, -paid);
        let gained = self.add(to, attempted);
        if matches!(transform, ReligiousTransform::Unicorns) {
            self.statistics.lifetime.unicorns_sacrificed += paid;
        }
        let overflow = if self.capacity(to).is_some()
            && !(gained == 0.0 && attempted > 0.0 && self.amount(to) / attempted > 1e15)
        {
            attempted - gained
        } else {
            0.0
        };
        if matches!(transform, ReligiousTransform::Alicorns) {
            self.apply_upgrades(&Some(EffectUpdates(vec![EffectUpdate::Ziggurat(vec![
                Z::SkyPalace,
                Z::UnicornUtopia,
                Z::Sunspire,
            ])])));
        }
        if overflow > 0.001 && to == Resource::Tears {
            self.pollution.amount += overflow * self.effect(Effect::CathPollutionPerTearOvercapped);
        }
        self.record_undo(crate::undo::UndoAction::Refine {
            from,
            to,
            spent: paid,
            gained,
        });
        Ok(format!(
            "{}: +{gained:.3} {}.",
            transform.label(),
            to.label()
        ))
    }
    pub(crate) fn refine_tears(&mut self, count: u32) -> Result<String, ActionError> {
        if !self.religion.visible
            || self.active(Building::Ziggurat) == 0
            || !self.items.ziggurat[Z::BlackPyramid as usize].unlocked
        {
            return Err(ActionError::ReligionLocked);
        }
        if count == 0 {
            return Err(ActionError::InvalidBuildingAmount);
        }
        let cap = self.capacity(Resource::Sorrow).unwrap_or(0.0);
        let mut refined = 0;
        while refined < count
            && self.amount(Resource::Tears) >= 10000.0
            && self.amount(Resource::Sorrow) < cap
        {
            self.add(Resource::Tears, -10000.0);
            self.resources[Resource::Sorrow].amount += 1.0;
            refined += 1;
        }
        if refined == 0 {
            return Err(ActionError::InsufficientResources);
        }
        self.record_undo(crate::undo::UndoAction::Refine {
            from: Resource::Tears,
            to: Resource::Sorrow,
            spent: 10000.0 * f64::from(refined),
            gained: f64::from(refined),
        });
        Ok(format!("Refined tears into {refined} sorrow."))
    }
    pub(crate) fn cache_pyramid_bonuses(&mut self) {
        let tier = (f64::from(self.religion.transcendence_tier) - 24.0).max(1.0);
        let cemetery = Z::UnicornGraveyard
            .effects(self)
            .get(&Effect::BlackLibraryBonus)
            .copied()
            .unwrap_or(0.0);
        self.religion.pyramid_before_debt = Some(PyramidBonuses {
            storage: self.effect(Effect::PactGlobalResourceRatio) * tier,
            production: self.effect(Effect::PactGlobalProductionRatio) * tier,
            faith: self.effect(Effect::PactFaithRatio) * tier,
            space_compendia: self.effect(Effect::PactSpaceCompendiumRatio) * tier,
            yearly: self.effect(Effect::PactPerYearRatio) * tier,
            crafting: self.effect(Effect::PactcraftRatio) * tier,
            engineers: self.effect(Effect::PactUniversalKnowHow) * tier,
            time: self.effect(Effect::PacttimeRatio) * tier,
            debt_recovery: self.effect(Effect::PactDeficitRecoveryRatio),
            black_library: self.effect(Effect::PactBlackLibraryBoost)
                * tier
                * cemetery
                * (1.0 + f64::from(self.item_on(Z::UnicornGraveyard))),
        });
    }
    pub(crate) fn update_pyramid(&mut self) {
        if !self.items.ziggurat[Z::BlackPyramid as usize].jammed {
            self.cache_pyramid_bonuses();
            self.items.ziggurat[Z::BlackPyramid as usize].jammed = true;
        }
        let Some(before) = self.religion.pyramid_before_debt else {
            return;
        };
        let penalty = self.debt_penalty_ratio();
        let mut effects = Z::BlackPyramid.effects(self).into_owned();
        let mut changed = false;
        for (key, value) in before.entries() {
            let value = value
                * if key == Effect::DeficitRecoveryRatio {
                    1.0
                } else {
                    penalty
                };
            if key != Effect::DeficitRecoveryRatio
                && effects.get(&key).copied().unwrap_or(0.0) != value
            {
                changed = true;
            }
            effects.insert(key, value);
        }
        self.religion.ziggurat_effects[Z::BlackPyramid as usize] =
            (effects != Z::BlackPyramid.definition().effects).then_some(effects);
        if changed {
            self.apply_upgrades(&Z::BlackPyramid.definition().upgrades);
        }
    }
    pub(crate) fn recalculate_all_effects(&mut self) {
        use crate::PolicyBehavior;
        self.apply_upgrades(&Some(EffectUpdates(vec![
            EffectUpdate::Buildings(vec![Building::Warehouse]),
            EffectUpdate::SpaceBuildings(vec![crate::content::SpaceBuilding::Hydroponics]),
        ])));
        let groups = EffectUpdates(vec![
            EffectUpdate::Policies(crate::content::Policy::ALL.to_vec()),
            EffectUpdate::Jobs(crate::Job::ALL.to_vec()),
            EffectUpdate::Upgrades(crate::content::Upgrade::ALL.to_vec()),
            EffectUpdate::Buildings(Building::ALL.to_vec()),
            EffectUpdate::SpaceBuildings(crate::content::SpaceBuilding::ALL.to_vec()),
            EffectUpdate::Planets(crate::content::Planet::ALL.to_vec()),
            EffectUpdate::Chronoforge(crate::content::ChronoforgeUpgrade::ALL.to_vec()),
            EffectUpdate::VoidSpace(crate::content::VoidUpgrade::ALL.to_vec()),
            EffectUpdate::Ziggurat(Z::ALL.to_vec()),
            EffectUpdate::Religion(R::ALL.to_vec()),
            EffectUpdate::Transcendence(T::ALL.to_vec()),
            EffectUpdate::Pacts(Pact::ALL.to_vec()),
            EffectUpdate::Challenges(Challenge::ALL.to_vec()),
        ]);
        self.apply_upgrades(&Some(groups));
        crate::content::Policy::Authocracy.recalculate(self);
        self.refresh_rates();
    }
}
