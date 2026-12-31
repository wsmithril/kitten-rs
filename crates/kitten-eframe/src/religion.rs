use crate::model::{CardKind, Entry, number, prices_text};
use kitten_core::content::{
    Challenge, Effect, Pact, ReligionUpgrade as R, TranscendenceUpgrade as T, ZigguratUpgrade as Z,
};
use kitten_core::{Action, Game, ReligiousTransform, ReligiousUpgrade, Resource};

pub fn entries(game: &Game) -> Vec<Entry> {
    let mut entries = Vec::new();
    if !game.challenge_active(Challenge::Atheism) {
        entries.push(Entry {
            title: "Praise the sun".to_owned(),
            details: format!(
                "Worship: {}\nEpiphany: {}\nApocrypha bonus: {:.2}%\nSolar Revolution: {:.2}%",
                number(game.religion.worship),
                number(game.religion.epiphany),
                game.apocrypha_bonus() * 100.0,
                game.solar_revolution_ratio() * 100.0
            ),
            kind: CardKind::Action {
                action: Action::Praise,
                ready: true,
                prices: vec![kitten_core::content::Price {
                    resource: Resource::Faith,
                    amount: game.amount(Resource::Faith),
                }],
            },
        });
        if game.item_on(R::Apocripha) > 0 {
            entries.push(Entry {
                title: "Adore the galaxy".to_owned(),
                details: format!(
                    "Convert Worship to Epiphany.\nGain: {} epiphany",
                    number(game.adore_gain(1.01))
                ),
                kind: CardKind::Action {
                    action: Action::Adore,
                    ready: true,
                    prices: Vec::new(),
                },
            });
        }
        if game.item_on(R::Transcendence) > 0 {
            entries.push(Entry {
                title: "Transcend".to_owned(),
                details: format!("Transcend one tier. Epiphany must exceed the price.\nTier: {}\nCost: {} epiphany", game.religion.transcendence_tier, number(game.transcendence_price())),
                kind: CardKind::Action { action: Action::Transcend, ready: game.transcendence_price().is_finite(), prices: Vec::new() },
            });
        }
    }
    for upgrade in R::ALL
        .into_iter()
        .map(ReligiousUpgrade::Sun)
        .chain(Z::ALL.into_iter().map(ReligiousUpgrade::Ziggurat))
        .chain(T::ALL.into_iter().map(ReligiousUpgrade::Cryptotheology))
    {
        if !game.religious_upgrade_available(upgrade) {
            continue;
        }
        let item = upgrade.purchase();
        let prices = game.religious_prices(upgrade);
        let bought = game.item_count(item);
        entries.push(Entry {
            title: upgrade.label().to_owned(),
            details: format!(
                "{}\n\n{}\n\nCost: {}\nOwned: {bought}",
                upgrade.label(),
                item.definition().description,
                prices_text(&prices)
            ),
            kind: CardKind::ReligiousUpgrade(upgrade),
        });
    }
    for transform in [
        ReligiousTransform::Unicorns,
        ReligiousTransform::Alicorns,
        ReligiousTransform::TimeCrystals,
    ] {
        if !game.transform_available(transform) {
            continue;
        }
        let (from, to, price) = transform.resources();
        entries.push(Entry {
            title: transform.label().to_owned(),
            details: format!(
                "Each: {} {} → {} {}\nCorruption: {:.8} /s\nProgress: {:.4}%",
                number(price),
                from.label(),
                number(game.transform_yield(transform)),
                to.label(),
                game.corruption_rate() * f64::from(kitten_core::TICKS_PER_SECOND),
                game.religion.corruption_progress * 100.0
            ),
            kind: CardKind::Transform(transform),
        });
    }

    if game.active(kitten_core::Building::Ziggurat) > 0
        && game.items.ziggurat[Z::BlackPyramid as usize].unlocked
    {
        entries.push(Entry {
            title: "Refine tears".to_owned(),
            details: format!(
                "Each: 10,000 tears → 1 sorrow\nSorrow: {} / {}",
                crate::formatting::number(game.amount(Resource::Sorrow)),
                crate::formatting::number(game.capacity(Resource::Sorrow).unwrap_or(0.0))
            ),
            kind: CardKind::Tears,
        });
    }

    for pact in Pact::ALL {
        if !game.pacts_visible() || !game.pact_available(pact) || pact == Pact::Fractured {
            continue;
        }
        let prices = game.pact_prices(pact);
        entries.push(Entry {
            title: pact.label().to_owned(),
            details: format!(
                "{}\n\n{}\n\nCost: {}\nAvailable Pacts: {}\nDebt: {} / 50\nDebt effectiveness: {:.2}%",
                pact.label(),
                pact.definition().description,
                prices_text(&prices),
                number(game.effect(Effect::PactsAvailable)),
                number(game.religion.necrocorn_debt),
                game.debt_penalty_ratio() * 100.0
            ),
            kind: CardKind::Pact(pact),
        });
    }
    if game.religion.active_holy_genocide > 0 || game.item_on(T::HolyGenocide) > 0 {
        entries.push(Entry {
            title: "Disable Holy Genocide".to_owned(),
            details: "Disable Holy Genocide for this run.".to_owned(),
            kind: CardKind::Action {
                action: Action::DisableHolyGenocide,
                ready: true,
                prices: Vec::new(),
            },
        });
    }
    entries
}
