use crate::model::number;
use kitten_core::{Game, Season, calendar::Weather, queue::QueueTarget};

pub fn calendar(game: &Game) -> String {
    let symbol = match game.current_season() {
        Season::Spring => "☘",
        Season::Summer => "☀",
        Season::Autumn => "❧",
        Season::Winter => "❄",
    };
    let season = game.current_season().name();
    let weather = match game.calendar.weather {
        Some(Weather::Warm) => " · ♨ Warm",
        Some(Weather::Cold) => " · ❄ Cold",
        None => "",
    };
    if game
        .research
        .researched
        .contains(kitten_core::Tech::Calendar)
    {
        format!(
            "Year {} · {symbol} {season} · Day {}{weather}",
            game.calendar.year,
            game.calendar.day.floor()
        )
    } else {
        format!("{symbol} {season}{weather} · Research Calendar")
    }
}

pub fn queue(game: &Game, awaiting_housing: bool) -> Option<String> {
    let entry = game.queue.entries.front()?;
    let prefix = format!(
        "Queue {}/{} · {} ×{}",
        game.queue.len(),
        game.queue.capacity,
        entry.target.label(game),
        entry.count
    );
    let reason = if awaiting_housing {
        "Awaiting housing confirmation".to_owned()
    } else if !entry.target.available(game) {
        "Target unavailable".to_owned()
    } else {
        let prices = match entry.target {
            QueueTarget::Embassy(nation) => game.embassy_prices(nation),
            QueueTarget::CheapestEmbassy => game
                .cheapest_embassy()
                .map_or_else(Vec::new, |nation| game.embassy_prices(nation)),
            QueueTarget::Building(id) => game.building_prices(id),
            QueueTarget::Research(id) => game.research_prices(id),
            QueueTarget::Purchase(id) => game.item_prices(id),
        };
        let shortages: Vec<_> = prices
            .iter()
            .filter(|price| game.amount(price.resource) < price.amount)
            .collect();
        let blocked = |price: &&kitten_core::content::Price| {
            game.capacity(price.resource)
                .is_some_and(|cap| cap < price.amount)
        };
        if let Some(price) = shortages
            .iter()
            .copied()
            .find(blocked)
            .or_else(|| shortages.first().copied())
        {
            let resource = price.resource.label();
            let missing = number(price.amount - game.amount(price.resource));
            let others = shortages.len() - 1;
            let more = if others > 0 {
                format!(" +{others} resource{}", if others == 1 { "" } else { "s" })
            } else {
                String::new()
            };
            let cap = if blocked(&price) {
                " · storage limit"
            } else {
                ""
            };
            let eta = game
                .queue_eta_days()
                .filter(|days| *days > 0.0)
                .map_or_else(String::new, |days| {
                    format!(" · next in ~{} days", number(days))
                });
            format!("Waiting: {resource} {missing}{more}{cap}{eta}")
        } else {
            "Next queue check".to_owned()
        }
    };
    Some(format!(
        "{prefix} · {}{reason}",
        if game.paused { "Paused · " } else { "" }
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use kitten_core::{Building, Resource, queue::QueueEntry};
    use std::num::NonZeroU64;

    #[test]
    fn queue_summary_uses_actual_target_stock_pause_and_confirmation_without_execution() {
        let mut game = Game::default();
        assert!(queue(&game, false).is_none());
        game.buildings[Building::Field].unlocked = true;
        game.queue.entries.push_back(QueueEntry {
            target: QueueTarget::Building(Building::Field),
            count: NonZeroU64::new(2).unwrap(),
        });
        let before = serde_json::to_value(&game).unwrap();
        let summary = queue(&game, false).unwrap();
        assert!(summary.contains("Catnip Field ×2"), "{summary}");
        assert!(summary.contains("Waiting:"), "{summary}");
        assert_eq!(serde_json::to_value(&game).unwrap(), before);
        game.resources[Resource::Catnip].amount = 100.0;
        assert!(queue(&game, false).unwrap().contains("Next queue check"));
        game.paused = true;
        assert!(queue(&game, false).unwrap().contains("Paused"));
        assert!(
            queue(&game, true)
                .unwrap()
                .contains("Awaiting housing confirmation")
        );
        game.buildings[Building::Field].unlocked = false;
        assert!(queue(&game, false).unwrap().contains("Target unavailable"));
    }

    #[test]
    fn queue_summary_prioritizes_a_storage_block_in_a_later_resource() {
        let mut game = Game::default();
        let building = Building::Workshop;
        game.buildings[building].unlocked = true;
        let prices = game.building_prices(building);
        assert!(prices.len() >= 2);
        for price in &prices {
            game.resources[price.resource].amount = 0.0;
            game.resources[price.resource].capacity = Some(price.amount * 2.0);
        }
        let blocked = prices[1].resource;
        game.resources[blocked].capacity = Some(prices[1].amount / 2.0);
        game.queue.entries.push_back(QueueEntry {
            target: QueueTarget::Building(building),
            count: NonZeroU64::new(1).unwrap(),
        });
        let summary = queue(&game, false).unwrap();
        assert!(
            summary.contains(&format!("Waiting: {}", blocked.label())),
            "{summary}"
        );
        assert!(summary.contains("storage limit"), "{summary}");
        assert!(summary.contains("+1 resource"), "{summary}");
    }

    #[test]
    fn calendar_icons_follow_native_season_weather_and_calendar_research() {
        let mut game = Game::default();
        assert_eq!(calendar(&game), "☘ Spring · Research Calendar");
        game.calendar.season = Season::Autumn;
        game.calendar.weather = Some(Weather::Warm);
        game.research.researched.insert(kitten_core::Tech::Calendar);
        assert_eq!(calendar(&game), "Year 0 · ❧ Autumn · Day 0 · ♨ Warm");
        game.calendar.weather = Some(Weather::Cold);
        game.items.challenges[kitten_core::content::Challenge::WinterIsComing as usize].active =
            true;
        assert!(calendar(&game).contains("❄ Winter"));
        assert!(calendar(&game).ends_with("❄ Cold"));
    }
}
