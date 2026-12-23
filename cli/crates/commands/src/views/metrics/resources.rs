use super::shown::{Row, none, row, rows};
use builtin::metrics::Metrics;
use words::tr;

#[derive(Debug, Clone, Default)]
pub struct Offered {
    pub tools: Vec<String>,
    pub agents: Vec<String>,
    pub skills: Vec<String>,
}

pub fn lines(metrics: &Metrics, offered: &Offered) -> Vec<String> {
    let mut lines = section(tr!("Tools"), &metrics.seen.tools, &offered.tools);
    lines.push(String::new());
    lines.extend(section(tr!("Agents"), &metrics.agents, &offered.agents));
    lines.push(String::new());
    lines.extend(section(
        tr!("Skills"),
        &metrics.seen.skills,
        &offered.skills,
    ));
    lines.push(String::new());
    lines.push(tr!("Agents run in the background are not counted").to_string());
    lines
}

fn section(title: &str, used: &[(String, u64)], offered: &[String]) -> Vec<String> {
    let counted = used.iter().map(|(name, n)| row(name, n.to_string()));
    let mut table: Vec<Row> = counted.collect();
    let unused = offered
        .iter()
        .filter(|name| !used.iter().any(|(known, _)| known == *name));
    table.extend(unused.map(|name| row(name, tr!("not used").to_string())));
    if table.is_empty() {
        table.push(row(&none(), String::new()));
    }
    let mut lines = vec![title.to_string()];
    lines.extend(rows(&table).into_iter().map(|line| format!("  {line}")));
    lines
}

#[cfg(test)]
mod tests;
