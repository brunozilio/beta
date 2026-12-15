use builtin::project::{Brought, Offered};
use builtin::workflows::{Shipped, shelve};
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

pub fn shelved(home: &str, opened: &mut Opened, shown: &mut Plugged, problems: &mut Vec<String>) {
    let plugin = opened.manifest.name.clone();
    let flows = std::mem::take(&mut opened.workflows);
    let shipped: Vec<Shipped> = flows
        .into_iter()
        .map(|flow| Shipped {
            name: flow.name,
            document: flow.document,
            flow: flow.flow,
        })
        .collect();
    if let Err(why) = shelve(&local::files::Files, home, &plugin, &shipped) {
        problems.push(tr!(
            "The workflows of the plugin {} were not kept: {}",
            plugin,
            words::translate(&why)
        ));
        return;
    }
    match shipped.len() {
        0 => {}
        1 => shown.offers.push(tr!("1 workflow").to_string()),
        many => shown.offers.push(tr!("{} workflows", many)),
    }
}
