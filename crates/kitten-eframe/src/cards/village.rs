use super::{Command, add, costs, header, split_row};
use crate::{
    icons,
    model::{CardKind, Entry, number},
    summary,
};
use eframe::egui;
use kitten_core::{
    Action, CraftAmount, Game, HuntAmount, Job, JobBehavior, Resource,
    content::{Challenge, Craft, Perk, Policy},
};

pub(super) fn show(ui: &mut egui::Ui, game: &Game, entry: &Entry, commands: &mut Vec<Command>) {
    match &entry.kind {
        CardKind::Job(job) => job_card(ui, game, entry, *job, commands),
        CardKind::Craft(craft) => craft_card(ui, game, entry, *craft, commands),
        CardKind::Kitten(id) => kitten_card(ui, game, entry, *id, commands),
        CardKind::Hunt => hunt_card(ui, game, entry, commands),
        CardKind::Festival => festival_card(ui, game, entry, commands),
        CardKind::Loadout(index) => loadout_card(ui, game, entry, *index, commands),
        _ => unreachable!("village card dispatch"),
    }
}

fn job_card(ui: &mut egui::Ui, game: &Game, entry: &Entry, job: Job, commands: &mut Vec<Command>) {
    let workers = game.workers(job);
    let limit = game.job_limit(job);
    header(
        ui,
        &entry.title,
        &super::condition_details(game, 1, entry),
        &format!("{workers} / {limit}"),
        None,
        |_| {},
    );
    ui.horizontal_wrapped(|ui| {
        add(ui, commands, "-1", workers > 0, Action::Unassign(job));
        add(
            ui,
            commands,
            "+1",
            game.free_kittens() > 0 && workers < limit,
            Action::Assign(job),
        );
    });
    let production = job.resource_production(game);
    if production.is_empty() {
        ui.weak("No direct production");
    } else {
        ui.label(format!(
            "Base: {}",
            production
                .iter()
                .map(|rate| {
                    format!("{} {} / tick", rate.resource.label(), number(rate.per_tick))
                })
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
}

fn craft_card(
    ui: &mut egui::Ui,
    game: &Game,
    entry: &Entry,
    craft: Craft,
    commands: &mut Vec<Command>,
) {
    let prices = game.craft_prices(craft);
    header(
        ui,
        &entry.title,
        &format!(
            "{}\n\nCraft yield is per operation, before storage limits.",
            super::condition_details(game, 1, entry)
        ),
        &number(game.amount(craft.resource())),
        Some(icons::resource(craft.resource())),
        |_| {},
    );
    ui.horizontal_wrapped(|ui| {
        add(
            ui,
            commands,
            "+1",
            game.can_afford(&prices),
            Action::Craft(craft, 1),
        );
        for (label, amount) in [
            ("1%", CraftAmount::Small),
            ("5%", CraftAmount::Medium),
            ("10%", CraftAmount::Large),
            ("All", CraftAmount::All),
        ] {
            add(
                ui,
                commands,
                label,
                game.craft_quantity(craft, amount) > 0.0,
                Action::CraftBatch { craft, amount },
            );
        }
    });
    split_row(ui, 152.0, |left, right| {
        costs(left, game, &prices);
        add(
            right,
            commands,
            "+",
            game.free_engineers() > 0,
            Action::AssignEngineer(craft),
        );
        right.label(game.craft_engineers(craft).to_string());
        add(
            right,
            commands,
            "-",
            game.craft_engineers(craft) > 0,
            Action::UnassignEngineer(craft),
        );
        right.small("Engineers");
    });
    ui.weak(egui::RichText::new(summary::craft(game, craft)).small());
}

fn kitten_card(
    ui: &mut egui::Ui,
    game: &Game,
    entry: &Entry,
    id: kitten_core::KittenId,
    commands: &mut Vec<Command>,
) {
    let Some(kitten) = game.kitten(id) else {
        return;
    };
    header(
        ui,
        &entry.title,
        &super::condition_details(game, 1, entry),
        &format!("Rank {}", kitten.rank),
        Some(icons::resource(Resource::Kittens)),
        |_| {},
    );
    split_row(ui, 112.0, |left, right| {
        left.label(format!(
            "{} / {}",
            kitten.aptitude.label(),
            kitten.job.map_or("Unassigned", Job::label)
        ));
        if right
            .button(if kitten.favorite { "★" } else { "☆" })
            .on_hover_text("Toggle favorite")
            .clicked()
        {
            commands.push(Command::Action(Action::Favorite(id)));
        }
        if right
            .add_enabled(
                !game.challenge_active(Challenge::Anarchy)
                    && (!game.policy(Policy::Theocracy) || kitten.job == Some(Job::Priest)),
                egui::Button::new("Leader").selected(game.village.leader.is_appointed(id)),
            )
            .on_hover_text("Appoint as leader")
            .clicked()
        {
            commands.push(Command::Action(Action::MakeLeader(id)));
        }
    });
    split_row(ui, 32.0, |left, right| {
        add(
            left,
            commands,
            "Promote",
            game.can_promote(id),
            Action::Promote(id),
        );
        add(
            left,
            commands,
            "Unassign",
            kitten.job.is_some(),
            Action::UnassignKitten(id),
        );
        super::controls(right, "Kitten controls", |ui| {
            let before = commands.len();
            add(
                ui,
                commands,
                "Remove leader",
                game.village.leader.kitten() == Some(id),
                Action::RemoveLeader,
            );
            if commands.len() > before {
                ui.close();
            }
        });
    });
}

fn hunt_card(ui: &mut egui::Ui, game: &Game, entry: &Entry, commands: &mut Vec<Command>) {
    header(
        ui,
        &entry.title,
        &super::condition_details(game, 1, entry),
        &format!("{} squads", number(game.hunt_squads(HuntAmount::All))),
        None,
        |_| {},
    );
    ui.horizontal_wrapped(|ui| {
        for (label, amount) in [
            ("x1", HuntAmount::Squads(1)),
            ("x10", HuntAmount::Squads(10)),
            ("20%", HuntAmount::Fifth),
            ("50%", HuntAmount::Half),
            ("All", HuntAmount::All),
        ] {
            add(
                ui,
                commands,
                label,
                game.hunt_squads(amount) >= 1.0,
                Action::Hunt(amount),
            );
        }
    });
    ui.label(format!(
        "{} {} / squad",
        Resource::Manpower.label(),
        number(game.hunt_cost())
    ));
}

fn festival_card(ui: &mut egui::Ui, game: &Game, entry: &Entry, commands: &mut Vec<Command>) {
    header(
        ui,
        &entry.title,
        &super::condition_details(game, 1, entry),
        &format!("{} days left", game.calendar.festival_days),
        None,
        |_| {},
    );
    ui.horizontal_wrapped(|ui| {
        for (label, count) in [("x1", 1), ("x10", 10), ("x100", 100)] {
            if count == 1 || game.perk(Perk::Carnivals) {
                add(
                    ui,
                    commands,
                    label,
                    game.can_afford(&game.festival_prices(count)),
                    Action::Festival(count),
                );
            }
        }
    });
    costs(ui, game, &game.festival_prices(1));
}

fn loadout_card(
    ui: &mut egui::Ui,
    game: &Game,
    entry: &Entry,
    index: usize,
    commands: &mut Vec<Command>,
) {
    let Some(loadout) = game.village.loadouts.entries.get(index) else {
        return;
    };
    let status = match (
        game.village.loadouts.selected == Some(index),
        loadout.pinned,
    ) {
        (true, true) => "Selected / Pinned",
        (true, false) => "Selected",
        (false, true) => "Pinned",
        (false, false) => "",
    };
    header(
        ui,
        &entry.title,
        &super::condition_details(game, 1, entry),
        status,
        None,
        |ui| {
            super::controls(ui, "Loadout controls", |ui| {
                let before = commands.len();
                if ui.button("Rename").clicked() {
                    commands.push(Command::RenameLoadout(index));
                }
                add(
                    ui,
                    commands,
                    if loadout.pinned { "Unpin" } else { "Pin" },
                    true,
                    Action::PinLoadout(index),
                );
                add(ui, commands, "Delete", true, Action::DeleteLoadout(index));
                if commands.len() > before {
                    ui.close();
                }
            });
        },
    );
    ui.horizontal_wrapped(|ui| {
        add(ui, commands, "Apply", true, Action::ApplyLoadout(index));
        add(ui, commands, "Update", true, Action::UpdateLoadout(index));
    });
    let jobs = loadout
        .jobs
        .iter()
        .filter(|job| job.weight > 0)
        .map(|job| format!("{} {}", job.job.label(), job.weight))
        .collect::<Vec<_>>();
    ui.label(if jobs.is_empty() {
        "No job weights".to_owned()
    } else {
        format!("Job weights: {}", jobs.join(", "))
    });
    let engineers = loadout
        .engineers
        .iter()
        .filter(|craft| craft.weight > 0)
        .map(|craft| format!("{} {}", craft.craft.resource().label(), craft.weight))
        .collect::<Vec<_>>();
    if !engineers.is_empty() {
        ui.label(format!("Engineer weights: {}", engineers.join(", ")));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn click(game: &Game, entry: &Entry, label: &str) -> Vec<Command> {
        let ctx = egui::Context::default();
        icons::configure_fonts(&ctx);
        let mut commands = Vec::new();
        let mut draw = |events| {
            ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(400.0, 400.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        show(ui, game, entry, &mut commands);
                    });
                },
            )
        };
        draw(Vec::new());
        let output = draw(Vec::new());
        let pos = output
            .shapes
            .iter()
            .find_map(|shape| {
                if let egui::epaint::Shape::Text(text) = &shape.shape
                    && text.galley.job.text == label
                {
                    Some(text.pos + text.galley.size() * 0.5)
                } else {
                    None
                }
            })
            .expect("visible action button");
        draw(vec![egui::Event::PointerMoved(pos)]);
        draw(
            [true, false]
                .map(|pressed| egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                })
                .to_vec(),
        );
        commands
    }

    #[test]
    fn grouped_cards_keep_exact_and_percentage_actions_distinct() {
        let mut game = Game::default();
        game.resources[Resource::Wood].amount = 10_000.0;
        game.resources[Resource::Manpower].amount = 10_000.0;
        let craft = Entry {
            title: "Beam".into(),
            details: String::new(),
            kind: CardKind::Craft(Craft::Beam),
        };
        assert!(matches!(
            click(&game, &craft, "+1").as_slice(),
            [Command::Action(Action::Craft(Craft::Beam, 1))]
        ));
        assert!(matches!(
            click(&game, &craft, "1%").as_slice(),
            [Command::Action(Action::CraftBatch {
                craft: Craft::Beam,
                amount: CraftAmount::Small
            })]
        ));
        let hunt = Entry {
            title: "Hunt".into(),
            details: String::new(),
            kind: CardKind::Hunt,
        };
        assert!(matches!(
            click(&game, &hunt, "x10").as_slice(),
            [Command::Action(Action::Hunt(HuntAmount::Squads(10)))]
        ));
    }
}
