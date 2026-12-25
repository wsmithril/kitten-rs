use crate::buildings::BuildingBehavior;
use crate::content::{
    BuildingStage, ChronoforgeUpgrade, Definition, Effect, EffectUpdate, EffectUpdates, Pact,
    Policy, Price, Race, ReligionUpgrade, SpaceBuilding, VoidUpgrade, ZigguratUpgrade,
};
use crate::{
    Building, EmbassyNation, Game, Job, Outcome, ReligionBehavior, ReligiousUpgrade, Resource,
    ResourceBehavior, TICKS_PER_SECOND, TimeUpgrade, TimeUpgradeBehavior,
};

/// A controller whose purchased quantity can be compensated by Undo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UndoTarget {
    Building(Building),
    Space(SpaceBuilding),
    Ziggurat(ZigguratUpgrade),
    Religion(ReligionUpgrade),
    Chronoforge(ChronoforgeUpgrade),
    VoidSpace(VoidUpgrade),
    Embassy(EmbassyNation),
    Pact(Pact),
}

/// Data captured when a reversible operation succeeds.
#[derive(Clone, Debug, PartialEq)]
pub enum UndoAction {
    RemoveBuilt {
        target: UndoTarget,
        count: u32,
    },
    RestoreSold {
        target: UndoTarget,
        count: u32,
    },
    RestoreStage {
        building: Building,
        previous: BuildingStage,
    },
    Craft {
        output: Resource,
        gained: f64,
        spent: Vec<Price>,
    },
    Trade {
        race: Race,
        gained: Vec<Price>,
        spent: Vec<Price>,
        count: f64,
    },
    Refine {
        from: Resource,
        to: Resource,
        spent: f64,
        gained: f64,
    },
    Praise {
        faith_spent: f64,
        worship_gained: f64,
    },
    Adore {
        worship_before: f64,
        epiphany_gained: f64,
    },
    FixCryochambers {
        count: u32,
    },
}

#[derive(Clone, Debug, PartialEq)]
struct UndoChange {
    remaining_ticks: u32,
    actions: Vec<UndoAction>,
}

/// Ephemeral state for the latest reversible operation. It is not part of a save.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct UndoSession {
    change: Option<UndoChange>,
}
impl UndoSession {
    pub fn is_available(&self) -> bool {
        self.change.is_some()
    }
    pub fn remaining_ticks(&self) -> u32 {
        self.change
            .as_ref()
            .map_or(0, |change| change.remaining_ticks)
    }
    pub fn remaining_seconds(&self) -> u32 {
        self.remaining_ticks() / TICKS_PER_SECOND
    }
    pub fn description(&self, game: &Game) -> Option<String> {
        self.change
            .as_ref()?
            .actions
            .first()
            .map(|action| action.description(game))
    }
}

impl UndoTarget {
    fn definition(self) -> Option<&'static Definition> {
        Some(match self {
            Self::Building(id) => id.definition(),
            Self::Space(id) => id.definition(),
            Self::Ziggurat(id) => id.definition(),
            Self::Religion(id) => id.definition(),
            Self::Chronoforge(id) => id.definition(),
            Self::VoidSpace(id) => id.definition(),
            Self::Pact(id) => id.definition(),
            Self::Embassy(_) => return None,
        })
    }
    fn label(self, game: &Game) -> String {
        match self {
            Self::Building(id) => game.building_label(id).into(),
            Self::Embassy(id) => format!("{} embassy", id.race().label()),
            _ => self.definition().unwrap().label.clone(),
        }
    }
    fn count(self, game: &Game) -> i64 {
        match self {
            Self::Building(id) => game.count(id).into(),
            Self::Space(id) => game.item_count(id).into(),
            Self::Ziggurat(id) => game.item_count(id).into(),
            Self::Religion(id) => game.item_count(id).into(),
            Self::Chronoforge(id) => game.item_count(id).into(),
            Self::VoidSpace(id) => game.item_count(id),
            Self::Pact(id) => game.item_count(id).into(),
            Self::Embassy(id) => game.diplomacy.embassy_level(id).into(),
        }
    }
    fn set_count(self, game: &mut Game, count: i64) {
        match self {
            Self::Building(id) => {
                game.buildings[id].count = count.try_into().expect("building quantity")
            }
            Self::Space(id) => {
                game.items.space[id as usize].count = count.try_into().expect("space quantity")
            }
            Self::Ziggurat(id) => {
                game.items.ziggurat[id as usize].count =
                    count.try_into().expect("ziggurat quantity")
            }
            Self::Religion(id) => {
                game.items.religion[id as usize].count =
                    count.try_into().expect("religion quantity")
            }
            Self::Chronoforge(id) => {
                game.items.chronoforge[id as usize].count =
                    count.try_into().expect("chronoforge quantity")
            }
            Self::VoidSpace(id) => game.items.void_space[id as usize].count = count,
            Self::Pact(id) => {
                game.items.pacts[id as usize].count = count.try_into().expect("pact quantity")
            }
            Self::Embassy(id) => {
                game.diplomacy.embassies[id as usize] = count.try_into().expect("embassy quantity")
            }
        }
    }
    fn active(self, game: &Game) -> Option<i64> {
        Some(match self {
            Self::Building(id) => game.active(id).into(),
            Self::Space(id) => game.item_on(id).into(),
            Self::Ziggurat(id) => game.item_on(id).into(),
            Self::Religion(id) => game.item_on(id).into(),
            Self::Chronoforge(id) => game.item_on(id).into(),
            Self::VoidSpace(id) => game.item_on(id),
            Self::Pact(id) => game.item_on(id).into(),
            Self::Embassy(_) => return None,
        })
    }
    fn set_active(self, game: &mut Game, active: i64) {
        match self {
            Self::Building(id) => {
                game.buildings[id].active = active.try_into().expect("building activity")
            }
            Self::Space(id) => {
                game.items.space[id as usize].active = active.try_into().expect("space activity")
            }
            Self::Ziggurat(id) => {
                game.items.ziggurat[id as usize].active =
                    active.try_into().expect("ziggurat activity")
            }
            Self::Religion(id) => {
                game.items.religion[id as usize].active =
                    active.try_into().expect("religion activity")
            }
            Self::Chronoforge(id) => {
                game.items.chronoforge[id as usize].active =
                    active.try_into().expect("chronoforge activity")
            }
            Self::VoidSpace(id) => game.items.void_space[id as usize].active = active,
            Self::Pact(id) => {
                game.items.pacts[id as usize].active = active.try_into().expect("pact activity")
            }
            Self::Embassy(_) => {}
        }
    }
    fn increment(self, game: &mut Game) {
        let count = self.count(game);
        let all_off = self
            .active(game)
            .is_some_and(|active| count > 0 && active == 0);
        let (togglable, on_off) = match self {
            Self::Building(id) => (
                game.building_togglable(id),
                id.definition().flags.togglable_on_off,
            ),
            Self::Space(id) => (game.space_building_togglable(id), false),
            Self::Chronoforge(id) => (
                game.time_upgrade_togglable(TimeUpgrade::Chronoforge(id)),
                false,
            ),
            Self::VoidSpace(id) => (
                game.time_upgrade_togglable(TimeUpgrade::VoidSpace(id)),
                false,
            ),
            _ => self.definition().map_or((false, false), |row| {
                (
                    row.flags.togglable.unwrap_or(false),
                    row.flags.togglable_on_off,
                )
            }),
        };
        let keep_off = on_off && (all_off || count == 0 && game.amount(Resource::Paragon) == 0.0)
            || togglable && all_off;
        self.set_count(game, count + 1);
        if !keep_off && let Some(active) = self.active(game) {
            self.set_active(game, active + 1);
        }
    }
    fn decrement(self, game: &mut Game) {
        let next = self.count(game) - 1;
        self.set_count(game, next);
        if let Some(active) = self.active(game) {
            self.set_active(game, active.min(next));
        }
    }
    fn prices(self, game: &Game) -> Vec<Price> {
        match self {
            Self::Building(id) => game.building_prices_with_temporary(id, false),
            Self::Space(id) => game.space_building_prices(id),
            Self::Ziggurat(id) => game.religious_prices(ReligiousUpgrade::Ziggurat(id)),
            Self::Religion(id) => game.religious_prices(ReligiousUpgrade::Sun(id)),
            Self::Chronoforge(id) => game.time_upgrade_prices(TimeUpgrade::Chronoforge(id)),
            Self::VoidSpace(id) => game.time_upgrade_prices(TimeUpgrade::VoidSpace(id)),
            Self::Embassy(id) => game.embassy_prices(id),
            Self::Pact(id) => game.pact_prices(id),
        }
    }
    fn metadata_changed(self, game: &mut Game) {
        match self {
            Self::Building(id) => id.on_change(game),
            Self::Space(id) => id.refresh_after_count_change(game),
            Self::Ziggurat(id) => id.recalculate(game),
            Self::Religion(id) => id.recalculate(game),
            Self::Chronoforge(ChronoforgeUpgrade::TimeBoiler) => {}
            Self::Chronoforge(id) => id.recalculate(game),
            Self::VoidSpace(id) => id.recalculate(game),
            Self::Pact(id) => id.recalculate(game),
            Self::Embassy(_) => {}
        }
    }
    fn upgrade_targets(self, game: &mut Game) {
        if let Some(targets) = self.definition().and_then(|row| row.upgrades.as_ref()) {
            game.apply_upgrades(&Some(targets.clone()));
        } else {
            game.refresh_rates();
            game.refresh_rates();
        }
    }
    fn finish_building_manager(self, game: &mut Game) {
        if let Self::Building(id) = self {
            game.apply_upgrades(&Some(EffectUpdates(vec![EffectUpdate::Buildings(vec![
                id,
            ])])));
            self.upgrade_targets(game);
        }
    }
}

impl UndoAction {
    fn description(&self, game: &Game) -> String {
        match self {
            Self::RemoveBuilt { target, count } => {
                format!("Undo building {count} {}.", target.label(game))
            }
            Self::RestoreSold { target, count } => {
                format!("Undo selling {count} {}.", target.label(game))
            }
            Self::RestoreStage { building, previous } => format!(
                "Undo changing {} to {}.",
                building.definition().stage(previous.index()).label,
                game.building_label(*building)
            ),
            Self::Craft { output, gained, .. } => {
                format!("Undo crafting {gained} {}.", output.label())
            }
            Self::Trade { race, count, .. } => {
                format!("Undo trading {count} times with {}.", race.label())
            }
            Self::Refine {
                from,
                to,
                spent,
                gained,
            } => format!(
                "Undo converting {spent} {} into {gained} {}.",
                from.label(),
                to.label()
            ),
            Self::Praise { worship_gained, .. } => {
                format!("Undo praising for {worship_gained} worship.")
            }
            Self::Adore { .. } => "Undo adoring the galaxy.".into(),
            Self::FixCryochambers { count } => format!("Undo fixing {count} cryochambers."),
        }
    }
    fn apply(&self, game: &mut Game, messages: &mut Vec<String>) {
        match self {
            Self::RemoveBuilt {
                target: UndoTarget::Pact(_),
                ..
            } if game.item_on(Pact::Fractured) > 0 => {
                messages.push("The pact cannot be undone after a fracture.".into());
            }
            Self::RemoveBuilt { target, count } => {
                for _ in 0..i64::from(*count).min(target.count(game)) {
                    target.decrement(game);
                    for price in target.prices(game) {
                        if price.resource.is_refundable(game) {
                            game.add(price.resource, price.amount);
                        }
                    }
                }
                target.metadata_changed(game);
                target.upgrade_targets(game);
                target.finish_building_manager(game);
                match target {
                    UndoTarget::Embassy(_) => {
                        game.apply_upgrades(&Some(EffectUpdates(vec![
                            EffectUpdate::Jobs(vec![Job::Ambassador]),
                            EffectUpdate::Policies(vec![
                                Policy::LizardRelationsDiplomats,
                                Policy::NagaRelationsArchitects,
                                Policy::SpiderRelationsGeologists,
                            ]),
                        ])));
                        game.unlock_relations();
                    }
                    UndoTarget::Pact(id) => {
                        if !id.definition().flags.not_add_deficit
                            && game.effect(Effect::PactNecrocornUpfrontCost) <= 0.0
                        {
                            game.religion.necrocorn_debt =
                                (game.religion.necrocorn_debt - 0.5 * f64::from(*count)).max(0.0);
                        }
                        if !id.definition().flags.special {
                            game.apply_upgrades(&Some(EffectUpdates(vec![
                                EffectUpdate::Policies(vec![Policy::FeedingFrenzy]),
                                EffectUpdate::Pacts(vec![Pact::PayDebt]),
                            ])));
                        }
                        game.items.ziggurat[ZigguratUpgrade::BlackPyramid as usize].jammed = false;
                    }
                    _ => {}
                }
            }
            Self::RestoreSold { target, count } => {
                let mut prices = target.prices(game);
                for _ in 0..*count {
                    target.increment(game);
                    for price in prices {
                        if price.resource.is_refundable(game) {
                            game.add(price.resource, -price.amount * 0.5);
                        }
                    }
                    prices = target.prices(game);
                }
                target.finish_building_manager(game);
            }
            Self::RestoreStage { building, previous } => {
                game.buildings[*building].stage = *previous;
                UndoTarget::Building(*building).finish_building_manager(game);
            }
            Self::Craft {
                output,
                gained,
                spent,
            } => {
                if game.amount(*output) < *gained {
                    messages.push(format!("Not enough {} to undo the craft.", output.label()));
                    return;
                }
                game.add(*output, -*gained);
                for price in spent {
                    game.add(price.resource, price.amount);
                }
            }
            Self::Trade {
                gained,
                spent,
                count,
                ..
            } => {
                let missing: Vec<_> = gained
                    .iter()
                    .filter(|price| game.amount(price.resource) < price.amount)
                    .collect();
                if !missing.is_empty() {
                    for price in missing {
                        messages.push(format!(
                            "Not enough {} to undo the trade.",
                            price.resource.label()
                        ));
                    }
                    return;
                }
                for price in gained {
                    game.add(price.resource, -price.amount);
                }
                for price in spent {
                    game.add(price.resource, price.amount);
                }
                game.diplomacy.non_random_trades += count;
                game.diplomacy.penalty_reset_days = 45;
            }
            Self::Refine {
                from,
                to,
                spent,
                gained,
            } => {
                if game.amount(*to) >= *gained {
                    game.add(*from, *spent);
                    game.add(*to, -*gained);
                }
            }
            Self::Praise {
                faith_spent,
                worship_gained,
            } => {
                if game.religion.worship >= *worship_gained {
                    game.religion.worship -= worship_gained;
                    game.add(Resource::Faith, *faith_spent);
                } else {
                    messages.push("Not enough worship to undo praising.".into());
                }
            }
            Self::Adore {
                worship_before,
                epiphany_gained,
            } => {
                if game.religion.epiphany >= *epiphany_gained {
                    game.religion.epiphany -= epiphany_gained;
                    game.religion.worship = *worship_before;
                } else {
                    messages.push("Not enough epiphany to undo adoring.".into());
                }
            }
            Self::FixCryochambers { count } => {
                let count = i64::from(*count).min(game.item_count(VoidUpgrade::Cryochambers));
                let used = &mut game.items.void_space[VoidUpgrade::UsedCryochambers as usize];
                used.count += count;
                used.active += count;
                used.unlocked = true;
                let cryo = &mut game.items.void_space[VoidUpgrade::Cryochambers as usize];
                cryo.count -= count;
                cryo.active -= count;
                for price in game.fix_cryochamber_prices() {
                    game.add(price.resource, price.amount * count as f64);
                }
            }
        }
    }
}

impl Game {
    pub(crate) fn record_undo(&mut self, action: UndoAction) {
        self.record_undo_group(vec![action]);
    }
    pub(crate) fn record_undo_group(&mut self, actions: Vec<UndoAction>) {
        self.undo.change = Some(UndoChange {
            remaining_ticks: 20 * TICKS_PER_SECOND,
            actions,
        });
    }
    pub(crate) fn advance_undo_tick(&mut self) {
        if let Some(change) = &mut self.undo.change {
            change.remaining_ticks -= 1;
            if change.remaining_ticks == 0 {
                self.undo.change = None;
            }
        }
    }
    pub fn undo_last_action(&mut self) -> Outcome {
        let mut outcome = Outcome::default();
        let Some(change) = self.undo.change.take() else {
            return outcome;
        };
        for action in change.actions {
            action.apply(self, &mut outcome.messages);
            outcome.messages.push(action.description(self));
        }
        outcome
    }
}
