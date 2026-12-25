mod crew;
mod fields;
mod manage;
mod review;
mod squads;
mod tasks;
mod yours;

pub use fields::{Field, Kind, Place, TASK, may, must, schema};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    See,
    Work,
    Approve,
    Accounts,
    Browser,
    Manage,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effect {
    Reads,
    Changes,
    Destroys,
}

#[derive(Debug)]
pub struct Tool {
    pub name: &'static str,
    pub group: Group,
    pub effect: Effect,
    pub about: &'static str,
    pub fields: &'static [Field],
}

#[derive(Debug)]
pub enum Offer {
    Tool(Tool),
    Apart(&'static str),
}

#[derive(Debug)]
pub struct Action {
    pub route: &'static str,
    pub offer: Offer,
}

const ALL: [&[Action]; 6] = [
    tasks::ALL,
    review::ALL,
    yours::ALL,
    squads::ALL,
    manage::ALL,
    crew::ALL,
];

const fn apart(route: &'static str, why: &'static str) -> Action {
    Action {
        route,
        offer: Offer::Apart(why),
    }
}

const fn tool(
    route: &'static str,
    name: &'static str,
    (group, effect): (Group, Effect),
    about: &'static str,
    fields: &'static [Field],
) -> Action {
    Action {
        route,
        offer: Offer::Tool(Tool {
            name,
            group,
            effect,
            about,
            fields,
        }),
    }
}

pub fn all() -> impl Iterator<Item = &'static Action> {
    ALL.into_iter().flatten()
}

pub fn holds(route: &str) -> bool {
    all().any(|action| action.route == route)
}

pub fn tools() -> impl Iterator<Item = (&'static str, &'static Tool)> {
    all().filter_map(|action| match &action.offer {
        Offer::Tool(tool) => Some((action.route, tool)),
        Offer::Apart(_) => None,
    })
}

pub fn kept_apart() -> Vec<&'static str> {
    let mut all: Vec<&str> = Vec::new();
    for action in self::all() {
        if let Offer::Apart(why) = action.offer
            && !all.contains(&why)
        {
            all.push(why);
        }
    }
    all
}

pub fn named(name: &str) -> Option<(&'static str, &'static Tool)> {
    tools().find(|(_, tool)| tool.name == name)
}

#[cfg(test)]
mod tests;
