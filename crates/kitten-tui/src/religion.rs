use crate::app::{Entry, number, prices_text};
use kitten_core::content::{
    Challenge, Effect, Pact, ReligionUpgrade as R, TranscendenceUpgrade as T, ZigguratUpgrade as Z,
};
use kitten_core::{
    Action, BuildAmount, Game, ReligiousTransform, ReligiousUpgrade, Resource, TransformAmount,
};

pub fn entries(game: &Game, batch: u32) -> Vec<Entry> {
    let mut entries = Vec::new();
    if !game.challenge_active(Challenge::Atheism) {
        entries.push(Entry {
            label: format!(
                "Praise the sun [{} faith]",
                number(game.amount(Resource::Faith))
            ),
            details: format!(
                "Worship: {}\nEpiphany: {}\nApocrypha bonus: {:.2}%\nSolar Revolution: {:.2}%",
                number(game.religion.worship),
                number(game.religion.epiphany),
                game.apocrypha_bonus() * 100.0,
                game.solar_revolution_ratio() * 100.0
            ),
            action: Some(Action::Praise),
            ready: true,
        });
        if game.item_on(R::Apocripha) > 0 {
            entries.push(Entry {
                label: format!(
                    "Adore the galaxy [+{} epiphany]",
                    number(game.adore_gain(1.01))
                ),
                details: "Convert Worship to Epiphany. Enter: review confirmation.".to_owned(),
                action: Some(Action::Adore),
                ready: true,
            });
        }
        if game.item_on(R::Transcendence) > 0 {
            entries.push(Entry { label:format!("Transcend [tier {} / {} epiphany]",game.religion.transcendence_tier,number(game.transcendence_price())),details:"Transcend one tier. Epiphany must exceed the price.\nEnter: review confirmation.".to_owned(),action:Some(Action::Transcend),ready:game.transcendence_price().is_finite() });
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
        let repeatable = game.religious_upgrade_repeatable(upgrade);
        let bought = game.item_count(item);
        let available = repeatable || bought == 0;
        let section = match upgrade {
            ReligiousUpgrade::Sun(_) => "Sun",
            ReligiousUpgrade::Ziggurat(_) => "Ziggurat",
            ReligiousUpgrade::Cryptotheology(_) => "Cryptotheology",
        };
        entries.push(Entry {
            label:format!("{section}: {} ({bought}) [{}]",upgrade.label(),if available{prices_text(&prices)}else{"purchased".to_owned()}),
            details:format!("{}\n\n{}\n\nCost: {}\nOwned: {bought}\nBatch: x{batch}\nA: buy all (confirm)\nDelete / D: sell Sun upgrades / sell all (confirm)",upgrade.label(),item.definition().description,prices_text(&prices)),
            action:Some(Action::BuyReligious{upgrade,amount:BuildAmount::Count(1)}),ready:available&&game.can_afford(&prices),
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
        for (amount, label) in [
            (TransformAmount::Count(1), "x1"),
            (TransformAmount::Fifth, "20%"),
            (TransformAmount::Half, "50%"),
            (TransformAmount::All, "All"),
        ] {
            let count = game.transform_quantity(transform, amount);
            entries.push(Entry{label:format!("{} {label}",transform.label()),details:format!("{count:.0} transformations\nEach: {} {} → {} {}\nCorruption: {:.8} /s\nProgress: {:.4}%",number(price),from.label(),number(game.transform_yield(transform)),to.label(),game.corruption_rate() * f64::from(kitten_core::TICKS_PER_SECOND),game.religion.corruption_progress*100.0),action:Some(Action::ReligiousTransform{transform,amount}),ready:count>0.0&&game.amount(from)>=price*count});
        }
    }
    if game.active(kitten_core::Building::Ziggurat) > 0
        && game.items.ziggurat[Z::BlackPyramid as usize].unlocked
    {
        for count in [1, 5, 25, 100] {
            entries.push(Entry {
                label: format!("Refine tears x{count}"),
                details: format!(
                    "Each: 10,000 tears → 1 sorrow\nSorrow: {} / {}",
                    number(game.amount(Resource::Sorrow)),
                    number(game.capacity(Resource::Sorrow).unwrap_or(0.0))
                ),
                action: Some(Action::RefineTears(count)),
                ready: game.amount(Resource::Tears) >= 10000.0
                    && game.amount(Resource::Sorrow)
                        < game.capacity(Resource::Sorrow).unwrap_or(0.0),
            });
        }
    }
    for pact in Pact::ALL {
        if !game.pacts_visible() || !game.pact_available(pact) || pact == Pact::Fractured {
            continue;
        }
        let prices = game.pact_prices(pact);
        entries.push(Entry {
            label: format!(
                "Pact: {} ({}) [{}]",
                pact.label(),
                game.item_count(pact),
                prices_text(&prices)
            ),
            details: format!(
                "{}\n\n{}\n\nCost: {}\nAvailable Pacts: {}\nDebt: {} / 50\nDebt effectiveness: {:.2}%",
                pact.label(),
                pact.definition().description,
                prices_text(&prices),
                number(game.effect(Effect::PactsAvailable)),
                number(game.religion.necrocorn_debt),
                game.debt_penalty_ratio() * 100.0
            ),
            action: Some(if pact == Pact::PayDebt {
                Action::RepayPactDebt
            } else {
                Action::SignPact {
                    pact,
                    amount: BuildAmount::Count(1),
                }
            }),
            ready: game.can_afford(&prices)
                && (pact == Pact::PayDebt || game.effect(Effect::PactsAvailable) >= 1.0),
        });
    }
    if game.religion.active_holy_genocide > 0 || game.item_on(T::HolyGenocide) > 0 {
        entries.push(Entry {
            label: "Disable Holy Genocide".to_owned(),
            details: "Disable Holy Genocide for this run. Enter: review confirmation.".to_owned(),
            action: Some(Action::DisableHolyGenocide),
            ready: true,
        });
    }
    entries
}
