use crate::model::{CardKind, Entry};
use kitten_core::{Game, settings::GameplaySetting};

pub fn entries(_game: &Game) -> Vec<Entry> {
    [
        (GameplaySetting::Redshift,"Enable offline progression","Advance eligible game systems using elapsed real time while offline."),
        (GameplaySetting::RedshiftGflops,"Enable offline gigaflops progression","Include gigaflops in offline progression. This option can be selected independently of offline progression."),
        (GameplaySetting::IronWillSmelterSafety,"Smelter safety in Iron Will","Smelters turn off at 95% max Iron in Iron Will mode."),
        (GameplaySetting::SkipConfirmations,"Skip routine confirmations","Do not confirm when clearing all jobs, researching policy, upgrading buildings, or buying or selling all. Reset and other protected confirmations remain."),
    ].into_iter().map(|(setting,label,description)|{
        Entry {title:label.to_owned(),details:description.to_owned(),kind:CardKind::Setting(setting)}
    }).collect()
}
