use super::{DETACHED, Launcher, Relay, Task, task_path};
use crate::metrics::fields::{object, string, text};
use json::Value;
use json::schema::{Field, Schema, optional};
use sdk::hook::{Agents, Event, Hook, HookCtx, HookResult, Update};
use std::sync::{Arc, PoisonError};

pub const CHORE: &str = "Chore";

const BACKGROUND: &str = "run_in_background";
const NO_LAUNCHER: &str =
    "this program cannot start background agents here; run the agent without background";

type Launch = Option<Arc<dyn Launcher>>;

struct Started {
    launcher: Launch,
    home: String,
}

struct Chore {
    launcher: Launch,
    home: String,
}

struct Served {
    home: String,
}

pub fn option() -> Field {
    optional(
        BACKGROUND,
        Schema::Boolean,
        "Run it apart and carry on: for long work you do not need to wait for. It runs in a separate process and the call returns at once; its report arrives later as a message.",
    )
}

pub fn hooks(launcher: Launch, home: &str) -> Vec<Box<dyn Hook>> {
    vec![
        Box::new(Started {
            launcher: launcher.clone(),
            home: home.to_string(),
        }),
        Box::new(Chore {
            launcher,
            home: home.to_string(),
        }),
        Box::new(Served {
            home: home.to_string(),
        }),
    ]
}

pub fn chore(agent: &str, label: &str, prompt: &str, metadata: Value) -> Value {
    object(vec![
        ("agent", string(agent)),
        ("label", string(label)),
        ("prompt", string(prompt)),
        ("metadata", metadata),
    ])
}

fn metadata(ctx: &HookCtx) -> Value {
    ctx.metadata
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
}

const UNIQUE: usize = 8;

fn launch(ctx: &HookCtx, (launcher, home): (&Launch, &str), task: Task) -> Result<String, String> {
    let launcher = launcher.as_ref().ok_or(NO_LAUNCHER)?;
    let files = ctx.tools.files;
    let unique = ctx.tools.random.token(UNIQUE);
    let name = format!("{}-{}-{unique}", task.id, task.parent);
    let path = task_path(home, &name)?;
    files.write(&path, &task.value().to_json())?;
    let job = launcher.agent(ctx.tools.shell, &name).inspect_err(|_| {
        let _ = files.remove(&path);
    })?;
    Ok(format!("{} in the background as {job}", task.id))
}

fn given(args: &Value, key: &str) -> Option<String> {
    args.get(key).and_then(Value::as_str).map(str::to_string)
}

impl Started {
    fn started(&self, ctx: &HookCtx, event: &Event) -> Result<String, String> {
        let Event::SubagentStart {
            agent,
            thread,
            prompt,
            args,
            root,
            messages,
            ..
        } = *event
        else {
            return Err(NO_LAUNCHER.to_string());
        };
        let task = Task {
            parent: ctx.session.to_string(),
            id: thread.to_string(),
            agent: agent.to_string(),
            label: text(args, "description").to_string(),
            prompt: prompt.to_string(),
            metadata: metadata(ctx),
            history: messages.to_vec(),
            quiet: false,
            root: (root != ctx.root).then(|| root.to_string()),
            model: given(args, "model"),
            effort: given(args, "effort"),
        };
        let job = launch(ctx, (&self.launcher, &self.home), task)?;
        Ok(format!("Started {job}. {DETACHED}"))
    }
}

impl Hook for Started {
    fn name(&self) -> &str {
        "background"
    }

    fn event(&self) -> &str {
        "SubagentStart"
    }

    fn run(&self, ctx: &HookCtx, event: &Event) -> Result<HookResult, String> {
        let Event::SubagentStart { args, .. } = event else {
            return Ok(HookResult::default());
        };
        if args.get(BACKGROUND) != Some(&Value::Bool(true)) {
            return Ok(HookResult::default());
        }
        Ok(match self.started(ctx, event) {
            Ok(report) => HookResult::update(Update::Report(report)),
            Err(problem) => HookResult::block(problem),
        })
    }
}

impl Hook for Chore {
    fn name(&self) -> &str {
        "background_chore"
    }

    fn event(&self) -> &str {
        CHORE
    }

    fn run(&self, ctx: &HookCtx, event: &Event) -> Result<HookResult, String> {
        let Event::Custom { input, .. } = event else {
            return Ok(HookResult::default());
        };
        let agent = text(input, "agent");
        let task = Task {
            parent: ctx.session.to_string(),
            id: format!("{agent}-chore"),
            agent: agent.to_string(),
            label: text(input, "label").to_string(),
            prompt: text(input, "prompt").to_string(),
            metadata: input.get("metadata").cloned().unwrap_or(Value::Null),
            history: Vec::new(),
            quiet: true,
            root: None,
            model: None,
            effort: None,
        };
        Ok(match launch(ctx, (&self.launcher, &self.home), task) {
            Ok(started) => HookResult::context(started),
            Err(problem) => HookResult::block(problem),
        })
    }
}

impl Hook for Served {
    fn name(&self) -> &str {
        "background_relay"
    }

    fn event(&self) -> &str {
        "PostToolUse"
    }

    fn agents(&self) -> Agents {
        Agents::Main
    }

    fn run(&self, ctx: &HookCtx, _event: &Event) -> Result<HookResult, String> {
        let relay = Relay {
            files: ctx.tools.files,
            home: &self.home,
        };
        relay.serve(ctx.session, ctx.tools.front);
        Ok(HookResult::default())
    }
}

#[cfg(test)]
mod tests;
