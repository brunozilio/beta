use ui::theme::TodoStatus::{self, Completed, InProgress, Pending};

pub enum Step {
    Think(&'static str),
    Say(&'static str),
    Call {
        name: &'static str,
        args: &'static str,
        ok: bool,
        result: &'static str,
        ask: bool,
    },
    Edit {
        name: &'static str,
        args: &'static str,
        diff: &'static str,
    },
    Tasks(&'static [(&'static str, TodoStatus)]),
    Agent {
        agent: &'static str,
        description: &'static str,
        prompt: &'static str,
        steps: &'static [&'static str],
        report: &'static str,
    },
    Ask {
        question: &'static str,
        choices: &'static [(&'static str, &'static str)],
        multi: bool,
    },
    Observer {
        note: &'static str,
        reasoning: &'static str,
    },
}

pub struct Scenario {
    pub name: &'static str,
    pub description: &'static str,
    pub steps: &'static [Step],
}

pub const SCENARIOS: [Scenario; 6] = [
    Scenario {
        name: "chat",
        description: "A thought and a markdown answer",
        steps: CHAT,
    },
    Scenario {
        name: "edit",
        description: "Read, edit with approval, run the tests",
        steps: EDIT,
    },
    Scenario {
        name: "tasks",
        description: "A task list that advances while files are written",
        steps: TASKS,
    },
    Scenario {
        name: "agents",
        description: "Two subagents reporting back",
        steps: AGENTS,
    },
    Scenario {
        name: "question",
        description: "A question with choices",
        steps: ASK,
    },
    Scenario {
        name: "failure",
        description: "A failing command and an observer note",
        steps: FAILURE,
    },
];

const RETRY_FILE: &str = "use std::time::Duration;

const MAX_ATTEMPTS: u32 = 8;

pub struct Policy {
    pub attempts: u32,
    pub jitter: bool,
}

pub fn delay(attempt: u32) -> Duration {
    let base = Duration::from_millis(200);
    base * 2u32.pow(attempt)
}

pub fn should_retry(status: u16) -> bool {
    matches!(status, 429 | 502 | 503 | 504)
}";

const RETRY_DIFF: &str = "--- crates/net/src/retry.rs
+++ crates/net/src/retry.rs
@@ -1,6 +1,8 @@
 use std::time::Duration;

 const MAX_ATTEMPTS: u32 = 8;
+const MAX_EXPONENT: u32 = 16;
+const MAX_DELAY: Duration = Duration::from_secs(30);

 pub struct Policy {
     pub attempts: u32,
@@ -10,7 +12,8 @@
 pub fn delay(attempt: u32) -> Duration {
     let base = Duration::from_millis(200);
-    base * 2u32.pow(attempt)
+    let factor = 2u32.saturating_pow(attempt.min(MAX_EXPONENT));
+    (base * factor).min(MAX_DELAY)
 }

 pub fn should_retry(status: u16) -> bool {
     matches!(status, 429 | 502 | 503 | 504)
";

const HEALTH_DIFF: &str = "--- src/health.rs
+++ src/health.rs
@@ -0,0 +1,14 @@
+use store::cache::Cache;
+
+pub struct Health {
+    pub status: &'static str,
+    pub cached: usize,
+}
+
+pub fn check(cache: &Cache) -> Health {
+    Health {
+        status: \"ok\",
+        cached: cache.len(),
+    }
+}
+
";

const MAIN_DIFF: &str = "--- src/main.rs
+++ src/main.rs
@@ -18,6 +18,7 @@
 fn route(request: &Request, cache: &Cache) -> Response {
     match request.path.as_str() {
         \"/\" => home(),
+        \"/health\" => json(&health::check(cache)),
         \"/items\" => items(cache),
         _ => not_found(),
     }
";

const CONFIG_DIFF: &str = "--- src/config.rs
+++ src/config.rs
@@ -7,5 +7,5 @@
 pub fn port(env: &Env) -> Result<u16, String> {
     let raw = env.get(\"PORT\").unwrap_or(\"8080\");
-    Ok(raw.parse().unwrap())
+    raw.parse()
+        .map_err(|_| format!(\"PORT must be a number between 1 and 65535, got {raw}\"))
 }
";

const CHAT: &[Step] = &[
    Step::Think(
        "A question about how the screen is built. No files to touch; a short answer with the moving parts is enough.",
    ),
    Step::Say(
        "The screen is drawn by one type, `Terminal`, and everything else feeds it.

## How a frame is built

1. The **transcript** holds every finished row: prompts, answers, tool calls and their results.
2. The **live area** sits under it: the spinner, running subagents, the task list and queued prompts.
3. The **input box** is pinned to the base, with the mode and the context meter in its footer.

`Screen::render` compares the new frame with the last one and writes only the rows that changed:

```rust
let frame = term.frame();
let codes = screen.render(&frame, cursor);
out.write_all(codes.as_bytes())?;
```

Things worth trying here:

- `/demo` plays each scenario; a plain prompt plays the next one in turn
- `shift+tab` cycles the modes, `esc` interrupts a turn
- typing while a turn runs queues the prompt for the next one
- `ctrl+o`, or a click, expands a folded result

Everything you see comes from *mock data*: no model is called and no file is written.",
    ),
];

const EDIT: &[Step] = &[
    Step::Think(
        "The retry delay doubles on every attempt with nothing to stop it. I should read the backoff code first, then see who calls it before changing the signature.",
    ),
    Step::Say("I'll start with how the delay is computed."),
    Step::Call {
        name: "read_file",
        args: r#"{"path":"crates/net/src/retry.rs"}"#,
        ok: true,
        result: RETRY_FILE,
        ask: false,
    },
    Step::Call {
        name: "grep",
        args: r#"{"pattern":"retry::delay","path":"crates"}"#,
        ok: true,
        result: "crates/net/src/client.rs:41:        thread::sleep(retry::delay(attempt));\ncrates/net/src/client.rs:88:        let wait = retry::delay(attempt);",
        ask: false,
    },
    Step::Say(
        "`delay` is called in two places and both only sleep on the result, so the cap can live inside it.",
    ),
    Step::Edit {
        name: "edit_file",
        args: r#"{"path":"crates/net/src/retry.rs"}"#,
        diff: RETRY_DIFF,
    },
    Step::Call {
        name: "bash",
        args: r#"{"command":"cargo test -p net retry"}"#,
        ok: true,
        result: "running 4 tests\ntest retry::tests::delay_doubles_each_attempt ... ok\ntest retry::tests::delay_stops_at_the_cap ... ok\ntest retry::tests::a_huge_attempt_does_not_overflow ... ok\ntest retry::tests::only_transient_statuses_retry ... ok\n\ntest result: ok. 4 passed; 0 failed; 0 ignored; finished in 0.02s",
        ask: true,
    },
    Step::Say(
        "The retry delay is now capped at 30 seconds.

- `delay` saturates the exponent at `MAX_EXPONENT`, so a large attempt number no longer overflows
- the result is clamped to `MAX_DELAY`
- both callers in `client.rs` are unchanged

`cargo test -p net retry` passes with 4 tests.",
    ),
];

const TASKS: &[Step] = &[
    Step::Think(
        "A health endpoint touches three places: a new module, the router and the docs. Worth a task list so the order is visible.",
    ),
    Step::Tasks(&[
        ("Write the health module", InProgress),
        ("Route /health to it", Pending),
        ("Run the tests", Pending),
    ]),
    Step::Call {
        name: "read_file",
        args: r#"{"path":"crates/store/src/cache.rs"}"#,
        ok: true,
        result: "pub struct Cache {\n    entries: HashMap<String, Entry>,\n}\n\nimpl Cache {\n    pub fn new() -> Cache {\n        Cache {\n            entries: HashMap::new(),\n        }\n    }\n\n    pub fn len(&self) -> usize {\n        self.entries.len()\n    }\n}",
        ask: false,
    },
    Step::Edit {
        name: "write_file",
        args: r#"{"path":"src/health.rs"}"#,
        diff: HEALTH_DIFF,
    },
    Step::Tasks(&[
        ("Write the health module", Completed),
        ("Route /health to it", InProgress),
        ("Run the tests", Pending),
    ]),
    Step::Edit {
        name: "edit_file",
        args: r#"{"path":"src/main.rs"}"#,
        diff: MAIN_DIFF,
    },
    Step::Tasks(&[
        ("Write the health module", Completed),
        ("Route /health to it", Completed),
        ("Run the tests", InProgress),
    ]),
    Step::Call {
        name: "bash",
        args: r#"{"command":"cargo test"}"#,
        ok: true,
        result: "running 23 tests\n.......................\ntest result: ok. 23 passed; 0 failed; 0 ignored; finished in 0.41s",
        ask: true,
    },
    Step::Tasks(&[
        ("Write the health module", Completed),
        ("Route /health to it", Completed),
        ("Run the tests", Completed),
    ]),
    Step::Say(
        "`GET /health` now reports the cache size:

```json
{\"status\": \"ok\", \"cached\": 128}
```

The module is in `src/health.rs` and the route is one line in `src/main.rs`. All 23 tests pass.",
    ),
];

const AGENTS: &[Step] = &[
    Step::Think(
        "Two independent questions: where the cache is filled and where it is read. Each can go to its own explore agent.",
    ),
    Step::Say("I'll send two agents to map the cache, one for writes and one for reads."),
    Step::Agent {
        agent: "explore",
        description: "Find cache writes",
        prompt: "List every place that inserts into or evicts from store::cache::Cache.",
        steps: &[
            "grep(Cache::insert)",
            "read_file(crates/store/src/cache.rs)",
            "grep(evict)",
            "read_file(src/main.rs)",
        ],
        report: "Writes to the cache happen in two places:\n\n- src/main.rs:52 inserts after every upstream fetch\n- crates/store/src/cache.rs:71 evicts the oldest entry once len() passes 1024\n\nNothing writes the cache to disk.",
    },
    Step::Agent {
        agent: "explore",
        description: "Find cache reads",
        prompt: "List every place that reads from store::cache::Cache and what it does on a miss.",
        steps: &[
            "grep(cache.get)",
            "read_file(src/main.rs)",
            "read_file(crates/net/src/client.rs)",
        ],
        report: "Reads happen in src/main.rs:44 (items) and src/main.rs:61 (home).\n\nOn a miss both fall through to the upstream fetch, with the retry policy from crates/net/src/retry.rs.",
    },
    Step::Say(
        "The cache is cold after a restart because it only ever lives in memory.

- **Writes**: `src/main.rs:52` inserts after each upstream fetch; `cache.rs:71` evicts past 1024 entries
- **Reads**: `items` and `home` read it and fall through to the upstream on a miss
- **Persistence**: none, `Cache::new` always starts empty

Saving it on shutdown and loading it in `Cache::new` would keep it warm.",
    ),
];

const ASK: &[Step] = &[
    Step::Think(
        "Keeping the cache warm can be done in more than one way and they cost differently. This is the user's call.",
    ),
    Step::Call {
        name: "read_file",
        args: r#"{"path":"docs/retries.md"}"#,
        ok: true,
        result: "# Retries\n\nTransient upstream failures (429, 502, 503, 504) are retried with exponential backoff.",
        ask: false,
    },
    Step::Ask {
        question: "How should the cache survive a restart?",
        choices: &[
            (
                "Snapshot on shutdown",
                "One file written when the process exits",
            ),
            (
                "Append-only log",
                "Every insert is logged; slower, survives a crash",
            ),
            ("Leave it in memory", "Document that the cache starts cold"),
        ],
        multi: false,
    },
    Step::Say(
        "Noted. I'll plan around that choice and keep the change to `crates/store`; nothing outside it needs to know how the cache is kept.",
    ),
];

const FAILURE: &[Step] = &[
    Step::Say("I'll run the server to see the failure."),
    Step::Call {
        name: "bash",
        args: r#"{"command":"PORT=http cargo run"}"#,
        ok: false,
        result: "exit status 101\nthread 'main' panicked at src/config.rs:9:20:\ncalled `Result::unwrap()` on an `Err` value: ParseIntError { kind: InvalidDigit }\nnote: run with `RUST_BACKTRACE=1` environment variable to display a backtrace",
        ask: true,
    },
    Step::Think(
        "The port is parsed with unwrap, so a bad value crashes with a message that says nothing about PORT. The parse should return an error that names the variable.",
    ),
    Step::Observer {
        note: "The panic comes from the PORT value, not from the server. Fix the parse before touching anything else.",
        reasoning: "The backtrace stops at config.rs:9, before the listener is opened.\nRetrying the same command would fail the same way.",
    },
    Step::Edit {
        name: "edit_file",
        args: r#"{"path":"src/config.rs"}"#,
        diff: CONFIG_DIFF,
    },
    Step::Call {
        name: "bash",
        args: r#"{"command":"PORT=http cargo run"}"#,
        ok: false,
        result: "exit status 1\nerror: PORT must be a number between 1 and 65535, got http",
        ask: true,
    },
    Step::Say(
        "A bad `PORT` no longer panics. The server now stops with a message that says what to fix:

```
error: PORT must be a number between 1 and 65535, got http
```",
    ),
];

#[cfg(test)]
mod tests {
    use super::{SCENARIOS, Step};
    use ui::diffview;

    #[test]
    fn every_call_has_object_arguments_and_every_edit_a_target() {
        for step in SCENARIOS.iter().flat_map(|scenario| scenario.steps) {
            match step {
                Step::Call { args, .. } => {
                    assert!(json::parse(args).unwrap().as_object().is_some());
                }
                Step::Edit { args, diff, .. } => {
                    assert!(json::parse(args).unwrap().as_object().is_some());
                    assert!(diffview::target(diff).is_some());
                }
                _ => {}
            }
        }
    }

    #[test]
    fn scenario_names_are_unique() {
        let mut names: Vec<&str> = SCENARIOS.iter().map(|scenario| scenario.name).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), SCENARIOS.len());
    }
}
