use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use kitten_core::JobBehavior;
use kitten_core::TradeAmount;
use kitten_core::content::{
    BuildingStage, Challenge, Craft, Item, Perk, Policy, Price, Purchase, Race, SpaceBuilding,
    Upgrade, VoidUpgrade,
};
use kitten_core::diplomacy::FeedAmount;
use kitten_core::queue::{QueueAmount, QueueDirection, QueueTarget};
use kitten_core::{
    Action, BuildAmount, Building, CraftAmount, Game, HousingTarget, HuntAmount, Job, Outcome,
    ResetMode, Resource, SaleAmount, Tech,
};
use serde::{Deserialize, Serialize};
use std::{
    cell::Cell,
    collections::VecDeque,
    fs, io,
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Page {
    Bonfire,
    Village,
    Science,
    Workshop,
    Census,
    Policies,
    Queue,
    Trade,
    Religion,
    Metaphysics,
    Stats,
    Achievements,
    Challenges,
    Space,
    Time,
    Settings,
    Loadouts,
}

impl Page {
    pub const ALL: [Self; 17] = [
        Self::Bonfire,
        Self::Village,
        Self::Science,
        Self::Workshop,
        Self::Census,
        Self::Policies,
        Self::Queue,
        Self::Trade,
        Self::Religion,
        Self::Metaphysics,
        Self::Stats,
        Self::Achievements,
        Self::Challenges,
        Self::Space,
        Self::Time,
        Self::Settings,
        Self::Loadouts,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Bonfire => "Bonfire",
            Self::Village => "Village",
            Self::Science => "Science",
            Self::Workshop => "Workshop",
            Self::Census => "Census",
            Self::Policies => "Policies",
            Self::Queue => "Queue",
            Self::Trade => "Trade",
            Self::Religion => "Religion",
            Self::Metaphysics => "Metaphysics",
            Self::Stats => "Stats",
            Self::Achievements => "Achievements",
            Self::Challenges => "Challenges",
            Self::Space => "Space",
            Self::Time => "Time",
            Self::Settings => "Settings",
            Self::Loadouts => "Loadouts",
        }
    }

    pub fn available(self, game: &Game) -> bool {
        match self {
            Self::Bonfire => true,
            Self::Village => game.village_visible(),
            Self::Science => game.count(Building::Library) > 0,
            Self::Workshop => game.count(Building::Workshop) > 0,
            Self::Census => game.census_unlocked() && Self::Village.available(game),
            Self::Policies => Self::Science.available(game),
            Self::Queue => true,
            Self::Trade => game.trade_visible(),
            Self::Religion => game.religion_visible(),
            Self::Metaphysics => Self::Science.available(game) && game.metaphysics_visible(),
            Self::Stats => {
                game.research.researched.contains(Tech::Math)
                    || game
                        .unlocked_tabs
                        .contains(kitten_core::content::Tab::Stats)
            }
            Self::Achievements => game.achievements.visible,
            Self::Challenges => game.challenges_visible(),
            Self::Space => game.space_visible(),
            Self::Time => crate::time::visible(game),
            Self::Settings => true,
            Self::Loadouts => game.loadouts_visible(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Preferences {
    pub panels: [Page; 3],
    pub focus: usize,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            panels: [Page::Bonfire, Page::Village, Page::Science],
            focus: 0,
        }
    }
}

impl Preferences {
    pub fn load(path: &Path) -> io::Result<Self> {
        let preferences: Self = match fs::read(path) {
            Ok(bytes) => serde_json::from_slice(&bytes)
                .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?,
            Err(error) if error.kind() == io::ErrorKind::NotFound => Self::default(),
            Err(error) => return Err(error),
        };
        if preferences.focus >= preferences.panels.len() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Invalid panel focus in UI preferences.",
            ));
        }
        Ok(preferences)
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        kitten_core::save::atomic_write(
            path,
            &serde_json::to_vec_pretty(self).map_err(io::Error::other)?,
        )
    }
}

pub struct Entry {
    pub label: String,
    pub details: String,
    pub action: Option<Action>,
    pub ready: bool,
}

pub struct App {
    local_date: Option<kitten_core::eldermass::EldermassDate>,
    pub loadout_rename: Option<crate::loadouts::Rename>,
    pub web_transfer: Option<crate::web_save::Transfer>,
    pub web_error: Option<String>,
    pub web_scroll: u16,
    clock: Option<fn() -> io::Result<u64>>,
    known_statistics: [Cell<kitten_core::flags::StatisticSet>; 2],
    pub game: Game,
    pub preferences: Preferences,
    pub selected: [usize; 3],
    pub log: VecDeque<String>,
    pub overlay: Option<Overlay>,
    pub batch: u32,
    pub census_page: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Overlay {
    BuildingActivation {
        building: Building,
        selected: usize,
    },
    RenameLoadout,
    PinnedLoadouts {
        selected: usize,
    },
    ConfirmDeleteLoadout(usize),
    ConfirmDeleteAllLoadouts,
    ConfirmClearJobs,
    ConfirmRedeemGift(kitten_core::eldermass::EldermassDate),
    WebSave,
    Help,
    Details,
    ConfirmPolicy(Policy),
    ConfirmBurnParagon(BurnConfirmation),
    ConfirmReset(ResetMode),
    ConfirmSpaceHousing(SpaceBuilding),
    ConfirmSpaceAll(SpaceBuilding),
    ConfirmSpaceSale(SpaceBuilding),
    ConfirmTimeHousing(kitten_core::time::TimeUpgrade),
    ConfirmTimeAll(kitten_core::time::TimeUpgrade),
    ConfirmFixAll,
    ConfirmQueuedHousing(HousingTarget),
    ConfirmBlackcoinCrash,
    ConfirmHousing {
        building: Building,
        queued: bool,
    },
    ConfirmStage {
        building: Building,
        stage: BuildingStage,
    },
    ConfirmBuildAll(Building),
    ConfirmEmbassies(kitten_core::EmbassyNation),
    ConfirmAdore,
    ConfirmTranscend,
    ConfirmDisableHolyGenocide,
    ConfirmReligiousAll(kitten_core::ReligiousUpgrade),
    ConfirmReligionSale(kitten_core::content::ReligionUpgrade),
    ConfirmSellAll(Building),
    ConfirmCraft {
        craft: Craft,
        amount: CraftAmount,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BurnConfirmation {
    Small,
    Large,
    VerifyLarge,
    LeaveIronWill,
}
pub const ACTIVATION_CHANGES: [(&str, kitten_core::ActivationChange); 6] = [
    ("Enable one", kitten_core::ActivationChange::Increase(1)),
    ("Disable one", kitten_core::ActivationChange::Decrease(1)),
    ("Enable 25", kitten_core::ActivationChange::Increase(25)),
    ("Disable 25", kitten_core::ActivationChange::Decrease(25)),
    ("Enable all", kitten_core::ActivationChange::EnableAll),
    ("Disable all", kitten_core::ActivationChange::DisableAll),
];

#[derive(PartialEq, Eq)]
pub enum Request {
    Save,
    Quit,
    Reset(ResetMode),
    PreviewWebImport(PathBuf),
    ExportWeb(PathBuf),
    CommitWebImport,
}

impl App {
    pub fn new(game: Game, mut preferences: Preferences) -> Self {
        if !preferences.panels[preferences.focus].available(&game) {
            preferences.focus = preferences
                .panels
                .iter()
                .position(|page| page.available(&game))
                .unwrap_or(0);
            if !preferences.panels[preferences.focus].available(&game) {
                preferences.panels[preferences.focus] = Page::Bonfire;
            }
        }
        let mut app = Self {
            local_date: None,
            loadout_rename: None,
            web_transfer: None,
            web_error: None,
            web_scroll: 0,
            clock: Some(crate::now_ms),
            known_statistics: [
                Cell::new(
                    [
                        kitten_core::statistics::Statistic::KittensBorn,
                        kitten_core::statistics::Statistic::KittensDead,
                        kitten_core::statistics::Statistic::Years,
                        kitten_core::statistics::Statistic::Resets,
                    ]
                    .into_iter()
                    .collect(),
                ),
                Cell::default(),
            ],
            game,
            preferences,
            selected: [0; 3],
            log: VecDeque::new(),
            overlay: None,
            batch: 1,
            census_page: 0,
        };
        app.message("You are a kitten in a catnip forest.");
        app.message("Press ? for controls. Pages unlock with your village.");
        app
    }

    pub fn message(&mut self, message: impl Into<String>) {
        self.log.push_back(message.into());
        while self.log.len() > 80 {
            self.log.pop_front();
        }
    }
    pub fn replace_imported_game(&mut self, game: Game) {
        let mut replacement = Self::new(game, self.preferences.clone());
        replacement.clock = self.clock;
        replacement.local_date = self.local_date;
        *self = replacement;
    }
    pub fn web_failure(&mut self, message: String) {
        self.web_error = Some(message.clone());
        self.message(message);
    }

    #[cfg(test)]
    pub fn tick(&mut self, random: &mut impl FnMut() -> f64) {
        let outcome = self.game.tick(random);
        self.apply_outcome(outcome);
    }
    pub fn tick_at(&mut self, now_ms: u64, random: &mut impl FnMut() -> f64) {
        match crate::local_date::at(now_ms) {
            Ok(date) => self.set_local_date(date),
            Err(error) => {
                self.local_date = None;
                self.message(format!("Local calendar unavailable: {error}"));
            }
        }
        let outcome = self.game.tick_at(now_ms, random);
        self.apply_outcome(outcome);
    }
    pub fn set_local_date(&mut self, date: kitten_core::eldermass::EldermassDate) {
        self.local_date = Some(date);
    }

    fn apply_outcome(&mut self, outcome: Outcome) {
        for event in outcome.messages {
            self.message(event);
        }
        if self.overlay.is_none()
            && let Some(target) = outcome.housing_confirmation
        {
            self.overlay = Some(match target {
                HousingTarget::Bonfire(building) => Overlay::ConfirmHousing {
                    building,
                    queued: true,
                },
                _ => Overlay::ConfirmQueuedHousing(target),
            });
        }
    }

    pub fn slots(&self, width: u16) -> Vec<usize> {
        let capacity = if width >= 158 {
            3
        } else if width >= 100 {
            2
        } else {
            1
        };
        let mut visible: Vec<_> = self
            .preferences
            .panels
            .iter()
            .enumerate()
            .filter_map(|(slot, page)| page.available(&self.game).then_some(slot))
            .take(capacity)
            .collect();
        if !visible.contains(&self.preferences.focus)
            && let Some(last) = visible.last_mut()
        {
            *last = self.preferences.focus;
        }
        visible
    }

    pub fn entries(&self, page: Page) -> Vec<Entry> {
        let mut entries = Vec::new();
        match page {
            Page::Queue => {
                for (index, entry) in self.game.queue.entries.iter().enumerate() {
                    entries.push(Entry {
                        label: format!("{} x{}", entry.target.label(&self.game), entry.count),
                        details: format!("{}\n\nCount: {}\nQueue: {} / {}\n\nEnter / -: remove one\nDelete: remove group\n< / >: move earlier / later\nThe first item is attempted every 10 ticks.\nQueued policies are adopted without a second confirmation.", entry.target.label(&self.game), entry.count, self.game.queue.len(), self.game.queue.capacity),
                        action: Some(Action::RemoveQueued { index, count: 1 }), ready: true,
                    });
                }
                for target in self.game.queue_options() {
                    entries.push(Entry {
                        label: format!("Add {}: {}", target.source().unwrap().label(), target.label(&self.game)),
                        details: format!("Add {} to the queue.\n\nEnter / b: add x{}\nB: fill available slots\nQueue: {} / {}\nResources are paid when the item is purchased.", target.label(&self.game), self.batch, self.game.queue.len(), self.game.queue.capacity),
                        action: Some(Action::Enqueue { target, amount: QueueAmount::Count(self.batch) }),
                        ready: self.game.queue.len() < self.game.queue.capacity,
                    });
                }
            }
            Page::Bonfire => {
                entries.push(Entry {
                    label: "Gather catnip".to_owned(),
                    details: "Gather 1 catnip in the forest.\n\nShortcut: g\nWorks while pawsed."
                        .to_owned(),
                    action: Some(Action::Gather),
                    ready: true,
                });
                let prices = self.game.craft_prices(Craft::Wood);
                entries.push(Entry {
                    label: format!("Refine catnip  [{}]", prices_text(&prices)),
                    details: format!("Refine catnip into wood.\n\nCost: {}\nYield: {:.3} wood\n\nShortcut: r\nWood production respects storage.\nRefines one unit per keypress.", prices_text(&prices), 1.0 + self.game.craft_ratio(Craft::Wood)),
                    action: Some(Action::Refine), ready: self.game.can_afford(&prices),
                });
                let prices: Vec<_> = prices
                    .into_iter()
                    .map(|mut price| {
                        price.amount *= 100.0;
                        price
                    })
                    .collect();
                if self.game.can_afford(&prices) {
                    entries.push(Entry {
                        label: format!("Refine catnip x100  [{}]", prices_text(&prices)),
                        details: format!(
                            "Refine 100 batches.\n\nCost: {}\nYield: {:.3} wood",
                            prices_text(&prices),
                            100.0 * (1.0 + self.game.craft_ratio(Craft::Wood))
                        ),
                        action: Some(Action::RefineBatch),
                        ready: true,
                    });
                }
                for building in Building::ALL {
                    if !self.game.buildings[building].unlocked {
                        continue;
                    }
                    let count = self.game.count(building);
                    let prices = self.game.building_prices(building);
                    entries.push(Entry {
                        label: format!("{} ({count}) [{}]",self.game.building_label(building),prices_text(&prices)),
                        details: format!("{}\n\nOwned: {count} / active: {}\nCost: {}\n\n{}\n\nt Toggle | a Automation | Delete Sell one\nA Build all | D Sell all | u/d Stage\nAutomation: {}\nBuilding batch: x{}",self.game.building_label(building),self.game.active(building),prices_text(&prices),self.game.building_description(building),self.game.buildings[building].automation.map_or("Unavailable", |enabled| if enabled {"On"} else {"Off"}),self.batch),
                        action: Some(Action::Build(building)), ready:self.game.can_afford(&prices),
                    });
                    if self.game.building_togglable(building) {
                        entries.last_mut().unwrap().details.push_str(
                            "\n\ne Active controls: ±1 / ±25 / All\nCtrl+u/d Active +1/-1",
                        );
                    }
                }
            }
            Page::Policies => {
                for policy in Policy::ALL {
                    if !self.game.items.policies.unlocked.contains(policy) {
                        continue;
                    }
                    let researched = self.game.policy(policy);
                    let blocked = self.game.items.policies.blocked.contains(policy);
                    let prices = self.game.policy_prices(policy);
                    let blocks = policy
                        .definition()
                        .blocks
                        .iter()
                        .map(|policy| policy.label())
                        .collect::<Vec<_>>()
                        .join(", ");
                    let status = if researched {
                        "researched".to_owned()
                    } else if blocked {
                        "blocked".to_owned()
                    } else {
                        prices_text(&prices)
                    };
                    entries.push(Entry {
                        label:format!("{} [{status}]",policy.label()),
                        details:format!("{}\n\n{}\n\nCost: {}\nBlocks: {}\n\nPolicies are permanent for this run.\nEnter: review adoption",policy.label(),policy.definition().description,prices_text(&prices),if blocks.is_empty() {"None"} else {&blocks}),
                        action:(!researched).then_some(Action::Purchase(Purchase::Policy(policy))),
                        ready:self.game.policy_purchase_check(policy).is_ok(),
                    });
                }
            }
            Page::Census => {
                let mut kittens: Vec<_> = self.game.village.kittens.iter().collect();
                kittens.sort_by(|a, b| {
                    a.rank
                        .cmp(&b.rank)
                        .then_with(|| a.experience.total_cmp(&b.experience))
                });
                let page = self.census_page.min(kittens.len().saturating_sub(1) / 10);
                for kitten in kittens.into_iter().rev().skip(page * 10).take(10) {
                    let skills = Job::ALL
                        .into_iter()
                        .filter(|job| kitten.skills[*job as usize] > 0.0)
                        .map(|job| format!("{}: {:.2}", job.label(), kitten.skills[job as usize]))
                        .collect::<Vec<_>>()
                        .join("\n");
                    let (experience, gold) = kitten.promotion_cost();
                    let job = kitten.job.map_or("Unassigned", Job::label);
                    entries.push(Entry {
                        label:format!("{} {} | {job} | Rank {}{}{}",kitten.name,kitten.surname,kitten.rank,if self.game.village.leader.is_appointed(kitten.id) {" [leader]"} else {""},if kitten.favorite {" *"} else {""}),
                        details:format!("{} {}\n{} | {job}\nRank {} | Exp {:.2}\nPromotion: {} exp / {} gold\n\n{}\n\nEnter: appoint leader\nv: promote | f: favorite\n-: unassign | l: remove leader",kitten.name,kitten.surname,kitten.aptitude.label(),kitten.rank,kitten.experience,number(experience),number(gold),skills),
                        action:Some(Action::MakeLeader(kitten.id)),
                        ready:!self.game.challenge_active(Challenge::Anarchy) && (!self.game.policy(Policy::Theocracy)||kitten.job==Some(Job::Priest)),
                    });
                }
            }
            Page::Village => {
                if self.game.hunting_unlocked() {
                    for (label, amount) in [
                        ("x1", HuntAmount::Squads(1)),
                        ("x10", HuntAmount::Squads(10)),
                        ("20%", HuntAmount::Fifth),
                        ("50%", HuntAmount::Half),
                        ("all", HuntAmount::All),
                    ] {
                        let squads = self.game.hunt_squads(amount);
                        entries.push(Entry {
                            label: format!("Send hunters {label}  [{} catpower]", number(squads * self.game.hunt_cost())),
                            details: format!("Send hunters {label}\n\nSquads: {squads:.0}\nCost per squad: {} catpower\nFind furs, ivory and rare resources.\nBatch size uses the current available catpower.", number(self.game.hunt_cost())),
                            action: Some(Action::Hunt(amount)),
                            ready: squads >= 1.0,
                        });
                    }
                }
                if self.game.management_unlocked() && self.game.leader().is_some() {
                    for (label, action) in [
                        ("Optimize jobs", Action::OptimizeJobs),
                        ("Promote kittens", Action::PromoteAll),
                        ("Promote repeatedly", Action::PromoteRepeatedly),
                    ] {
                        entries.push(Entry{label:label.to_owned(),details:"Register and a leader enable village management.\nEngineers below their recipe tier have promotion priority.".to_owned(),action:Some(action),ready:true});
                    }
                }
                if self.game.research.researched.contains(Tech::Drama) {
                    for count in [1, 10, 100] {
                        if count > 1 && !self.game.perk(Perk::Carnivals) {
                            continue;
                        }
                        let prices = self.game.festival_prices(count);
                        entries.push(Entry {
                            label:format!("Hold festival x{count} [{}]",prices_text(&prices)),
                            details:format!("Hold festival x{count}\n\nCost: {}\nRemaining: {} days\n\nFestivals increase happiness and kitten arrival speed.",prices_text(&prices),self.game.calendar.festival_days),
                            action:Some(Action::Festival(count)),ready:self.game.can_afford(&prices),
                        });
                    }
                }
                for job in Job::ALL {
                    if !self.game.job_unlocked(job) {
                        continue;
                    }
                    let production = job
                        .resource_production(&self.game)
                        .iter()
                        .map(|rate| {
                            format!(
                                "{} {} /s",
                                number(rate.per_tick * f64::from(kitten_core::TICKS_PER_SECOND)),
                                rate.resource.label().to_lowercase()
                            )
                        })
                        .collect::<Vec<_>>()
                        .join(", ");
                    let production = if production.is_empty() {
                        "No direct resource production"
                    } else {
                        &production
                    };
                    entries.push(Entry {
                        label: format!("{} ({})  [+ / -]", job.label(), self.game.workers(job)),
                        details: format!("{}\n\nWorkers: {} / {}\nBase: {}\n\nEnter / +: assign one\n-: unassign one\n\nSkill and happiness affect production.\nFree kittens: {}", job.label(), self.game.workers(job), self.game.job_limit(job), production, self.game.free_kittens()),
                        action: Some(Action::Assign(job)), ready: self.game.free_kittens() > 0 && self.game.workers(job)<self.game.job_limit(job),
                    });
                }
                if self.game.jobs_panel_visible() {
                    entries.push(Entry {label:"Clear all jobs…".to_owned(),details:"Unassign every kitten and engineer specialization. The leader remains appointed.".to_owned(),action:Some(Action::ClearJobs),ready:true});
                }
                if let Some(date) = self.local_date
                    && self.game.can_redeem_gift(date)
                {
                    entries.push(Entry {
                        label: "Unwrap gift…".into(),
                        details: "Open an Eldermass present.".into(),
                        action: Some(Action::RedeemGift(date)),
                        ready: true,
                    });
                }
            }
            Page::Science => {
                for tech in Tech::ALL {
                    if !self.game.tech_unlocked(tech) {
                        continue;
                    }
                    let researched = self.game.research.researched.contains(tech);
                    let prices = self.game.research_prices(tech);
                    entries.push(Entry {
                        label: format!(
                            "{}  [{}]",
                            tech.label(),
                            if researched {
                                "researched".to_owned()
                            } else {
                                prices_text(&prices)
                            }
                        ),
                        details: format!(
                            "{}\n\nCost: {}\n\n{}",
                            tech.label(),
                            prices_text(&prices),
                            tech.description()
                        ),
                        action: (!researched).then_some(Action::Research(tech)),
                        ready: !researched && self.game.can_afford(&prices),
                    });
                }
            }
            Page::Stats => {
                use kitten_core::statistics::{Statistic, StatisticScope};
                for (scope, label, items) in [
                    (
                        StatisticScope::Lifetime,
                        "Lifetime",
                        Statistic::LIFETIME.as_slice(),
                    ),
                    (
                        StatisticScope::CurrentRun,
                        "Current run",
                        Statistic::CURRENT_RUN.as_slice(),
                    ),
                ] {
                    for &id in items {
                        let value = id.value(&self.game, scope).unwrap();
                        let cache = &self.known_statistics[scope as usize];
                        let mut visible = cache.get();
                        if value != 0.0 || id == Statistic::TimePlayed {
                            visible.insert(id);
                            cache.set(visible);
                        }
                        let known = visible.contains(id);
                        let title = if known { id.label() } else { "???" };
                        let display = if known {
                            number(value + if id == Statistic::Resets { 1.0 } else { 0.0 })
                        } else {
                            String::new()
                        };
                        entries.push(Entry {
                            label: format!("{label}: {title} {display}"),
                            details: format!("{label}\n{title}: {display}"),
                            action: None,
                            ready: false,
                        });
                    }
                }
            }
            Page::Achievements => {
                use kitten_core::content::{Achievement, Badge};
                for id in Achievement::ALL {
                    let earned = self.game.achievements.earned.contains(id);
                    let star = self.game.achievements.stars.contains(id);
                    if id.definition().flags.hidden && !earned && !star {
                        continue;
                    }
                    entries.push(Entry {
                        label: format!(
                            "{} {}{}",
                            if earned { "[x]" } else { "[ ]" },
                            id.label(),
                            if star { " *" } else { "" }
                        ),
                        details: format!(
                            "{}\n\n{}\n\n{}",
                            id.label(),
                            id.definition().description,
                            if id.has_star() {
                                id.definition().star_description.as_str()
                            } else {
                                ""
                            }
                        ),
                        action: None,
                        ready: earned || star,
                    });
                }
                if self.game.achievements.badges_visible {
                    for id in Badge::ALL {
                        if !self.game.achievements.badges.contains(id)
                            || id.definition().flags.fully_hidden
                        {
                            continue;
                        }
                        let title =
                            if id == Badge::LostDates && self.game.achievements.hourglass_title {
                                "⌛⌛⌛⌛⌛"
                            } else {
                                id.label()
                            };
                        entries.push(Entry {
                            label: format!("Badge: {title}"),
                            details: format!("{title}\n\n{}", id.definition().description),
                            action: None,
                            ready: true,
                        });
                    }
                }
            }
            Page::Metaphysics => {
                let can_research = self.game.research.researched.contains(Tech::Metaphysics);
                for perk in Perk::ALL {
                    let purchased = self.game.perk(perk);
                    if !self.game.item_unlocked(perk) || !purchased && !can_research {
                        continue;
                    }
                    let prices = self.game.item_prices(Purchase::Perk(perk));
                    entries.push(Entry {
                        label: format!(
                            "{} [{}]",
                            perk.label(),
                            if purchased {
                                "researched".to_owned()
                            } else {
                                prices_text(&prices)
                            }
                        ),
                        details: format!(
                            "{}\n\n{}\n\nCost: {}",
                            perk.label(),
                            perk.definition().description,
                            prices_text(&prices)
                        ),
                        action: (!purchased && can_research)
                            .then_some(Action::Purchase(Purchase::Perk(perk))),
                        ready: !purchased && can_research && self.game.can_afford(&prices),
                    });
                }
                if self.game.amount(Resource::Paragon) > 0.0 {
                    entries.push(Entry{label:"Burn paragon".to_owned(),details:format!("Convert all {} Paragon into Burned Paragon.\nEnter: review confirmation.",number(self.game.amount(Resource::Paragon))),action:Some(Action::BurnParagon),ready:true});
                }
            }
            Page::Religion => entries.extend(crate::religion::entries(&self.game, self.batch)),
            Page::Challenges => entries.extend(crate::challenges::entries(&self.game)),
            Page::Space => entries.extend(crate::space::entries(&self.game, self.batch)),
            Page::Time => entries.extend(crate::time::entries(&self.game, self.batch)),
            Page::Settings => entries.extend(crate::settings::entries(&self.game)),
            Page::Loadouts => entries.extend(crate::loadouts::entries(&self.game)),
            Page::Trade => {
                entries.extend(crate::market::entries(&self.game));
                entries.push(Entry {
                    label: "Send explorers [1000 catpower]".to_owned(),
                    details:
                        "Seek a new trade partner.\nUnsuccessful expeditions refund 950 catpower."
                            .to_owned(),
                    action: Some(Action::Explore),
                    ready: self.game.amount(Resource::Manpower) >= 1000.0,
                });
                for race in Race::ALL {
                    if !self.game.diplomacy.discovered.contains(race) {
                        continue;
                    }
                    let prices = self.game.trade_prices(race);
                    for (amount, label) in [
                        (TradeAmount::Count(1), "x1"),
                        (TradeAmount::Count(25), "x25"),
                        (TradeAmount::Count(100), "x100"),
                        (TradeAmount::Half, "50%"),
                        (TradeAmount::Fifth, "20%"),
                        (TradeAmount::All, "All"),
                    ] {
                        let count = self.game.trade_quantity(race, amount);
                        let enough = count > 0.0
                            && prices.iter().all(|price| {
                                self.game.amount(price.resource) >= price.amount * count
                            });
                        entries.push(Entry {
                            label:format!("{}Trade {} {label}",if self.game.diplomacy.pinned.contains(race){"* "}else{""},race.label()),
                            details:format!("{} {label}: {count:.0} caravans\n\nPer caravan: {}\nStanding: {:.2}%\nTrade volume: {:.3}\nMaximum: {:.0}\n\nf: pin / unpin partner\nSuccessful trades this run: {:.0}",race.label(),prices_text(&prices),self.game.trade_standing(race)*100.0,self.game.trade_volume(),self.game.max_trades(race),self.game.statistics.current_run.trades),
                            action:Some(Action::Trade{race,amount}),ready:enough,
                        });
                    }
                    if let Some(nation) = race.embassy_nation()
                        && self.game.embassy_available(nation)
                    {
                        let prices = self.game.embassy_prices(nation);
                        entries.push(Entry {
                            label:format!("{} embassy ({}) [{}]",race.label(),self.game.diplomacy.embassy_level(nation),prices_text(&prices)),
                            details:format!("Build {} embassies.\nCost: {}\nBuilding batch: x{}\nf: pin / unpin partner",race.label(),prices_text(&prices),self.batch),
                            action:Some(Action::BuildEmbassy{nation,amount:BuildAmount::Count(1)}),ready:self.game.can_afford(&prices),
                        });
                        entries.push(Entry {label:format!("Build all {} embassies",race.label()),details:"Build up to 10,000 affordable embassies. Enter: review confirmation.".to_owned(),action:Some(Action::BuildEmbassy{nation,amount:BuildAmount::All}),ready:self.game.can_afford(&prices)});
                    }
                }
                if self.game.diplomacy.discovered.contains(Race::Leviathans) {
                    for (amount, label) in [(FeedAmount::Count(1), "x1"), (FeedAmount::All, "All")]
                    {
                        entries.push(Entry {
                            label:format!("Feed Elders {label}"),details:format!("Energy: {:.3} / {:.0}\nVisit: {} days remaining\nAuto pin: {}\n\nFeeding without a whole necrocorn makes Elders depart tomorrow.",self.game.diplomacy.elders.energy,self.game.elders_energy_capacity(),self.game.diplomacy.elders.remaining_days,self.game.diplomacy.elders.auto_pin),
                            action:Some(Action::FeedElders(amount)),ready:true,
                        });
                    }
                }
                entries.push(Entry {
                    label: format!("Elders auto pin: {}", self.game.diplomacy.elders.auto_pin),
                    details: "Automatically pin Elders when they arrive.".to_owned(),
                    action: Some(Action::AutoPinElders),
                    ready: true,
                });
            }
            Page::Workshop => {
                for upgrade in Upgrade::ALL {
                    let item = Purchase::Upgrade(upgrade);
                    let row = item.definition();
                    let researched = self.game.item_researched(item);
                    if !self.game.item_unlocked(item) {
                        continue;
                    }
                    let prices = self.game.item_prices(item);
                    entries.push(Entry {
                        label: format!(
                            "{} [{}]",
                            row.label,
                            if researched {
                                "researched".to_owned()
                            } else {
                                prices_text(&prices)
                            }
                        ),
                        details: format!(
                            "{}\n\n{}\n\nCost: {}",
                            row.label,
                            row.description,
                            prices_text(&prices)
                        ),
                        action: (!researched).then_some(Action::Purchase(item)),
                        ready: !researched && self.game.can_afford(&prices),
                    });
                }
                for craft in Craft::ALL {
                    let item = Item::Craft(craft);
                    let row = item.definition();
                    if !self.game.item_unlocked(item) {
                        continue;
                    }
                    let prices = self.game.craft_prices(craft);
                    entries.push(Entry {
                        label: format!("Craft {} [{}] (engineers: {})", row.label, prices_text(&prices), self.game.craft_engineers(craft)),
                        details: format!(
                            "{}\n\n{}\n\nCost: {}\nYield: {:.3}\nEngineers: {} / idle: {}\nProgress: {:.2}%\na / -: assign / unassign an engineer\n1 / 5 / 0 / *: craft small / medium / large / all",
                            row.label,
                            row.description,
                            prices_text(&prices),
                            1.0 + self.game.craft_ratio(craft),
                            self.game.craft_engineers(craft), self.game.free_engineers(),
                            self.game.items.crafts[craft as usize].progress * 100.0,
                        ),
                        action: Some(Action::Craft(craft, 1)),
                        ready: self.game.can_afford(&prices),
                    });
                }
            }
        }
        entries
    }

    pub fn selected_entry(&self) -> Option<Entry> {
        let slot = self.preferences.focus;
        self.entries(self.preferences.panels[slot])
            .into_iter()
            .nth(self.selected[slot])
    }

    fn perform(&mut self, action: Action) {
        if self
            .game
            .setting(kitten_core::settings::GameplaySetting::SkipConfirmations)
            && matches!(
                action,
                Action::Adore
                    | Action::ClearJobs
                    | Action::CrashBlackcoin
                    | Action::Purchase(Purchase::Policy(_))
                    | Action::SetStage { .. }
                    | Action::BuildBatch {
                        amount: BuildAmount::All,
                        ..
                    }
                    | Action::SellBatch {
                        amount: SaleAmount::All,
                        ..
                    }
                    | Action::BuildSpace {
                        amount: BuildAmount::All,
                        ..
                    }
                    | Action::SellSpace {
                        amount: SaleAmount::All,
                        ..
                    }
                    | Action::BuildTime {
                        amount: BuildAmount::All,
                        ..
                    }
                    | Action::BuyReligious {
                        amount: BuildAmount::All,
                        ..
                    }
                    | Action::SellReligious {
                        amount: SaleAmount::All,
                        ..
                    }
                    | Action::BuildEmbassy {
                        amount: BuildAmount::All,
                        ..
                    }
                    | Action::FixCryochambers(BuildAmount::All)
            )
        {
            self.execute_action(action);
            return;
        }
        match action {
            Action::RedeemGift(date) => {
                self.overlay = Some(Overlay::ConfirmRedeemGift(date));
                return;
            }
            Action::ClearJobs => {
                self.overlay = Some(Overlay::ConfirmClearJobs);
                return;
            }
            Action::DeleteLoadout(index)
                if !self
                    .game
                    .setting(kitten_core::settings::GameplaySetting::SkipConfirmations) =>
            {
                self.overlay = Some(Overlay::ConfirmDeleteLoadout(index));
                return;
            }
            Action::DeleteAllLoadouts => {
                self.overlay = Some(Overlay::ConfirmDeleteAllLoadouts);
                return;
            }
            Action::CrashBlackcoin
                if self.game.blackcoin_crash_available()
                    && self.game.blackcoin_price() > 550.0
                    && self.game.amount(Resource::TimeCrystal)
                        >= self.game.blackcoin_crash_price() =>
            {
                self.overlay = Some(Overlay::ConfirmBlackcoinCrash);
                return;
            }
            Action::BuildSpace {
                building,
                amount: BuildAmount::All,
            } if self.game.space_building_purchase_check(building).is_ok() => {
                self.overlay = Some(Overlay::ConfirmSpaceAll(building));
                return;
            }
            Action::BuildSpace { building, .. }
                if self.game.space_building_purchase_check(building).is_ok()
                    && self.game.requires_space_housing_confirmation(building) =>
            {
                self.overlay = Some(Overlay::ConfirmSpaceHousing(building));
                return;
            }
            Action::SellSpace {
                building,
                amount: SaleAmount::All,
            } if self.game.item_count(building) > 0 => {
                self.overlay = Some(Overlay::ConfirmSpaceSale(building));
                return;
            }
            Action::BuildTime {
                upgrade,
                amount: BuildAmount::All,
            } if self.game.time_upgrade_purchase_check(upgrade).is_ok() => {
                self.overlay = Some(Overlay::ConfirmTimeAll(upgrade));
                return;
            }
            Action::BuildTime { upgrade, .. }
                if self.game.time_upgrade_purchase_check(upgrade).is_ok()
                    && self.game.requires_time_housing_confirmation(upgrade) =>
            {
                self.overlay = Some(Overlay::ConfirmTimeHousing(upgrade));
                return;
            }
            Action::FixCryochambers(BuildAmount::All)
                if self.game.item_count(VoidUpgrade::UsedCryochambers) > 0
                    && self.game.can_afford(&self.game.fix_cryochamber_prices()) =>
            {
                self.overlay = Some(Overlay::ConfirmFixAll);
                return;
            }
            Action::ToggleChallenge(Challenge::IronWill) => {
                self.overlay = Some(Overlay::ConfirmReset(ResetMode::IronWill));
                return;
            }
            Action::BurnParagon if self.game.amount(Resource::Paragon) > 0.0 => {
                self.overlay = Some(Overlay::ConfirmBurnParagon(
                    if self.game.amount(Resource::Paragon) <= 100.0 {
                        BurnConfirmation::Small
                    } else {
                        BurnConfirmation::Large
                    },
                ));
                return;
            }
            Action::Adore => {
                self.overlay = Some(Overlay::ConfirmAdore);
                return;
            }
            Action::Transcend => {
                match self.game.prepare_transcendence() {
                    Ok(()) => self.overlay = Some(Overlay::ConfirmTranscend),
                    Err(error) => self.message(error.to_string()),
                }
                return;
            }
            Action::DisableHolyGenocide => {
                self.overlay = Some(Overlay::ConfirmDisableHolyGenocide);
                return;
            }
            Action::BuyReligious {
                upgrade,
                amount: BuildAmount::All,
            } => {
                self.overlay = Some(Overlay::ConfirmReligiousAll(upgrade));
                return;
            }
            Action::SellReligious {
                upgrade,
                amount: SaleAmount::All,
            } => {
                self.overlay = Some(Overlay::ConfirmReligionSale(upgrade));
                return;
            }
            Action::BuildEmbassy {
                nation,
                amount: BuildAmount::All,
            } if self.game.embassy_available(nation)
                && self.game.can_afford(&self.game.embassy_prices(nation)) =>
            {
                self.overlay = Some(Overlay::ConfirmEmbassies(nation));
                return;
            }
            Action::SetStage { building, stage }
                if self.game.stage_change_check(building, stage).is_ok() =>
            {
                self.overlay = Some(Overlay::ConfirmStage { building, stage });
                return;
            }
            Action::BuildBatch {
                building,
                amount: BuildAmount::All,
            } if self.game.building_purchase_check(building).is_ok() => {
                self.overlay = Some(Overlay::ConfirmBuildAll(building));
                return;
            }
            Action::SellBatch {
                building,
                amount: SaleAmount::All,
            } if self.game.count(building) > 0 => {
                self.overlay = Some(Overlay::ConfirmSellAll(building));
                return;
            }
            Action::CraftBatch { craft, amount }
                if self.game.requires_craft_confirmation(craft, amount)
                    && self.game.craft_quantity(craft, amount) > 0.0 =>
            {
                self.overlay = Some(Overlay::ConfirmCraft { craft, amount });
                return;
            }
            _ => {}
        }
        if let Action::Build(building) = action
            && self.game.building_purchase_check(building).is_ok()
            && self.game.requires_housing_confirmation(building)
        {
            self.overlay = Some(Overlay::ConfirmHousing {
                building,
                queued: false,
            });
            return;
        }
        if let Action::Purchase(Purchase::Policy(policy)) = action
            && self.game.policy_purchase_check(policy).is_ok()
        {
            self.overlay = Some(Overlay::ConfirmPolicy(policy));
        } else {
            self.execute_action(action);
        }
    }

    fn execute_action(&mut self, action: Action) {
        let action = match action {
            Action::BuildSpace {
                building,
                amount: BuildAmount::Count(1),
            } => Action::BuildSpace {
                building,
                amount: BuildAmount::Count(self.batch),
            },
            Action::BuildTime {
                upgrade,
                amount: BuildAmount::Count(1),
            } => Action::BuildTime {
                upgrade,
                amount: BuildAmount::Count(self.batch),
            },
            Action::FixCryochambers(BuildAmount::Count(1)) => {
                Action::FixCryochambers(BuildAmount::Count(self.batch))
            }
            Action::BuyReligious {
                upgrade,
                amount: BuildAmount::Count(1),
            } => Action::BuyReligious {
                upgrade,
                amount: BuildAmount::Count(self.batch),
            },
            Action::SignPact {
                pact,
                amount: BuildAmount::Count(1),
            } => Action::SignPact {
                pact,
                amount: BuildAmount::Count(self.batch),
            },
            Action::BuildEmbassy {
                nation,
                amount: BuildAmount::Count(1),
            } => Action::BuildEmbassy {
                nation,
                amount: BuildAmount::Count(self.batch),
            },
            Action::Build(building) => Action::BuildBatch {
                building,
                amount: BuildAmount::Count(self.batch),
            },
            action => action,
        };
        self.execute_core_action(action);
    }

    fn execute_core_action(&mut self, action: Action) {
        let outcome = match self.clock {
            Some(clock) => match clock() {
                Ok(now) => self.game.execute_at(action, now, &mut rand::random),
                Err(error) => {
                    self.message(format!("Clock error: {error}. Progress remains open."));
                    return;
                }
            },
            None => self.game.execute(action, &mut rand::random),
        };
        match outcome {
            Ok(mut outcome) => {
                if matches!(action, Action::Gather | Action::Refine) {
                    outcome.messages.clear();
                }
                self.apply_outcome(outcome);
                if matches!(action, Action::BurnParagon)
                    && self.preferences.panels[self.preferences.focus] == Page::Metaphysics
                    && !Page::Metaphysics.available(&self.game)
                {
                    self.preferences.panels[self.preferences.focus] = Page::Science;
                    self.selected[self.preferences.focus] = 0;
                }
            }
            Err(error) => self.message(error.to_string()),
        }
    }

    pub fn key(&mut self, key: KeyEvent) -> Option<Request> {
        if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
            return Some(Request::Quit);
        }
        if let Some(Overlay::BuildingActivation { building, selected }) = self.overlay {
            let change = match key.code {
                KeyCode::Char('p') => {
                    self.execute_core_action(Action::TogglePause);
                    return None;
                }
                KeyCode::Char('s') => return Some(Request::Save),
                KeyCode::Char('q') => return Some(Request::Quit),
                KeyCode::Esc | KeyCode::Char('e') => {
                    self.overlay = None;
                    return None;
                }
                KeyCode::Up | KeyCode::Char('k') => {
                    self.overlay = Some(Overlay::BuildingActivation {
                        building,
                        selected: selected.saturating_sub(1),
                    });
                    return None;
                }
                KeyCode::Down | KeyCode::Char('j') => {
                    self.overlay = Some(Overlay::BuildingActivation {
                        building,
                        selected: (selected + 1).min(ACTIVATION_CHANGES.len() - 1),
                    });
                    return None;
                }
                KeyCode::Enter => Some(ACTIVATION_CHANGES[selected].1),
                KeyCode::Char('u') => Some(kitten_core::ActivationChange::Increase(1)),
                KeyCode::Char('d') => Some(kitten_core::ActivationChange::Decrease(1)),
                KeyCode::Char('U') => Some(kitten_core::ActivationChange::Increase(25)),
                KeyCode::Char('D') => Some(kitten_core::ActivationChange::Decrease(25)),
                KeyCode::Char('+') => Some(kitten_core::ActivationChange::EnableAll),
                KeyCode::Char('-') => Some(kitten_core::ActivationChange::DisableAll),
                _ => None,
            };
            if let Some(change) = change {
                self.execute_core_action(Action::ChangeBuildingActive { building, change });
            }
            return None;
        }
        if self.overlay == Some(Overlay::RenameLoadout) {
            if key.code == KeyCode::Esc {
                self.loadout_rename = None;
                self.overlay = None;
                return None;
            }
            if let Some(rename) = self.loadout_rename.as_mut() {
                match key.code {
                    KeyCode::Enter => match if rename.input == rename.original.display_lossy() {
                        self.game
                            .rename_loadout_title(rename.index, &rename.original)
                    } else {
                        self.game.rename_loadout(rename.index, &rename.input)
                    } {
                        Ok(message) => {
                            self.loadout_rename = None;
                            self.overlay = None;
                            if let Some(message) = message {
                                self.message(message);
                            }
                        }
                        Err(error) => rename.error = Some(error.to_string()),
                    },
                    KeyCode::Char('u') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                        rename.input.clear()
                    }
                    KeyCode::Backspace => {
                        rename.input.pop();
                    }
                    KeyCode::Char(c)
                        if !c.is_control() && rename.input.len() + c.len_utf8() <= 4096 =>
                    {
                        rename.input.push(c)
                    }
                    _ => {}
                }
            }
            return None;
        }
        if let Some(Overlay::PinnedLoadouts { selected }) = self.overlay {
            let pinned = crate::loadouts::pinned(&self.game);
            match key.code {
                KeyCode::Char('p') => self.execute_core_action(Action::TogglePause),
                KeyCode::Char('s') => return Some(Request::Save),
                KeyCode::Char('q') => return Some(Request::Quit),
                KeyCode::Esc | KeyCode::Char('L') => self.overlay = None,
                KeyCode::Up | KeyCode::Char('k') => {
                    self.overlay = Some(Overlay::PinnedLoadouts {
                        selected: selected.saturating_sub(1),
                    })
                }
                KeyCode::Down | KeyCode::Char('j') => {
                    self.overlay = Some(Overlay::PinnedLoadouts {
                        selected: (selected + 1).min(pinned.len().saturating_sub(1)),
                    })
                }
                KeyCode::Enter => {
                    self.overlay = None;
                    if let Some((index, _)) = pinned.get(selected) {
                        self.perform(Action::ApplyLoadout(*index));
                    }
                }
                _ => {}
            }
            return None;
        }
        if self.overlay == Some(Overlay::WebSave) {
            use crate::web_save::Transfer;
            match (key.code, self.web_transfer.as_mut()) {
                (KeyCode::Enter, Some(Transfer::Exported { .. })) => {
                    self.web_transfer = None;
                    self.overlay = None;
                }
                (KeyCode::PageDown, _) => self.web_scroll = self.web_scroll.saturating_add(8),
                (KeyCode::PageUp, _) => self.web_scroll = self.web_scroll.saturating_sub(8),
                (KeyCode::Esc, _) | (KeyCode::Char('n' | 'N'), Some(Transfer::Preview(_))) => {
                    self.web_transfer = None;
                    self.overlay = None;
                }
                (KeyCode::Enter | KeyCode::Char('y' | 'Y'), Some(Transfer::Preview(_))) => {
                    return Some(Request::CommitWebImport);
                }
                (KeyCode::Enter, Some(Transfer::ImportPath(path))) if !path.is_empty() => {
                    return Some(Request::PreviewWebImport(PathBuf::from(path.as_str())));
                }
                (KeyCode::Enter, Some(Transfer::ExportPath(path))) if !path.is_empty() => {
                    return Some(Request::ExportWeb(PathBuf::from(path.as_str())));
                }
                (
                    KeyCode::Backspace,
                    Some(Transfer::ImportPath(path) | Transfer::ExportPath(path)),
                ) => {
                    path.pop();
                }
                (
                    KeyCode::Char(c),
                    Some(Transfer::ImportPath(path) | Transfer::ExportPath(path)),
                ) if !c.is_control() && path.len() + c.len_utf8() <= 4096 => path.push(c),
                _ => {}
            }
            return None;
        }
        if let Some(Overlay::ConfirmQueuedHousing(target)) = self.overlay {
            match key.code {
                KeyCode::Enter | KeyCode::Char('y') | KeyCode::Char('Y') => {
                    self.overlay = None;
                    self.execute_core_action(target.action());
                    return None;
                }
                KeyCode::Esc | KeyCode::Char('n') | KeyCode::Char('N') => {
                    self.overlay = None;
                    return None;
                }
                _ => {}
            }
        }
        if let Some(Overlay::ConfirmReset(mode)) = self.overlay {
            match key.code {
                KeyCode::Enter | KeyCode::Char('y') | KeyCode::Char('Y') => {
                    self.overlay = None;
                    return Some(Request::Reset(mode));
                }
                KeyCode::Esc | KeyCode::Char('n') | KeyCode::Char('N') => {
                    self.overlay = None;
                    return None;
                }
                _ => {}
            }
        }
        if let Some(Overlay::ConfirmBurnParagon(stage)) = self.overlay {
            match key.code {
                KeyCode::Enter | KeyCode::Char('y') | KeyCode::Char('Y') => {
                    match stage {
                        BurnConfirmation::Small | BurnConfirmation::LeaveIronWill => {
                            self.overlay = None;
                            self.execute_action(Action::BurnParagon);
                        }
                        BurnConfirmation::Large => {
                            self.overlay =
                                Some(Overlay::ConfirmBurnParagon(BurnConfirmation::VerifyLarge))
                        }
                        BurnConfirmation::VerifyLarge => {
                            if self.game.iron_will
                                && !self
                                    .game
                                    .achievements
                                    .stars
                                    .contains(kitten_core::content::Achievement::SpaceOddity)
                            {
                                self.overlay = Some(Overlay::ConfirmBurnParagon(
                                    BurnConfirmation::LeaveIronWill,
                                ));
                            } else {
                                self.overlay = None;
                                self.execute_action(Action::BurnParagon);
                            }
                        }
                    }
                    return None;
                }
                KeyCode::Esc | KeyCode::Char('n') | KeyCode::Char('N') => {
                    self.overlay = None;
                    return None;
                }
                _ => {}
            }
        }
        let confirmed = match self.overlay {
            Some(Overlay::ConfirmRedeemGift(date)) => Some(Action::RedeemGift(date)),
            Some(Overlay::ConfirmClearJobs) => Some(Action::ClearJobs),
            Some(Overlay::ConfirmDeleteLoadout(index)) => Some(Action::DeleteLoadout(index)),
            Some(Overlay::ConfirmDeleteAllLoadouts) => Some(Action::DeleteAllLoadouts),
            Some(Overlay::ConfirmBlackcoinCrash) => Some(Action::CrashBlackcoin),
            Some(Overlay::ConfirmSpaceHousing(building)) => Some(Action::BuildSpace {
                building,
                amount: BuildAmount::Count(1),
            }),
            Some(Overlay::ConfirmSpaceAll(building)) => Some(Action::BuildSpace {
                building,
                amount: BuildAmount::All,
            }),
            Some(Overlay::ConfirmSpaceSale(building)) => Some(Action::SellSpace {
                building,
                amount: SaleAmount::All,
            }),
            Some(Overlay::ConfirmTimeHousing(upgrade)) => Some(Action::BuildTime {
                upgrade,
                amount: BuildAmount::Count(1),
            }),
            Some(Overlay::ConfirmTimeAll(upgrade)) => Some(Action::BuildTime {
                upgrade,
                amount: BuildAmount::All,
            }),
            Some(Overlay::ConfirmFixAll) => Some(Action::FixCryochambers(BuildAmount::All)),
            Some(Overlay::ConfirmAdore) => Some(Action::Adore),
            Some(Overlay::ConfirmTranscend) => Some(Action::Transcend),
            Some(Overlay::ConfirmDisableHolyGenocide) => Some(Action::DisableHolyGenocide),
            Some(Overlay::ConfirmReligiousAll(upgrade)) => Some(Action::BuyReligious {
                upgrade,
                amount: BuildAmount::All,
            }),
            Some(Overlay::ConfirmReligionSale(upgrade)) => Some(Action::SellReligious {
                upgrade,
                amount: SaleAmount::All,
            }),
            Some(Overlay::ConfirmEmbassies(nation)) => Some(Action::BuildEmbassy {
                nation,
                amount: BuildAmount::All,
            }),
            Some(Overlay::ConfirmStage { building, stage }) => {
                Some(Action::SetStage { building, stage })
            }
            Some(Overlay::ConfirmBuildAll(building)) => Some(Action::BuildBatch {
                building,
                amount: BuildAmount::All,
            }),
            Some(Overlay::ConfirmSellAll(building)) => Some(Action::SellBatch {
                building,
                amount: SaleAmount::All,
            }),
            Some(Overlay::ConfirmCraft { craft, amount }) => {
                Some(Action::CraftBatch { craft, amount })
            }
            _ => None,
        };
        if let Some(action) = confirmed {
            match key.code {
                KeyCode::Enter | KeyCode::Char('y') | KeyCode::Char('Y') => {
                    self.overlay = None;
                    self.execute_action(action);
                    return None;
                }
                KeyCode::Esc | KeyCode::Char('n') | KeyCode::Char('N') => {
                    self.overlay = None;
                    return None;
                }
                _ => {}
            }
        }
        if let Some(Overlay::ConfirmHousing { building, queued }) = self.overlay {
            match key.code {
                KeyCode::Enter | KeyCode::Char('y') | KeyCode::Char('Y') => {
                    self.overlay = None;
                    self.execute_action(Action::BuildBatch {
                        building,
                        amount: BuildAmount::Count(if queued { 1 } else { self.batch }),
                    });
                    return None;
                }
                KeyCode::Esc | KeyCode::Char('n') | KeyCode::Char('N') => {
                    self.overlay = None;
                    return None;
                }
                _ => {}
            }
        }
        if let Some(Overlay::ConfirmPolicy(policy)) = self.overlay {
            match key.code {
                KeyCode::Enter | KeyCode::Char('y') | KeyCode::Char('Y') => {
                    self.overlay = None;
                    self.execute_action(Action::Purchase(Purchase::Policy(policy)));
                    return None;
                }
                KeyCode::Esc | KeyCode::Char('n') | KeyCode::Char('N') => {
                    self.overlay = None;
                    return None;
                }
                _ => {}
            }
        }
        if self.overlay.is_some() {
            match key.code {
                KeyCode::Char('p') => self.perform(Action::TogglePause),
                KeyCode::Char('s') => return Some(Request::Save),
                KeyCode::Char('q') => return Some(Request::Quit),
                KeyCode::Esc | KeyCode::Char('?') | KeyCode::Char('i') => {
                    self.overlay = None;
                }
                _ => {}
            }
            return None;
        }
        let slot = self.preferences.focus;
        if let Some(Action::Build(building)) = self.selected_entry().and_then(|entry| entry.action)
            && self.game.building_togglable(building)
        {
            if key.code == KeyCode::Char('e') {
                self.overlay = Some(Overlay::BuildingActivation {
                    building,
                    selected: 0,
                });
                return None;
            }
            if key.modifiers.contains(KeyModifiers::CONTROL) {
                let change = match key.code {
                    KeyCode::Char('u') => Some(kitten_core::ActivationChange::Increase(1)),
                    KeyCode::Char('d') => Some(kitten_core::ActivationChange::Decrease(1)),
                    _ => None,
                };
                if let Some(change) = change {
                    self.execute_core_action(Action::ChangeBuildingActive { building, change });
                    return None;
                }
            }
        }
        if self.preferences.panels[slot] == Page::Loadouts {
            if key.code == KeyCode::Char('D') {
                self.perform(Action::DeleteAllLoadouts);
                return None;
            }
            if let Some(Action::ApplyLoadout(index)) =
                self.selected_entry().and_then(|entry| entry.action)
            {
                let action = match key.code {
                    KeyCode::Char('u') => Some(Action::UpdateLoadout(index)),
                    KeyCode::Char('f') => Some(Action::PinLoadout(index)),
                    KeyCode::Delete => Some(Action::DeleteLoadout(index)),
                    KeyCode::Char('n') => {
                        self.loadout_rename = Some(crate::loadouts::Rename {
                            original: self.game.village.loadouts.entries[index].title.clone(),
                            index,
                            input: self.game.village.loadouts.entries[index]
                                .title
                                .display_lossy(),
                            error: None,
                        });
                        self.overlay = Some(Overlay::RenameLoadout);
                        return None;
                    }
                    _ => None,
                };
                if let Some(action) = action {
                    self.perform(action);
                    return None;
                }
            }
        }
        match key.code {
            KeyCode::Char('L') => {
                if crate::loadouts::pinned(&self.game).is_empty() {
                    self.message("Pin a loadout to add a global shortcut.");
                } else {
                    self.overlay = Some(Overlay::PinnedLoadouts { selected: 0 });
                }
            }

            KeyCode::Char('q') => return Some(Request::Quit),
            KeyCode::Char('s') => return Some(Request::Save),
            KeyCode::Char('R') => {
                self.overlay = Some(Overlay::ConfirmReset(ResetMode::Normal));
            }
            KeyCode::Char('z') if self.game.undo.is_available() => self.perform(Action::Undo),
            KeyCode::Char('a') if self.preferences.panels[slot] == Page::Challenges => {
                if self.game.items.challenges.iter().any(|state| state.pending) {
                    self.overlay = Some(Overlay::ConfirmReset(ResetMode::Challenges));
                } else {
                    self.message("Select at least one challenge before starting.");
                }
            }
            KeyCode::Char('g') => self.perform(Action::Gather),
            KeyCode::Char('r') => self.perform(Action::Refine),
            KeyCode::Char('o') => self.perform(Action::Observe),
            KeyCode::Char('p') => self.perform(Action::TogglePause),
            KeyCode::Char('?') => self.overlay = Some(Overlay::Help),
            KeyCode::Char('i') => self.overlay = Some(Overlay::Details),
            KeyCode::Char('x') => self.batch = if self.batch == 1 { 10 } else { 1 },
            KeyCode::Char('b') | KeyCode::Char('B') => {
                let target = match self.selected_entry().and_then(|entry| entry.action) {
                    Some(Action::Build(id)) => Some(QueueTarget::Building(id)),
                    Some(Action::LaunchMission(id)) => {
                        Some(QueueTarget::Purchase(Purchase::Mission(id)))
                    }
                    Some(Action::BuildSpace { building, .. }) => {
                        Some(QueueTarget::Purchase(Purchase::Space(building)))
                    }
                    Some(Action::BuildTime { upgrade, .. }) => {
                        Some(QueueTarget::Purchase(upgrade.purchase()))
                    }
                    Some(Action::BuildEmbassy { nation, .. }) => Some(QueueTarget::Embassy(nation)),
                    Some(Action::Research(id)) => Some(QueueTarget::Research(id)),
                    Some(Action::Purchase(id)) => Some(QueueTarget::Purchase(id)),
                    Some(Action::BuyReligious { upgrade, .. }) => {
                        Some(QueueTarget::Purchase(upgrade.purchase()))
                    }
                    Some(Action::Enqueue { target, .. }) => Some(target),
                    _ => None,
                };
                if let Some(target) = target {
                    let amount = if key.code == KeyCode::Char('B') {
                        QueueAmount::Fill
                    } else {
                        QueueAmount::Count(self.batch)
                    };
                    self.perform(Action::Enqueue { target, amount });
                }
            }
            KeyCode::Char('<') | KeyCode::Char('>')
                if self.preferences.panels[slot] == Page::Queue =>
            {
                let index = self.selected[slot];
                let next = if key.code == KeyCode::Char('<') {
                    index.checked_sub(1)
                } else {
                    index.checked_add(1)
                };
                if let Some(next) = next.filter(|&next| next < self.game.queue.entries.len()) {
                    let direction = if next < index {
                        QueueDirection::Earlier
                    } else {
                        QueueDirection::Later
                    };
                    self.perform(Action::MoveQueued { index, direction });
                    self.selected[slot] = next;
                }
            }
            KeyCode::Tab | KeyCode::BackTab => {
                let direction = if key.code == KeyCode::BackTab { 2 } else { 1 };
                let mut candidate = slot;
                for _ in 0..3 {
                    candidate = (candidate + direction) % 3;
                    if self.preferences.panels[candidate].available(&self.game) {
                        self.preferences.focus = candidate;
                        break;
                    }
                }
            }
            KeyCode::Char('[') | KeyCode::Char(']') => {
                let page = self.preferences.panels[slot];
                let current = Page::ALL
                    .iter()
                    .position(|candidate| *candidate == page)
                    .unwrap();
                let direction = if key.code == KeyCode::Char('[') {
                    Page::ALL.len() - 1
                } else {
                    1
                };
                let mut candidate = current;
                for _ in 0..Page::ALL.len() {
                    candidate = (candidate + direction) % Page::ALL.len();
                    if Page::ALL[candidate].available(&self.game) {
                        self.preferences.panels[slot] = Page::ALL[candidate];
                        self.selected[slot] = 0;
                        break;
                    }
                }
            }
            KeyCode::PageDown | KeyCode::PageUp
                if self.preferences.panels[slot] == Page::Census =>
            {
                let last = self.game.village.kittens.len().saturating_sub(1) / 10;
                self.census_page = if key.code == KeyCode::PageDown {
                    (self.census_page + 1).min(last)
                } else {
                    self.census_page.saturating_sub(1).min(last)
                };
                self.selected[slot] = 0;
            }
            KeyCode::Up | KeyCode::Char('k') => {
                self.selected[slot] = self.selected[slot].saturating_sub(1)
            }
            KeyCode::Down | KeyCode::Char('j') => {
                let length = self.entries(self.preferences.panels[slot]).len();
                self.selected[slot] = (self.selected[slot] + 1).min(length.saturating_sub(1));
            }
            KeyCode::Enter | KeyCode::Char('+') => {
                if self.preferences.panels[slot] == Page::Settings
                    && let Some(tool) = crate::settings::tool(self.selected[slot])
                {
                    self.web_scroll = 0;
                    self.web_error = None;
                    self.web_transfer = Some(match tool {
                        crate::settings::Tool::ImportWeb => {
                            crate::web_save::Transfer::ImportPath(String::new())
                        }
                        crate::settings::Tool::ExportWeb => {
                            crate::web_save::Transfer::ExportPath(String::new())
                        }
                    });
                    self.overlay = Some(Overlay::WebSave);
                    return None;
                }
                if let Some(action) = self.selected_entry().and_then(|entry| entry.action) {
                    self.perform(action);
                }
            }
            KeyCode::Char('v') | KeyCode::Char('f') | KeyCode::Char('l')
                if self.preferences.panels[slot] == Page::Census =>
            {
                if let Some(Action::MakeLeader(id)) =
                    self.selected_entry().and_then(|entry| entry.action)
                {
                    let action = match key.code {
                        KeyCode::Char('v') => Action::Promote(id),
                        KeyCode::Char('f') => Action::Favorite(id),
                        _ => Action::RemoveLeader,
                    };
                    self.perform(action);
                }
            }
            KeyCode::Char('t') => match self.selected_entry().and_then(|entry| entry.action) {
                Some(Action::Build(building)) => self.perform(Action::Toggle(building)),
                Some(Action::BuildSpace { building, .. }) => {
                    self.perform(Action::ToggleSpaceBuilding(building))
                }
                Some(Action::BuildTime { upgrade, .. }) => {
                    self.perform(Action::ToggleTimeUpgrade(upgrade))
                }
                _ => {}
            },
            KeyCode::Char('f') if self.preferences.panels[slot] == Page::Trade => {
                let race = match self.selected_entry().and_then(|entry| entry.action) {
                    Some(Action::Trade { race, .. }) => Some(race),
                    Some(Action::BuildEmbassy { nation, .. }) => Some(nation.race()),
                    Some(Action::FeedElders(_)) => Some(Race::Leviathans),
                    _ => None,
                };
                if let Some(race) = race {
                    self.perform(Action::PinTradePartner(race));
                }
            }
            KeyCode::Char('u') | KeyCode::Char('d') | KeyCode::Char('A') | KeyCode::Char('D') => {
                match self.selected_entry().and_then(|entry| entry.action) {
                    Some(Action::BuildSpace { building, .. }) => {
                        let action = match key.code {
                            KeyCode::Char('A') => Action::BuildSpace {
                                building,
                                amount: BuildAmount::All,
                            },
                            KeyCode::Char('D') => Action::SellSpace {
                                building,
                                amount: SaleAmount::All,
                            },
                            _ => Action::ChangeSpaceActive {
                                building,
                                delta: if key.code == KeyCode::Char('u') {
                                    1
                                } else {
                                    -1
                                },
                            },
                        };
                        self.perform(action);
                    }
                    Some(Action::BuildTime { upgrade, .. }) => match key.code {
                        KeyCode::Char('A') => self.perform(Action::BuildTime {
                            upgrade,
                            amount: BuildAmount::All,
                        }),
                        KeyCode::Char('u') | KeyCode::Char('d') => {
                            self.perform(Action::ChangeTimeActive {
                                upgrade,
                                delta: if key.code == KeyCode::Char('u') {
                                    1
                                } else {
                                    -1
                                },
                            })
                        }
                        _ => {}
                    },
                    Some(Action::FixCryochambers(_)) if key.code == KeyCode::Char('A') => {
                        self.perform(Action::FixCryochambers(BuildAmount::All))
                    }
                    _ => {}
                }
                if let Some(Action::BuyReligious { upgrade, .. }) =
                    self.selected_entry().and_then(|entry| entry.action)
                {
                    if key.code == KeyCode::Char('A') {
                        self.perform(Action::BuyReligious {
                            upgrade,
                            amount: BuildAmount::All,
                        });
                    } else if key.code == KeyCode::Char('D')
                        && let kitten_core::ReligiousUpgrade::Sun(upgrade) = upgrade
                    {
                        self.perform(Action::SellReligious {
                            upgrade,
                            amount: SaleAmount::All,
                        });
                    }
                }
                if let Some(Action::Build(building)) =
                    self.selected_entry().and_then(|entry| entry.action)
                {
                    let action = match key.code {
                        KeyCode::Char('A') => Action::BuildBatch {
                            building,
                            amount: BuildAmount::All,
                        },
                        KeyCode::Char('D') => Action::SellBatch {
                            building,
                            amount: SaleAmount::All,
                        },
                        _ => Action::SetStage {
                            building,
                            stage: if key.code == KeyCode::Char('u') {
                                BuildingStage::Upgraded
                            } else {
                                BuildingStage::Base
                            },
                        },
                    };
                    self.perform(action);
                }
            }
            KeyCode::Char('1') | KeyCode::Char('5') | KeyCode::Char('0') | KeyCode::Char('*') => {
                if let Some(Action::Craft(craft, _)) =
                    self.selected_entry().and_then(|entry| entry.action)
                {
                    let amount = match key.code {
                        KeyCode::Char('1') => CraftAmount::Small,
                        KeyCode::Char('5') => CraftAmount::Medium,
                        KeyCode::Char('0') => CraftAmount::Large,
                        _ => CraftAmount::All,
                    };
                    self.perform(Action::CraftBatch { craft, amount });
                }
            }
            KeyCode::Char('a') => {
                if let Some(Action::BuildTime {
                    upgrade: kitten_core::time::TimeUpgrade::Chronoforge(id),
                    ..
                }) = self.selected_entry().and_then(|entry| entry.action)
                {
                    self.perform(Action::AutomateTimeUpgrade(id));
                }
                if let Some(Action::Build(building)) =
                    self.selected_entry().and_then(|entry| entry.action)
                {
                    self.perform(Action::Automate(building));
                }
                if let Some(Action::Craft(craft, _)) =
                    self.selected_entry().and_then(|entry| entry.action)
                {
                    self.perform(Action::AssignEngineer(craft));
                }
            }
            KeyCode::Delete => {
                if let Some(Action::BuildSpace { building, .. }) =
                    self.selected_entry().and_then(|entry| entry.action)
                {
                    self.perform(Action::SellSpace {
                        building,
                        amount: SaleAmount::Count(1),
                    });
                }
                if let Some(Action::BuyReligious {
                    upgrade: kitten_core::ReligiousUpgrade::Sun(upgrade),
                    ..
                }) = self.selected_entry().and_then(|entry| entry.action)
                {
                    self.perform(Action::SellReligious {
                        upgrade,
                        amount: SaleAmount::Count(self.batch),
                    });
                }
                if let Some(Action::RemoveQueued { index, .. }) =
                    self.selected_entry().and_then(|entry| entry.action)
                {
                    let count = self.game.queue.entries[index].count.get();
                    self.perform(Action::RemoveQueued { index, count });
                }
                if let Some(Action::Build(building)) =
                    self.selected_entry().and_then(|entry| entry.action)
                {
                    self.perform(Action::Sell(building));
                }
            }
            KeyCode::Char('-') => match self.selected_entry().and_then(|entry| entry.action) {
                Some(Action::Assign(job)) => self.perform(Action::Unassign(job)),
                Some(Action::MakeLeader(id)) => self.perform(Action::UnassignKitten(id)),
                Some(Action::Craft(craft, _)) => self.perform(Action::UnassignEngineer(craft)),
                Some(Action::RemoveQueued { index, count }) => {
                    self.perform(Action::RemoveQueued { index, count })
                }
                _ => {}
            },
            _ => {}
        }
        None
    }
}

pub fn number(value: f64) -> String {
    if value.abs() >= 1_000_000.0 {
        format!("{value:.2e}")
    } else if value.fract() == 0.0 {
        format!("{value:.0}")
    } else if value.abs() > 0.0 && value.abs() < 0.01 {
        format!("{value:.4}")
    } else {
        format!("{value:.2}")
    }
}

pub fn prices_text(prices: &[Price]) -> String {
    prices
        .iter()
        .map(|price| {
            format!(
                "{} {}",
                number(price.amount),
                price.resource.label().to_lowercase()
            )
        })
        .collect::<Vec<_>>()
        .join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn new_app(game: Game, preferences: Preferences) -> App {
        let mut app = App::new(game, preferences);
        app.clock = None;
        app
    }
    #[test]
    fn bonfire_active_controls_cover_one_twenty_five_all_and_on_off_only_buildings() {
        let building = Building::Smelter;
        let mut game = Game::default();
        game.buildings[building].unlocked = true;
        game.buildings[building].count = 60;
        game.buildings[building].active = 10;
        let mut app = new_app(game, Preferences::default());
        app.selected[0] = app
            .entries(Page::Bonfire)
            .iter()
            .position(|entry| matches!(entry.action,Some(Action::Build(id)) if id==building))
            .unwrap();
        let key = |code| KeyEvent::new(code, KeyModifiers::NONE);
        app.key(key(KeyCode::Char('e')));
        assert!(matches!(
            app.overlay,
            Some(Overlay::BuildingActivation { .. })
        ));
        for (code, expected) in [
            ('u', 11),
            ('U', 36),
            ('d', 35),
            ('D', 10),
            ('+', 60),
            ('-', 0),
        ] {
            app.key(key(KeyCode::Char(code)));
            assert_eq!(app.game.active(building), expected);
        }
        app.key(key(KeyCode::Esc));
        app.key(KeyEvent::new(KeyCode::Char('u'), KeyModifiers::CONTROL));
        assert_eq!(app.game.active(building), 1);
        app.key(key(KeyCode::Char('d')));
        assert_eq!(app.game.active(building), 1);
        app.game.buildings[building].count = 0;
        app.game.buildings[building].active = 0;
        app.key(key(KeyCode::Char('e')));
        assert!(matches!(
            app.overlay,
            Some(Overlay::BuildingActivation { .. })
        ));
        app.key(key(KeyCode::Enter));
        assert_eq!(app.game.active(building), 0);
        app.key(key(KeyCode::Esc));
        let building = Building::Steamworks;
        app.game.buildings[building].unlocked = true;
        app.game.buildings[building].count = 1;
        app.game.buildings[building].active = 1;
        assert!(!app.game.building_togglable(building));
        assert!(app.game.building_on_off_togglable(building));
        app.selected[0] = app
            .entries(Page::Bonfire)
            .iter()
            .position(|entry| matches!(entry.action,Some(Action::Build(id)) if id==building))
            .unwrap();
        app.key(key(KeyCode::Char('e')));
        assert!(app.overlay.is_none());
        app.key(key(KeyCode::Char('t')));
        assert_eq!(app.game.active(building), 0);
    }
    #[test]
    fn eldermass_gift_visibility_and_confirmation_follow_the_supplied_date() {
        use chrono::TimeZone;
        use kitten_core::eldermass::EldermassDate as Date;
        let mut game = Game {
            paused: true,
            ..Game::default()
        };
        game.resources[Resource::Zebras].unlocked = true;
        game.resources[Resource::Zebras].amount = 1.0;
        game.resources[Resource::ElderBox].amount = 1.0;
        game.settings.skip_confirmations = true;
        let mut app = new_app(game, Preferences::default());
        app.set_local_date(Date::new(12, 20).unwrap());
        assert!(
            !app.entries(Page::Village)
                .iter()
                .any(|entry| matches!(entry.action, Some(Action::RedeemGift(_))))
        );
        let date = Date::new(1, 1).unwrap();
        app.set_local_date(date);
        assert!(
            app.entries(Page::Village)
                .iter()
                .any(|entry| matches!(entry.action, Some(Action::RedeemGift(_))))
        );
        app.perform(Action::RedeemGift(date));
        assert_eq!(app.overlay, Some(Overlay::ConfirmRedeemGift(date)));
        app.key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
        assert_eq!(app.game.amount(Resource::ElderBox), 1.0);
        app.perform(Action::RedeemGift(date));
        app.key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert_eq!(app.game.amount(Resource::ElderBox), 0.0);
        assert_eq!(app.game.amount(Resource::WrappingPaper), 1.0);
        let instant = chrono::Utc
            .with_ymd_and_hms(2026, 12, 20, 12, 0, 0)
            .single()
            .unwrap()
            .timestamp_millis() as u64;
        app.tick_at(instant, &mut || 0.5);
        assert_eq!(app.game.amount(Resource::ElderBox), 0.0);
    }
    #[test]
    fn sticky_village_visibility_and_clear_jobs_follow_native_panel_queries() {
        let mut game = Game::default();
        game.unlocked_tabs
            .insert(kitten_core::content::Tab::Village);
        assert!(Page::Village.available(&game));
        let mut app = new_app(game, Preferences::default());
        assert!(
            !app.entries(Page::Village)
                .iter()
                .any(|entry| matches!(entry.action, Some(Action::ClearJobs)))
        );
        app.game.iron_will = false;
        assert!(
            app.entries(Page::Village)
                .iter()
                .any(|entry| matches!(entry.action, Some(Action::ClearJobs)))
        );
    }
    #[test]
    fn loadout_keys_manage_assignments_and_keep_pinned_shortcuts_available() {
        use kitten_core::{Kitten, KittenId, settings::GameplaySetting};
        let mut game = Game {
            iron_will: false,
            ..Game::default()
        };
        game.resources[Resource::Kittens].unlocked = true;
        game.items.perks.researched.insert(Perk::Engeneering);
        game.village.unlocked_jobs.insert(Job::Woodcutter);
        game.village.kittens = (0..3)
            .map(|id| {
                let mut kitten = Kitten::from_seed(KittenId(id), id as u32);
                kitten.job = Some(Job::Woodcutter);
                kitten
            })
            .collect();
        game.village.next_kitten_id = 3;
        let mut app = new_app(
            game,
            Preferences {
                panels: [Page::Loadouts, Page::Bonfire, Page::Queue],
                focus: 0,
            },
        );
        let key = |code| KeyEvent::new(code, KeyModifiers::NONE);
        app.key(key(KeyCode::Enter));
        assert_eq!(app.game.village.loadouts.entries.len(), 1);
        app.selected[0] = app
            .entries(Page::Loadouts)
            .iter()
            .position(|entry| matches!(entry.action, Some(Action::ApplyLoadout(0))))
            .unwrap();
        app.game.village.loadouts.entries[0].title =
            kitten_core::loadouts::LoadoutTitle::from_units(vec![0xd800; 30]);
        app.key(key(KeyCode::Char('n')));
        app.key(key(KeyCode::Enter));
        assert_eq!(
            app.game.village.loadouts.entries[0].title.units(),
            &[0xd800; 25]
        );
        app.key(key(KeyCode::Char('f')));
        assert!(app.game.village.loadouts.entries[0].pinned);
        app.key(key(KeyCode::Char('n')));
        app.key(KeyEvent::new(KeyCode::Char('u'), KeyModifiers::CONTROL));
        for c in "Wood team".chars() {
            app.key(key(KeyCode::Char(c)));
        }
        app.key(key(KeyCode::Enter));
        assert_eq!(
            app.game.village.loadouts.entries[0].title.display_lossy(),
            "Wood team"
        );
        app.game.village.kittens[0].job = None;
        app.key(key(KeyCode::Char('u')));
        assert_eq!(
            app.game.village.loadouts.entries[0]
                .jobs
                .iter()
                .find(|row| row.job == Job::Woodcutter)
                .unwrap()
                .weight,
            2
        );
        app.game.resources[Resource::Wood].rate = 123.0;
        app.perform(Action::ClearJobs);
        assert_eq!(app.overlay, Some(Overlay::ConfirmClearJobs));
        app.key(key(KeyCode::Esc));
        assert_eq!(app.game.free_kittens(), 1);
        app.perform(Action::ClearJobs);
        app.key(key(KeyCode::Enter));
        assert_eq!(app.game.free_kittens(), 3);
        assert_eq!(app.game.resources[Resource::Wood].rate, 123.0);
        app.key(key(KeyCode::Enter));
        assert_eq!(app.game.free_kittens(), 0);
        app.game.items.perks.researched.remove(Perk::Engeneering);
        assert!(!Page::Loadouts.available(&app.game));
        app.key(key(KeyCode::Char('L')));
        assert_eq!(app.overlay, Some(Overlay::PinnedLoadouts { selected: 0 }));
        app.key(key(KeyCode::Enter));
        assert_eq!(app.game.village.loadouts.selected, Some(0));
        app.game.items.perks.researched.insert(Perk::Engeneering);
        app.key(key(KeyCode::Delete));
        assert_eq!(app.overlay, Some(Overlay::ConfirmDeleteLoadout(0)));
        app.key(key(KeyCode::Esc));
        assert_eq!(app.game.village.loadouts.entries.len(), 1);
        app.perform(Action::SetSetting {
            setting: GameplaySetting::SkipConfirmations,
            enabled: true,
        });
        app.key(key(KeyCode::Delete));
        assert!(app.game.village.loadouts.entries.is_empty());
        app.perform(Action::CreateLoadout);
        app.key(key(KeyCode::Char('D')));
        assert_eq!(app.overlay, Some(Overlay::ConfirmDeleteAllLoadouts));
        app.key(key(KeyCode::Esc));
        assert_eq!(app.game.village.loadouts.entries.len(), 1);
        app.key(key(KeyCode::Char('D')));
        app.key(key(KeyCode::Enter));
        assert!(app.game.village.loadouts.entries.is_empty());
    }
    #[test]
    fn settings_web_paths_are_input_and_preview_requires_explicit_confirmation() {
        use crate::web_save::Transfer;
        let mut app = new_app(
            Game::default(),
            Preferences {
                panels: [Page::Settings, Page::Bonfire, Page::Queue],
                focus: 0,
            },
        );
        let before = app.game.clone();
        let key = |code| KeyEvent::new(code, KeyModifiers::NONE);
        app.selected[0] = 4;
        app.key(key(KeyCode::Enter));
        for c in "a path/web.txt".chars() {
            app.key(key(KeyCode::Char(c)));
        }
        assert!(
            matches!(app.key(key(KeyCode::Enter)),Some(Request::PreviewWebImport(path)) if path==Path::new("a path/web.txt"))
        );
        assert_eq!(app.game, before);
        let export = kitten_core::interop::export_web_save(&Game::default(), 1000).unwrap();
        let import = kitten_core::interop::import_web_save(&export.data, 1000).unwrap();
        app.web_transfer = Some(Transfer::Preview(Box::new(crate::web_save::Preview {
            source: export.data.clone(),
            import: import.clone(),
        })));
        app.key(key(KeyCode::Char('R')));
        assert_eq!(app.overlay, Some(Overlay::WebSave));
        assert_eq!(app.game, before);
        app.key(key(KeyCode::PageDown));
        assert_eq!(app.web_scroll, 8);
        app.key(key(KeyCode::Esc));
        assert!(app.web_transfer.is_none());
        app.web_transfer = Some(Transfer::Preview(Box::new(crate::web_save::Preview {
            source: export.data,
            import,
        })));
        app.overlay = Some(Overlay::WebSave);
        assert!(matches!(
            app.key(key(KeyCode::Enter)),
            Some(Request::CommitWebImport)
        ));
        assert_eq!(app.game, before);
    }

    #[test]
    fn explicit_clock_timestamps_pause_and_failure_preserves_the_run() {
        let mut app = new_app(Game::default(), Preferences::default());
        app.clock = Some(|| Ok(90_000));
        app.perform(Action::TogglePause);
        assert!(app.game.paused);
        assert_eq!(app.game.time.pause_started_ms, Some(90_000));
        let before = app.game.clone();
        app.clock = Some(|| Err(io::Error::other("clock unavailable")));
        app.perform(Action::Gather);
        assert_eq!(app.game, before);
        assert!(app.log.back().unwrap().contains("Clock error"));
        app.tick_at(90_200, &mut || 0.5);
        assert!(app.game.paused);
    }

    #[test]
    fn undo_shortcut_and_typed_settings_preserve_protected_confirmations() {
        use kitten_core::settings::GameplaySetting as S;
        let mut app = new_app(Game::default(), Preferences::default());
        app.game.resources[Resource::Catnip].amount = 100.0;
        app.perform(Action::Refine);
        assert!(app.game.undo.is_available());
        app.key(KeyEvent::new(KeyCode::Char('z'), KeyModifiers::NONE));
        assert_eq!(app.game.amount(Resource::Catnip), 100.0);
        assert!(!app.game.undo.is_available());
        assert_eq!(app.entries(Page::Settings).len(), 6);
        app.perform(Action::SetSetting {
            setting: S::RedshiftGflops,
            enabled: true,
        });
        assert!(app.game.setting(S::RedshiftGflops));
        assert!(!app.game.setting(S::Redshift));
        app.perform(Action::SetSetting {
            setting: S::SkipConfirmations,
            enabled: true,
        });
        app.game.buildings[Building::Field].unlocked = true;
        app.perform(Action::BuildBatch {
            building: Building::Field,
            amount: BuildAmount::All,
        });
        assert!(app.overlay.is_none());
        assert!(app.game.count(Building::Field) > 0);
        app.game.resources[Resource::Paragon].amount = 1.0;
        app.perform(Action::BurnParagon);
        assert!(matches!(app.overlay, Some(Overlay::ConfirmBurnParagon(_))));
        app.overlay = None;
        app.key(KeyEvent::new(KeyCode::Char('R'), KeyModifiers::NONE));
        assert_eq!(app.overlay, Some(Overlay::ConfirmReset(ResetMode::Normal)));
    }

    #[test]
    fn market_crash_cancellation_and_skip_option_follow_the_source() {
        use kitten_core::{market::BlackcoinPriceMode, settings::GameplaySetting};
        let mut app = new_app(Game::default(), Preferences::default());
        app.game.research.researched.insert(Tech::Blackchain);
        app.game.research.researched.insert(Tech::Antimatter);
        app.game
            .items
            .upgrades
            .researched
            .insert(Upgrade::InvisibleBlackHand);
        app.game.market.mode = BlackcoinPriceMode::Simulated;
        app.game.calendar.crypto_price = 600.0;
        app.game.resources[Resource::TimeCrystal].amount = 10_000.0;
        assert!(
            app.entries(Page::Trade)
                .iter()
                .any(|entry| matches!(entry.action, Some(Action::CrashBlackcoin)))
        );
        app.perform(Action::CrashBlackcoin);
        assert_eq!(app.overlay, Some(Overlay::ConfirmBlackcoinCrash));
        app.key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
        assert_eq!(app.game.amount(Resource::TimeCrystal), 10_000.0);
        app.perform(Action::SetSetting {
            setting: GameplaySetting::SkipConfirmations,
            enabled: true,
        });
        app.perform(Action::CrashBlackcoin);
        assert!(app.overlay.is_none());
        assert!(app.game.amount(Resource::TimeCrystal) < 10_000.0);
        assert!(app.game.calendar.crypto_price < 600.0);
    }

    #[test]
    fn manual_shatter_delivers_queued_space_housing_without_applying_the_ui_batch() {
        use kitten_core::queue::QueueSource;
        let mut game = Game::default();
        for tech in [Tech::Calendar, Tech::Archery, Tech::Rocketry] {
            game.research.researched.insert(tech);
        }
        game.items.upgrades.researched.insert(Upgrade::Chronoforge);
        game.resources[Resource::TimeCrystal].unlocked = true;
        game.resources[Resource::TimeCrystal].amount = 1e8;
        let building = SpaceBuilding::SpaceStation;
        let planet = building.planet();
        game.items.planets[planet as usize].unlocked = true;
        game.items.planets[planet as usize].reached = true;
        game.items.space[building as usize].unlocked = true;
        for price in game.space_building_prices(building) {
            game.resources[price.resource].amount = 1e8;
        }
        game.queue.sources.insert(QueueSource::Space);
        game.execute(
            Action::Enqueue {
                target: QueueTarget::Purchase(Purchase::Space(building)),
                amount: QueueAmount::Count(1),
            },
            &mut || 0.5,
        )
        .unwrap();
        let mut app = new_app(game, Preferences::default());
        app.batch = 10;
        app.perform(Action::ShatterTimeCrystals(1));
        assert_eq!(app.game.calendar.year, 1);
        assert_eq!(
            app.overlay,
            Some(Overlay::ConfirmQueuedHousing(HousingTarget::Space(
                building
            )))
        );
        assert_eq!(app.game.item_count(building), 0);
        app.key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert_eq!(app.game.item_count(building), 1);
        assert_eq!(app.game.queue.entries.len(), 1);
    }

    #[test]
    fn shatter_rows_use_the_original_quantity_links_and_execute_without_extra_confirmation() {
        use kitten_core::content::{ChronoforgeUpgrade as C, Effect};
        let mut game = Game::default();
        game.research.researched.insert(Tech::Calendar);
        game.items.upgrades.researched.insert(Upgrade::Chronoforge);
        game.items
            .upgrades
            .researched
            .insert(Upgrade::TachyonModerator);
        game.resources[Resource::TimeCrystal].unlocked = true;
        game.resources[Resource::TimeCrystal].amount = 1e8;
        game.effects.insert(Effect::ShatterYearBoost, 25.0);
        game.items.chronoforge[C::BlastFurnace as usize].heat = 350.0;
        let mut app = new_app(
            game,
            Preferences {
                panels: [Page::Time, Page::Bonfire, Page::Village],
                focus: 0,
            },
        );
        let rows = app.entries(Page::Time);
        let tc: Vec<_> = rows
            .iter()
            .filter_map(|row| match row.action {
                Some(Action::ShatterTimeCrystals(n)) => Some(n),
                _ => None,
            })
            .collect();
        let heat: Vec<_> = rows
            .iter()
            .filter_map(|row| match row.action {
                Some(Action::ShatterUsingHeat(n)) => Some(n),
                _ => None,
            })
            .collect();
        assert_eq!(tc, vec![1, 5, 45, 500, 25]);
        assert_eq!(heat, vec![1, 3, 25]);
        app.perform(Action::ShatterUsingHeat(1));
        assert!(app.overlay.is_none());
        assert_eq!(app.game.calendar.year, 1);
        assert_eq!(
            app.game.items.chronoforge[C::BlastFurnace as usize].heat,
            250.0
        );
    }

    #[test]
    fn space_rows_follow_travel_state_and_confirm_housing_and_bulk_sales() {
        use kitten_core::content::{Mission, Planet};
        let mut game = Game::default();
        assert!(!Page::Space.available(&game));
        game.research.researched.insert(Tech::Rocketry);
        game.research.researched.insert(Tech::Archery);
        game.items.missions.unlocked.insert(Mission::MoonMission);
        game.items.planets[Planet::Moon as usize].unlocked = true;
        game.items.planets[Planet::Moon as usize].route_days = 50.0;
        game.items.space[SpaceBuilding::MoonOutpost as usize].unlocked = true;
        let mut app = new_app(
            game,
            Preferences {
                panels: [Page::Space, Page::Bonfire, Page::Time],
                focus: 0,
            },
        );
        assert!(Page::Space.available(&app.game));
        let rows = app.entries(Page::Space);
        assert!(rows.iter().any(|row| row.label.contains("ETA")));
        assert!(!rows.iter().any(|row| matches!(
            row.action,
            Some(Action::BuildSpace {
                building: SpaceBuilding::MoonOutpost,
                ..
            })
        )));
        let station = SpaceBuilding::SpaceStation;
        let planet = station.planet();
        app.game.items.planets[planet as usize].unlocked = true;
        app.game.items.planets[planet as usize].reached = true;
        app.game.items.space[station as usize].unlocked = true;
        for price in app.game.space_building_prices(station) {
            app.game.resources[price.resource].amount = 1e8;
        }
        app.selected[0] = app
            .entries(Page::Space)
            .iter()
            .position(|row| {
                matches!(
                    row.action,
                    Some(Action::BuildSpace {
                        building: SpaceBuilding::SpaceStation,
                        ..
                    })
                )
            })
            .unwrap();
        let key = |code| KeyEvent::new(code, KeyModifiers::NONE);
        app.key(key(KeyCode::Enter));
        assert_eq!(app.overlay, Some(Overlay::ConfirmSpaceHousing(station)));
        app.key(key(KeyCode::Esc));
        assert_eq!(app.game.item_count(station), 0);
        assert!(app.game.iron_will);
        app.key(key(KeyCode::Char('A')));
        assert_eq!(app.overlay, Some(Overlay::ConfirmSpaceAll(station)));
        app.key(key(KeyCode::Enter));
        assert_eq!(app.game.item_count(station), 1);
        assert!(!app.game.iron_will);
        app.key(key(KeyCode::Char('D')));
        assert_eq!(app.overlay, Some(Overlay::ConfirmSpaceSale(station)));
        app.key(key(KeyCode::Esc));
        assert_eq!(app.game.item_count(station), 1);
        app.key(key(KeyCode::Char('D')));
        app.key(key(KeyCode::Enter));
        assert_eq!(app.game.item_count(station), 0);
    }

    #[test]
    fn time_rows_confirm_cryo_preservation_and_expose_automation_and_active_counts() {
        use kitten_core::{TimeUpgrade, TimeUpgradeBehavior, content::ChronoforgeUpgrade as C};
        let mut game = Game::default();
        assert!(!Page::Time.available(&game));
        for tech in [Tech::Calendar, Tech::Archery, Tech::VoidSpace] {
            game.research.researched.insert(tech);
        }
        game.items.upgrades.researched.insert(Upgrade::Chronoforge);
        game.buildings[Building::Chronosphere].count = 2;
        game.buildings[Building::Chronosphere].active = 2;
        game.items.void_space[VoidUpgrade::Cryochambers as usize].unlocked = true;
        VoidUpgrade::Cryochambers.recalculate(&mut game);
        let cryo = TimeUpgrade::VoidSpace(VoidUpgrade::Cryochambers);
        for price in game.time_upgrade_prices(cryo) {
            game.resources[price.resource].amount = 1e8;
        }
        let mut app = new_app(
            game,
            Preferences {
                panels: [Page::Time, Page::Bonfire, Page::Village],
                focus: 0,
            },
        );
        app.selected[0] = app
            .entries(Page::Time)
            .iter()
            .position(
                |row| matches!(row.action,Some(Action::BuildTime{upgrade,..}) if upgrade==cryo),
            )
            .unwrap();
        let key = |code| KeyEvent::new(code, KeyModifiers::NONE);
        app.key(key(KeyCode::Char('A')));
        assert_eq!(app.overlay, Some(Overlay::ConfirmTimeAll(cryo)));
        app.key(key(KeyCode::Esc));
        assert_eq!(app.game.item_count(cryo.purchase()), 0);
        assert!(app.game.iron_will);
        app.key(key(KeyCode::Char('A')));
        app.key(key(KeyCode::Enter));
        assert_eq!(app.game.item_count(cryo.purchase()), 1);
        assert!(!app.game.iron_will);
        let boiler = TimeUpgrade::Chronoforge(C::TimeBoiler);
        app.game.items.chronoforge[C::TimeBoiler as usize].unlocked = true;
        app.game.items.chronoforge[C::TimeBoiler as usize].count = 2;
        app.game.items.chronoforge[C::TimeBoiler as usize].active = 2;
        app.selected[0] = app
            .entries(Page::Time)
            .iter()
            .position(
                |row| matches!(row.action,Some(Action::BuildTime{upgrade,..}) if upgrade==boiler),
            )
            .unwrap();
        app.key(key(KeyCode::Char('d')));
        assert_eq!(app.game.item_on(boiler.purchase()), 1);
        app.key(key(KeyCode::Char('t')));
        assert_eq!(app.game.item_on(boiler.purchase()), 0);
        app.game.items.chronoforge[C::ControlledDelay as usize].unlocked = true;
        app.game.items.chronoforge[C::ControlledDelay as usize].automation = Some(false);
        app.selected[0] = app
            .entries(Page::Time)
            .iter()
            .position(|row| {
                matches!(
                    row.action,
                    Some(Action::BuildTime {
                        upgrade: TimeUpgrade::Chronoforge(C::ControlledDelay),
                        ..
                    })
                )
            })
            .unwrap();
        app.key(key(KeyCode::Char('a')));
        assert_eq!(
            app.game.items.chronoforge[C::ControlledDelay as usize].automation,
            Some(true)
        );
    }

    #[test]
    fn resetting_requires_confirmation_and_returns_a_request_without_replacing_progress() {
        let mut app = new_app(Game::default(), Preferences::default());
        app.game.resources[Resource::Catnip].amount = 123.0;
        let before = app.game.clone();
        let key = |code| KeyEvent::new(code, KeyModifiers::NONE);
        assert!(app.key(key(KeyCode::Char('R'))).is_none());
        assert_eq!(app.overlay, Some(Overlay::ConfirmReset(ResetMode::Normal)));
        assert!(app.key(key(KeyCode::Char('R'))).is_none());
        assert!(app.key(key(KeyCode::Char('g'))).is_none());
        assert_eq!(app.game, before);
        assert!(app.key(key(KeyCode::Char('s'))) == Some(Request::Save));
        assert_eq!(app.overlay, Some(Overlay::ConfirmReset(ResetMode::Normal)));
        app.key(key(KeyCode::Esc));
        assert!(app.overlay.is_none());
        assert_eq!(app.game, before);
        app.key(key(KeyCode::Char('R')));
        assert!(app.key(key(KeyCode::Enter)) == Some(Request::Reset(ResetMode::Normal)));
        assert!(app.overlay.is_none());
        assert_eq!(app.game, before);
    }

    #[test]
    fn challenge_selection_and_iron_will_use_distinct_reset_confirmations() {
        let mut game = Game::default();
        assert!(!Page::Challenges.available(&game));
        game.items.perks.researched.insert(Perk::AdjustmentBureau);
        assert!(Page::Challenges.available(&game));
        let mut app = new_app(
            game,
            Preferences {
                panels: [Page::Challenges, Page::Bonfire, Page::Village],
                focus: 0,
            },
        );
        let key = |code| KeyEvent::new(code, KeyModifiers::NONE);
        app.key(key(KeyCode::Char('a')));
        assert!(app.overlay.is_none());
        assert!(app.log.back().unwrap().contains("Select at least one"));
        app.selected[0] = app
            .entries(Page::Challenges)
            .iter()
            .position(|entry| {
                matches!(
                    entry.action,
                    Some(Action::ToggleChallenge(Challenge::Anarchy))
                )
            })
            .unwrap();
        app.key(key(KeyCode::Enter));
        assert!(app.game.items.challenges[Challenge::Anarchy as usize].pending);
        app.key(key(KeyCode::Char('a')));
        assert_eq!(
            app.overlay,
            Some(Overlay::ConfirmReset(ResetMode::Challenges))
        );
        app.key(key(KeyCode::Char('n')));
        assert!(app.game.items.challenges[Challenge::Anarchy as usize].pending);
        app.key(key(KeyCode::Char('a')));
        assert!(app.key(key(KeyCode::Enter)) == Some(Request::Reset(ResetMode::Challenges)));
        app.selected[0] = app
            .entries(Page::Challenges)
            .iter()
            .position(|entry| {
                matches!(
                    entry.action,
                    Some(Action::ToggleChallenge(Challenge::IronWill))
                )
            })
            .unwrap();
        app.key(key(KeyCode::Enter));
        assert_eq!(
            app.overlay,
            Some(Overlay::ConfirmReset(ResetMode::IronWill))
        );
        assert!(!app.game.items.challenges[Challenge::IronWill as usize].pending);
        app.key(key(KeyCode::Char('n')));
        app.key(key(KeyCode::Enter));
        assert!(app.key(key(KeyCode::Char('y'))) == Some(Request::Reset(ResetMode::IronWill)));
    }

    #[test]
    fn reserves_follow_ascoh_visibility_and_challenge_claim_rules() {
        let mut game = Game::default();
        game.items.perks.researched.insert(Perk::AdjustmentBureau);
        game.challenges
            .reserves
            .resources
            .insert(Resource::Wood, 12345.6789);
        game.challenges.reserves.cryochambers = 1;
        let mut app = new_app(
            game,
            Preferences {
                panels: [Page::Challenges, Page::Bonfire, Page::Village],
                focus: 0,
            },
        );
        let entry = app.entries(Page::Challenges).pop().unwrap();
        assert!(entry.label.contains("A few resources"));
        assert!(!entry.details.contains("12345"));
        assert!(entry.action.is_none());
        app.game.items.perks.researched.insert(Perk::Ascoh);
        let entry = app.entries(Page::Challenges).pop().unwrap();
        assert!(entry.details.contains("12345.68 wood"));
        app.game.iron_will = false;
        assert!(matches!(
            app.entries(Page::Challenges).pop().unwrap().action,
            Some(Action::ClaimReserves)
        ));
        app.game.items.challenges[Challenge::Anarchy as usize].active = true;
        assert!(
            app.entries(Page::Challenges)
                .pop()
                .unwrap()
                .action
                .is_none()
        );
        app.game.items.challenges[Challenge::Anarchy as usize].active = false;
        app.selected[0] = app.entries(Page::Challenges).len() - 1;
        app.key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert!(!app.game.challenges.reserves.exists());
        assert_eq!(app.game.amount(Resource::Wood), 12345.6789);
        assert_eq!(app.game.item_count(VoidUpgrade::UsedCryochambers), 1);
    }

    #[test]
    fn paragon_burn_confirms_amount_and_iron_will_before_spending() {
        use kitten_core::content::Achievement;
        let mut game = Game::default();
        game.research.researched.insert(Tech::Metaphysics);
        game.buildings[Building::Library].count = 1;
        game.buildings[Building::Library].active = 1;
        game.resources[Resource::Paragon].amount = 101.0;
        let mut app = new_app(
            game,
            Preferences {
                panels: [Page::Metaphysics, Page::Bonfire, Page::Village],
                focus: 0,
            },
        );
        let key = |c| KeyEvent::new(c, KeyModifiers::NONE);
        app.perform(Action::BurnParagon);
        assert_eq!(
            app.overlay,
            Some(Overlay::ConfirmBurnParagon(BurnConfirmation::Large))
        );
        app.key(key(KeyCode::Enter));
        assert_eq!(
            app.overlay,
            Some(Overlay::ConfirmBurnParagon(BurnConfirmation::VerifyLarge))
        );
        app.key(key(KeyCode::Enter));
        assert_eq!(
            app.overlay,
            Some(Overlay::ConfirmBurnParagon(BurnConfirmation::LeaveIronWill))
        );
        app.key(key(KeyCode::Esc));
        assert_eq!(app.game.amount(Resource::Paragon), 101.0);
        assert!(app.game.iron_will);
        app.game.achievements.stars.insert(Achievement::SpaceOddity);
        app.perform(Action::BurnParagon);
        app.key(key(KeyCode::Enter));
        app.key(key(KeyCode::Enter));
        assert!(app.overlay.is_none());
        assert_eq!(app.game.amount(Resource::Paragon), 0.0);
        assert_eq!(app.game.amount(Resource::BurnedParagon), 101.0);
        assert!(app.game.iron_will);
        assert_eq!(app.preferences.panels[0], Page::Science);
        app.game.achievements.stars.remove(Achievement::SpaceOddity);
        app.game.resources[Resource::Paragon].amount = 100.0;
        app.perform(Action::BurnParagon);
        assert_eq!(
            app.overlay,
            Some(Overlay::ConfirmBurnParagon(BurnConfirmation::Small))
        );
        app.key(key(KeyCode::Enter));
        assert_eq!(app.game.amount(Resource::BurnedParagon), 201.0);
        assert!(!app.game.iron_will);
    }

    #[test]
    fn statistics_and_awards_follow_unlocks_and_render_domain_labels() {
        let mut game = Game::default();
        assert!(!Page::Stats.available(&game));
        assert!(!Page::Achievements.available(&game));
        game.research.researched.insert(Tech::Math);
        game.statistics.lifetime.resets = 4.0;
        game.award_badge(kitten_core::content::Badge::Lotus);
        let _ = game.award_achievement(
            kitten_core::content::Achievement::UnicornConspiracy,
            kitten_core::achievements::AchievementTier::Ordinary,
        );
        let mut app = new_app(game, Preferences::default());
        assert!(Page::Stats.available(&app.game));
        assert!(Page::Achievements.available(&app.game));
        assert!(
            app.entries(Page::Stats)
                .iter()
                .any(|row| row.label == "Lifetime: Run number 5")
        );
        assert!(
            app.entries(Page::Achievements)
                .iter()
                .any(|row| row.label.starts_with("[x] Unicorn Conspiracy"))
        );
        assert!(
            app.entries(Page::Achievements)
                .iter()
                .any(|row| row.label == "Badge: Lotus Eater")
        );
        app.game.calendar.year = 1;
        app.game.resources[Resource::Kittens].amount = 5.0;
        assert!(
            app.entries(Page::Stats)
                .iter()
                .any(|row| row.label == "Current run: Average kittens 5")
        );
        app.game.resources[Resource::Kittens].amount = 0.0;
        assert!(
            app.entries(Page::Stats)
                .iter()
                .any(|row| row.label == "Current run: Average kittens 0")
        );
    }

    #[test]
    fn metaphysics_spends_paragon_and_keeps_researched_perks_visible() {
        let mut game = Game::default();
        game.research.researched.insert(Tech::Metaphysics);
        game.buildings[Building::Library].count = 1;
        game.buildings[Building::Library].active = 1;
        game.resources[Resource::Paragon].amount = 5.0;
        assert!(Page::Metaphysics.available(&game));
        let mut app = new_app(
            game,
            Preferences {
                panels: [Page::Metaphysics, Page::Bonfire, Page::Village],
                focus: 0,
            },
        );
        app.key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert!(app.game.perk(Perk::Engeneering));
        assert_eq!(app.game.amount(Resource::Paragon), 0.0);
        assert!(Page::Metaphysics.available(&app.game));
        assert!(app.game.item_unlocked(Perk::GoldenRatio));
        let owned = app
            .entries(Page::Metaphysics)
            .into_iter()
            .find(|row| row.label.contains(Perk::Engeneering.label()))
            .unwrap();
        assert!(owned.action.is_none());
        app.game.research.researched.remove(Tech::Metaphysics);
        assert_eq!(app.entries(Page::Metaphysics).len(), 1);
    }

    #[test]
    fn religion_confirmations_preserve_resources_on_cancel_and_use_old_transcendence_tier() {
        use kitten_core::content::{ReligionUpgrade as R, TranscendenceUpgrade as T};
        let mut game = Game::default();
        game.religion.visible = true;
        game.religion.worship = 1e6;
        game.religion.epiphany = 1e6;
        game.religion.transcendence_tier = 1;
        game.items.religion[R::Apocripha as usize].count = 1;
        game.items.religion[R::Apocripha as usize].active = 1;
        game.items.religion[R::Transcendence as usize].count = 1;
        game.items.religion[R::Transcendence as usize].active = 1;
        let mut app = new_app(
            game,
            Preferences {
                panels: [Page::Religion, Page::Bonfire, Page::Village],
                focus: 0,
            },
        );
        let key = |code| KeyEvent::new(code, KeyModifiers::NONE);
        app.selected[0] = app
            .entries(Page::Religion)
            .iter()
            .position(|row| matches!(row.action, Some(Action::Adore)))
            .unwrap();
        app.key(key(KeyCode::Enter));
        assert_eq!(app.overlay, Some(Overlay::ConfirmAdore));
        app.key(key(KeyCode::Esc));
        assert_eq!(app.game.religion.worship, 1e6);
        app.key(key(KeyCode::Enter));
        app.key(key(KeyCode::Char('y')));
        assert_eq!(app.game.religion.worship, 0.01);
        assert!(app.game.religion.epiphany > 1e6);
        app.selected[0] = app
            .entries(Page::Religion)
            .iter()
            .position(|row| matches!(row.action, Some(Action::Transcend)))
            .unwrap();
        app.key(key(KeyCode::Enter));
        assert!(app.game.items.transcendence[T::BlackObelisk as usize].unlocked);
        assert!(!app.game.items.transcendence[T::BlackNexus as usize].unlocked);
        app.key(key(KeyCode::Esc));
        assert_eq!(app.game.religion.transcendence_tier, 1);
        app.key(key(KeyCode::Enter));
        app.key(key(KeyCode::Char('y')));
        assert_eq!(app.game.religion.transcendence_tier, 2);
        assert!(!app.game.items.transcendence[T::BlackNexus as usize].unlocked);
        app.perform(Action::BuyReligious {
            upgrade: kitten_core::ReligiousUpgrade::Sun(R::Solarchant),
            amount: BuildAmount::All,
        });
        assert_eq!(
            app.overlay,
            Some(Overlay::ConfirmReligiousAll(
                kitten_core::ReligiousUpgrade::Sun(R::Solarchant)
            ))
        );
        app.key(key(KeyCode::Esc));
        assert_eq!(app.game.item_count(R::Solarchant), 0);
    }

    #[test]
    fn trade_entries_execute_pin_and_confirm_embassy_batches() {
        let mut game = Game::default();
        game.diplomacy.discovered.insert(Race::Lizards);
        game.research.researched.insert(Tech::Writing);
        for (resource, amount) in [
            (Resource::Minerals, 1000.0),
            (Resource::Gold, 15.0),
            (Resource::Manpower, 50.0),
            (Resource::Culture, 1000.0),
        ] {
            game.resources[resource].amount = amount;
        }
        let mut app = new_app(
            game,
            Preferences {
                panels: [Page::Trade, Page::Bonfire, Page::Village],
                focus: 0,
            },
        );
        app.selected[0] = app
            .entries(Page::Trade)
            .iter()
            .position(|entry| {
                matches!(
                    entry.action,
                    Some(Action::Trade {
                        race: Race::Lizards,
                        amount: TradeAmount::Count(1)
                    })
                )
            })
            .unwrap();
        app.key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert_eq!(app.game.amount(Resource::Gold), 0.0);
        assert_eq!(app.game.amount(Resource::Minerals), 0.0);
        app.key(KeyEvent::new(KeyCode::Char('f'), KeyModifiers::NONE));
        assert!(app.game.diplomacy.pinned.contains(Race::Lizards));
        let nation = kitten_core::EmbassyNation::Lizards;
        app.perform(Action::BuildEmbassy {
            nation,
            amount: BuildAmount::All,
        });
        assert_eq!(app.overlay, Some(Overlay::ConfirmEmbassies(nation)));
        app.key(KeyEvent::new(KeyCode::Char('n'), KeyModifiers::NONE));
        assert_eq!(app.game.diplomacy.embassy_level(nation), 0);
        app.perform(Action::BuildEmbassy {
            nation,
            amount: BuildAmount::All,
        });
        app.key(KeyEvent::new(KeyCode::Char('y'), KeyModifiers::NONE));
        assert!(app.game.diplomacy.embassy_level(nation) > 0);
    }

    #[test]
    fn stage_change_and_all_building_actions_confirm_before_mutation() {
        let mut game = Game::default();
        game.buildings[Building::Library].unlocked = true;
        game.buildings[Building::Library]
            .unlocked_stages
            .insert(BuildingStage::Upgraded);
        game.buildings[Building::Library].count = 2;
        game.buildings[Building::Library].active = 2;
        let mut app = new_app(game, Preferences::default());
        app.perform(Action::SetStage {
            building: Building::Library,
            stage: BuildingStage::Upgraded,
        });
        assert_eq!(
            app.overlay,
            Some(Overlay::ConfirmStage {
                building: Building::Library,
                stage: BuildingStage::Upgraded
            })
        );
        app.key(KeyEvent::new(KeyCode::Char('n'), KeyModifiers::NONE));
        assert_eq!(app.game.count(Building::Library), 2);
        app.perform(Action::SetStage {
            building: Building::Library,
            stage: BuildingStage::Upgraded,
        });
        app.key(KeyEvent::new(KeyCode::Char('y'), KeyModifiers::NONE));
        assert_eq!(
            app.game.buildings[Building::Library].stage,
            BuildingStage::Upgraded
        );
        assert_eq!(app.game.count(Building::Library), 0);
        assert_eq!(app.game.building_label(Building::Library), "Data Center");
        app.game.resources[Resource::Steel].amount = 1000.0;
        app.game.resources[Resource::Concrate].amount = 1000.0;
        app.game.resources[Resource::Microchip].amount = 1000.0;
        app.perform(Action::BuildBatch {
            building: Building::Library,
            amount: BuildAmount::All,
        });
        assert_eq!(app.game.count(Building::Library), 0);
        assert_eq!(
            app.overlay,
            Some(Overlay::ConfirmBuildAll(Building::Library))
        );
        app.key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert!(app.game.count(Building::Library) > 0);
        app.perform(Action::SellBatch {
            building: Building::Library,
            amount: SaleAmount::All,
        });
        assert!(app.game.count(Building::Library) > 0);
        app.key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert_eq!(app.game.count(Building::Library), 0);
    }

    #[test]
    fn all_wood_waits_for_food_confirmation() {
        let mut game = Game::default();
        game.buildings[Building::Workshop].count = 1;
        game.resources[Resource::Catnip].amount = 1000.0;
        let mut app = new_app(game, Preferences::default());
        app.perform(Action::CraftBatch {
            craft: Craft::Wood,
            amount: CraftAmount::All,
        });
        assert_eq!(
            app.overlay,
            Some(Overlay::ConfirmCraft {
                craft: Craft::Wood,
                amount: CraftAmount::All
            })
        );
        assert_eq!(app.game.amount(Resource::Catnip), 1000.0);
        app.key(KeyEvent::new(KeyCode::Char('y'), KeyModifiers::NONE));
        assert_eq!(app.game.amount(Resource::Catnip), 0.0);
        assert_eq!(app.game.amount(Resource::Wood), 10.0);
    }

    #[test]
    fn queued_housing_waits_for_confirmation_and_accepts_one_building() {
        let mut game = Game::default();
        game.research.researched.insert(Tech::Archery);
        game.buildings[Building::Hut].unlocked = true;
        game.resources[Resource::Catnip].amount = 1000.0;
        game.resources[Resource::Wood].amount = 1000.0;
        game.execute(
            Action::Enqueue {
                target: QueueTarget::Building(Building::Hut),
                amount: QueueAmount::Count(1),
            },
            &mut || 0.5,
        )
        .unwrap();
        let mut app = new_app(game, Preferences::default());
        app.batch = 10;
        app.tick(&mut || 0.5);
        assert_eq!(
            app.overlay,
            Some(Overlay::ConfirmHousing {
                building: Building::Hut,
                queued: true
            })
        );
        assert_eq!(app.game.count(Building::Hut), 0);
        app.key(KeyEvent::new(KeyCode::Char('n'), KeyModifiers::NONE));
        assert!(app.game.iron_will);
        for _ in 0..10 {
            app.tick(&mut || 0.5);
        }
        app.key(KeyEvent::new(KeyCode::Char('y'), KeyModifiers::NONE));
        assert_eq!(app.game.count(Building::Hut), 1);
        assert!(!app.game.iron_will);
        assert_eq!(app.game.queue.len(), 1);
        assert_eq!(app.batch, 10);
        for _ in 0..10 {
            app.tick(&mut || 0.5);
        }
        assert_eq!(app.game.count(Building::Hut), 2);
        assert!(app.game.queue.is_empty());
    }

    #[test]
    fn queue_keys_enqueue_batches_and_remove_groups_without_spending() {
        let mut game = Game::default();
        game.buildings[Building::Field].unlocked = true;
        game.resources[Resource::Catnip].amount = 100.0;
        game.paused = true;
        let mut app = new_app(game, Preferences::default());
        app.selected[0] = app
            .entries(Page::Bonfire)
            .iter()
            .position(|entry| matches!(entry.action, Some(Action::Build(Building::Field))))
            .unwrap();
        for code in [KeyCode::Char('b'), KeyCode::Char('x'), KeyCode::Char('b')] {
            app.key(KeyEvent::new(code, KeyModifiers::NONE));
        }
        assert_eq!(app.game.queue.len(), 3);
        assert_eq!(app.game.queue.entries.len(), 1);
        assert_eq!(app.game.amount(Resource::Catnip), 100.0);
        app.preferences.panels[0] = Page::Queue;
        app.selected[0] = 0;
        app.key(KeyEvent::new(KeyCode::Char('-'), KeyModifiers::NONE));
        assert_eq!(app.game.queue.len(), 2);
        app.key(KeyEvent::new(KeyCode::Delete, KeyModifiers::NONE));
        assert!(app.game.queue.is_empty());
        assert_eq!(app.game.amount(Resource::Catnip), 100.0);
        app.game
            .queue
            .sources
            .insert(kitten_core::queue::QueueSource::Technologies);
        assert!(!Page::Science.available(&app.game));
        app.selected[0] = app
            .entries(Page::Queue)
            .iter()
            .position(|entry| {
                matches!(
                    entry.action,
                    Some(Action::Enqueue {
                        target: QueueTarget::Research(Tech::Calendar),
                        ..
                    })
                )
            })
            .unwrap();
        app.key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert_eq!(
            app.game.queue.entries[0].target,
            QueueTarget::Research(Tech::Calendar)
        );
    }

    #[test]
    fn workshop_keys_assign_and_remove_specialties_for_the_selected_recipe() {
        let mut game = Game::default();
        game.buildings[Building::Workshop].count = 1;
        game.research.researched.insert(Tech::Mechanization);
        game.village.add_kitten(0).unwrap();
        game.village.kittens[0].job = Some(Job::Engineer);
        let mut app = new_app(
            game,
            Preferences {
                panels: [Page::Workshop, Page::Bonfire, Page::Science],
                focus: 0,
            },
        );
        app.selected[0] = app
            .entries(Page::Workshop)
            .iter()
            .position(|entry| matches!(entry.action, Some(Action::Craft(Craft::Beam, _))))
            .unwrap();
        app.key(KeyEvent::new(KeyCode::Char('a'), KeyModifiers::NONE));
        assert_eq!(app.game.craft_engineers(Craft::Beam), 1);
        assert_eq!(app.game.free_engineers(), 0);
        app.key(KeyEvent::new(KeyCode::Char('-'), KeyModifiers::NONE));
        assert_eq!(app.game.craft_engineers(Craft::Beam), 0);
        assert_eq!(app.game.free_engineers(), 1);
    }

    #[test]
    fn hunting_entries_follow_archery_pacifism_and_current_catpower() {
        let mut app = new_app(Game::default(), Preferences::default());
        let hunts = |app: &App| {
            app.entries(Page::Village)
                .into_iter()
                .filter(|entry| matches!(entry.action, Some(Action::Hunt(_))))
                .collect::<Vec<_>>()
        };
        assert!(hunts(&app).is_empty());
        app.game.research.researched.insert(Tech::Archery);
        app.game.resources[Resource::Manpower].amount = 100.0;
        let rows = hunts(&app);
        assert_eq!(rows.len(), 5);
        assert!(rows[0].ready && rows[1].ready && rows[4].ready);
        assert!(!rows[2].ready && !rows[3].ready);
        app.game.items.challenges[Challenge::Pacifism as usize].active = true;
        assert!(hunts(&app).is_empty());
    }

    #[test]
    fn policy_adoption_confirms_and_revalidates_without_spending_on_cancel() {
        let mut game = Game::default();
        game.buildings[Building::Library].count = 1;
        game.items
            .policies
            .unlocked
            .extend([Policy::Liberty, Policy::Tradition]);
        game.resources[Resource::Culture].amount = 150.0;
        let mut app = new_app(
            game,
            Preferences {
                panels: [Page::Policies, Page::Village, Page::Science],
                focus: 0,
            },
        );
        let key = |app: &mut App, code| app.key(KeyEvent::new(code, KeyModifiers::NONE));
        key(&mut app, KeyCode::Enter);
        assert_eq!(app.overlay, Some(Overlay::ConfirmPolicy(Policy::Liberty)));
        assert_eq!(app.game.amount(Resource::Culture), 150.0);
        key(&mut app, KeyCode::Char('n'));
        assert_eq!(app.overlay, None);
        assert!(!app.game.policy(Policy::Liberty));
        key(&mut app, KeyCode::Enter);
        app.game.resources[Resource::Culture].amount = 149.0;
        key(&mut app, KeyCode::Char('y'));
        assert!(!app.game.policy(Policy::Liberty));
        assert_eq!(app.game.amount(Resource::Culture), 149.0);
        app.game.resources[Resource::Culture].amount = 150.0;
        key(&mut app, KeyCode::Enter);
        assert!(key(&mut app, KeyCode::Char('s')) == Some(Request::Save));
        key(&mut app, KeyCode::Char('p'));
        assert!(app.game.paused);
        key(&mut app, KeyCode::Enter);
        assert!(app.game.policy(Policy::Liberty));
        assert!(app.game.items.policies.blocked.contains(Policy::Tradition));
        assert_eq!(app.game.amount(Resource::Culture), 0.0);
        app.selected[0] = 1;
        key(&mut app, KeyCode::Enter);
        assert_eq!(app.overlay, None);
    }

    #[test]
    fn census_pages_and_keys_target_kitten_identities() {
        let mut game = Game::default();
        game.research.researched.insert(Tech::Civil);
        game.resources[Resource::Kittens].unlocked = true;
        game.resources[Resource::Gold].amount = 25.0;
        for _ in 0..12 {
            game.village.add_kitten(500000).unwrap();
        }
        let id = game.village.kittens[11].id;
        game.village.kittens[11].experience = 500.0;
        game.village.kittens[11].job = Some(Job::Woodcutter);
        let mut app = new_app(
            game,
            Preferences {
                panels: [Page::Bonfire, Page::Village, Page::Census],
                focus: 2,
            },
        );
        assert_eq!(app.entries(Page::Census).len(), 10);
        for key in [
            KeyCode::Enter,
            KeyCode::Char('f'),
            KeyCode::Char('v'),
            KeyCode::Char('-'),
        ] {
            app.key(KeyEvent::new(key, KeyModifiers::NONE));
        }
        assert_eq!(app.game.village.leader.kitten(), Some(id));
        let kitten = app.game.kitten(id).unwrap();
        assert!(kitten.favorite && kitten.rank == 1 && kitten.job.is_none());
        app.key(KeyEvent::new(KeyCode::PageDown, KeyModifiers::NONE));
        assert_eq!(app.census_page, 1);
        assert_eq!(app.entries(Page::Census).len(), 2);
    }

    #[test]
    fn village_entries_follow_festival_unlocks_and_worker_limits() {
        let mut game = Game::default();
        game.resources[Resource::Kittens].unlocked = true;
        game.village.unlocked_jobs.insert(Job::Engineer);
        assert!(Page::Village.available(&game));
        let mut app = new_app(game, Preferences::default());
        let entries = app.entries(Page::Village);
        assert!(
            entries
                .iter()
                .all(|entry| !matches!(entry.action, Some(Action::Festival(_))))
        );
        assert!(
            !entries
                .iter()
                .find(|entry| matches!(entry.action, Some(Action::Assign(Job::Engineer))))
                .unwrap()
                .ready
        );
        app.game.research.researched.insert(Tech::Drama);
        assert_eq!(
            app.entries(Page::Village)
                .iter()
                .filter(|entry| matches!(entry.action, Some(Action::Festival(_))))
                .count(),
            1
        );
        app.game.items.perks.researched.insert(Perk::Carnivals);
        assert_eq!(
            app.entries(Page::Village)
                .iter()
                .filter(|entry| matches!(entry.action, Some(Action::Festival(_))))
                .count(),
            3
        );
    }

    #[test]
    fn help_keeps_pause_and_save_controls_available() {
        let mut app = new_app(Game::default(), Preferences::default());
        app.key(KeyEvent::new(KeyCode::Char('?'), KeyModifiers::NONE));
        app.key(KeyEvent::new(KeyCode::Char('p'), KeyModifiers::NONE));
        assert!(app.overlay == Some(Overlay::Help) && app.game.paused);
        assert!(
            app.key(KeyEvent::new(KeyCode::Char('s'), KeyModifiers::NONE)) == Some(Request::Save)
        );
        let before = app.game.clone();
        app.tick(&mut || 0.5);
        assert_eq!(app.game, before);
    }

    #[test]
    fn focus_controls_one_panel_and_survives_narrow_layout() {
        let mut game = Game::default();
        for (building, count) in [
            (Building::Field, 20),
            (Building::Hut, 1),
            (Building::Library, 1),
        ] {
            game.buildings[building].count = count;
        }
        game.buildings[Building::Hut].active = 1;
        let mut app = new_app(game, Preferences::default());
        app.key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert_eq!(app.game.amount(Resource::Catnip), 1.0);
        assert_eq!(app.slots(200), vec![0, 1, 2]);
        assert_eq!(app.slots(120), vec![0, 1]);
        app.key(KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE));
        app.key(KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE));
        assert_eq!(app.slots(60), vec![2]);
        assert_eq!(app.slots(200), vec![0, 1, 2]);
        app.key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert_eq!(app.game.amount(Resource::Catnip), 1.0);
        assert!(!app.game.research.researched.contains(Tech::Calendar));
    }

    #[test]
    fn page_changes_only_affect_the_focused_panel() {
        let mut game = Game::default();
        game.buildings[Building::Hut].count = 1;
        game.buildings[Building::Hut].active = 1;
        let mut app = new_app(game, Preferences::default());
        app.key(KeyEvent::new(KeyCode::Char(']'), KeyModifiers::NONE));
        assert_eq!(
            app.preferences.panels,
            [Page::Village, Page::Village, Page::Science]
        );
    }
}
