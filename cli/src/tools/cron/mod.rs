mod durable;
mod list;
mod schedule;

pub use durable::Approving;
pub use schedule::{Schedule, offset};

use super::args;
use crate::hooks::reminders::{Group, IDLE, PROMPT, Reminded, context, woken};
use json::Value;
use json::schema::{Schema, optional, required};
use sdk::{Tool, ToolCtx};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

const MONTH_MS: i64 = 30 * 24 * 3_600_000;
const MOST: usize = 50;

struct Job {
    id: String,
    cron: String,
    schedule: Schedule,
    prompt: String,
    recurring: bool,
    next_ms: i64,
    until_ms: i64,
}

#[derive(Default)]
struct Book {
    jobs: Vec<Job>,
    offset: Option<i64>,
    home: String,
    approving: Option<Approving>,
}

#[derive(Clone, Default)]
pub struct Crons(Arc<Mutex<Book>>);

impl Crons {
    pub fn kept(home: &str) -> Crons {
        let crons = Crons::default();
        crons.held().home = home.to_string();
        crons
    }

    pub fn approving(self, approving: Approving) -> Crons {
        self.held().approving = Some(approving);
        self
    }

    fn home(&self) -> String {
        self.held().home.clone()
    }

    fn held(&self) -> MutexGuard<'_, Book> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn offset(&self, ctx: &ToolCtx) -> i64 {
        if let Some(known) = self.held().offset {
            return known;
        }
        let said = ctx.shell.run("date +%z", ctx.root, 5_000);
        let found = said
            .ok()
            .and_then(|out| schedule::offset(&out.text))
            .unwrap_or(0);
        self.held().offset = Some(found);
        found
    }

    fn due(&self, now_ms: i64) -> Vec<String> {
        let mut book = self.held();
        let offset = book.offset.unwrap_or(0);
        let mut said = Vec::new();
        for job in book.jobs.iter_mut().filter(|job| job.next_ms <= now_ms) {
            let last = !job.recurring || now_ms >= job.until_ms;
            let ending = match (job.recurring, last) {
                (true, true) => " This is its last run: recurring tasks end after 30 days.",
                _ => "",
            };
            said.push(format!(
                "Scheduled task {} ({}) is due now.{ending} Do what it asks:\n{}",
                job.id, job.cron, job.prompt
            ));
            job.next_ms = match last {
                true => i64::MAX,
                false => job.schedule.next_after(now_ms, offset).unwrap_or(i64::MAX),
            };
        }
        book.jobs.retain(|job| job.next_ms != i64::MAX);
        said
    }
}

fn when(next_ms: i64, offset: i64) -> String {
    toolbox::calendar::spoken(next_ms / 1000 + offset * 60)
}

pub fn tools(crons: &Crons) -> Vec<Box<dyn Tool>> {
    vec![
        Box::new(CronCreate(crons.clone())),
        Box::new(CronDelete(crons.clone())),
        Box::new(CronList(crons.clone())),
    ]
}

pub fn reminder(crons: &Crons) -> Reminded {
    Scheduled(crons.clone()).reminded()
}

pub struct CronCreate(Crons);
pub struct CronDelete(Crons);
pub struct CronList(Crons);
pub struct Scheduled(Crons);

impl Tool for CronCreate {
    fn name(&self) -> &'static str {
        "CronCreate"
    }

    fn description(&self) -> &'static str {
        "Schedule a prompt to come back to you at a future time, once or on a schedule. Use a standard 5-field cron in the person's local time: minute hour day-of-month month day-of-week (\"*/5 * * * *\" every 5 minutes, \"0 9 * * 1-5\" weekdays at 9am, \"30 14 28 2 *\" once on Feb 28 at 2:30pm with recurring false). When the time is approximate, pick a minute that is not 0 or 30. Jobs live only in this session, fire only while it waits for the person, and a recurring one ends after 30 days. With durable true the task is kept as a watch the daemon runs, with or without this session, and each match runs the prompt in a session of its own or, with `workflow`, starts that workflow. To react the moment something changes, use Monitor instead."
    }

    fn schema(&self) -> Schema {
        Schema::Object(vec![
            required(
                "cron",
                Schema::String,
                "Standard 5-field cron expression in local time: \"M H DoM Mon DoW\"",
            ),
            optional(
                "prompt",
                Schema::String,
                "The prompt to enqueue at each fire time; a durable task with a workflow may leave it out",
            ),
            optional(
                "recurring",
                Schema::Boolean,
                "true (the default) fires on every match until deleted or after 30 days; false fires once, then the job is deleted",
            ),
            optional(
                "durable",
                Schema::Boolean,
                "true keeps the task as a watch the daemon runs, with or without this session, until it is deleted",
            ),
            optional(
                "workflow",
                Schema::String,
                "With durable: the workflow each match starts",
            ),
        ])
    }

    fn read_only(&self) -> bool {
        true
    }

    fn read_only_for(&self, input: &Value) -> bool {
        !args::flag(input, "durable")
    }

    fn run(&self, ctx: &ToolCtx, input: &Value) -> Result<String, String> {
        let cron = args::filled(input, "cron")?.trim();
        let text = |key: &str| input.get(key).and_then(Value::as_str).unwrap_or("");
        let (prompt, workflow) = (text("prompt"), text("workflow"));
        let schedule = Schedule::parse(cron)?;
        if matches!(input.get("durable"), Some(Value::Bool(true))) {
            let asked = durable::Asked {
                cron,
                prompt,
                workflow,
            };
            let approving = self.0.held().approving.clone();
            return durable::create(ctx, &self.0.home(), &asked, approving.as_ref());
        }
        if !workflow.trim().is_empty() {
            return Err(
                "a workflow starts only from a durable task; set durable to true".to_string(),
            );
        }
        if prompt.trim().is_empty() {
            return Err("prompt is empty; say what the task does".to_string());
        }
        let recurring = !matches!(input.get("recurring"), Some(Value::Bool(false)));
        let offset = self.0.offset(ctx);
        let now = ctx.clock.now_ms();
        let next_ms = schedule.next_after(now, offset).ok_or_else(|| {
            format!("{cron:?} never matches in the next year; check the day and month")
        })?;
        let id = ctx.random.token(8);
        let mut book = self.0.held();
        if book.jobs.len() >= MOST {
            return Err(format!(
                "this session already holds {MOST} scheduled tasks; delete some with CronDelete"
            ));
        }
        book.jobs.push(Job {
            id: id.clone(),
            cron: cron.to_string(),
            schedule,
            prompt: prompt.to_string(),
            recurring,
            next_ms,
            until_ms: now + MONTH_MS,
        });
        let kind = if recurring {
            "recurring, ends after 30 days"
        } else {
            "once"
        };
        Ok(format!(
            "Scheduled {id} ({cron}, {kind}); next run {}. Delete it with CronDelete.",
            when(next_ms, offset)
        ))
    }
}

impl Tool for CronDelete {
    fn name(&self) -> &'static str {
        "CronDelete"
    }

    fn description(&self) -> &'static str {
        "Cancel a task scheduled with CronCreate."
    }

    fn schema(&self) -> Schema {
        Schema::Object(vec![required(
            "id",
            Schema::String,
            "Job ID returned by CronCreate",
        )])
    }

    fn read_only(&self) -> bool {
        true
    }

    fn run(&self, ctx: &ToolCtx, input: &Value) -> Result<String, String> {
        let id = args::filled(input, "id")?;
        if let Some(deleted) = durable::delete(ctx, &self.0.home(), id) {
            return deleted;
        }
        let mut book = self.0.held();
        let before = book.jobs.len();
        book.jobs.retain(|job| job.id != id);
        match book.jobs.len() < before {
            true => Ok(format!("Deleted {id}")),
            false => Err(format!(
                "no scheduled task has the id {id}; CronList shows them"
            )),
        }
    }
}

impl Scheduled {
    fn reminded(self) -> Reminded {
        Group::new("cron", self)
            .main(PROMPT, |me, ctx, _| context(me.message(ctx.tools)))
            .main(IDLE, |me, ctx, _| woken(me.message(ctx.tools)))
            .done()
    }

    fn message(&self, ctx: &ToolCtx) -> Option<String> {
        let due = self.0.due(ctx.clock.now_ms());
        (!due.is_empty()).then(|| due.join("\n\n"))
    }
}

#[cfg(test)]
mod tests;
