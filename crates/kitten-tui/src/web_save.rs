use kitten_core::{
    Game,
    interop::{WebImport, WebSaveNotice},
    save::{SaveStore, sidecar},
};
use std::{
    fs::{self, OpenOptions},
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

pub struct Preview {
    pub source: String,
    pub import: WebImport,
}
pub enum Transfer {
    ImportPath(String),
    ExportPath(String),
    Preview(Box<Preview>),
    Exported {
        path: PathBuf,
        notices: Vec<WebSaveNotice>,
    },
}
pub fn preview(game: &Game, notices: &[WebSaveNotice]) -> String {
    let mut text = format!(
        "Year {} | {} kittens\n\n",
        game.calendar.year,
        game.village.kittens.len()
    );
    for notice in notices {
        text.push_str(&format!("• {notice}\n"));
    }
    text
}
pub fn text(transfer: &Transfer) -> (&'static str, String) {
    match transfer {
        Transfer::ImportPath(path) => (
            " Import web save ",
            format!(
                "Local file containing a web export or web JSON:\n\n{path}_\n\nEnter Preview | Esc Cancel\nCurrent progress continues until replacement is confirmed."
            ),
        ),
        Transfer::ExportPath(path) => (
            " Export web save ",
            format!(
                "New local output file:\n\n{path}_\n\nEnter Export | Esc Cancel\nExisting files and local save sidecars are protected."
            ),
        ),
        Transfer::Preview(import) => (
            " Replace current run ",
            format!(
                "{}\nReplace the current run with this imported game?\nThe current run is retained in the backup.\n\nEnter / y Confirm | Esc / n Cancel",
                preview(&import.import.game, &import.import.notices)
            ),
        ),
        Transfer::Exported { path, notices } => {
            let mut text = format!("Web save exported locally to {}.\n\n", path.display());
            for notice in notices {
                text.push_str(&format!("• {notice}\n"));
            }
            text.push_str("\nEnter / Esc Close");
            (" Web save exported ", text)
        }
    }
}
pub fn read_import(path: &Path) -> io::Result<String> {
    let file = fs::File::open(path)?;
    let mut text = String::new();
    file.take(16 * 1024 * 1024 + 1).read_to_string(&mut text)?;
    if text.len() > 16 * 1024 * 1024 {
        return Err(io::Error::other("Web save exceeds 16 MiB."));
    }
    Ok(text)
}
fn resolved(path: &Path) -> io::Result<PathBuf> {
    if path.exists() {
        return path.canonicalize();
    }
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let name = path
        .file_name()
        .ok_or_else(|| io::Error::other("An export filename is required."))?;
    Ok(parent.canonicalize()?.join(name))
}
pub fn write_export(store: &SaveStore, path: &Path, data: &str) -> io::Result<()> {
    let target = resolved(path)?;
    let mut protected = vec![store.path().to_owned()];
    protected.extend(
        [".bak", ".lock", ".ui.json", ".eframe.json"]
            .into_iter()
            .map(|suffix| sidecar(store.path(), suffix)),
    );
    for path in protected {
        if target == resolved(&path)? {
            return Err(io::Error::other(
                "Export must use a separate file from the game save and its sidecars.",
            ));
        }
    }
    let mut file = OpenOptions::new().write(true).create_new(true).open(path)?;
    file.write_all(data.as_bytes())?;
    file.sync_all()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exports_protect_game_sidecars_aliases_and_existing_files() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("game.json");
        let store = SaveStore::open(&path).unwrap();
        store.save(&Game::default()).unwrap();
        let before = fs::read(&path).unwrap();
        for suffix in ["", ".bak", ".lock", ".ui.json", ".eframe.json"] {
            let target = if suffix.is_empty() {
                path.clone()
            } else {
                sidecar(&path, suffix)
            };
            assert!(write_export(&store, &target, "export").is_err());
        }
        assert!(write_export(&store, &directory.path().join("./game.json"), "export").is_err());
        #[cfg(unix)]
        {
            let alias = directory.path().join("alias");
            std::os::unix::fs::symlink(directory.path(), &alias).unwrap();
            assert!(write_export(&store, &alias.join("game.json"), "export").is_err());
            assert!(write_export(&store, &alias.join("game.json.ui.json"), "export").is_err());
        }
        let output = directory.path().join("export.txt");
        write_export(&store, &output, "valid export").unwrap();
        assert!(write_export(&store, &output, "replacement").is_err());
        assert_eq!(fs::read_to_string(output).unwrap(), "valid export");
        assert_eq!(fs::read(path).unwrap(), before);
    }
}
