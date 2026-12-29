use crate::model::Page;
use kitten_core::Game;
use serde::{Deserialize, Serialize};
use std::{fs, io, path::Path};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ColumnMode {
    #[default]
    Auto,
    Two,
    Three,
    Four,
}
impl ColumnMode {
    pub const ALL: [Self; 4] = [Self::Auto, Self::Two, Self::Three, Self::Four];
    pub fn label(self) -> &'static str {
        match self {
            Self::Auto => "Auto",
            Self::Two => "2",
            Self::Three => "3",
            Self::Four => "4",
        }
    }
    pub fn visible(self, width: f32) -> usize {
        let fit = (width / 290.0).floor().clamp(2.0, 4.0) as usize;
        fit.min(match self {
            Self::Auto | Self::Four => 4,
            Self::Two => 2,
            Self::Three => 3,
        })
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Preferences {
    #[serde(default)]
    pub theme: crate::theme::Theme,
    pub main: Option<Page>,
    pub pinned: [Option<Page>; 3],
    pub columns: ColumnMode,
    pub filters: [String; 4],
    #[serde(default)]
    pub resources: crate::resource_panel::ResourcePreferences,
    #[serde(default)]
    pub reduce_motion: bool,
}
impl Default for Preferences {
    fn default() -> Self {
        Self {
            theme: crate::theme::Theme::default(),
            main: Some(Page::Bonfire),
            pinned: [None; 3],
            columns: ColumnMode::Auto,
            filters: std::array::from_fn(|_| String::new()),
            resources: crate::resource_panel::ResourcePreferences::default(),
            reduce_motion: false,
        }
    }
}
impl Preferences {
    pub fn load(path: &Path) -> io::Result<Self> {
        let value = match fs::read(path) {
            Ok(bytes) if bytes.len() <= 16384 => serde_json::from_slice::<Self>(&bytes)
                .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?,
            Ok(_) => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "GUI preferences exceed 16 KiB.",
                ));
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => Self::default(),
            Err(e) => return Err(e),
        };
        let mut found = Vec::new();
        if value.pinned.iter().flatten().any(|page| {
            let duplicate = found.contains(page);
            found.push(*page);
            duplicate
        }) || value
            .main
            .is_some_and(|page| value.pinned.contains(&Some(page)))
            || value.filters.iter().any(|filter| filter.len() > 1024)
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Invalid GUI column configuration.",
            ));
        }
        value.resources.validate()?;
        Ok(value)
    }
    pub fn save(&self, path: &Path) -> io::Result<()> {
        kitten_core::save::atomic_write(
            path,
            &serde_json::to_vec_pretty(self).map_err(io::Error::other)?,
        )
    }
    pub fn normalize(&mut self, game: &Game) {
        if self
            .main
            .is_none_or(|page| !page.available(game) || self.pinned.contains(&Some(page)))
        {
            self.main = Page::ALL
                .into_iter()
                .find(|page| page.available(game) && !self.pinned.contains(&Some(*page)));
        }
    }
    pub fn select(&mut self, page: Page, game: &Game) {
        if page.available(game) && !self.pinned.contains(&Some(page)) {
            self.main = Some(page);
        }
    }
    pub fn pin(&mut self, page: Page, column: usize, game: &Game) {
        if column >= self.pinned.len() {
            return;
        }
        self.unpin(page);
        self.pinned[column] = Some(page);
        self.normalize(game);
    }
    pub fn unpin(&mut self, page: Page) {
        for slot in &mut self.pinned {
            if *slot == Some(page) {
                *slot = None;
            }
        }
    }
    pub fn page(&self, column: usize) -> Option<Page> {
        if column == 0 {
            self.main
        } else {
            self.pinned.get(column - 1).copied().flatten()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reduced_motion_is_saved_and_defaults_when_absent() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("layout.json");
        let preferences = Preferences {
            reduce_motion: true,
            ..Default::default()
        };
        preferences.save(&path).unwrap();
        assert!(Preferences::load(&path).unwrap().reduce_motion);
        let mut value = serde_json::to_value(&preferences).unwrap();
        value.as_object_mut().unwrap().remove("reduce_motion");
        fs::write(&path, serde_json::to_vec(&value).unwrap()).unwrap();
        assert!(!Preferences::load(&path).unwrap().reduce_motion);
        value["reduce_motion"] = serde_json::json!("yes");
        let bytes = serde_json::to_vec(&value).unwrap();
        fs::write(&path, &bytes).unwrap();
        assert!(Preferences::load(&path).is_err());
        assert_eq!(fs::read(&path).unwrap(), bytes);
    }

    #[test]
    fn resource_preferences_persist_and_invalid_input_is_preserved() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("layout.json");
        let mut preferences = Preferences::default();
        preferences.resources.query = "wood".to_owned();
        preferences.resources.filter = crate::resource_panel::ResourceFilter::NearCapacity;
        preferences
            .resources
            .favorites
            .toggle(kitten_core::Resource::Wood);
        preferences.save(&path).unwrap();
        let loaded = Preferences::load(&path).unwrap();
        assert_eq!(loaded.resources.query, "wood");
        assert_eq!(loaded.resources.filter, preferences.resources.filter);
        assert!(
            loaded
                .resources
                .favorites
                .contains(kitten_core::Resource::Wood)
        );
        let mut invalid = serde_json::to_value(&preferences).unwrap();
        invalid["resources"]["query"] = serde_json::json!("x".repeat(257));
        let bytes = serde_json::to_vec(&invalid).unwrap();
        fs::write(&path, &bytes).unwrap();
        assert!(Preferences::load(&path).is_err());
        assert_eq!(fs::read(&path).unwrap(), bytes);
        invalid.as_object_mut().unwrap().remove("resources");
        fs::write(&path, serde_json::to_vec(&invalid).unwrap()).unwrap();
        assert!(Preferences::load(&path).unwrap().resources.query.is_empty());
    }

    #[test]
    fn themes_round_trip_default_when_absent_and_reject_unknown_values() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("layout.json");
        let mut preferences = Preferences::default();
        for theme in crate::theme::Theme::ALL {
            preferences.theme = theme;
            preferences.save(&path).unwrap();
            assert_eq!(Preferences::load(&path).unwrap().theme, theme);
        }
        let mut legacy = serde_json::to_value(&preferences).unwrap();
        legacy.as_object_mut().unwrap().remove("theme");
        fs::write(&path, serde_json::to_vec(&legacy).unwrap()).unwrap();
        assert_eq!(
            Preferences::load(&path).unwrap().theme,
            crate::theme::Theme::RetroFuturism
        );
        legacy["theme"] = serde_json::json!("unknown_theme");
        let invalid = serde_json::to_vec(&legacy).unwrap();
        fs::write(&path, &invalid).unwrap();
        assert!(Preferences::load(&path).is_err());
        assert_eq!(fs::read(&path).unwrap(), invalid);
    }
    #[test]
    fn pins_are_unique_and_cannot_be_selected_as_the_main_tab() {
        let game = Game::default();
        let mut p = Preferences::default();
        p.pin(Page::Bonfire, 0, &game);
        assert_ne!(p.main, Some(Page::Bonfire));
        p.select(Page::Bonfire, &game);
        assert_ne!(p.main, Some(Page::Bonfire));
        p.pin(Page::Bonfire, 2, &game);
        assert_eq!(p.pinned, [None, None, Some(Page::Bonfire)]);
        p.unpin(Page::Bonfire);
        p.select(Page::Bonfire, &game);
        assert_eq!(p.main, Some(Page::Bonfire));
    }
    #[test]
    fn resizing_preserves_pins_in_hidden_columns() {
        let game = Game::default();
        let mut p = Preferences::default();
        p.pin(Page::Queue, 2, &game);
        assert_eq!(p.columns.visible(600.0), 2);
        assert_eq!(p.page(3), Some(Page::Queue));
        assert_eq!(p.columns.visible(1300.0), 4);
        assert_eq!(p.page(3), Some(Page::Queue));
        assert_eq!(ColumnMode::Two.visible(1800.0), 2);
        assert_eq!(ColumnMode::Four.visible(600.0), 2);
    }
    #[test]
    fn pinning_every_available_tab_leaves_an_empty_main_column_until_unpinned() {
        let game = Game::default();
        let mut p = Preferences::default();
        p.pin(Page::Bonfire, 0, &game);
        p.pin(Page::Queue, 1, &game);
        p.pin(Page::Settings, 2, &game);
        assert_eq!(p.main, None);
        p.unpin(Page::Bonfire);
        p.normalize(&game);
        assert_eq!(p.main, Some(Page::Bonfire));
    }
    #[test]
    fn invalid_preferences_are_preserved_and_valid_preferences_round_trip() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("layout.json");
        let mut p = Preferences::default();
        p.pin(Page::Queue, 2, &Game::default());
        p.save(&path).unwrap();
        let loaded = Preferences::load(&path).unwrap();
        assert_eq!(loaded.pinned, p.pinned);
        std::fs::write(&path, b"{broken").unwrap();
        assert!(Preferences::load(&path).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), b"{broken");
        p.pinned = [Some(Page::Queue), Some(Page::Queue), None];
        p.save(&path).unwrap();
        assert!(Preferences::load(&path).is_err());
    }
}
