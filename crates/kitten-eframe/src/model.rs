use kitten_core::JobBehavior;
use kitten_core::content::{Challenge, Craft, Item, Perk, Policy, Price, Purchase, Race, Upgrade};
use kitten_core::{Action, Building, Game, Job, Resource, Tech};
use serde::{Deserialize, Serialize};
use std::cell::Cell;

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

pub struct Entry {
    pub title: String,
    pub details: String,
    pub kind: CardKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BuildingTarget {
    Bonfire(Building),
    Space(kitten_core::content::SpaceBuilding),
    Time(kitten_core::TimeUpgrade),
}

#[derive(Debug)]
pub enum CardKind {
    Building(BuildingTarget),
    Research(Tech),
    Upgrade(Upgrade),
    Policy(Policy),
    Perk(Perk),
    Craft(Craft),
    Job(Job),
    Kitten(kitten_core::KittenId),
    Hunt,
    Festival,
    Trade(Race),
    Elders,
    ReligiousUpgrade(kitten_core::ReligiousUpgrade),
    Transform(kitten_core::ReligiousTransform),
    Tears,
    Pact(kitten_core::content::Pact),
    Queue(usize),
    QueueOption(kitten_core::queue::QueueTarget),
    Loadout(usize),
    Challenge(Challenge),
    Setting(kitten_core::settings::GameplaySetting),
    Achievement(kitten_core::content::Achievement),
    Badge(kitten_core::content::Badge),
    Statistic {
        scope: kitten_core::statistics::StatisticScope,
        id: kitten_core::statistics::Statistic,
    },
    Mission(kitten_core::content::Mission),
    Info {
        status: String,
    },
    Action {
        action: Action,
        ready: bool,
        prices: Vec<Price>,
    },
}

pub struct ViewModel<'a> {
    pub local_date: Option<kitten_core::eldermass::EldermassDate>,
    pub game: &'a Game,
    pub batch: u32,
    pub census_page: usize,
    pub known_statistics: &'a [Cell<kitten_core::flags::StatisticSet>; 2],
}
impl ViewModel<'_> {
    pub fn entries(&self, page: Page) -> Vec<Entry> {
        let mut entries = Vec::new();
        match page {
            Page::Queue => {
                for (index, entry) in self.game.queue.entries.iter().enumerate() {
                    entries.push(Entry {
                        title: entry.target.label(self.game).into_owned(),
                        details: format!("{}\n\nCount: {}\nQueue: {} / {}\nThe first item is attempted every 10 ticks.\nQueued policies are adopted without a second confirmation.", entry.target.label(self.game), entry.count, self.game.queue.len(), self.game.queue.capacity),
                        kind: CardKind::Queue(index),
                    });
                }
                for target in self.game.queue_options() {
                    entries.push(Entry {
                        title: format!("{}: {}", target.source().unwrap().label(), target.label(self.game)),
                        details: format!("Add {} to the queue.\n\nQueue: {} / {}\nResources are paid when the item is purchased.", target.label(self.game), self.game.queue.len(), self.game.queue.capacity),
                        kind: CardKind::QueueOption(target),
                    });
                }
            }
            Page::Bonfire => {
                entries.push(Entry {
                    title: "Gather catnip".to_owned(),
                    details: "Gather 1 catnip in the forest.".to_owned(),
                    kind: CardKind::Action {
                        action: Action::Gather,
                        ready: true,
                        prices: Vec::new(),
                    },
                });
                let prices = self.game.craft_prices(Craft::Wood);
                entries.push(Entry {
                    title: "Refine catnip".to_owned(),
                    details: format!(
                        "Refine catnip into wood.\n\nCost: {}\nYield: {:.3} wood",
                        prices_text(&prices),
                        1.0 + self.game.craft_ratio(Craft::Wood)
                    ),
                    kind: CardKind::Action {
                        action: Action::Refine,
                        ready: self.game.can_afford(&prices),
                        prices: prices.clone(),
                    },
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
                        title: "Refine catnip x100".to_owned(),
                        details: format!(
                            "Refine 100 batches.\n\nCost: {}\nYield: {:.3} wood",
                            prices_text(&prices),
                            100.0 * (1.0 + self.game.craft_ratio(Craft::Wood))
                        ),
                        kind: CardKind::Action {
                            action: Action::RefineBatch,
                            ready: true,
                            prices,
                        },
                    });
                }
                for building in Building::ALL {
                    if !self.game.buildings[building].unlocked {
                        continue;
                    }
                    let count = self.game.count(building);
                    let prices = self.game.building_prices(building);
                    entries.push(Entry {
                        title: self.game.building_label(building).to_owned(),
                        details: format!(
                            "{}\n\nOwned: {count} / active: {}\nCost: {}\n\n{}\nAutomation: {}",
                            self.game.building_label(building),
                            self.game.active(building),
                            prices_text(&prices),
                            self.game.building_description(building),
                            self.game.buildings[building].automation.map_or(
                                "Unavailable",
                                |enabled| if enabled { "On" } else { "Off" }
                            )
                        ),
                        kind: CardKind::Building(BuildingTarget::Bonfire(building)),
                    });
                }
            }
            Page::Policies => {
                for policy in Policy::ALL {
                    if !self.game.items.policies.unlocked.contains(policy) {
                        continue;
                    }
                    let prices = self.game.policy_prices(policy);
                    let blocks = policy
                        .definition()
                        .blocks
                        .iter()
                        .map(|policy| policy.label())
                        .collect::<Vec<_>>()
                        .join(", ");
                    entries.push(Entry {
                        title: policy.label().to_owned(),
                        details: format!("{}\n\n{}\n\nCost: {}\nBlocks: {}\n\nPolicies are permanent for this run.", policy.label(), policy.definition().description, prices_text(&prices), if blocks.is_empty() { "None" } else { &blocks }),
                        kind: CardKind::Policy(policy),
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
                        title: format!("{} {}", kitten.name, kitten.surname),
                        details: format!("{} {}\n{} | {job}\nRank {} | Exp {:.2}\nPromotion: {} exp / {} gold\n\n{}", kitten.name, kitten.surname, kitten.aptitude.label(), kitten.rank, kitten.experience, number(experience), number(gold), skills),
                        kind: CardKind::Kitten(kitten.id),
                    });
                }
            }
            Page::Village => {
                if self.game.hunting_unlocked() {
                    entries.push(Entry {
                        title: "Hunt".to_owned(),
                        details: format!("Send hunters to find furs, ivory and rare resources.\nCost per squad: {} catpower\nMaximum squads: {:.0}", number(self.game.hunt_cost()), self.game.hunt_squads(kitten_core::HuntAmount::All)),
                        kind: CardKind::Hunt,
                    });
                }
                if self.game.management_unlocked() && self.game.leader().is_some() {
                    for (title, action) in [
                        ("Optimize jobs", Action::OptimizeJobs),
                        ("Promote kittens", Action::PromoteAll),
                        ("Promote repeatedly", Action::PromoteRepeatedly),
                    ] {
                        entries.push(Entry { title: title.to_owned(), details: "Register and a leader enable village management.\nEngineers below their recipe tier have promotion priority.".to_owned(), kind: CardKind::Action { action, ready: true, prices: Vec::new() } });
                    }
                }
                if self.game.research.researched.contains(Tech::Drama) {
                    entries.push(Entry {
                        title: "Festival".to_owned(),
                        details: format!("Hold a festival.\n\nCost per festival: {}\nRemaining: {} days\n\nFestivals increase happiness and kitten arrival speed.", prices_text(&self.game.festival_prices(1)), self.game.calendar.festival_days),
                        kind: CardKind::Festival,
                    });
                }
                for job in Job::ALL {
                    if !self.game.job_unlocked(job) {
                        continue;
                    }
                    let production = job
                        .resource_production(self.game)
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
                        title: job.label().to_owned(),
                        details: format!("{}\n\nWorkers: {}\nBase: {}\n\nSkill and happiness affect production.\nFree kittens: {}", job.label(), self.game.workers(job), production, self.game.free_kittens()),
                        kind: CardKind::Job(job),
                    });
                }
                if self.game.jobs_panel_visible() {
                    entries.push(Entry { title: "Clear all jobs".to_owned(), details: "Unassign every kitten and engineer specialization. The leader remains appointed.".to_owned(), kind: CardKind::Action { action: Action::ClearJobs, ready: true, prices: Vec::new() } });
                }
                if let Some(date) = self.local_date
                    && self.game.can_redeem_gift(date)
                {
                    entries.push(Entry {
                        title: "Unwrap gift".into(),
                        details: "Open an Eldermass present.".into(),
                        kind: CardKind::Action {
                            action: Action::RedeemGift(date),
                            ready: true,
                            prices: Vec::new(),
                        },
                    });
                }
            }
            Page::Science => {
                for tech in Tech::ALL {
                    if !self.game.tech_unlocked(tech) {
                        continue;
                    }
                    let prices = self.game.research_prices(tech);
                    entries.push(Entry {
                        title: tech.label().to_owned(),
                        details: format!(
                            "{}\n\nCost: {}\n\n{}",
                            tech.label(),
                            prices_text(&prices),
                            tech.description()
                        ),
                        kind: CardKind::Research(tech),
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
                        let value = id.value(self.game, scope).unwrap();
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
                            title: format!("{label}: {title}"),
                            details: format!("{label}\n{title}: {display}"),
                            kind: if known {
                                CardKind::Statistic { scope, id }
                            } else {
                                CardKind::Info {
                                    status: String::new(),
                                }
                            },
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
                        title: id.label().to_owned(),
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
                        kind: CardKind::Achievement(id),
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
                            title: title.to_owned(),
                            details: format!("{title}\n\n{}", id.definition().description),
                            kind: CardKind::Badge(id),
                        });
                    }
                }
            }
            Page::Metaphysics => {
                let can_research = self.game.research.researched.contains(Tech::Metaphysics);
                for perk in Perk::ALL {
                    if !self.game.item_unlocked(perk) || !self.game.perk(perk) && !can_research {
                        continue;
                    }
                    let prices = self.game.item_prices(Purchase::Perk(perk));
                    entries.push(Entry {
                        title: perk.label().to_owned(),
                        details: format!(
                            "{}\n\n{}\n\nCost: {}",
                            perk.label(),
                            perk.definition().description,
                            prices_text(&prices)
                        ),
                        kind: CardKind::Perk(perk),
                    });
                }
                if self.game.amount(Resource::Paragon) > 0.0 {
                    entries.push(Entry {
                        title: "Burn paragon".to_owned(),
                        details: format!(
                            "Convert all {} Paragon into Burned Paragon.",
                            crate::formatting::number(self.game.amount(Resource::Paragon))
                        ),
                        kind: CardKind::Action {
                            action: Action::BurnParagon,
                            ready: true,
                            prices: Vec::new(),
                        },
                    });
                }
            }
            Page::Religion => entries.extend(crate::religion::entries(self.game)),
            Page::Challenges => entries.extend(crate::challenges::entries(self.game)),
            Page::Space => entries.extend(crate::space::entries(self.game)),
            Page::Time => entries.extend(crate::time::entries(self.game, self.batch)),
            Page::Settings => entries.extend(crate::settings::entries(self.game)),
            Page::Loadouts => entries.extend(crate::loadouts::entries(self.game)),
            Page::Trade => {
                entries.extend(crate::market::entries(self.game));
                entries.push(Entry {
                    title: "Send explorers".to_owned(),
                    details:
                        "Seek a new trade partner.\nUnsuccessful expeditions refund 950 catpower."
                            .to_owned(),
                    kind: CardKind::Action {
                        action: Action::Explore,
                        ready: self.game.amount(Resource::Manpower) >= 1000.0,
                        prices: vec![Price {
                            resource: Resource::Manpower,
                            amount: 1000.0,
                        }],
                    },
                });
                for race in Race::ALL {
                    if !self.game.diplomacy.discovered.contains(race) {
                        continue;
                    }
                    let prices = self.game.trade_prices(race);
                    entries.push(Entry {
                        title: race.label().to_owned(),
                        details: format!("{}\n\nPer caravan: {}\nStanding: {:.2}%\nTrade volume: {:.3}\nMaximum: {:.0}\n\nSuccessful trades this run: {:.0}", race.label(), prices_text(&prices), self.game.trade_standing(race) * 100.0, self.game.trade_volume(), self.game.max_trades(race), self.game.statistics.current_run.trades),
                        kind: CardKind::Trade(race),
                    });
                }
                if self.game.diplomacy.discovered.contains(Race::Leviathans) {
                    entries.push(Entry {
                        title: "Elders".to_owned(),
                        details: format!("Energy: {:.3} / {:.0}\nVisit: {} days remaining\nAuto pin: {}\n\nFeeding without a whole necrocorn makes Elders depart tomorrow.", self.game.diplomacy.elders.energy, self.game.elders_energy_capacity(), self.game.diplomacy.elders.remaining_days, self.game.diplomacy.elders.auto_pin),
                        kind: CardKind::Elders,
                    });
                }
                entries.push(Entry {
                    title: "Elders auto pin".to_owned(),
                    details: "Automatically pin Elders when they arrive.".to_owned(),
                    kind: CardKind::Action {
                        action: Action::AutoPinElders,
                        ready: true,
                        prices: Vec::new(),
                    },
                });
            }
            Page::Workshop => {
                for upgrade in Upgrade::ALL {
                    let item = Purchase::Upgrade(upgrade);
                    if !self.game.item_unlocked(item) {
                        continue;
                    }
                    let prices = self.game.item_prices(item);
                    entries.push(Entry {
                        title: upgrade.label().to_owned(),
                        details: format!(
                            "{}\n\n{}\n\nCost: {}",
                            upgrade.label(),
                            item.definition().description,
                            prices_text(&prices)
                        ),
                        kind: CardKind::Upgrade(upgrade),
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
                        title: row.label.clone(),
                        details: format!("{}\n\n{}\n\nCost: {}\nYield: {:.3}\nEngineers: {} / idle: {}\nProgress: {:.2}%", row.label, row.description, prices_text(&prices), 1.0 + self.game.craft_ratio(craft), self.game.craft_engineers(craft), self.game.free_engineers(), self.game.items.crafts[craft as usize].progress * 100.0),
                        kind: CardKind::Craft(craft),
                    });
                }
            }
        }
        entries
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
                crate::formatting::number(price.amount),
                price.resource.label().to_lowercase()
            )
        })
        .collect::<Vec<_>>()
        .join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use kitten_core::flags::StatisticSet;
    use kitten_core::statistics::{Statistic, StatisticScope};

    fn cards(game: &Game, page: Page, known: &[Cell<StatisticSet>; 2]) -> Vec<Entry> {
        ViewModel {
            local_date: None,
            game,
            batch: 10,
            census_page: 0,
            known_statistics: known,
        }
        .entries(page)
    }

    #[test]
    fn job_and_corruption_details_convert_native_rates_to_per_second() {
        let mut game = Game::default();
        game.village.unlocked_jobs.insert(Job::Woodcutter);
        let known = std::array::from_fn(|_| Cell::default());
        let rows = cards(&game, Page::Village, &known);
        let woodcutter = rows
            .iter()
            .find(|entry| matches!(entry.kind, CardKind::Job(Job::Woodcutter)))
            .unwrap();
        assert!(
            woodcutter.details.contains("Base: 0.09 wood /s"),
            "{}",
            woodcutter.details
        );

        game.religion.visible = true;
        game.buildings[Building::Ziggurat].count = 1;
        game.buildings[Building::Ziggurat].active = 1;
        game.resources[Resource::Alicorn].amount = 1.0;
        game.effects
            .insert(kitten_core::content::Effect::CorruptionRatio, 0.002);
        let rows = cards(&game, Page::Religion, &known);
        let sacrifice = rows
            .iter()
            .find(|entry| {
                matches!(
                    entry.kind,
                    CardKind::Transform(kitten_core::ReligiousTransform::Unicorns)
                )
            })
            .unwrap();
        assert!(
            sacrifice.details.contains("Corruption: 0.01000000 /s"),
            "{}",
            sacrifice.details
        );
    }

    #[test]
    fn quantity_options_share_one_card_per_domain_target() {
        let mut game = Game::default();
        game.research.researched.insert(Tech::Archery);
        game.research.researched.insert(Tech::Drama);
        game.items.perks.researched.insert(Perk::Carnivals);
        for race in [Race::Lizards, Race::Leviathans] {
            game.diplomacy.discovered.insert(race);
        }
        game.religion.visible = true;
        game.buildings[Building::Ziggurat].count = 1;
        game.buildings[Building::Ziggurat].active = 1;
        game.resources[Resource::Alicorn].amount = 25.0;
        game.resources[Resource::TimeCrystal].amount = 25.0;
        game.items.ziggurat[kitten_core::content::ZigguratUpgrade::BlackPyramid as usize]
            .unlocked = true;
        let known = std::array::from_fn(|_| Cell::default());
        let village = cards(&game, Page::Village, &known);
        assert_eq!(
            village
                .iter()
                .filter(|row| matches!(row.kind, CardKind::Hunt))
                .count(),
            1
        );
        assert_eq!(
            village
                .iter()
                .filter(|row| matches!(row.kind, CardKind::Festival))
                .count(),
            1
        );
        let trade = cards(&game, Page::Trade, &known);
        for race in [Race::Lizards, Race::Leviathans] {
            assert_eq!(
                trade
                    .iter()
                    .filter(|row| matches!(row.kind, CardKind::Trade(id) if id == race))
                    .count(),
                1
            );
        }
        assert_eq!(
            trade
                .iter()
                .filter(|row| matches!(row.kind, CardKind::Elders))
                .count(),
            1
        );
        let religion = cards(&game, Page::Religion, &known);
        for transform in [
            kitten_core::ReligiousTransform::Unicorns,
            kitten_core::ReligiousTransform::Alicorns,
            kitten_core::ReligiousTransform::TimeCrystals,
        ] {
            assert_eq!(
                religion
                    .iter()
                    .filter(|row| matches!(row.kind, CardKind::Transform(id) if id == transform))
                    .count(),
                1
            );
        }
        assert_eq!(
            religion
                .iter()
                .filter(|row| matches!(row.kind, CardKind::Tears))
                .count(),
            1
        );
    }

    #[test]
    fn completed_research_keeps_identity_and_statistics_keep_discovered_visibility() {
        let mut game = Game::default();
        game.buildings[Building::Library].count = 1;
        game.buildings[Building::Library].active = 1;
        game.research.unlocked.insert(Tech::Calendar);
        game.research.researched.insert(Tech::Calendar);
        let known = std::array::from_fn(|_| Cell::default());
        let rows = cards(&game, Page::Science, &known);
        let calendar = rows
            .iter()
            .find(|row| matches!(row.kind, CardKind::Research(Tech::Calendar)))
            .unwrap();
        assert_eq!(calendar.title, Tech::Calendar.label());
        let rows = cards(&game, Page::Stats, &known);
        assert!(!rows.iter().any(|row| matches!(
            row.kind,
            CardKind::Statistic {
                scope: StatisticScope::Lifetime,
                id: Statistic::Trades
            }
        )));
        game.statistics.lifetime.trades = 5.0;
        let rows = cards(&game, Page::Stats, &known);
        assert!(rows.iter().any(|row| matches!(
            row.kind,
            CardKind::Statistic {
                scope: StatisticScope::Lifetime,
                id: Statistic::Trades
            }
        )));
        game.statistics.lifetime.trades = 0.0;
        let rows = cards(&game, Page::Stats, &known);
        assert!(rows.iter().any(|row| matches!(
            row.kind,
            CardKind::Statistic {
                scope: StatisticScope::Lifetime,
                id: Statistic::Trades
            }
        )));
    }
}
