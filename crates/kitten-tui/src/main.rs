mod app;
mod challenges;
mod loadouts;
mod local_date;
mod market;
mod religion;
mod settings;
mod space;
mod time;
mod ui;
mod web_save;

use app::{App, Preferences, Request};
use crossterm::event::{self, Event, KeyEventKind};
use kitten_core::save::{SaveStore, sidecar};
use std::{
    io::{self, IsTerminal},
    path::{Path, PathBuf},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

fn main() -> io::Result<()> {
    let Some(path) = arguments()? else {
        return Ok(());
    };
    if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
        return Err(io::Error::other(
            "Run kitten-rs in an interactive terminal. Use --help for options.",
        ));
    }
    let store = SaveStore::open(&path)?;
    let mut game = store.load().map_err(|error| {
        io::Error::new(
            error.kind(),
            format!(
                "{}: {error}. Original save preserved.",
                store.path().display()
            ),
        )
    })?;
    game.resume_saved_time(now_ms()?);
    let date = local_date::at(now_ms()?)?;
    let gift = game.check_eldermass(date);
    game.validate().map_err(io::Error::other)?;
    let ui_path = sidecar(store.path(), ".ui.json");
    let mut app = App::new(game, Preferences::load(&ui_path)?);
    app.set_local_date(date);
    if let Some(gift) = gift {
        app.message(gift.to_string());
    }
    app.message(format!("Save: {}", store.path().display()));
    let outcome = ratatui::run(|terminal| run(terminal, &mut app, &store, &ui_path));
    if outcome.is_err()
        && let Err(error) = now_ms().and_then(|now| store.save_at(&app.game, now))
    {
        eprintln!("Could not save after terminal error: {error}");
    }
    outcome
}

fn arguments() -> io::Result<Option<PathBuf>> {
    let mut path = None;
    let mut arguments = std::env::args_os().skip(1);
    while let Some(argument) = arguments.next() {
        match argument.to_str() {
            Some("--save") => {
                path = Some(
                    arguments
                        .next()
                        .ok_or_else(|| io::Error::other("--save requires a file path."))?
                        .into(),
                )
            }
            Some("--help" | "-h") => {
                println!(
                    "kitten-rs — Kittens Game alpha r3, Rust TUI\n\nUsage: kitten-rs [--save PATH]\nDefault save: $HOME/.config/kitten-rs/game.json\n\nControls: g gather, r refine, Enter act, Tab focus, [/] page,\np pawse, R reset, z undo, L pinned loadouts, s save, q save and quit, ? help.\n\nWorkspace: kitten-core (rules and saves), kitten-tui (terminal), kitten-eframe (GUI).\nIncludes production, research, trade, religion, resets, challenges, space and time.\nLocal save format v{version}; offline redshift can be enabled in Settings.",
                    version = kitten_core::save::FORMAT_VERSION
                );
                return Ok(None);
            }
            Some("--version" | "-V") => {
                println!("kitten-rs {} (alpha 1.6.1.2 r3)", env!("CARGO_PKG_VERSION"));
                return Ok(None);
            }
            _ => {
                return Err(io::Error::other(format!(
                    "Unknown argument: {}. Use --help.",
                    argument.to_string_lossy()
                )));
            }
        }
    }
    path.map_or_else(kitten_core::save::default_path, Ok)
        .map(Some)
}

fn run(
    terminal: &mut ratatui::DefaultTerminal,
    app: &mut App,
    store: &SaveStore,
    ui_path: &Path,
) -> io::Result<()> {
    let step = Duration::from_secs_f64(1.0 / f64::from(kitten_core::TICKS_PER_SECOND));
    let mut next_tick = Instant::now() + step;
    let mut last_save = Instant::now();
    loop {
        for _ in 0..50 {
            if Instant::now() < next_tick {
                break;
            }
            match now_ms() {
                Ok(now) => app.tick_at(now, &mut rand::random::<f64>),
                Err(error) => app.message(format!(
                    "Clock unavailable: {error}. Progress remains open."
                )),
            }
            next_tick += step;
        }
        if last_save.elapsed() >= Duration::from_secs(60) {
            match save(app, store, ui_path) {
                Ok(()) => app.message("Autosaved."),
                Err(error) => app.message(format!("Autosave failed: {error}. Press s to retry.")),
            }
            last_save = Instant::now();
        }
        terminal.draw(|frame| ui::draw(frame, app))?;
        if !event::poll(
            next_tick
                .saturating_duration_since(Instant::now())
                .min(Duration::from_millis(100)),
        )? {
            continue;
        }
        if let Event::Key(key) = event::read()? {
            if key.kind == KeyEventKind::Release {
                continue;
            }
            if let Some(request) = app.key(key) {
                match &request {
                    Request::PreviewWebImport(path) => {
                        match web_save::read_import(path).and_then(|text| {
                            kitten_core::interop::import_web_save(&text, now_ms()?)
                                .map(|import| web_save::Preview {
                                    source: text,
                                    import,
                                })
                                .map_err(io::Error::other)
                        }) {
                            Ok(import) => {
                                app.web_error = None;
                                app.web_scroll = 0;
                                app.web_transfer =
                                    Some(web_save::Transfer::Preview(Box::new(import)))
                            }
                            Err(error) => app.web_failure(format!(
                                "Import preview failed: {error}. Current run remains open."
                            )),
                        }
                        continue;
                    }
                    Request::ExportWeb(path) => {
                        match now_ms()
                            .and_then(|now| {
                                kitten_core::interop::export_web_save(&app.game, now)
                                    .map_err(io::Error::other)
                            })
                            .and_then(|export| {
                                web_save::write_export(store, path, &export.data)?;
                                Ok(export)
                            }) {
                            Ok(export) => {
                                app.web_error = None;
                                app.web_scroll = 0;
                                app.message(format!(
                                    "Web save exported locally to {}.",
                                    path.display()
                                ));
                                for notice in &export.notices {
                                    app.message(notice.to_string());
                                }
                                app.web_transfer = Some(web_save::Transfer::Exported {
                                    path: path.clone(),
                                    notices: export.notices,
                                });
                            }
                            Err(error) => app.web_failure(format!(
                                "Export failed: {error}. Choose a new, separate file."
                            )),
                        }
                        continue;
                    }
                    Request::CommitWebImport => {
                        if let Some(web_save::Transfer::Preview(import)) = &app.web_transfer {
                            let result = now_ms().and_then(|now| {
                                let replacement =
                                    kitten_core::interop::import_web_save(&import.source, now)
                                        .map_err(io::Error::other)?
                                        .game;
                                store.save_replacement_at(&app.game, &replacement, now)?;
                                Ok(replacement)
                            });
                            match result {
                                Ok(replacement) => {
                                    app.replace_imported_game(replacement);
                                    app.message("Imported web save. Previous run saved in the backup.");
                                    next_tick = Instant::now() + step;
                                    last_save = Instant::now();
                                }
                                Err(error) => app.web_failure(format!("Import failed: {error}. Current run remains open; retry or cancel.")),
                            }
                        }
                        continue;
                    }
                    _ => {}
                }
                if let Request::Reset(mode) = request {
                    match now_ms().and_then(|now| {
                        let replacement = app
                            .game
                            .prepare_reset_at(mode, now)
                            .map_err(io::Error::other)?;
                        store.save_replacement_at(&app.game, &replacement, now)?;
                        Ok(replacement)
                    }) {
                        Ok(replacement) => {
                            *app = App::new(replacement, app.preferences.clone());
                            app.message("A new run has begun. Previous run saved in the backup.");
                            next_tick = Instant::now() + step;
                            last_save = Instant::now();
                        }
                        Err(error) => {
                            app.message(format!("Reset failed: {error}. Current run remains open."))
                        }
                    }
                    continue;
                }
                match save(app, store, ui_path) {
                    Ok(()) => {
                        if request == Request::Quit {
                            return Ok(());
                        }
                        app.message("Saved.");
                        last_save = Instant::now();
                    }
                    Err(error) => app.message(format!(
                        "Save failed: {error}. Progress remains open; press s to retry."
                    )),
                }
            }
        }
    }
}

fn save(app: &App, store: &SaveStore, ui_path: &Path) -> io::Result<()> {
    store.save_at(&app.game, now_ms()?)?;
    app.preferences.save(ui_path)
}

fn now_ms() -> io::Result<u64> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(io::Error::other)?
        .as_millis()
        .try_into()
        .map_err(io::Error::other)
}
