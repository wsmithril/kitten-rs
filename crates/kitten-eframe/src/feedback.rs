use crate::model::{BuildingTarget, CardKind, Page};
use kitten_core::{
    Action, Building, Game, Job, ReligiousTransform, Resource, Tech,
    content::{Craft, Item, Kind, Race},
};
use std::time::{Duration, Instant};

const PULSE: Duration = Duration::from_millis(150);
const NOTICE: Duration = Duration::from_secs(12);
const CONTENT_COUNT: usize = Page::ALL.len()
    + Building::ALL.len()
    + Tech::ALL.len()
    + Item::ALL.len()
    + Job::ALL.len()
    + Race::ALL.len()
    + Operation::ALL.len();

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Operation {
    Gather,
    Hunt,
    Festival,
    UnicornSacrifice,
    AlicornSacrifice,
    TimeCrystalRefinement,
    TearRefinement,
    Praise,
    Adore,
    Transcend,
    DisableHolyGenocide,
    TimeAcceleration,
    ShatterTimeCrystals,
    ShatterUsingHeat,
    FixCryochambers,
    OptimizeJobs,
    PromoteAll,
    PromoteRepeatedly,
    ClearJobs,
    RedeemGift,
    BurnParagon,
    Explore,
    AutoPinElders,
    CreateLoadout,
    ToggleDefaultLoadouts,
    DeleteAllLoadouts,
    BuyBlackcoin,
    SellBlackcoin,
    BlackcoinPriceMode,
    CrashBlackcoin,
    ClaimReserves,
}

impl Operation {
    const ALL: &[Self] = &[
        Self::Gather,
        Self::Hunt,
        Self::Festival,
        Self::UnicornSacrifice,
        Self::AlicornSacrifice,
        Self::TimeCrystalRefinement,
        Self::TearRefinement,
        Self::Praise,
        Self::Adore,
        Self::Transcend,
        Self::DisableHolyGenocide,
        Self::TimeAcceleration,
        Self::ShatterTimeCrystals,
        Self::ShatterUsingHeat,
        Self::FixCryochambers,
        Self::OptimizeJobs,
        Self::PromoteAll,
        Self::PromoteRepeatedly,
        Self::ClearJobs,
        Self::RedeemGift,
        Self::BurnParagon,
        Self::Explore,
        Self::AutoPinElders,
        Self::CreateLoadout,
        Self::ToggleDefaultLoadouts,
        Self::DeleteAllLoadouts,
        Self::BuyBlackcoin,
        Self::SellBlackcoin,
        Self::BlackcoinPriceMode,
        Self::CrashBlackcoin,
        Self::ClaimReserves,
    ];

    fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|id| *id == self)
            .expect("Operation::ALL contains every operation")
    }

    fn transform(transform: ReligiousTransform) -> Self {
        match transform {
            ReligiousTransform::Unicorns => Self::UnicornSacrifice,
            ReligiousTransform::Alicorns => Self::AlicornSacrifice,
            ReligiousTransform::TimeCrystals => Self::TimeCrystalRefinement,
        }
    }

    fn action(action: Action) -> Option<Self> {
        Some(match action {
            Action::Gather => Self::Gather,
            Action::Hunt(_) => Self::Hunt,
            Action::Festival(_) => Self::Festival,
            Action::ReligiousTransform { transform, .. } => Self::transform(transform),
            Action::RefineTears(_) => Self::TearRefinement,
            Action::Praise => Self::Praise,
            Action::Adore => Self::Adore,
            Action::Transcend => Self::Transcend,
            Action::DisableHolyGenocide => Self::DisableHolyGenocide,
            Action::ToggleTimeAcceleration => Self::TimeAcceleration,
            Action::ShatterTimeCrystals(_) => Self::ShatterTimeCrystals,
            Action::ShatterUsingHeat(_) => Self::ShatterUsingHeat,
            Action::FixCryochambers(_) => Self::FixCryochambers,
            Action::OptimizeJobs => Self::OptimizeJobs,
            Action::PromoteAll => Self::PromoteAll,
            Action::PromoteRepeatedly => Self::PromoteRepeatedly,
            Action::ClearJobs => Self::ClearJobs,
            Action::RedeemGift(_) => Self::RedeemGift,
            Action::BurnParagon => Self::BurnParagon,
            Action::Explore => Self::Explore,
            Action::AutoPinElders => Self::AutoPinElders,
            Action::CreateLoadout => Self::CreateLoadout,
            Action::ToggleDefaultLoadouts => Self::ToggleDefaultLoadouts,
            Action::DeleteAllLoadouts => Self::DeleteAllLoadouts,
            Action::BuyBlackcoin => Self::BuyBlackcoin,
            Action::SellBlackcoin => Self::SellBlackcoin,
            Action::SetBlackcoinMode(_) => Self::BlackcoinPriceMode,
            Action::CrashBlackcoin => Self::CrashBlackcoin,
            Action::ClaimReserves => Self::ClaimReserves,
            _ => return None,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ContentId {
    Page(Page),
    Building(Building),
    Research(Tech),
    Item(Item),
    Job(Job),
    Trade(Race),
    Operation(Operation),
}

impl ContentId {
    fn index(self) -> usize {
        let buildings = Page::ALL.len();
        let research = buildings + Building::ALL.len();
        let items = research + Tech::ALL.len();
        let jobs = items + Item::ALL.len();
        let trade = jobs + Job::ALL.len();
        let operations = trade + Race::ALL.len();
        match self {
            Self::Page(id) => id as usize,
            Self::Building(id) => buildings + id as usize,
            Self::Research(id) => research + id as usize,
            Self::Item(id) => {
                items
                    + Kind::ALL
                        .into_iter()
                        .take_while(|kind| *kind != id.kind())
                        .map(|kind| kind.definitions().len())
                        .sum::<usize>()
                    + id.index()
            }
            Self::Job(id) => jobs + id as usize,
            Self::Trade(id) => trade + id as usize,
            Self::Operation(id) => operations + id.index(),
        }
    }

    fn card(kind: &CardKind) -> Option<Self> {
        Some(match *kind {
            CardKind::Building(BuildingTarget::Bonfire(id)) => Self::Building(id),
            CardKind::Building(BuildingTarget::Space(id)) => Self::Item(Item::Space(id)),
            CardKind::Building(BuildingTarget::Time(id)) => Self::Item(id.purchase().item()),
            CardKind::Research(id) => Self::Research(id),
            CardKind::Upgrade(id) => Self::Item(Item::Upgrade(id)),
            CardKind::Policy(id) => Self::Item(Item::Policy(id)),
            CardKind::Perk(id) => Self::Item(Item::Perk(id)),
            CardKind::Craft(id) => Self::Item(Item::Craft(id)),
            CardKind::Job(id) => Self::Job(id),
            CardKind::Trade(id) => Self::Trade(id),
            CardKind::Elders => Self::Trade(Race::Leviathans),
            CardKind::Hunt => Self::Operation(Operation::Hunt),
            CardKind::Festival => Self::Operation(Operation::Festival),
            CardKind::Transform(transform) => Self::Operation(Operation::transform(transform)),
            CardKind::Tears => Self::Operation(Operation::TearRefinement),
            CardKind::ReligiousUpgrade(id) => Self::Item(id.purchase().item()),
            CardKind::Pact(id) => Self::Item(Item::Pact(id)),
            CardKind::Challenge(id) => Self::Item(Item::Challenge(id)),
            CardKind::Mission(id) => Self::Item(Item::Mission(id)),
            CardKind::Action { action, .. } => return Self::action(action),
            _ => return None,
        })
    }

    fn action(action: Action) -> Option<Self> {
        Some(match action {
            Action::Build(id) | Action::Sell(id) | Action::Toggle(id) | Action::Automate(id) => {
                Self::Building(id)
            }
            Action::BuildBatch { building, .. }
            | Action::SellBatch { building, .. }
            | Action::ChangeBuildingActive { building, .. }
            | Action::SetStage { building, .. } => Self::Building(building),
            Action::BuildSpace { building, .. }
            | Action::SellSpace { building, .. }
            | Action::ChangeSpaceActive { building, .. }
            | Action::ToggleSpaceBuilding(building) => Self::Item(Item::Space(building)),
            Action::BuildTime { upgrade, .. }
            | Action::ChangeTimeActive { upgrade, .. }
            | Action::ToggleTimeUpgrade(upgrade) => Self::Item(upgrade.purchase().item()),
            Action::Research(id) => Self::Research(id),
            Action::Purchase(id) => Self::Item(id.item()),
            Action::Craft(id, _) | Action::CraftBatch { craft: id, .. } => {
                Self::Item(Item::Craft(id))
            }
            Action::Refine | Action::RefineBatch => Self::Item(Item::Craft(Craft::Wood)),
            Action::Assign(id) | Action::Unassign(id) => Self::Job(id),
            Action::Trade { race, .. } | Action::PinTradePartner(race) => Self::Trade(race),
            Action::FeedElders(_) => Self::Trade(Race::Leviathans),
            Action::AssignEngineer(craft) | Action::UnassignEngineer(craft) => {
                Self::Item(Item::Craft(craft))
            }
            Action::AutomateTimeUpgrade(upgrade) => Self::Item(Item::Chronoforge(upgrade)),
            Action::ToggleChallenge(challenge) => Self::Item(Item::Challenge(challenge)),
            Action::LaunchMission(id) => Self::Item(Item::Mission(id)),
            Action::BuyReligious { upgrade, .. } => Self::Item(upgrade.purchase().item()),
            Action::SellReligious { upgrade, .. } => Self::Item(Item::Religion(upgrade)),
            Action::SignPact { pact, .. } => Self::Item(Item::Pact(pact)),
            _ => return Operation::action(action).map(Self::Operation),
        })
    }
}

#[derive(Default)]
pub struct ActionFeedback {
    started: Option<Instant>,
    target: Option<ContentId>,
    resources: [u64; Resource::ALL.len().div_ceil(64)],
}

impl ActionFeedback {
    pub fn record(
        &mut self,
        action: Action,
        before: &[f64; Resource::ALL.len()],
        game: &Game,
        now: Instant,
    ) {
        self.started = Some(now);
        self.target = ContentId::action(action);
        self.resources.fill(0);
        for id in Resource::ALL {
            if before[id as usize] != game.amount(id) {
                let index = id as usize;
                self.resources[index / 64] |= 1 << (index % 64);
            }
        }
    }

    fn strength(&self, now: Instant) -> f32 {
        self.started.map_or(0.0, |start| {
            (1.0 - now.saturating_duration_since(start).as_secs_f32() / PULSE.as_secs_f32())
                .clamp(0.0, 1.0)
        })
    }

    pub fn resource_strength(&self, id: Resource, now: Instant) -> f32 {
        let index = id as usize;
        if self.resources[index / 64] & (1 << (index % 64)) != 0 {
            self.strength(now)
        } else {
            0.0
        }
    }

    pub fn card_strength(&self, kind: &CardKind, now: Instant) -> f32 {
        if self.target.is_some() && self.target == ContentId::card(kind) {
            self.strength(now)
        } else {
            0.0
        }
    }

    pub fn active(&self, now: Instant) -> bool {
        self.strength(now) > 0.0
    }
}

pub struct UnlockNotices {
    known: [u64; CONTENT_COUNT.div_ceil(64)],
    recent: Vec<(ContentId, Instant)>,
}

impl UnlockNotices {
    pub fn new(game: &Game) -> Self {
        let mut notices = Self {
            known: [0; CONTENT_COUNT.div_ceil(64)],
            recent: Vec::new(),
        };
        notices.sample(game, Instant::now());
        notices.recent.clear();
        notices
    }

    fn discover(&mut self, id: ContentId, now: Instant) {
        let index = id.index();
        let mask = 1 << (index % 64);
        if self.known[index / 64] & mask == 0 {
            self.known[index / 64] |= mask;
            self.recent.push((id, now));
        }
    }

    pub fn sample(&mut self, game: &Game, now: Instant) {
        self.recent
            .retain(|(_, start)| now.saturating_duration_since(*start) < NOTICE);
        for id in Page::ALL {
            if id.available(game) {
                self.discover(ContentId::Page(id), now);
            }
        }
        for id in Building::ALL {
            if game.buildings[id].unlocked {
                self.discover(ContentId::Building(id), now);
            }
        }
        for id in game.research.unlocked.iter() {
            self.discover(ContentId::Research(id), now);
        }
        for id in Item::ALL {
            if game.item_unlocked(id) {
                self.discover(ContentId::Item(id), now);
            }
        }
        for id in Job::ALL {
            if game.job_unlocked(id) {
                self.discover(ContentId::Job(id), now);
            }
        }
        for id in game.diplomacy.discovered.iter() {
            self.discover(ContentId::Trade(id), now);
        }
        if Page::Village.available(game) {
            if game.hunting_unlocked() {
                self.discover(ContentId::Operation(Operation::Hunt), now);
            }
            if game.research.researched.contains(Tech::Drama) {
                self.discover(ContentId::Operation(Operation::Festival), now);
            }
        }
        // These entry builders are the UI boundary for their compound visibility gates.
        for page in [Page::Religion, Page::Time] {
            if !page.available(game) {
                continue;
            }
            let entries = match page {
                Page::Religion => crate::religion::entries(game),
                Page::Time => crate::time::entries(game, 1),
                _ => unreachable!(),
            };
            for entry in entries {
                if let Some(id @ ContentId::Operation(_)) = ContentId::card(&entry.kind) {
                    self.discover(id, now);
                }
            }
        }
    }

    fn strength(&self, id: ContentId, now: Instant, reduce_motion: bool) -> f32 {
        self.recent
            .iter()
            .find(|(key, _)| *key == id)
            .map_or(0.0, |(_, start)| {
                let remaining = NOTICE.saturating_sub(now.saturating_duration_since(*start));
                if reduce_motion {
                    f32::from(!remaining.is_zero())
                } else {
                    (remaining.as_secs_f32() / 3.0).clamp(0.0, 1.0)
                }
            })
    }

    pub fn page_strength(&self, page: Page, now: Instant, reduce_motion: bool) -> f32 {
        self.strength(ContentId::Page(page), now, reduce_motion)
    }

    pub fn card_strength(&self, kind: &CardKind, now: Instant, reduce_motion: bool) -> f32 {
        ContentId::card(kind).map_or(0.0, |id| self.strength(id, now, reduce_motion))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hunting_and_festivals_gain_notices_and_successful_card_feedback() {
        let mut game = Game::default();
        game.unlocked_tabs
            .insert(kitten_core::content::Tab::Village);
        let mut notices = UnlockNotices::new(&game);
        let now = Instant::now();
        assert_eq!(notices.card_strength(&CardKind::Hunt, now, false), 0.0);
        assert_eq!(notices.card_strength(&CardKind::Festival, now, false), 0.0);
        game.research.researched.insert(Tech::Archery);
        game.research.researched.insert(Tech::Drama);
        notices.sample(&game, now);
        assert_eq!(notices.card_strength(&CardKind::Hunt, now, false), 1.0);
        assert_eq!(notices.card_strength(&CardKind::Festival, now, false), 1.0);
        assert_eq!(
            UnlockNotices::new(&game).card_strength(&CardKind::Hunt, now, false),
            0.0
        );
        assert_eq!(
            UnlockNotices::new(&game).card_strength(&CardKind::Festival, now, false),
            0.0
        );

        game.resources[Resource::Manpower].amount = 1_000.0;
        let action = Action::Hunt(kitten_core::HuntAmount::Squads(1));
        let before = std::array::from_fn(|index| game.amount(Resource::ALL[index]));
        game.execute(action, &mut || 0.5).unwrap();
        let mut feedback = ActionFeedback::default();
        feedback.record(action, &before, &game, now);
        assert_eq!(feedback.card_strength(&CardKind::Hunt, now), 1.0);
        assert_eq!(feedback.card_strength(&CardKind::Festival, now), 0.0);
        assert_eq!(feedback.resource_strength(Resource::Manpower, now), 1.0);
        assert_eq!(
            ContentId::action(action),
            ContentId::action(Action::Hunt(kitten_core::HuntAmount::All))
        );

        for price in game.festival_prices(1) {
            game.resources[price.resource].amount = price.amount;
        }
        let before = std::array::from_fn(|index| game.amount(Resource::ALL[index]));
        game.execute(Action::Festival(1), &mut || 0.5).unwrap();
        feedback.record(Action::Festival(1), &before, &game, now);
        assert_eq!(feedback.card_strength(&CardKind::Festival, now), 1.0);
        assert_eq!(feedback.card_strength(&CardKind::Hunt, now), 0.0);
        assert_eq!(
            ContentId::action(Action::Festival(1)),
            ContentId::action(Action::Festival(10))
        );
    }

    #[test]
    fn religious_and_time_notices_follow_existing_frontend_entries() {
        use kitten_core::content::{ReligionUpgrade, Upgrade};
        let mut game = Game::default();
        game.religion.visible = true;
        game.research.researched.insert(Tech::Calendar);
        let mut notices = UnlockNotices::new(&game);
        let now = Instant::now();
        let card = |action| CardKind::Action {
            action,
            ready: true,
            prices: Vec::new(),
        };
        assert_eq!(
            notices.card_strength(&card(Action::Praise), now, false),
            0.0
        );
        assert_eq!(
            notices.card_strength(&card(Action::ToggleTimeAcceleration), now, false),
            0.0
        );
        game.items.religion[ReligionUpgrade::Apocripha as usize].active = 1;
        game.items.upgrades.researched.insert(Upgrade::Chronoforge);
        game.resources[Resource::TimeCrystal].unlocked = true;
        notices.sample(&game, now);
        assert_eq!(notices.card_strength(&card(Action::Adore), now, false), 1.0);
        for count in [1, 5, 45, 500] {
            assert_eq!(
                notices.card_strength(&card(Action::ShatterTimeCrystals(count)), now, false),
                1.0
            );
            assert_eq!(
                ContentId::action(Action::ShatterTimeCrystals(count)),
                ContentId::action(Action::ShatterTimeCrystals(1))
            );
        }
        let loaded = UnlockNotices::new(&game);
        assert_eq!(loaded.card_strength(&card(Action::Adore), now, false), 0.0);
        assert_eq!(
            loaded.card_strength(&card(Action::ShatterTimeCrystals(5)), now, false),
            0.0
        );
        for transform in [
            ReligiousTransform::Unicorns,
            ReligiousTransform::Alicorns,
            ReligiousTransform::TimeCrystals,
        ] {
            assert_eq!(
                ContentId::card(&CardKind::Transform(transform)),
                ContentId::action(Action::ReligiousTransform {
                    transform,
                    amount: kitten_core::TransformAmount::All
                })
            );
        }
        assert_eq!(
            ContentId::card(&CardKind::Tears),
            ContentId::action(Action::RefineTears(100))
        );
    }

    #[test]
    fn typed_content_indices_are_dense_unique_and_within_the_bitmap() {
        let ids: Vec<_> = Page::ALL
            .into_iter()
            .map(ContentId::Page)
            .chain(Building::ALL.into_iter().map(ContentId::Building))
            .chain(Tech::ALL.into_iter().map(ContentId::Research))
            .chain(Item::ALL.into_iter().map(ContentId::Item))
            .chain(Job::ALL.into_iter().map(ContentId::Job))
            .chain(Race::ALL.into_iter().map(ContentId::Trade))
            .chain(Operation::ALL.iter().copied().map(ContentId::Operation))
            .collect();
        assert_eq!(ids.len(), CONTENT_COUNT);
        for (index, id) in ids.into_iter().enumerate() {
            assert_eq!(id.index(), index, "{id:?}");
        }
    }

    #[test]
    fn successful_action_feedback_marks_only_its_target_and_changed_resources() {
        let mut game = Game::default();
        game.resources[Resource::Catnip].amount = 100.0;
        game.buildings[Building::Field].unlocked = true;
        let before = std::array::from_fn(|index| game.amount(Resource::ALL[index]));
        game.execute(Action::Build(Building::Field), &mut || 0.5)
            .unwrap();
        let now = Instant::now();
        let mut feedback = ActionFeedback::default();
        feedback.record(Action::Build(Building::Field), &before, &game, now);
        assert_eq!(feedback.resource_strength(Resource::Catnip, now), 1.0);
        assert_eq!(feedback.resource_strength(Resource::Wood, now), 0.0);
        assert_eq!(
            feedback.card_strength(
                &CardKind::Building(BuildingTarget::Bonfire(Building::Field)),
                now
            ),
            1.0
        );
        assert_eq!(
            feedback.card_strength(
                &CardKind::Building(BuildingTarget::Bonfire(Building::Hut)),
                now
            ),
            0.0
        );
        assert_eq!(
            feedback.resource_strength(Resource::Catnip, now + PULSE),
            0.0
        );
        assert!(!feedback.active(now + PULSE));
    }

    #[test]
    fn loaded_content_has_no_notice_and_new_unlocks_expire_without_changing_the_game() {
        let mut game = Game::default();
        let mut notices = UnlockNotices::new(&game);
        let now = Instant::now();
        assert_eq!(notices.page_strength(Page::Bonfire, now, false), 0.0);
        game.buildings[Building::Library].count = 1;
        game.research.unlocked.insert(Tech::Astronomy);
        let before = serde_json::to_value(&game).unwrap();
        notices.sample(&game, now);
        assert_eq!(notices.page_strength(Page::Science, now, false), 1.0);
        assert_eq!(
            notices.card_strength(&CardKind::Research(Tech::Astronomy), now, false),
            1.0
        );
        assert_eq!(
            notices.page_strength(Page::Science, now + Duration::from_secs(11), true),
            1.0
        );
        assert!(notices.page_strength(Page::Science, now + Duration::from_secs(11), false) < 0.34);
        notices.sample(&game, now + NOTICE);
        assert_eq!(
            notices.page_strength(Page::Science, now + NOTICE, true),
            0.0
        );
        assert_eq!(serde_json::to_value(&game).unwrap(), before);
        assert_eq!(
            UnlockNotices::new(&game).page_strength(Page::Science, now, false),
            0.0
        );
    }
}
