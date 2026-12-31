mod app;
mod challenges;
mod feedback;
mod formatting;
mod icons;
mod layout;
mod loadouts;
mod local_date;
mod market;
mod model;
mod page_resources;
mod preview;
mod religion;
mod resource_panel;
mod settings;
mod space;
mod status;
mod summary;
mod theme;
mod time;

use kitten_core::save::{SaveStore, sidecar};
use std::{
    io,
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

fn now_ms() -> io::Result<u64> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(io::Error::other)?
        .as_millis()
        .try_into()
        .map_err(io::Error::other)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let Some(path) = arguments()? else {
        return Ok(());
    };
    let store = SaveStore::open(&path)?;
    let game = store.load().map_err(|error| {
        io::Error::new(
            error.kind(),
            format!(
                "{}: {error}. Original save preserved.",
                store.path().display()
            ),
        )
    })?;
    let preferences = layout::Preferences::load(&sidecar(store.path(), ".eframe.json"))?;
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../assets/app-icon.png"))?;
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_icon(icon)
            .with_inner_size([1600.0, 900.0])
            .with_min_inner_size([960.0, 600.0]),
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };
    eframe::run_native(
        "kitten-rs",
        options,
        Box::new(move |cc| {
            Ok(Box::new(app::App::new(
                &cc.egui_ctx,
                store,
                game,
                preferences,
            )))
        }),
    )?;
    Ok(())
}
fn arguments() -> io::Result<Option<PathBuf>> {
    let mut path = None;
    let mut arguments = std::env::args_os().skip(1);
    while let Some(argument) = arguments.next() {
        match argument.to_str() {
            Some("--save") => {
                path =
                    Some(PathBuf::from(arguments.next().ok_or_else(|| {
                        io::Error::other("--save requires a file path.")
                    })?))
            }
            Some("--help" | "-h") => {
                println!(
                    "kitten-gui — Kittens Game alpha r3, Rust eframe UI\n\nUsage: kitten-gui [--save PATH]\nDefault: $HOME/.config/kitten-rs/game.json\n\nThe GUI and TUI share the core save format and file lock.\nGUI layout is stored in a separate .eframe.json sidecar.\nUse a tab's [▽] menu to pin it to columns 2, 3 or 4.\nCtrl/Cmd+S saves. Ctrl/Cmd+F searches the active column; Alt+1-4 focuses a visible column. Esc clears a focused search.
Choose the theme in Settings. Resource search, filters, and favorites are saved with GUI preferences.
Closing the window saves before exiting."
                );
                return Ok(None);
            }
            Some("--version" | "-V") => {
                println!(
                    "kitten-gui {} (alpha 1.6.1.2 r3)",
                    env!("CARGO_PKG_VERSION")
                );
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
    Ok(Some(match path {
        Some(path) => path,
        None => kitten_core::save::default_path()?,
    }))
}
