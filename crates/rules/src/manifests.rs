const DEPENDENCY_TABLES: [&str; 4] = [
    "[dependencies]",
    "[dev-dependencies]",
    "[build-dependencies]",
    "[workspace.dependencies]",
];

pub const LINTS_OPT_IN: &str = "[lints]\nworkspace = true";

pub fn dependency_lines(manifest: &str) -> Vec<&str> {
    let mut inside = false;
    let mut lines = Vec::new();
    for line in manifest.lines().map(str::trim) {
        if line.starts_with('[') {
            inside = DEPENDENCY_TABLES.contains(&line);
        } else if inside && !line.is_empty() && !line.starts_with('#') {
            lines.push(line);
        }
    }
    lines
}

pub fn dependency_name(line: &str) -> &str {
    let name = line.split('=').next().unwrap_or(line).trim();
    name.strip_suffix(".workspace").unwrap_or(name)
}

pub fn locked_sources(lock: &str) -> Vec<&str> {
    lock.lines()
        .filter(|line| line.starts_with("source ="))
        .collect()
}

#[cfg(test)]
mod tests;
