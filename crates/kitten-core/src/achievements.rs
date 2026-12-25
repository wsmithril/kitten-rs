use crate::content::{
    Achievement, Badge, Effect, Item, KittenTrait, Mission, Planet, SpaceBuilding, Upgrade,
};
use crate::diplomacy::RunOrigin;
use crate::flags::{AchievementSet, BadgeSet};
use crate::{Building, Game, Resource};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Achievements {
    pub earned: AchievementSet,
    pub stars: AchievementSet,
    pub badges: BadgeSet,
    pub visible: bool,
    pub badges_visible: bool,
    pub hourglass_title: bool,
    pub cheating: bool,
    pub system_shock: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AchievementTier {
    Ordinary,
    Star,
}
pub trait AwardCondition: Copy {
    fn is_earned(self, game: &Game) -> bool;
}
impl AwardCondition for Achievement {
    fn is_earned(self, g: &Game) -> bool {
        let iw = g.iron_will && g.amount(Resource::Kittens) == 0.0;
        match self {
            // shortcut: the closed 2017 calendar window is retained through imported awards.
            Self::TheElderLegacy => false,
            Self::UnicornConspiracy => g.amount(Resource::Unicorns) > 0.0,
            Self::Uniception => g.amount(Resource::Tears) > 0.0,
            Self::SinsOfEmpire => g.amount(Resource::Alicorn) > 0.0,
            Self::Anachronox => g.amount(Resource::TimeCrystal) > 0.0,
            Self::DeadSpace => g.amount(Resource::Necrocorn) > 0.0,
            Self::SadnessAbyss => g.amount(Resource::Sorrow) >= 100.0,
            Self::IronWill => iw && g.count(Building::Mine) > 0,
            Self::Uberkatzhen => iw && g.count(Building::Warehouse) > 0,
            Self::HundredYearsSolitude => iw && g.count(Building::Steamworks) > 0,
            Self::SoilUptuned => iw && g.count(Building::Pasture) >= 45,
            Self::AtlasUnmeowed => iw && g.count(Building::Magneto) > 0,
            Self::MeowMeowRevolution => iw && g.count(Building::Factory) > 0,
            Self::SpaceOddity => g.iron_will && g.item_on(Mission::MoonMission) > 0,
            Self::JupiterAscending => g.item_on(Mission::OrbitalLaunch) > 0 && g.calendar.year <= 1,
            Self::VeryLargeArray => {
                g.active(Building::Observatory) >= 100 && !g.upgrade(Upgrade::Seti)
            }
            Self::ShadowOfTheColossus => {
                g.count(Building::Ziggurat) > 0 && g.village.base_housing_limit == 1
            }
            Self::SunGod => g.religion.worship >= 696342.0,
            Self::HeartOfDarkness => g.amount(Resource::Zebras) > 1.0,
            Self::WinterIsComing => g.village.dead_kittens >= 10,
            Self::YouMonster => g.village.dead_kittens >= 100,
            Self::SuperUnethicalClimax => g.achievements.cheating,
            Self::SystemShock => g.achievements.system_shock,
            Self::LotusMachine => g.amount(Resource::Karma) >= 1.0,
            Self::Serenity => g.village.kittens.len() >= 50 && g.village.dead_kittens == 0,
            Self::UtopiaProject => g.village.happiness >= 1.5 && g.amount(Resource::Kittens) > 35.0,
            Self::DeathStranding => g.items.planets[Planet::FurthestRing as usize].reached,
            Self::Cathammer => g.statistics.lifetime.years >= 40000.0,
            Self::EternalBacchanalia => g.calendar.festival_days >= 40000,
            Self::Challenger => {
                g.items
                    .challenges
                    .iter()
                    .filter(|c| c.completions > 0)
                    .count()
                    >= 5
            }
            Self::BetterSafeThanSorry => g.achievements.badges.contains(Badge::BetterSafeThanSorry),
        }
    }
}
impl Achievement {
    pub const fn has_star(self) -> bool {
        matches!(
            self,
            Self::SpaceOddity
                | Self::JupiterAscending
                | Self::YouMonster
                | Self::Serenity
                | Self::UtopiaProject
                | Self::Cathammer
                | Self::Challenger
                | Self::BetterSafeThanSorry
        )
    }
    pub fn star_is_earned(self, g: &Game) -> bool {
        match self {
            Self::SpaceOddity => {
                g.iron_will
                    && g.item_on(Mission::MoonMission) > 0
                    && g.amount(Resource::Paragon) < 10.0
            }
            Self::JupiterAscending => {
                g.run_origin == RunOrigin::Fresh
                    && g.item_on(Mission::OrbitalLaunch) > 0
                    && g.calendar.year <= 1
            }
            Self::YouMonster => g.village.dead_kittens >= 666666,
            Self::Serenity => g.village.kittens.len() >= 1000 && g.village.dead_kittens == 0,
            Self::UtopiaProject => g.village.happiness >= 5.0 && g.amount(Resource::Kittens) > 35.0,
            Self::Cathammer => {
                ((g.calendar.day / 100.0 + g.calendar.season.index() as f64) / 4.0
                    + g.calendar.year as f64
                    - g.calendar.time_offset_years)
                    >= 40000.0
            }
            Self::Challenger => {
                g.items
                    .challenges
                    .iter()
                    .map(|c| u64::from(c.completions))
                    .sum::<u64>()
                    >= 100
            }
            _ => false,
        }
    }
}
impl AwardCondition for Badge {
    fn is_earned(self, g: &Game) -> bool {
        match self {
            Self::Lotus => g.statistics.lifetime.resets >= 50.0,
            Self::Useless => g
                .leader()
                .is_some_and(|cat| cat.aptitude == KittenTrait::None),
            Self::DeadSpace => {
                g.amount(Resource::Kittens) >= 1000.0 && g.capacity(Resource::Kittens).is_none()
            }
            Self::ReginaNoctis => {
                g.amount(Resource::Kittens) >= 500.0 && g.amount(Resource::Alicorn) == 0.0
            }
            Self::SequenceBreak => {
                !g.items.planets[Planet::Moon as usize].reached
                    && g.items.planets[Planet::Dune as usize].reached
            }
            Self::FantasticFurColor => g.leader().is_some_and(|cat| cat.fur_color.is_some()),
            Self::LostDates => g.calendar.time_offset_years <= -5.0,
            Self::Buffet => g.diplomacy.elders.energy >= 1000.0,
            Self::NewHome => {
                let yarn = g.item_effect(
                    Item::Space(SpaceBuilding::TerraformingStation),
                    Effect::MaxKittens,
                ) * f64::from(g.item_on(SpaceBuilding::TerraformingStation));
                yarn > g.effect(Effect::MaxKittens) - yarn
                    && (g.village.kittens.len() as i64) <= g.housing()
            }
            Self::SoLongAndThanksForAllTheHay => (g.amount(Resource::Alicorn) - 42.0).abs() < 1e-12,
            // The alpha host does not satisfy Beta; Silent Hills uses the web host's MOTD input.
            Self::Beta
            | Self::SilentHill
            | Self::IvoryTower
            | Self::Evergreen
            | Self::GhostInTheMachine
            | Self::AbOwo
            | Self::CleanPaws
            | Self::WhatYearIsIt
            | Self::Tardis
            | Self::WheredThisComeFrom
            | Self::BetterSafeThanSorry => false,
        }
    }
}
impl Game {
    pub fn award_badge(&mut self, badge: Badge) {
        self.achievements.badges.insert(badge);
        self.achievements.badges_visible = true;
    }
    pub fn award_achievement(&mut self, id: Achievement, tier: AchievementTier) -> Option<String> {
        let changed = match tier {
            AchievementTier::Ordinary => self.achievements.earned.insert(id),
            AchievementTier::Star => self.achievements.stars.insert(id),
        };
        changed.then(|| {
            self.achievements.visible = true;
            format!(
                "{} unlocked: {}.",
                if tier == AchievementTier::Star {
                    "Star achievement"
                } else {
                    "Achievement"
                },
                id.label()
            )
        })
    }
    pub(crate) fn update_achievements(
        &mut self,
        random: &mut impl FnMut() -> f64,
        events: &mut Vec<String>,
    ) {
        for id in Achievement::ALL {
            if !self.achievements.earned.contains(id)
                && id.is_earned(self)
                && let Some(message) = self.award_achievement(id, AchievementTier::Ordinary)
            {
                events.push(message);
            }
            if !self.achievements.stars.contains(id)
                && id.star_is_earned(self)
                && let Some(message) = self.award_achievement(id, AchievementTier::Star)
            {
                events.push(message);
            }
        }
        for id in Badge::ALL {
            if !self.achievements.badges.contains(id) && id.is_earned(self) {
                self.award_badge(id);
            }
        }
        self.achievements.hourglass_title = (random() * 100.0).floor() < 10.0;
    }
}
