use builtin::project::{Brought, Offered};
use commands::Plugged;
use plugin::host::Opened;
use plugin::written::Written;
use words::tr;

pub fn taken(brought: &mut Brought, opened: &mut Opened, shown: &mut Plugged) {
    let plugin = opened.manifest.name.clone();
    let skills = std::mem::take(&mut opened.skills);
    let agents = std::mem::take(&mut opened.agents);
    if !skills.is_empty() {
        shown.offers.push(match skills.len() {
            1 => tr!("1 skill").to_string(),
            many => tr!("{} skills", many),
        });
    }
    if !agents.is_empty() {
        shown.offers.push(match agents.len() {
            1 => tr!("1 agent").to_string(),
            many => tr!("{} agents", many),
        });
    }
    let offered = |written: Written| Offered {
        plugin: plugin.clone(),
        name: written.name,
        document: written.document,
    };
    brought.skills.extend(skills.into_iter().map(offered));
    brought.agents.extend(agents.into_iter().map(offered));
}
