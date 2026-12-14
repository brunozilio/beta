use builtin::agents::choices::{self, Role};
use builtin::project::Brought;
use commands::Plugged;
use plugin::host::Opened;
use sdk::{Hook, Tool};
use std::sync::Arc;
use words::tr;

fn counted(shown: &mut Plugged, count: usize, one: &str, many: String) {
    match count {
        0 => {}
        1 => shown.offers.push(one.to_string()),
        _ => shown.offers.push(many),
    }
}

fn tools(brought: &mut Brought, opened: &mut Opened, problems: &mut Vec<String>) -> usize {
    let built_in: Vec<&str> = builtin::tools::all()
        .iter()
        .map(|tool| tool.name())
        .collect();
    let before = brought.tools.len();
    for offered in std::mem::take(&mut opened.tools) {
        let name = offered.name();
        let taken =
            built_in.contains(&name) || brought.tools.iter().any(|each| each.name() == name);
        if taken {
            problems.push(tr!(
                "The plugin {} offers the tool {}, which this program already has; it was left out.",
                opened.manifest.name,
                name
            ));
        } else {
            brought.tools.push(Arc::new(offered) as Arc<dyn Tool>);
        }
    }
    brought.tools.len() - before
}

fn hooks(brought: &mut Brought, opened: &mut Opened, problems: &mut Vec<String>) -> usize {
    let before = brought.hooks.len();
    for offered in std::mem::take(&mut opened.hooks) {
        let name = offered.name().to_string();
        if brought.hooks.iter().any(|each| each.name() == name) {
            problems.push(tr!(
                "The plugin {} offers the hook {}, which another plugin already offers; it was left out.",
                opened.manifest.name,
                name
            ));
        } else {
            brought.hooks.push(Arc::new(offered) as Arc<dyn Hook>);
        }
    }
    brought.hooks.len() - before
}

fn models(brought: &mut Brought, opened: &mut Opened, problems: &mut Vec<String>) -> usize {
    let plugin = opened.manifest.name.clone();
    let before = brought.roles.len();
    for offered in std::mem::take(&mut opened.models) {
        let name = offered.name;
        let taken = choices::BUILT_IN.contains(&name.as_str())
            || brought.roles.iter().any(|each| each.name == name);
        if taken {
            problems.push(tr!(
                "The plugin {} offers the {} model, which this program already has; it was left out.",
                plugin,
                name
            ));
        } else {
            brought.roles.push(Role {
                plugin: plugin.clone(),
                name,
                about: offered.about,
            });
        }
    }
    brought.roles.len() - before
}

pub fn lent(
    brought: &mut Brought,
    opened: &mut Opened,
    shown: &mut Plugged,
    problems: &mut Vec<String>,
) {
    let count = tools(brought, opened, problems);
    counted(shown, count, tr!("1 tool"), tr!("{} tools", count));
    let count = hooks(brought, opened, problems);
    counted(shown, count, tr!("1 hook"), tr!("{} hooks", count));
    let count = models(brought, opened, problems);
    counted(
        shown,
        count,
        tr!("1 model role"),
        tr!("{} model roles", count),
    );
}
