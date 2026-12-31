use crate::{Game, Resource};

pub(crate) struct ResourceAdjustment {
    pub amount: f64,
    pub karma_kittens: Option<f64>,
}

pub(crate) fn adjust_resource_balance(
    resource: Resource,
    previous: f64,
    capacity: Option<f64>,
    delta: f64,
) -> ResourceAdjustment {
    if delta == 0.0 {
        return ResourceAdjustment {
            amount: previous,
            karma_kittens: None,
        };
    }
    let limit = capacity.map_or(f64::MAX, |maximum| maximum.max(previous));
    let mut amount = (previous + delta).min(f64::MAX).min(limit);
    if resource == Resource::Void {
        amount = amount.floor();
    }
    if amount < 1e-10 {
        amount = 0.0;
    }
    let karma_kittens = if resource == Resource::Karma {
        let kittens = (2.5 * amount * (amount + 1.0)).round();
        amount = crate::math::unlimited_dr(kittens, 5.0);
        Some(kittens)
    } else {
        None
    };
    ResourceAdjustment {
        amount,
        karma_kittens,
    }
}

pub trait ResourceBehavior: Copy {
    fn is_refundable(self, game: &Game) -> bool;
}
impl ResourceBehavior for Resource {
    fn is_refundable(self, game: &Game) -> bool {
        if self == Self::Antimatter {
            game.energy.production >= game.energy.consumption
        } else {
            !self.definition().flags.is_not_refundable
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn refund_rules_cover_consumable_fuels_and_antimatter_energy_balance() {
        let mut game = Game::default();
        assert!(Resource::Wood.is_refundable(&game));
        for fuel in [Resource::Oil, Resource::Kerosene, Resource::Thorium] {
            assert!(!fuel.is_refundable(&game));
        }
        for (production, consumption, expected) in [
            (0.0, 0.0, true),
            (10.0, 10.0, true),
            (10.0, 20.0, false),
            (20.0, 10.0, true),
        ] {
            game.energy.production = production;
            game.energy.consumption = consumption;
            assert_eq!(Resource::Antimatter.is_refundable(&game), expected);
        }
    }
}
