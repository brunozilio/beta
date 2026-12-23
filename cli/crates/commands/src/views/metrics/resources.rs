use super::shown::{Row, none, row, rows};
use builtin::metrics::Metrics;
use words::tr;

#[derive(Debug, Clone, Default)]
pub struct Offered {
    pub tools: Vec<String>,
    pub agents: Vec<String>,
    pub skills: Vec<String>,
    pub scripted: Vec<String>,
}

const SCRIPTS: &str = "REPL";

pub fn lines(metrics: &Metrics, offered: &Offered) -> Vec<String> {
    let tools = &metrics.seen.tools;
    let mut lines = section(tr!("Tools"), tools, &offered.tools, &offered.scripted);
    lines.push(String::new());
    let agents = section(tr!("Agents"), &metrics.agents, &offered.agents, &[]);
    lines.extend(agents);
    lines.push(String::new());
    let skills = section(tr!("Skills"), &metrics.seen.skills, &offered.skills, &[]);
    lines.extend(skills);
    lines.push(String::new());
    lines.push(tr!("Agents run in the background are not counted").to_string());
    if !offered.scripted.is_empty() || tools.iter().any(|(name, _)| name == SCRIPTS) {
        lines.push(tr!("Calls made inside REPL scripts are not counted").to_string());
    }
    lines
}

fn section(
    title: &str,
    used: &[(String, u64)],
    offered: &[String],
    scripted: &[String],
) -> Vec<String> {
    let counted = used.iter().map(|(name, n)| row(name, n.to_string()));
    let mut table: Vec<Row> = counted.collect();
    let unused = offered
        .iter()
        .filter(|name| !used.iter().any(|(known, _)| known == *name));
    table.extend(unused.map(|name| {
        let said = match scripted.contains(name) {
            true => tr!("not known"),
            false => tr!("not used"),
        };
        row(name, said.to_string())
    }));
    if table.is_empty() {
        table.push(row(&none(), String::new()));
    }
    let mut lines = vec![title.to_string()];
    lines.extend(rows(&table).into_iter().map(|line| format!("  {line}")));
    lines
}

#[cfg(test)]
mod tests;
