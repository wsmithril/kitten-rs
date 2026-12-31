use kitten_core::{Game, Resource, TICKS_PER_SECOND};

pub fn number(value: f64) -> String {
    let magnitude = value.abs();
    if !value.is_finite() {
        return if value.is_nan() {
            "—"
        } else if value.is_sign_negative() {
            "−∞"
        } else {
            "∞"
        }
        .to_owned();
    }
    if magnitude >= 1e18 {
        return format!("{value:.2e}");
    }
    for (scale, suffix) in [(1e15, "P"), (1e12, "T"), (1e9, "B"), (1e6, "M"), (1e3, "K")] {
        if magnitude >= scale {
            let scaled = value / scale;
            if scaled.abs() >= 999.995 {
                return number(value.signum() * scale * 1000.0);
            }
            return format!("{scaled:.2}{suffix}");
        }
    }
    if magnitude >= 999.995 {
        return format!("{:.2}K", value / 1000.0);
    }
    format!("{:.2}", if magnitude < 0.005 { 0.0 } else { value })
}

pub fn production_updates_per_second(game: &Game) -> f64 {
    f64::from(TICKS_PER_SECOND)
        * if game.time.accelerated && game.amount(Resource::TemporalFlux) > 0.0 {
            1.5
        } else {
            1.0
        }
}

pub fn temporal_flux_flow_per_second(game: &Game, resource: Resource) -> f64 {
    if resource == Resource::TemporalFlux && game.time.accelerated && game.amount(resource) > 0.0 {
        -f64::from(TICKS_PER_SECOND)
    } else {
        0.0
    }
}

pub fn resource_rate_per_second(game: &Game, resource: Resource) -> f64 {
    game.net_rate(resource) * production_updates_per_second(game)
        + temporal_flux_flow_per_second(game, resource)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ResourceHorizon {
    Fill { seconds: f64 },
    Empty { seconds: f64 },
    Paused,
}

impl ResourceHorizon {
    pub fn label(self) -> String {
        let (prefix, seconds, destination) = match self {
            Self::Fill { seconds } => ("+", seconds, "full"),
            Self::Empty { seconds } => ("−", seconds, "empty"),
            Self::Paused => return "Paused".to_owned(),
        };
        let duration = if seconds >= u64::MAX as f64 {
            format!("{:.2e}s", seconds)
        } else {
            let seconds = seconds.ceil() as u64;
            match seconds {
                0..60 => format!("{seconds}s"),
                60..3600 => format!("{}m {:02}s", seconds / 60, seconds % 60),
                3600..86400 => format!("{}h {:02}m", seconds / 3600, seconds % 3600 / 60),
                _ => format!("{}d {:02}h", seconds / 86400, seconds % 86400 / 3600),
            }
        };
        format!("{prefix} {duration} {destination}")
    }
}

pub fn resource_horizon(game: &Game, resource: Resource) -> Option<ResourceHorizon> {
    let capacity = game
        .capacity(resource)
        .filter(|cap| cap.is_finite() && *cap > 0.0)?;
    let stock = game.amount(resource);
    let rate = resource_rate_per_second(game, resource);
    if !stock.is_finite() || !rate.is_finite() || rate == 0.0 {
        return None;
    }
    if game.paused {
        return Some(ResourceHorizon::Paused);
    }
    let distance = if rate > 0.0 {
        (capacity - stock).max(0.0)
    } else {
        stock.max(0.0)
    };
    let seconds = distance / rate.abs();
    if !seconds.is_finite() {
        return None;
    }
    Some(if rate > 0.0 {
        ResourceHorizon::Fill { seconds }
    } else {
        ResourceHorizon::Empty { seconds }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resource_numbers_use_two_decimals_and_thousand_based_suffixes() {
        for (value, text) in [
            (0.0, "0.00"),
            (12.5, "12.50"),
            (999.99, "999.99"),
            (1000.0, "1.00K"),
            (1e6, "1.00M"),
            (1e9, "1.00B"),
            (1e12, "1.00T"),
            (1e15, "1.00P"),
            (1e18, "1.00e18"),
            (-12500.0, "-12.50K"),
            (999_999.999, "1.00M"),
            (999.999, "1.00K"),
        ] {
            assert_eq!(number(value), text);
        }
        assert_eq!(number(-0.0), "0.00");
        assert_eq!(number(f64::INFINITY), "∞");
    }

    #[test]
    fn capped_resource_horizons_use_wall_seconds_and_direction() {
        let mut game = Game::default();
        let resource = Resource::Wood;
        game.resources[resource].capacity = Some(100.0);
        game.resources[resource].amount = 20.0;
        game.resources[resource].rate = 2.0;
        assert_eq!(
            resource_horizon(&game, resource),
            Some(ResourceHorizon::Fill { seconds: 8.0 })
        );
        game.resources[resource].conversion_rate = -3.0;
        assert_eq!(
            resource_horizon(&game, resource),
            Some(ResourceHorizon::Empty { seconds: 4.0 })
        );
        game.paused = true;
        assert_eq!(
            resource_horizon(&game, resource),
            Some(ResourceHorizon::Paused)
        );
        game.resources[resource].conversion_rate = -2.0;
        assert_eq!(resource_horizon(&game, resource), None);
        game.resources[resource].capacity = None;
        assert_eq!(resource_horizon(&game, resource), None);
    }

    #[test]
    fn acceleration_uses_extra_model_updates_and_outer_tick_flux_spending() {
        let mut game = Game::default();
        game.resources[Resource::Wood].rate = 2.0;
        game.resources[Resource::TemporalFlux].amount = 100.0;
        game.resources[Resource::TemporalFlux].capacity = Some(3000.0);
        game.time.accelerated = true;
        assert_eq!(resource_rate_per_second(&game, Resource::Wood), 15.0);
        assert_eq!(
            resource_rate_per_second(&game, Resource::TemporalFlux),
            -5.0
        );
        assert_eq!(
            resource_horizon(&game, Resource::TemporalFlux),
            Some(ResourceHorizon::Empty { seconds: 20.0 })
        );
        assert_eq!(
            ResourceHorizon::Fill { seconds: 123.0 }.label(),
            "+ 2m 03s full"
        );
        assert_eq!(
            ResourceHorizon::Empty { seconds: 0.2 }.label(),
            "− 1s empty"
        );
    }
}
