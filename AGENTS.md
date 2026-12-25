# Rust porting rules

- Preserve the fixed hosted alpha baseline and its rule timing. The core stays independent of the TUI.
- Before implementing a system, identify the meaning, valid states, lifetime and update timing of each field from the archived source. Record representation decisions in `docs/rust-model.md`.
- Use domain structs for fixed data, enums for finite alternatives, and typed bitmaps for boolean ID sets. Keep counters and progress in their own domain state.
- Share behavior through capability traits with matching domain meaning. Keep unlock queries separate from purchase counts, and purchase, crafting, travel and challenge transitions as distinct operations.
- Model each system's state independently; a universal `ItemState` or a property bag must not supply fields that have unrelated meanings across systems.
- Port callbacks to typed Rust behavior and enum dispatch; keep callback names and runtime property probing at the reference tooling boundary.
- Use `Option` or an explicit enum for absence and special states. Represent zero production as an empty collection. Classify effects with typed metadata.
- Upstream field names and naming conventions belong at the import boundary. Native rules use domain names and typed queries. Static import DTOs may share the upstream schema.
- Keep genuinely sparse collections, such as `BTreeMap<Effect, f64>`. Choose collections from their semantics and access patterns.
- Characterize new rules against the archived JavaScript engine. Cover validation and persistence for new state. Keep existing numerical and terminal regression checks passing.
- Development saves support the current format. Preserve invalid files, backups, locks and atomic writes.
