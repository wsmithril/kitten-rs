use crate::{Game, Resource};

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
