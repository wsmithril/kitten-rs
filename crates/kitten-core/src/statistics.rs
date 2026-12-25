use crate::Game;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LifetimeStatistics {
    pub kittens_born: f64,
    pub kittens_dead: f64,
    pub years: f64,
    pub resets: f64,
    pub paragon: f64,
    pub observations: f64,
    pub unicorns_sacrificed: f64,
    pub buildings_constructed: f64,
    pub clicks: f64,
    pub trades: f64,
    pub crafts: f64,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RunStatistics {
    pub trades: f64,
    pub crafts: f64,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Statistics {
    pub lifetime: LifetimeStatistics,
    pub current_run: RunStatistics,
}
impl Statistics {
    pub(crate) fn is_valid(&self) -> bool {
        let s = &self.lifetime;
        [
            s.kittens_born,
            s.kittens_dead,
            s.years,
            s.resets,
            s.paragon,
            s.observations,
            s.unicorns_sacrificed,
            s.buildings_constructed,
            s.clicks,
            s.trades,
            s.crafts,
            self.current_run.trades,
            self.current_run.crafts,
        ]
        .into_iter()
        .all(|v| v.is_finite() && v >= 0.0)
    }
    pub fn record_click(&mut self) {
        self.lifetime.clicks += 1.0;
    }
    pub(crate) fn record_craft(&mut self) {
        self.lifetime.crafts += 1.0;
        self.current_run.crafts += 1.0;
    }
    pub(crate) fn record_trades(&mut self, count: f64) {
        self.lifetime.trades = (self.lifetime.trades + count).min(f64::MAX);
        self.current_run.trades += count;
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StatisticScope {
    Lifetime,
    CurrentRun,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Statistic {
    KittensBorn,
    KittensDead,
    Years,
    Resets,
    Paragon,
    Observations,
    UnicornsSacrificed,
    BuildingsConstructed,
    Clicks,
    Trades,
    Crafts,
    AverageKittens,
    TranscendenceTier,
    ChallengesCompleted,
    TimePlayed,
}
impl Statistic {
    pub const ALL: [Self; 15] = [
        Self::KittensBorn,
        Self::KittensDead,
        Self::Years,
        Self::Resets,
        Self::Paragon,
        Self::Observations,
        Self::UnicornsSacrificed,
        Self::BuildingsConstructed,
        Self::Clicks,
        Self::Trades,
        Self::Crafts,
        Self::AverageKittens,
        Self::TranscendenceTier,
        Self::ChallengesCompleted,
        Self::TimePlayed,
    ];
    pub const LIFETIME: [Self; 14] = [
        Self::KittensBorn,
        Self::KittensDead,
        Self::Years,
        Self::Resets,
        Self::Paragon,
        Self::Observations,
        Self::UnicornsSacrificed,
        Self::BuildingsConstructed,
        Self::Clicks,
        Self::Trades,
        Self::Crafts,
        Self::AverageKittens,
        Self::TranscendenceTier,
        Self::ChallengesCompleted,
    ];
    pub const CURRENT_RUN: [Self; 4] = [
        Self::Trades,
        Self::Crafts,
        Self::AverageKittens,
        Self::TimePlayed,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::KittensBorn => "Total kittens",
            Self::KittensDead => "Kittens dead",
            Self::Years => "Total years",
            Self::Resets => "Run number",
            Self::Paragon => "Total paragon",
            Self::Observations => "Events observed",
            Self::UnicornsSacrificed => "Unicorns sacrificed",
            Self::BuildingsConstructed => "Buildings constructed",
            Self::Clicks => "Total clicks",
            Self::Trades => "Total trades",
            Self::Crafts => "Total crafts",
            Self::AverageKittens => "Average kittens",
            Self::TranscendenceTier => "Transcendence tier",
            Self::ChallengesCompleted => "Challenges completed",
            Self::TimePlayed => "Time played (seconds)",
        }
    }
    pub fn value(self, game: &Game, scope: StatisticScope) -> Option<f64> {
        let s = &game.statistics.lifetime;
        Some(match (scope, self) {
            (StatisticScope::CurrentRun, Self::Trades) => game.statistics.current_run.trades,
            (StatisticScope::CurrentRun, Self::Crafts) => game.statistics.current_run.crafts,
            (StatisticScope::CurrentRun, Self::AverageKittens) => {
                if game.calendar.year == 0 {
                    0.0
                } else {
                    game.amount(crate::Resource::Kittens)
                        / (game.calendar.year as f64 / 100.0).ceil()
                }
            }
            (StatisticScope::CurrentRun, Self::TimePlayed) => {
                ((game.calendar.day / 100.0 + game.calendar.season.index() as f64) / 4.0
                    + game.calendar.year as f64
                    - game.calendar.time_offset_years)
                    * 800.0
            }
            (StatisticScope::CurrentRun, _) => return None,
            (_, Self::KittensBorn) => s.kittens_born,
            (_, Self::KittensDead) => s.kittens_dead,
            (_, Self::Years) => s.years,
            (_, Self::Resets) => s.resets,
            (_, Self::Paragon) => s.paragon,
            (_, Self::Observations) => s.observations,
            (_, Self::UnicornsSacrificed) => s.unicorns_sacrificed,
            (_, Self::BuildingsConstructed) => s.buildings_constructed,
            (_, Self::Clicks) => s.clicks,
            (_, Self::Trades) => s.trades,
            (_, Self::Crafts) => s.crafts,
            (_, Self::AverageKittens) => {
                if s.years == 0.0 {
                    0.0
                } else {
                    s.kittens_born / (s.years / 100.0).ceil()
                }
            }
            (_, Self::TranscendenceTier) => f64::from(game.religion.transcendence_tier),
            (_, Self::ChallengesCompleted) => game
                .items
                .challenges
                .iter()
                .map(|c| f64::from(c.completions))
                .sum(),
            (_, Self::TimePlayed) => return None,
        })
    }
}
