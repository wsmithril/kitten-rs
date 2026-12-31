# kitten-rs

A Rust reimplementation of [Kittens Game](https://github.com/nuclear-unicorn/kittensgame), based on the officially hosted alpha `1.6.1.2 / r3`, for personal learning and educational research.
The original game is by bloodrizer / Nuclear Unicorn; see its [WET PAWS LICENSE](reference/alpha-r3/license.txt).

Provides **TUI** (Ratatui) and **GUI** (eframe) modes with a shared game core and save format. The game runs entirely offline.

In Settings, the GUI's **Theme** selector switches between [Retro Futurism](https://www.uistyleguide.com/style/retro-futurism), [Pixel Art](https://www.uistyleguide.com/style/pixel-art), [HUD / Sci-Fi FUI](https://www.uistyleguide.com/style/hud-scifi-fui), [Neubrutalism](https://www.uistyleguide.com/style/neubrutalism), [Data-Dense Dashboard](https://www.uistyleguide.com/style/data-dense-dashboard), and [Nature Distilled](https://www.uistyleguide.com/style/nature-distilled). All themes use dark palettes. The selection is saved with the GUI preferences.

Requires Rust 1.89+.

```sh
# TUI
cargo run --release -p kitten-tui --bin kitten-rs

# GUI
cargo run --release -p kitten-eframe --bin kitten-gui
```

Default save: `$HOME/.config/kitten-rs/game.json`. Use `--save PATH` to choose another location.

GUI shortcuts: `Ctrl/Cmd+F` searches the active column, `Alt+1–4` focuses a visible column, and `Esc` clears the focused search. The resource sidebar supports search, status filters, saved favorites, and recent inventory trends for every visible resource. Building cards show a concise base-effect summary; the event log includes the current queue item and its waiting status. Settings provides **Reduce motion** for action feedback and fading unlock markers.

Related tabs show resource overviews above their cards, with capacity and inventory-history backgrounds. Click a resource row for production, consumption, and bonus or penalty details. Rates use per-second units. Resource amounts use two-decimal K/M/B/T/P notation; signed estimates show wall time to capacity or depletion. Bulk buttons display their current executable quantities, and job cards offer grouped +1/+5 and -1/-5 actions with kitten indicators.

![GUI screenshot](docs/images/gui.png)

Bundled fonts, sources, and licenses:

- [Hack](crates/kitten-eframe/assets/fonts/hack/README.md)
- [Press Start 2P](crates/kitten-eframe/assets/fonts/press-start-2p/README.md)
- [Noto Sans Symbols](crates/kitten-eframe/assets/fonts/noto-sans-symbols/README.md)
- [Noto Sans Symbols 2](crates/kitten-eframe/assets/fonts/noto-sans-symbols-2/README.md)

The [app icon](crates/kitten-eframe/assets/app-icon.png) was generated for this project. See the [asset notes](crates/kitten-eframe/assets/README.md) for its provenance.
