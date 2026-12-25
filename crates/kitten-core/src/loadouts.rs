use crate::content::{Challenge, Craft, KittenTrait, Perk, Policy};
use crate::{ActionError, Game, Job, Leadership, Tech};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct LoadoutTitle(Vec<u16>);
impl LoadoutTitle {
    pub fn from_units(units: Vec<u16>) -> Self {
        Self(units)
    }
    pub fn units(&self) -> &[u16] {
        &self.0
    }
    pub fn display_lossy(&self) -> String {
        String::from_utf16_lossy(&self.0)
    }
    fn rename(&mut self, title: &Self) {
        self.0 = title.0.iter().copied().take(25).collect();
    }
}
impl From<&str> for LoadoutTitle {
    fn from(value: &str) -> Self {
        Self(value.encode_utf16().collect())
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LoadoutOrigin {
    Default,
    #[default]
    Custom,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JobWeight {
    pub job: Job,
    pub weight: u32,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CraftWeight {
    pub craft: Craft,
    pub weight: u32,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LeaderPreference {
    pub aptitude: KittenTrait,
    pub job: Option<Job>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Loadout {
    pub title: LoadoutTitle,
    pub jobs: Vec<JobWeight>,
    pub engineers: Vec<CraftWeight>,
    pub leader: Option<LeaderPreference>,
    pub pinned: bool,
    pub origin: LoadoutOrigin,
}
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Loadouts {
    pub entries: Vec<Loadout>,
    pub selected: Option<usize>,
}

struct Preset {
    title: &'static str,
    leader_job: Job,
    aptitude: KittenTrait,
    weights: [u32; 8],
}
const PRESET_JOBS: [Job; 8] = [
    Job::Woodcutter,
    Job::Farmer,
    Job::Scholar,
    Job::Hunter,
    Job::Miner,
    Job::Priest,
    Job::Geologist,
    Job::Engineer,
];
const PRESETS: [Preset; 8] = [
    Preset {
        title: "Balanced",
        leader_job: Job::Farmer,
        aptitude: KittenTrait::Engineer,
        weights: [1, 1, 1, 1, 1, 1, 1, 0],
    },
    Preset {
        title: "Farming",
        leader_job: Job::Farmer,
        aptitude: KittenTrait::Engineer,
        weights: [1, 5, 1, 1, 1, 1, 1, 0],
    },
    Preset {
        title: "Gathering",
        leader_job: Job::Woodcutter,
        aptitude: KittenTrait::Engineer,
        weights: [5, 2, 1, 1, 5, 1, 0, 0],
    },
    Preset {
        title: "Hunting",
        leader_job: Job::Hunter,
        aptitude: KittenTrait::Manager,
        weights: [1, 2, 1, 10, 1, 1, 0, 0],
    },
    Preset {
        title: "Research",
        leader_job: Job::Scholar,
        aptitude: KittenTrait::Scientist,
        weights: [1, 2, 10, 1, 1, 1, 0, 0],
    },
    Preset {
        title: "Religion",
        leader_job: Job::Priest,
        aptitude: KittenTrait::Wise,
        weights: [1, 2, 1, 1, 1, 10, 0, 0],
    },
    Preset {
        title: "Trade",
        leader_job: Job::Geologist,
        aptitude: KittenTrait::Merchant,
        weights: [1, 2, 1, 5, 1, 1, 5, 0],
    },
    Preset {
        title: "Metallurgy",
        leader_job: Job::Geologist,
        aptitude: KittenTrait::Metallurgist,
        weights: [1, 2, 1, 1, 5, 1, 5, 0],
    },
];
impl Loadouts {
    pub(crate) fn is_valid(&self) -> bool {
        self.selected.is_none_or(|index| index < self.entries.len())
            && self.entries.iter().all(|entry| {
                let mut jobs = crate::flags::JobSet::default();
                entry.jobs.iter().all(|row| {
                    let fresh = !jobs.contains(row.job);
                    jobs.insert(row.job);
                    fresh
                }) && entry.engineers.len() <= Craft::ALL.len()
                    && entry.engineers.iter().enumerate().all(|(index, row)| {
                        !entry.engineers[..index]
                            .iter()
                            .any(|previous| previous.craft == row.craft)
                    })
            })
    }
    pub(crate) fn toggle_defaults(&mut self) {
        if self
            .entries
            .iter()
            .any(|entry| entry.origin == LoadoutOrigin::Default)
        {
            let previous = self.selected.take();
            let mut entries = Vec::new();
            for (index, entry) in self.entries.drain(..).enumerate() {
                if entry.origin == LoadoutOrigin::Default {
                    continue;
                }
                if previous == Some(index) {
                    self.selected = Some(entries.len());
                }
                entries.push(entry);
            }
            self.entries = entries;
        } else {
            let defaults = PRESETS.iter().map(|preset| Loadout {
                title: preset.title.into(),
                jobs: PRESET_JOBS
                    .into_iter()
                    .zip(preset.weights)
                    .map(|(job, weight)| JobWeight { job, weight })
                    .collect(),
                engineers: Vec::new(),
                leader: Some(LeaderPreference {
                    aptitude: preset.aptitude,
                    job: Some(preset.leader_job),
                }),
                pinned: false,
                origin: LoadoutOrigin::Default,
            });
            self.entries.splice(0..0, defaults);
            self.selected = self.selected.map(|index| index + PRESETS.len());
        }
    }
}

impl Game {
    pub fn loadouts_visible(&self) -> bool {
        self.perk(Perk::Engeneering) && self.jobs_panel_visible()
    }
    fn check_loadout_controls(&self) -> Result<(), ActionError> {
        if self.loadouts_visible() {
            Ok(())
        } else {
            Err(ActionError::LoadoutsLocked)
        }
    }
    fn capture_loadout(&self, entry: &mut Loadout) {
        if let Some(leader) = self.leader() {
            entry.leader = Some(LeaderPreference {
                aptitude: leader.aptitude,
                job: leader.job,
            });
        }
        entry.jobs = Job::ALL
            .into_iter()
            .filter(|&job| self.job_unlocked(job))
            .map(|job| JobWeight {
                job,
                weight: self.workers(job) as u32,
            })
            .collect();
        if entry.title.units().is_empty() {
            let maximum = entry.jobs.iter().map(|row| row.weight).max().unwrap_or(0);
            entry.title = if maximum > 0 {
                entry
                    .jobs
                    .iter()
                    .find(|row| row.weight == maximum)
                    .unwrap()
                    .job
                    .label()
                    .into()
            } else {
                "Empty".into()
            };
        }
        entry.engineers = if self.job_unlocked(Job::Engineer) {
            Craft::ALL
                .into_iter()
                .rev()
                .filter_map(|craft| {
                    let weight = self.craft_engineers(craft) as u32;
                    (weight > 0).then_some(CraftWeight { craft, weight })
                })
                .collect()
        } else {
            Vec::new()
        };
    }
    pub fn create_loadout(&mut self) -> Result<String, ActionError> {
        self.check_loadout_controls()?;
        let mut entry = Loadout {
            title: LoadoutTitle::default(),
            jobs: Vec::new(),
            engineers: Vec::new(),
            leader: None,
            pinned: false,
            origin: LoadoutOrigin::Custom,
        };
        self.capture_loadout(&mut entry);
        let title = entry.title.display_lossy();
        self.village.loadouts.entries.push(entry);
        Ok(format!("Saved loadout {title}."))
    }
    pub fn update_loadout(&mut self, index: usize) -> Result<String, ActionError> {
        self.check_loadout_controls()?;
        let mut entry = self
            .village
            .loadouts
            .entries
            .get(index)
            .cloned()
            .ok_or(ActionError::LoadoutMissing)?;
        self.capture_loadout(&mut entry);
        entry.origin = LoadoutOrigin::Custom;
        let title = entry.title.display_lossy();
        self.village.loadouts.entries[index] = entry;
        Ok(format!("Updated loadout {title}."))
    }
    pub fn rename_loadout(
        &mut self,
        index: usize,
        title: &str,
    ) -> Result<Option<String>, ActionError> {
        self.rename_loadout_title(index, &title.into())
    }
    pub fn rename_loadout_title(
        &mut self,
        index: usize,
        title: &LoadoutTitle,
    ) -> Result<Option<String>, ActionError> {
        self.check_loadout_controls()?;
        let entry = self
            .village
            .loadouts
            .entries
            .get_mut(index)
            .ok_or(ActionError::LoadoutMissing)?;
        if title.units().is_empty() {
            return Ok(None);
        }
        entry.title.rename(title);
        Ok(Some(format!(
            "Renamed loadout to {}.",
            entry.title.display_lossy()
        )))
    }
    pub fn delete_loadout(&mut self, index: usize) -> Result<String, ActionError> {
        self.check_loadout_controls()?;
        if index >= self.village.loadouts.entries.len() {
            return Err(ActionError::LoadoutMissing);
        }
        self.village.loadouts.entries.remove(index);
        self.village.loadouts.selected = self.village.loadouts.selected.and_then(|old| {
            if old == index {
                None
            } else {
                Some(old - usize::from(old > index))
            }
        });
        Ok("Deleted loadout.".into())
    }
    pub fn delete_all_loadouts(&mut self) -> Result<String, ActionError> {
        self.check_loadout_controls()?;
        self.village.loadouts = Loadouts::default();
        Ok("Deleted all loadouts.".into())
    }
    pub fn pin_loadout(&mut self, index: usize) -> Result<String, ActionError> {
        self.check_loadout_controls()?;
        let entry = self
            .village
            .loadouts
            .entries
            .get_mut(index)
            .ok_or(ActionError::LoadoutMissing)?;
        entry.pinned = !entry.pinned;
        Ok(format!("Loadout pinned: {}.", entry.pinned))
    }
    pub fn toggle_default_loadouts(&mut self) -> Result<String, ActionError> {
        self.check_loadout_controls()?;
        self.village.loadouts.toggle_defaults();
        Ok("Toggled default loadouts.".into())
    }
    pub fn apply_loadout(&mut self, index: usize) -> Result<String, ActionError> {
        let entry = self
            .village
            .loadouts
            .entries
            .get(index)
            .cloned()
            .ok_or(ActionError::LoadoutMissing)?;
        if !self.loadouts_visible() && !entry.pinned {
            return Err(ActionError::LoadoutsLocked);
        }
        for kitten in &mut self.village.kittens {
            kitten.job = None;
            kitten.engineer_specialty = None;
        }
        self.village.leader = Leadership::Vacant;
        self.village.loadouts.selected = Some(index);
        let diligent = self.free_kittens() as f64;
        let mut sum = 0.0;
        let mut leader_job = entry.leader.and_then(|leader| leader.job);
        struct Assignment {
            job: Job,
            weight: f64,
            limit: usize,
        }
        let mut jobs = Vec::new();
        for row in &entry.jobs {
            let limit = self.job_limit(row.job);
            if self.job_unlocked(row.job) && row.weight > 0 && limit > 0 {
                sum += f64::from(row.weight);
                let job = Assignment {
                    job: row.job,
                    weight: f64::from(row.weight),
                    limit,
                };
                if row.job == Job::Engineer {
                    jobs.insert(0, job);
                } else {
                    jobs.push(job);
                }
            } else if leader_job == Some(row.job) {
                leader_job = None;
            }
        }
        let ratio = diligent / sum;
        if self.policy(Policy::Theocracy) {
            leader_job = Some(Job::Priest);
        }
        if leader_job.is_none() {
            leader_job = jobs.first().map(|row| row.job);
        }
        self.village.kittens.sort_by(|a, b| {
            a.rank
                .cmp(&b.rank)
                .then_with(|| a.experience.total_cmp(&b.experience))
        });
        if let Some(preference) = entry.leader
            && !self.challenge_active(Challenge::Anarchy)
            && self.research.researched.contains(Tech::Civil)
        {
            let index = self
                .village
                .kittens
                .iter()
                .rposition(|kitten| kitten.aptitude == preference.aptitude)
                .or_else(|| self.village.kittens.len().checked_sub(1))
                .ok_or(ActionError::NoFreeKittens)?;
            let kitten = &mut self.village.kittens[index];
            kitten.job = leader_job;
            self.village.leader = Leadership::Appointed(kitten.id);
        }
        let mut limited = 0;
        let mut cursor = 0;
        while cursor < jobs.len() {
            let row = &jobs[cursor];
            if (row.limit as f64) < row.weight * ratio && row.limit > 0 {
                let limit =
                    row.limit - usize::from(leader_job == Some(row.job) && entry.leader.is_some());
                if limit > 0 {
                    self.assign_workers(row.job, limit, false);
                    sum -= row.weight;
                    jobs.remove(cursor);
                    limited += limit;
                }
            }
            cursor += 1;
        }
        let ratio = (diligent - limited as f64) / sum;
        for row in &mut jobs {
            row.weight *= ratio;
            let amount = row.weight.floor() - 1.0;
            if amount > 0.0 {
                self.assign_workers(row.job, amount as usize, row.job != Job::Engineer);
            }
        }
        for row in &jobs {
            if row.job != Job::Engineer {
                self.assign_workers(row.job, 1, true);
            }
        }
        let mut free = self.free_kittens();
        for row in &jobs {
            if free == 0 {
                break;
            }
            self.assign_workers(row.job, 1, true);
            free -= 1;
        }
        let mut crafts: Vec<_> = entry
            .engineers
            .iter()
            .filter(|row| self.items.crafts[row.craft as usize].unlocked && row.weight > 0)
            .copied()
            .collect();
        let sum: f64 = crafts.iter().map(|row| f64::from(row.weight)).sum();
        let ratio = self.free_engineers() as f64 / sum;
        crafts.sort_by_key(|row| std::cmp::Reverse(row.craft.definition().numbers.tier));
        for row in &crafts {
            let amount = (ratio * f64::from(row.weight)).floor() - 1.0;
            if amount > 0.0 {
                self.assign_loadout_craft(row.craft, amount as usize);
            }
        }
        for row in &crafts {
            self.assign_loadout_craft(row.craft, 1);
        }
        let mut free = self.free_engineers();
        for row in &crafts {
            if free == 0 {
                break;
            }
            self.assign_loadout_craft(row.craft, 1);
            free -= 1;
        }
        Ok(format!("Applied loadout {}.", entry.title.display_lossy()))
    }
    fn assign_loadout_craft(&mut self, craft: Craft, amount: usize) {
        let maximum = amount.min(self.free_engineers());
        for _ in 0..maximum {
            if !self.assign_craft_worker(craft) {
                break;
            }
        }
    }
}
