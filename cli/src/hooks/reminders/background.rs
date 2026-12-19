use super::held;
use super::hooked::{AFTER, Group, PROMPT, Reminded, STOP, answer, context, done, sent_back};
use sdk::ports::Shell;
use sdk::{Past, Show, ToolCtx};
use std::sync::Mutex;

const LOCAL_ADDRESSES: [&str; 3] = ["localhost:", "127.0.0.1:", "0.0.0.0:"];

const FENCE: &str = "```";

const UNVERIFIED_SERVER: &str = "Your reply points to a local address, but no background command is running, so nothing answers there now. If the reply says it is up, correct that. Unless the person asked for it to keep running, do not start it: tell them how to start it. If they asked, start it with Bash and run_in_background: true and confirm it answers (TaskOutput, or curl). When a port is taken on this machine, check on another one through the project's setting (such as PORT) and leave the project's defaults as they are.";

#[derive(Default)]
pub struct Background {
    announced: Mutex<Vec<String>>,
    reminded: Mutex<bool>,
}

impl Background {
    fn finished(&self, ctx: &ToolCtx) -> Option<String> {
        let mut announced = held(&self.announced);
        let mut notices = Vec::new();
        for job in ctx.shell.jobs() {
            let Some(status) = job.exit.filter(|status| *status >= 0) else {
                continue;
            };
            if announced.contains(&job.id) {
                continue;
            }
            announced.push(job.id.clone());
            let notice = format!(
                "Background command {} ({}) exited with status {status}. Read its output with TaskOutput if needed.",
                job.id, job.command
            );
            ctx.front.show(&Show::Note(&notice));
            notices.push(notice);
        }
        (!notices.is_empty()).then(|| notices.join("\n\n"))
    }
}

fn prose(reply: &str) -> String {
    reply.split(FENCE).step_by(2).collect::<Vec<_>>().join("\n")
}

fn unverified(shell: &dyn Shell, reply: &str) -> bool {
    let prose = prose(reply);
    let local = LOCAL_ADDRESSES
        .iter()
        .any(|address| prose.contains(address));
    local && !shell.jobs().iter().any(|job| job.exit.is_none())
}

impl Background {
    pub(super) fn reminded(self) -> Reminded {
        Group::new("background", self)
            .main(PROMPT, |me, ctx, _| context(me.message(ctx.tools, false)))
            .on(AFTER, |me, ctx, event| {
                context(me.after(ctx.tools, done(event)?.0, ctx.main))
            })
            .main(STOP, |me, ctx, event| {
                sent_back(me.stopping(ctx.tools, answer(event)?))
            })
            .done()
    }

    fn message(&self, ctx: &ToolCtx, _first: bool) -> Option<String> {
        *held(&self.reminded) = false;
        self.finished(ctx)
    }

    fn after(&self, ctx: &ToolCtx, _past: &Past, main: bool) -> Option<String> {
        main.then(|| self.finished(ctx)).flatten()
    }

    fn stopping(&self, ctx: &ToolCtx, answer: &str) -> Option<String> {
        let mut reminded = held(&self.reminded);
        if *reminded || !unverified(ctx.shell, answer) {
            return None;
        }
        *reminded = true;
        Some(UNVERIFIED_SERVER.to_string())
    }
}

#[cfg(test)]
mod tests;
