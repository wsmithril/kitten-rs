use crate::content::{Building, Purchase, SpaceBuilding, Tech};
use crate::flags::QueueSourceSet;
use crate::{ActionError, Game, HousingTarget};
use serde::{Deserialize, Serialize};
use std::{collections::VecDeque, num::NonZeroU64};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum QueueSource {
    #[serde(rename = "buildings")]
    Buildings,
    #[serde(rename = "tech")]
    Technologies,
    #[serde(rename = "upgrades")]
    Workshop,
    #[serde(rename = "policies")]
    Policies,
    #[serde(rename = "embassies")]
    Embassies,
    #[serde(rename = "religion")]
    Religion,
    #[serde(rename = "zebraUpgrades")]
    ZebraUpgrades,
    #[serde(rename = "spaceMission")]
    Missions,
    #[serde(rename = "spaceBuilding")]
    Space,
    #[serde(rename = "zigguratUpgrades")]
    Ziggurat,
    #[serde(rename = "transcendenceUpgrades")]
    Transcendence,
    #[serde(rename = "chronoforge")]
    Chronoforge,
    #[serde(rename = "voidSpace")]
    VoidSpace,
}
impl QueueSource {
    pub const ALL: [Self; 13] = [
        Self::Buildings,
        Self::Technologies,
        Self::Workshop,
        Self::Policies,
        Self::Embassies,
        Self::Religion,
        Self::ZebraUpgrades,
        Self::Missions,
        Self::Space,
        Self::Ziggurat,
        Self::Transcendence,
        Self::Chronoforge,
        Self::VoidSpace,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Buildings => "Bonfire",
            Self::Technologies => "Science",
            Self::Workshop => "Workshop",
            Self::Policies => "Policies",
            Self::Embassies => "Embassies",
            Self::Religion => "Religion",
            Self::ZebraUpgrades => "Zebra upgrades",
            Self::Missions => "Space missions",
            Self::Space => "Space buildings",
            Self::Ziggurat => "Ziggurat",
            Self::Transcendence => "Cryptotheology",
            Self::Chronoforge => "Chronoforge",
            Self::VoidSpace => "Void Space",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QueueTarget {
    Embassy(crate::EmbassyNation),
    CheapestEmbassy,
    Building(Building),
    Research(Tech),
    Purchase(Purchase),
}
impl QueueTarget {
    pub fn source(self) -> Option<QueueSource> {
        Some(match self {
            Self::Embassy(_) | Self::CheapestEmbassy => QueueSource::Embassies,
            Self::Building(_) => QueueSource::Buildings,
            Self::Research(_) => QueueSource::Technologies,
            Self::Purchase(purchase) => match purchase {
                Purchase::Upgrade(_) => QueueSource::Workshop,
                Purchase::Policy(_) => QueueSource::Policies,
                Purchase::ZebraUpgrade(_) => QueueSource::ZebraUpgrades,
                Purchase::Religion(_) => QueueSource::Religion,
                Purchase::Ziggurat(_) => QueueSource::Ziggurat,
                Purchase::Transcendence(_) => QueueSource::Transcendence,
                Purchase::Mission(_) => QueueSource::Missions,
                Purchase::Space(_) => QueueSource::Space,
                Purchase::Chronoforge(_) => QueueSource::Chronoforge,
                Purchase::VoidSpace(_) => QueueSource::VoidSpace,
                Purchase::Perk(_) | Purchase::Pact(_) => return None,
            },
        })
    }
    pub fn label(self, game: &Game) -> std::borrow::Cow<'static, str> {
        let label = match self {
            Self::Embassy(nation) => return format!("{} Embassy", nation.race().label()).into(),
            Self::CheapestEmbassy => "Cheapest embassy",
            Self::Building(id) => {
                &id.definition()
                    .stage(game.buildings[id].stage.index())
                    .label
            }
            Self::Research(id) => id.label(),
            Self::Purchase(id) => &id.definition().label,
        };
        label.into()
    }
    pub fn available(self, game: &Game) -> bool {
        match self {
            Self::Embassy(nation) => game.embassy_available(nation),
            Self::CheapestEmbassy => {
                game.perk(crate::content::Perk::Treaties) && game.cheapest_embassy().is_some()
            }
            Self::Building(id) => game.buildings[id].unlocked,
            Self::Research(id) => {
                game.research.unlocked.contains(id) && !game.research.researched.contains(id)
            }
            Self::Purchase(id) => {
                game.item_unlocked(id)
                    && (!self.single_purchase() || !game.item_researched(id))
                    && match id {
                        Purchase::Policy(policy) => !game.items.policies.blocked.contains(policy),
                        Purchase::Religion(upgrade) => {
                            !game.challenge_active(crate::content::Challenge::Atheism)
                                && (game.religious_upgrade_repeatable(
                                    crate::ReligiousUpgrade::Sun(upgrade),
                                ) || game.item_count(upgrade) == 0)
                        }
                        _ => true,
                    }
            }
        }
    }
    fn single_purchase(self) -> bool {
        matches!(
            self,
            Self::Research(_)
                | Self::Purchase(
                    Purchase::Upgrade(_)
                        | Purchase::Policy(_)
                        | Purchase::ZebraUpgrade(_)
                        | Purchase::Mission(_)
                )
        )
    }
    fn same_name(self, other: Self) -> bool {
        self == other
            || matches!(
                (self, other),
                (
                    Self::Building(Building::Brewery),
                    Self::Research(Tech::Brewery)
                ) | (
                    Self::Research(Tech::Brewery),
                    Self::Building(Building::Brewery)
                ) | (
                    Self::Research(Tech::Hydroponics),
                    Self::Purchase(Purchase::Space(SpaceBuilding::Hydroponics))
                ) | (
                    Self::Purchase(Purchase::Space(SpaceBuilding::Hydroponics)),
                    Self::Research(Tech::Hydroponics)
                )
            )
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QueueAmount {
    Count(u32),
    Fill,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QueueDirection {
    Earlier,
    Later,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QueueEntry {
    pub target: QueueTarget,
    pub count: NonZeroU64,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BuildQueue {
    pub sources: QueueSourceSet,
    pub entries: VecDeque<QueueEntry>,
    pub capacity: u64,
}
impl Default for BuildQueue {
    fn default() -> Self {
        Self {
            sources: [QueueSource::Buildings].into_iter().collect(),
            entries: VecDeque::new(),
            capacity: 3,
        }
    }
}
impl BuildQueue {
    pub fn len(&self) -> u64 {
        self.entries.iter().fold(0_u64, |total, entry| {
            total.saturating_add(entry.count.get())
        })
    }
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
    pub(crate) fn is_valid(&self) -> bool {
        self.entries
            .iter()
            .try_fold(0_u64, |total, entry| {
                entry.target.source()?;
                total.checked_add(entry.count.get())
            })
            .is_some()
    }
}

impl Game {
    pub fn queue_options(&self) -> Vec<QueueTarget> {
        let targets: Vec<_> = Building::ALL
            .into_iter()
            .map(QueueTarget::Building)
            .chain(Tech::ALL.into_iter().map(QueueTarget::Research))
            .chain(Purchase::ALL.into_iter().map(QueueTarget::Purchase))
            .chain(
                crate::EmbassyNation::ALL
                    .into_iter()
                    .map(QueueTarget::Embassy),
            )
            .chain(std::iter::once(QueueTarget::CheapestEmbassy))
            .filter(|target| target.available(self))
            .collect();
        let mut options = Vec::new();
        for source in self.queue.sources.iter() {
            let mut group: Vec<_> = targets
                .iter()
                .copied()
                .filter(|target| target.source() == Some(source))
                .collect();
            group.sort_by_cached_key(|target| target.label(self).to_lowercase());
            options.extend(group);
        }
        options
    }

    pub fn queue_eta_days(&self) -> Option<f64> {
        let entry = self.queue.entries.front()?;
        let prices = match entry.target {
            QueueTarget::Embassy(nation) => self.embassy_prices(nation),
            QueueTarget::CheapestEmbassy => self.embassy_prices(self.cheapest_embassy()?),
            QueueTarget::Building(id) => self.building_prices(id),
            QueueTarget::Research(id) => self.research_prices(id),
            QueueTarget::Purchase(id) => self.item_prices(id),
        };
        let mut eta = 0.0_f64;
        for price in prices {
            let stock = self.amount(price.resource);
            if stock >= price.amount {
                continue;
            }
            if self.capacity(price.resource).unwrap_or(0.0) < price.amount {
                return None;
            }
            let rate = price
                .resource
                .craft()
                .map_or(0.0, |craft| self.engineer_craft_rate(craft));
            let produced = rate
                * price
                    .resource
                    .craft()
                    .map_or(1.0, |craft| 1.0 + self.craft_ratio(craft));
            let mut consumed = 0.0;
            for craft in crate::content::Craft::ALL {
                let rate = self.engineer_craft_rate(craft);
                if rate == 0.0 {
                    continue;
                }
                let base_prices = if craft == crate::content::Craft::Wood {
                    self.craft_prices(craft)
                } else {
                    craft.definition().prices.clone()
                };
                for input in base_prices {
                    if input.resource == price.resource {
                        consumed -= input.amount * rate;
                    }
                }
            }
            let delta = self.net_rate(price.resource) + consumed + produced;
            if delta <= 0.0 {
                return None;
            }
            eta = eta.max((price.amount - stock) / delta / 10.0);
            if produced != 0.0 {
                let cycle = (1.0 / rate) / 10.0;
                eta = (eta / cycle).ceil() * cycle;
            }
        }
        Some(eta.ceil())
    }

    pub(crate) fn enqueue(
        &mut self,
        target: QueueTarget,
        amount: QueueAmount,
    ) -> Result<String, ActionError> {
        let count = self.queue_request_count(target, amount)?;
        if let Some(last) = self.queue.entries.back_mut()
            && last.target.same_name(target)
        {
            last.count = NonZeroU64::new(last.count.get() + count.get()).unwrap();
        } else {
            self.queue.entries.push_back(QueueEntry { target, count });
        }
        Ok(format!("Queued {} x{count}.", target.label(self)))
    }

    /// Executable quantity for a queue request, including availability and duplicate gates.
    pub fn queue_quantity(&self, target: QueueTarget, amount: QueueAmount) -> u64 {
        self.queue_request_count(target, amount)
            .map_or(0, NonZeroU64::get)
    }

    fn queue_request_count(
        &self,
        target: QueueTarget,
        amount: QueueAmount,
    ) -> Result<NonZeroU64, ActionError> {
        if target
            .source()
            .is_none_or(|source| !self.queue.sources.contains(source))
            || !target.available(self)
        {
            return Err(ActionError::QueueTargetLocked);
        }
        let remaining = self.queue.capacity.saturating_sub(self.queue.len());
        let count = if target.single_purchase() {
            1
        } else {
            match amount {
                QueueAmount::Count(count) => u64::from(count),
                QueueAmount::Fill => remaining,
            }
        }
        .min(remaining);
        let Some(count) = NonZeroU64::new(count) else {
            return Err(ActionError::QueueFull);
        };
        if target.single_purchase()
            && self
                .queue
                .entries
                .back()
                .is_some_and(|last| last.target.same_name(target))
        {
            return Err(ActionError::QueueDuplicate);
        }
        Ok(count)
    }

    pub(crate) fn remove_queued(
        &mut self,
        index: usize,
        count: u64,
    ) -> Result<String, ActionError> {
        let entry = self
            .queue
            .entries
            .get_mut(index)
            .ok_or(ActionError::InvalidQueueEdit)?;
        if count == 0 || count > entry.count.get() {
            return Err(ActionError::InvalidQueueEdit);
        }
        if let Some(left) = NonZeroU64::new(entry.count.get() - count) {
            entry.count = left;
        } else {
            self.queue.entries.remove(index);
        }
        Ok("Queue item removed.".to_owned())
    }

    pub(crate) fn move_queued(
        &mut self,
        index: usize,
        direction: QueueDirection,
    ) -> Result<String, ActionError> {
        let other = match direction {
            QueueDirection::Earlier => index.checked_sub(1),
            QueueDirection::Later => index.checked_add(1),
        };
        let Some(other) = other.filter(|&other| other < self.queue.entries.len()) else {
            return Err(ActionError::InvalidQueueEdit);
        };
        if index >= self.queue.entries.len() {
            return Err(ActionError::InvalidQueueEdit);
        }
        self.queue.entries.swap(index, other);
        Ok("Queue item moved.".to_owned())
    }

    pub(crate) fn update_queue(
        &mut self,
        random: &mut impl FnMut() -> f64,
        events: &mut Vec<String>,
    ) -> Option<HousingTarget> {
        use crate::content::{Effect, Item};
        let capacity = f64::from(self.active(Building::AiCore))
            + 3.0
            + self.item_effect(Item::Space(SpaceBuilding::Entangler), Effect::HashRateLevel)
            + self.effect(Effect::QueueCap);
        self.queue.capacity =
            (capacity * (1.0 + self.effect(Effect::QueueCapRatio))).floor() as u64;
        let entry = self.queue.entries.front().copied()?;
        if let QueueTarget::Building(building) = entry.target
            && self.building_purchase_check(building).is_ok()
            && self.requires_housing_confirmation(building)
        {
            return Some(HousingTarget::Bonfire(building));
        }
        if let QueueTarget::Purchase(Purchase::Space(building)) = entry.target
            && self.space_building_purchase_check(building).is_ok()
            && self.requires_space_housing_confirmation(building)
        {
            return Some(HousingTarget::Space(building));
        }
        if let QueueTarget::Purchase(Purchase::VoidSpace(id)) = entry.target
            && self
                .time_upgrade_purchase_check(crate::TimeUpgrade::VoidSpace(id))
                .is_ok()
            && self.requires_time_housing_confirmation(crate::TimeUpgrade::VoidSpace(id))
        {
            return Some(HousingTarget::VoidSpace(id));
        }
        let result = match entry.target {
            QueueTarget::Embassy(nation) => {
                self.build_embassies(nation, crate::BuildAmount::Count(1))
            }
            QueueTarget::CheapestEmbassy => match self.cheapest_embassy() {
                Some(nation) => self.build_embassies(nation, crate::BuildAmount::Count(1)),
                None => Err(ActionError::TradeLocked),
            },
            QueueTarget::Building(building)
                if !self.can_afford(&self.building_prices(building)) =>
            {
                Err(ActionError::InsufficientResources)
            }
            QueueTarget::Building(building) => self.build(building),
            QueueTarget::Research(tech) => self.research_technology(tech, random),
            QueueTarget::Purchase(item) => self.purchase(item, random),
        };
        let skip = match result {
            Ok(message) => {
                events.push(message);
                true
            }
            Err(
                ActionError::AlreadyResearched
                | ActionError::ConflictingPolicy
                | ActionError::WrongLeaderJob
                | ActionError::AiPolicyLocked
                | ActionError::PactPayment
                | ActionError::BuildingLimit
                | ActionError::ItemLimit,
            ) => true,
            Err(_) => false,
        };
        if skip {
            let _ = self.remove_queued(0, 1);
        }
        None
    }
}
