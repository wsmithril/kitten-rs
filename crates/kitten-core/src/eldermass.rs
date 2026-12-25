use crate::content::{Perk, ReligionUpgrade, Upgrade, ZigguratUpgrade};
use crate::{ActionError, Building, Game, Resource};
use serde::{Deserialize, Serialize};
use std::fmt;

/// The local calendar date supplied by the host; Eldermass has no year component.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "DateParts")]
pub struct EldermassDate {
    month: u8,
    day: u8,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DateParts {
    month: u8,
    day: u8,
}

impl TryFrom<DateParts> for EldermassDate {
    type Error = &'static str;
    fn try_from(value: DateParts) -> Result<Self, Self::Error> {
        Self::new(value.month, value.day).ok_or("Invalid calendar month or day.")
    }
}

impl EldermassDate {
    /// Months are numbered 1 through 12. February 29 is a valid month/day pair.
    pub const fn new(month: u8, day: u8) -> Option<Self> {
        let maximum = match month {
            2 => 29,
            4 | 6 | 9 | 11 => 30,
            1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
            _ => return None,
        };
        if day == 0 || day > maximum {
            None
        } else {
            Some(Self { month, day })
        }
    }

    pub const fn is_eldermass(self) -> bool {
        self.month == 12 && self.day >= 15
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EldermassCheck {
    Received,
    Repaired,
}

impl fmt::Display for EldermassCheck {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Received => "XOXOXO! Elder Gods have sent you a gift box!",
            Self::Repaired => "Elder Gods have repaired your gift box.",
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EldermassGift {
    Karma { karma: f64 },
    Paragon(f64),
    TimeCrystal(f64),
    BlackLiquidSorrow(f64),
    Epiphany(f64),
    Transcendence,
    Metaphysics(Perk),
    Compendiums { compendiums: f64, necrocorns: f64 },
    BurnedParagon(f64),
}

impl fmt::Display for EldermassGift {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Karma { karma } => write!(f, "Got {karma:.3} karma!"),
            Self::Paragon(amount) => write!(f, "Got {amount:.3} paragon!"),
            Self::TimeCrystal(amount) => write!(f, "Got {amount:.3} time crystals!"),
            Self::BlackLiquidSorrow(amount) => write!(f, "Got {amount:.3} black liquid sorrow!"),
            Self::Epiphany(amount) => write!(f, "Got {amount:.3} epiphany!"),
            Self::Transcendence => f.write_str("Transcendence Tier increased by 4!"),
            Self::Metaphysics(perk) => write!(f, "Got {}!", perk.label()),
            Self::Compendiums {
                compendiums,
                necrocorns,
            } => {
                write!(
                    f,
                    "Got {compendiums:.3} compendiums and {necrocorns:.3} necrocorns!"
                )
            }
            Self::BurnedParagon(amount) => write!(f, "Got {amount:.3} burned paragon!"),
        }
    }
}

impl Game {
    pub fn check_eldermass(&mut self, date: EldermassDate) -> Option<EldermassCheck> {
        let amount = self.amount(Resource::ElderBox);
        if date.is_eldermass() && amount == 0.0 {
            self.resources[Resource::ElderBox].amount += 1.0;
            Some(EldermassCheck::Received)
        } else if !date.is_eldermass() && amount > 0.0 && amount < 1.0 {
            self.resources[Resource::ElderBox].amount = 1.0;
            Some(EldermassCheck::Repaired)
        } else {
            None
        }
    }

    pub fn can_redeem_gift(&self, date: EldermassDate) -> bool {
        self.village_visible()
            && (self.village.kittens.len() >= 5 || self.amount(Resource::Zebras) > 0.0)
            && !date.is_eldermass()
            && self.amount(Resource::ElderBox) > 0.0
    }

    pub fn redeem_gift(&mut self, date: EldermassDate) -> Result<EldermassGift, ActionError> {
        use EldermassGift as Gift;
        if !self.can_redeem_gift(date) {
            return Err(ActionError::GiftUnavailable);
        }
        let gift = if self.diplomacy.elders.energy == self.elders_energy_capacity() {
            let balance = self.amount(Resource::BurnedParagon);
            let amount = if balance > 500.0 {
                balance.min(1500.0)
            } else {
                150.0
            };
            self.add(Resource::BurnedParagon, amount);
            Gift::BurnedParagon(amount)
        } else if self.active(Building::Chronosphere) > 0 {
            let balance = self.amount(Resource::Compedium);
            let compendiums = if balance > 500000.0 {
                4.0 * balance
            } else {
                100000.0
            };
            let spent = [
                ZigguratUpgrade::UnicornGraveyard,
                ZigguratUpgrade::UnicornNecropolis,
            ]
            .into_iter()
            .map(|upgrade| {
                let definition = upgrade.definition();
                let ratio = definition.price_ratio(0);
                let price = definition
                    .prices
                    .iter()
                    .find(|price| price.resource == Resource::Necrocorn)
                    .map_or(0.0, |price| price.amount);
                price * (ratio.powf(f64::from(self.item_count(upgrade))) - 1.0) / (ratio - 1.0)
            })
            .sum::<f64>();
            let necrocorns = spent.max(self.amount(Resource::Necrocorn).max(10.0));
            self.add(Resource::Compedium, compendiums);
            self.add(Resource::Necrocorn, necrocorns);
            Gift::Compendiums {
                compendiums,
                necrocorns,
            }
        } else if self.perk(Perk::Engeneering) && !self.perk(Perk::Renaissance) {
            let perk = [
                Perk::GoldenRatio,
                Perk::DivineProportion,
                Perk::VitruvianFeline,
                Perk::Renaissance,
            ]
            .into_iter()
            .find(|perk| !self.perk(*perk))
            .expect("Renaissance is unresearched");
            self.items.perks.researched.insert(perk);
            if perk != Perk::Renaissance {
                self.apply_unlocks(&perk.definition().unlocks);
            }
            Gift::Metaphysics(perk)
        } else if self.item_on(ReligionUpgrade::Transcendence) > 0
            && self.religion.transcendence_tier <= 10
        {
            self.religion.transcendence_tier += 4;
            Gift::Transcendence
        } else if self.item_on(ReligionUpgrade::Apocripha) > 0 {
            let balance = self.religion.epiphany;
            let amount = if balance > 10.0 {
                4.0 * balance.min(1000.0)
            } else {
                5.0
            };
            self.religion.epiphany += amount;
            Gift::Epiphany(amount)
        } else if self.amount(Resource::Sorrow) / self.capacity(Resource::Sorrow).unwrap_or(0.0)
            < 0.25
            && self.perk(Perk::Megalomania)
            && self.item_count(ZigguratUpgrade::BlackPyramid) < 3
        {
            let amount =
                self.capacity(Resource::Sorrow).unwrap_or(0.0) - self.amount(Resource::Sorrow);
            self.add(Resource::Sorrow, amount);
            Gift::BlackLiquidSorrow(amount)
        } else if self.amount(Resource::TimeCrystal) != 0.0
            && self.perk(Perk::Anachronomancy)
            && self.upgrade(Upgrade::StasisChambers)
        {
            let balance = self.amount(Resource::TimeCrystal);
            let amount = if balance > 100.0 {
                balance.min(2000.0)
            } else {
                50.0
            };
            self.add(Resource::TimeCrystal, amount);
            Gift::TimeCrystal(amount)
        } else if self.amount(Resource::Paragon) >= 100.0 {
            let balance = self.amount(Resource::Paragon);
            let amount = if balance > 500.0 {
                balance.min(1000.0)
            } else {
                100.0
            };
            self.add(Resource::Paragon, amount);
            Gift::Paragon(amount)
        } else {
            let amount = if self.amount(Resource::Karma) > 50.0 {
                25.0 * self.karma_kittens.min(25000.0)
            } else {
                5000.0
            };
            let karma = crate::math::unlimited_dr(self.karma_kittens + amount, 5.0)
                - crate::math::unlimited_dr(self.karma_kittens, 5.0);
            self.karma_kittens += amount;
            Gift::Karma { karma }
        };
        self.add(Resource::ElderBox, -1.0);
        self.add(Resource::WrappingPaper, 1.0);
        Ok(gift)
    }
}
