use crate::{
    icons,
    layout::{ColumnMode, Preferences},
    model::{Page, ViewModel, number},
};
use eframe::egui::{self, Atom, Button, Color32, Id, RichText, ScrollArea};
use kitten_core::{
    Action, BuildAmount, Game, HousingTarget, Outcome, ResetMode, Resource, SaleAmount, Tech,
    content::{Achievement, Challenge, Purchase},
    save::{SaveStore, sidecar},
};
use std::{
    cell::Cell,
    collections::VecDeque,
    io,
    path::PathBuf,
    time::{Duration, Instant},
};
#[path = "cards.rs"]
mod cards;

#[path = "web_save.rs"]
mod web_save;

#[derive(Clone, Copy)]
enum Command {
    RenameLoadout(usize),
    ImportWeb,
    ExportWeb,
    Action(Action),
    Reset(ResetMode),
    Save,
    Quit,
}
#[derive(Clone, Copy)]
enum BurnStep {
    First,
    Verify,
    LeaveIronWill,
}
enum Confirmation {
    Action {
        action: Action,
        title: &'static str,
        text: String,
    },
    Burn(BurnStep),
    Reset(ResetMode),
    QueuedHousing(HousingTarget),
}

pub struct App {
    local_date: Option<kitten_core::eldermass::EldermassDate>,
    loadout_rename: Option<RenameLoadout>,
    web_transfer: Option<web_save::Transfer>,
    clock: Option<fn() -> io::Result<u64>>,
    pub game: Game,
    pub preferences: Preferences,
    store: SaveStore,
    preferences_path: PathBuf,
    next_tick: Instant,
    last_save: Instant,
    log: VecDeque<String>,
    error: Option<String>,
    confirmation: Option<Confirmation>,
    batch: u32,
    census_pages: [usize; 4],
    known_statistics: [Cell<kitten_core::flags::StatisticSet>; 2],
    closing: bool,
}
struct RenameLoadout {
    original: kitten_core::loadouts::LoadoutTitle,
    index: usize,
    title: String,
    error: Option<String>,
}
impl App {
    pub fn new(
        ctx: &egui::Context,
        store: SaveStore,
        game: Game,
        preferences: Preferences,
    ) -> Self {
        Self::new_with_clock(ctx, store, game, preferences, Some(crate::now_ms))
    }
    fn new_with_clock(
        ctx: &egui::Context,
        store: SaveStore,
        mut game: Game,
        mut preferences: Preferences,
        clock: Option<fn() -> io::Result<u64>>,
    ) -> Self {
        let mut error = None;
        let mut local_date = None;
        let mut seasonal_message = None;
        if let Some(clock) = clock {
            match clock() {
                Ok(now) => {
                    game.resume_saved_time(now);
                    match crate::local_date::at(now) {
                        Ok(date) => {
                            local_date = Some(date);
                            seasonal_message =
                                game.check_eldermass(date).map(|check| check.to_string());
                        }
                        Err(e) => error = Some(format!("Local calendar unavailable: {e}")),
                    }
                }
                Err(e) => error = Some(format!("Clock error: {e}. Progress remains open.")),
            }
        }
        ctx.set_theme(egui::Theme::Dark);
        icons::configure_fonts(ctx);
        preferences.normalize(&game);
        let preferences_path = sidecar(store.path(), ".eframe.json");
        let mut app = Self {
            local_date,
            loadout_rename: None,
            web_transfer: None,
            clock,
            game,
            preferences,
            store,
            preferences_path,
            next_tick: Instant::now() + Self::step(),
            last_save: Instant::now(),
            log: VecDeque::new(),
            error,
            confirmation: None,
            batch: 1,
            census_pages: [0; 4],
            known_statistics: [
                Cell::new(
                    kitten_core::statistics::Statistic::LIFETIME[..4]
                        .iter()
                        .copied()
                        .collect(),
                ),
                Cell::default(),
            ],
            closing: false,
        };
        app.message(format!("Save: {}", app.store.path().display()));
        if let Some(message) = seasonal_message {
            app.message(message);
        }
        app
    }
    fn step() -> Duration {
        Duration::from_secs_f64(1.0 / f64::from(kitten_core::TICKS_PER_SECOND))
    }
    fn message(&mut self, message: impl Into<String>) {
        self.log.push_back(message.into());
        while self.log.len() > 80 {
            self.log.pop_front();
        }
    }
    fn save_game(&mut self) -> io::Result<()> {
        match self.clock.map(|clock| clock()).transpose()? {
            Some(now) => self.store.save_at(&self.game, now)?,
            None => self.store.save(&self.game)?,
        }
        self.preferences.save(&self.preferences_path)?;
        self.last_save = Instant::now();
        Ok(())
    }
    fn execute_core_action(&mut self, action: Action) {
        let outcome = match self.clock.map(|clock| clock()).transpose() {
            Ok(Some(now)) => self.game.execute_at(action, now, &mut rand::random),
            Ok(None) => self.game.execute(action, &mut rand::random),
            Err(e) => {
                self.error = Some(format!("Clock error: {e}. Progress remains open."));
                return;
            }
        };
        match outcome {
            Ok(outcome) => self.apply_outcome(outcome),
            Err(error) => self.error = Some(error.to_string()),
        }
    }
    fn apply_outcome(&mut self, outcome: Outcome) {
        for message in outcome.messages {
            self.message(message);
        }
        if self.confirmation.is_none()
            && let Some(target) = outcome.housing_confirmation
        {
            self.confirmation = Some(Confirmation::QueuedHousing(target));
        }
    }
    fn request(&mut self, command: Command, ctx: &egui::Context) {
        if let Command::Action(action) = command
            && self
                .game
                .setting(kitten_core::settings::GameplaySetting::SkipConfirmations)
            && matches!(
                action,
                Action::Adore
                    | Action::ClearJobs
                    | Action::DeleteLoadout(_)
                    | Action::CrashBlackcoin
                    | Action::Purchase(Purchase::Policy(_))
                    | Action::SetStage { .. }
                    | Action::BuildBatch {
                        amount: BuildAmount::All,
                        ..
                    }
                    | Action::SellBatch {
                        amount: SaleAmount::All,
                        ..
                    }
                    | Action::BuildSpace {
                        amount: BuildAmount::All,
                        ..
                    }
                    | Action::SellSpace {
                        amount: SaleAmount::All,
                        ..
                    }
                    | Action::BuildTime {
                        amount: BuildAmount::All,
                        ..
                    }
                    | Action::BuyReligious {
                        amount: BuildAmount::All,
                        ..
                    }
                    | Action::SellReligious {
                        amount: SaleAmount::All,
                        ..
                    }
                    | Action::BuildEmbassy {
                        amount: BuildAmount::All,
                        ..
                    }
                    | Action::FixCryochambers(BuildAmount::All)
            )
        {
            self.execute_core_action(action);
            return;
        }
        match command {
            Command::RenameLoadout(index) => {
                if let Some(loadout) = self.game.village.loadouts.entries.get(index) {
                    self.loadout_rename = Some(RenameLoadout {
                        original: loadout.title.clone(),
                        index,
                        title: loadout.title.display_lossy(),
                        error: None,
                    });
                }
            }
            Command::ImportWeb => {
                self.web_transfer = Some(web_save::Transfer::Import(String::new()))
            }
            Command::ExportWeb => {
                match self.clock.map(|clock| clock()).transpose().and_then(|now| {
                    kitten_core::interop::export_web_save(&self.game, now.unwrap_or(0))
                        .map_err(io::Error::other)
                }) {
                    Ok(export) => self.web_transfer = Some(web_save::Transfer::Export(export)),
                    Err(error) => self.error = Some(format!("Export failed: {error}")),
                }
            }
            Command::Save => match self.save_game() {
                Ok(()) => {
                    self.error = None;
                    self.message("Saved.");
                }
                Err(e) => self.error = Some(format!("Save failed: {e}. Progress remains open.")),
            },
            Command::Quit => match self.save_game() {
                Ok(()) => {
                    self.closing = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
                Err(e) => {
                    self.error = Some(format!(
                        "Could not save before closing: {e}. Retry Save & quit."
                    ))
                }
            },
            Command::Reset(mode) => self.confirmation = Some(Confirmation::Reset(mode)),
            Command::Action(Action::ToggleChallenge(Challenge::IronWill)) => {
                self.confirmation = Some(Confirmation::Reset(ResetMode::IronWill))
            }
            Command::Action(Action::BurnParagon) if self.game.amount(Resource::Paragon) > 0.0 => {
                if self.game.amount(Resource::Paragon) <= 100.0 {
                    self.confirmation = Some(Confirmation::Action {
                        action: Action::BurnParagon,
                        title: "Burn paragon",
                        text: format!(
                            "Burn all {} Paragon? All points become Burned Paragon.",
                            number(self.game.amount(Resource::Paragon))
                        ),
                    });
                } else {
                    self.confirmation = Some(Confirmation::Burn(BurnStep::First));
                }
            }
            Command::Action(action) => {
                if let Action::Transcend = action
                    && let Err(e) = self.game.prepare_transcendence()
                {
                    self.error = Some(e.to_string());
                    return;
                }
                if let Some((title, text)) = confirmation_text(&self.game, action) {
                    self.confirmation = Some(Confirmation::Action {
                        action,
                        title,
                        text,
                    });
                } else {
                    self.execute_core_action(action);
                }
            }
        }
    }
    fn accept_confirmation(&mut self) {
        let Some(confirmation) = self.confirmation.take() else {
            return;
        };
        match confirmation {
            Confirmation::QueuedHousing(target) => self.execute_core_action(target.action()),
            Confirmation::Action { action, .. } => self.execute_core_action(action),
            Confirmation::Burn(BurnStep::First) => {
                self.confirmation = Some(Confirmation::Burn(BurnStep::Verify))
            }
            Confirmation::Burn(BurnStep::Verify)
                if self.game.iron_will
                    && !self
                        .game
                        .achievements
                        .stars
                        .contains(Achievement::SpaceOddity) =>
            {
                self.confirmation = Some(Confirmation::Burn(BurnStep::LeaveIronWill))
            }
            Confirmation::Burn(_) => self.execute_core_action(Action::BurnParagon),
            Confirmation::Reset(mode) => {
                match self.clock.map(|clock| clock()).transpose().and_then(|now| {
                    let replacement = match now {
                        Some(now) => self.game.prepare_reset_at(mode, now),
                        None => self.game.prepare_reset(mode),
                    }
                    .map_err(io::Error::other)?;
                    match now {
                        Some(now) => {
                            self.store
                                .save_replacement_at(&self.game, &replacement, now)?
                        }
                        None => self.store.save_replacement(&self.game, &replacement)?,
                    }
                    Ok(replacement)
                }) {
                    Ok(replacement) => {
                        self.replace_game(
                            replacement,
                            "A new run has begun. The previous run is in the backup.",
                        );
                    }
                    Err(e) => {
                        self.error = Some(format!("Reset failed: {e}. Current run remains open."))
                    }
                }
            }
        }
    }
    fn advance(&mut self) {
        for _ in 0..50 {
            if Instant::now() < self.next_tick {
                break;
            }
            let result = match self.clock.map(|clock| clock()).transpose() {
                Ok(Some(now)) => {
                    match crate::local_date::at(now) {
                        Ok(date) => self.local_date = Some(date),
                        Err(error) => {
                            self.local_date = None;
                            self.error = Some(format!("Local calendar unavailable: {error}"));
                        }
                    }
                    self.game.tick_at(now, &mut rand::random)
                }
                Ok(None) => self.game.tick(&mut rand::random),
                Err(e) => {
                    self.error = Some(format!("Clock error: {e}. Progress remains open."));
                    self.next_tick = Instant::now() + Self::step();
                    break;
                }
            };
            self.apply_outcome(result);
            self.next_tick += Self::step();
        }
        if self.last_save.elapsed() >= Duration::from_secs(60)
            && let Err(e) = self.save_game()
        {
            self.error = Some(format!("Autosave failed: {e}. Use Save to retry."));
            self.last_save = Instant::now();
        }
        self.preferences.normalize(&self.game);
    }
    fn top(&mut self, ctx: &egui::Context, commands: &mut Vec<Command>) {
        egui::TopBottomPanel::top("calendar").show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.strong(if self.game.research.researched.contains(Tech::Calendar) {
                    format!(
                        "Year {} · {} · Day {}",
                        self.game.calendar.year,
                        self.game.current_season().name(),
                        self.game.calendar.day.floor()
                    )
                } else {
                    format!("{} · Research Calendar", self.game.current_season().name())
                });
                ui.label(format!(
                    "Kittens {}/{} · Happiness {:.0}%",
                    self.game.village.kittens.len(),
                    self.game.housing(),
                    self.game.village.happiness * 100.0
                ));
                let pause = if self.game.paused { "Resume" } else { "Pawse" };
                if ui.button(pause).clicked() {
                    commands.push(Command::Action(Action::TogglePause));
                }
                if ui.button("Save").clicked() {
                    commands.push(Command::Save);
                }
                if ui.button("Reset").clicked() {
                    commands.push(Command::Reset(ResetMode::Normal));
                }
                if ui.button("Save & quit").clicked() {
                    commands.push(Command::Quit);
                }
                if self.game.undo.is_available() {
                    let response = ui
                        .button(format!("Undo ({}s)", self.game.undo.remaining_seconds()))
                        .on_hover_text(self.game.undo.description(&self.game).unwrap_or_default());
                    if response.clicked() {
                        commands.push(Command::Action(Action::Undo));
                    }
                }
                if self
                    .game
                    .village
                    .loadouts
                    .entries
                    .iter()
                    .any(|entry| entry.pinned)
                {
                    ui.menu_button("📌 Loadouts", |ui| {
                        for (index, loadout) in self
                            .game
                            .village
                            .loadouts
                            .entries
                            .iter()
                            .enumerate()
                            .filter(|(_, entry)| entry.pinned)
                        {
                            if ui.button(loadout.title.display_lossy()).clicked() {
                                commands.push(Command::Action(Action::ApplyLoadout(index)));
                                ui.close();
                            }
                        }
                    });
                }
                ui.separator();
                ui.label("Columns");
                egui::ComboBox::from_id_salt("column-count")
                    .selected_text(self.preferences.columns.label())
                    .show_ui(ui, |ui| {
                        for mode in ColumnMode::ALL {
                            ui.selectable_value(&mut self.preferences.columns, mode, mode.label());
                        }
                    });
                ui.label("Batch");
                ui.selectable_value(&mut self.batch, 1, "1");
                ui.selectable_value(&mut self.batch, 10, "10");
                if self.game.observe_remaining > 0 && ui.button("Observe").clicked() {
                    commands.push(Command::Action(Action::Observe));
                }
            });
        });
    }
    fn tabs(&mut self, ctx: &egui::Context) {
        egui::SidePanel::left("tabs")
            .exact_width(190.0)
            .resizable(false)
            .show(ctx, |ui| {
                ui.heading("Kittens Game");
                ui.small("alpha 1.6.1.2 · r3");
                ui.separator();
                ScrollArea::vertical().id_salt("tab-list").show(ui, |ui| {
                    for page in Page::ALL {
                        ui.push_id(page.name(), |ui| {
                            ui.horizontal(|ui| {
                                let pinned = self
                                    .preferences
                                    .pinned
                                    .iter()
                                    .position(|item| *item == Some(page));
                                let prefix = ui.add_sized(
                                    [44.0, 26.0],
                                    Button::new((
                                        if pinned.is_some() { "[📌]" } else { "[▽]" },
                                        Atom::grow(),
                                    )),
                                );
                                egui::Popup::menu(&prefix).show(|ui| {
                                    for column in 0..3 {
                                        if ui
                                            .button(format!(
                                                "{} column {}",
                                                if pinned.is_some() {
                                                    "Move to"
                                                } else {
                                                    "Pin to"
                                                },
                                                column + 2
                                            ))
                                            .clicked()
                                        {
                                            self.preferences.pin(page, column, &self.game);
                                            ui.close();
                                        }
                                    }
                                    if pinned.is_some() && ui.button("Unpin").clicked() {
                                        self.preferences.unpin(page);
                                        ui.close();
                                    }
                                });
                                let enabled = page.available(&self.game);
                                let mut name = RichText::new(page.name());
                                if pinned.is_some() {
                                    name =
                                        name.color(ui.visuals().widgets.inactive.fg_stroke.color);
                                }
                                let title = Button::new((name, Atom::grow()))
                                    .selected(self.preferences.main == Some(page))
                                    .frame_when_inactive(false)
                                    .sense(if pinned.is_some() {
                                        egui::Sense::hover()
                                    } else {
                                        egui::Sense::click()
                                    });
                                let response = ui
                                    .add_enabled_ui(enabled, |ui| {
                                        ui.add_sized([ui.available_width(), 26.0], title)
                                    })
                                    .inner;
                                if response.clicked() {
                                    self.preferences.select(page, &self.game);
                                }
                                response.on_hover_text(if let Some(column) = pinned {
                                    format!(
                                        "Pinned to column {}. Use the pin menu to move or unpin.",
                                        column + 2
                                    )
                                } else {
                                    prerequisite(page).to_owned()
                                });
                            })
                        });
                    }
                });
            });
    }
    fn resources(&self, ctx: &egui::Context) {
        egui::SidePanel::right("resources")
            .exact_width(230.0)
            .resizable(false)
            .show(ctx, |ui| {
                ui.heading("Resources");
                ui.separator();
                ScrollArea::vertical()
                    .id_salt("resource-list")
                    .show(ui, |ui| {
                        for resource in Resource::ALL {
                            let state = &self.game.resources[resource];
                            if resource != Resource::Catnip
                                && !state.unlocked
                                && state.amount == 0.0
                                && self.game.net_rate(resource) == 0.0
                            {
                                continue;
                            }
                            let emblem = icons::resource(resource);
                            ui.horizontal(|ui| {
                                icons::show(ui, emblem);
                                ui.label(
                                    RichText::new(resource.label()).color(emblem.color).strong(),
                                );
                            });
                            ui.label(format!(
                                "{} / {}",
                                number(state.amount),
                                state.capacity.map_or_else(|| "∞".to_owned(), number)
                            ));
                            let rate = self.game.net_rate(resource)
                                * f64::from(kitten_core::TICKS_PER_SECOND);
                            ui.colored_label(
                                if rate < 0.0 {
                                    Color32::LIGHT_RED
                                } else {
                                    Color32::LIGHT_GREEN
                                },
                                format!("{rate:+.3} / s"),
                            );
                            ui.add_space(6.0);
                        }
                    });
            });
    }
    fn bottom(&self, ctx: &egui::Context) {
        egui::TopBottomPanel::bottom("event-log")
            .default_height(92.0)
            .resizable(true)
            .show(ctx, |ui| {
                if let Some(error) = &self.error {
                    ui.colored_label(Color32::LIGHT_RED, error);
                }
                ScrollArea::vertical()
                    .id_salt("events")
                    .stick_to_bottom(true)
                    .show(ui, |ui| {
                        for line in &self.log {
                            ui.label(line);
                        }
                    });
            });
    }
    fn center(&mut self, ctx: &egui::Context, commands: &mut Vec<Command>) {
        egui::CentralPanel::default().show(ctx, |ui| {
            let count = self.preferences.columns.visible(ui.available_width());
            ui.columns(count, |columns| {
                for (index, ui) in columns.iter_mut().enumerate() {
                    ui.push_id(index, |ui| {
                        let Some(page) = self.preferences.page(index) else {
                            ui.heading(format!("Column {}", index + 1));
                            ui.weak(if index == 0 {
                                "Select an unpinned tab."
                            } else {
                                "Choose a tab's [▽] menu to pin it here."
                            });
                            return;
                        };
                        ui.heading(page.name());
                        if !page.available(&self.game) {
                            ui.weak(prerequisite(page));
                            return;
                        }
                        if page == Page::Space {
                            ui.label(crate::space::header(&self.game));
                        }
                        if page == Page::Time {
                            ui.label(crate::time::header(&self.game));
                        }
                        if page == Page::Settings {
                            ui.horizontal(|ui| {
                                if ui.button("Import web save").clicked() {
                                    commands.push(Command::ImportWeb);
                                }
                                if ui.button("Export web save").clicked() {
                                    commands.push(Command::ExportWeb);
                                }
                            });
                        }
                        if page == Page::Census {
                            let last = self.game.village.kittens.len().saturating_sub(1) / 10;
                            ui.horizontal(|ui| {
                                if ui
                                    .add_enabled(
                                        self.census_pages[index] > 0,
                                        Button::new("Previous"),
                                    )
                                    .clicked()
                                {
                                    self.census_pages[index] =
                                        self.census_pages[index].saturating_sub(1);
                                }
                                ui.label(format!(
                                    "Page {}",
                                    self.census_pages[index].min(last) + 1
                                ));
                                if ui
                                    .add_enabled(
                                        self.census_pages[index] < last,
                                        Button::new("Next"),
                                    )
                                    .clicked()
                                {
                                    self.census_pages[index] += 1;
                                }
                            });
                        }
                        if page == Page::Challenges {
                            let pending = self
                                .game
                                .items
                                .challenges
                                .iter()
                                .filter(|state| state.pending)
                                .count();
                            if ui
                                .add_enabled(
                                    pending > 0,
                                    Button::new(format!("Start {pending} selected challenges")),
                                )
                                .clicked()
                            {
                                commands.push(Command::Reset(ResetMode::Challenges));
                            }
                        }
                        ui.add(
                            egui::TextEdit::singleline(&mut self.preferences.filters[index])
                                .hint_text("Filter this column")
                                .desired_width(f32::INFINITY)
                                .char_limit(256),
                        );
                        let rows = ViewModel {
                            local_date: self.local_date,
                            game: &self.game,
                            batch: self.batch,
                            census_page: self.census_pages[index],
                            known_statistics: &self.known_statistics,
                        }
                        .entries(page);
                        let filter = self.preferences.filters[index].to_lowercase();
                        ScrollArea::vertical()
                            .id_salt(("content", index, page.name()))
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                for (row_index, entry) in rows.into_iter().enumerate() {
                                    if !filter.is_empty()
                                        && !entry.title.to_lowercase().contains(&filter)
                                    {
                                        continue;
                                    }
                                    ui.push_id(cards::id(&entry, row_index), |ui| {
                                        egui::Frame::group(ui.style()).show(ui, |ui| {
                                            ui.set_min_width(ui.available_width());
                                            cards::show(
                                                ui, &self.game, self.batch, &entry, commands,
                                            );
                                        });
                                    });
                                }
                            });
                    });
                }
            });
        });
    }
    fn loadout_dialog(&mut self, ctx: &egui::Context) {
        let Some(rename) = self.loadout_rename.as_mut() else {
            return;
        };
        let mut accept = false;
        let mut cancel = false;
        let modal = egui::Modal::new(Id::new("rename-loadout")).show(ctx, |ui| {
            ui.heading("Rename loadout");
            ui.add(
                egui::TextEdit::singleline(&mut rename.title)
                    .desired_width(380.0)
                    .char_limit(4096),
            );
            if let Some(error) = &rename.error {
                ui.colored_label(Color32::LIGHT_RED, error);
            }
            ui.horizontal(|ui| {
                accept = ui.button("Save name").clicked();
                cancel = ui.button("Cancel").clicked();
            });
        });
        if cancel || modal.should_close() {
            self.loadout_rename = None;
        } else if accept {
            self.rename_loadout();
        }
    }
    fn rename_loadout(&mut self) {
        let Some(rename) = self.loadout_rename.as_mut() else {
            return;
        };
        match if rename.title == rename.original.display_lossy() {
            self.game
                .rename_loadout_title(rename.index, &rename.original)
        } else {
            self.game.rename_loadout(rename.index, &rename.title)
        } {
            Ok(message) => {
                self.loadout_rename = None;
                if let Some(message) = message {
                    self.message(message);
                }
            }
            Err(error) => rename.error = Some(error.to_string()),
        }
    }
    fn dialog(&mut self, ctx: &egui::Context) {
        let Some(confirmation) = &self.confirmation else {
            return;
        };
        let (title, text) = match confirmation {
            Confirmation::QueuedHousing(target) => (
                "Leave Iron Will",
                format!(
                    "Build one {} from the queue and leave Iron Will? The queue entry remains for its next attempt.",
                    target.label(&self.game)
                ),
            ),
            Confirmation::Action { title, text, .. } => (*title, text.clone()),
            Confirmation::Reset(mode) => crate::challenges::reset_confirmation(&self.game, *mode),
            Confirmation::Burn(step) => (
                "Burn paragon",
                match step {
                    BurnStep::First => format!(
                        "Burn all {} Paragon? All points become Burned Paragon.",
                        number(self.game.amount(Resource::Paragon))
                    ),
                    BurnStep::Verify => format!(
                        "Confirm burning all {} Paragon?",
                        number(self.game.amount(Resource::Paragon))
                    ),
                    BurnStep::LeaveIronWill => "Confirm this burn and leave Iron Will?".to_owned(),
                },
            ),
        };
        let mut accept = false;
        let mut cancel = false;
        let mut pause = false;
        let modal = egui::Modal::new(Id::new("confirmation")).show(ctx, |ui| {
            ui.set_max_width(520.0);
            ui.heading(title);
            ScrollArea::vertical().max_height(400.0).show(ui, |ui| {
                ui.label(text);
            });
            ui.separator();
            ui.horizontal(|ui| {
                accept = ui.button("Confirm").clicked();
                cancel = ui.button("Cancel").clicked();
                pause = ui
                    .button(if self.game.paused { "Resume" } else { "Pawse" })
                    .clicked();
            });
        });
        if accept {
            self.accept_confirmation();
        } else if cancel || modal.should_close() {
            self.confirmation = None;
        }
        if pause {
            self.execute_core_action(Action::TogglePause);
        }
    }
}
impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.render(ctx);
    }
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        if !self.closing
            && let Err(error) = self.save_game()
        {
            eprintln!("Could not save while closing: {error}");
        }
    }
}
impl App {
    fn render(&mut self, ctx: &egui::Context) {
        if self.closing {
            return;
        }
        if !self.closing && ctx.input(|input| input.viewport().close_requested()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.request(Command::Quit, ctx);
            if self.closing {
                return;
            }
        }
        self.advance();
        if ctx.input(|input| input.pointer.primary_clicked()) {
            self.game.statistics.record_click();
        }
        let mut commands = Vec::new();
        if ctx.input_mut(|input| input.consume_key(egui::Modifiers::COMMAND, egui::Key::S)) {
            commands.push(Command::Save);
        }
        self.top(ctx, &mut commands);
        self.bottom(ctx);
        self.tabs(ctx);
        self.resources(ctx);
        self.center(ctx, &mut commands);
        for command in commands {
            self.request(command, ctx);
            if self.closing {
                return;
            }
        }
        self.dialog(ctx);
        self.web_dialog(ctx);
        self.loadout_dialog(ctx);
        ctx.request_repaint_after(
            self.next_tick
                .saturating_duration_since(Instant::now())
                .min(Duration::from_millis(100)),
        );
    }
}

fn information(ui: &mut egui::Ui, details: &str) -> egui::Response {
    let response = ui.add(Button::new("ⓘ").frame(false));
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), "Information")
    });
    egui::Popup::from_toggle_button_response(&response)
        .kind(egui::PopupKind::Tooltip)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .width(360.0)
        .show(|ui| {
            ui.set_max_width(360.0);
            ScrollArea::vertical()
                .max_height(ui.ctx().content_rect().height() * 0.6)
                .show(ui, |ui| {
                    ui.label(details);
                });
        });
    response
}

fn prerequisite(page: Page) -> &'static str {
    match page {
        Page::Bonfire => "Gather catnip and build your village.",
        Page::Village => "Build housing or unlock kittens or zebras.",
        Page::Science => "Build a Library.",
        Page::Workshop => "Build a Workshop.",
        Page::Census => "Research Civil Service and establish a village.",
        Page::Policies => "Build a Library.",
        Page::Queue => "Build queue. Items unlock with their original prerequisites.",
        Page::Trade => "Discover a trade partner.",
        Page::Religion => "Acquire faith or begin Atheism with a Ziggurat.",
        Page::Metaphysics => {
            "Research Metaphysics and acquire Paragon, or retain a purchased Perk."
        }
        Page::Stats => "Research Mathematics or gain Karma.",
        Page::Achievements => "Earn an achievement.",
        Page::Challenges => "Research the Adjustment Bureau Perk.",
        Page::Space => "Research Rocketry.",
        Page::Time => "Research Calendar or retain a used Cryochamber.",
        Page::Settings => "Gameplay settings.",
        Page::Loadouts => "Research the Engeneering perk and open the village jobs panel.",
    }
}
fn confirmation_text(game: &Game, action: Action) -> Option<(&'static str, String)> {
    match action {
        Action::RedeemGift(_) => Some(("Unwrap gift", "Open this Eldermass present?".to_owned())),
        Action::ClearJobs => Some((
            "Clear all jobs",
            "Unassign all kittens and engineer specializations?".to_owned(),
        )),
        Action::DeleteLoadout(index) => Some((
            "Delete loadout",
            format!(
                "Delete {}?",
                game.village
                    .loadouts
                    .entries
                    .get(index)
                    .map(|entry| entry.title.display_lossy())
                    .unwrap_or_else(|| "this loadout".to_owned())
            ),
        )),
        Action::DeleteAllLoadouts => Some((
            "Delete all loadouts",
            "Delete all saved loadouts and default templates?".to_owned(),
        )),
        Action::CrashBlackcoin => {
            Some(("Crash Blackcoin", crate::market::crash_confirmation(game)))
        }
        Action::BuildSpace {
            building,
            amount: BuildAmount::All,
        } => Some((
            "Build all space buildings",
            format!(
                "Build all affordable {}?{}",
                building.label(),
                if game.requires_space_housing_confirmation(building) {
                    " This ends Iron Will."
                } else {
                    ""
                }
            ),
        )),
        Action::BuildSpace { building, .. }
            if game.requires_space_housing_confirmation(building) =>
        {
            Some((
                "Leave Iron Will",
                format!(
                    "Build {} and leave Iron Will for this run?",
                    building.label()
                ),
            ))
        }
        Action::SellSpace {
            building,
            amount: SaleAmount::All,
        } => Some((
            "Sell all space buildings",
            format!(
                "Sell all {} {} for 50% refunds?",
                game.item_count(building),
                building.label()
            ),
        )),
        Action::BuildTime {
            upgrade,
            amount: BuildAmount::All,
        } => Some((
            "Build all time upgrades",
            format!(
                "Build all affordable {}?{}",
                upgrade.label(),
                if game.requires_time_housing_confirmation(upgrade) {
                    " This ends Iron Will."
                } else {
                    ""
                }
            ),
        )),
        Action::BuildTime { upgrade, .. } if game.requires_time_housing_confirmation(upgrade) => {
            Some((
                "Leave Iron Will",
                format!(
                    "Build {} and leave Iron Will for this run?",
                    upgrade.label()
                ),
            ))
        }
        Action::FixCryochambers(BuildAmount::All) => Some((
            "Fix all cryochambers",
            format!(
                "Fix all affordable used Cryochambers? Cost per chamber: {}",
                crate::model::prices_text(&game.fix_cryochamber_prices())
            ),
        )),
        Action::Adore => Some((
            "Adore the galaxy",
            format!(
                "Convert {} Worship to {} Epiphany?",
                number(game.religion.worship),
                number(game.adore_gain(1.01))
            ),
        )),
        Action::Transcend => Some((
            "Transcend",
            format!(
                "Transcend from tier {} to {} for {} Epiphany?",
                game.religion.transcendence_tier,
                u64::from(game.religion.transcendence_tier) + 1,
                number(game.transcendence_price())
            ),
        )),
        Action::DisableHolyGenocide => Some((
            "Holy Genocide",
            "Disable Holy Genocide for this run?".to_owned(),
        )),
        Action::Purchase(Purchase::Policy(policy))
            if game.policy_purchase_check(policy).is_ok() =>
        {
            Some((
                "Adopt policy",
                format!(
                    "Adopt {}?\n{}\nThis choice is permanent for this run.\nCost: {}\nBlocks: {}",
                    policy.label(),
                    policy.definition().description,
                    crate::model::prices_text(&game.policy_prices(policy)),
                    policy
                        .definition()
                        .blocks
                        .iter()
                        .map(|id| id.label())
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
            ))
        }
        Action::Build(building)
        | Action::BuildBatch {
            building,
            amount: BuildAmount::Count(_),
        } if game.building_purchase_check(building).is_ok()
            && game.requires_housing_confirmation(building) =>
        {
            Some((
                "Leave Iron Will",
                format!(
                    "Build {} and leave Iron Will for this run?",
                    game.building_label(building)
                ),
            ))
        }
        Action::SetStage { building, stage }
            if game.stage_change_check(building, stage).is_ok() =>
        {
            Some((
                "Change building stage",
                format!(
                    "Change {} to {}? All {} current buildings are sold with 50% refunds. The new stage starts with zero buildings.",
                    game.building_label(building),
                    building.definition().stage(stage.index()).label,
                    game.count(building)
                ),
            ))
        }
        Action::BuildBatch {
            building,
            amount: BuildAmount::All,
        } => Some((
            "Build all",
            format!(
                "Build all affordable {} (up to 10,000)?{}",
                game.building_label(building),
                if game.requires_housing_confirmation(building) {
                    " This ends Iron Will."
                } else {
                    ""
                }
            ),
        )),
        Action::SellBatch {
            building,
            amount: SaleAmount::All,
        } => Some((
            "Sell all",
            format!(
                "Sell all {} {} for 50% refunds?",
                game.count(building),
                game.building_label(building)
            ),
        )),
        Action::BuyReligious {
            upgrade,
            amount: BuildAmount::All,
        } => Some((
            "Buy all",
            format!("Buy all affordable {} (up to 10,000)?", upgrade.label()),
        )),
        Action::SellReligious {
            upgrade,
            amount: SaleAmount::All,
        } => Some((
            "Sell all",
            format!(
                "Sell {} levels of {} for 50% refunds? The final level is retained.",
                game.item_count(upgrade).saturating_sub(1),
                upgrade.label()
            ),
        )),
        Action::BuildEmbassy {
            nation,
            amount: BuildAmount::All,
        } => Some((
            "Build all embassies",
            format!("Build all affordable {} embassies?", nation.race().label()),
        )),
        Action::CraftBatch { craft, amount }
            if game.requires_craft_confirmation(craft, amount)
                && game.craft_quantity(craft, amount) > 0.0 =>
        {
            Some((
                "Refine all catnip",
                "Refine all catnip? Food supplies may not last through winter.".to_owned(),
            ))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kitten_core::{
        Building,
        content::{Perk, Race, Tab},
        queue::{QueueAmount, QueueTarget},
    };

    fn app(ctx: &egui::Context, path: &std::path::Path) -> App {
        App::new_with_clock(
            ctx,
            SaveStore::open(path).unwrap(),
            Game::default(),
            Preferences::default(),
            None,
        )
    }
    #[test]
    fn information_opens_on_click_and_closes_without_expanding_the_row() {
        fn draw(ctx: &egui::Context, events: Vec<egui::Event>) -> egui::Response {
            let mut response = None;
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(800.0, 600.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        response = Some(information(ui, "Cost: 100 catnip\nGather in the forest."));
                    });
                },
            );
            response.unwrap()
        }
        fn click(pos: egui::Pos2) -> Vec<egui::Event> {
            let mut events = vec![egui::Event::PointerMoved(pos)];
            for pressed in [true, false] {
                events.push(egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                });
            }
            events
        }
        let ctx = egui::Context::default();
        let response = draw(&ctx, Vec::new());
        let rect = response.rect;
        let id = egui::Popup::default_response_id(&response);
        let pos = rect.center();
        draw(&ctx, vec![egui::Event::PointerMoved(pos)]);
        assert!(!egui::Popup::is_id_open(&ctx, id));
        draw(&ctx, click(pos));
        assert!(egui::Popup::is_id_open(&ctx, id));
        assert_eq!(draw(&ctx, Vec::new()).rect, rect);
        draw(&ctx, click(pos));
        assert!(!egui::Popup::is_id_open(&ctx, id));
        draw(&ctx, click(pos));
        assert!(egui::Popup::is_id_open(&ctx, id));
        draw(&ctx, Vec::new());
        draw(&ctx, click(egui::pos2(700.0, 500.0)));
        assert!(!egui::Popup::is_id_open(&ctx, id));
        draw(&ctx, Vec::new());
        draw(&ctx, click(pos));
        assert!(egui::Popup::is_id_open(&ctx, id));
        draw(
            &ctx,
            vec![egui::Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
        );
        assert!(!egui::Popup::is_id_open(&ctx, id));
    }
    #[test]
    fn bonfire_active_controls_render_and_execute_without_batch_remapping() {
        use kitten_core::ActivationChange as C;
        let directory = tempfile::tempdir().unwrap();
        let ctx = egui::Context::default();
        let mut app = app(&ctx, &directory.path().join("game.json"));
        app.batch = 10;
        let building = Building::Smelter;
        app.game.buildings[building].unlocked = true;
        app.game.buildings[building].count = 60;
        app.game.buildings[building].active = 10;
        frame(&ctx, &mut app, 1600.0, Vec::new());
        for (change, expected) in [
            (C::Increase(1), 11),
            (C::Increase(25), 36),
            (C::Decrease(1), 35),
            (C::Decrease(25), 10),
            (C::EnableAll, 60),
            (C::DisableAll, 0),
        ] {
            app.request(
                Command::Action(Action::ChangeBuildingActive { building, change }),
                &ctx,
            );
            assert_eq!(app.game.active(building), expected);
        }
        app.game.buildings[building].count = 0;
        app.request(
            Command::Action(Action::ChangeBuildingActive {
                building,
                change: C::Increase(1),
            }),
            &ctx,
        );
        assert!(app.error.is_none(), "{:?}", app.error);
        assert_eq!(app.game.active(building), 0);
        let building = Building::Steamworks;
        app.game.buildings[building].unlocked = true;
        app.game.buildings[building].count = 1;
        app.game.buildings[building].active = 1;
        frame(&ctx, &mut app, 1600.0, Vec::new());
        assert!(!app.game.building_togglable(building));
        assert!(app.game.building_on_off_togglable(building));
        app.request(Command::Action(Action::Toggle(building)), &ctx);
        assert_eq!(app.game.active(building), 0);
    }
    #[test]
    fn seasonal_startup_checks_once_and_unwrap_keeps_its_confirmation() {
        use chrono::TimeZone;
        use kitten_core::eldermass::EldermassDate as Date;
        fn holiday_clock() -> io::Result<u64> {
            Ok(chrono::Utc
                .with_ymd_and_hms(2026, 12, 20, 12, 0, 0)
                .single()
                .unwrap()
                .timestamp_millis() as u64)
        }
        let directory = tempfile::tempdir().unwrap();
        let ctx = egui::Context::default();
        let mut app = App::new_with_clock(
            &ctx,
            SaveStore::open(&directory.path().join("game.json")).unwrap(),
            Game::default(),
            Preferences::default(),
            Some(holiday_clock),
        );
        assert_eq!(app.game.amount(Resource::ElderBox), 1.0);
        assert!(!app.game.resources[Resource::ElderBox].unlocked);
        app.game.resources[Resource::ElderBox].amount = 0.0;
        app.request(Command::Reset(ResetMode::Normal), &ctx);
        app.accept_confirmation();
        assert_eq!(app.game.amount(Resource::ElderBox), 0.0);
        let text = kitten_core::interop::export_web_save(&Game::default(), 1000)
            .unwrap()
            .data;
        app.preview_web_import(&text);
        app.commit_web_import();
        assert_eq!(app.game.amount(Resource::ElderBox), 0.0);
        app.clock = None;
        app.local_date = Some(Date::new(1, 1).unwrap());
        app.game.resources[Resource::Zebras].unlocked = true;
        app.game.resources[Resource::Zebras].amount = 1.0;
        app.game.resources[Resource::ElderBox].amount = 1.0;
        app.game.settings.skip_confirmations = true;
        let date = app.local_date.unwrap();
        app.request(Command::Action(Action::RedeemGift(date)), &ctx);
        assert!(app.confirmation.is_some());
        app.confirmation = None;
        assert_eq!(app.game.amount(Resource::ElderBox), 1.0);
        app.request(Command::Action(Action::RedeemGift(date)), &ctx);
        app.accept_confirmation();
        assert_eq!(app.game.amount(Resource::ElderBox), 0.0);
        assert_eq!(app.game.amount(Resource::WrappingPaper), 1.0);
    }
    #[test]
    fn loadouts_apply_update_rename_pin_and_protect_deletion() {
        use kitten_core::{Job, Kitten, KittenId, settings::GameplaySetting};
        let directory = tempfile::tempdir().unwrap();
        let ctx = egui::Context::default();
        let mut app = app(&ctx, &directory.path().join("game.json"));
        app.game.iron_will = false;
        app.game.paused = true;
        app.game.resources[Resource::Kittens].unlocked = true;
        app.game.items.perks.researched.insert(Perk::Engeneering);
        app.game.village.unlocked_jobs.insert(Job::Woodcutter);
        app.game.village.kittens = (0..3)
            .map(|id| {
                let mut kitten = Kitten::from_seed(KittenId(id), id as u32);
                kitten.job = Some(Job::Woodcutter);
                kitten
            })
            .collect();
        app.game.village.next_kitten_id = 3;
        app.request(Command::Action(Action::CreateLoadout), &ctx);
        assert_eq!(app.game.village.loadouts.entries.len(), 1);
        app.preferences.main = Some(Page::Loadouts);
        frame(&ctx, &mut app, 1500.0, Vec::new());
        app.game.village.loadouts.entries[0].title =
            kitten_core::loadouts::LoadoutTitle::from_units(vec![0xd800; 30]);
        app.request(Command::RenameLoadout(0), &ctx);
        app.rename_loadout();
        assert_eq!(
            app.game.village.loadouts.entries[0].title.units(),
            &[0xd800; 25]
        );
        app.request(Command::RenameLoadout(0), &ctx);
        app.loadout_rename.as_mut().unwrap().title = "Wood team".into();
        app.rename_loadout();
        assert_eq!(
            app.game.village.loadouts.entries[0].title.display_lossy(),
            "Wood team"
        );
        app.request(Command::Action(Action::PinLoadout(0)), &ctx);
        app.game.village.kittens[0].job = None;
        app.request(Command::Action(Action::UpdateLoadout(0)), &ctx);
        app.game.resources[Resource::Wood].rate = 123.0;
        app.request(Command::Action(Action::ClearJobs), &ctx);
        assert!(app.confirmation.is_some());
        app.confirmation = None;
        assert_eq!(app.game.free_kittens(), 1);
        app.request(Command::Action(Action::ClearJobs), &ctx);
        app.accept_confirmation();
        assert_eq!(app.game.free_kittens(), 3);
        assert_eq!(app.game.resources[Resource::Wood].rate, 123.0);
        app.save_game().unwrap();
        assert_eq!(
            app.store.load().unwrap().village.loadouts,
            app.game.village.loadouts
        );
        app.game.items.perks.researched.remove(Perk::Engeneering);
        assert!(!Page::Loadouts.available(&app.game));
        frame(&ctx, &mut app, 1200.0, Vec::new());
        app.request(Command::Action(Action::ApplyLoadout(0)), &ctx);
        assert_eq!(app.game.free_kittens(), 0);
        app.game.items.perks.researched.insert(Perk::Engeneering);
        app.request(Command::Action(Action::DeleteLoadout(0)), &ctx);
        assert!(app.confirmation.is_some());
        app.confirmation = None;
        assert_eq!(app.game.village.loadouts.entries.len(), 1);
        app.request(
            Command::Action(Action::SetSetting {
                setting: GameplaySetting::SkipConfirmations,
                enabled: true,
            }),
            &ctx,
        );
        app.request(Command::Action(Action::DeleteLoadout(0)), &ctx);
        assert!(app.game.village.loadouts.entries.is_empty());
        app.request(Command::Action(Action::CreateLoadout), &ctx);
        app.request(Command::Action(Action::DeleteAllLoadouts), &ctx);
        assert!(app.confirmation.is_some());
        app.accept_confirmation();
        assert!(app.game.village.loadouts.entries.is_empty());
    }
    #[test]
    fn web_import_preview_cancel_failure_and_commit_preserve_the_right_run() {
        use kitten_core::interop::export_web_save;
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("game.json");
        let ctx = egui::Context::default();
        let mut app = app(&ctx, &path);
        app.game.resources[Resource::Catnip].amount = 42.0;
        app.game.paused = true;
        app.store.save(&app.game).unwrap();
        let original = std::fs::read(&path).unwrap();
        let before = app.game.clone();
        let mut imported = Game::default();
        imported.research.researched.insert(Tech::Calendar);
        imported.calendar.year = 12;
        let text = export_web_save(&imported, 1000).unwrap().data;
        app.clock = Some(|| Ok(61_000));
        app.preview_web_import(&text);
        assert!(app.error.is_none(), "{:?}", app.error);
        let Some(web_save::Transfer::Preview(preview)) = &app.web_transfer else {
            panic!("missing preview")
        };
        assert_eq!(preview.import.game.calendar.year, 12);
        assert_eq!(preview.import.game.amount(Resource::TemporalFlux), 5.0);
        frame(&ctx, &mut app, 1200.0, Vec::new());
        assert_eq!(app.game, before);
        app.web_transfer = None;
        assert_eq!(std::fs::read(&path).unwrap(), original);
        app.preview_web_import("invalid export");
        assert!(
            app.error
                .as_ref()
                .unwrap()
                .contains("Import preview failed")
        );
        assert_eq!(app.game, before);
        app.preview_web_import(&text);
        std::fs::write(&path, b"broken current save").unwrap();
        let backup = sidecar(&path, ".bak");
        std::fs::write(&backup, b"previous backup").unwrap();
        app.commit_web_import();
        assert_eq!(app.game, before);
        assert!(matches!(
            app.web_transfer,
            Some(web_save::Transfer::Preview(_))
        ));
        assert_eq!(std::fs::read(&path).unwrap(), b"broken current save");
        assert_eq!(std::fs::read(&backup).unwrap(), b"previous backup");
        std::fs::write(&path, original).unwrap();
        app.clock = Some(|| Ok(121_000));
        app.commit_web_import();
        assert!(app.error.is_none(), "{:?}", app.error);
        assert!(app.web_transfer.is_none());
        assert_eq!(app.game.calendar.year, 12);
        assert_eq!(app.game.amount(Resource::TemporalFlux), 10.0);
        assert_eq!(app.store.load().unwrap().calendar.year, 12);
        assert_eq!(
            kitten_core::save::decode(&std::fs::read(backup).unwrap())
                .unwrap()
                .amount(Resource::Catnip),
            42.0
        );
        app.request(Command::ExportWeb, &ctx);
        let Some(web_save::Transfer::Export(export)) = &app.web_transfer else {
            panic!("missing export")
        };
        assert!(!export.data.is_empty());
        let saved = std::fs::read(&path).unwrap();
        frame(&ctx, &mut app, 1200.0, Vec::new());
        assert_eq!(std::fs::read(path).unwrap(), saved);
    }
    #[test]
    fn startup_credits_saved_time_once_and_timestamped_save_preserves_live_automation() {
        use kitten_core::content::ChronoforgeUpgrade as C;
        let directory = tempfile::tempdir().unwrap();
        let ctx = egui::Context::default();
        let mut game = Game::default();
        game.research.researched.insert(Tech::Calendar);
        game.time.last_update_ms = Some(0);
        game.paused = true;
        let mut app = App::new_with_clock(
            &ctx,
            SaveStore::open(&directory.path().join("clock.json")).unwrap(),
            game,
            Preferences::default(),
            Some(|| Ok(60_000)),
        );
        assert_eq!(app.game.amount(Resource::TemporalFlux), 5.0);
        assert_eq!(app.game.time.pause_started_ms, Some(60_000));
        frame(&ctx, &mut app, 1200.0, Vec::new());
        frame(&ctx, &mut app, 1200.0, Vec::new());
        assert_eq!(app.game.amount(Resource::TemporalFlux), 5.0);
        app.game.items.chronoforge[C::BlastFurnace as usize].automation = Some(true);
        app.save_game().unwrap();
        let saved = app.store.load().unwrap();
        assert_eq!(saved.time.last_update_ms, Some(60_000));
        assert_eq!(
            saved.items.chronoforge[C::BlastFurnace as usize].automation,
            Some(false)
        );
        assert_eq!(
            app.game.items.chronoforge[C::BlastFurnace as usize].automation,
            Some(true)
        );
    }
    #[test]
    fn clock_failure_preserves_progress_and_keeps_the_window_open() {
        let directory = tempfile::tempdir().unwrap();
        let ctx = egui::Context::default();
        let mut app = app(&ctx, &directory.path().join("game.json"));
        app.clock = Some(|| Err(io::Error::other("clock unavailable")));
        let before = app.game.clone();
        app.request(Command::Action(Action::Gather), &ctx);
        assert_eq!(app.game, before);
        assert!(app.error.as_ref().unwrap().contains("Clock error"));
        app.request(Command::Quit, &ctx);
        assert!(!app.closing);
        assert!(!app.store.path().exists());
    }
    #[test]
    fn undo_settings_and_blackcoin_actions_use_native_transitions() {
        use kitten_core::{
            content::Upgrade, market::BlackcoinPriceMode, settings::GameplaySetting as S,
        };
        let directory = tempfile::tempdir().unwrap();
        let ctx = egui::Context::default();
        let mut app = app(&ctx, &directory.path().join("game.json"));
        app.game.resources[Resource::Catnip].amount = 100.0;
        app.request(Command::Action(Action::Refine), &ctx);
        assert!(app.game.undo.is_available());
        frame(&ctx, &mut app, 1200.0, Vec::new());
        app.request(Command::Action(Action::Undo), &ctx);
        assert_eq!(app.game.amount(Resource::Catnip), 100.0);
        app.request(
            Command::Action(Action::SetSetting {
                setting: S::RedshiftGflops,
                enabled: true,
            }),
            &ctx,
        );
        assert!(app.game.setting(S::RedshiftGflops));
        assert!(!app.game.setting(S::Redshift));
        app.game.research.researched.insert(Tech::Blackchain);
        app.game.research.researched.insert(Tech::Antimatter);
        app.game
            .items
            .upgrades
            .researched
            .insert(Upgrade::InvisibleBlackHand);
        app.game.market.mode = BlackcoinPriceMode::Simulated;
        app.game.calendar.crypto_price = 600.0;
        app.game.resources[Resource::Relic].amount = 1200.0;
        app.game.resources[Resource::TimeCrystal].amount = 10_000.0;
        app.request(Command::Action(Action::BuyBlackcoin), &ctx);
        assert_eq!(app.game.amount(Resource::Blackcoin), 2.0);
        app.request(
            Command::Action(Action::SetBlackcoinMode(BlackcoinPriceMode::Quoted)),
            &ctx,
        );
        assert_eq!(app.game.amount(Resource::Blackcoin), 0.0);
        assert_eq!(app.game.amount(Resource::Relic), 1200.0);
        app.request(Command::Action(Action::CrashBlackcoin), &ctx);
        assert!(app.confirmation.is_some());
        app.confirmation = None;
        assert_eq!(app.game.amount(Resource::TimeCrystal), 10_000.0);
        app.request(
            Command::Action(Action::SetSetting {
                setting: S::SkipConfirmations,
                enabled: true,
            }),
            &ctx,
        );
        app.request(Command::Action(Action::CrashBlackcoin), &ctx);
        assert!(app.confirmation.is_none());
        assert!(app.game.amount(Resource::TimeCrystal) < 10_000.0);
        app.game.resources[Resource::Paragon].amount = 101.0;
        app.request(Command::Action(Action::BurnParagon), &ctx);
        assert!(matches!(app.confirmation, Some(Confirmation::Burn(_))));
    }
    fn frame(
        ctx: &egui::Context,
        app: &mut App,
        width: f32,
        events: Vec<egui::Event>,
    ) -> egui::FullOutput {
        ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(width, 800.0),
                )),
                events,
                ..Default::default()
            },
            |ctx| app.render(ctx),
        )
    }
    #[test]
    fn all_current_pages_render_and_columns_survive_resizing() {
        let directory = tempfile::tempdir().unwrap();
        let ctx = egui::Context::default();
        let mut app = app(&ctx, &directory.path().join("game.json"));
        app.game.paused = true;
        for id in [
            Tech::Calendar,
            Tech::Civil,
            Tech::Math,
            Tech::Metaphysics,
            Tech::Rocketry,
        ] {
            app.game.research.researched.insert(id);
        }
        app.game.resources[Resource::Kittens].unlocked = true;
        app.game.resources[Resource::Paragon].amount = 1000.0;
        for id in [Building::Library, Building::Workshop] {
            app.game.buildings[id].count = 1;
            app.game.buildings[id].active = 1;
        }
        app.game
            .items
            .perks
            .researched
            .insert(Perk::AdjustmentBureau);
        app.game.items.perks.researched.insert(Perk::Engeneering);
        app.game.iron_will = false;
        app.game.unlocked_tabs.insert(Tab::Stats);
        app.game.achievements.visible = true;
        app.game.religion.visible = true;
        app.game.diplomacy.discovered.insert(Race::Lizards);
        for page in Page::ALL {
            assert!(page.available(&app.game), "{page:?}");
            app.preferences.main = Some(page);
            for width in [960.0, 1600.0] {
                let output = frame(&ctx, &mut app, width, Vec::new());
                assert!(!output.shapes.is_empty(), "{page:?}");
            }
        }
        assert!(ctx.style().visuals.dark_mode);
        app.preferences.pin(Page::Bonfire, 2, &app.game);
        frame(&ctx, &mut app, 960.0, Vec::new());
        assert_eq!(app.preferences.pinned[2], Some(Page::Bonfire));
        frame(&ctx, &mut app, 1800.0, Vec::new());
        assert_eq!(app.preferences.pinned[2], Some(Page::Bonfire));
    }
    #[test]
    fn burn_dialogs_preserve_points_on_escape_and_require_the_iron_will_confirmation() {
        let directory = tempfile::tempdir().unwrap();
        let ctx = egui::Context::default();
        let mut app = app(&ctx, &directory.path().join("game.json"));
        app.game.paused = true;
        app.game.resources[Resource::Paragon].amount = 101.0;
        app.request(Command::Action(Action::BurnParagon), &ctx);
        app.accept_confirmation();
        app.accept_confirmation();
        assert_eq!(app.game.amount(Resource::Paragon), 101.0);
        assert!(app.game.iron_will);
        frame(&ctx, &mut app, 1200.0, Vec::new());
        frame(
            &ctx,
            &mut app,
            1200.0,
            vec![egui::Event::Key {
                key: egui::Key::Escape,
                physical_key: Some(egui::Key::Escape),
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
        );
        assert!(app.confirmation.is_none());
        assert_eq!(app.game.amount(Resource::Paragon), 101.0);
        app.request(Command::Action(Action::BurnParagon), &ctx);
        app.accept_confirmation();
        app.accept_confirmation();
        app.accept_confirmation();
        assert_eq!(app.game.amount(Resource::Paragon), 0.0);
        assert_eq!(app.game.amount(Resource::BurnedParagon), 101.0);
        assert!(!app.game.iron_will);
    }
    #[test]
    fn space_and_time_actions_confirm_before_spending_and_render_their_equipment() {
        use kitten_core::{
            TimeUpgrade, TimeUpgradeBehavior,
            content::{ChronoforgeUpgrade as C, SpaceBuilding, Upgrade, VoidUpgrade},
        };
        let directory = tempfile::tempdir().unwrap();
        let ctx = egui::Context::default();
        let mut app = app(&ctx, &directory.path().join("game.json"));
        app.batch = 10;
        app.game.paused = true;
        for tech in [
            Tech::Rocketry,
            Tech::Calendar,
            Tech::Archery,
            Tech::VoidSpace,
        ] {
            app.game.research.researched.insert(tech);
        }
        let station = SpaceBuilding::SpaceStation;
        let planet = station.planet();
        app.game.items.planets[planet as usize].unlocked = true;
        app.game.items.planets[planet as usize].reached = true;
        app.game.items.space[station as usize].unlocked = true;
        for price in app.game.space_building_prices(station) {
            app.game.resources[price.resource].amount = 1e8;
        }
        app.request(
            Command::Action(Action::BuildSpace {
                building: station,
                amount: BuildAmount::Count(1),
            }),
            &ctx,
        );
        assert!(app.confirmation.is_some());
        assert_eq!(app.game.item_count(station), 0);
        assert!(app.game.iron_will);
        app.accept_confirmation();
        assert!(app.error.is_none(), "{:?}", app.error);
        assert_eq!(app.game.item_count(station), 1);
        assert!(!app.game.iron_will);
        app.request(
            Command::Action(Action::SellSpace {
                building: station,
                amount: SaleAmount::All,
            }),
            &ctx,
        );
        assert_eq!(app.game.item_count(station), 1);
        app.accept_confirmation();
        assert_eq!(app.game.item_count(station), 0);
        app.game.iron_will = true;
        app.game.buildings[Building::Chronosphere].count = 2;
        app.game.buildings[Building::Chronosphere].active = 2;
        app.game.items.void_space[VoidUpgrade::Cryochambers as usize].unlocked = true;
        VoidUpgrade::Cryochambers.recalculate(&mut app.game);
        let cryo = TimeUpgrade::VoidSpace(VoidUpgrade::Cryochambers);
        for price in app.game.time_upgrade_prices(cryo) {
            app.game.resources[price.resource].amount = 1e8;
        }
        app.request(
            Command::Action(Action::BuildTime {
                upgrade: cryo,
                amount: BuildAmount::All,
            }),
            &ctx,
        );
        assert!(app.confirmation.is_some());
        assert_eq!(app.game.item_count(cryo.purchase()), 0);
        app.accept_confirmation();
        assert!(app.error.is_none(), "{:?}", app.error);
        assert_eq!(app.game.item_count(cryo.purchase()), 1);
        assert!(!app.game.iron_will);
        app.game
            .items
            .upgrades
            .researched
            .insert(Upgrade::Chronoforge);
        app.game.items.chronoforge[C::ControlledDelay as usize].unlocked = true;
        app.game.items.chronoforge[C::ControlledDelay as usize].automation = Some(false);
        app.request(
            Command::Action(Action::AutomateTimeUpgrade(C::ControlledDelay)),
            &ctx,
        );
        assert_eq!(
            app.game.items.chronoforge[C::ControlledDelay as usize].automation,
            Some(true)
        );
        app.preferences.main = Some(Page::Space);
        assert!(!frame(&ctx, &mut app, 1600.0, Vec::new()).shapes.is_empty());
        app.preferences.main = Some(Page::Time);
        assert!(!frame(&ctx, &mut app, 960.0, Vec::new()).shapes.is_empty());
    }
    #[test]
    fn resetting_commits_new_run_and_retains_the_previous_run_in_backup() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("game.json");
        let ctx = egui::Context::default();
        let mut app = app(&ctx, &path);
        app.game.resources[Resource::Catnip].amount = 123.0;
        let previous = app.game.clone();
        app.request(Command::Reset(ResetMode::Normal), &ctx);
        assert_eq!(app.game, previous);
        app.accept_confirmation();
        assert!(app.error.is_none(), "{:?}", app.error);
        assert_eq!(app.game.amount(Resource::Catnip), 0.0);
        assert_eq!(app.game.statistics.lifetime.resets, 1.0);
        assert_eq!(app.store.load().unwrap(), app.game);
        let backup = std::fs::read(sidecar(&path, ".bak")).unwrap();
        assert_eq!(kitten_core::save::decode(&backup).unwrap(), previous);
    }
    #[test]
    fn save_failure_keeps_the_window_open_and_preserves_invalid_bytes() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("game.json");
        let ctx = egui::Context::default();
        let mut app = app(&ctx, &path);
        std::fs::write(&path, b"{broken").unwrap();
        let previous = app.game.clone();
        app.request(Command::Quit, &ctx);
        assert!(!app.closing);
        assert!(app.error.as_ref().unwrap().contains("Could not save"));
        assert_eq!(std::fs::read(&path).unwrap(), b"{broken");
        assert_eq!(app.game, previous);
    }
    #[test]
    fn successful_closing_stops_ticks_after_the_final_save() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("game.json");
        let ctx = egui::Context::default();
        let mut app = app(&ctx, &path);
        app.next_tick = Instant::now() - Duration::from_secs(1);
        app.request(Command::Quit, &ctx);
        assert!(app.closing);
        let saved = app.store.load().unwrap();
        frame(&ctx, &mut app, 1200.0, Vec::new());
        assert_eq!(app.game, saved);
    }
    #[test]
    fn manual_shatter_keeps_queued_void_housing_at_one_unit_with_a_large_ui_batch() {
        use kitten_core::{
            TimeUpgrade, TimeUpgradeBehavior,
            content::{Upgrade, VoidUpgrade},
            queue::QueueSource,
        };
        let directory = tempfile::tempdir().unwrap();
        let ctx = egui::Context::default();
        let mut app = app(&ctx, &directory.path().join("game.json"));
        app.batch = 10;
        for tech in [Tech::Calendar, Tech::Archery, Tech::VoidSpace] {
            app.game.research.researched.insert(tech);
        }
        app.game
            .items
            .upgrades
            .researched
            .insert(Upgrade::Chronoforge);
        app.game.resources[Resource::TimeCrystal].unlocked = true;
        app.game.resources[Resource::TimeCrystal].amount = 1e8;
        app.game.buildings[Building::Chronosphere].count = 2;
        app.game.buildings[Building::Chronosphere].active = 2;
        app.game.items.void_space[VoidUpgrade::Cryochambers as usize].unlocked = true;
        VoidUpgrade::Cryochambers.recalculate(&mut app.game);
        let cryo = TimeUpgrade::VoidSpace(VoidUpgrade::Cryochambers);
        for price in app.game.time_upgrade_prices(cryo) {
            app.game.resources[price.resource].amount = 1e8;
        }
        app.game.queue.sources.insert(QueueSource::VoidSpace);
        app.game
            .execute(
                Action::Enqueue {
                    target: QueueTarget::Purchase(cryo.purchase()),
                    amount: QueueAmount::Count(1),
                },
                &mut || 0.5,
            )
            .unwrap();
        app.request(Command::Action(Action::ShatterTimeCrystals(1)), &ctx);
        assert!(app.error.is_none(), "{:?}", app.error);
        assert_eq!(app.game.calendar.year, 1);
        assert!(matches!(
            app.confirmation,
            Some(Confirmation::QueuedHousing(HousingTarget::VoidSpace(
                VoidUpgrade::Cryochambers
            )))
        ));
        app.accept_confirmation();
        assert_eq!(app.game.item_count(cryo.purchase()), 1);
        assert_eq!(app.game.queue.entries.len(), 1);
    }
}
