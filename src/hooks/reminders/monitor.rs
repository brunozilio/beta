use super::held;
use crate::tools::monitor::Monitors;
use sdk::{Past, Reminder, Show, ToolCtx};
use std::sync::Mutex;

const EVERY_MS: i64 = 5_000;
const MOST_LINES: usize = 50;
const LONGEST_LINE: usize = 500;

struct Heard {
    id: String,
    description: String,
    lines: Vec<String>,
    skipped: usize,
    expired: bool,
}

pub struct Monitor {
    monitors: Monitors,
    heard: Mutex<Vec<Heard>>,
    last: Mutex<Option<i64>>,
}

fn clipped(line: &str) -> String {
    if line.chars().count() <= LONGEST_LINE {
        return line.to_string();
    }
    let kept: String = line.chars().take(LONGEST_LINE).collect();
    format!("{kept}…")
}

impl Heard {
    fn hear(&mut self, text: &str) {
        let lines = text
            .lines()
            .map(str::trim_end)
            .filter(|line| !line.is_empty());
        for line in lines {
            self.lines.push(clipped(line));
            if self.lines.len() > MOST_LINES {
                self.lines.remove(0);
                self.skipped += 1;
            }
        }
    }

    fn note(&self) -> Option<String> {
        if self.expired {
            return Some(format!(
                "Monitor {} ({}) reached its timeout and was stopped; start it again if you still need the watch.",
                self.id, self.description
            ));
        }
        if self.lines.is_empty() {
            return None;
        }
        let skipped = match self.skipped {
            0 => String::new(),
            count => format!("({count} earlier lines skipped)\n"),
        };
        Some(format!(
            "Monitor {} ({}) printed:\n{skipped}{}",
            self.id,
            self.description,
            self.lines.join("\n")
        ))
    }
}

impl Monitor {
    pub fn new(monitors: Monitors) -> Monitor {
        Monitor {
            monitors,
            heard: Mutex::new(Vec::new()),
            last: Mutex::new(None),
        }
    }

    fn listen(&self, ctx: &ToolCtx) {
        let mut heard = held(&self.heard);
        for watch in self.monitors.watched() {
            if watch.until_ms <= ctx.clock.now_ms() {
                let _ = ctx.shell.stop(&watch.id);
                self.monitors.forget(&watch.id);
                heard.retain(|each| each.id != watch.id);
                heard.push(Heard {
                    id: watch.id.clone(),
                    description: watch.description.clone(),
                    lines: Vec::new(),
                    skipped: 0,
                    expired: true,
                });
                continue;
            }
            let Ok(progress) = ctx.shell.read(&watch.id) else {
                self.monitors.forget(&watch.id);
                continue;
            };
            let stopped = progress.exit.is_some_and(|status| status < 0);
            if progress.exit.is_some() {
                self.monitors.forget(&watch.id);
            }
            if stopped {
                heard.retain(|each| each.id != watch.id);
                continue;
            }
            if progress.text.trim().is_empty() && progress.exit.is_none() {
                continue;
            }
            let at = match heard.iter().position(|each| each.id == watch.id) {
                Some(at) => at,
                None => {
                    heard.push(Heard {
                        id: watch.id.clone(),
                        description: watch.description.clone(),
                        lines: Vec::new(),
                        skipped: 0,
                        expired: false,
                    });
                    heard.len() - 1
                }
            };
            heard[at].hear(&progress.text);
        }
    }

    fn deliver(&self, ctx: &ToolCtx) -> Option<String> {
        self.listen(ctx);
        let heard = std::mem::take(&mut *held(&self.heard));
        if heard.is_empty() {
            return None;
        }
        *held(&self.last) = Some(ctx.clock.now_ms());
        let notes: Vec<String> = heard.iter().filter_map(Heard::note).collect();
        for each in heard.iter().filter(|each| !each.lines.is_empty()) {
            let count = match each.lines.len() + each.skipped {
                1 => "1 new line".to_string(),
                many => format!("{many} new lines"),
            };
            let shown = format!("monitor {} ({}): {count}", each.id, each.description);
            ctx.front.show(&Show::Note(&shown));
        }
        (!notes.is_empty()).then(|| notes.join("\n\n"))
    }
}

impl Reminder for Monitor {
    fn name(&self) -> &'static str {
        "monitor"
    }

    fn message(&self, ctx: &ToolCtx, _first: bool) -> Option<String> {
        self.deliver(ctx)
    }

    fn after(&self, ctx: &ToolCtx, _past: &Past, main: bool) -> Option<String> {
        main.then(|| self.deliver(ctx)).flatten()
    }

    fn waiting(&self, ctx: &ToolCtx) -> bool {
        self.listen(ctx);
        let due = held(&self.last).is_none_or(|at| ctx.clock.now_ms() - at >= EVERY_MS);
        due && !held(&self.heard).is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::Monitor;
    use crate::hooks::reminders::testing::{Bed, past};
    use crate::tools::monitor::Monitors;
    use sdk::Reminder;
    use sdk::ports::Shell;

    fn watching(bed: &Bed) -> (Monitor, String) {
        let monitors = Monitors::default();
        let id = bed.disk.start("tail -f app.log", "/work").unwrap();
        monitors.add(&id, "errors", i64::MAX);
        (Monitor::new(monitors), id)
    }

    #[test]
    fn new_lines_reach_the_main_agent_once_with_a_note_on_screen() {
        let bed = Bed::default();
        let (monitor, _) = watching(&bed);
        let ctx = bed.ctx();
        assert_eq!(monitor.message(&ctx, false), None);
        bed.disk.output(0, "ERROR one\n\nERROR two\n");
        assert_eq!(monitor.after(&ctx, &past("Bash", "{}", true), false), None);
        assert_eq!(
            monitor
                .after(&ctx, &past("Bash", "{}", true), true)
                .as_deref(),
            Some("Monitor bg_1 (errors) printed:\nERROR one\nERROR two")
        );
        assert_eq!(monitor.message(&ctx, false), None);
        assert_eq!(bed.screen.notes(), ["monitor bg_1 (errors): 2 new lines"]);
    }

    #[test]
    fn an_idle_session_is_woken_for_new_lines_at_most_every_few_seconds() {
        let bed = Bed::default();
        let (monitor, _) = watching(&bed);
        let ctx = bed.ctx();
        assert!(!monitor.waiting(&ctx));
        bed.disk.output(0, "built\n");
        assert!(monitor.waiting(&ctx));
        assert!(monitor.message(&ctx, false).is_some());
        bed.disk.output(0, "built again\n");
        assert!(!monitor.waiting(&ctx));
        bed.bench.at(5_000);
        assert!(monitor.waiting(&ctx));
    }

    #[test]
    fn only_the_last_lines_are_kept_and_a_stopped_monitor_is_forgotten() {
        let bed = Bed::default();
        let (monitor, id) = watching(&bed);
        let ctx = bed.ctx();
        let many: String = (1..=60).map(|n| format!("line {n}\n")).collect();
        bed.disk.output(0, &many);
        let said = monitor.message(&ctx, false).unwrap();
        assert!(said.contains("(10 earlier lines skipped)\nline 11\n"));
        assert!(said.ends_with("line 60"));
        bed.disk.output(0, "late\n");
        bed.disk.stop(&id).unwrap();
        assert!(!monitor.waiting(&ctx));
        assert_eq!(monitor.message(&ctx, false), None);
    }

    #[test]
    fn a_monitor_that_ends_by_itself_wakes_the_session_with_its_last_lines() {
        let bed = Bed::default();
        let (monitor, id) = watching(&bed);
        let ctx = bed.ctx();
        bed.disk.end(&id, 0);
        bed.disk.output(0, "deployed\n");
        assert!(monitor.waiting(&ctx));
        assert!(monitor.message(&ctx, false).unwrap().ends_with("deployed"));
        assert!(!monitor.waiting(&ctx));
    }

    #[test]
    fn a_monitor_past_its_timeout_is_stopped_and_said_once() {
        let bed = Bed::default();
        let monitors = Monitors::default();
        let id = bed.disk.start("tail -f app.log", "/work").unwrap();
        monitors.add(&id, "errors", 0);
        let monitor = Monitor::new(monitors.clone());
        let said = monitor.message(&bed.ctx(), false).unwrap_or_default();
        assert!(
            said.contains("reached its timeout and was stopped"),
            "{said}"
        );
        assert!(monitors.watched().is_empty());
        assert_eq!(monitor.message(&bed.ctx(), false), None);
    }
}
