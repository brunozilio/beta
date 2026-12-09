use ui::editor::MenuEntry;

use crate::script::SCENARIOS;

pub const WINDOW: u64 = 200_000;
pub const STARTING_CONTEXT: u64 = 18_400;
pub const TURN_INPUT: u64 = 3_200;
pub const SESSION_ID: &str = "mock-7f3a9c";
pub const DEFAULT_EFFORT: &str = "medium";

pub const MODELS: [&str; 4] = [
    "claude/claude-opus-5-5",
    "claude/claude-sonnet-5-5",
    "chatgpt/gpt-6.2-astra",
    "mlx/mlx-community/Inkling-2-Mini-4bit",
];

pub const EFFORTS: [&str; 3] = ["low", "medium", "high"];

pub const COMMANDS: [(&str, &str); 10] = [
    ("btw", "Ask a side question while a turn runs"),
    ("clear", "Start over with an empty conversation"),
    ("context", "Show how full the context window is"),
    ("demo", "Play a mock scenario"),
    ("effort", "Set the reasoning effort"),
    ("exit", "Leave"),
    ("help", "List the commands"),
    ("model", "Pick the model"),
    ("resume", "Open an earlier session"),
    ("status", "Show the session"),
];

pub const FILES: [&str; 14] = [
    "Cargo.toml",
    "Makefile",
    "README.md",
    "crates/net/Cargo.toml",
    "crates/net/src/client.rs",
    "crates/net/src/lib.rs",
    "crates/net/src/retry.rs",
    "crates/store/Cargo.toml",
    "crates/store/src/cache.rs",
    "crates/store/src/lib.rs",
    "docs/retries.md",
    "src/config.rs",
    "src/health.rs",
    "src/main.rs",
];

pub struct Saved {
    pub id: &'static str,
    pub title: &'static str,
    pub prompt: &'static str,
    pub reply: &'static str,
}

pub const SESSIONS: [Saved; 3] = [
    Saved {
        id: "mock-2b81e0",
        title: "Cap the retry delay",
        prompt: "the retry delay grows without limit, cap it at 30s",
        reply: "The delay is now capped at 30 seconds.\n\n- `delay` saturates the exponent and clamps to `MAX_DELAY`\n- `cargo test -p net retry` passes",
    },
    Saved {
        id: "mock-9d04c7",
        title: "Add a health endpoint",
        prompt: "add a /health endpoint that reports the cache size",
        reply: "`GET /health` now answers with the cache size:\n\n```json\n{\"status\": \"ok\", \"cached\": 128}\n```",
    },
    Saved {
        id: "mock-51fa3e",
        title: "Why is the cache cold after a restart?",
        prompt: "why is the cache cold after every restart?",
        reply: "The cache lives only in memory: `Cache::new` starts from an empty map and nothing writes it to disk on shutdown.",
    },
];

pub const ASIDE: &str = "This build runs on mock data, so the answer is canned.\nThe turn keeps running while you read it.";

pub fn menu() -> Vec<MenuEntry> {
    COMMANDS
        .iter()
        .map(|(name, description)| entry(name, description))
        .collect()
}

pub fn arguments() -> Vec<(String, Vec<MenuEntry>)> {
    let plain = |names: &[&str]| names.iter().map(|name| entry(name, "")).collect();
    vec![
        ("model".into(), plain(&MODELS)),
        ("effort".into(), plain(&EFFORTS)),
        (
            "demo".into(),
            SCENARIOS
                .iter()
                .map(|scenario| entry(scenario.name, scenario.description))
                .collect(),
        ),
        (
            "resume".into(),
            SESSIONS
                .iter()
                .map(|saved| entry(saved.id, saved.title))
                .collect(),
        ),
    ]
}

pub fn files() -> Vec<String> {
    FILES.iter().map(|file| file.to_string()).collect()
}

fn entry(name: &str, description: &str) -> MenuEntry {
    MenuEntry {
        name: name.to_string(),
        description: description.to_string(),
    }
}
