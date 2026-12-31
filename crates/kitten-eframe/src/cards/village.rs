use super::{Command, add, costs, header, split_row};
use crate::{
    formatting::number as resource_number,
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
    let font = egui::FontId::new(12.0, egui::FontFamily::Name("Strong".into()));
    let numeric_width = ui
        .painter()
        .layout_no_wrap(workers.to_string(), font, ui.visuals().text_color())
        .size()
        .x;
    let icons = worker_icon_count(workers);
    let icon_step = if workers > 3 { 7.0 } else { 14.0 };
    let icon_width = 12.0 + icons.saturating_sub(1) as f32 * icon_step;
    let status_width = numeric_width + icon_width + 4.0;
    let texture = icons::worker_texture(ui.ctx());
    super::header_with_status(
        ui,
        &entry.title,
        &super::condition_details(game, 1, entry),
        status_width,
        None,
        |_| {},
        |ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            let response = ui.label(icons::strong(workers.to_string()).size(12.0));
            response.widget_info(|| {
                egui::WidgetInfo::labeled(
                    egui::WidgetType::Label,
                    ui.is_enabled(),
                    format!("{workers} assigned {} workers", job.label()),
                )
            });
            let (rect, _) =
                ui.allocate_exact_size(egui::vec2(icon_width, 12.0), egui::Sense::hover());
            for index in 0..icons {
                let icon_rect = egui::Rect::from_min_size(
                    rect.left_top() + egui::vec2(index as f32 * icon_step, 0.0),
                    egui::vec2(12.0, 12.0),
                );
                egui::Image::new((texture.id(), egui::vec2(12.0, 12.0)))
                    .tint(if workers == 0 {
                        egui::Color32::WHITE.gamma_multiply(0.35)
                    } else {
                        egui::Color32::WHITE
                    })
                    .paint_at(ui, icon_rect);
            }
        },
    );
    ui.horizontal_wrapped(|ui| {
        let available = game.free_kittens().min(limit.saturating_sub(workers));
        let palette = crate::theme::palette(ui);
        for count in [1, 5] {
            let response = ui.add_enabled(
                game.job_unlocked(job) && available > 0,
                egui::Button::new(
                    egui::RichText::new(format!("+{count}")).color(palette.on_primary),
                )
                .fill(palette.primary)
                .stroke(egui::Stroke::new(1.0_f32, palette.primary)),
            );
            worker_button_edges(ui, &response, true);
            response.widget_info(|| {
                egui::WidgetInfo::labeled(
                    egui::WidgetType::Button,
                    response.enabled(),
                    format!("Assign up to {count} {} workers", job.label()),
                )
            });
            if response.clicked() {
                commands.push(Command::AssignWorkers { job, count });
            }
        }
        ui.add_space(24.0);
        for count in [1, 5] {
            let response = ui.add_enabled(workers > 0, egui::Button::new(format!("-{count}")));
            worker_button_edges(ui, &response, false);
            response.widget_info(|| {
                egui::WidgetInfo::labeled(
                    egui::WidgetType::Button,
                    response.enabled(),
                    format!("Unassign up to {count} {} workers", job.label()),
                )
            });
            if response.clicked() {
                commands.push(Command::UnassignWorkers { job, count });
            }
        }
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
                    format!(
                        "{} {} /s",
                        rate.resource.label(),
                        resource_number(rate.per_tick * f64::from(kitten_core::TICKS_PER_SECOND))
                    )
                })
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
}

fn worker_icon_count(workers: usize) -> usize {
    workers.clamp(1, 3)
}

fn worker_button_edges(ui: &egui::Ui, response: &egui::Response, primary: bool) {
    if response.has_focus() {
        ui.painter().rect_stroke(
            response.rect.expand(2.0),
            0,
            egui::Stroke::new(2.0_f32, crate::theme::palette(ui).warning),
            egui::StrokeKind::Outside,
        );
    }
    crate::theme::button_edges(ui, response, primary);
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
        &resource_number(game.amount(craft.resource())),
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
            ("", CraftAmount::All),
        ] {
            let quantity = game.craft_quantity(craft, amount);
            let label = if amount == CraftAmount::All {
                number(quantity)
            } else {
                label.to_owned()
            };
            add(
                ui,
                commands,
                &label,
                quantity > 0.0
                    && prices
                        .iter()
                        .all(|price| game.amount(price.resource) >= price.amount * quantity),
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
            ("", HuntAmount::All),
        ] {
            let label = if matches!(amount, HuntAmount::All) {
                number(game.hunt_squads(amount))
            } else {
                label.to_owned()
            };
            add(
                ui,
                commands,
                &label,
                game.hunt_squads(amount) >= 1.0,
                Action::Hunt(amount),
            );
        }
    });
    ui.label(format!(
        "{} {} / squad",
        Resource::Manpower.label(),
        resource_number(game.hunt_cost())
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
        assert!(matches!(
            click(&game, &hunt, &number(game.hunt_squads(HuntAmount::All))).as_slice(),
            [Command::Action(Action::Hunt(HuntAmount::All))]
        ));
        assert!(matches!(
            click(
                &game,
                &craft,
                &number(game.craft_quantity(Craft::Beam, CraftAmount::All))
            )
            .as_slice(),
            [Command::Action(Action::CraftBatch {
                craft: Craft::Beam,
                amount: CraftAmount::All
            })]
        ));
    }

    #[test]
    fn worker_buttons_use_partial_batches_and_disable_unavailable_directions() {
        let mut game = Game::default();
        game.village.unlocked_jobs.insert(Job::Farmer);
        for seed in 0..7 {
            game.village.add_kitten(seed).unwrap();
        }
        let entry = Entry {
            title: "Farmer".into(),
            details: String::new(),
            kind: CardKind::Job(Job::Farmer),
        };
        assert!(matches!(
            click(&game, &entry, "+5").as_slice(),
            [Command::AssignWorkers {
                job: Job::Farmer,
                count: 5
            }]
        ));
        assert!(click(&game, &entry, "-5").is_empty());
        for _ in 0..7 {
            game.execute(Action::Assign(Job::Farmer), &mut || 0.5)
                .unwrap();
        }
        assert!(click(&game, &entry, "+1").is_empty());
        assert!(click(&game, &entry, "+5").is_empty());
        assert!(matches!(
            click(&game, &entry, "-5").as_slice(),
            [Command::UnassignWorkers {
                job: Job::Farmer,
                count: 5
            }]
        ));
        game.execute(Action::Unassign(Job::Farmer), &mut || 0.5)
            .unwrap();
        assert!(matches!(
            click(&game, &entry, "+5").as_slice(),
            [Command::AssignWorkers {
                job: Job::Farmer,
                count: 5
            }]
        ));
    }

    #[test]
    fn worker_icons_are_bounded_and_use_the_bundled_kitten_image() {
        for count in [0, 1, 3, 5, 10_000] {
            assert_eq!(worker_icon_count(count), count.clamp(1, 3));
        }
        for count in [0, 1, 3, 7] {
            let ctx = egui::Context::default();
            icons::configure_fonts(&ctx);
            crate::theme::configure(&ctx, crate::theme::Theme::default());
            let mut game = Game::default();
            game.village.unlocked_jobs.insert(Job::Farmer);
            for seed in 0..count {
                game.village.add_kitten(seed).unwrap();
                game.execute(Action::Assign(Job::Farmer), &mut || 0.5)
                    .unwrap();
            }
            let output = ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(250.0, 400.0),
                    )),
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        let entry = Entry {
                            title: "Farmer".into(),
                            details: String::new(),
                            kind: CardKind::Job(Job::Farmer),
                        };
                        show(ui, &game, &entry, &mut Vec::new());
                    });
                },
            );
            let texture = icons::worker_texture(&ctx);
            assert!(texture.size()[0] > 0 && texture.size()[1] > 0);
            let images = output
                .shapes
                .iter()
                .filter_map(|shape| {
                    if let egui::Shape::Rect(rect) = &shape.shape
                        && rect.fill_texture_id() == texture.id()
                    {
                        Some(rect)
                    } else {
                        None
                    }
                })
                .collect::<Vec<_>>();
            assert_eq!(images.len(), worker_icon_count(count as usize));
            assert!(
                images
                    .iter()
                    .all(|image| image.rect.left() >= 8.0 && image.rect.right() <= 242.0)
            );
            assert!(images.iter().all(|image| if count == 0 {
                image.fill.a() < 255
            } else {
                image.fill.a() == 255
            }));
            assert!(output.shapes.iter().any(|shape| matches!(&shape.shape, egui::Shape::Text(text) if text.galley.text() == count.to_string())));
        }
    }
}
