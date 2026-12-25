use crate::app::{Entry, number};
use kitten_core::content::{Challenge, ChronoforgeUpgrade, Pact, Perk, Upgrade, VoidUpgrade};
use kitten_core::{Action, Game, ResetMode, Resource, Tech};

pub fn entries(game: &Game) -> Vec<Entry> {
    let mut entries = Vec::new();
    for id in Challenge::ALL {
        let state = game.items.challenges[id as usize];
        if !state.unlocked {
            continue;
        }
        let action = if id == Challenge::IronWill {
            "Enter: review Iron Will reset confirmation."
        } else {
            "Enter: select / deselect for the next challenge run.\na: review reset confirmation for all selected challenges."
        };
        entries.push(Entry {
            label: format!(
                "{}{}{} | Completed {}",
                id.label(),
                if state.active { " [active]" } else { "" },
                if state.pending { " [selected]" } else { "" },
                state.completions
            ),
            details: format!(
                "{}\n\n{}\n\nReward: {}\nCompletions: {}\n\n{action}",
                id.label(),
                id.definition().description,
                id.definition().effect_description,
                state.completions
            ),
            action: Some(Action::ToggleChallenge(id)),
            ready: true,
        });
    }
    let reserves = &game.challenges.reserves;
    if !reserves.exists() && !game.research.researched.contains(Tech::Chronophysics) {
        return entries;
    }
    let can_claim = game.can_claim_reserves();
    let mut details = format!(
        "When you start a challenge, Chronosphere resources are stored in reserves.\nReserves persist through resets until reclaimed.\n\nCryochambers in reserve: {}\n\n{}",
        reserves.cryochambers,
        if can_claim {
            "Enter: reclaim reserves."
        } else {
            "You can reclaim reserves outside challenges and Iron Will."
        }
    );
    let summary = if reserves.resources.is_empty() {
        "No resources in reserve".to_owned()
    } else if game.perk(Perk::Ascoh) {
        for craftable in [false, true] {
            for resource in Resource::ALL {
                if (resource.definition().flags.craftable && resource != Resource::Wood)
                    != craftable
                {
                    continue;
                }
                if let Some(amount) = reserves.resources.get(&resource) {
                    details.push_str(&format!("\n{} {}", number(*amount), resource.label()));
                }
            }
        }
        format!("{} resources in reserve", reserves.resources.len())
    } else {
        match reserves.resources.len() {
            1..10 => "A few resources in reserve",
            10..20 => "Some resources in reserve",
            20..30 => "Many resources in reserve",
            _ => "Tons of resources in reserve",
        }
        .to_owned()
    };
    if game.perk(Perk::Ascoh) && !reserves.kittens.is_empty() {
        details.push_str("\n\nKittens in reserve:");
        let fractured = game.item_count(Pact::Fractured) > 0;
        for kitten in reserves.kittens.iter().take(30) {
            if fractured {
                details.push_str("\n??? | ??? | Rank ?");
            } else {
                details.push_str(&format!(
                    "\n{} {} | {} | Rank {}",
                    kitten.name,
                    kitten.surname,
                    kitten.aptitude.label(),
                    kitten.rank
                ));
            }
        }
        if reserves.kittens.len() > 30 {
            details.push_str("\n...");
        }
    }
    entries.push(Entry {
        label: format!(
            "Reserves: {summary} | Cryochambers {}",
            reserves.cryochambers
        ),
        details,
        action: can_claim.then_some(Action::ClaimReserves),
        ready: can_claim,
    });
    entries
}

pub fn reset_confirmation(game: &Game, mode: ResetMode) -> (&'static str, String) {
    if mode == ResetMode::Normal {
        let kittens = game.amount(Resource::Kittens);
        let reward = game.reset_rewards();
        let bonus = if kittens > 70.0 {
            "You will receive extra happiness and bonus to production."
        } else if kittens > 60.0 {
            "You will receive extra happiness bonus."
        } else if kittens <= 35.0 {
            "You will receive NO BONUS points. Existing bonus points and achievements are kept."
        } else {
            "You will get bonus points for happiness."
        };
        let mut text = format!(
            "Reset this run?\n\n{bonus}\nParagon earned: +{}\nAchievements and bonus points are kept.\nSelected challenges are cleared.",
            number(reward.paragon)
        );
        let years = 1000 - game.calendar.year % 1000;
        if game.upgrade(Upgrade::TachyonModerator)
            && game.items.chronoforge[ChronoforgeUpgrade::BlastFurnace as usize].heat
                >= years as f64 * 100.0
        {
            text.push_str("\n\nThe Chrono Furnace has fuel left that will be wasted by resetting.");
        }
        return (" Reset game ", text);
    }
    let selected = Challenge::ALL
        .into_iter()
        .filter(|id| game.items.challenges[*id as usize].pending)
        .map(Challenge::label)
        .collect::<Vec<_>>()
        .join(", ");
    let mut text = if mode == ResetMode::IronWill {
        "Reset this run and enter Iron Will?".to_owned()
    } else {
        "Reset this run and start the selected challenges?".to_owned()
    };
    if !selected.is_empty() {
        text.push_str(&format!("\n\nSelected: {selected}"));
    }
    text.push_str("\n\nChronosphere resources will be stored in reserves.");
    if mode == ResetMode::Challenges
        && game.items.challenges[Challenge::PostApocalypse as usize].pending
        && game.items.challenges[Challenge::WinterIsComing as usize].pending
        && game.item_count(VoidUpgrade::Cryochambers) > 0
    {
        text.push_str("\n\nWARNING: Limited time to establish kitten housing!");
    }
    (" Challenge confirmation ", text)
}
