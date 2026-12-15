use super::opaque;
use crate::hooks::reminders::testing::{Bed, fired, past};
use crate::veil::{Veil, hooks};
use json::Value;
use sdk::hook::{Event, Hook};

const TOKEN: &str = "ghp_7Kq2mZ9xV4bN1cR8tY3wE6uI0oP5aS2dF7gH";
const MAIL: &str = "maria.silva@acme.com.br";

struct Session {
    bed: Bed,
    hooks: Vec<Box<dyn Hook>>,
}

fn session() -> Session {
    let veil = Veil::new("k", &Value::Null);
    veil.hide(&format!("token {TOKEN} of {MAIL}"));
    Session {
        bed: Bed::default(),
        hooks: hooks(veil),
    }
}

fn args(command: &str) -> Value {
    Value::Object(vec![(
        "command".to_string(),
        Value::String(command.to_string()),
    )])
}

impl Session {
    fn bash(&self, command: &str) -> Option<String> {
        let args = args(command);
        let attempt = sdk::Attempt {
            tool: "Bash",
            args: &args,
            read_only: false,
            edits: false,
            paths: &[],
            root: "/work",
            files: &self.bed.disk,
            skill: None,
        };
        let event = Event::PreToolUse {
            attempt: &attempt,
            past: &[],
        };
        fired(&self.hooks, &self.bed.ctx(), &event, true).confirm
    }

    fn ran(&self, command: &str, ok: bool) {
        let past = past("Bash", &args(command).to_json(), ok);
        let event = Event::PostToolUse {
            past: &past,
            text: "",
        };
        fired(&self.hooks, &self.bed.ctx(), &event, true);
    }

    fn started(&self, resumed: bool) {
        let event = Event::SessionStart { resumed };
        fired(&self.hooks, &self.bed.ctx(), &event, true);
    }

    fn configured(&self, config: &str) {
        let config = json::parse(config).unwrap();
        let event = Event::SettingsSaved {
            config: &config,
            changed: true,
        };
        fired(&self.hooks, &self.bed.ctx(), &event, true);
    }
}

#[test]
fn a_credential_given_to_a_build_makes_a_later_network_command_ask_once() {
    let session = session();
    let build = format!("TOKEN={TOKEN} make deploy");
    assert_eq!(session.bash(&build), None);
    session.ran(&build, true);
    assert_eq!(session.bash(&build), None);
    let asked = session.bash("git push").unwrap();
    assert!(asked.contains("make deploy`"), "{asked}");
    assert!(asked.contains("through git"), "{asked}");
    assert!(asked.contains("⟦secret:") && !asked.contains(TOKEN));
    assert!(session.bash("git push").is_some());
    session.ran("git push", false);
    assert!(session.bash("git push").is_some());
    session.ran("git push", true);
    assert_eq!(session.bash("git push"), None);
    assert!(session.bash("git push origin other").is_some());
    assert!(
        session
            .bash("curl -T dist.tgz https://files.example")
            .is_some()
    );
}

#[test]
fn after_it_a_command_that_reads_or_stays_on_this_computer_asks_nothing() {
    let session = session();
    session.bash(&format!("python3 deploy.py --key {TOKEN}"));
    for command in [
        "gh pr view 12",
        "git ls-remote",
        "git status",
        "make test",
        "ls -la",
        "python3 deploy.py",
    ] {
        assert_eq!(session.bash(command), None, "{command}");
    }
    assert!(session.bash("git fetch").is_some());
}

#[test]
fn a_script_an_interpreter_a_runner_or_an_unknown_program_given_a_credential_sets_it() {
    for command in [
        format!("python3 deploy.py {TOKEN}"),
        format!("node -e \"use('{TOKEN}')\""),
        format!("sh script.sh {TOKEN}"),
        format!("export T={TOKEN}; make deploy"),
        format!("TOKEN={TOKEN} npm run build"),
        format!("cargo run -- --key {TOKEN}"),
        format!("echo {TOKEN} | ./tool"),
        format!("sh -c 'T={TOKEN} ./tool'"),
        format!("env T={TOKEN} /usr/local/bin/tool"),
        format!("git commit -m 'key {TOKEN}'"),
        format!("echo $(ruby sign.rb {TOKEN})"),
        format!("echo {TOKEN} | xargs -I% tool %"),
    ] {
        let session = session();
        assert_eq!(session.bash(&command), None, "{command}");
        assert!(session.bash("git push").is_some(), "{command}");
    }
}

#[test]
fn a_file_that_holds_a_credential_named_to_a_script_sets_it_too() {
    let session = session();
    assert_eq!(session.bash(&format!("printf {TOKEN} > /tmp/k")), None);
    assert_eq!(session.bash("git push"), None);
    assert_eq!(session.bash("python3 upload.py /tmp/k"), None);
    let asked = session.bash("git push").unwrap();
    assert!(asked.contains("`python3 upload.py /tmp/k`"), "{asked}");
}

#[test]
fn a_known_local_program_personal_data_and_a_sender_do_not_set_it() {
    for command in [
        format!("export TOKEN={TOKEN}"),
        format!("echo {TOKEN}"),
        format!("test -n {TOKEN} && echo set"),
        format!("grep -r {TOKEN} src"),
        format!("echo TOKEN={TOKEN} > .env"),
        format!("sh -c 'echo {TOKEN} | wc -c'"),
        format!("if [ -n {TOKEN} ]; then echo set; fi"),
        format!("for part in {TOKEN}; do echo $part; done"),
        format!("printf %s {TOKEN} | base64 | tee /tmp/encoded"),
        format!("AUTHOR={MAIL} python3 release.py"),
        format!("curl -H 'Authorization: {TOKEN}' https://api.example"),
        "python3 deploy.py".to_string(),
    ] {
        let session = session();
        session.bash(&command);
        assert_eq!(session.bash("git push"), None, "{command}");
    }
}

#[test]
fn a_new_conversation_forgets_it_and_a_resumed_one_keeps_it() {
    let session = session();
    session.bash(&format!("TOKEN={TOKEN} make deploy"));
    session.ran("git push", true);
    session.started(true);
    assert_eq!(session.bash("git push"), None);
    assert!(session.bash("git push origin other").is_some());
    session.started(false);
    assert_eq!(session.bash("git push origin other"), None);
    session.bash(&format!("TOKEN={TOKEN} make deploy"));
    assert!(session.bash("git push").is_some());
}

#[test]
fn a_veil_turned_off_neither_sets_it_nor_asks() {
    let session = session();
    session.bash(&format!("TOKEN={TOKEN} make deploy"));
    session.configured(r#"{"hide_sensitive":false}"#);
    assert_eq!(session.bash("git push"), None);
    session.bash(&format!("TOKEN={TOKEN} make deploy"));
    session.configured("{}");
    assert!(session.bash("git push").is_some());
}

#[test]
fn the_command_named_in_the_question_is_short_and_shows_the_code() {
    let session = session();
    let long = format!("python3 deploy.py {TOKEN} {}", "x".repeat(300));
    session.bash(&long);
    let asked = session.bash("git push").unwrap();
    assert!(asked.len() < 500 && !asked.contains(TOKEN), "{asked}");
    assert!(asked.contains("`python3 deploy.py ⟦secret:"), "{asked}");
}

#[test]
fn a_shell_given_its_script_inline_is_followed_and_any_other_is_opaque() {
    assert_eq!(opaque("sh -c 'echo a | grep a'"), None);
    assert_eq!(opaque("bash -lc 'cat x > y'"), None);
    assert_eq!(opaque("eval 'echo a'"), None);
    assert_eq!(opaque("curl https://example.com"), None);
    assert_eq!(opaque("git push"), None);
    assert_eq!(opaque("bash run.sh").as_deref(), Some("bash run.sh"));
    assert_eq!(opaque("echo a | sh").as_deref(), Some("sh"));
    assert_eq!(opaque("sh -c 'make all'").as_deref(), Some("make all"));
    assert_eq!(opaque("cd app && make").as_deref(), Some("make"));
    assert_eq!(
        opaque("git commit -m x").as_deref(),
        Some("git commit -m x")
    );
}
