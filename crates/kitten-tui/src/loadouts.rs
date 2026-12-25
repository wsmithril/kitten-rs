use crate::app::Entry;
use kitten_core::{Action, Game};

pub struct Rename {
    pub original: kitten_core::loadouts::LoadoutTitle,
    pub index: usize,
    pub input: String,
    pub error: Option<String>,
}

pub fn entries(game: &Game) -> Vec<Entry> {
    let mut rows = vec![
        Entry {
            label: "Save current assignment as a new loadout".into(),
            details: "Capture current job weights, engineer specializations and leader preference."
                .into(),
            action: Some(Action::CreateLoadout),
            ready: true,
        },
        Entry {
            label: "Show / hide default loadouts".into(),
            details: "Add the default templates, or hide the current default templates.".into(),
            action: Some(Action::ToggleDefaultLoadouts),
            ready: true,
        },
        Entry {
            label: "Delete all loadouts…".into(),
            details: "Delete every saved loadout and default template. Confirmation is required."
                .into(),
            action: Some(Action::DeleteAllLoadouts),
            ready: true,
        },
    ];
    for (index, loadout) in game.village.loadouts.entries.iter().enumerate() {
        let jobs_total: u64 = loadout
            .jobs
            .iter()
            .map(|entry| u64::from(entry.weight))
            .sum();
        let crafts_total: u64 = loadout
            .engineers
            .iter()
            .map(|entry| u64::from(entry.weight))
            .sum();
        let mut details = format!(
            "{}\nOrigin: {:?}\n",
            loadout.title.display_lossy(),
            loadout.origin
        );
        if let Some(leader) = loadout.leader {
            details.push_str(&format!(
                "Leader: {} | job: {}\n",
                leader.aptitude.label(),
                leader.job.map_or("Any", |job| job.label())
            ));
        }
        if jobs_total > 0 {
            details.push_str("\nJobs:\n");
            for job in &loadout.jobs {
                if job.weight > 0 {
                    details.push_str(&format!(
                        "{}: {:.2}%\n",
                        job.job.label(),
                        f64::from(job.weight) / jobs_total as f64 * 100.0
                    ));
                }
            }
        }
        if crafts_total > 0 {
            details.push_str("\nEngineers:\n");
            for craft in &loadout.engineers {
                if craft.weight > 0 {
                    details.push_str(&format!(
                        "{}: {:.2}%\n",
                        craft.craft.resource().label(),
                        f64::from(craft.weight) / crafts_total as f64 * 100.0
                    ));
                }
            }
        }
        details.push_str("\nEnter Apply | u Update | n Rename | f Pin\nDelete Remove | D Delete all | L Pinned shortcuts");
        rows.push(Entry {
            label: format!(
                "{}{}{}",
                if game.village.loadouts.selected == Some(index) {
                    "> "
                } else {
                    ""
                },
                loadout.title.display_lossy(),
                if loadout.pinned { " [pinned]" } else { "" }
            ),
            details,
            action: Some(Action::ApplyLoadout(index)),
            ready: true,
        });
    }
    rows
}
pub fn pinned(game: &Game) -> Vec<(usize, String)> {
    game.village
        .loadouts
        .entries
        .iter()
        .enumerate()
        .filter(|(_, entry)| entry.pinned)
        .map(|(index, entry)| (index, entry.title.display_lossy()))
        .collect()
}
