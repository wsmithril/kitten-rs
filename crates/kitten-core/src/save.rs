use crate::Game;
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

const MAX_SAVE_BYTES: u64 = 16 * 1024 * 1024;

pub const FORMAT_VERSION: u32 = 15;

pub fn default_path() -> io::Result<PathBuf> {
    save_path_from_home(std::env::var_os("HOME"))
}

fn save_path_from_home(home: Option<std::ffi::OsString>) -> io::Result<PathBuf> {
    let home = home
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .ok_or_else(|| {
            io::Error::other("HOME must name an absolute directory. Set HOME or use --save PATH.")
        })?;
    Ok(home.join(".config/kitten-rs/game.json"))
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Save<T> {
    format: String,
    version: u32,
    baseline: String,
    game: T,
}

pub fn encode(game: &Game) -> io::Result<Vec<u8>> {
    game.validate().map_err(io::Error::other)?;
    let bytes = serde_json::to_vec_pretty(&Save {
        format: "kitten-rs".to_owned(),
        version: FORMAT_VERSION,
        baseline: "alpha-1.6.1.2-r3".to_owned(),
        game,
    })
    .map_err(io::Error::other)?;
    check_size(bytes.len() as u64)?;
    Ok(bytes)
}

fn check_size(size: u64) -> io::Result<()> {
    if size > MAX_SAVE_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Save exceeds 16 MiB.",
        ));
    }
    Ok(())
}

pub fn decode(bytes: &[u8]) -> io::Result<Game> {
    check_size(bytes.len() as u64)?;
    let saved: Save<Game> = serde_json::from_slice(bytes)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    if saved.format != "kitten-rs"
        || saved.version != FORMAT_VERSION
        || saved.baseline != "alpha-1.6.1.2-r3"
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Unsupported save format, version, or game baseline.",
        ));
    }
    let game = saved.game;
    game.validate()
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    Ok(game)
}

pub fn sidecar(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    PathBuf::from(name)
}

pub fn atomic_write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(io::Error::other)?
        .as_nanos();
    let temporary = sidecar(path, &format!(".{}.{nonce}.tmp", std::process::id()));
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temporary)?;
    let result = (|| {
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&temporary, path)?;
        #[cfg(unix)]
        File::open(path.parent().unwrap_or(Path::new(".")))?.sync_all()?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result
}

pub struct SaveStore {
    path: PathBuf,
    _lock: File,
}

impl SaveStore {
    pub fn open(path: &Path) -> io::Result<Self> {
        let parent = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        fs::create_dir_all(parent)?;
        let name = path
            .file_name()
            .ok_or_else(|| io::Error::other("A save filename is required."))?;
        let path = parent.canonicalize()?.join(name);
        let lock = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(sidecar(&path, ".lock"))?;
        lock.try_lock().map_err(|error| {
            io::Error::other(format!(
                "Save is already in use or cannot be locked: {error}"
            ))
        })?;
        Ok(Self { path, _lock: lock })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn load(&self) -> io::Result<Game> {
        match self.read() {
            Ok(bytes) => decode(&bytes),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Game::default()),
            Err(error) => Err(error),
        }
    }

    fn read(&self) -> io::Result<Vec<u8>> {
        check_size(fs::metadata(&self.path)?.len())?;
        fs::read(&self.path)
    }

    pub fn save(&self, game: &Game) -> io::Result<()> {
        let bytes = encode(game)?;
        match self.read() {
            Ok(previous) => {
                decode(&previous)?;
                atomic_write(&sidecar(&self.path, ".bak"), &previous)?;
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
        atomic_write(&self.path, &bytes)
    }

    pub fn save_replacement(&self, current: &Game, replacement: &Game) -> io::Result<()> {
        encode(replacement)?;
        self.save(current)?;
        self.save(replacement)
    }

    pub fn save_at(&self, game: &Game, now_ms: u64) -> io::Result<()> {
        self.save(&snapshot_at(game, now_ms))
    }

    pub fn save_replacement_at(
        &self,
        current: &Game,
        replacement: &Game,
        now_ms: u64,
    ) -> io::Result<()> {
        self.save_replacement(
            &snapshot_at(current, now_ms),
            &snapshot_at(replacement, now_ms),
        )
    }
}

pub(crate) fn snapshot_at(game: &Game, now_ms: u64) -> Game {
    let mut snapshot = game.clone();
    snapshot.time.last_update_ms = Some(
        game.time
            .pause_started_ms
            .filter(|time| *time != 0)
            .unwrap_or(now_ms),
    );
    snapshot.items.chronoforge[crate::content::ChronoforgeUpgrade::BlastFurnace as usize]
        .automation = Some(false);
    snapshot
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Action, Resource};

    #[test]
    fn default_save_uses_the_home_config_directory() {
        assert_eq!(
            save_path_from_home(Some("/users/kitten home".into())).unwrap(),
            PathBuf::from("/users/kitten home/.config/kitten-rs/game.json")
        );
        for home in [None, Some("".into()), Some("relative/home".into())] {
            assert!(save_path_from_home(home).is_err());
        }
    }

    #[test]
    fn runtime_save_records_the_clock_and_stops_only_the_saved_furnace() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("game.json");
        let store = SaveStore::open(&path).unwrap();
        let mut game = Game::default();
        let furnace = crate::content::ChronoforgeUpgrade::BlastFurnace as usize;
        game.items.chronoforge[furnace].automation = Some(true);
        game.time.last_update_ms = Some(100);
        store.save_at(&game, 200).unwrap();
        let loaded = store.load().unwrap();
        assert_eq!(loaded.time.last_update_ms, Some(200));
        assert_eq!(loaded.items.chronoforge[furnace].automation, Some(false));
        assert_eq!(game.items.chronoforge[furnace].automation, Some(true));
        assert_eq!(game.time.last_update_ms, Some(100));

        game.paused = true;
        game.time.pause_started_ms = Some(150);
        let replacement = Game::default();
        store.save_replacement_at(&game, &replacement, 300).unwrap();
        assert_eq!(store.load().unwrap().time.last_update_ms, Some(300));
        let backup = decode(&fs::read(sidecar(&path, ".bak")).unwrap()).unwrap();
        assert_eq!(backup.time.last_update_ms, Some(150));
        assert_eq!(backup.time.pause_started_ms, Some(150));
        assert_eq!(backup.items.chronoforge[furnace].automation, Some(false));
        assert_eq!(game.time.last_update_ms, Some(100));
    }

    #[test]
    fn round_trip_and_backup_preserve_progress() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("game.json");
        let store = SaveStore::open(&path).unwrap();
        let mut game = store.load().unwrap();
        store.save(&game).unwrap();
        game.execute(Action::Gather, &mut || 0.5).unwrap();
        store.save(&game).unwrap();
        assert_eq!(store.load().unwrap(), game);
        assert_eq!(
            decode(&fs::read(sidecar(&path, ".bak")).unwrap()).unwrap(),
            Game::default()
        );
        assert!(SaveStore::open(&path).is_err());
        drop(store);
        assert!(SaveStore::open(&path).is_ok());
    }

    #[test]
    fn replacement_backs_up_the_exact_current_run_and_preserves_invalid_input() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("game.json");
        let store = SaveStore::open(&path).unwrap();
        let mut current = Game::default();
        store.save(&current).unwrap();
        current.execute(Action::Gather, &mut || 0.5).unwrap();
        let mut replacement = Game::default();
        replacement.resources[Resource::Paragon].amount = 10.0;
        store.save_replacement(&current, &replacement).unwrap();
        assert_eq!(store.load().unwrap(), replacement);
        let backup = fs::read(sidecar(&path, ".bak")).unwrap();
        assert_eq!(decode(&backup).unwrap(), current);

        let before = fs::read(&path).unwrap();
        let mut invalid = current.clone();
        invalid.resources[Resource::Catnip].amount = f64::NAN;
        assert!(store.save_replacement(&current, &invalid).is_err());
        assert_eq!(fs::read(&path).unwrap(), before);
        assert_eq!(fs::read(sidecar(&path, ".bak")).unwrap(), backup);

        fs::write(&path, b"{broken").unwrap();
        assert!(store.save_replacement(&current, &replacement).is_err());
        assert_eq!(fs::read(&path).unwrap(), b"{broken");
        assert_eq!(fs::read(sidecar(&path, ".bak")).unwrap(), backup);
    }

    #[test]
    fn oversized_encoded_state_cannot_replace_a_readable_save() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("game.json");
        let store = SaveStore::open(&path).unwrap();
        let mut game = Game::default();
        store.save(&game).unwrap();
        let previous = fs::read(&path).unwrap();
        let mut kitten = crate::Kitten::from_seed(crate::KittenId(0), 1);
        kitten.name = "A".repeat(100);
        kitten.surname = "B".repeat(100);
        for id in 0..40000 {
            kitten.id = crate::KittenId(id);
            if id < 20000 {
                game.village.kittens.push(kitten.clone());
            } else {
                game.challenges.reserves.kittens.push(kitten.clone());
            }
        }
        game.village.next_kitten_id = 40000;
        game.validate().unwrap();
        let error = store.save(&game).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::InvalidData);
        assert!(error.to_string().contains("16 MiB"));
        assert_eq!(fs::read(&path).unwrap(), previous);
        assert!(!sidecar(&path, ".bak").exists());
        assert_eq!(store.load().unwrap(), Game::default());
    }

    #[test]
    fn invalid_and_future_saves_keep_the_original_bytes() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("game.json");
        let store = SaveStore::open(&path).unwrap();
        for bytes in [b"{broken".to_vec(), {
            let mut save: serde_json::Value =
                serde_json::from_slice(&encode(&Game::default()).unwrap()).unwrap();
            save["version"] = (FORMAT_VERSION + 1).into();
            serde_json::to_vec(&save).unwrap()
        }] {
            fs::write(&path, &bytes).unwrap();
            assert!(store.load().is_err());
            assert!(store.save(&Game::default()).is_err());
            assert_eq!(fs::read(&path).unwrap(), bytes);
        }
    }

    #[test]
    fn failed_replacement_preserves_the_previous_file() {
        let directory = tempfile::tempdir().unwrap();
        let destination = directory.path().join("occupied");
        fs::create_dir(&destination).unwrap();
        fs::write(destination.join("original"), b"keep").unwrap();
        assert!(atomic_write(&destination, b"new").is_err());
        assert_eq!(fs::read(destination.join("original")).unwrap(), b"keep");
        assert_eq!(fs::read_dir(directory.path()).unwrap().count(), 1);
    }

    #[test]
    fn invalid_game_state_cannot_be_written() {
        let mut game = Game::default();
        game.resources[Resource::Catnip].amount = f64::NAN;
        assert!(encode(&game).is_err());
        game.resources[Resource::Catnip].amount = -1.0;
        assert!(encode(&game).is_err());
        let mut save: serde_json::Value =
            serde_json::from_slice(&encode(&Game::default()).unwrap()).unwrap();
        save["game"]["calendar"]["day"] = 100.into();
        assert!(decode(&serde_json::to_vec(&save).unwrap()).is_err());
        save["game"]["calendar"]["day"] = 0.into();
        save["game"]["future_progress"] = true.into();
        assert!(decode(&serde_json::to_vec(&save).unwrap()).is_err());
    }

    #[test]
    fn capacities_round_trip_and_reject_invalid_limits() {
        let mut game = Game::default();
        for capacity in [None, Some(123.5)] {
            game.resources[Resource::Wood].capacity = capacity;
            assert_eq!(decode(&encode(&game).unwrap()).unwrap(), game);
        }
        for capacity in [0.0, -1.0, f64::INFINITY, f64::NEG_INFINITY, f64::NAN] {
            game.resources[Resource::Wood].capacity = Some(capacity);
            assert!(encode(&game).is_err(), "{capacity}");
        }
        let mut saved: serde_json::Value =
            serde_json::from_slice(&encode(&Game::default()).unwrap()).unwrap();
        for capacity in [0.0, -1.0] {
            saved["game"]["resources"][Resource::Wood as usize]["capacity"] = capacity.into();
            assert!(decode(&serde_json::to_vec(&saved).unwrap()).is_err());
        }
    }

    #[test]
    fn typed_progression_and_effect_caches_are_validated() {
        use crate::content::{Effect, Upgrade};
        let mut game = Game::default();
        game.items.upgrades.researched.insert(Upgrade::MineralAxes);
        game.effects.insert(Effect::ScienceMax, 300.0);
        assert_eq!(decode(&encode(&game).unwrap()).unwrap(), game);
        game.effects.insert(Effect::ScienceMax, f64::NAN);
        assert!(encode(&game).is_err());
        let mut saved: serde_json::Value =
            serde_json::from_slice(&encode(&Game::default()).unwrap()).unwrap();
        saved["game"]["effects"]["scieneMax"] = 300.into();
        assert!(decode(&serde_json::to_vec(&saved).unwrap()).is_err());
        saved["game"]["effects"]
            .as_object_mut()
            .unwrap()
            .remove("scieneMax");
        saved["game"]["items"]
            .as_object_mut()
            .unwrap()
            .remove("upgrades");
        assert!(decode(&serde_json::to_vec(&saved).unwrap()).is_err());
    }

    #[test]
    fn fixed_state_collections_reject_incomplete_or_extra_entries() {
        let original: serde_json::Value =
            serde_json::from_slice(&encode(&Game::default()).unwrap()).unwrap();
        for field in ["resources", "buildings"] {
            for extra in [false, true] {
                let mut saved = original.clone();
                let entries = saved["game"][field].as_array_mut().unwrap();
                if extra {
                    entries.push(entries[0].clone());
                } else {
                    entries.pop();
                }
                assert!(
                    decode(&serde_json::to_vec(&saved).unwrap()).is_err(),
                    "{field}: extra={extra}"
                );
            }
        }
        let mut saved = original;
        saved["game"]["items"]["crafts"]
            .as_array_mut()
            .unwrap()
            .pop();
        assert!(decode(&serde_json::to_vec(&saved).unwrap()).is_err());
    }

    #[test]
    fn distinct_progression_states_survive_saving_and_loading() {
        use crate::content::{Challenge, ChronoforgeUpgrade, Craft, Perk, Policy, Upgrade};
        let mut game = Game::default();
        game.items.perks.researched.insert(Perk::Engeneering);
        game.items.upgrades.researched.insert(Upgrade::ALL[128]);
        game.items.policies.blocked.insert(Policy::Tradition);
        game.items.crafts[Craft::Beam as usize].unlocked = true;
        game.items.crafts[Craft::Beam as usize].progress = 0.375;
        let challenge = &mut game.items.challenges[Challenge::Anarchy as usize];
        challenge.completions = 7;
        challenge.active = true;
        let furnace = &mut game.items.chronoforge[ChronoforgeUpgrade::BlastFurnace as usize];
        furnace.count = 2;
        furnace.active = 1;
        furnace.heat = 43.5;
        furnace.delay_ticks = 11;
        furnace.automation = Some(false);
        assert_eq!(decode(&encode(&game).unwrap()).unwrap(), game);
    }

    #[test]
    fn village_caches_and_festival_resume_at_the_same_phase() {
        use crate::{Building, Job, content::Craft};
        let mut game = Game::default();
        game.buildings[Building::Hut].count = 2;
        game.buildings[Building::Hut].active = 2;
        game.resources[Resource::Catnip].amount = 1000.0;
        game.resources[Resource::Furs].amount = 0.035;
        game.calendar.day = 0.8;
        game.calendar.festival_days = 1;
        game.karma_kittens = 30.0;
        game.village.add_kitten(0).unwrap();
        game.village.kittens[0].job = Some(Job::Woodcutter);
        game.tick(&mut || 0.5);
        let mut resumed = decode(&encode(&game).unwrap()).unwrap();
        for _ in 0..21 {
            game.tick(&mut || 0.5);
            resumed.tick(&mut || 0.5);
        }
        assert_eq!(game, resumed);
        assert_eq!(game.calendar.festival_days, 0);
        assert_eq!(game.resources[Resource::Karma].amount, 3.0);
        game.village.unlocked_jobs.insert(Job::Engineer);
        game.village.kittens[0].job = Some(Job::Engineer);
        game.village.kittens[0].engineer_specialty = Some(Craft::Beam);
        assert_eq!(decode(&encode(&game).unwrap()).unwrap(), game);
    }

    #[test]
    fn invalid_village_and_pollution_state_is_rejected() {
        let original = encode(&Game::default()).unwrap();
        let saved: serde_json::Value = serde_json::from_slice(&original).unwrap();
        for (path, value) in [
            ("/game/village/happiness", serde_json::json!(0.24)),
            ("/game/village/housing_limit", serde_json::json!("invalid")),
            (
                "/game/pollution/effects/catnip_ratio",
                serde_json::json!(-0.76),
            ),
            (
                "/game/pollution/effects/arrival_slowdown",
                serde_json::json!(-1.0),
            ),
            ("/game/karma_kittens", serde_json::json!(-1.0)),
        ] {
            let mut invalid = saved.clone();
            *invalid.pointer_mut(path).unwrap() = value;
            assert!(
                decode(&serde_json::to_vec(&invalid).unwrap()).is_err(),
                "{path}"
            );
        }
    }
}
