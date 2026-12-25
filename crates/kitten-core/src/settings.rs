use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CosmicRadiation {
    pub eligible: bool,
    pub suppressed: bool,
}

impl CosmicRadiation {
    pub fn bonus(self) -> f64 {
        if self.eligible && !self.suppressed {
            0.2
        } else {
            0.0
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GameplaySettings {
    pub iron_will_smelter_safety: bool,
    pub skip_confirmations: bool,
}

impl Default for GameplaySettings {
    fn default() -> Self {
        Self {
            iron_will_smelter_safety: true,
            skip_confirmations: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GameplaySetting {
    Redshift,
    RedshiftGflops,
    IronWillSmelterSafety,
    SkipConfirmations,
}

impl crate::Game {
    pub fn setting(&self, setting: GameplaySetting) -> bool {
        match setting {
            GameplaySetting::Redshift => self.time.redshift_enabled,
            GameplaySetting::RedshiftGflops => self.time.redshift_gflops_enabled,
            GameplaySetting::IronWillSmelterSafety => self.settings.iron_will_smelter_safety,
            GameplaySetting::SkipConfirmations => self.settings.skip_confirmations,
        }
    }

    pub(crate) fn set_setting(&mut self, setting: GameplaySetting, enabled: bool) -> String {
        match setting {
            GameplaySetting::Redshift => self.time.redshift_enabled = enabled,
            GameplaySetting::RedshiftGflops => self.time.redshift_gflops_enabled = enabled,
            GameplaySetting::IronWillSmelterSafety => {
                self.settings.iron_will_smelter_safety = enabled
            }
            GameplaySetting::SkipConfirmations => self.settings.skip_confirmations = enabled,
        }
        format!("{setting:?}: {enabled}.")
    }
}
