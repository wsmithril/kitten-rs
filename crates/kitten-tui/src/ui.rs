use crate::app::{App, Overlay, Page, number};
use kitten_core::{Building, Resource, TICKS_PER_SECOND, Tech};
use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect},
    style::{Color, Modifier, Style},
    text::Line,
    widgets::{Block, Borders, Clear, List, ListItem, ListState, Paragraph, Wrap},
};

const ACCENT: Color = Color::Cyan;

pub fn draw(frame: &mut Frame, app: &App) {
    let area = frame.area();
    if area.width < 40 || area.height < 12 {
        frame.render_widget(
            Paragraph::new("kitten-rs\nResize terminal to at least 40 x 12."),
            area,
        );
        return;
    }
    let rows = Layout::vertical([
        Constraint::Length(3),
        Constraint::Min(3),
        Constraint::Length(if area.height < 22 { 3 } else { 5 }),
        Constraint::Length(2),
    ])
    .split(area);
    let game = &app.game;
    let calendar = if game.research.researched.contains(Tech::Calendar) {
        format!(
            "Year {} | {} | Day {}",
            game.calendar.year,
            game.current_season().name(),
            game.calendar.day.floor()
        )
    } else {
        format!(
            "{} | Research Calendar to see the date",
            game.current_season().name()
        )
    };
    let weather = match game.calendar.weather {
        Some(kitten_core::Weather::Warm) => "Warm",
        Some(kitten_core::Weather::Cold) => "Cold",
        None => "Normal",
    };
    let status = if game.paused { "PAWSED" } else { "Running" };
    frame.render_widget(
        Paragraph::new(format!(
            "{calendar} | {weather} | {status}\nKittens: {}/{} | Free: {} | Happiness: {:.0}%{}",
            game.village.kittens.len(),
            game.housing(),
            game.free_kittens(),
            game.happiness() * 100.0,
            if game.observe_remaining > 0 {
                " | [o] Observe!"
            } else {
                ""
            }
        ))
        .block(
            Block::default()
                .borders(Borders::BOTTOM)
                .title(" kitten-rs  |  alpha r3 "),
        ),
        rows[0],
    );

    let slots = app.slots(area.width);
    let sidebar = area.width >= 65;
    let details = area.width >= 132;
    let mut constraints = Vec::new();
    if sidebar {
        constraints.push(Constraint::Length(23));
    }
    constraints.extend(slots.iter().map(|_| Constraint::Fill(1)));
    if details {
        constraints.push(Constraint::Length(31));
    }
    let columns = Layout::horizontal(constraints).split(rows[1]);
    let mut index = 0;
    if sidebar {
        resources(frame, app, columns[index]);
        index += 1;
    }
    for slot in slots {
        panel(frame, app, slot, columns[index]);
        index += 1;
    }
    if details {
        detail(frame, app, columns[index]);
    }

    let visible = rows[2].height.saturating_sub(2) as usize;
    let logs: Vec<_> = app
        .log
        .iter()
        .skip(app.log.len().saturating_sub(visible))
        .map(|message| Line::from(message.as_str()))
        .collect();
    frame.render_widget(
        Paragraph::new(logs).block(Block::bordered().title(" Event log ")),
        rows[2],
    );
    let rates = game.resources[Resource::Catnip].rate * f64::from(TICKS_PER_SECOND);
    let footer = if sidebar {
        format!(
            "g Gather  r Refine  L Loadouts  Enter Act  b Queue  - Unassign  x Batch:{}\nTab Focus  [/] Page  i Details  R Reset  z Undo  p Pawse  s Save  q Save & quit  ? Help",
            app.batch
        )
    } else {
        format!(
            "Catnip {} ({rates:+.2}/s) | Wood {} | Sci {}\ng Gather  r Refine  Enter Act  ? Help",
            number(game.amount(Resource::Catnip)),
            number(game.amount(Resource::Wood)),
            number(game.amount(Resource::Science))
        )
    };
    frame.render_widget(
        Paragraph::new(footer).style(Style::default().fg(Color::Gray)),
        rows[3],
    );
    if app.overlay == Some(Overlay::Help) {
        let popup = popup(area);
        frame.render_widget(Clear, popup);
        frame.render_widget(Paragraph::new("g              Gather catnip (also while pawsed)\nr              Refine catnip using current cost and yield\no              Observe an astronomical event\nz              Undo the most recent supported action\nL              Apply a pinned loadout\nR              Reset the current run (confirm)\nUp/Down, j/k   Select a row\nEnter / +      Execute / assign one worker\n-              Unassign one worker\nt / Delete     Toggle / sell the selected building\ne              Bonfire: active controls ±1 / ±25 / All\nCtrl+u/d       Bonfire: active +1 / -1\nA / D          Build all / sell all (confirm)\nu / d          Stage / Space or Time active +1 / -1\na              Toggle automation / start selected challenges\n1 / 5 / 0 / *  Craft small / medium / large / all\nx              Building / queue batch: 1 or 10\nb / B          Queue selected item / fill queue\n< / >          Queue: move earlier / later\nTab/Shift+Tab  Focus another panel\n[ / ]          Choose this panel's page\ni              Show selected row's details\nPgUp/PgDn      Census page\nv / f / l      Census: promote / favorite / remove leader\na / -          Workshop: assign / unassign an engineer\nf              Trade: pin / unpin the selected partner\np              Pawse / resume\ns              Save game\nq / Ctrl+C     Save and quit\nEsc / ?        Close this overlay\n\nPages appear as their original prerequisites are met.\nThe game runs in overlays. Use p before entering text.\nOffline progression can be enabled in Settings.")
            .wrap(Wrap { trim: false }).block(Block::bordered().title(" Controls ").border_style(Style::default().fg(ACCENT))), popup);
    } else if matches!(
        app.overlay,
        Some(
            Overlay::RenameLoadout
                | Overlay::PinnedLoadouts { .. }
                | Overlay::BuildingActivation { .. }
        )
    ) {
        let (title, body) = match app.overlay.unwrap() {
            Overlay::BuildingActivation { building, selected } => {
                let rows = crate::app::ACTIVATION_CHANGES
                    .iter()
                    .enumerate()
                    .map(|(index, (label, _))| {
                        format!("{} {label}", if index == selected { ">" } else { " " })
                    })
                    .collect::<Vec<_>>()
                    .join("\n");
                (
                    " Active buildings ",
                    format!(
                        "{}: {} / {} active\n\n{rows}\n\nu/d ±1 | U/D ±25 | +/- All\nUp/Down Select | Enter Execute | Esc Close",
                        app.game.building_label(building),
                        app.game.active(building),
                        app.game.count(building)
                    ),
                )
            }
            Overlay::RenameLoadout => {
                let Some(rename) = &app.loadout_rename else {
                    return;
                };
                (
                    " Rename loadout ",
                    format!(
                        "{}\n\n{}_\n\nEnter Save | Esc Cancel | Ctrl+u Clear",
                        rename.error.as_deref().unwrap_or("Loadout name:"),
                        rename.input
                    ),
                )
            }
            Overlay::PinnedLoadouts { selected } => {
                let rows = crate::loadouts::pinned(&app.game);
                let body = rows
                    .iter()
                    .enumerate()
                    .skip(selected.saturating_sub(8))
                    .take(16)
                    .map(|(index, (_, title))| {
                        format!("{} {title}", if index == selected { ">" } else { " " })
                    })
                    .collect::<Vec<_>>()
                    .join("\n");
                (
                    " Pinned loadouts ",
                    format!("{body}\n\nUp/Down Select | Enter Apply | Esc Close"),
                )
            }
            _ => unreachable!(),
        };
        let area = popup(area);
        frame.render_widget(Clear, area);
        frame.render_widget(
            Paragraph::new(body)
                .wrap(Wrap { trim: false })
                .block(Block::bordered().title(title)),
            area,
        );
    } else if app.overlay == Some(Overlay::WebSave) {
        if let Some(transfer) = &app.web_transfer {
            let area = popup(area);
            let (title, text) = crate::web_save::text(transfer);
            let body = app
                .web_error
                .as_ref()
                .map_or(text.clone(), |error| format!("{error}\n\n{text}"));
            frame.render_widget(Clear, area);
            frame.render_widget(
                Paragraph::new(body)
                    .wrap(Wrap { trim: false })
                    .scroll((app.web_scroll, 0))
                    .block(
                        Block::bordered()
                            .title(title)
                            .title_bottom(" PgUp/PgDn Scroll | Esc Cancel "),
                    ),
                area,
            );
        }
    } else if let Some((title, text)) = confirmation(app) {
        let popup = popup(area);
        frame.render_widget(Clear, popup);
        frame.render_widget(
            Paragraph::new(text)
                .wrap(Wrap { trim: false })
                .block(Block::bordered().title(title)),
            popup,
        );
    } else if app.overlay == Some(Overlay::Details) {
        let popup = popup(area);
        frame.render_widget(Clear, popup);
        detail(frame, app, popup);
    }
}

fn confirmation(app: &App) -> Option<(&'static str, String)> {
    let game = &app.game;
    let (title, text) = match app.overlay? {
        Overlay::ConfirmRedeemGift(_) => {
            (" Unwrap gift ", "Open this Eldermass present?".to_owned())
        }
        Overlay::ConfirmClearJobs => (
            " Clear all jobs ",
            "Unassign all kittens and engineer specializations?".to_owned(),
        ),
        Overlay::RenameLoadout
        | Overlay::PinnedLoadouts { .. }
        | Overlay::BuildingActivation { .. } => return None,
        Overlay::ConfirmDeleteLoadout(index) => (
            " Delete loadout ",
            format!(
                "Delete {}?",
                game.village
                    .loadouts
                    .entries
                    .get(index)
                    .map(|entry| entry.title.display_lossy())
                    .unwrap_or_else(|| "this loadout".to_owned())
            ),
        ),
        Overlay::ConfirmDeleteAllLoadouts => (
            " Delete all loadouts ",
            "Delete all saved loadouts and default templates?".to_owned(),
        ),
        Overlay::WebSave => return None,
        Overlay::ConfirmReset(mode) => crate::challenges::reset_confirmation(game, mode),
        Overlay::ConfirmBlackcoinCrash => {
            (" Crash Blackcoin ", crate::market::crash_confirmation(game))
        }
        Overlay::ConfirmQueuedHousing(target) => (
            " Leave Iron Will ",
            format!(
                "Build one {} from the queue and leave Iron Will?\nThe queue entry remains for its next attempt.",
                target.label(game)
            ),
        ),
        Overlay::ConfirmSpaceHousing(building) => (
            " Leave Iron Will ",
            format!(
                "Build {} and leave Iron Will for this run?\nCost: {}",
                building.label(),
                crate::app::prices_text(&game.space_building_prices(building))
            ),
        ),
        Overlay::ConfirmSpaceAll(building) => (
            " Build all space buildings ",
            format!(
                "Build all affordable {}?{}",
                building.label(),
                if game.requires_space_housing_confirmation(building) {
                    " This ends Iron Will."
                } else {
                    ""
                }
            ),
        ),
        Overlay::ConfirmSpaceSale(building) => (
            " Sell all space buildings ",
            format!(
                "Sell all {} {} for 50% refunds?",
                game.item_count(building),
                building.label()
            ),
        ),
        Overlay::ConfirmTimeHousing(upgrade) => (
            " Leave Iron Will ",
            format!(
                "Build {} and leave Iron Will for this run?\nCost: {}",
                upgrade.label(),
                crate::app::prices_text(&game.time_upgrade_prices(upgrade))
            ),
        ),
        Overlay::ConfirmTimeAll(upgrade) => (
            " Build all time upgrades ",
            format!(
                "Build all affordable {}?{}",
                upgrade.label(),
                if game.requires_time_housing_confirmation(upgrade) {
                    " This ends Iron Will."
                } else {
                    ""
                }
            ),
        ),
        Overlay::ConfirmFixAll => (
            " Fix all cryochambers ",
            format!(
                "Fix all affordable used cryochambers?\nCost per chamber: {}",
                crate::app::prices_text(&game.fix_cryochamber_prices())
            ),
        ),
        Overlay::ConfirmBurnParagon(stage) => {
            use crate::app::BurnConfirmation;
            let text = match stage {
                BurnConfirmation::Small | BurnConfirmation::Large => format!(
                    "Burn all {} Paragon?\n\nAll points become Burned Paragon.",
                    number(game.amount(Resource::Paragon))
                ),
                BurnConfirmation::VerifyLarge => format!(
                    "Confirm burning all {} Paragon?",
                    number(game.amount(Resource::Paragon))
                ),
                BurnConfirmation::LeaveIronWill => {
                    "Confirm this burn and leave Iron Will?".to_owned()
                }
            };
            (" Burn paragon ", text)
        }
        Overlay::ConfirmAdore => (
            " Adore the galaxy ",
            format!(
                "Convert {} Worship into {} Epiphany?",
                number(game.religion.worship),
                number(game.adore_gain(1.01))
            ),
        ),
        Overlay::ConfirmTranscend => (
            " Transcend ",
            format!(
                "Transcend from tier {} to {}?\n\nCost: {} Epiphany\nAvailable: {}\nEpiphany must exceed the price.",
                game.religion.transcendence_tier,
                u64::from(game.religion.transcendence_tier) + 1,
                number(game.transcendence_price()),
                number(game.religion.epiphany)
            ),
        ),
        Overlay::ConfirmDisableHolyGenocide => (
            " Disable Holy Genocide ",
            "Disable Holy Genocide for this run?".to_owned(),
        ),
        Overlay::ConfirmReligiousAll(upgrade) => (
            " Buy all religious upgrades ",
            format!("Buy all affordable {} (up to 10,000)?", upgrade.label()),
        ),
        Overlay::ConfirmReligionSale(upgrade) => (
            " Sell all religious upgrades ",
            format!(
                "Sell {} levels of {} with 50% refunds?\nThe final level is retained.",
                game.item_count(upgrade).saturating_sub(1),
                upgrade.label()
            ),
        ),
        Overlay::ConfirmEmbassies(nation) => (
            " Build all embassies ",
            format!(
                "Build all affordable {} embassies (up to 10,000)?\n\nCulture is spent until another embassy is unaffordable.",
                nation.race().label()
            ),
        ),
        Overlay::ConfirmStage { building, stage } => (
            " Change stage ",
            format!(
                "Change {} to {}?\n\nAll {} current buildings are sold for 50% refunds.\nThe new stage starts with zero buildings.",
                game.building_label(building),
                building.definition().stage(stage.index()).label,
                game.count(building)
            ),
        ),
        Overlay::ConfirmBuildAll(building) => (
            " Build all ",
            format!(
                "Build all affordable {} (up to 10,000)?\n\n{}",
                game.building_label(building),
                if game.requires_housing_confirmation(building) {
                    "This ends Iron Will for this run."
                } else {
                    "Resources are spent until another building is unaffordable."
                }
            ),
        ),
        Overlay::ConfirmSellAll(building) => (
            " Sell all ",
            format!(
                "Sell all {} {}?\n\nEach building gives a 50% refund.",
                game.count(building),
                game.building_label(building)
            ),
        ),
        Overlay::ConfirmCraft { craft, .. } => (
            " Refine all catnip ",
            format!(
                "Craft all {}?\n\nCatnip supplies may not last through winter.\nCached food estimate: {:.3} catnip /s",
                craft.resource().label(),
                game.village.food_advisor_rate * f64::from(TICKS_PER_SECOND)
            ),
        ),
        Overlay::ConfirmHousing { building, queued } => (
            " Leave Iron Will ",
            format!(
                "Build {} and leave Iron Will?\n\nThis ends Iron Will for this run.\nCost: {}\n\n{}",
                game.building_label(building),
                crate::app::prices_text(&game.building_prices(building)),
                if queued {
                    "Your queue will attempt this entry again."
                } else {
                    ""
                }
            ),
        ),
        Overlay::ConfirmPolicy(policy) => {
            let blocks = policy
                .definition()
                .blocks
                .iter()
                .map(|policy| policy.label())
                .collect::<Vec<_>>()
                .join(", ");
            (
                " Adopt policy ",
                format!(
                    "Adopt {}?\n\n{}\n\nCost: {}\nBlocks: {}\n\nThis choice is permanent for this run.",
                    policy.label(),
                    policy.definition().description,
                    crate::app::prices_text(&game.policy_prices(policy)),
                    if blocks.is_empty() { "None" } else { &blocks }
                ),
            )
        }
        Overlay::Help | Overlay::Details => return None,
    };
    Some((
        title,
        format!("{text}\n\nY / Enter: confirm\nN / Esc: cancel"),
    ))
}

fn resources(frame: &mut Frame, app: &App, area: Rect) {
    let mut lines = Vec::new();
    for resource in Resource::ALL {
        if resource != Resource::Catnip
            && !(resource == Resource::Science && app.game.count(Building::Library) > 0)
            && !app.game.resources[resource].unlocked
            && app.game.amount(resource) == 0.0
            && app.game.net_rate(resource) == 0.0
        {
            continue;
        }
        let value = app.game.amount(resource);
        let maximum = app.game.capacity(resource);
        let rate = app.game.net_rate(resource) * f64::from(TICKS_PER_SECOND);
        lines.push(Line::styled(
            resource.label(),
            Style::default().add_modifier(Modifier::BOLD),
        ));
        lines.push(Line::from(format!(
            "{} / {}",
            number(value),
            maximum.map_or_else(|| "∞".to_owned(), number)
        )));
        lines.push(Line::styled(
            format!("{rate:+.3}/s"),
            Style::default().fg(if rate < 0.0 {
                Color::LightRed
            } else {
                Color::Green
            }),
        ));
        lines.push(Line::default());
    }
    let demand = app.game.village.kittens.len() as f64 * 0.85 * f64::from(TICKS_PER_SECOND);
    lines.push(Line::from(format!("Food demand: {demand:.2}/s")));
    if app.game.resources[Resource::Catnip].rate < 0.0 {
        lines.push(Line::styled(
            "Food is decreasing!",
            Style::default().fg(Color::LightRed),
        ));
    }
    frame.render_widget(
        Paragraph::new(lines).block(Block::bordered().title(" Resources ")),
        area,
    );
}

fn panel(frame: &mut Frame, app: &App, slot: usize, area: Rect) {
    let page = app.preferences.panels[slot];
    let focus = slot == app.preferences.focus;
    let header = if page == Page::Village {
        format!(
            "Population {}/{} | Free {}\nArrival {:.0}% | Deaths {}\nFestival {} days",
            app.game.village.kittens.len(),
            app.game.housing(),
            app.game.free_kittens(),
            app.game.village.growth_progress * 100.0,
            app.game.village.dead_kittens,
            app.game.calendar.festival_days
        )
    } else if page == Page::Space {
        crate::space::header(&app.game)
    } else if page == Page::Time {
        crate::time::header(&app.game)
    } else if page == Page::Loadouts {
        "Enter Apply | u Update | n Rename | f Pin\nDelete Remove | D Delete all | L Pinned shortcuts".to_owned()
    } else if page == Page::Settings {
        "Gameplay settings. Enter toggles the selected option.\nLayout preferences are saved separately.".to_owned()
    } else if page == Page::Queue {
        format!(
            "Queue: {} / {} | First ETA: {}\nEnter / - Remove one | Delete Remove group\n< / > Move\nOther pages: b Queue batch | B Fill queue",
            app.game.queue.len(),
            app.game.queue.capacity,
            app.game
                .queue_eta_days()
                .map_or_else(|| "Unknown".to_owned(), |days| format!("{days:.0} days"))
        )
    } else if page == Page::Policies {
        "Choices are permanent for this run.\nEnter reviews costs and conflicting policies."
            .to_owned()
    } else if page == Page::Census {
        let leader = app.game.leader().map_or_else(
            || "None".to_owned(),
            |kitten| format!("{} {}", kitten.name, kitten.surname),
        );
        format!(
            "Leader: {leader}\nPage {} | PgUp/PgDn\nEnter Appoint | v Promote | f Favorite",
            app.census_page
                .min(app.game.village.kittens.len().saturating_sub(1) / 10)
                + 1
        )
    } else if page == Page::Stats {
        "Lifetime and current run statistics.".to_owned()
    } else if page == Page::Achievements {
        format!(
            "Achievements {} | Stars {}\nBadges {}",
            app.game.achievements.earned.iter().count(),
            app.game.achievements.stars.iter().count(),
            app.game.achievements.badges.iter().count()
        )
    } else if page == Page::Challenges {
        format!(
            "Selected {} | Active {}\nEnter Select | a Start selected\nR Reset current run",
            app.game
                .items
                .challenges
                .iter()
                .filter(|state| state.pending)
                .count(),
            app.game
                .items
                .challenges
                .iter()
                .filter(|state| state.active)
                .count()
        )
    } else if page == Page::Metaphysics {
        format!(
            "Paragon {} | Burned {}\nProduction +{:.2}% | Storage +{:.2}%",
            number(app.game.amount(Resource::Paragon)),
            number(app.game.amount(Resource::BurnedParagon)),
            app.game.paragon_production_ratio() * 100.0,
            app.game.paragon_storage_ratio() * 100.0
        )
    } else if page == Page::Religion {
        format!(
            "Worship {} | Epiphany {}\nTranscendence tier {} | Solar {:.2}%\nDebt {} / 50 | Batch x{}",
            number(app.game.religion.worship),
            number(app.game.religion.epiphany),
            app.game.religion.transcendence_tier,
            app.game.solar_revolution_ratio() * 100.0,
            number(app.game.religion.necrocorn_debt),
            app.batch
        )
    } else if page == Page::Science {
        "Assign Scholars to produce science.\nObserve astronomical events with o.".to_owned()
    } else {
        format!(
            "Building batch: x{}\nGather food before building housing.",
            app.batch
        )
    };
    let block = Block::bordered()
        .title(format!(
            " {}{} ",
            page.name(),
            if focus { " [focus]" } else { "" }
        ))
        .border_style(Style::default().fg(if focus { ACCENT } else { Color::DarkGray }));
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let content = Layout::vertical([
        Constraint::Length(if inner.height < 7 { 1 } else { 3 }),
        Constraint::Min(0),
    ])
    .split(inner);
    frame.render_widget(
        Paragraph::new(header).wrap(Wrap { trim: false }),
        content[0],
    );
    let entries = app.entries(page);
    let rows: Vec<_> = entries
        .into_iter()
        .enumerate()
        .map(|(index, entry)| {
            let label = if page == Page::Settings && crate::settings::tool(index).is_some() {
                format!("[ready] {}", entry.label)
            } else if entry.action.is_none() && page == Page::Challenges {
                format!("[info] {}", entry.label)
            } else if entry.action.is_none() {
                format!("[done] {}", entry.label)
            } else if entry.ready {
                format!("[ready] {}", entry.label)
            } else {
                format!("[need] {}", entry.label)
            };
            ListItem::new(label).style(Style::default().fg(if entry.ready {
                Color::White
            } else {
                Color::Gray
            }))
        })
        .collect();
    let mut state = ListState::default().with_selected(Some(app.selected[slot]));
    frame.render_stateful_widget(
        List::new(rows)
            .highlight_symbol(if focus { "> " } else { "  " })
            .highlight_style(
                Style::default()
                    .fg(if focus { Color::Yellow } else { Color::White })
                    .add_modifier(Modifier::BOLD),
            ),
        content[1],
        &mut state,
    );
}

fn detail(frame: &mut Frame, app: &App, area: Rect) {
    let body = app
        .selected_entry()
        .map(|entry| entry.details)
        .unwrap_or_else(|| "Select a row for details.".to_owned());
    frame.render_widget(
        Paragraph::new(body)
            .wrap(Wrap { trim: false })
            .block(Block::bordered().title(" Details [i / Esc] ")),
        area,
    );
}

fn popup(area: Rect) -> Rect {
    let width = area.width.saturating_sub(4).min(80);
    let height = area.height.saturating_sub(2).min(26);
    Rect::new(
        area.x + (area.width - width) / 2,
        area.y + (area.height - height) / 2,
        width,
        height,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::Preferences;
    use kitten_core::Game;
    use ratatui::{Terminal, backend::TestBackend};

    #[test]
    fn cached_food_confirmation_displays_per_second() {
        let mut game = Game::default();
        game.village.food_advisor_rate = -1.25;
        let mut app = App::new(game, Preferences::default());
        app.overlay = Some(Overlay::ConfirmCraft {
            craft: kitten_core::content::Craft::Wood,
            amount: kitten_core::CraftAmount::All,
        });
        let (_, text) = confirmation(&app).unwrap();
        assert!(
            text.contains("Cached food estimate: -6.250 catnip /s"),
            "{text}"
        );
    }

    #[test]
    fn temporal_paradox_days_keep_their_sign_in_the_calendar() {
        let mut game = Game::default();
        game.research.researched.insert(Tech::Calendar);
        game.calendar.day = -3.5;
        let app = App::new(game, Preferences::default());
        let mut terminal = Terminal::new(TestBackend::new(120, 30)).unwrap();
        terminal.draw(|frame| draw(frame, &app)).unwrap();
        let text: String = terminal
            .backend()
            .buffer()
            .content()
            .iter()
            .map(|cell| cell.symbol())
            .collect();
        assert!(text.contains("Day -4"));
    }

    #[test]
    fn challenges_and_reset_confirmations_render_at_wide_and_narrow_widths() {
        use kitten_core::{
            ResetMode,
            content::{Challenge, Perk, VoidUpgrade},
        };
        let mut game = Game::default();
        game.items.perks.researched.insert(Perk::AdjustmentBureau);
        game.items.challenges[Challenge::WinterIsComing as usize].pending = true;
        game.items.challenges[Challenge::PostApocalypse as usize].pending = true;
        game.items.void_space[VoidUpgrade::Cryochambers as usize].count = 1;
        let mut app = App::new(
            game,
            Preferences {
                panels: [Page::Challenges, Page::Bonfire, Page::Village],
                focus: 0,
            },
        );
        for width in [70, 200] {
            let mut terminal = Terminal::new(TestBackend::new(width, 40)).unwrap();
            terminal.draw(|frame| draw(frame, &app)).unwrap();
            let text: String = terminal
                .backend()
                .buffer()
                .content()
                .iter()
                .map(|cell| cell.symbol())
                .collect();
            assert!(text.contains("Challenges [focus]"));
            assert!(text.contains("Winter Has Come"));
            app.overlay = Some(Overlay::ConfirmReset(ResetMode::Challenges));
            let (_, text) = confirmation(&app).unwrap();
            assert!(text.contains("Winter Has Come, Post Apocalypse"));
            assert!(text.contains("Limited time to establish kitten housing"));
            terminal.draw(|frame| draw(frame, &app)).unwrap();
            let text: String = terminal
                .backend()
                .buffer()
                .content()
                .iter()
                .map(|cell| cell.symbol())
                .collect();
            assert!(text.contains("Challenge confirmation"));
            app.overlay = None;
        }
    }

    #[test]
    fn wide_narrow_and_tiny_terminals_render_without_losing_focus() {
        let mut game = Game::default();
        for (building, count) in [
            (Building::Field, 20),
            (Building::Hut, 1),
            (Building::Library, 1),
        ] {
            game.buildings[building].count = count;
        }
        let mut app = App::new(game, Preferences::default());
        app.preferences.focus = 2;
        for (width, height) in [(200, 40), (120, 30), (70, 22), (40, 12), (12, 5)] {
            let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
            terminal.draw(|frame| draw(frame, &app)).unwrap();
            let text: String = terminal
                .backend()
                .buffer()
                .content()
                .iter()
                .map(|cell| cell.symbol())
                .collect();
            if width >= 100 {
                assert!(text.contains("Bonfire"));
                assert!(text.contains("Science [focus]"));
            } else if width >= 40 {
                assert!(text.contains("Science [focus]"));
            } else {
                assert!(text.contains("kitten-rs"));
            }
            assert_eq!(app.preferences.focus, 2);
        }
    }
}
