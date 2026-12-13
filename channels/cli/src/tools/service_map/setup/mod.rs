mod builds;
mod git;
mod markers;
mod show;

use super::MAX_FILE_BYTES;
use builds::{Build, Source};
use markers::Area;
use sdk::ports::Files;

pub use show::{line, lines};

const MANIFESTS: [&str; 12] = [
    "Cargo.toml",
    "pom.xml",
    "build.gradle",
    "build.gradle.kts",
    "package.json",
    "pyproject.toml",
    "setup.cfg",
    "go.mod",
    "Directory.Build.props",
    "Directory.Packages.props",
    "tox.ini",
    ".pre-commit-config.yaml",
];
const MOST_MANIFESTS: usize = 40;

#[derive(Default)]
pub struct Setup {
    pub git: git::Git,
    pub rules: Option<usize>,
    pub builds: Vec<Build>,
    pub tools: Vec<(Area, &'static str)>,
    pub tests: usize,
}

pub fn read(files: &dyn Files, path: &str, names: &[String], tests: usize) -> Setup {
    let reading = |name: &str| {
        files
            .read(&format!("{path}/{name}"))
            .ok()
            .filter(|text| text.len() <= MAX_FILE_BYTES)
    };
    let manifests: String = names
        .iter()
        .filter(|name| manifest(name))
        .take(MOST_MANIFESTS)
        .filter_map(|name| reading(name))
        .collect::<Vec<_>>()
        .join("\n")
        .to_lowercase();
    let tools: Vec<(Area, &'static str)> = markers::every()
        .filter(|marker| marker.found(names, &manifests))
        .map(|marker| (marker.area, marker.label))
        .collect();
    let labels: Vec<&'static str> = tools.iter().map(|(_, label)| *label).collect();
    let source = Source {
        names,
        tools: &labels,
        read: &reading,
    };
    Setup {
        git: git::read(files, path),
        rules: reading("AGENTS.md").map(|text| text.lines().count()),
        builds: builds::builds(&source),
        tools,
        tests,
    }
}

fn manifest(name: &str) -> bool {
    let named = name.rsplit('/').next().unwrap_or(name);
    name.matches('/').count() <= 3
        && (MANIFESTS.contains(&named)
            || named.ends_with(".csproj")
            || (named.starts_with("requirements") && named.ends_with(".txt")))
}

#[cfg(test)]
mod tests;
