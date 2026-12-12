use json::Value;

const MOST_SCRIPTS: usize = 15;

pub struct Build {
    pub tool: String,
    pub folder: String,
    pub commands: Vec<(String, String)>,
}

pub struct Source<'a> {
    pub names: &'a [String],
    pub tools: &'a [&'static str],
    pub read: &'a dyn Fn(&str) -> Option<String>,
}

impl Source<'_> {
    fn has(&self, path: &str) -> bool {
        self.names.iter().any(|name| name == path)
    }

    fn uses(&self, tool: &str) -> bool {
        self.tools.contains(&tool)
    }
}

pub fn builds(source: &Source) -> Vec<Build> {
    let mut folders = vec![String::new()];
    for name in source.names {
        if let Some((folder, _)) = name.split_once('/')
            && !folder.contains('/')
            && !folder.starts_with('.')
            && !folders.iter().any(|known| known == folder)
        {
            folders.push(folder.to_string());
        }
    }
    let mut found = Vec::new();
    for folder in folders {
        found.extend(at(source, &folder));
    }
    found
}

fn at(source: &Source, folder: &str) -> Vec<Build> {
    let path = |name: &str| match folder.is_empty() {
        true => name.to_string(),
        false => format!("{folder}/{name}"),
    };
    let mut found = Vec::new();
    let mut add = |tool: String, commands: Vec<(String, String)>| {
        found.push(Build {
            tool,
            folder: folder.to_string(),
            commands,
        })
    };
    if source.has(&path("Cargo.toml")) {
        add("Cargo".into(), cargo());
    }
    if source.has(&path("pom.xml")) {
        let wrapper = source.has(&path("mvnw"));
        add(named("Maven", wrapper), maven(source, wrapper));
    }
    if source.has(&path("build.gradle")) || source.has(&path("build.gradle.kts")) {
        let wrapper = source.has(&path("gradlew"));
        add(named("Gradle", wrapper), gradle(source, wrapper));
    }
    if source.has(&path("package.json")) {
        let manager = manager(source, &path);
        let text = (source.read)(&path("package.json")).unwrap_or_default();
        add(manager.to_string(), scripts(manager, &text));
    }
    if source.has(&path("go.mod")) {
        add("Go".into(), go(source));
    }
    let python = ["pyproject.toml", "requirements.txt", "setup.py"];
    if python.iter().any(|name| source.has(&path(name))) {
        let (tool, prefix) = runner(source, &path);
        add(tool.into(), py(source, prefix));
    }
    if dotnet(source, folder) {
        add(".NET".into(), plain(&DOTNET));
    }
    if source.has(&path("Makefile")) {
        let text = (source.read)(&path("Makefile")).unwrap_or_default();
        add("make".into(), targets(&text));
    }
    found
}

fn named(tool: &str, wrapper: bool) -> String {
    match wrapper {
        true => format!("{tool} (wrapper)"),
        false => tool.to_string(),
    }
}

fn plain(commands: &[(&str, &str)]) -> Vec<(String, String)> {
    commands
        .iter()
        .map(|(label, command)| (label.to_string(), command.to_string()))
        .collect()
}

const CARGO: [(&str, &str); 4] = [
    ("build", "cargo build"),
    ("test", "cargo test"),
    ("format", "cargo fmt --check"),
    ("lint", "cargo clippy --all-targets -- -D warnings"),
];

const DOTNET: [(&str, &str); 3] = [
    ("build", "dotnet build"),
    ("test", "dotnet test"),
    ("format", "dotnet format --verify-no-changes"),
];

fn cargo() -> Vec<(String, String)> {
    plain(&CARGO)
}

fn maven(source: &Source, wrapper: bool) -> Vec<(String, String)> {
    let run = if wrapper { "./mvnw" } else { "mvn" };
    let mut commands = vec![
        ("build".to_string(), format!("{run} -q -DskipTests package")),
        ("test".to_string(), format!("{run} test")),
        ("verify".to_string(), format!("{run} verify")),
    ];
    let extra = [
        ("Spotless", "format", "spotless:check"),
        ("Checkstyle", "lint", "checkstyle:check"),
        (
            "PIT",
            "mutation",
            "org.pitest:pitest-maven:mutationCoverage",
        ),
    ];
    for (tool, label, goal) in extra {
        if source.uses(tool) {
            commands.push((label.to_string(), format!("{run} {goal}")));
        }
    }
    commands
}

fn gradle(source: &Source, wrapper: bool) -> Vec<(String, String)> {
    let run = if wrapper { "./gradlew" } else { "gradle" };
    let mut commands = vec![
        ("build".to_string(), format!("{run} assemble")),
        ("test".to_string(), format!("{run} test")),
        ("check".to_string(), format!("{run} check")),
    ];
    let extra = [
        ("Spotless", "format", "spotlessCheck"),
        ("ktlint", "format", "ktlintCheck"),
        ("detekt", "lint", "detekt"),
        ("PIT", "mutation", "pitest"),
    ];
    for (tool, label, task) in extra {
        if source.uses(tool) {
            commands.push((label.to_string(), format!("{run} {task}")));
        }
    }
    commands
}

fn manager<'a>(source: &Source, path: &dyn Fn(&str) -> String) -> &'a str {
    let locks = [
        ("pnpm-lock.yaml", "pnpm"),
        ("yarn.lock", "yarn"),
        ("bun.lockb", "bun"),
        ("bun.lock", "bun"),
    ];
    locks
        .iter()
        .find(|(lock, _)| source.has(&path(lock)))
        .map_or("npm", |(_, tool)| tool)
}

fn scripts(manager: &str, text: &str) -> Vec<(String, String)> {
    let Ok(parsed) = json::parse(text) else {
        return Vec::new();
    };
    let Some(Value::Object(scripts)) = parsed.get("scripts") else {
        return Vec::new();
    };
    scripts
        .iter()
        .take(MOST_SCRIPTS)
        .map(|(name, _)| {
            let command = match (manager, name.as_str()) {
                ("npm", "test" | "start") => format!("npm {name}"),
                ("npm" | "bun", _) => format!("{manager} run {name}"),
                _ => format!("{manager} {name}"),
            };
            (name.clone(), command)
        })
        .collect()
}

fn go(source: &Source) -> Vec<(String, String)> {
    let mut commands = plain(&[
        ("build", "go build ./..."),
        ("test", "go test ./..."),
        ("format", "test -z \"$(gofmt -l .)\""),
        ("lint", "go vet ./..."),
    ]);
    if source.uses("golangci-lint") {
        commands.push(("lint".into(), "golangci-lint run".into()));
    }
    commands
}

fn runner(source: &Source, path: &dyn Fn(&str) -> String) -> (&'static str, &'static str) {
    if source.has(&path("uv.lock")) {
        return ("Python (uv)", "uv run ");
    }
    if source.has(&path("poetry.lock")) {
        return ("Python (Poetry)", "poetry run ");
    }
    ("Python", "")
}

fn py(source: &Source, prefix: &str) -> Vec<(String, String)> {
    let known = [
        ("pytest", "test", "pytest"),
        ("Ruff", "lint", "ruff check ."),
        ("Ruff", "format", "ruff format --check ."),
        ("Black", "format", "black --check ."),
        ("Flake8", "lint", "flake8"),
        ("mypy", "types", "mypy ."),
    ];
    known
        .iter()
        .filter(|(tool, _, _)| source.uses(tool))
        .map(|(_, label, command)| (label.to_string(), format!("{prefix}{command}")))
        .collect()
}

fn dotnet(source: &Source, folder: &str) -> bool {
    folder.is_empty()
        && source.names.iter().any(|name| {
            name.matches('/').count() <= 2 && (name.ends_with(".sln") || name.ends_with(".csproj"))
        })
}

fn targets(text: &str) -> Vec<(String, String)> {
    text.lines()
        .filter_map(|line| {
            let (target, _) = line.split_once(':')?;
            let fine = !target.is_empty()
                && !line.starts_with(['\t', ' ', '.', '#'])
                && !line.contains(":=")
                && target
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
            fine.then(|| (target.to_string(), format!("make {target}")))
        })
        .take(MOST_SCRIPTS)
        .collect()
}
