use crate::content::BuildingStage;
use crate::content::{Craft, Purchase};
use crate::queue::{QueueAmount, QueueDirection, QueueTarget};
use crate::{ActionError, Building, Game, HuntAmount, Job, KittenId, Leadership, Resource, Tech};
use crate::{BuildAmount, CraftAmount, SaleAmount};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    ChangeBuildingActive {
        building: Building,
        change: crate::ActivationChange,
    },
    RedeemGift(crate::eldermass::EldermassDate),
    ClearJobs,
    CreateLoadout,
    UpdateLoadout(usize),
    DeleteLoadout(usize),
    DeleteAllLoadouts,
    PinLoadout(usize),
    ToggleDefaultLoadouts,
    ApplyLoadout(usize),
    BuyBlackcoin,
    SellBlackcoin,
    CrashBlackcoin,
    SetBlackcoinMode(crate::market::BlackcoinPriceMode),
    SetSetting {
        setting: crate::settings::GameplaySetting,
        enabled: bool,
    },
    Undo,
    ShatterTimeCrystals(u64),
    ShatterUsingHeat(u64),
    LaunchMission(crate::content::Mission),
    BuildSpace {
        building: crate::content::SpaceBuilding,
        amount: BuildAmount,
    },
    SellSpace {
        building: crate::content::SpaceBuilding,
        amount: SaleAmount,
    },
    ToggleSpaceBuilding(crate::content::SpaceBuilding),
    ChangeSpaceActive {
        building: crate::content::SpaceBuilding,
        delta: i64,
    },
    BuildTime {
        upgrade: crate::TimeUpgrade,
        amount: BuildAmount,
    },
    ToggleTimeUpgrade(crate::TimeUpgrade),
    ChangeTimeActive {
        upgrade: crate::TimeUpgrade,
        delta: i32,
    },
    AutomateTimeUpgrade(crate::content::ChronoforgeUpgrade),
    FixCryochambers(BuildAmount),
    ToggleTimeAcceleration,
    ToggleChallenge(crate::content::Challenge),
    ClaimReserves,
    BurnParagon,
    BuyReligious {
        upgrade: crate::ReligiousUpgrade,
        amount: BuildAmount,
    },
    SellReligious {
        upgrade: crate::content::ReligionUpgrade,
        amount: SaleAmount,
    },
    SignPact {
        pact: crate::content::Pact,
        amount: BuildAmount,
    },
    RepayPactDebt,
    ReligiousTransform {
        transform: crate::ReligiousTransform,
        amount: crate::TransformAmount,
    },
    RefineTears(u32),
    Praise,
    Adore,
    Transcend,
    DisableHolyGenocide,
    PinTradePartner(crate::content::Race),
    AutoPinElders,
    Explore,
    BuildEmbassy {
        nation: crate::EmbassyNation,
        amount: BuildAmount,
    },
    FeedElders(crate::diplomacy::FeedAmount),
    Trade {
        race: crate::content::Race,
        amount: crate::TradeAmount,
    },
    Gather,
    Refine,
    RefineBatch,
    Build(Building),
    BuildBatch {
        building: Building,
        amount: BuildAmount,
    },
    SellBatch {
        building: Building,
        amount: SaleAmount,
    },
    SetStage {
        building: Building,
        stage: BuildingStage,
    },
    Purchase(Purchase),
    Craft(Craft, u32),
    CraftBatch {
        craft: Craft,
        amount: CraftAmount,
    },
    Toggle(Building),
    Sell(Building),
    Automate(Building),
    Assign(Job),
    Unassign(Job),
    Festival(u32),
    Hunt(HuntAmount),
    AssignEngineer(Craft),
    UnassignEngineer(Craft),
    MakeLeader(KittenId),
    RemoveLeader,
    Promote(KittenId),
    PromoteAll,
    PromoteRepeatedly,
    OptimizeJobs,
    Favorite(KittenId),
    UnassignKitten(KittenId),
    Research(Tech),
    Enqueue {
        target: QueueTarget,
        amount: QueueAmount,
    },
    RemoveQueued {
        index: usize,
        count: u64,
    },
    MoveQueued {
        index: usize,
        direction: QueueDirection,
    },
    Observe,
    TogglePause,
}

impl Game {
    pub fn execute_at(
        &mut self,
        action: Action,
        now_ms: u64,
        random: &mut impl FnMut() -> f64,
    ) -> Result<crate::Outcome, ActionError> {
        if matches!(action, Action::TogglePause) {
            self.toggle_pause_at(now_ms);
            return Ok(crate::Outcome {
                messages: vec![
                    if self.paused {
                        "Game pawsed."
                    } else {
                        "Game resumed."
                    }
                    .to_owned(),
                ],
                housing_confirmation: None,
            });
        }
        self.execute(action, random)
    }

    /// Executes one action using draws in [0, 1) from the caller's random source.
    pub fn execute(
        &mut self,
        action: Action,
        random: &mut impl FnMut() -> f64,
    ) -> Result<crate::Outcome, ActionError> {
        let message = match action {
            Action::ChangeBuildingActive { building, change } => {
                self.change_building_active(building, change)?
            }
            Action::RedeemGift(date) => self.redeem_gift(date)?.to_string(),
            Action::ClearJobs => self.clear_jobs()?,
            Action::CreateLoadout => self.create_loadout()?,
            Action::UpdateLoadout(index) => self.update_loadout(index)?,
            Action::DeleteLoadout(index) => self.delete_loadout(index)?,
            Action::DeleteAllLoadouts => self.delete_all_loadouts()?,
            Action::PinLoadout(index) => self.pin_loadout(index)?,
            Action::ToggleDefaultLoadouts => self.toggle_default_loadouts()?,
            Action::ApplyLoadout(index) => self.apply_loadout(index)?,
            Action::BuyBlackcoin => self.buy_blackcoin()?,
            Action::SellBlackcoin => self.sell_blackcoin()?,
            Action::CrashBlackcoin => self.crash_blackcoin(random)?,
            Action::SetBlackcoinMode(mode) => self.set_blackcoin_mode(mode),
            Action::SetSetting { setting, enabled } => self.set_setting(setting, enabled),
            Action::Undo => return Ok(self.undo_last_action()),
            Action::ShatterTimeCrystals(amount) => {
                return self.shatter_time_crystals(amount, random);
            }
            Action::ShatterUsingHeat(amount) => return self.shatter_using_heat(amount, random),
            Action::LaunchMission(id) => self.launch_mission(id)?,
            Action::BuildSpace { building, amount } => {
                self.build_space_buildings(building, amount)?
            }
            Action::SellSpace { building, amount } => {
                self.sell_space_buildings(building, amount)?
            }
            Action::ToggleSpaceBuilding(id) => self.toggle_space_building(id)?,
            Action::ChangeSpaceActive { building, delta } => {
                self.change_space_active(building, delta)?
            }
            Action::BuildTime { upgrade, amount } => self.build_time_upgrade(upgrade, amount)?,
            Action::ToggleTimeUpgrade(id) => self.toggle_time_upgrade(id)?,
            Action::ChangeTimeActive { upgrade, delta } => {
                self.adjust_time_upgrade(upgrade, delta)?
            }
            Action::AutomateTimeUpgrade(id) => self.automate_time_upgrade(id)?,
            Action::FixCryochambers(amount) => self.fix_cryochambers(amount)?,
            Action::ToggleTimeAcceleration => self.toggle_time_acceleration(),
            Action::ToggleChallenge(id) => self.toggle_challenge(id)?,
            Action::ClaimReserves => self.claim_reserves()?,
            Action::BurnParagon => self.burn_paragon()?,
            Action::BuyReligious { upgrade, amount } => {
                self.buy_religious_upgrade(upgrade, amount)?
            }
            Action::SellReligious { upgrade, amount } => {
                self.sell_religion_upgrade(upgrade, amount)?
            }
            Action::SignPact { pact, amount } => self.sign_pact(pact, amount)?,
            Action::RepayPactDebt => self.repay_pact_debt()?,
            Action::ReligiousTransform { transform, amount } => {
                self.transform_religious_resource(transform, amount)?
            }
            Action::RefineTears(count) => self.refine_tears(count)?,
            Action::Praise => self.praise()?,
            Action::Adore => self.adore()?,
            Action::Transcend => self.transcend()?,
            Action::DisableHolyGenocide => self.disable_holy_genocide()?,
            Action::PinTradePartner(race) => {
                if !self.diplomacy.discovered.contains(race) {
                    return Err(ActionError::TradeLocked);
                }
                if !self.diplomacy.pinned.remove(race) {
                    self.diplomacy.pinned.insert(race);
                }
                format!(
                    "{} pinned: {}.",
                    race.label(),
                    self.diplomacy.pinned.contains(race)
                )
            }
            Action::AutoPinElders => {
                self.diplomacy.elders.auto_pin = !self.diplomacy.elders.auto_pin;
                format!("Elders automatic pin: {}.", self.diplomacy.elders.auto_pin)
            }
            Action::Explore => self.explore(random)?,
            Action::BuildEmbassy { nation, amount } => self.build_embassies(nation, amount)?,
            Action::FeedElders(amount) => self.feed_elders(amount)?,
            Action::Trade { race, amount } => self.trade(race, amount, random)?,
            Action::Enqueue { target, amount } => self.enqueue(target, amount)?,
            Action::RemoveQueued { index, count } => self.remove_queued(index, count)?,
            Action::MoveQueued { index, direction } => self.move_queued(index, direction)?,
            Action::Hunt(amount) => self.hunt(amount, random)?,
            Action::AssignEngineer(craft) => self.specialize_engineer(craft, true)?,
            Action::UnassignEngineer(craft) => self.specialize_engineer(craft, false)?,
            Action::Gather => {
                // Gathering increments the raw value, including above storage capacity.
                self.resources[Resource::Catnip].amount += 1.0;
                "Gathered 1 catnip.".to_owned()
            }
            Action::Refine => self.refine(1)?,
            Action::RefineBatch => self.refine(100)?,
            Action::Build(building) => self.build(building)?,
            Action::BuildBatch { building, amount } => self.build_buildings(building, amount)?,
            Action::SellBatch { building, amount } => self.sell_buildings(building, amount)?,
            Action::SetStage { building, stage } => self.change_building_stage(building, stage)?,
            Action::Purchase(item) => self.purchase(item, random)?,
            Action::Craft(resource, count) => self.craft(resource, count)?,
            Action::CraftBatch { craft, amount } => self.craft_batch(craft, amount)?,
            Action::Toggle(building) => self.toggle(building)?,
            Action::Sell(building) => self.sell(building)?,
            Action::Automate(building) => self.toggle_building_automation(building)?,
            Action::MakeLeader(id) => self.make_leader(id)?,
            Action::RemoveLeader => {
                self.census_action_allowed()?;
                self.village.leader = Leadership::Vacant;
                "Leader removed.".to_owned()
            }
            Action::Promote(id) => self.promote_kitten(id)?,
            Action::PromoteAll => self.promote_all(false)?,
            Action::PromoteRepeatedly => self.promote_all(true)?,
            Action::OptimizeJobs => self.optimize_jobs()?,
            Action::Favorite(id) => {
                self.census_action_allowed()?;
                let kitten = self
                    .village
                    .kittens
                    .iter_mut()
                    .find(|kitten| kitten.id == id)
                    .ok_or(ActionError::KittenMissing)?;
                kitten.favorite = !kitten.favorite;
                format!(
                    "{} {} favorite: {}.",
                    kitten.name, kitten.surname, kitten.favorite
                )
            }
            Action::UnassignKitten(id) => self.unassign_kitten(id)?,
            Action::Assign(job) => {
                self.assign_worker(job)?;
                if job == Job::Ambassador {
                    self.recalculate_ambassadors();
                }
                format!("Assigned a {}.", job.label())
            }
            Action::Unassign(job) => {
                if self.workers(job) == 0 {
                    return Err(ActionError::NoWorkers);
                }
                self.remove_workers(job, 1);
                if job == Job::Ambassador {
                    self.recalculate_ambassadors();
                }
                format!("Unassigned a {}.", job.label())
            }
            Action::Festival(count) => self.hold_festival(count)?,
            Action::Research(tech) => {
                if !self.tech_unlocked(tech) {
                    return Err(ActionError::TechnologyLocked);
                }
                self.research_technology(tech, random)?
            }
            Action::Observe => self.observe(random)?,
            Action::TogglePause => {
                self.paused = !self.paused;
                if self.paused {
                    "Game pawsed."
                } else {
                    "Game resumed."
                }
                .to_owned()
            }
        };
        Ok(crate::Outcome {
            messages: vec![message],
            housing_confirmation: None,
        })
    }

    fn refine(&mut self, count: u32) -> Result<String, ActionError> {
        let craft = Craft::Wood;
        let mut prices = self.craft_prices(craft);
        for price in &mut prices {
            price.amount *= f64::from(count);
        }
        if !self.can_afford(&prices) {
            return Err(ActionError::InsufficientCatnip);
        }
        let gain = f64::from(count) * (1.0 + self.craft_ratio(craft));
        self.pay(&prices);
        let gain = self.add(Resource::Wood, gain);
        self.record_undo(crate::undo::UndoAction::Craft {
            output: Resource::Wood,
            gained: gain,
            spent: prices,
        });
        Ok(format!("Refined catnip into {gain:.3} wood."))
    }

    pub(crate) fn observe(
        &mut self,
        random: &mut impl FnMut() -> f64,
    ) -> Result<String, ActionError> {
        if self.observe_remaining == 0 {
            return Err(ActionError::NoObservation);
        }
        Ok(self.finish_observation(random))
    }
    pub(crate) fn finish_observation(&mut self, random: &mut impl FnMut() -> f64) -> String {
        self.observe_remaining = 0;
        self.statistics.lifetime.observations += 1.0;
        let celestial = if self.upgrade(crate::content::Upgrade::CelestialMechanics) {
            if self.iron_will { 1.6 } else { 1.2 }
        } else {
            1.0
        };
        let mut science =
            25.0 * celestial * (1.0 + self.effect(crate::content::Effect::ScienceRatio));
        if self.research.researched.contains(Tech::Astronomy) {
            let chance = self.astronomical_chance();
            let charts = if chance <= 1.0 {
                1.0
            } else {
                chance.floor()
                    + f64::from((random() * 10000.0).floor() < (chance - chance.floor()) * 10000.0)
            };
            science *= charts;
            self.add(Resource::Starchart, charts);
        }
        let gain = self.add(Resource::Science, science);
        format!("Observed an astronomical event: +{gain:.2} science.")
    }
}
