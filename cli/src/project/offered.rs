use super::{Found, frontmatter, own};
use crate::agents::choices::{Role, Tiered};
use sdk::{Agent, Hook, Skill, Tool};
use std::sync::Arc;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Offered {
    pub plugin: String,
    pub name: String,
    pub document: String,
}

#[derive(Clone, Default)]
pub struct Brought {
    pub skills: Vec<Offered>,
    pub agents: Vec<Offered>,
    pub tiers: Vec<Tiered>,
    pub roles: Vec<Role>,
    pub tools: Vec<Arc<dyn Tool>>,
    pub hooks: Vec<Arc<dyn Hook>>,
}

pub fn offered(brought: &Brought) -> Found {
    let mut found = Found::default();
    let mut seen: Vec<String> = crate::skills::all()
        .iter()
        .map(|each| each.name().to_string())
        .collect();
    for each in &brought.skills {
        let read = frontmatter::parse(&each.document)
            .and_then(|document| own::skill(document, &each.name, None));
        match read {
            Ok(skill) if seen.iter().any(|name| name == skill.name()) => {
                found.problems.push(left_out(each, "skill"));
            }
            Ok(skill) => {
                seen.push(skill.name().to_string());
                found.skills.push(Box::new(skill));
            }
            Err(why) => found.problems.push(broken(each, &why)),
        }
    }
    let mut seen: Vec<String> = crate::agents::all()
        .iter()
        .map(|each| each.name().to_string())
        .collect();
    for each in &brought.agents {
        let read = frontmatter::parse(&each.document)
            .and_then(|document| own::agent(document, &each.name));
        match read {
            Ok(agent) if agent.name() != each.name => {
                found
                    .problems
                    .push(broken(each, "its name differs from the one offered"));
            }
            Ok(agent) if seen.iter().any(|name| name == agent.name()) => {
                found.problems.push(left_out(each, "agent"));
            }
            Ok(agent) => {
                seen.push(agent.name().to_string());
                found.agents.push(Box::new(agent));
            }
            Err(why) => found.problems.push(broken(each, &why)),
        }
    }
    found
}

pub fn layered(plugged: Found, own: Found) -> Found {
    Found {
        skills: super::skills(plugged.skills, own.skills),
        agents: super::agents(plugged.agents, own.agents),
        problems: [plugged.problems, own.problems].concat(),
    }
}

fn left_out(each: &Offered, kind: &str) -> String {
    format!(
        "the plugin {} offers a {} named {}, a name already taken; it was left out",
        each.plugin, kind, each.name
    )
}

fn broken(each: &Offered, why: &str) -> String {
    format!(
        "the plugin {} offers {}, which was left out: {}",
        each.plugin, each.name, why
    )
}

#[cfg(test)]
mod tests;
