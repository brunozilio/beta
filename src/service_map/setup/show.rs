use super::Setup;
use super::markers::Area;

const AREAS: [(Area, &str); 6] = [
    (Area::Format, "format"),
    (Area::Lint, "lint"),
    (Area::Test, "tests"),
    (Area::Mutation, "mutation"),
    (Area::Hooks, "hooks"),
    (Area::Ci, "CI"),
];

const CARRIED: [(&str, Area, &str); 7] = [
    ("Cargo", Area::Format, "rustfmt (toolchain)"),
    ("Cargo", Area::Lint, "clippy (toolchain)"),
    ("Cargo", Area::Test, "cargo test (toolchain)"),
    ("Go", Area::Format, "gofmt (toolchain)"),
    ("Go", Area::Lint, "go vet (toolchain)"),
    ("Go", Area::Test, "go test (toolchain)"),
    (".NET", Area::Format, "dotnet format (toolchain)"),
];

fn found(setup: &Setup, area: Area) -> String {
    let mut names: Vec<String> = CARRIED
        .iter()
        .filter(|(tool, at, _)| *at == area && setup.builds.iter().any(|b| b.tool == *tool))
        .map(|(_, _, label)| label.to_string())
        .collect();
    names.extend(
        setup
            .tools
            .iter()
            .filter(|(at, _)| *at == area)
            .map(|(_, label)| label.to_string()),
    );
    if area == Area::Hooks
        && let Some(path) = &setup.git.hooks_path
    {
        names.push(format!("core.hooksPath {path}"));
    }
    if area == Area::Test {
        names.push(match setup.tests {
            1 => "1 test file".to_string(),
            count => format!("{count} test files"),
        });
    }
    match names.is_empty() {
        true => "none".to_string(),
        false => names.join(", "),
    }
}

fn git(setup: &Setup) -> String {
    let branch = setup.git.branch.as_deref().unwrap_or("unknown");
    let integration = match (&setup.git.integration, setup.git.origin) {
        (Some(integration), _) => format!("integrates into {integration}"),
        (None, true) => "origin has no default branch fetched".to_string(),
        (None, false) => "no origin remote".to_string(),
    };
    format!("branch {branch}, {integration}")
}

fn rules(setup: &Setup) -> String {
    match setup.rules {
        Some(count) => format!("AGENTS.md {count} lines"),
        None => "no AGENTS.md".to_string(),
    }
}

fn builds(setup: &Setup) -> String {
    match setup.builds.is_empty() {
        true => "none".to_string(),
        false => setup
            .builds
            .iter()
            .map(|build| match build.folder.is_empty() {
                true => build.tool.clone(),
                false => format!("{} in {}/", build.tool, build.folder),
            })
            .collect::<Vec<_>>()
            .join(", "),
    }
}

pub fn line(setup: &Setup) -> String {
    let areas: Vec<String> = AREAS
        .iter()
        .map(|(area, label)| format!("{label}: {}", found(setup, *area)))
        .collect();
    format!(
        "  setup: {} | {} | build: {} | {}",
        git(setup),
        rules(setup),
        builds(setup),
        areas.join(" | ")
    )
}

pub fn lines(setup: &Setup) -> Vec<String> {
    let mut lines = vec![
        format!("- git: {}", git(setup)),
        format!("- rules: {}", rules(setup)),
    ];
    lines.extend(
        AREAS
            .iter()
            .map(|(area, label)| format!("- {label}: {}", found(setup, *area))),
    );
    for build in &setup.builds {
        let place = match build.folder.is_empty() {
            true => "at the root".to_string(),
            false => format!("in {}/", build.folder),
        };
        let commands: Vec<String> = build
            .commands
            .iter()
            .map(|(label, command)| format!("{label} `{command}`"))
            .collect();
        lines.push(format!(
            "- {} {place}: {}",
            build.tool,
            match commands.is_empty() {
                true => "no commands found".to_string(),
                false => commands.join(" · "),
            }
        ));
    }
    lines
}
