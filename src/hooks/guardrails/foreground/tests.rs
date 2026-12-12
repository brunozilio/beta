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
        let refused = checked("Bash", long).unwrap_err();
        assert!(refused.contains("run_in_background: true"), "{long}");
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
        assert!(checked("Bash", short).is_ok(), "{short}");
    }
    let behind = r#"{"command":"npm start","run_in_background":true}"#;
    assert!(
        Foreground
            .check(&attempt("Bash", behind, &[]).get(), &[])
            .is_ok()
    );
    assert!(
        Foreground
            .check(&attempt("Bash", "{}", &[]).get(), &[])
            .is_ok()
    );
}
