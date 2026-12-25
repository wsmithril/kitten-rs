use crate::app::Entry;
use kitten_core::{Action, Game, settings::GameplaySetting};

const SETTINGS: [(GameplaySetting, &str, &str); 4] = [
    (
        GameplaySetting::Redshift,
        "Enable offline progression",
        "Advance eligible game systems using elapsed real time while offline.",
    ),
    (
        GameplaySetting::RedshiftGflops,
        "Enable offline gigaflops progression",
        "Include gigaflops in offline progression. This option can be selected independently of offline progression.",
    ),
    (
        GameplaySetting::IronWillSmelterSafety,
        "Smelter safety in Iron Will",
        "Smelters turn off at 95% max Iron in Iron Will mode.",
    ),
    (
        GameplaySetting::SkipConfirmations,
        "Skip routine confirmations",
        "Do not confirm when clearing all jobs, researching policy, upgrading buildings, or buying or selling all. Reset and other protected confirmations remain.",
    ),
];
#[derive(Clone, Copy)]
pub enum Tool {
    ImportWeb,
    ExportWeb,
}
const TOOLS: [Tool; 2] = [Tool::ImportWeb, Tool::ExportWeb];
pub fn tool(index: usize) -> Option<Tool> {
    index
        .checked_sub(SETTINGS.len())
        .and_then(|index| TOOLS.get(index))
        .copied()
}
pub fn entries(game: &Game) -> Vec<Entry> {
    let mut entries: Vec<_> = SETTINGS
        .into_iter()
        .map(|(setting, label, description)| {
            let enabled = game.setting(setting);
            Entry {
                label: format!("{label}: {}", if enabled { "On" } else { "Off" }),
                details: description.to_owned(),
                action: Some(Action::SetSetting {
                    setting,
                    enabled: !enabled,
                }),
                ready: true,
            }
        })
        .collect();
    entries.extend(TOOLS.into_iter().map(|tool| {
        let (label, details) = match tool {
            Tool::ImportWeb => (
                "Import web save…",
                "Read a local web export file, preview it, and confirm replacing the current game.",
            ),
            Tool::ExportWeb => (
                "Export web save…",
                "Write a web export to a new local file.",
            ),
        };
        Entry {
            label: label.to_owned(),
            details: details.to_owned(),
            action: None,
            ready: true,
        }
    }));
    entries
}
