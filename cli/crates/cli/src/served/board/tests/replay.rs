use super::{Still, World, started_with};
use builtin::hooks::{guardrails, housed};
use builtin::modes::{self, Current};
use builtin::tools::placed::Placed;
use json::Value;
use local::sandbox::network::Network;
use local::sandbox::{Sandbox, Settings};
use local::shell::Shell;
use sdk::hook::{By, Event, Hook, HookCtx, SpanRef, TurnRef, Update};
use sdk::{Attempt, Tool, ToolCtx};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::sync::Mutex;
use testkit::Rig;

const RUNTIME: &str = r#"#!/bin/sh
[ "$1" = run ] && exec cat
[ "$1" = exec ] || exit 0
shift
while :; do
  case "$1" in
  -i) shift ;;
  -w) cd "$2" || exit 1; shift 2 ;;
  -e) case "$2" in *=*) export "$2" ;; esac; shift 2 ;;
  *) break ;;
  esac
done
shift
HOME=/tmp/no-such-home exec "$@"
"#;

const FILES: [&str; 9] = [
    "core/providers/src/one/account.rs",
    "core/providers/src/two/account.rs",
    "core/providers/src/one/mod.rs",
    "core/runtime/src/batch.rs",
    "cli/src/signin/signed.rs",
    "cli/src/app/machine.rs",
    "cli/src/store/usage.rs",
    "cli/page/app.js",
    "cli/page/kit.js",
];

const CALLS: [(&str, &str); 12] = [
    (
        "Bash",
        r#"{"command":"cd shop && which shop; ls ~/.beta 2>/dev/null | head -40; du -sh ~/.beta 2>/dev/null; cat a.ts; grep -n \"fn limits\\|fn x\" -A22 cli/src/signin/*.rs | head -120"}"#,
    ),
    (
        "Bash",
        r#"{"command":"cd shop && grep -rn 'fn limits' cli/src | head; sed -n 1,80p cli/src/store/usage.rs; ls target 2>/dev/null || true"}"#,
    ),
    (
        "Bash",
        r#"{"command":"cat core/providers/src/{one,two}/account.rs | grep -n \"fn limits\" -A22; sed -n 1,2p core/providers/src/one/mod.rs; cat core/none.rs 2>/dev/null | head -60"}"#,
    ),
    (
        "Bash",
        r#"{"command":"grep -n \"limits\\|/api/x\" -r cli/page/{app,kit}.js | head -20; cat cli/page/app.js | sed -n 1,95p; sed -n 1,60p cli/src/store/usage.rs"}"#,
    ),
    (
        "Grep",
        r#"{"pattern":"fn limits\\(","path":"core/providers/src","output_mode":"content","-A":20}"#,
    ),
    (
        "Grep",
        r#"{"pattern":"fn limits|TIMEOUT","path":"cli/src","glob":"**/{signed,usage}*.rs","output_mode":"content"}"#,
    ),
    ("Read", r#"{"file_path":"core/runtime/src/batch.rs"}"#),
    (
        "Read",
        r#"{"file_path":"cli/src/signin/signed.rs","limit":160}"#,
    ),
    ("Read", r#"{"file_path":"cli/src/app/machine.rs"}"#),
    ("Read", r#"{"file_path":"cli/src/store/usage.rs"}"#),
    (
        "Grep",
        r#"{"pattern":"limits","path":"cli","output_mode":"content","glob":"*.{rs,js}","-C":4}"#,
    ),
    ("Read", r#"{"file_path":"core/providers/src/one/mod.rs"}"#),
];

struct Session<'w> {
    world: &'w World,
    shell: Shell,
    tools: Vec<Box<dyn Tool>>,
    hooks: Vec<Box<dyn Hook>>,
    mode: Current,
}

fn contained(world: &World) -> Shell {
    let runtime = world.base.join("runtime").to_string_lossy().into_owned();
    fs::write(&runtime, RUNTIME).unwrap();
    fs::set_permissions(&runtime, fs::Permissions::from_mode(0o755)).unwrap();
    let settings = Settings {
        runtime,
        image: "x".to_string(),
        network: Network::Off,
        memory: String::new(),
        cpus: String::new(),
        mounts: Vec::new(),
        variables: Vec::new(),
    };
    let sandbox = Sandbox::new(settings, &world.root).hiding(&world.home);
    assert!(sandbox.holds_task());
    Shell::new(super::environment()).confined(sandbox)
}

impl Session<'_> {
    fn new(world: &World) -> Session<'_> {
        let mode = Current::default();
        mode.set(modes::named("plan").unwrap());
        mode.contained().begin();
        mode.contained().enter();
        let trees = toolbox::tasks::repositories(Path::new(&world.home), Path::new(&world.root));
        let user = world.base.to_string_lossy();
        let held = guardrails::checkouts(&local::files::Files, &world.root);
        let mut hooks: Vec<Box<dyn Hook>> = housed::hook(&world.root, &trees).into_iter().collect();
        let homes = (&*user, world.home.as_str());
        hooks.extend(guardrails::held(held, &Value::Null, homes, true).hooks);
        hooks.push(guardrails::store(&world.home, &user, true));
        hooks.push(guardrails::sandboxed());
        hooks.push(modes::judge(&mode));
        Session {
            world,
            shell: contained(world),
            tools: builtin::tools::all_in(&Placed::new(&trees, mode.contained())),
            hooks,
            mode,
        }
    }

    fn judged(
        &self,
        ctx: &ToolCtx,
        tool: &dyn Tool,
        args: &Value,
    ) -> Result<Option<Value>, String> {
        let paths = tool.declared(ctx, args);
        let attempt = Attempt {
            tool: tool.name(),
            args,
            read_only: tool.read_only() || tool.read_only_for(args),
            edits: tool.edits(),
            paths: &paths,
            root: &self.world.root,
            files: &local::files::Files,
            skill: None,
        };
        let metadata = Mutex::new(Value::Null);
        let hooked = HookCtx {
            session: "session",
            metadata: &metadata,
            turn: TurnRef::default(),
            thread: "main",
            main: true,
            by: By::Agent("main"),
            root: &self.world.root,
            tools: ctx,
            core: &Still,
            span: SpanRef::default(),
        };
        let event = Event::PreToolUse {
            attempt: &attempt,
            past: &[],
        };
        for hook in self
            .hooks
            .iter()
            .filter(|hook| hook.event() == event.name())
        {
            let answer = hook.run(&hooked, &event)?;
            if let Some(Update::Args(args)) = answer.update {
                return Ok(Some(args));
            }
            if let Some(why) = answer.block.or(answer.confirm) {
                return Err(why);
            }
        }
        Ok(None)
    }

    fn call(&self, name: &str, args: &Value) -> Result<String, String> {
        let rig = Rig::new();
        let ctx = ToolCtx {
            root: &self.world.root,
            files: &local::files::Files,
            shell: &self.shell,
            ..rig.ctx()
        };
        let tool = self.tools.iter().find(|tool| tool.name() == name).unwrap();
        match self.judged(&ctx, tool.as_ref(), args)? {
            None => tool.run(&ctx, args),
            Some(args) => {
                assert_eq!(self.judged(&ctx, tool.as_ref(), &args)?, None);
                tool.run(&ctx, &args)
            }
        }
    }

    fn bash(&self, command: &str) -> Result<String, String> {
        let command = Value::String(command.to_string());
        self.call(
            "Bash",
            &Value::Object(vec![("command".to_string(), command)]),
        )
    }
}

fn shop(name: &str) -> World {
    let world = started_with(name, &["shop"]);
    for file in FILES {
        let at = Path::new(&world.root).join("shop").join(file);
        fs::create_dir_all(at.parent().unwrap()).unwrap();
        fs::write(at, "fn limits() {}\nfn other() {}\n").unwrap();
    }
    world
}

#[test]
fn the_twelve_calls_a_real_plan_lost_all_work() {
    let world = shop("replay");
    let session = Session::new(&world);
    session.bash("cd shop && ls").unwrap();
    let failed: Vec<String> = CALLS
        .iter()
        .filter_map(|(tool, args)| {
            let answer = session.call(tool, &json::parse(args).unwrap());
            let lost = |text: &String| text.contains("No such file") || !text.contains("limits");
            match answer {
                Ok(text) if !lost(&text) => None,
                other => Some(format!("{tool} {args}: {other:?}")),
            }
        })
        .collect();
    assert_eq!(failed.len(), 0, "{failed:#?}");
}

#[test]
fn inside_the_container_only_what_reaches_something_real_is_refused() {
    let world = shop("inside");
    let session = Session::new(&world);
    let (home, root) = (&world.home, &world.root);
    for command in [
        format!("ls {home}/people.json; true"),
        "cat /etc/hosts > /dev/null; echo x".to_string(),
        "cd /usr && ls > /dev/null".to_string(),
        "pwd".to_string(),
    ] {
        session.bash(&command).unwrap();
    }
    fs::write(Path::new(root).join("shop/.env"), "KEY=1").unwrap();
    session.mode.set(modes::named("accept_edits").unwrap());
    for command in [
        format!("rm -rf {home}/repos/server/acme/shop/.git/objects"),
        "cat .env".to_string(),
        "cat ./{a.ts,.env}".to_string(),
        "echo x > .git/hooks/post-commit".to_string(),
        "echo x > ../.agents/settings.json".to_string(),
    ] {
        session.bash("cd shop").unwrap();
        assert!(session.bash(&command).is_err(), "{command}");
    }
    let write = format!(r#"{{"file_path":"{home}/people.json","content":"x"}}"#);
    let told = session.call("Write", &json::parse(&write).unwrap());
    assert!(told.unwrap_err().contains("guardrail"));
}
