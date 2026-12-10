use super::held;
use sdk::ports::Shell;
use sdk::{Past, Reminder, Show, ToolCtx};
use std::sync::Mutex;

const LOCAL_ADDRESSES: [&str; 3] = ["localhost:", "127.0.0.1:", "0.0.0.0:"];

const UNVERIFIED_SERVER: &str = "Your reply points to a local address, but no background command is running. A server started with bash stops when that call ends. Start it with bash_background, confirm it answers (bash_output, or curl), then reply. If it is not meant to be running, tell the person how to start it instead.";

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
                "Background command {} ({}) exited with status {status}. Read its output with bash_output if needed.",
                job.id, job.command
            );
            ctx.front.show(&Show::Note(&notice));
            notices.push(notice);
        }
        (!notices.is_empty()).then(|| notices.join("\n\n"))
    }
}

fn unverified(shell: &dyn Shell, reply: &str) -> bool {
    let local = LOCAL_ADDRESSES
        .iter()
        .any(|address| reply.contains(address));
    local && !shell.jobs().iter().any(|job| job.exit.is_none())
}

impl Reminder for Background {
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
mod tests {
    use super::Background;
    use crate::hooks::reminders::testing::{Bed, past};
    use sdk::Reminder;
    use sdk::ports::Shell;

    #[test]
    fn a_command_that_ended_by_itself_is_told_once_and_shown_as_a_note() {
        let bed = Bed::default();
        let (ctx, step) = (bed.ctx(), past("bash", "{}", true));
        let background = Background::default();
        let id = bed.disk.start("npm test -- --watch", "/work").unwrap();
        assert_eq!(background.message(&ctx, true), None);
        bed.disk.end(&id, 1);
        let notice = "Background command bg_1 (npm test -- --watch) exited with status 1. Read its output with bash_output if needed.";
        assert_eq!(background.after(&ctx, &step, false), None);
        assert_eq!(background.after(&ctx, &step, true).as_deref(), Some(notice));
        assert_eq!(background.message(&ctx, false), None);
        assert_eq!(bed.screen.notes(), vec![notice.to_string()]);
    }

    #[test]
    fn a_command_that_was_stopped_is_not_told() {
        let bed = Bed::default();
        let id = bed.disk.start("npm start", "/work").unwrap();
        bed.disk.stop(&id).unwrap();
        assert_eq!(Background::default().message(&bed.ctx(), false), None);
    }

    #[test]
    fn a_local_address_without_a_running_command_is_sent_back_once_per_message() {
        let bed = Bed::default();
        let ctx = bed.ctx();
        let background = Background::default();
        let reply = "The app is up at http://localhost:3000";
        assert!(
            background
                .stopping(&ctx, reply)
                .unwrap()
                .contains("bash_background")
        );
        assert_eq!(background.stopping(&ctx, reply), None);
        background.message(&ctx, false);
        let id = bed.disk.start("npm start", "/work").unwrap();
        assert_eq!(background.stopping(&ctx, reply), None);
        assert_eq!(background.stopping(&ctx, "The tests pass."), None);
        bed.disk.end(&id, 0);
        assert!(background.stopping(&ctx, "Open 127.0.0.1:8080").is_some());
    }
}
