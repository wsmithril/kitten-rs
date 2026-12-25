use crate::app::{Entry, number};
use kitten_core::{Action, Game, Resource, market::BlackcoinPriceMode};

pub fn entries(game: &Game) -> Vec<Entry> {
    if !game.blackcoin_market_available() {
        return Vec::new();
    }
    let price = number(game.blackcoin_price());
    let mut entries = vec![
        Entry {
            label: format!("Buy blackcoin [all relics; {price} relics per coin]"),
            details: format!(
                "Spend all {} relics at the current Blackcoin price.",
                number(game.amount(Resource::Relic))
            ),
            action: Some(Action::BuyBlackcoin),
            ready: true,
        },
        Entry {
            label: format!("Sell blackcoin [all coins; {price} relics per coin]"),
            details: format!(
                "Sell all {} blackcoins at the current price.",
                number(game.amount(Resource::Blackcoin))
            ),
            action: Some(Action::SellBlackcoin),
            ready: true,
        },
    ];
    let (current, next) = match game.market.mode {
        BlackcoinPriceMode::Simulated => ("Simulated", BlackcoinPriceMode::Quoted),
        BlackcoinPriceMode::Quoted => ("HODL (cached)", BlackcoinPriceMode::Simulated),
    };
    entries.push(Entry {label:format!("Blackcoin price mode: {current}"),details:"Switching price mode sells all held blackcoins at the current mode's price first. Quoted (HODL) mode uses only the local saved quote; it never connects to a price service.".to_owned(),action:Some(Action::SetBlackcoinMode(next)),ready:true});
    if game.blackcoin_crash_available() {
        let cost = game.blackcoin_crash_price();
        entries.push(Entry {
            label: format!("Crash Blackcoin [{} time crystals]", number(cost)),
            details: crash_confirmation(game),
            action: Some(Action::CrashBlackcoin),
            ready: game.blackcoin_price() > 550.0 && game.amount(Resource::TimeCrystal) >= cost,
        });
    }
    entries
}

pub fn crash_confirmation(game: &Game) -> String {
    let mut text = if game.amount(Resource::Blackcoin) > 0.0 {
        format!(
            "You currently have {} blackcoins. Crashing the market will significantly affect their value.",
            number(game.amount(Resource::Blackcoin))
        )
    } else {
        "This will significantly affect the value of blackcoins.".to_owned()
    };
    let cost = game.blackcoin_crash_price();
    text.push_str(&format!("\n\nCost: {} Time Crystals", number(cost)));
    if cost >= 0.01 * game.amount(Resource::TimeCrystal) {
        text.push_str(
            "\nThis operation will consume a significant fraction of your Time Crystals.",
        );
    }
    text
}
