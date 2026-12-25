use crate::content::{KittenTrait, Policy, Price, Upgrade};
use crate::math::{limited_dr, unlimited_dr};
use crate::{ActionError, Game, Job, Kitten, KittenId, Leadership, Resource, Tech};

impl Game {
    pub fn kitten(&self, id: KittenId) -> Option<&Kitten> {
        self.village.kittens.iter().find(|kitten| kitten.id == id)
    }
    pub fn census_unlocked(&self) -> bool {
        self.research.researched.contains(Tech::Civil)
    }
    pub fn management_unlocked(&self) -> bool {
        self.upgrade(Upgrade::Register)
            && !self.challenge_active(crate::content::Challenge::Anarchy)
    }
    pub fn leader(&self) -> Option<&Kitten> {
        self.village.leader.kitten().and_then(|id| self.kitten(id))
    }
    pub fn leader_production_multiplier(&self, rank: u32) -> f64 {
        let base = if rank == 0 {
            1.0
        } else {
            (f64::from(rank) + 1.0) / 1.4
        };
        base * if self.policy(Policy::Authocracy) {
            2.0
        } else {
            1.0
        }
    }
    pub fn leader_trait_bonus(&self, aptitude: KittenTrait) -> f64 {
        if self
            .leader()
            .is_none_or(|kitten| kitten.aptitude != aptitude)
        {
            return 0.0;
        }
        let burned = 1.0 + unlimited_dr(self.amount(Resource::BurnedParagon), 500.0);
        let monarchy = if self.policy(Policy::Monarchy) {
            1.95
        } else {
            1.0
        };
        match aptitude {
            KittenTrait::Engineer => 0.05 * burned * monarchy,
            KittenTrait::Metallurgist => 0.1 * burned * monarchy,
            KittenTrait::Chemist => 0.075 * burned * monarchy,
            KittenTrait::Merchant => 0.03 * burned * monarchy,
            KittenTrait::Manager => 0.5 * burned * monarchy,
            KittenTrait::Scientist => limited_dr(0.05 * burned * monarchy, 1.0),
            KittenTrait::Wise => limited_dr((0.09 + 0.01 * burned) * monarchy, 1.0),
            KittenTrait::None => 0.0,
        }
    }
    pub(crate) fn leader_discount(&self, prices: &mut [Price], aptitude: KittenTrait) {
        let bonus = self.leader_trait_bonus(aptitude);
        for price in prices {
            let applies = match aptitude {
                KittenTrait::Scientist => price.resource == Resource::Science,
                KittenTrait::Wise => matches!(price.resource, Resource::Faith | Resource::Gold),
                _ => false,
            };
            let discount = price.amount * bonus;
            if applies && discount.is_finite() {
                price.amount -= discount;
            }
        }
    }
    pub fn research_prices(&self, tech: Tech) -> Vec<Price> {
        let mut prices = tech.definition().prices.clone();
        self.leader_discount(&mut prices, KittenTrait::Scientist);
        if self.iron_will
            && self.challenge_active(crate::content::Challenge::BlackSky)
            && tech == Tech::Construction
        {
            prices.push(Price {
                resource: Resource::Gold,
                amount: 5.0,
            });
        }
        if self.challenge_active(crate::content::Challenge::UnicornTears) {
            let scaling = self.effect(crate::content::Effect::ScienceTearsPricesChallenge);
            if scaling > 0.0 {
                for price in &tech.definition().prices {
                    let extra = match price.resource {
                        Resource::Manuscript => Some((Resource::Unicorns, price.amount * scaling)),
                        Resource::Compedium => Some((Resource::Tears, price.amount * scaling)),
                        Resource::Blueprint => Some((
                            Resource::Alicorn,
                            crate::math::limited_dr(scaling, 10.0).max(1.0),
                        )),
                        _ => None,
                    };
                    if let Some((resource, amount)) = extra {
                        prices.push(Price { resource, amount });
                    }
                }
            }
        }
        prices
    }
    pub fn can_promote(&self, id: KittenId) -> bool {
        self.census_unlocked()
            && !self.challenge_active(crate::content::Challenge::Anarchy)
            && self.kitten(id).is_some_and(|kitten| {
                let (experience, gold) = kitten.promotion_cost();
                kitten.experience >= experience && self.amount(Resource::Gold) >= gold
            })
    }
    pub(crate) fn census_action_allowed(&self) -> Result<(), ActionError> {
        if self.census_unlocked() {
            Ok(())
        } else {
            Err(ActionError::CensusLocked)
        }
    }
    pub(crate) fn make_leader(&mut self, id: KittenId) -> Result<String, ActionError> {
        self.census_action_allowed()?;
        if self.challenge_active(crate::content::Challenge::Anarchy) {
            return Err(ActionError::AnarchyGovernment);
        }
        let kitten = self.kitten(id).ok_or(ActionError::KittenMissing)?;
        let name = format!("{} {}", kitten.name, kitten.surname);
        let wrong_job = self.policy(Policy::Theocracy) && kitten.job != Some(Job::Priest);
        // The alpha clears the personal leader marker before checking Theocracy.
        self.village.leader = match self.village.leader.kitten() {
            Some(old) => Leadership::Retained(old),
            None => Leadership::Vacant,
        };
        if wrong_job {
            return Err(ActionError::WrongLeaderJob);
        }
        self.village.leader = Leadership::Appointed(id);
        Ok(format!("{name} is the leader."))
    }
    pub(crate) fn assign_worker(&mut self, job: Job) -> Result<(), ActionError> {
        if !self.job_unlocked(job) {
            return Err(ActionError::JobLocked);
        }
        if self.workers(job) >= self.job_limit(job) {
            return Err(ActionError::JobLimit);
        }
        if self.free_kittens() == 0 {
            return Err(ActionError::NoFreeKittens);
        }
        self.assign_workers(job, 1, true);
        Ok(())
    }

    pub(crate) fn assign_workers(&mut self, job: Job, amount: usize, optimize: bool) -> usize {
        let amount = amount
            .min(self.free_kittens())
            .min(self.job_limit(job).saturating_sub(self.workers(job)));
        if amount == 0 {
            return 0;
        }
        let mut candidates: Vec<_> = self
            .village
            .kittens
            .iter()
            .enumerate()
            .rev()
            .filter(|(_, kitten)| kitten.job.is_none())
            .map(|(index, _)| index)
            .collect();
        if optimize && self.upgrade(Upgrade::Register) && self.leader().is_some() {
            candidates.sort_by(|&a, &b| {
                self.village.kittens[b].skills[job as usize]
                    .total_cmp(&self.village.kittens[a].skills[job as usize])
                    .then_with(|| {
                        self.village
                            .leader
                            .is_appointed(self.village.kittens[b].id)
                            .cmp(&self.village.leader.is_appointed(self.village.kittens[a].id))
                    })
            });
        }
        let assigned = candidates.len().min(amount);
        for index in candidates.into_iter().take(assigned) {
            self.village.kittens[index].job = Some(job);
        }
        if job == Job::Hunter {
            self.village.had_hunters = true;
        }
        self.refresh_jobs();
        assigned
    }
    pub(crate) fn unassign_kitten(&mut self, id: KittenId) -> Result<String, ActionError> {
        self.census_action_allowed()?;
        let kitten = self
            .village
            .kittens
            .iter_mut()
            .find(|kitten| kitten.id == id)
            .ok_or(ActionError::KittenMissing)?;
        if kitten.job.is_none() {
            return Err(ActionError::NoWorkers);
        }
        let name = format!("{} {}", kitten.name, kitten.surname);
        kitten.job = None;
        kitten.engineer_specialty = None;
        self.refresh_jobs();
        Ok(format!("Unassigned {name}."))
    }
    pub(crate) fn optimize_jobs(&mut self) -> Result<String, ActionError> {
        if !self.management_unlocked() || self.leader().is_none() {
            return Err(ActionError::ManagementLocked);
        }
        if self.policy(Policy::Theocracy)
            && self
                .leader()
                .is_some_and(|kitten| kitten.job != Some(Job::Priest))
        {
            return Err(ActionError::WrongLeaderJob);
        }
        let mut counts = [0usize; Job::ALL.len()];
        let mut order = Vec::new();
        for kitten in self.village.kittens.iter().rev() {
            if let Some(job) = kitten.job
                && job != Job::Engineer
            {
                if counts[job as usize] == 0 {
                    order.push(job);
                }
                counts[job as usize] += 1;
            }
        }
        if order.is_empty() {
            return Ok("No jobs to optimize.".to_owned());
        }
        for kitten in &mut self.village.kittens {
            if kitten.job != Some(Job::Engineer) {
                kitten.job = None;
                kitten.engineer_specialty = None;
            }
        }
        if self.policy(Policy::Theocracy)
            && let Some(id) = self.village.leader.kitten()
        {
            self.village
                .kittens
                .iter_mut()
                .find(|kitten| kitten.id == id)
                .ok_or(ActionError::KittenMissing)?
                .job = Some(Job::Priest);
            counts[Job::Priest as usize] = counts[Job::Priest as usize].saturating_sub(1);
        }
        while counts.iter().any(|&count| count > 0) {
            for &job in &order {
                if counts[job as usize] > 0 {
                    let _ = self.assign_worker(job);
                    counts[job as usize] -= 1;
                }
            }
        }
        self.refresh_jobs();
        self.refresh_rates();
        Ok("Jobs optimized.".to_owned())
    }
    fn promote_towards(&mut self, index: usize, target: Option<u32>) -> Result<(), ActionError> {
        let kitten = self
            .village
            .kittens
            .get(index)
            .ok_or(ActionError::KittenMissing)?;
        let current = kitten.rank;
        let rank = target.unwrap_or(current.checked_add(1).ok_or(ActionError::RankLimit)?);
        let experience = (current..rank)
            .map(|rank| 500.0 * 1.75_f64.powf(f64::from(rank)))
            .sum::<f64>();
        let gold = (current..rank)
            .map(|rank| 25.0 * (f64::from(rank) + 1.0))
            .sum::<f64>();
        if kitten.experience >= experience && self.amount(Resource::Gold) >= gold {
            let kitten = &mut self.village.kittens[index];
            kitten.rank = rank;
            kitten.experience -= experience;
            self.add(Resource::Gold, -gold);
            Ok(())
        } else if rank.saturating_sub(current) > 1 {
            self.promote_towards(index, None)
        } else if kitten.experience >= experience {
            Err(ActionError::PromotionGold)
        } else {
            Err(ActionError::PromotionExperience)
        }
    }
    pub(crate) fn promote_kitten(&mut self, id: KittenId) -> Result<String, ActionError> {
        self.census_action_allowed()?;
        if self.challenge_active(crate::content::Challenge::Anarchy) {
            return Err(ActionError::AnarchyGovernment);
        }
        let index = self
            .village
            .kittens
            .iter()
            .position(|kitten| kitten.id == id)
            .ok_or(ActionError::KittenMissing)?;
        self.promote_towards(index, None)?;
        let kitten = &self.village.kittens[index];
        Ok(format!("Promoted {} {}.", kitten.name, kitten.surname))
    }
    pub(crate) fn promote_all(&mut self, repeated: bool) -> Result<String, ActionError> {
        if !self.management_unlocked() || self.leader().is_none() {
            return Err(ActionError::ManagementLocked);
        }
        let mut promoted = 0;
        for _ in 0..if repeated { 15 } else { 1 } {
            let mut candidates: Vec<_> = self
                .village
                .kittens
                .iter()
                .enumerate()
                .map(|(index, kitten)| {
                    let target = kitten
                        .engineer_specialty
                        .map(|craft| craft.definition().numbers.tier)
                        .filter(|&tier| kitten.rank < tier);
                    (index, target)
                })
                .collect();
            candidates.sort_by_key(|candidate| std::cmp::Reverse(candidate.1));
            let mut this_pass = 0;
            for (index, target) in candidates {
                if self.promote_towards(index, target).is_ok() {
                    this_pass += 1;
                }
            }
            promoted += this_pass;
            if this_pass == 0 {
                break;
            }
        }
        Ok(format!("Promoted {promoted} kittens."))
    }
}

impl Kitten {
    pub fn promotion_cost(&self) -> (f64, f64) {
        (
            500.0 * 1.75_f64.powf(f64::from(self.rank)),
            25.0 * (f64::from(self.rank) + 1.0),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Action, content::Craft, save};
    use serde::Deserialize;

    #[derive(Deserialize)]
    struct Fixtures {
        identities: Vec<Identity>,
        bonuses: Vec<Bonus>,
    }
    #[derive(Deserialize)]
    struct Identity {
        seed: u32,
        name: String,
        surname: String,
        aptitude: KittenTrait,
        age: u16,
        fur_color: Option<crate::state::FurColor>,
        fur_pattern: Option<crate::state::FurPattern>,
        rarity: Option<crate::state::KittenRarity>,
    }
    #[derive(Deserialize)]
    struct Bonus {
        aptitude: KittenTrait,
        monarchy: bool,
        burned: f64,
        numeric_bonus: f64,
        science_prices: Vec<Price>,
        wise_prices: Vec<Price>,
        crafts: Vec<Crafting>,
    }
    #[derive(Deserialize)]
    struct Crafting {
        craft: Craft,
        ratio: f64,
    }

    #[test]
    fn identities_and_trait_bonuses_match_the_archived_alpha() {
        let fixtures: Fixtures =
            serde_json::from_str(include_str!("../tests/fixtures/census-alpha-r3.json")).unwrap();
        for expected in fixtures.identities {
            let kitten = Kitten::from_seed(KittenId(0), expected.seed);
            assert_eq!(
                (
                    kitten.name,
                    kitten.surname,
                    kitten.aptitude,
                    kitten.age,
                    kitten.fur_color,
                    kitten.fur_pattern,
                    kitten.rarity
                ),
                (
                    expected.name,
                    expected.surname,
                    expected.aptitude,
                    expected.age,
                    expected.fur_color,
                    expected.fur_pattern,
                    expected.rarity
                ),
                "seed {}",
                expected.seed
            );
        }
        let close = |a: f64, b: f64| {
            assert!(
                (a - b).abs() <= 1e-12_f64.max(b.abs() * 1e-12),
                "{a} != {b}"
            )
        };
        for expected in fixtures.bonuses {
            let mut game = Game::default();
            let id = game.village.add_kitten(0).unwrap();
            game.village.kittens[0].aptitude = expected.aptitude;
            game.village.leader = Leadership::Appointed(id);
            game.resources[Resource::BurnedParagon].amount = expected.burned;
            if expected.monarchy {
                game.items.policies.researched.insert(Policy::Monarchy);
            }
            if !matches!(
                expected.aptitude,
                KittenTrait::Scientist | KittenTrait::Wise
            ) {
                close(
                    game.leader_trait_bonus(expected.aptitude),
                    expected.numeric_bonus,
                );
            }
            for (aptitude, prices) in [
                (KittenTrait::Scientist, expected.science_prices),
                (KittenTrait::Wise, expected.wise_prices),
            ] {
                let mut actual = prices
                    .iter()
                    .map(|price| Price {
                        resource: price.resource,
                        amount: 100.0,
                    })
                    .collect::<Vec<_>>();
                game.leader_discount(&mut actual, aptitude);
                for (a, b) in actual.iter().zip(prices) {
                    close(a.amount, b.amount);
                }
            }
            for craft in expected.crafts {
                close(game.craft_ratio(craft.craft), craft.ratio);
            }
        }
    }

    #[test]
    fn leadership_identity_and_validation_survive_saving() {
        let mut game = Game::default();
        game.research.researched.insert(Tech::Civil);
        let id = game.village.add_kitten(0).unwrap();
        game.village.kittens[0].rank = 3;
        game.village.kittens[0].favorite = true;
        for leadership in [Leadership::Appointed(id), Leadership::Retained(id)] {
            game.village.leader = leadership;
            assert_eq!(save::decode(&save::encode(&game).unwrap()).unwrap(), game);
        }
        game.village.kittens.pop();
        assert!(save::encode(&game).is_err());
        game.village.leader = Leadership::Vacant;
        let new_id = game.village.add_kitten(1).unwrap();
        assert_ne!(new_id, id);
        assert_eq!(
            game.execute(Action::Favorite(id), &mut || 0.5),
            Err(ActionError::KittenMissing)
        );
        let mut duplicate = game.village.kittens[0].clone();
        duplicate.id = new_id;
        game.village.kittens.push(duplicate);
        assert!(save::encode(&game).is_err());
        game.village.kittens.pop();
        game.village.kittens[0].name = "\u{1b}[2J".to_owned();
        assert!(save::encode(&game).is_err());
    }

    #[test]
    fn invalid_theocracy_assignment_keeps_optimization_bounded() {
        let mut game = Game::default();
        game.items.upgrades.researched.insert(Upgrade::Register);
        game.items.policies.researched.insert(Policy::Theocracy);
        let id = game.village.add_kitten(0).unwrap();
        game.village.kittens[0].job = Some(Job::Woodcutter);
        game.village.leader = Leadership::Retained(id);
        let before = game.clone();
        assert_eq!(
            game.execute(Action::OptimizeJobs, &mut || 0.5),
            Err(ActionError::WrongLeaderJob)
        );
        assert_eq!(game, before);
        game.village.next_kitten_id = u64::MAX;
        let before = game.clone();
        assert_eq!(game.village.add_kitten(0), None);
        assert_eq!(game, before);
    }
}
