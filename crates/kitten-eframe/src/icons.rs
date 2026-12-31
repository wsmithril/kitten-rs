use eframe::egui::{Color32, FontId, RichText, Ui};
use kitten_core::{Building, Resource, content::BuildingStage};

pub fn configure_fonts(ctx: &eframe::egui::Context) {
    let mut fonts = eframe::egui::FontDefinitions::default();
    fonts.font_data.insert(
        "Hack".to_owned(),
        std::sync::Arc::new(eframe::egui::FontData::from_static(include_bytes!(
            "../assets/fonts/hack/Hack-Regular.ttf"
        ))),
    );
    fonts.font_data.insert(
        "HackBold".to_owned(),
        std::sync::Arc::new(eframe::egui::FontData::from_static(include_bytes!(
            "../assets/fonts/hack/Hack-Bold.ttf"
        ))),
    );
    fonts.font_data.insert(
        "PressStart2P".to_owned(),
        std::sync::Arc::new(eframe::egui::FontData::from_static(include_bytes!(
            "../assets/fonts/press-start-2p/PressStart2P-Regular.ttf"
        ))),
    );
    fonts.font_data.insert(
        "NotoSansSymbols".to_owned(),
        std::sync::Arc::new(eframe::egui::FontData::from_static(include_bytes!(
            "../assets/fonts/noto-sans-symbols/NotoSansSymbols-Regular.ttf"
        ))),
    );
    fonts.font_data.insert(
        "NotoSansSymbols2".to_owned(),
        std::sync::Arc::new(eframe::egui::FontData::from_static(include_bytes!(
            "../assets/fonts/noto-sans-symbols-2/NotoSansSymbols2-Regular.ttf"
        ))),
    );
    let monospace = fonts
        .families
        .entry(eframe::egui::FontFamily::Monospace)
        .or_default();
    monospace.extend(["NotoSansSymbols", "NotoSansSymbols2"].map(str::to_owned));
    let monospace = monospace.clone();
    let mut strong = vec!["HackBold".to_owned()];
    strong.extend(monospace.iter().cloned());
    fonts
        .families
        .insert(eframe::egui::FontFamily::Name("Strong".into()), strong);
    let mut pixel = [
        "PressStart2P",
        "Hack",
        "NotoSansSymbols",
        "NotoSansSymbols2",
    ]
    .map(str::to_owned)
    .to_vec();
    for fallback in &monospace {
        if !pixel.contains(fallback) {
            pixel.push(fallback.clone());
        }
    }
    fonts
        .families
        .insert(eframe::egui::FontFamily::Name("Pixel".into()), pixel);
    fonts
        .families
        .insert(eframe::egui::FontFamily::Proportional, monospace);
    ctx.set_fonts(fonts);
    ctx.all_styles_mut(|style| {
        for font in style.text_styles.values_mut() {
            font.family = eframe::egui::FontFamily::Monospace;
        }
    });
}

pub fn strong(text: impl Into<String>) -> RichText {
    RichText::new(text).family(eframe::egui::FontFamily::Name("Strong".into()))
}

pub fn worker_texture(ctx: &eframe::egui::Context) -> eframe::egui::TextureHandle {
    let id = eframe::egui::Id::new("worker-kitten-texture");
    if let Some(texture) = ctx.data(|data| data.get_temp::<eframe::egui::TextureHandle>(id)) {
        return texture;
    }
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../assets/app-icon.png"))
        .expect("Embedded kitten icon is valid PNG");
    let image = eframe::egui::ColorImage::from_rgba_unmultiplied(
        [icon.width as usize, icon.height as usize],
        &icon.rgba,
    );
    let texture = ctx.load_texture("Worker kitten", image, eframe::egui::TextureOptions::LINEAR);
    ctx.data_mut(|data| data.insert_temp(id, texture.clone()));
    texture
}

#[derive(Clone, Copy)]
pub struct Emblem {
    pub glyph: &'static str,
    pub color: Color32,
}
const GREEN: Color32 = Color32::from_rgb(135, 245, 176);
const GOLD: Color32 = Color32::from_rgb(255, 215, 0);
const BLUE: Color32 = Color32::from_rgb(111, 221, 255);
const PURPLE: Color32 = Color32::from_rgb(209, 163, 255);
const RED: Color32 = Color32::from_rgb(255, 61, 139);
const SILVER: Color32 = Color32::from_rgb(199, 222, 237);
const BROWN: Color32 = Color32::from_rgb(237, 193, 150);

pub fn resource(id: Resource) -> Emblem {
    use Resource::*;
    let (glyph, color) = match id {
        Catnip => ("♧", GREEN),
        Wood => ("♣", BROWN),
        Science => ("⚗", BLUE),
        Minerals => ("◆", SILVER),
        Coal => ("⬟", SILVER),
        Iron => ("⚒", SILVER),
        Titanium => ("⬡", BLUE),
        Gold => ("●", GOLD),
        Oil => ("◕", BROWN),
        Uranium => ("☢", GREEN),
        Unobtainium => ("◇", PURPLE),
        Antimatter => ("⊖", PURPLE),
        Manpower => ("⚑", GOLD),
        Culture => ("♫", RED),
        Faith => ("☀", GOLD),
        Kittens => ("☻", GREEN),
        Zebras => ("▥", SILVER),
        Starchart => ("✧", BLUE),
        TemporalFlux => ("⌛", BLUE),
        Gflops => ("▣", BLUE),
        Hashrates => ("⌘", GREEN),
        Furs => ("≋", BROWN),
        Ivory => ("♜", GOLD),
        Spice => ("✿", RED),
        Unicorns => ("♘", GREEN),
        Alicorn => ("♞", BLUE),
        Necrocorn => ("☠", PURPLE),
        Tears => ("♦", BLUE),
        Karma => ("☯", GREEN),
        Paragon => ("★", GOLD),
        BurnedParagon => ("✹", RED),
        TimeCrystal => ("❖", BLUE),
        Sorrow => ("☂", PURPLE),
        Relic => ("⚱", GOLD),
        Void => ("◌", PURPLE),
        ElderBox => ("▣", PURPLE),
        WrappingPaper => ("▧", RED),
        Blackcoin => ("◉", GOLD),
        Bloodstone => ("♦", RED),
        TMythril => ("✥", GREEN),
        Beam => ("━", BROWN),
        Slab => ("▰", SILVER),
        Plate => ("▱", SILVER),
        Steel => ("═", BLUE),
        Concrate => ("▦", SILVER),
        Gear => ("⚙", SILVER),
        Alloy => ("⬢", GOLD),
        Eludium => ("❖", GREEN),
        Scaffold => ("╬", BROWN),
        Ship => ("⚓", BLUE),
        Tanker => ("▰", BLUE),
        Kerosene => ("♨", RED),
        Plastic => ("▱", BLUE),
        Microchip => ("▣", GREEN),
        Parchment => ("▤", BROWN),
        Manuscript => ("✎", BROWN),
        Compedium => ("▣", GOLD),
        Blueprint => ("▦", BLUE),
        Thorium => ("☢", BLUE),
        Megalith => ("▥", PURPLE),
    };
    Emblem { glyph, color }
}
pub fn building(id: Building, stage: BuildingStage) -> Emblem {
    use Building::*;
    let (glyph, color) = match (id, stage) {
        (Pasture, BuildingStage::Upgraded) => ("☀", GOLD),
        (Aqueduct, BuildingStage::Upgraded) => ("≋", BLUE),
        (Warehouse, BuildingStage::Upgraded) => ("↟", BLUE),
        (Library, BuildingStage::Upgraded) => ("▣", BLUE),
        (Amphitheatre, BuildingStage::Upgraded) => ("▣", PURPLE),
        (Field, _) => ("♧", GREEN),
        (Hut, _) => ("⌂", BROWN),
        (Library, _) => ("▤", BLUE),
        (Barn, _) => ("▥", BROWN),
        (Pasture, _) => ("♧", GREEN),
        (Aqueduct, _) => ("≋", BLUE),
        (LogHouse, _) => ("⌂", BROWN),
        (Mansion, _) => ("♜", GOLD),
        (Academy, _) => ("⚑", BLUE),
        (Observatory, _) => ("✧", BLUE),
        (Biolab, _) => ("⚗", GREEN),
        (Warehouse, _) => ("▣", BROWN),
        (Harbor, _) => ("⚓", BLUE),
        (Mine, _) => ("⚒", SILVER),
        (Quarry, _) => ("◆", SILVER),
        (Smelter, _) => ("♨", RED),
        (Calciner, _) => ("♨", GOLD),
        (Steamworks, _) => ("⚙", SILVER),
        (Magneto, _) => ("∩", RED),
        (LumberMill, _) => ("♣", BROWN),
        (OilWell, _) => ("◕", BROWN),
        (Workshop, _) => ("⚒", BROWN),
        (Factory, _) => ("⚙", SILVER),
        (Reactor, _) => ("☢", GREEN),
        (Accelerator, _) => ("⊕", PURPLE),
        (Tradepost, _) => ("⚖", GOLD),
        (Mint, _) => ("●", GOLD),
        (Brewery, _) => ("♨", GOLD),
        (Amphitheatre, _) => ("♫", RED),
        (Chapel, _) => ("†", GOLD),
        (Temple, _) => ("☀", GOLD),
        (UnicornPasture, _) => ("♘", GREEN),
        (Ziggurat, _) => ("△", PURPLE),
        (Chronosphere, _) => ("⌛", BLUE),
        (AiCore, _) => ("▣", PURPLE),
        (ZebraOutpost, _) => ("⚑", SILVER),
        (ZebraWorkshop, _) => ("⚒", SILVER),
        (ZebraForge, _) => ("♨", SILVER),
        (StasisPod, _) => ("◫", BLUE),
        (IvoryTemple, _) => ("♜", GOLD),
    };
    Emblem { glyph, color }
}
pub fn show(ui: &mut Ui, emblem: Emblem) {
    let glyph = if ui.fonts_mut(|fonts| fonts.has_glyphs(&FontId::proportional(16.0), emblem.glyph))
    {
        emblem.glyph
    } else {
        "*"
    };
    ui.label(RichText::new(glyph).color(emblem.color));
}

pub fn space(id: kitten_core::content::SpaceBuilding) -> Emblem {
    use kitten_core::content::SpaceBuilding::*;
    let (glyph, color) = match id {
        SpaceElevator => ("↟", SILVER),
        Sattelite => ("✧", BLUE),
        SpaceStation => ("⌂", BLUE),
        MoonOutpost => ("⚑", SILVER),
        MoonBase => ("⌂", SILVER),
        PlanetCracker => ("⚒", GOLD),
        Hydrofracturer => ("≋", BLUE),
        SpiceRefinery => ("✿", RED),
        ResearchVessel => ("⚗", BLUE),
        OrbitalArray => ("⊕", BLUE),
        Sunlifter => ("☀", GOLD),
        ContainmentChamber => ("⊖", PURPLE),
        Heatsink => ("❄", BLUE),
        Sunforge => ("♨", GOLD),
        Cryostation => ("❄", SILVER),
        SpaceBeacon => ("⚑", PURPLE),
        TerraformingStation => ("♧", GREEN),
        Hydroponics => ("≋", GREEN),
        HrHarvester => ("◌", PURPLE),
        NavigationRelay => ("↗", BLUE),
        SpaceShuttle => ("↟", BLUE),
        Entangler => ("∞", PURPLE),
        Tectonic => ("◆", GOLD),
        MoltenCore => ("♨", RED),
    };
    Emblem { glyph, color }
}
pub fn time(id: kitten_core::time::TimeUpgrade) -> Emblem {
    use kitten_core::{
        content::{ChronoforgeUpgrade as C, VoidUpgrade as V},
        time::TimeUpgrade,
    };
    let (glyph, color) = match id {
        TimeUpgrade::Chronoforge(id) => match id {
            C::TemporalBattery => ("▣", BLUE),
            C::BlastFurnace => ("♨", RED),
            C::TimeBoiler => ("♨", GOLD),
            C::ControlledDelay => ("⌛", BLUE),
            C::TemporalAccelerator => ("↠", BLUE),
            C::TemporalImpedance => ("⊣", PURPLE),
            C::RessourceRetrieval => ("↺", GREEN),
            C::TemporalPress => ("⚙", SILVER),
        },
        TimeUpgrade::VoidSpace(id) => match id {
            V::Cryochambers => ("❄", BLUE),
            V::UsedCryochambers => ("▧", SILVER),
            V::VoidHoover => ("◌", PURPLE),
            V::VoidRift => ("◇", PURPLE),
            V::Chronocontrol => ("⌛", GOLD),
            V::VoidResonator => ("≋", PURPLE),
        },
    };
    Emblem { glyph, color }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn worker_kittens_share_the_embedded_icon_texture() {
        let ctx = eframe::egui::Context::default();
        let first = worker_texture(&ctx);
        let second = worker_texture(&ctx);
        assert_eq!(first.id(), second.id());
        assert!(first.size().into_iter().all(|dimension| dimension > 0));
    }

    #[test]
    fn every_resource_and_building_has_an_icon_and_readable_dark_theme_color() {
        let ctx = eframe::egui::Context::default();
        configure_fonts(&ctx);
        let emblems = Resource::ALL
            .into_iter()
            .map(resource)
            .chain(Building::ALL.into_iter().flat_map(|id| {
                [
                    building(id, BuildingStage::Base),
                    building(id, BuildingStage::Upgraded),
                ]
            }))
            .chain(
                kitten_core::content::SpaceBuilding::ALL
                    .into_iter()
                    .map(space),
            )
            .chain(
                kitten_core::content::ChronoforgeUpgrade::ALL
                    .into_iter()
                    .map(|id| time(kitten_core::time::TimeUpgrade::Chronoforge(id))),
            )
            .chain(
                kitten_core::content::VoidUpgrade::ALL
                    .into_iter()
                    .map(|id| time(kitten_core::time::TimeUpgrade::VoidSpace(id))),
            )
            .collect::<Vec<_>>();
        let _ = ctx.run(Default::default(), |ctx| {
            for emblem in &emblems {
                assert!(!emblem.glyph.is_empty());
                assert!(
                    ctx.fonts_mut(
                        |fonts| fonts.has_glyphs(&FontId::proportional(16.0), emblem.glyph)
                    ),
                    "Missing {}",
                    emblem.glyph
                );
                let c = emblem.color;
                assert!(u16::from(c.r()) + u16::from(c.g()) + u16::from(c.b()) >= 400);
            }
        });
    }
    #[test]
    fn configured_fonts_cover_the_ui_controls() {
        let ctx = eframe::egui::Context::default();
        configure_fonts(&ctx);
        let _ = ctx.run(Default::default(), |ctx| {
            for glyph in "[▽][📌]ⓘ⚙☆★☘☀❧❄♨".chars() {
                assert!(
                    ctx.fonts_mut(|fonts| fonts.has_glyph(&FontId::proportional(16.0), glyph)),
                    "Missing {glyph}"
                );
            }
        });
    }
    #[test]
    fn pixel_headings_use_fixed_width_letters_and_symbol_fallbacks() {
        let ctx = eframe::egui::Context::default();
        configure_fonts(&ctx);
        let _ = ctx.run(Default::default(), |ctx| {
            let font = FontId::new(12.0, eframe::egui::FontFamily::Name("Pixel".into()));
            ctx.fonts_mut(|fonts| {
                let width = fonts.glyph_width(&font, 'i');
                for character in "Wi0123456789[]".chars() {
                    assert_eq!(fonts.glyph_width(&font, character), width, "{character}");
                }
                assert!(fonts.has_glyphs(&font, "KITTENS GAME ⓘ ⚙ 📌"));
            });
        });
    }
    #[test]
    fn strong_text_preserves_monospace_metrics_and_symbol_fallbacks() {
        let ctx = eframe::egui::Context::default();
        configure_fonts(&ctx);
        for pixels_per_point in [1.0, 2.0] {
            ctx.set_pixels_per_point(pixels_per_point);
            let _ = ctx.run(Default::default(), |ctx| {
                ctx.fonts_mut(|fonts| {
                    let regular = FontId::monospace(16.0);
                    let bold = FontId::new(16.0, eframe::egui::FontFamily::Name("Strong".into()));
                    let width = fonts.glyph_width(&regular, 'i');
                    for character in "Catnip Field Wi0123456789[]".chars() {
                        assert_eq!(fonts.glyph_width(&bold, character), width, "{character}");
                    }
                    assert_eq!(fonts.row_height(&bold), fonts.row_height(&regular));
                    assert!(fonts.has_glyphs(&bold, "[▽][📌]ⓘ⚙☆★"));
                });
            });
        }
    }
    #[test]
    fn all_ui_text_uses_the_bundled_monospace_font() {
        use eframe::egui::FontFamily;
        let ctx = eframe::egui::Context::default();
        configure_fonts(&ctx);
        assert!(
            ctx.style()
                .text_styles
                .values()
                .all(|font| font.family == FontFamily::Monospace)
        );
        let _ = ctx.run(Default::default(), |ctx| {
            ctx.fonts_mut(|fonts| {
                for family in [FontFamily::Monospace, FontFamily::Proportional] {
                    let font = FontId::new(16.0, family);
                    let width = fonts.glyph_width(&font, 'i');
                    for character in "Wi0123456789[]".chars() {
                        assert_eq!(fonts.glyph_width(&font, character), width, "{character}");
                    }
                }
            });
        });
    }
}
