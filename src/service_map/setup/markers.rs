#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Area {
    Format,
    Lint,
    Test,
    Mutation,
    Hooks,
    Ci,
}

pub struct Marker {
    pub label: &'static str,
    pub area: Area,
    files: &'static [&'static str],
    words: &'static [&'static str],
}

const fn marker(
    label: &'static str,
    area: Area,
    files: &'static [&'static str],
    words: &'static [&'static str],
) -> Marker {
    Marker {
        label,
        area,
        files,
        words,
    }
}

pub const MARKERS: [Marker; 44] = [
    marker(
        "Prettier",
        Area::Format,
        &[".prettierrc", "prettier.config."],
        &["\"prettier\""],
    ),
    marker(
        "Biome",
        Area::Format,
        &["biome.json"],
        &["\"@biomejs/biome\""],
    ),
    marker("Spotless", Area::Format, &[], &["spotless"]),
    marker("ktlint", Area::Format, &[], &["ktlint"]),
    marker(
        "Ruff",
        Area::Format,
        &["ruff.toml", ".ruff.toml"],
        &["[tool.ruff", "ruff=", "\"ruff"],
    ),
    marker("Black", Area::Format, &[], &["[tool.black", "black=="]),
    marker(
        "rustfmt config",
        Area::Format,
        &["rustfmt.toml", ".rustfmt.toml"],
        &[],
    ),
    marker("EditorConfig", Area::Format, &[".editorconfig"], &[]),
    marker(
        "ESLint",
        Area::Lint,
        &[".eslintrc", "eslint.config."],
        &["\"eslint\""],
    ),
    marker("golangci-lint", Area::Lint, &[".golangci."], &[]),
    marker(
        "Checkstyle",
        Area::Lint,
        &["checkstyle.xml"],
        &["checkstyle"],
    ),
    marker(
        "PMD",
        Area::Lint,
        &[],
        &["maven-pmd-plugin", "id(\"pmd\")", "id 'pmd'"],
    ),
    marker("SpotBugs", Area::Lint, &[], &["spotbugs"]),
    marker("detekt", Area::Lint, &["detekt.yml"], &["detekt"]),
    marker(
        "Ruff",
        Area::Lint,
        &["ruff.toml", ".ruff.toml"],
        &["[tool.ruff", "ruff=", "\"ruff"],
    ),
    marker("Flake8", Area::Lint, &[".flake8"], &["flake8"]),
    marker("Pylint", Area::Lint, &[".pylintrc"], &["pylint"]),
    marker(
        "mypy",
        Area::Lint,
        &["mypy.ini"],
        &["[tool.mypy", "mypy=", "\"mypy"],
    ),
    marker(
        "clippy config",
        Area::Lint,
        &["clippy.toml", ".clippy.toml"],
        &[],
    ),
    marker(
        ".NET analyzers",
        Area::Lint,
        &[],
        &[
            "<analysislevel",
            "<enforcecodestyleinbuild",
            "<treatwarningsaserrors",
            "stylecop",
        ],
    ),
    marker(
        "JUnit",
        Area::Test,
        &[],
        &["junit", "spring-boot-starter-test"],
    ),
    marker("TestNG", Area::Test, &[], &["testng"]),
    marker(
        "kotlin.test",
        Area::Test,
        &[],
        &["kotlin(\"test\")", "kotlin-test"],
    ),
    marker("Kotest", Area::Test, &[], &["kotest"]),
    marker("Vitest", Area::Test, &["vitest.config."], &["\"vitest\""]),
    marker("Jest", Area::Test, &["jest.config."], &["\"jest\""]),
    marker("Mocha", Area::Test, &[".mocharc"], &["\"mocha\""]),
    marker(
        "Playwright",
        Area::Test,
        &["playwright.config."],
        &["@playwright/test"],
    ),
    marker(
        "Cypress",
        Area::Test,
        &["cypress.config."],
        &["\"cypress\""],
    ),
    marker(
        "pytest",
        Area::Test,
        &["pytest.ini", "conftest.py"],
        &["pytest"],
    ),
    marker("xUnit", Area::Test, &[], &["xunit"]),
    marker("NUnit", Area::Test, &[], &["nunit"]),
    marker("MSTest", Area::Test, &[], &["mstest"]),
    marker("Testcontainers", Area::Test, &[], &["testcontainers"]),
    marker("PIT", Area::Mutation, &[], &["pitest"]),
    marker(
        "Stryker",
        Area::Mutation,
        &["stryker.conf", "stryker-config.json"],
        &["@stryker-mutator"],
    ),
    marker("mutmut", Area::Mutation, &[], &["mutmut"]),
    marker("cargo-mutants", Area::Mutation, &["mutants.toml"], &[]),
    marker(".githooks", Area::Hooks, &[".githooks/"], &[]),
    marker("Husky", Area::Hooks, &[".husky/"], &["\"husky\""]),
    marker("Lefthook", Area::Hooks, &["lefthook."], &["\"lefthook\""]),
    marker("pre-commit", Area::Hooks, &[".pre-commit-config.yaml"], &[]),
    marker("GitHub Actions", Area::Ci, &[".github/workflows/"], &[]),
    marker("Jenkins", Area::Ci, &["Jenkinsfile"], &[]),
];

pub const MORE_CI: [Marker; 4] = [
    marker("GitLab CI", Area::Ci, &[".gitlab-ci.yml"], &[]),
    marker("Azure Pipelines", Area::Ci, &["azure-pipelines.yml"], &[]),
    marker(
        "Bitbucket Pipelines",
        Area::Ci,
        &["bitbucket-pipelines.yml"],
        &[],
    ),
    marker("CircleCI", Area::Ci, &[".circleci/"], &[]),
];

impl Marker {
    pub fn found(&self, names: &[String], manifests: &str) -> bool {
        self.words.iter().any(|word| manifests.contains(word))
            || names.iter().any(|path| self.file(path))
    }

    fn file(&self, path: &str) -> bool {
        let named = path.rsplit('/').next().unwrap_or(path);
        self.files
            .iter()
            .any(|pattern| match pattern.ends_with('/') {
                true => path.starts_with(pattern),
                false => named.starts_with(pattern),
            })
    }
}

pub fn every() -> impl Iterator<Item = &'static Marker> {
    MARKERS.iter().chain(MORE_CI.iter())
}
