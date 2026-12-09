use sdk::{Agent, Mode, Skill};

fn listing(title: &str, items: &[(&str, &str)]) -> String {
    if items.is_empty() {
        return String::new();
    }
    let lines: Vec<String> = items
        .iter()
        .map(|(name, about)| format!("- {name}: {about}"))
        .collect();
    format!("\n\n{title}\n{}", lines.join("\n"))
}

pub fn system(
    agent: &dyn Agent,
    mode: &dyn Mode,
    root: &str,
    helpers: &[Box<dyn Agent>],
    skills: &[Box<dyn Skill>],
) -> String {
    let helpers: Vec<(&str, &str)> = helpers
        .iter()
        .map(|each| (each.name(), each.description()))
        .collect();
    let skills: Vec<(&str, &str)> = skills
        .iter()
        .map(|each| (each.name(), each.description()))
        .collect();
    let mut text = format!("{}\n\nThe workspace is {root}.", agent.instructions());
    if !mode.instructions().is_empty() {
        text.push_str(&format!("\n\n{}", mode.instructions()));
    }
    text.push_str(&listing(
        "Agents you can hand a task to with the `agent` tool:",
        &helpers,
    ));
    text.push_str(&listing(
        "Skills: load one with the `skill` tool before doing the task it describes:",
        &skills,
    ));
    text
}
