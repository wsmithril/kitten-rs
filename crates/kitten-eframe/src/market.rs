use crate::model::{CardKind, Entry, number};
use kitten_core::{Action, Game, Resource, market::BlackcoinPriceMode};

pub fn entries(game: &Game) -> Vec<Entry> {
    if !game.blackcoin_market_available() {
        return Vec::new();
    }
    let price = number(game.blackcoin_price());
    let mut entries = vec![
        Entry {
            title: "Buy blackcoin".to_owned(),
            details: format!(
                "Spend all {} relics at the current Blackcoin price.\nPrice: {price} relics per coin",
                crate::formatting::number(game.amount(Resource::Relic))
            ),
            kind: CardKind::Action {
                action: Action::BuyBlackcoin,
                ready: true,
                prices: vec![kitten_core::content::Price {
                    resource: Resource::Relic,
                    amount: game.amount(Resource::Relic),
                }],
            },
        },
        Entry {
            title: "Sell blackcoin".to_owned(),
            details: format!(
                "Sell all {} blackcoins at the current price.\nPrice: {price} relics per coin",
                crate::formatting::number(game.amount(Resource::Blackcoin))
            ),
            kind: CardKind::Action {
                action: Action::SellBlackcoin,
                ready: true,
                prices: vec![kitten_core::content::Price {
                    resource: Resource::Blackcoin,
                    amount: game.amount(Resource::Blackcoin),
                }],
            },
        },
    ];
    let (current, next) = match game.market.mode {
        BlackcoinPriceMode::Simulated => ("Simulated", BlackcoinPriceMode::Quoted),
        BlackcoinPriceMode::Quoted => ("HODL (cached)", BlackcoinPriceMode::Simulated),
    };
    entries.push(Entry {title:"Blackcoin price mode".to_owned(),details:format!("Current mode: {current}\nSwitching price mode sells all held blackcoins at the current mode's price first. Quoted (HODL) mode uses only the local saved quote; it never connects to a price service."),kind:CardKind::Action { action:Action::SetBlackcoinMode(next),ready:true,prices:Vec::new() }});
    if game.blackcoin_crash_available() {
        let cost = game.blackcoin_crash_price();
        entries.push(Entry {
            title: "Crash Blackcoin".to_owned(),
            details: crash_confirmation(game),
            kind: CardKind::Action {
                action: Action::CrashBlackcoin,
                ready: game.blackcoin_price() > 550.0 && game.amount(Resource::TimeCrystal) >= cost,
                prices: vec![kitten_core::content::Price {
                    resource: Resource::TimeCrystal,
                    amount: cost,
                }],
            },
        });
    }
    entries
}

pub fn crash_confirmation(game: &Game) -> String {
    let mut text = if game.amount(Resource::Blackcoin) > 0.0 {
        format!(
            "You currently have {} blackcoins. Crashing the market will significantly affect their value.",
            crate::formatting::number(game.amount(Resource::Blackcoin))
        )
    } else {
        "This will significantly affect the value of blackcoins.".to_owned()
    };
    let cost = game.blackcoin_crash_price();
    text.push_str(&format!(
        "\n\nCost: {} Time Crystals",
        crate::formatting::number(cost)
    ));
    if cost >= 0.01 * game.amount(Resource::TimeCrystal) {
        text.push_str(
            "\nThis operation will consume a significant fraction of your Time Crystals.",
        );
    }
    text
}
