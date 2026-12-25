use crate::content::{Challenge, Craft, Effect, Perk, Policy, Price, Rarity, Upgrade};
use crate::math::limited_dr;
use crate::{ActionError, Building, Game, Job, JobBehavior, Resource, Tech};

impl Game {
    pub fn village_visible(&self) -> bool {
        self.unlocked_tabs.contains(crate::content::Tab::Village)
            || self.active(Building::Hut) > 0
            || self.resources[Resource::Kittens].unlocked
            || self.resources[Resource::Zebras].unlocked
            || self.item_count(crate::content::VoidUpgrade::UsedCryochambers) > 0
    }

    pub fn jobs_panel_visible(&self) -> bool {
        self.village_visible() && (!self.iron_will || !self.village.kittens.is_empty())
    }

    pub(crate) fn update_village_visibility(&mut self) {
        if self.village_visible() {
            self.unlocked_tabs.insert(crate::content::Tab::Village);
        }
    }

    pub fn clear_jobs(&mut self) -> Result<String, ActionError> {
        if !self.jobs_panel_visible() {
            return Err(ActionError::JobLocked);
        }
        for kitten in &mut self.village.kittens {
            kitten.job = None;
            kitten.engineer_specialty = None;
        }
        Ok("Cleared all jobs.".to_owned())
    }

    pub fn housing(&self) -> i64 {
        self.village.housing_limit
    }
    pub fn happiness(&self) -> f64 {
        self.village.happiness
    }

    fn diligent_kittens(&self) -> usize {
        let population = self.village.kittens.len();
        if self.challenge_active(Challenge::Anarchy) {
            (population as f64 * (1.0 - self.effect(Effect::KittenLaziness)))
                .round()
                .max(0.0) as usize
        } else {
            population
        }
    }

    pub fn free_kittens(&self) -> usize {
        let working = self
            .village
            .kittens
            .iter()
            .filter(|kitten| kitten.job.is_some())
            .count();
        self.diligent_kittens().saturating_sub(working)
    }

    pub fn craft_engineers(&self, craft: Craft) -> usize {
        self.village
            .kittens
            .iter()
            .filter(|kitten| {
                kitten.job == Some(Job::Engineer) && kitten.engineer_specialty == Some(craft)
            })
            .count()
    }

    pub fn job_limit(&self, job: Job) -> usize {
        job.worker_limit(self)
    }

    pub fn festival_prices(&self, count: u32) -> [Price; 3] {
        [
            (Resource::Manpower, 1500.0),
            (Resource::Culture, 5000.0),
            (Resource::Parchment, 2500.0),
        ]
        .map(|(resource, amount)| Price {
            resource,
            amount: amount * f64::from(count),
        })
    }

    pub(crate) fn hold_festival(&mut self, count: u32) -> Result<String, ActionError> {
        if !self.research.researched.contains(Tech::Drama) {
            return Err(ActionError::FestivalLocked);
        }
        if count == 0 || count > 1 && !self.perk(Perk::Carnivals) {
            return Err(ActionError::InvalidFestivalAmount);
        }
        let days = if self.perk(Perk::Carnivals) {
            self.calendar
                .festival_days
                .checked_add(400 * u64::from(count))
                .ok_or(ActionError::FestivalLimit)?
        } else {
            400
        };
        let prices = self.festival_prices(count);
        if !self.can_afford(&prices) {
            return Err(ActionError::InsufficientResources);
        }
        self.pay(&prices);
        self.calendar.festival_days = days;
        Ok(format!("Festival: {days} days remaining."))
    }

    pub(crate) fn remove_workers(&mut self, job: Job, count: usize) {
        let mut workers: Vec<_> = self
            .village
            .kittens
            .iter()
            .enumerate()
            .rev()
            .filter(|(_, kitten)| kitten.job == Some(job))
            .map(|(index, _)| index)
            .collect();
        if self.upgrade(Upgrade::Register) && self.leader().is_some() {
            workers.sort_by(|&a, &b| {
                self.village.kittens[a].skills[job as usize]
                    .total_cmp(&self.village.kittens[b].skills[job as usize])
                    .then_with(|| {
                        self.village
                            .leader
                            .is_appointed(self.village.kittens[a].id)
                            .cmp(&self.village.leader.is_appointed(self.village.kittens[b].id))
                    })
            });
        }
        if job == Job::Engineer {
            workers.sort_by_key(|&index| self.village.kittens[index].engineer_specialty.is_some());
        }
        for index in workers.into_iter().take(count) {
            let kitten = &mut self.village.kittens[index];
            kitten.engineer_specialty = None;
            kitten.job = None;
        }
        self.refresh_jobs();
    }

    pub(crate) fn update_village(
        &mut self,
        random: &mut impl FnMut() -> f64,
        events: &mut Vec<String>,
    ) {
        let base = self.effect(Effect::MaxKittens).floor();
        self.village.base_housing_limit = base as i64;
        self.village.housing_limit =
            (base * (1.0 + limited_dr(self.effect(Effect::MaxKittensRatio), 1.0)) + 0.5).floor()
                as i64;
        let deficit = self.amount(Resource::Catnip) + self.net_rate(Resource::Catnip);
        let freezing = self.challenge_active(Challenge::WinterIsComing)
            && (self.village.kittens.len() as i64) > self.housing()
            && self.calendar.weather == Some(crate::Weather::Cold);
        let starving = !self.village.kittens.is_empty() && (deficit < 0.0 || freezing);
        if starving {
            // JavaScript rounds negative half-integers toward positive infinity.
            if (deficit + 0.5).floor().abs() > 0.0 && self.village.death_timeout <= 0 {
                if let Some(kitten) = self.village.kittens.pop()
                    && self.village.leader.kitten() == Some(kitten.id)
                {
                    self.village.leader = crate::Leadership::Vacant;
                }
                self.village.dead_kittens = self.village.dead_kittens.saturating_add(1);
                self.statistics.lifetime.kittens_dead += 1.0;
                self.village.death_timeout = 25;
                self.refresh_jobs();
                self.refresh_rates();
                events.push(
                    if deficit < 0.0 {
                        "A kitten has starved."
                    } else {
                        "A kitten has frozen."
                    }
                    .to_owned(),
                );
            } else {
                self.village.death_timeout = self.village.death_timeout.saturating_sub(1);
            }
        }
        if !starving && (self.village.kittens.len() as i64) < self.housing() {
            self.grow_village(1.0, random, events);
        }
        self.update_skills(1.0);
        for job in Job::ALL {
            let excess = self.workers(job).saturating_sub(self.job_limit(job));
            if excess > 0 {
                self.remove_workers(job, excess);
            }
        }
        if self
            .village
            .kittens
            .iter()
            .filter(|kitten| kitten.job.is_some())
            .count()
            > self.diligent_kittens()
        {
            for kitten in &mut self.village.kittens {
                kitten.job = None;
                kitten.engineer_specialty = None;
            }
        }
        if self.challenge_active(Challenge::Anarchy) {
            self.village.leader = crate::Leadership::Vacant;
        }
        self.update_happiness();
        self.supply_ambassadors();
        for biome in crate::state::Biome::ALL {
            let _ = random();
            if !self.village.fauna.contains(biome)
                && (random() * 10000.0).floor()
                    <= if biome == crate::state::Biome::Forest {
                        1500.0
                    } else {
                        1000.0
                    }
            {
                let _ = random();
                let _ = random();
                self.village.fauna.insert(biome);
            }
        }
        self.update_village_visibility();
    }

    fn grow_village(
        &mut self,
        times: f64,
        random: &mut impl FnMut() -> f64,
        events: &mut Vec<String>,
    ) {
        let mut growth = 0.01 * (1.0 + self.effect(Effect::KittenGrowthRatio));
        if self.calendar.festival_days > 0 {
            growth *= 2.0 + self.effect(Effect::FestivalArrivalRatio);
        }
        let slowdown =
            self.pollution.effects.arrival_slowdown + self.effect(Effect::ArrivalSlowdown);
        if slowdown > 1.0 {
            growth /= slowdown;
        }
        self.village.growth_progress += growth * times;
        if self.village.growth_progress >= 1.0 {
            let arrivals = self.village.growth_progress.floor();
            self.village.growth_progress -= arrivals;
            let arrivals = (arrivals as usize)
                .min((self.housing() - self.village.kittens.len() as i64).max(0) as usize);
            for _ in 0..arrivals {
                if self
                    .village
                    .add_kitten((random() * 1000000.0).floor() as u32)
                    .is_none()
                {
                    events.push("Kitten identifier limit reached.".to_owned());
                    break;
                }
                self.statistics.lifetime.kittens_born += 1.0;
                if self.housing() <= 10 && times == 1.0 {
                    events.push("A kitten has joined your village.".to_owned());
                }
            }
            if (self.village.kittens.len() as i64) >= self.housing() {
                self.village.growth_progress = 0.0;
            }
        }
    }

    pub(crate) fn village_fast_forward(
        &mut self,
        days: f64,
        random: &mut impl FnMut() -> f64,
        events: &mut Vec<String>,
    ) {
        let times = days * 10.0;
        self.supply_ambassadors_for(times);
        let base = self.effect(Effect::MaxKittens).floor();
        self.village.housing_limit =
            (base * (1.0 + limited_dr(self.effect(Effect::MaxKittensRatio), 1.0)) + 0.5).floor()
                as i64;
        if (self.village.kittens.len() as i64) < self.housing() {
            self.grow_village(times, random, events);
        }
        self.update_skills(times);
    }

    pub(crate) fn update_happiness(&mut self) {
        let population = self.village.kittens.len();
        let mut happiness = 100.0;
        if population > 5 && !self.policy(Policy::Fascism) {
            happiness -=
                (population - 5) as f64 * 2.0 * (1.0 + self.effect(Effect::UnhappinessRatio));
        }
        happiness += self.effect(Effect::Happiness)
            + self.effect(Effect::EnvironmentHappinessBonus)
            + self.effect(Effect::EnvironmentUnhappiness)
            + self.pollution.effects.happiness
            + self.effect(Effect::ChallengeHappiness);
        let per_luxury = 10.0 + self.effect(Effect::LuxuryHappinessBonus);
        for resource in Resource::ALL.into_iter().rev() {
            let rarity = resource.definition().rarity;
            if rarity != Rarity::Common && self.amount(resource) > 0.0 {
                happiness += per_luxury;
                if resource == Resource::ElderBox && self.amount(Resource::WrappingPaper) > 0.0 {
                    happiness -= per_luxury;
                }
                if rarity == Rarity::Uncommon {
                    happiness += self.effect(Effect::ConsumableLuxuryHappiness);
                }
            }
        }
        if self.calendar.festival_days > 0 {
            happiness += 30.0 * (1.0 + self.effect(Effect::FestivalRatio));
        }
        happiness += self.amount(Resource::Karma)
            * if self.policy(Policy::UpfrontPayment) {
                self.debt_penalty_ratio().max(0.1)
            } else {
                1.0
            };
        happiness -= (population as i64 - self.housing()).max(0) as f64 * 2.0;
        self.village.happiness = happiness.max(25.0) / 100.0;
    }

    fn update_skills(&mut self, mut times: f64) {
        let population = self.village.kittens.len();
        let frequency = if population > 100 { 5 } else { 1 };
        if times == 1.0 && !self.ticks.is_multiple_of(frequency) {
            return;
        }
        if times == 1.0 {
            times = frequency as f64;
        }
        let modifier = if (population as i64) <= self.housing() {
            1.0 / (1.0 + limited_dr(self.effect(Effect::MaxKittensRatio), 1.0))
        } else {
            1.0
        };
        let base = if self.upgrade(Upgrade::Internet) {
            (population as f64 * modifier / 10000.0).max(0.01)
        } else {
            0.01
        };
        let experience = (base + self.effect(Effect::SkillXP)) * times;
        let networks = self.upgrade(Upgrade::NeuralNetworks);
        let anarchy = self.challenge_active(Challenge::Anarchy);
        let workers = Job::ALL.map(|job| {
            if self.job_unlocked(job) {
                self.workers(job)
            } else {
                0
            }
        });
        for kitten in self.village.kittens.iter_mut().rev() {
            if kitten.experience == 0.0 {
                kitten.experience = kitten.skills.iter().sum();
            }
            if let Some(job) = kitten.job
                && !anarchy
                && self.calendar.day >= 0.0
            {
                if job != Job::Engineer || kitten.engineer_specialty.is_some() {
                    kitten.skills[job as usize] =
                        (kitten.skills[job as usize] + experience).min(20001.0);
                    kitten.experience += experience;
                }
                for other in Job::ALL.into_iter().rev() {
                    let skill = &mut kitten.skills[other as usize];
                    if networks {
                        if workers[other as usize] > 0 && *skill != 20001.0 {
                            *skill = (*skill + times * 0.001 * workers[other as usize] as f64)
                                .min(20001.0);
                        }
                    } else if other != job && *skill > 0.0 {
                        let decay = (0.001 * times).min(*skill);
                        *skill -= decay;
                        kitten.experience -= decay;
                    }
                }
            }
        }
    }

    pub(crate) fn refresh_jobs(&mut self) {
        self.village.engineer_production.fill(0.0);
        self.diplomacy.ambassadors.production = Default::default();
        for state in self.resources.iter_mut() {
            state.job_production = 0.0;
        }
        let happiness = self.happiness()
            + (self.happiness() - 1.0) * self.effect(Effect::HappinessKittenProductionRatio);
        let production = Job::ALL.map(|job| job.resource_production(self));
        let mut shared_leader = self
            .leader()
            .map(|kitten| self.leader_production_multiplier(kitten.rank));
        for index in 0..self.village.kittens.len() {
            let kitten = &self.village.kittens[index];
            if self.village.leader.is_appointed(kitten.id)
                && self.policy(Policy::Theocracy)
                && kitten.job != Some(Job::Priest)
            {
                self.village.leader = crate::Leadership::Vacant;
                shared_leader = None;
            }
            if let Some(job) = kitten.job {
                let skill = kitten.skills[job as usize];
                let mut bonus = Job::skill_bonus(skill);
                if skill >= 9000.0 {
                    bonus *= 1.0 + self.effect(Effect::MasterSkillMultiplier);
                }
                bonus *= 1.0 + self.effect(Effect::SkillMultiplier);
                if self.challenge_active(Challenge::Anarchy) {
                    bonus = 0.0;
                }
                if job == Job::Ambassador {
                    let leader = if self.village.leader.is_appointed(kitten.id) {
                        self.leader_production_multiplier(kitten.rank)
                    } else {
                        shared_leader.map_or(1.0, |multiplier| {
                            1.0 + (multiplier - 1.0) * self.effect(Effect::BoostFromLeader)
                        })
                    };
                    let factor = (1.0 + bonus)
                        * (1.0
                            + self.effect(Effect::AmbassadorBoostPerRank) * f64::from(kitten.rank))
                        * leader
                        * happiness;
                    let state = &mut self.diplomacy.ambassadors;
                    state.production.add_worker(
                        factor,
                        state.culture_per_worker,
                        state.spice_per_worker,
                    );
                }
                for rate in &production[job as usize] {
                    let mut amount = rate.per_tick + rate.per_tick * bonus;
                    if job == Job::Ambassador {
                        amount *= 1.0
                            + self.effect(Effect::AmbassadorBoostPerRank) * f64::from(kitten.rank);
                    }
                    if amount > 0.0 {
                        if self.village.leader.is_appointed(kitten.id) {
                            amount *= self.leader_production_multiplier(kitten.rank);
                        } else if let Some(multiplier) = shared_leader {
                            amount *=
                                1.0 + (multiplier - 1.0) * self.effect(Effect::BoostFromLeader);
                        }
                        amount *= happiness;
                    }
                    self.resources[rate.resource].job_production += amount;
                }
                if job == Job::Engineer
                    && let Some(craft) = kitten.engineer_specialty
                {
                    let automation = if craft == Craft::Eludium {
                        self.effect(Effect::EludiumAutomationBonus)
                    } else {
                        0.0
                    };
                    let mut amount = 1.0 + automation;
                    let difference =
                        i64::from(craft.definition().numbers.tier) - i64::from(kitten.rank);
                    if difference > 0 {
                        amount -= amount * difference as f64 * 0.15;
                    }
                    amount += amount * bonus;
                    if amount > 0.0 {
                        if self.village.leader.is_appointed(kitten.id) {
                            amount *= self.leader_production_multiplier(kitten.rank);
                        } else if let Some(multiplier) = shared_leader {
                            amount *=
                                1.0 + (multiplier - 1.0) * self.effect(Effect::BoostFromLeader);
                        }
                        amount *= happiness;
                    }
                    self.village.engineer_production[craft as usize] += amount;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Action, Kitten, KittenId};

    #[test]
    fn festival_overflow_does_not_charge_resources() {
        let mut game = Game::default();
        game.research.researched.insert(Tech::Drama);
        game.items.perks.researched.insert(Perk::Carnivals);
        game.calendar.festival_days = u64::MAX;
        for price in game.festival_prices(1) {
            game.resources[price.resource].amount = price.amount;
        }
        let before = game.clone();
        assert_eq!(
            game.execute(Action::Festival(1), &mut || 0.5),
            Err(ActionError::FestivalLimit)
        );
        assert_eq!(game, before);
    }

    #[test]
    fn unassigning_engineers_prefers_idle_workers_and_derives_craft_counts() {
        let mut game = Game::default();
        game.village.unlocked_jobs.insert(Job::Engineer);
        game.village.kittens = vec![
            Kitten {
                job: Some(Job::Engineer),
                ..Kitten::default()
            },
            Kitten {
                id: KittenId(1),
                job: Some(Job::Engineer),
                engineer_specialty: Some(Craft::Beam),
                ..Kitten::default()
            },
        ];
        game.village.next_kitten_id = 2;
        assert_eq!(game.craft_engineers(Craft::Beam), 1);
        game.execute(Action::Unassign(Job::Engineer), &mut || 0.5)
            .unwrap();
        assert!(game.village.kittens[0].job.is_none());
        assert_eq!(game.craft_engineers(Craft::Beam), 1);
        game.execute(Action::Unassign(Job::Engineer), &mut || 0.5)
            .unwrap();
        assert_eq!(game.craft_engineers(Craft::Beam), 0);
        assert!(
            game.village
                .kittens
                .iter()
                .all(|kitten| kitten.engineer_specialty.is_none())
        );
    }
}
