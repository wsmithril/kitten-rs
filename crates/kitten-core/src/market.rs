use crate::content::{Effect, SpaceBuilding, Upgrade};
use crate::{ActionError, Game, Resource, Tech};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BlackcoinPriceMode {
    Simulated,
    #[default]
    Quoted,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BlackcoinMarket {
    pub mode: BlackcoinPriceMode,
    pub quote: f64,
}

impl Default for BlackcoinMarket {
    fn default() -> Self {
        Self {
            mode: BlackcoinPriceMode::Quoted,
            quote: 63918.0,
        }
    }
}

impl BlackcoinMarket {
    pub(crate) fn is_valid(self) -> bool {
        self.quote.is_finite() && self.quote > 0.0
    }
}

impl Game {
    pub fn blackcoin_price(&self) -> f64 {
        self.blackcoin_price_for(self.market.mode)
    }

    fn blackcoin_price_for(&self, mode: BlackcoinPriceMode) -> f64 {
        match mode {
            BlackcoinPriceMode::Simulated => self.calendar.crypto_price,
            BlackcoinPriceMode::Quoted => self.market.quote,
        }
    }

    pub fn blackcoin_market_available(&self) -> bool {
        self.research.researched.contains(Tech::Blackchain)
            || self.amount(Resource::Blackcoin) > 0.0
    }

    pub fn buy_blackcoin(&mut self) -> Result<String, ActionError> {
        if !self.blackcoin_market_available() {
            return Err(ActionError::TradeLocked);
        }
        let gained = self.add(
            Resource::Blackcoin,
            self.amount(Resource::Relic) / self.blackcoin_price(),
        );
        self.resources[Resource::Relic].amount = 0.0;
        Ok(format!("Bought {gained:.3} blackcoin."))
    }

    pub fn sell_blackcoin(&mut self) -> Result<String, ActionError> {
        if !self.blackcoin_market_available() {
            return Err(ActionError::TradeLocked);
        }
        Ok(self.sell_blackcoin_at(self.market.mode))
    }

    fn sell_blackcoin_at(&mut self, mode: BlackcoinPriceMode) -> String {
        let gained = self.add(
            Resource::Relic,
            self.amount(Resource::Blackcoin) * self.blackcoin_price_for(mode),
        );
        self.resources[Resource::Blackcoin].amount = 0.0;
        format!("Sold blackcoin for {gained:.3} relics.")
    }

    pub fn set_blackcoin_mode(&mut self, mode: BlackcoinPriceMode) -> String {
        if self.market.mode == mode {
            return "Blackcoin pricing unchanged.".into();
        }
        let message = self.sell_blackcoin_at(self.market.mode);
        self.market.mode = mode;
        message
    }

    pub fn blackcoin_crash_available(&self) -> bool {
        self.research.researched.contains(Tech::Antimatter)
            && self.upgrade(Upgrade::InvisibleBlackHand)
    }

    pub fn blackcoin_crash_price(&self) -> f64 {
        let mut standard_year = 0.002401 * f64::from(self.item_count(SpaceBuilding::MoonOutpost));
        standard_year *= 1.0
            + f64::from(self.item_count(SpaceBuilding::SpaceElevator)) * 0.01
            + f64::from(self.item_count(SpaceBuilding::OrbitalArray)) * 0.02;
        standard_year *= 1.0 + f64::from(self.count(crate::Building::Factory)) * 0.045;
        standard_year *= 1.03
            + self.effect(Effect::TradeRatio)
            + crate::math::unlimited_dr(self.amount(Resource::BurnedParagon), 500.0) * 0.03;
        standard_year *= 1.0 + self.diplomacy.elders.energy * 0.02;
        let phase0 = 1.13 * standard_year / 4000.0;
        let phase1 = (2.4 * standard_year - 9.0) / 4000.0;
        let heat = if self.items.challenges[crate::content::Challenge::N1000Years as usize]
            .completions
            > 0
        {
            5.0
        } else {
            10.0
        };
        let skip = 1.13
            * standard_year
            * self.effect(Effect::ShatterTCGain)
            * (1.0 + self.effect(Effect::RrRatio));
        let shatter = (1.0 + heat / 100.0) * skip - 1.0;
        let phase2 = phase0 + shatter / heat * self.effect(Effect::HeatPerTick);
        let until_crash = 8000466.693057134 * libm::log(1100.0 / self.blackcoin_price());
        let base = (phase0.max(phase1).max(phase2) * until_crash).max(256.0) / 8.0;
        2.0_f64.powf((libm::log(base) * std::f64::consts::LOG2_E).ceil())
    }

    pub fn crash_blackcoin(
        &mut self,
        random: &mut impl FnMut() -> f64,
    ) -> Result<String, ActionError> {
        if !self.blackcoin_crash_available() || self.blackcoin_price() <= 550.0 {
            return Err(ActionError::TradeLocked);
        }
        let price = self.blackcoin_crash_price();
        if self.amount(Resource::TimeCrystal) < price {
            return Err(ActionError::InsufficientResources);
        }
        self.add(Resource::TimeCrystal, -price);
        self.calendar.crypto_price *= 0.7 + 0.1 * random();
        Ok("The Blackcoin market corrected.".into())
    }
}
