use crate::content::{
    Challenge, Effect, Perk, Policy, Price, Race, Tech, Upgrade, ZigguratUpgrade,
};
use crate::flags::RaceSet;
use crate::math::{binomial, irwin_hall, limited_dr};
use crate::{ActionError, BuildAmount, Building, Game, Resource};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Deserialize)]
pub struct RaceDefinition {
    pub name: String,
    pub label: String,
    pub standing: f64,
    #[serde(default)]
    pub hidden: bool,
    #[serde(default, rename = "embassyPrices")]
    pub embassy_prices: Vec<Price>,
    pub buys: Vec<Price>,
    pub sells: Vec<TradeOffer>,
    #[serde(default)]
    pub unlocks: crate::content::Unlocks,
}

#[derive(Clone, Copy, Debug, Default, Deserialize)]
pub struct SeasonalTrade {
    pub spring: f64,
    pub summer: f64,
    pub autumn: f64,
    pub winter: f64,
}
impl SeasonalTrade {
    fn at(self, season: crate::Season) -> f64 {
        match season {
            crate::Season::Spring => self.spring,
            crate::Season::Summer => self.summer,
            crate::Season::Autumn => self.autumn,
            crate::Season::Winter => self.winter,
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize)]
pub struct TradeOffer {
    #[serde(rename = "name")]
    pub resource: Resource,
    #[serde(rename = "value")]
    pub amount: f64,
    pub chance: f64,
    pub width: f64,
    #[serde(default, rename = "minLevel")]
    pub embassy_level: u32,
    #[serde(default)]
    pub seasons: Option<SeasonalTrade>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EmbassyNation {
    Lizards,
    Sharks,
    Griffins,
    Nagas,
    Zebras,
    Spiders,
    Dragons,
}
impl EmbassyNation {
    pub const ALL: [Self; 7] = [
        Self::Lizards,
        Self::Sharks,
        Self::Griffins,
        Self::Nagas,
        Self::Zebras,
        Self::Spiders,
        Self::Dragons,
    ];
    pub fn race(self) -> Race {
        match self {
            Self::Lizards => Race::Lizards,
            Self::Sharks => Race::Sharks,
            Self::Griffins => Race::Griffins,
            Self::Nagas => Race::Nagas,
            Self::Zebras => Race::Zebras,
            Self::Spiders => Race::Spiders,
            Self::Dragons => Race::Dragons,
        }
    }
}
impl Race {
    pub fn embassy_nation(self) -> Option<EmbassyNation> {
        EmbassyNation::ALL
            .into_iter()
            .find(|nation| nation.race() == self)
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TradeAmount {
    Count(u32),
    All,
    Half,
    Fifth,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FeedAmount {
    Count(u32),
    All,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunOrigin {
    #[default]
    Fresh,
    Inherited,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AmbassadorEffects {
    pub volume: f64,
    pub embassy_cap: f64,
    pub blueprint_chance: f64,
    pub spice_chance: f64,
    pub resource_chance: f64,
    pub culture_consumption: f64,
    pub spice_consumption: f64,
}
impl AmbassadorEffects {
    pub(crate) fn values(self) -> [f64; 7] {
        [
            self.volume,
            self.embassy_cap,
            self.blueprint_chance,
            self.spice_chance,
            self.resource_chance,
            self.culture_consumption,
            self.spice_consumption,
        ]
    }
    pub(crate) fn add_worker(&mut self, factor: f64, culture: f64, spice: f64) {
        self.volume += 0.0007 * factor;
        self.embassy_cap += 0.00133 * factor;
        self.blueprint_chance += 0.00008 * factor;
        self.spice_chance += 0.00009 * factor;
        self.resource_chance += 0.00003 * factor;
        self.culture_consumption += culture * factor;
        self.spice_consumption += spice * factor;
    }
    fn supplied(self, ratio: f64) -> Self {
        let cap = self.embassy_cap * ratio;
        Self {
            volume: self.volume * ratio,
            embassy_cap: if cap > 1.0 { cap.sqrt() } else { cap },
            blueprint_chance: limited_dr(self.blueprint_chance * ratio, 0.25),
            spice_chance: limited_dr(self.spice_chance * ratio, 0.25),
            resource_chance: limited_dr(self.resource_chance * ratio, 0.25),
            culture_consumption: self.culture_consumption * ratio,
            spice_consumption: self.spice_consumption * ratio,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AmbassadorState {
    pub culture_per_worker: f64,
    pub spice_per_worker: f64,
    pub production: AmbassadorEffects,
    pub effective: AmbassadorEffects,
}
impl Default for AmbassadorState {
    fn default() -> Self {
        Self {
            culture_per_worker: 20.0,
            spice_per_worker: 0.8,
            production: Default::default(),
            effective: Default::default(),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Elders {
    pub energy: f64,
    pub remaining_days: u64,
    pub auto_pin: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TradeTerms {
    #[default]
    Standard,
    BlackSkyIronWill {
        free_gold: bool,
        free_catpower: bool,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SharkScribes {
    pub parchment_amount: f64,
    pub parchment_chance: f64,
    pub manuscript_amount: f64,
    pub manuscript_chance: f64,
    pub iron_cost: f64,
}
impl Default for SharkScribes {
    fn default() -> Self {
        Self {
            parchment_amount: 5.0,
            parchment_chance: 0.25,
            manuscript_amount: 3.0,
            manuscript_chance: 0.15,
            iron_cost: 100.0,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Diplomacy {
    pub discovered: RaceSet,
    pub pinned: RaceSet,
    pub embassies: [u32; EmbassyNation::ALL.len()],
    pub elders: Elders,
    pub terms: TradeTerms,
    pub scribes: SharkScribes,
    pub spider_kerosene: bool,
    pub ambassadors: AmbassadorState,
    pub non_random_trades: f64,
    pub penalty_reset_days: u8,
}
impl Diplomacy {
    pub fn embassy_level(&self, nation: EmbassyNation) -> u32 {
        self.embassies[nation as usize]
    }
    pub fn total_embassies(&self) -> u64 {
        self.embassies.into_iter().map(u64::from).sum()
    }
    pub(crate) fn is_valid(&self) -> bool {
        let s = self.scribes;
        [
            self.elders.energy,
            self.non_random_trades,
            s.parchment_amount,
            s.parchment_chance,
            s.manuscript_amount,
            s.manuscript_chance,
            s.iron_cost,
            self.ambassadors.culture_per_worker,
            self.ambassadors.spice_per_worker,
        ]
        .into_iter()
        .chain(self.ambassadors.production.values())
        .chain(self.ambassadors.effective.values())
        .all(|value| value.is_finite() && value >= 0.0)
            && self.penalty_reset_days <= 45
    }
}

impl Game {
    fn discover_race(&mut self, random: &mut impl FnMut() -> f64) -> Option<Race> {
        let known = self.diplomacy.discovered;
        let ordinary: Vec<_> = Race::ALL
            .into_iter()
            .filter(|race| !known.contains(*race) && !race.definition().hidden)
            .collect();
        let hidden = Race::ALL
            .into_iter()
            .any(|race| !known.contains(race) && race.definition().hidden);
        if ordinary.is_empty() && !hidden {
            return None;
        }
        let special = [
            (Race::Nagas, self.amount(Resource::Culture) >= 1500.0),
            (Race::Zebras, self.amount(Resource::Ship) >= 1.0),
            (
                Race::Spiders,
                self.amount(Resource::Ship) >= 100.0
                    && self.capacity(Resource::Science).unwrap_or(0.0) > 125000.0,
            ),
            (
                Race::Dragons,
                self.research.researched.contains(Tech::NuclearFission),
            ),
        ]
        .into_iter()
        .find_map(|(race, allowed)| (!known.contains(race) && allowed).then_some(race));
        let discovered = special.or_else(|| {
            ordinary
                .get((random() * ordinary.len() as f64).floor() as usize)
                .copied()
        });
        if let Some(race) = discovered {
            self.diplomacy.discovered.insert(race);
            if race == Race::Zebras {
                self.items.upgrades.unlocked.insert(Upgrade::Caravanserai);
                self.items.policies.unlocked.extend([
                    Policy::ZebraRelationsAppeasement,
                    Policy::ZebraRelationsBellicosity,
                ]);
            }
        }
        discovered
    }
    pub(crate) fn explore(
        &mut self,
        random: &mut impl FnMut() -> f64,
    ) -> Result<String, ActionError> {
        if !self.trade_visible() {
            return Err(ActionError::TradeLocked);
        }
        let cost = [Price {
            resource: Resource::Manpower,
            amount: 1000.0,
        }];
        if !self.can_afford(&cost) {
            return Err(ActionError::InsufficientResources);
        }
        self.pay(&cost);
        if let Some(race) = self.discover_race(random) {
            Ok(format!("Discovered {}.", race.label()))
        } else {
            self.add(Resource::Manpower, 950.0);
            Ok("Explorers found no new trade partner; refunded 950 catpower.".to_owned())
        }
    }
    pub(crate) fn update_diplomacy(
        &mut self,
        random: &mut impl FnMut() -> f64,
        events: &mut Vec<String>,
    ) {
        if !self.trade_visible() {
            let year = if self.perk(Perk::NavigationDiplomacy) && self.amount(Resource::Ship) > 0.0
            {
                0
            } else if self.perk(Perk::Diplomacy) {
                1
            } else if self.karma_kittens > 0.0 {
                5
            } else {
                20
            };
            if self.calendar.year < year {
                return;
            }
            if let Some(race) = self.discover_race(random) {
                events.push(format!("An emissary from {} arrived.", race.label()));
            }
        }
        if self.research.researched.contains(Tech::Writing)
            && (self.perk(Perk::Ambassadors) || self.policy(Policy::BigStickPolicy))
            && EmbassyNation::ALL
                .into_iter()
                .any(|nation| self.diplomacy.discovered.contains(nation.race()))
        {
            self.queue
                .sources
                .insert(crate::queue::QueueSource::Embassies);
        }
        if self.iron_will && self.challenge_active(Challenge::BlackSky) {
            for race in [Race::Sharks, Race::Griffins] {
                if self.diplomacy.discovered.insert(race) {
                    events.push(format!("An emissary from {} arrived.", race.label()));
                }
            }
            self.diplomacy.terms = TradeTerms::BlackSkyIronWill {
                free_gold: !self.upgrade(Upgrade::GoldOre) && self.amount(Resource::Gold) == 0.0,
                free_catpower: !self.upgrade(Upgrade::GoldOre)
                    && self.amount(Resource::Manpower) == 0.0,
            };
        }
    }
    pub(crate) fn diplomacy_new_day(&mut self, events: &mut Vec<String>) {
        if self.diplomacy.penalty_reset_days > 0 {
            self.diplomacy.penalty_reset_days -= 1;
        } else {
            self.diplomacy.non_random_trades = 0.0;
        }
        self.update_shark_scribes();
        if self.diplomacy.elders.remaining_days == 0
            && self.diplomacy.discovered.contains(Race::Leviathans)
        {
            self.diplomacy.discovered.remove(Race::Leviathans);
            self.diplomacy.pinned.remove(Race::Leviathans);
            events.push("The Elders have departed.".to_owned());
        } else {
            self.diplomacy.elders.remaining_days =
                self.diplomacy.elders.remaining_days.saturating_sub(1);
        }
    }
    fn update_shark_scribes(&mut self) {
        if !self.policy(Policy::SharkRelationsScribes) {
            self.diplomacy.scribes = SharkScribes::default();
            return;
        }
        let season = match self.calendar.season {
            crate::Season::Spring => 0.0,
            crate::Season::Summer => 1.0,
            crate::Season::Autumn => 2.0,
            crate::Season::Winter => 3.0,
        };
        let mut elapsed = self.calendar.year as f64 * 2.0
            + (self.calendar.day / 100.0 + season) / 4.0
            - self.calendar.time_offset_years;
        if self.run_origin == RunOrigin::Inherited {
            elapsed += 4000.0;
        }
        elapsed = elapsed.max(0.0);
        let library = 1.0
            + 0.03 * f64::from(self.item_on(crate::content::TranscendenceUpgrade::BlackLibrary));
        let raw = elapsed / 8.0;
        let step = if raw < 301.0 {
            50.0
        } else if raw < 501.0 {
            100.0
        } else if raw < 1501.0 {
            250.0
        } else if raw < 2501.0 {
            500.0
        } else if raw < 10001.0 {
            1250.0
        } else {
            0.0
        };
        self.diplomacy.scribes = SharkScribes {
            parchment_amount: (5.0 + elapsed.powf(1.25) / 1000.0) * library,
            parchment_chance: (0.40 + elapsed / 33333.0).min(1.0),
            manuscript_amount: (3.3 + elapsed / 545.0) * library,
            manuscript_chance: (0.20 + elapsed / 100000.0).min(1.0),
            iron_cost: if step == 0.0 {
                11111.0
            } else {
                (step * (raw / step).floor()).max(125.0)
            },
        };
    }
    pub fn embassy_prices(&self, nation: EmbassyNation) -> Vec<Price> {
        self.embassy_prices_at_level(nation, self.diplomacy.embassy_level(nation))
    }

    pub(crate) fn embassy_prices_at_level(&self, nation: EmbassyNation, level: u32) -> Vec<Price> {
        nation
            .race()
            .definition()
            .embassy_prices
            .iter()
            .map(|price| Price {
                resource: price.resource,
                amount: price.amount
                    * (1.0 - self.effect(Effect::EmbassyCostReduction))
                    * 1.15_f64.powf(f64::from(level) + self.effect(Effect::EmbassyFakeBought)),
            })
            .collect()
    }
    pub fn cheapest_embassy(&self) -> Option<EmbassyNation> {
        EmbassyNation::ALL
            .into_iter()
            .filter(|nation| self.diplomacy.discovered.contains(nation.race()))
            .min_by(|&a, &b| {
                self.embassy_prices(a)[0]
                    .amount
                    .total_cmp(&self.embassy_prices(b)[0].amount)
            })
    }
    pub fn embassy_available(&self, nation: EmbassyNation) -> bool {
        self.diplomacy.discovered.contains(nation.race())
            && self.research.researched.contains(Tech::Writing)
    }
    pub(crate) fn build_embassies(
        &mut self,
        nation: EmbassyNation,
        amount: BuildAmount,
    ) -> Result<String, ActionError> {
        if !self.embassy_available(nation) {
            return Err(ActionError::TradeLocked);
        }
        let limit = match amount {
            BuildAmount::Count(count) => count,
            BuildAmount::All => 10000,
        };
        if limit == 0 {
            return Err(ActionError::InvalidBuildingAmount);
        }
        let mut completed = 0;
        for _ in 0..limit {
            let prices = self.embassy_prices(nation);
            if !self.can_afford(&prices) {
                break;
            }
            let Some(next) = self.diplomacy.embassy_level(nation).checked_add(1) else {
                break;
            };
            self.diplomacy.embassies[nation as usize] = next;
            self.pay(&prices);
            completed += 1;
        }
        if completed == 0 {
            return Err(ActionError::InsufficientResources);
        }
        use crate::content::{EffectUpdate, EffectUpdates};
        self.apply_upgrades(&Some(EffectUpdates(vec![
            EffectUpdate::Jobs(vec![crate::Job::Ambassador]),
            EffectUpdate::Policies(vec![
                Policy::LizardRelationsDiplomats,
                Policy::NagaRelationsArchitects,
                Policy::SpiderRelationsGeologists,
            ]),
        ])));
        self.unlock_relations();
        self.record_undo(crate::undo::UndoAction::RemoveBuilt {
            target: crate::undo::UndoTarget::Embassy(nation),
            count: completed,
        });
        Ok(format!(
            "Built {} embassy x{completed}.",
            nation.race().label()
        ))
    }
    pub(crate) fn unlock_relations(&mut self) {
        use crate::PolicyBehavior;
        if self.perk(Perk::Diplomacy) {
            for policy in Policy::ALL {
                if policy.definition().flags.is_relation && policy.can_unlock(self) {
                    self.items.policies.unlocked.insert(policy);
                }
            }
        }
    }
    pub fn elders_energy_capacity(&self) -> f64 {
        ((f64::from(self.item_count(ZigguratUpgrade::Marker))
            * (1.0 + self.effect(Effect::CorruptionBoostRatioChallenge))
            * 5.0
            + 5.0)
            * (1.0 + self.effect(Effect::LeviathansEnergyModifier)))
        .floor()
    }
    pub(crate) fn feed_elders(&mut self, amount: FeedAmount) -> Result<String, ActionError> {
        if !self.diplomacy.discovered.contains(Race::Leviathans) {
            return Err(ActionError::TradeLocked);
        }
        let requested = match amount {
            FeedAmount::Count(count) => f64::from(count.max(1)),
            FeedAmount::All => f64::MAX,
        };
        let amount = requested.min(self.amount(Resource::Necrocorn)).floor();
        if amount > 0.0 {
            self.diplomacy.elders.energy = (self.diplomacy.elders.energy
                + amount * (1.0 + self.effect(Effect::FeedEldersEfficiencyRatio)))
            .min(self.elders_energy_capacity());
            if self.diplomacy.elders.energy >= 25.0 {
                self.items.challenges[Challenge::UnicornTears as usize].unlocked = true;
            }
            self.resources[Resource::Necrocorn].amount -= amount;
            Ok(format!("Fed Elders {amount} necrocorns."))
        } else {
            self.resources[Resource::Necrocorn].amount = 0.0;
            self.diplomacy.elders.remaining_days = 0;
            Ok("Elders are displeased and will depart tomorrow.".to_owned())
        }
    }
    pub(crate) fn recalculate_ambassadors(&mut self) {
        let extra = self.workers(crate::Job::Ambassador).saturating_sub(5) as f64;
        self.diplomacy.ambassadors.culture_per_worker = 20.0 * (1.0 + 0.025 * extra);
        self.diplomacy.ambassadors.spice_per_worker = 0.8 * (1.0 + 0.001 * extra * extra);
    }
    pub(crate) fn supply_ambassadors(&mut self) {
        self.supply_ambassadors_for(1.0);
    }
    pub(crate) fn supply_ambassadors_for(&mut self, times: f64) {
        let production = self.diplomacy.ambassadors.production;
        let mut fraction = 1.0_f64;
        for (resource, cost) in [
            (Resource::Culture, production.culture_consumption),
            (Resource::Spice, production.spice_consumption),
        ] {
            if cost > 0.0 {
                fraction = fraction.min(self.amount(resource) / (cost * times));
            }
        }
        self.apply_resource_flow(
            Resource::Culture,
            -production.culture_consumption * fraction * times,
        );
        self.apply_resource_flow(
            Resource::Spice,
            -production.spice_consumption * fraction * times,
        );
        self.diplomacy.ambassadors.effective = production.supplied(fraction);
        for (resource, cost) in [
            (
                Resource::Culture,
                self.diplomacy.ambassadors.effective.culture_consumption,
            ),
            (
                Resource::Spice,
                self.diplomacy.ambassadors.effective.spice_consumption,
            ),
        ] {
            self.resources[resource].conversion_rate = crate::math::fix_float(
                self.resource_effect(resource, crate::content::ResourceEffect::PerTickCon) - cost,
            );
        }
    }
    pub fn trade_visible(&self) -> bool {
        self.diplomacy.discovered.iter().next().is_some()
    }
    fn phantom_tradeposts(&self, race: Race) -> f64 {
        self.effect(Effect::GlobalRelationsBonus)
            + self.effect(if race == Race::Zebras {
                Effect::ZebraRelationModifier
            } else {
                Effect::NonZebraRelationModifier
            })
    }
    fn tradepost_effect(&self, key: Effect) -> f64 {
        Building::Tradepost
            .effects(self)
            .get(&key)
            .copied()
            .unwrap_or(0.0)
    }
    pub fn trade_standing(&self, race: Race) -> f64 {
        let standing = race.definition().standing;
        let bonus = self.effect(Effect::StandingRatio)
            + self.phantom_tradeposts(race) * self.tradepost_effect(Effect::StandingRatio);
        if standing < 0.0 {
            (standing + bonus).min(0.0)
        } else if standing == 0.0 {
            if self.policy(Policy::LizardRelationsDiplomats) {
                ((bonus
                    + f64::from(self.race_embassy_level(race))
                        * self.effect(Effect::NeutralRaceEmbassyStanding)
                    - 0.25)
                    / 3.0)
                    .max(0.0)
            } else {
                0.0
            }
        } else {
            standing + bonus / 2.0
        }
    }
    pub fn race_embassy_level(&self, race: Race) -> u32 {
        race.embassy_nation()
            .map_or(0, |nation| self.diplomacy.embassy_level(nation))
    }
    pub fn trade_volume(&self) -> f64 {
        (1.0 + self.effect(Effect::TradeVolume))
            * (1.0 + self.diplomacy.ambassadors.effective.volume)
    }
    fn trade_discounted_cost(&self, gold: bool) -> f64 {
        let free = matches!(
            self.diplomacy.terms,
            TradeTerms::BlackSkyIronWill {
                free_gold: true,
                ..
            }
        ) && gold
            || matches!(
                self.diplomacy.terms,
                TradeTerms::BlackSkyIronWill {
                    free_catpower: true,
                    ..
                }
            ) && !gold;
        let mut cost = if free {
            0.0
        } else if gold {
            15.0
        } else {
            50.0
        };
        cost -= self.effect(if gold {
            Effect::TradeGoldDiscount
        } else {
            Effect::TradeCatpowerDiscount
        });
        if self.challenge_active(Challenge::PostApocalypse) {
            let level = if self.pollution.amount > 0.0 {
                (self.pollution.amount * 10.0 / 1e7)
                    .log10()
                    .floor()
                    .max(0.0)
            } else {
                0.0
            };
            cost *= 1.0 + level;
        }
        cost.max(0.0)
    }
    pub fn trade_prices(&self, race: Race) -> Vec<Price> {
        let mut bought = race.definition().buys[0];
        if race == Race::Sharks {
            bought.amount = self.diplomacy.scribes.iron_cost;
        }
        if race == Race::Griffins
            && matches!(self.diplomacy.terms, TradeTerms::BlackSkyIronWill { .. })
        {
            bought.amount = 400.0;
        }
        bought.amount *= self.trade_volume();
        vec![
            Price {
                resource: Resource::Manpower,
                amount: self.trade_discounted_cost(false),
            },
            Price {
                resource: Resource::Gold,
                amount: self.trade_discounted_cost(true),
            },
            bought,
        ]
    }
    pub fn max_trades(&self, race: Race) -> f64 {
        self.trade_prices(race)
            .into_iter()
            .map(|price| {
                if price.amount == 0.0 {
                    f64::MAX
                } else {
                    (self.amount(price.resource)
                        / price.amount.max(
                            if matches!(price.resource, Resource::Gold | Resource::Manpower) {
                                1.0
                            } else {
                                0.0
                            },
                        ))
                    .floor()
                }
            })
            .fold(f64::MAX, f64::min)
    }
    pub fn trade_quantity(&self, race: Race, amount: TradeAmount) -> f64 {
        match amount {
            TradeAmount::Count(count) => f64::from(count),
            TradeAmount::All => self.max_trades(race),
            TradeAmount::Half => (self.max_trades(race) / 2.0).floor(),
            TradeAmount::Fifth => (self.max_trades(race) / 5.0).floor(),
        }
    }
    pub fn trade_offers(&self, race: Race) -> Vec<TradeOffer> {
        let mut offers = race.definition().sells.clone();
        if race == Race::Sharks {
            let s = self.diplomacy.scribes;
            offers[1].amount = s.parchment_amount;
            offers[1].chance = s.parchment_chance;
            offers[2].amount = s.manuscript_amount;
            offers[2].chance = s.manuscript_chance;
            if matches!(self.diplomacy.terms, TradeTerms::BlackSkyIronWill { .. }) {
                offers[0].resource = Resource::Science;
                offers[0].amount = 80.0;
                offers[0].seasons = Some(SeasonalTrade {
                    spring: 0.0,
                    summer: -0.1,
                    autumn: -0.2,
                    winter: -0.5,
                });
            }
        }
        if race == Race::Spiders && self.diplomacy.spider_kerosene {
            offers.push(TradeOffer {
                resource: Resource::Kerosene,
                amount: 5.0,
                chance: 0.1,
                width: 0.1,
                embassy_level: 10,
                seasons: None,
            });
        }
        offers
    }
    pub fn resource_trade_chance(&self, race: Race, offer: TradeOffer) -> f64 {
        if self.race_embassy_level(race) < offer.embassy_level
            || !(self.resources[offer.resource].unlocked
                || matches!(offer.resource, Resource::Coal | Resource::Uranium)
                || race == Race::Leviathans)
        {
            return 0.0;
        }
        let base = offer.chance + self.diplomacy.ambassadors.effective.resource_chance;
        if base <= 0.0 {
            return 0.0;
        }
        base * (1.0
            + limited_dr(
                f64::from(self.race_embassy_level(race))
                    * if self.iron_will { 0.0025 } else { 0.01 },
                0.75 + self.diplomacy.ambassadors.effective.embassy_cap,
            ))
    }
    pub fn trade_ratio(&self, race: Race) -> f64 {
        let merchant = if self.policy(Policy::SharkRelationsMerchants) {
            (((self.statistics.current_run.trades.max(100.0).log10() - 1.0) * 3.0).round() / 100.0)
                .min(0.3)
        } else {
            0.0
        };
        let pacifism = &self.items.challenges[Challenge::Pacifism as usize];
        let reward = if pacifism.completions > 0 && !pacifism.active {
            let knowledge = self.effect(Effect::TradeKnowledge);
            self.tradepost_effect(Effect::TradeRatio)
                * ((7.0 + knowledge * 3.0) * (0.99 + knowledge * 0.01)).min(
                    f64::from(self.count(Building::Tradepost))
                        * limited_dr(0.099 + knowledge * 0.0075, 0.25),
                )
        } else {
            0.0
        };
        1.0 + self.effect(Effect::TradeRatio)
            + self.leader_trait_bonus(crate::content::KittenTrait::Merchant)
            + merchant
            + self.phantom_tradeposts(race) * self.tradepost_effect(Effect::TradeRatio)
            + reward
    }
    pub(crate) fn trade(
        &mut self,
        race: Race,
        amount: TradeAmount,
        random: &mut impl FnMut() -> f64,
    ) -> Result<String, ActionError> {
        if !self.diplomacy.discovered.contains(race) {
            return Err(ActionError::TradeLocked);
        }
        let count = self.trade_quantity(race, amount);
        if !count.is_finite() || count <= 0.0 || count == f64::MAX {
            return Err(ActionError::InvalidTradeAmount);
        }
        let mut prices = self.trade_prices(race);
        for price in &mut prices {
            price.amount *= count;
        }
        if !self.can_afford(&prices) {
            return Err(ActionError::InsufficientResources);
        }
        self.pay(&prices);
        if self.iron_will && self.challenge_active(Challenge::BlackSky) {
            if race == Race::Griffins {
                self.resources[Resource::Iron].unlocked = true;
            }
            if race == Race::Sharks {
                self.resources[Resource::Science].unlocked = true;
            }
        }
        self.apply_unlocks(&race.definition().unlocks);
        let standing = self.trade_standing(race);
        let penalty = self.diplomacy.non_random_trades;
        let (failed, normal, bonus) = if standing < 0.0 {
            let failed =
                penalty.min(count) + binomial((count - penalty).max(0.0), -standing, random);
            (failed, count - failed, 0.0)
        } else if standing > 0.0 {
            let bonus = if standing >= 1.0 {
                count
            } else {
                binomial((count - penalty).max(0.0), standing, random)
            };
            (0.0, count - bonus, bonus)
        } else {
            (0.0, count, 0.0)
        };
        self.diplomacy.non_random_trades = (penalty - failed).max(0.0);
        let successful = normal + bonus;
        if successful == 0.0 {
            return Ok(format!("Trade with {} failed.", race.label()));
        }
        if race == Race::Leviathans {
            self.diplomacy.elders.remaining_days = self
                .diplomacy
                .elders
                .remaining_days
                .min((100.0 * (4.0 + self.diplomacy.elders.energy.floor())) as u64);
        }
        let ratio = self.trade_ratio(race);
        let volume = self.trade_volume();
        let energy = if race == Race::Leviathans {
            1.0 + self.diplomacy.elders.energy * 0.02
        } else {
            1.0
        };
        let penalty = self.diplomacy.non_random_trades;
        let mut gains = Vec::new();
        for offer in self.trade_offers(race) {
            let chance = self.resource_trade_chance(race, offer);
            if chance == 0.0 {
                continue;
            }
            let (eligible_normal, eligible_bonus) = if chance < 1.0 && penalty > 0.0 {
                (
                    (normal - penalty).max(0.0),
                    (bonus - (penalty - normal).max(0.0)).max(0.0),
                )
            } else {
                (normal, bonus)
            };
            let normal = binomial(eligible_normal, chance, random);
            let bonus = binomial(eligible_bonus, chance, random);
            if normal + bonus == 0.0 {
                continue;
            }
            let normal = normal + offer.width * (irwin_hall(normal, random) - normal / 2.0);
            let bonus = bonus + offer.width * (irwin_hall(bonus, random) - bonus / 2.0);
            gains.push((
                offer.resource,
                (normal + bonus * 1.25)
                    * offer.amount
                    * ratio
                    * energy
                    * (1.0
                        + offer
                            .seasons
                            .map_or(0.0, |seasons| seasons.at(self.current_season())))
                    * volume,
            ));
        }
        let ambassador = self.diplomacy.ambassadors.effective;
        let spice_chance = (0.35 + ambassador.spice_chance)
            * (1.0
                + f64::from(self.race_embassy_level(race))
                    * if self.iron_will { 0.0025 } else { 0.01 });
        let eligible = |chance: f64| {
            if chance < 1.0 && penalty > 0.0 {
                (successful - penalty).max(0.0)
            } else {
                successful
            }
        };
        let spice_trades = binomial(eligible(spice_chance), spice_chance, random);
        let mut spice = 25.0 * spice_trades + 50.0 * ratio * irwin_hall(spice_trades, random);
        if spice_chance > 1.0 {
            spice *= spice_chance;
        }
        gains.push((Resource::Spice, spice));
        let blueprint_chance = 0.1
            + ambassador.blueprint_chance
            + if race == Race::Nagas {
                self.effect(Effect::NagaBlueprintTradeChance)
            } else {
                0.0
            };
        gains.push((
            Resource::Blueprint,
            binomial(eligible(blueprint_chance), blueprint_chance, random).floor(),
        ));
        if race == Race::Zebras {
            let ships = self.amount(Resource::Ship);
            let chance = 0.15 + ships * 0.0035;
            gains.push((
                Resource::Titanium,
                (1.5 + ships * 0.03)
                    * (1.0
                        + self.effect(Effect::ZebraRelationModifier)
                            * self.tradepost_effect(Effect::TradeRatio))
                    * volume
                    * binomial(eligible(chance), chance, random),
            ));
        }
        self.statistics.record_trades(successful);
        self.diplomacy.non_random_trades = (penalty - successful).max(0.0);
        self.record_undo(crate::undo::UndoAction::Trade {
            race,
            gained: gains
                .iter()
                .map(|&(resource, amount)| Price { resource, amount })
                .collect(),
            spent: prices,
            count,
        });
        let mut gained = Vec::new();
        for (resource, amount) in gains {
            let actual = self.add(resource, amount);
            if actual > 0.0 {
                gained.push(format!("{actual:.3} {}", resource.label()));
            }
        }
        Ok(format!(
            "Traded with {} x{count}: {}.",
            race.label(),
            if gained.is_empty() {
                "no resources".to_owned()
            } else {
                gained.join(", ")
            }
        ))
    }
}
