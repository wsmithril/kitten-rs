# Hosted alpha and local runtime boundaries

The rules baseline is the archived hosted alpha `1.6.1.2-r3`. The JavaScript oracle fixes the host, feature flags, clock, and random input. Rust comparisons cover resources, caches, random draw counts, and operation order.

## Stalled offline settlement

The original bulk corruption routine can enter a loop that does not reduce the remaining time when particular Pact consumption leaves unconvertible Alicorns and corruption progress equals one. Rust reports a settlement failure and discards the offline operation performed on a cloned state. The game state, offline timestamp, and messages from that settlement retain their pre-settlement values.

Ordinary frames completed before the error remain committed. The caller supplies randomness; external draws consumed during a failed settlement are not rolled back.

## Local persistence

Native saves preserve runtime caches, pause state, and game state outside the displayed page using the current format version. The default path is `$HOME/.config/kitten-rs/game.json`. Both frontends share the format and file lock; each has its own layout sidecar. Encoding and decoding have a 16 MiB limit. Writes validate state first and retain the previous valid save.

Web save import and export are verified separately against the original manager fields and codecs. See the [porting plan](../PORTING_PLAN.md) for browser hosting metadata, external Blackcoin quotes, and disabled features.

## Loading web saves

Import constructs a new `Game` using the archived alpha's fresh-page loading semantics. It rebuilds runtime caches, starts at fresh frame and timer phases, and handles pause state according to web loading rules. Preview and confirmation each use independent new states. A successful confirmation saves a backup before replacing progress. Actual fresh JavaScript VMs verify this behavior. Native saves preserve their own runtime caches and pause state.

## Offline operation

The local application runs entirely offline. HODL uses the cached quote in the save, defaulting to 63918 in a new game; the simulated market uses the in-game formulas. External price feeds, cloud saves, telemetry, and hosting services are outside the runtime path. Fonts are embedded as static assets.
