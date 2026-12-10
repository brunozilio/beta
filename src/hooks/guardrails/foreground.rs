use json::Value;
use sdk::{Attempt, Guardrail, Past};

const RUN_TOOL: &str = "bash";
const PACKAGE_RUNNERS: [&str; 4] = ["npm", "yarn", "pnpm", "bun"];
const LONG_SCRIPTS: [&str; 6] = ["start", "dev", "serve", "watch", "preview", "storybook"];
const SERVERS: [&str; 7] = [
    "nodemon",
    "json-server",
    "http-server",
    "live-server",
    "ts-node-dev",
    "uvicorn",
    "gunicorn",
];

pub struct Foreground;

impl Guardrail for Foreground {
    fn name(&self) -> &'static str {
        "foreground"
    }

    fn check(&self, attempt: &Attempt, _past: &[Past]) -> Result<(), String> {
        if attempt.tool != RUN_TOOL {
            return Ok(());
        }
        let Some(command) = attempt.args.get("command").and_then(Value::as_str) else {
            return Ok(());
        };
        let words: Vec<&str> = command
            .split(|c: char| c.is_whitespace() || ";&|()".contains(c))
            .filter(|word| !word.is_empty())
            .collect();
        if !long_running(&words) {
            return Ok(());
        }
        Err(format!(
            "`{command}` keeps running until it is stopped, so bash would wait until it times out; start it with bash_background, read its output with bash_output until it is ready, check it (curl, the tests) and stop it with bash_kill when done"
        ))
    }
}

fn long_running(words: &[&str]) -> bool {
    words.windows(2).any(|pair| script(pair[0], pair[1]))
        || words.windows(3).any(|w| {
            PACKAGE_RUNNERS.contains(&w[0]) && w[1] == "run" && LONG_SCRIPTS.contains(&w[2])
        })
        || words.windows(2).any(|pair| framework(pair[0], pair[1]))
        || words.iter().any(|word| SERVERS.contains(word))
        || words
            .windows(2)
            .any(|pair| pair[0] == "node" && server_file(pair[1]))
        || words
            .windows(3)
            .any(|w| matches!(w, ["python" | "python3", "-m", "http.server"]))
        || compose_up(words)
        || words.windows(2).any(|pair| pair == ["tail", "-f"])
}

fn script(runner: &str, name: &str) -> bool {
    PACKAGE_RUNNERS.contains(&runner) && matches!(name, "start" | "dev" | "serve")
}

fn framework(tool: &str, action: &str) -> bool {
    matches!(
        (tool, action),
        ("next", "dev")
            | ("vite", "dev")
            | ("vite", "preview")
            | ("cypress", "open")
            | ("flask", "run")
            | ("manage.py", "runserver")
            | ("rails", "s")
            | ("rails", "server")
            | ("mvn", "spring-boot:run")
            | ("./mvnw", "spring-boot:run")
            | ("gradle", "bootRun")
            | ("./gradlew", "bootRun")
    )
}

fn server_file(file: &str) -> bool {
    let stem = file.rsplit('/').next().unwrap_or(file);
    (stem.ends_with(".js") || stem.ends_with(".ts") || stem.ends_with(".mjs"))
        && (stem.starts_with("server") || stem.starts_with("app."))
}

fn compose_up(words: &[&str]) -> bool {
    let up = words.windows(2).any(|pair| pair == ["compose", "up"])
        || words
            .windows(2)
            .any(|pair| pair == ["docker-compose", "up"]);
    up && !words
        .iter()
        .any(|word| *word == "-d" || *word == "--detach")
}

#[cfg(test)]
mod tests {
    use super::Foreground;
    use crate::hooks::guardrails::testing::attempt;
    use sdk::Guardrail;

    fn checked(tool: &str, command: &str) -> Result<(), String> {
        let args = json::Value::Object(vec![(
            "command".to_string(),
            json::Value::String(command.to_string()),
        )]);
        Foreground.check(&attempt(tool, &args.to_json(), &[]).get(), &[])
    }

    #[test]
    fn servers_and_watchers_are_sent_to_the_background() {
        for long in [
            "npm start",
            "npm run dev",
            "cd api && node src/server.js",
            "npx nodemon index.js",
            "npx cypress open",
            "docker compose up",
            "python3 -m http.server 8000",
            "./mvnw spring-boot:run",
            "tail -f app.log",
        ] {
            let refused = checked("bash", long).unwrap_err();
            assert!(refused.contains("bash_background"), "{long}");
        }
    }

    #[test]
    fn commands_that_end_run_in_bash_and_the_background_takes_anything() {
        for short in [
            "npm test",
            "npm run build",
            "npx cypress run",
            "node scripts/seed.js",
            "docker compose up -d",
            "./mvnw test",
        ] {
            assert!(checked("bash", short).is_ok(), "{short}");
        }
        assert!(checked("bash_background", "npm start").is_ok());
        assert!(
            Foreground
                .check(&attempt("bash", "{}", &[]).get(), &[])
                .is_ok()
        );
    }
}
