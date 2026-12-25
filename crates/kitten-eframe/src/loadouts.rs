use crate::model::{CardKind, Entry};
use kitten_core::{Action, Game};

pub fn entries(game: &Game) -> Vec<Entry> {
    let mut rows = vec![
        Entry {
            title: "Save current assignment as a new loadout".into(),
            details: "Capture current job weights, engineer specializations and leader preference."
                .into(),
            kind: CardKind::Action {
                action: Action::CreateLoadout,
                ready: true,
                prices: Vec::new(),
            },
        },
        Entry {
            title: "Show / hide default loadouts".into(),
            details: "Add the default templates, or hide the current default templates.".into(),
            kind: CardKind::Action {
                action: Action::ToggleDefaultLoadouts,
                ready: true,
                prices: Vec::new(),
            },
        },
        Entry {
            title: "Delete all loadouts".into(),
            details: "Delete every saved loadout and default template. Confirmation is required."
                .into(),
            kind: CardKind::Action {
                action: Action::DeleteAllLoadouts,
                ready: true,
                prices: Vec::new(),
            },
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
        details.push_str("");
        rows.push(Entry {
            title: loadout.title.display_lossy(),
            details,
            kind: CardKind::Loadout(index),
        });
    }
    rows
}
