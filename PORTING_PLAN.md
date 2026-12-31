# Kittens Game → Rust TUI Porting Plan

## Goal and completion criteria

Reproduce the official hosted alpha's game content, numbers, unlock conditions, operation semantics, and progression systems in a local terminal. The interface uses English, and the project is intended for personal play and learning. Production, religion, Reset, challenges, space, and time systems are implemented. See [README.md](README.md) for run commands.

Current status: the reference source and English text are archived, and the full content metadata is extracted. Core, TUI, and eframe are managed in a workspace. P2–P5 production, population, research, trade, religion, Reset, challenges, Space, Time, and redshift have comparisons against the fixed upstream baseline. P6 Undo, gameplay settings, Blackcoin, upstream JSON / Base64 / UTF16 save interchange, and operations in both frontends are integrated. Loadouts, partial Bonfire activation, Eldermass, and upstream load caches have rules, both frontend interfaces, and reference comparisons. Blackcoin uses saved cached quotes in the fully offline mode confirmed by the user.

“Complete” means reachable game behavior in the fixed baseline: every system needs rules, TUI operations, persistence coverage, and upstream comparison cases. The UI adapts to the terminal while game timing and formulas preserve baseline behavior. Functional coverage is recorded for each phase.

## Baseline and confirmed facts

The user-confirmed entry point is <https://kittensgame.com/alpha/>, with module URLs using `?rev_=3`. The runtime JS list supplied by the user defines the resource inventory.

| Item | Sampled result |
| --- | --- |
| Sampling date | 2026-12-24 UTC |
| `version.json` | `1.6.1.2` / `1006102` / `web` |
| `build.version.json` | `buildRevision: 3` |
| `game.js` | `saveVersion: 15`, base clock of 5 ticks per second |
| `js/calendar.js` | 10 ticks per game day, 100 days per season, four seasons |
| Save input | Raw JSON, or LZString Base64 / UTF16 compressed content |
| Rule sources | Actual code in `game.js`, `core.js`, managers, and controllers |

File URLs, sampling times, and SHA-256 values are recorded in [alpha-baseline.json](docs/alpha-baseline.json). Version numbers and `rev_` are identifiers; content checksums determine whether a response matches this sample. The local reference snapshot is in [reference/alpha-r3](reference/alpha-r3). See the [reference guide](reference/README.md) for execution instructions.

Environment semantics that must be preserved:

- `getFeatureFlag()` selects `main` values for the official alpha URL; `localhost` / `file:` enables all flags. The upstream test environment must simulate the official host and path.
- The effective values of `VILLAGE_MAP`, `SPACE_EXPL`, and `DARK_PARACOSM` are false in this snapshot; `MAUSOLEUM_PACTS`, `QUEUE`, `QUEUE_REDSHIFT`, and `UNICORN_TEARS_CHALLENGE` are true. The reference runner verifies these values under the simulated official host / path.
- Base ticks preserve upstream scheduling, pause, model update, time system, and calendar order. Accelerated time has additional model update rules.
- `core.js` and UI controllers contain purchase, bulk purchase, refund, and other rules that must be ported alongside the managers.
- Offline settlement uses Time's redshift / fastforward paths, which have their own limits and settlement order and require separate comparisons.

The original game uses the WET PAWS LICENSE, archived in [reference/alpha-r3/license.txt](reference/alpha-r3/license.txt). This project is intended for personal and educational use.

## Code organization

The Cargo workspace contains `kitten-core` for the game library, `kitten-tui` for the terminal binary, and `kitten-eframe` for the graphical interface. Both frontends depend on core.

```text
Cargo.toml                       workspace and shared dependencies
crates/kitten-core/
  src/lib.rs                     game library entry point
  src/content.rs                 content identifiers, prices, and static definitions
  src/engine.rs                  Game, tick scheduling, and state validation
  src/actions.rs                 action enum and execution
  src/calendar.rs                calendar, seasons, and astronomical events
  src/error.rs                   operation and state errors
  src/math.rs                    diminishing returns and numerical helpers
  src/catalog.rs                 fixed properties, unlock targets, and content categories
  src/state.rs                   resource, building, population, and energy state
  src/progress.rs                domain progress structures and capability traits
  src/flags.rs                   fixed-length bitmaps keyed by enums
  src/content/ids.rs             enum identifiers generated from baseline content
  src/progression.rs             purchases, crafting, effects, and production
  src/buildings.rs               BuildingBehavior and building rules
  src/construction.rs            construction, sales, stages, and bulk operations
  src/resources.rs               ResourceBehavior and refund conditions
  src/jobs.rs                    JobBehavior, job production, and job limits
  src/village.rs                 population, happiness, skills, and festivals
  src/census.rs                  leaders, traits, promotion, and job optimization
  src/diplomacy.rs               discovery, trade, embassies, Elders, and ambassador supply
  src/religion.rs                Worship, upgrades, sacrifices, corruption, Pacts, and debt
  src/prestige.rs                Paragon multipliers, Perks, Burn, and reset reward queries
  src/statistics.rs              lifetime / current-run counters and statistical queries
  src/achievements.rs            achievements, stars, Badges, and periodic checks
  src/pollution.rs               pollution effects and energy ratios
  src/save.rs                    native format, validation, locks, backups, and atomic replacement
  tests/parity.rs                upstream / Rust comparisons
  tests/progression.rs           opening progression and continued play after loading
  tests/fixtures/alpha-r3.json   reference inputs, actions, and expected results
crates/kitten-tui/
  src/main.rs                    startup, terminal lifecycle, and runtime loop
  src/app.rs                     input, panel state, and layout preferences
  src/ui.rs                      wide / narrow rendering and details
reference/                       upstream reference source and Dojo test helpers
tools/                           upstream runner and fixture generation tools
docs/                            source fingerprints and upstream content inventory
```

Data and call flow:

```text
Terminal input → Game action → Engine / rules → Game state → TUI rendering
                                    ↑               ↕
                              tick scheduling   Save codec
```

- The engine is independent of the terminal, filesystem, and system clock. Callers supply elapsed time and random input for reference comparisons.
- The TUI submits actions, and the engine validates prices, quantities, and prerequisites against current state. UI displays use the same queries.
- Resource values use `f64` to match JavaScript Number. Counts, threshold conversions, and operation order follow upstream behavior at each use.
- Rule summation, deduction, and conversion order remains explicit and stable, particularly for buildings that share input resources and for bulk purchases.
- Constants, prices, and prerequisites use typed static definitions. Special content with callback semantics has concrete Rust functions.
- Fixed properties and runtime state use domain structs; boolean sets use typed bitmaps; counts and progress use fixed arrays. Content identifiers, effect keys, and purchase targets use enums. Shared behavior uses traits and static dispatch. Sparse effect collections use enum-keyed maps. See the [Rust state model](docs/rust-model.md) for the representation rationale.
- Derived values and effect caches update through shared entry points. Calculation order is verified before performance measurements determine cache scope.

Current dependencies: the TUI uses Ratatui 0.30.2, Crossterm 0.29, and rand 0.9; core uses Serde / serde_json, with tempfile in tests. Exact versions are recorded in Cargo.lock. The LZString codec supports this baseline's web save interchange. eframe 0.33.3 provides the GUI, and both frontends use chrono 0.4.44 to convert explicit milliseconds to local holiday dates.

## Upstream module mapping

| Upstream file | Rust responsibility and coverage |
| --- | --- |
| `game.js`, `core.js` | State scheduling, shared operation validation, effect aggregation, unlocks, prices, purchases and sales, Undo, and resets |
| `js/resources.js` | Resource values, capacities, consumption, overflow, and conversion rules |
| `js/calendar.js` | Dates, seasons, weather, astronomical events, cycles, and random events |
| `js/buildings.js` | Bonfire buildings, switches, upgrade stages, automation, energy, and pollution |
| `js/village.js` | Kitten births and deaths, jobs, skills, happiness, leaders, Census, Loadouts, hunting, and festivals; Map follows baseline feature flags |
| `js/science.js` | Science, technology unlocks, and mutually exclusive policies |
| `js/workshop.js` | Workshop upgrades, recipes, engineers, and automatic crafting |
| `js/diplomacy.js` | Race discovery, trade, embassies, Elders, resources, and random rewards |
| `js/religion.js` | Praise, faith resets, Transcendence, Ziggurat, Cryptotheology, unicorns, and Pacts |
| `js/prestige.js` | Karma, Paragon, Burned Paragon, and Metaphysics; cooperates with `game.js` on reset retention |
| `js/space.js` | Missions, planets, buildings, cycle effects, and special mechanisms such as Entanglers |
| `js/time.js` | Temporal Flux, acceleration, Chronoforge, Void Space, Shatter, Cryochambers, Queue, and redshift |
| `js/challenges.js` | Challenge entry, completion, repeat rewards, resource retention, and rule modifiers |
| `js/achievements.js`, `js/stats.js` | Achievements, Badges, and current-run / lifetime statistics |
| `js/void.js` | Void state and save fields used by currently reachable behavior |
| `js/math.js` | Random and mathematical helpers used by actual rules |
| `config.js`, `js/settings.js`, `i18n.js`, English text | Effective configuration, player settings, number formatting, English content, and hints |
| `js/ui.js`, `js/toolbar.js`, `js/jsx/*` | Visibility, operation, and hint semantics mapped to TUI pages and status bars |
| `lib/lz-string.js` | Save codec behavior compatible with upstream |

Every rule change requires checking engine action callers, TUI visibility and hints, static definitions, effect recalculation, save mappings, exported interfaces, and relevant test fixtures.

The Rust runtime and TUI take the roles of browser frameworks and loaders. Cloudflare and visit analytics are web hosting infrastructure. The filesystem provides local saving; Dropbox cloud saves are a separate network capability, with local saves as the implementation scope.

Local operation is fully offline. Blackcoin's HODL mode uses only cached quotes in the save, defaulting to 63918 for a new game; simulated mode uses the in-game market. External quote requests, Cloudflare, telemetry, and cloud saves are outside the local runtime path.

## TUI interaction design

The interface uses the original pages and English labels: Bonfire, Village, Science, Workshop, Trade, Religion, Space, Time, Challenges, Achievements, Stats, and Settings. Pages and entries follow upstream unlock conditions. The user has authorized a layout adapted to wide terminals, with several original tabs visible side by side.

- The top bar shows date, season, weather, pause state, and key metrics.
- The scrollable resource list on the left shows amounts / capacities, net production, and consumption warnings.
- The main area places page panels side by side as width permits. Wide layouts show Bonfire and Village by default; players can select and retain other unlocked pages in panels.
- The focused panel has a distinct border and title marker. A shared details area shows the selected entry's costs, effects, prerequisites, and production breakdown.
- The bottom area keeps an event log and contextual key hints.
- When space is insufficient, details and additional page panels collapse in order. Narrow terminals show the focused page. Restoring terminal width restores the selected panel layout.

Wide layout sketch, with column widths validated against content and terminal size in P1:

```text
+-----------------------------------------------------------------------+
| Year / Season / Weather                  Kittens / Happiness / Energy |
+--------------+------------------+------------------+------------------+
| Resources    | Bonfire [focus]  | Village          | Details          |
|              |                  |                  |                  |
| amount / cap | buildings        | jobs / census    | costs / effects  |
| net rate     | gather / refine  | hunt / festival  | requirements     |
+--------------+------------------+------------------+------------------+
| Event log                                                             |
+-----------------------------------------------------------------------+
| Focus / Page / Select / Execute / Quantity / Save / Help                |
+-----------------------------------------------------------------------+
```

All visible pages share one game state and refresh after each operation. Keyboard execution targets only the focused panel. Focus changes and content selection are handled separately so that multiple panels do not respond to one action. Layout preferences are saved separately from game state fields.

Keyboard operations cover panel focus, panel page selection, list navigation, execution, quantity selection, building switches, details, saving, and quitting. Key bindings are fixed after native P1 verification. Bulk quantities follow the applicable upstream operations' available quantities and rounding rules.

Failed saving on exit displays an error and permits retrying. Operations that destroy progress, including Reset, Wipe, and replacement imports, retain confirmation. Both normal exit and panic paths must restore the terminal.

## Delivery phases

| Phase | Scope | Acceptance criteria |
| --- | --- | --- |
| P0: Fixed reference and comparison method | Archive user-supplied alpha modules and required dependencies, versions, English text, and effective feature flags; establish content and operation inventories; verify save, external-price, and license boundaries; prepare the reference runner | Replay fixed inputs under the official simulated host/path; response contents match inventory checksums; record offline / time and random inputs; obtain opening, middle, and late-game reference scenarios |
| P1: Opening loop | Cargo project, tick / action interfaces, base resources and effects, Gather Catnip, Refine Catnip, Catnip Field, Hut, Barn, population and food, seasons and weather, wide side-by-side panels and narrow layout, safe local saving and loading | Progress naturally from an empty save to housing and kittens; cover winter, starvation, price growth, and capacities; verify panel focus and resizing; continue after quitting and restarting; compare steps with upstream |
| P2: Production and research | Science, Workshop, crafting, jobs, skills and happiness, leaders, policies, hunting, festivals, industry, energy, pollution, and applicable Queue operations | Prerequisites are reachable under upstream rules; results agree for competing building inputs, bulk crafting, job assignment, and mutually exclusive technologies |
| P3: Trade and religion | Races, embassies, trade, Elders, Praise, faith resets, Ziggurat, Transcendence, Cryptotheology, and Pacts | Rewards and costs agree under fixed random sequences; cover religious multipliers, resource conversion, debt, and cross-system effects |
| P4: Runs and challenges | Reset, Karma, Paragon, Metaphysics, challenges, rewards, retained resources, achievements, and statistics | Complete first-reset and repeated-challenge scenarios; verify cleared / retained fields, rewards, and multipliers; include later integration checks for challenge endgame content |
| P5: Space, time, and offline progression | All reachable Space content, cycles, acceleration, Chronoforge, Void Space, Shatter, Cryochambers, late automation, redshift, and Queue redshift | Time jumps, heat, resource recovery, population, religion, and queue interactions agree under fixed inputs; cover large late-game resource values and numerical boundaries |
| P6: Completeness and save interchange | Complete edge operations, Undo, settings, Badges, statistics, hints, and displays against the content inventory; finish baseline save compatibility and global regression checks | Every reachable content item and operation has implementation and acceptance evidence; cross-run, all-challenge, and late-game reference scenarios pass; corrupt saves, unknown content, and save failures preserve original data |

Dependencies follow P0 → P1 → P2 → P3 → P4 → P5 → P6. Each phase includes the save fields and pages it needs. Challenges, resets, offline progression, and other cross-system features receive further integration checks as later content is added.

P1 offline behavior and coverage must be stated in release notes; full redshift compatibility is accepted in P5. Engine scheduling and offline settlement share upstream rules, rather than calculating offline rewards solely by multiplying current production by elapsed time.

## Save boundaries

Local persistence uses `kitten-rs` format v15, containing the `alpha-1.6.1.2-r3` baseline identifier, domain progress, and effect caches. The two frontends save panel preferences in separate sidecar files. Native version information and upstream `saveVersion` each identify their own format. Save tests cover round trips, continued play, and corrupt input in the current format.

Both frontends use `$HOME/.config/kitten-rs/game.json` by default. Explicit `--save PATH` overrides the location; preferences, locks, and backups follow the selected save.

Writes use a temporary file in the same directory, write validation, and atomic replacement, retaining the previous valid save. Loading or validation failures preserve the original file and display an actionable error. Multiple instances opening the same save must prevent overwriting each other's progress.

Import parses input, validates the version and supported content, previews its effects, and then replaces current progress. Versions, content IDs, and disabled-feature state are strictly checked against the fixed baseline. Unsupported input preserves current progress and reports the reason. See [compatibility coverage](docs/compatibility.md) for exact boundaries.

Upstream interchange supports baseline saveVersion 15 JSON, LZString Base64, UTF16, compressed kitten fields, and manager fields. Exported results are checked by loading them in upstream. Native development saves support the current format.

## Validation method

Each fixture records the baseline fingerprint, initial state, action sequence, elapsed tick count, clock / random inputs, expected fields, and source locations.

1. Compare small formulas first: price growth, capacity, effect accumulation, diminishing returns, production, and consumption.
2. Compare operations and ticks: single / bulk purchases and sales, exact affordability, unlock thresholds, season boundaries, starvation, and pause.
3. Supply identical random sequences to upstream and Rust for random events, checking draw counts and outcomes; fix the external clock and other reference inputs.
4. Use opening, middle, and late-game saves for progression scenarios covering reset, challenge, and offline interactions across systems.
5. Compare integers, flags, and branch outcomes exactly. Determine absolute / relative floating-point tolerances per formula, with separate tests for thresholds affecting purchases and unlocks.
6. Check applicable capacity, job, and population invariants, state equivalence after saving / loading, and protection of original files on error paths.
7. Test pages and input mappings with the terminal backend, including simultaneous panel refresh and single-focus execution; manually check wide / narrow transitions, scrolling, focus, color readability, and terminal restoration.

Upstream Jest tests provide leads for cases; expected values come from executing this hosted alpha snapshot. The JavaScript reference runner is for development verification. Game rules and the production runtime use Rust.

## Acceptance results

Reachable local gameplay in P2–P6 is integrated into core and both frontends, with archived upstream scenario comparisons. The workspace tests, Clippy for all targets, and formatting checks pass, along with 27 upstream verification tools. Full TUI PTY coverage includes opening through late-game operations, wide and narrow layouts, confirmation / cancellation, import / export, backups, and terminal restoration. eframe is verified through headless interaction / layout tests and native startup checks.

Application-owned frames from the native macOS GUI have been inspected: logical width 1024 displays two columns, and 1512 displays three. Right-side resources, left-side tab prefix / title alignment, dark theme, and symbol glyphs display correctly. All six themes are covered by page rendering and card alignment tests, with native macOS frame checks. Palette and resource text contrast is checked against panel and card backgrounds, with progress backgrounds also checked for Neubrutalism, Data-Dense Dashboard, and Nature Distilled. Theme preferences are checked for round trips, missing fields, invalid values, and isolation from game progress. Four-column layouts are covered by headless tests; the current screen limits the maximum native window width. Windows / Linux runtime behavior has not been verified.

Native format v15 and web saveVersion 15 identify their respective formats, and development supports the current native format. Web import constructs fresh state with new-page load semantics, preserving current progress until confirmation. Fully offline HODL prices, disabled features, upstream offline settlements that cannot advance, and the zero-kitten loadout error boundary are documented in [compatibility coverage](docs/compatibility.md).

## eframe frontend

The workspace includes the independent `kitten-eframe` crate alongside core and TUI, reusing `kitten-core` state, actions, and saves. Resources stay on the right; the center displays 2–4 columns according to available width, with Auto / 2 / 3 / 4 choices. The tab selector always opens the first central column as the main browsing area. Prefix buttons in the left tab list provide pinning to column 2, 3, or 4, moving a pin, and unpinning. Pinned columns are independent of ordinary tab selection. Locked entries show unlock conditions, and columns retain independent scroll and filter state. Pins in hidden columns remain configured and reappear as width permits.

GUI pin constraints: unpinned prefixes display `[▽]`, pinned prefixes display `[📌]`, and menus identify the destination column. Prefixes occupy a fixed-width left-aligned column; tab titles occupy another left-aligned column. Layout does not depend on Unicode display widths. A pinned tab cannot be selected for column 1, while its prefix button remains active. Pinning the same tab elsewhere moves its pin. Pinning the current main tab selects another available unpinned tab; when none exists, the main column shows a selection prompt. Unpinning makes the tab selectable for column 1. Pin markers and selection state derive from column configuration.

Building cards have three rows: name / quantity, purchase / sale, and cost / queue. Quantity, sale, and queue controls align right. Shared cost rows divide the available width equally among resources and use each resource's stock / price ratio as its text background, capped at 100%. Text wraps within each resource column. Applicable `⚙` menus expose active counts, automation, and stage changes. Hunting, festivals, trade, transformations, and Loadouts group their buttons by domain, and actions carry explicit quantities.

Pin state is indicated by the prefix icon; pinned tab titles retain their normal color. GUI text styles use the Hack monospace font embedded as a static asset, with bundled symbol fallbacks. The `ⓘ` button beside an entry title opens its details in a tooltip without expanding the card. Long content scrolls; clicking the button again, clicking outside, or pressing Esc closes it.

The GUI's Settings page provides a Theme selector that applies Retro Futurism, Pixel Art, HUD / Sci-Fi FUI, Neubrutalism, Data-Dense Dashboard, or Nature Distilled immediately and saves the choice in the GUI preferences sidecar. Retro Futurism uses cyan and magenta accents, static title glow, a perspective grid floor, and faint card scanlines. Pixel Art uses hard borders and shadows, yellow and green accents, and embedded Press Start 2P headings. HUD / Sci-Fi FUI uses thin cyan frames, corner brackets, and a background grid. Neubrutalism uses charcoal surfaces, yellow highlights, pale outlines, and hard shadows. Data-Dense Dashboard uses dark slate panels, thin dividers, and blue action buttons. Nature Distilled uses dark bark surfaces, sage and terracotta accents, and subtle fibers. All six share numbered sections, resource capacity meters, card geometry, and game actions. Resources and buildings have small Unicode icons and colors defined by type, displayed alongside English names. Bundled fonts cover the symbols; names and colors remain available when a particular glyph is unavailable. All six themes use dark visuals, and resource and building colors are shared across themes. Icons and colors are frontend presentation metadata, dispatched statically by Resource / Building enums and current building stages. Shared core supplies game meaning and state.

GUI usability includes per-column search counts, clear actions, empty states, automatic filter clearing when a column changes its page, and visible keyboard focus. Ctrl/Cmd+F searches the active column and Alt+1–4 focuses a visible column. Pin menus identify destination columns hidden at the current width. The resource sidebar provides search, net-loss and 90%-capacity filters, and persistent favorites that remain visible at zero balance. Availability details report native purchase gates, shortages and capacity limits through the existing information tooltip. Information and controls icons have 24-point click targets. Action batch appears beside Religion and Time content with its scope stated; fixed-quantity buttons retain their exact operations.

Bulk confirmation dialogs include a snapshot of exact operation counts and net inventory changes calculated by native execution on an isolated clone. Confirmation uses current game state and the existing confirmation preference. Sales above 10,000 units display exact quantity without an inventory simulation to keep the UI responsive.

GUI visual hierarchy uses embedded Hack Bold for names and primary quantities, quieter card borders, raised popup surfaces, and distinct focus outlines across all six dark themes. Resource rows use two text lines; all visible resources show bounded real-tick inventory trends. Supported buildings show one current base-effect contribution and crafting shows output per operation. Successful manual actions receive a 150 ms local outline and changed-resource underline. New unlocks show transient NEW markers; Settings can reduce motion. The event log includes a compact live queue summary, and the calendar includes season and weather symbols. These frontend projections share native queries and preserve rule timing.

Domain tabs show discovered primary resources above their card lists. Each clickable single-line overview combines stock/capacity, per-second net rate, capacity fill, and observed inventory history. Expanded details use typed traces of the native production formula, with production/consumption lanes, bonus and penalty stages, and explicit cached-versus-projected values. Expansion state belongs to each column/page/resource and scrolls with its tab.

Quantity choices display native All/Fill counts with separate Sell and Queue labels. Job cards show assigned totals with embedded kitten indicators and grouped +1/+5 and -1/-5 buttons. Resource quantities share two-decimal K/M/B/T/P formatting, followed by scientific notation for larger magnitudes. Signed and colored capped-resource horizons estimate wall time from the current flow and production cadence, including acceleration and Temporal Flux spending.
