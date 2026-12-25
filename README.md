# kitten-rs

A Rust reimplementation of [Kittens Game](https://github.com/nuclear-unicorn/kittensgame), based on the officially hosted alpha `1.6.1.2 / r3`, for personal learning and educational research.
The original game is by bloodrizer / Nuclear Unicorn; see its [WET PAWS LICENSE](reference/alpha-r3/license.txt).

Provides **TUI** (Ratatui) and **GUI** (eframe) modes with a shared game core and save format. The game runs entirely offline.

Requires Rust 1.89+.

```sh
# TUI
cargo run --release -p kitten-tui --bin kitten-rs

# GUI
cargo run --release -p kitten-eframe --bin kitten-gui
```

Default save: `$HOME/.config/kitten-rs/game.json`. Use `--save PATH` to choose another location.

![GUI screenshot](docs/images/gui.png)

Bundled fonts, sources, and licenses:

- [Hack](crates/kitten-eframe/assets/fonts/hack/README.md)
- [Noto Sans Symbols](crates/kitten-eframe/assets/fonts/noto-sans-symbols/README.md)
- [Noto Sans Symbols 2](crates/kitten-eframe/assets/fonts/noto-sans-symbols-2/README.md)

The [app icon](crates/kitten-eframe/assets/app-icon.png) was generated for this project. See the [asset notes](crates/kitten-eframe/assets/README.md) for its provenance.
