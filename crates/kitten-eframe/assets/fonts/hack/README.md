# Hack

Unmodified `Hack-Regular.ttf` and `Hack-Bold.ttf`, version 3.003 (`3114f1256` release).
Copyright 2018 Source Foundry Authors; Copyright 2003 Bitstream, Inc.
The MIT and Bitstream Vera licenses are included in [LICENSE.txt](LICENSE.txt).

- Font project: [Source Foundry / Hack](https://github.com/source-foundry/Hack/tree/v3.003)
- Regular source: [egui 0.33.3 bundled fonts](https://github.com/emilk/egui/tree/0.33.3/crates/epaint_default_fonts/fonts)
- Bold source: [official Hack v3.003 TTF](https://github.com/source-foundry/Hack/blob/v3.003/build/ttf/Hack-Bold.ttf)
- Regular SHA-256: `15f55cc0c85a2988d2b4b3a8cdb5d77fdfbaf319e1bb5309d725db9818fb7125`
- Bold SHA-256: `5bbf531eff7f8a0c2559c9a0656718e2828a012a9b1f60b5f54006d59a4de8d4`
- License SHA-256: `47c0cccbeec7e8614548cc485588b28149e7874188df5f41b36efebcee285c87`

The GUI embeds both assets with `include_bytes!`. Regular is the default for all text
styles; the `Strong` named family uses Bold for names and primary numbers.
Noto Sans Symbols, Noto Sans Symbols 2 and egui's bundled fonts supply symbol fallbacks.
