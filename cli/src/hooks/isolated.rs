use json::Value;
use json::schema::{Field, Schema, optional};
use sdk::ToolCtx;
use sdk::hook::{Event, Hook, HookCtx, HookResult, Update};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

const WAIT_MS: u64 = 60_000;
const ISOLATIONS: [&str; 1] = ["worktree"];
const EVENTS: [&str; 2] = ["SubagentStart", "SubagentStop"];

struct Worktree {
    thread: String,
    folder: String,
    branch: String,
    base: String,
}

type Made = Arc<Mutex<Vec<Worktree>>>;

struct Isolated {
    event: &'static str,
    made: Made,
}

pub fn option() -> Field {
    optional(
        "isolation",
        Schema::Choice(&ISOLATIONS),
        "worktree gives the agent its own git worktree of the workspace; it is removed when the agent changes nothing",
    )
}

pub fn hooks() -> Vec<Box<dyn Hook>> {
    let made = Made::default();
    let hook = |event| {
        Box::new(Isolated {
            event,
            made: Arc::clone(&made),
        }) as Box<dyn Hook>
    };
    EVENTS.into_iter().map(hook).collect()
}

fn quoted(text: &str) -> String {
    format!("'{}'", text.replace('\'', "'\\''"))
}

fn ran(ctx: &ToolCtx, command: &str, folder: &str) -> Result<String, String> {
    let output = ctx.shell.run(command, folder, WAIT_MS)?;
    match output.status {
        0 => Ok(output.text.trim().to_string()),
        status => Err(format!(
            "`{command}` exited with status {status}: {}",
            output.text.trim()
        )),
    }
}

pub fn wanted(args: &Value) -> bool {
    args.get("isolation").and_then(Value::as_str) == Some(ISOLATIONS[0])
}

pub fn open(ctx: &ToolCtx, thread: &str) -> Result<(String, String, String), String> {
    let base = ran(ctx, "git rev-parse HEAD", ctx.root).map_err(|problem| {
        format!("isolation needs the workspace to be a git repository with a commit ({problem}); run the agent without isolation")
    })?;
    let folder = format!("{}/{}/worktrees/{thread}", ctx.root, toolbox::brand::FOLDER);
    let branch = format!("agent/{thread}");
    let command = format!(
        "git worktree add -b {} {} HEAD",
        quoted(&branch),
        quoted(&folder)
    );
    ran(ctx, &command, ctx.root)
        .map_err(|problem| format!("the agent's worktree could not be made ({problem})"))?;
    Ok((folder, branch, base))
}

fn close(ctx: &ToolCtx, made: &Worktree) -> String {
    let changed =
        ran(ctx, "git status --porcelain", &made.folder).map_or(true, |text| !text.is_empty());
    let head = ran(ctx, "git rev-parse HEAD", &made.folder).unwrap_or_default();
    if changed || head != made.base {
        return format!(
            "The agent worked in the worktree {} on the branch {}; it is kept for you to review or merge.",
            made.folder, made.branch
        );
    }
    let removed = format!(
        "git worktree remove {} && git branch -D {}",
        quoted(&made.folder),
        quoted(&made.branch)
    );
    match ran(ctx, &removed, ctx.root) {
        Ok(_) => "The agent changed nothing, so its worktree was removed.".to_string(),
        Err(problem) => format!(
            "The agent changed nothing, but its worktree {} could not be removed ({problem}).",
            made.folder
        ),
    }
}

impl Isolated {
    fn made(&self) -> MutexGuard<'_, Vec<Worktree>> {
        self.made.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn started(&self, ctx: &HookCtx, thread: &str) -> Result<HookResult, String> {
        let (folder, branch, base) = open(ctx.tools, thread)?;
        self.made().push(Worktree {
            thread: thread.to_string(),
            folder: folder.clone(),
            branch,
            base,
        });
        Ok(HookResult::update(Update::Root(folder)))
    }

    fn stopped(&self, ctx: &HookCtx, thread: &str, ok: bool, report: &str) -> HookResult {
        let mut made = self.made();
        let Some(at) = made.iter().position(|each| each.thread == thread) else {
            return HookResult::default();
        };
        let worktree = made.remove(at);
        drop(made);
        match ok {
            true => {
                let note = close(ctx.tools, &worktree);
                HookResult::update(Update::Report(format!("{report}\n\n{note}")))
            }
            false => HookResult::default(),
        }
    }
}

impl Hook for Isolated {
    fn name(&self) -> &str {
        "isolated"
    }

    fn event(&self) -> &str {
        self.event
    }

    fn run(&self, ctx: &HookCtx, event: &Event) -> Result<HookResult, String> {
        match event {
            Event::SubagentStart { thread, args, .. } if wanted(args) => self
                .started(ctx, thread)
                .or_else(|problem| Ok(HookResult::block(problem))),
            Event::SubagentStop {
                thread, ok, report, ..
            } => Ok(self.stopped(ctx, thread, *ok, report)),
            _ => Ok(HookResult::default()),
        }
    }
}

#[cfg(test)]
mod tests;
