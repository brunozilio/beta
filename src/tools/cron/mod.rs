mod schedule;

use super::args;
use json::Value;
use json::schema::{Schema, optional, required};
use schedule::Schedule;
use sdk::{Past, Reminder, Tool, ToolCtx};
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
}

#[derive(Clone, Default)]
pub struct Crons(Arc<Mutex<Book>>);

impl Crons {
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
    sys::calendar::spoken(next_ms / 1000 + offset * 60)
}

pub fn tools(crons: &Crons) -> Vec<Box<dyn Tool>> {
    vec![
        Box::new(CronCreate(crons.clone())),
        Box::new(CronDelete(crons.clone())),
        Box::new(CronList(crons.clone())),
    ]
}

pub fn reminder(crons: &Crons) -> Box<dyn Reminder> {
    Box::new(Scheduled(crons.clone()))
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
        "Schedule a prompt to come back to you at a future time, once or on a schedule. Use a standard 5-field cron in the person's local time: minute hour day-of-month month day-of-week (\"*/5 * * * *\" every 5 minutes, \"0 9 * * 1-5\" weekdays at 9am, \"30 14 28 2 *\" once on Feb 28 at 2:30pm with recurring false). When the time is approximate, pick a minute that is not 0 or 30. Jobs live only in this session, fire only while it waits for the person, and a recurring one ends after 30 days. To react the moment something changes, use Monitor instead."
    }

    fn schema(&self) -> Schema {
        Schema::Object(vec![
            required(
                "cron",
                Schema::String,
                "Standard 5-field cron expression in local time: \"M H DoM Mon DoW\"",
            ),
            required(
                "prompt",
                Schema::String,
                "The prompt to enqueue at each fire time",
            ),
            optional(
                "recurring",
                Schema::Boolean,
                "true (the default) fires on every match until deleted or after 30 days; false fires once, then the job is deleted",
            ),
            optional(
                "durable",
                Schema::Boolean,
                "Has no effect: every job lives only in this session",
            ),
        ])
    }

    fn read_only(&self) -> bool {
        true
    }

    fn run(&self, ctx: &ToolCtx, input: &Value) -> Result<String, String> {
        let cron = args::filled(input, "cron")?.trim();
        let prompt = args::filled(input, "prompt")?;
        let schedule = Schedule::parse(cron)?;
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

    fn run(&self, _ctx: &ToolCtx, input: &Value) -> Result<String, String> {
        let id = args::filled(input, "id")?;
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

impl Tool for CronList {
    fn name(&self) -> &'static str {
        "CronList"
    }

    fn description(&self) -> &'static str {
        "List the tasks scheduled with CronCreate in this session."
    }

    fn schema(&self) -> Schema {
        Schema::Object(Vec::new())
    }

    fn read_only(&self) -> bool {
        true
    }

    fn run(&self, _ctx: &ToolCtx, _input: &Value) -> Result<String, String> {
        let book = self.0.held();
        let offset = book.offset.unwrap_or(0);
        let lines: Vec<String> = book
            .jobs
            .iter()
            .map(|job| {
                let kind = if job.recurring { "recurring" } else { "once" };
                format!(
                    "- {} ({}, {kind}): next run {}: {}",
                    job.id,
                    job.cron,
                    when(job.next_ms, offset),
                    job.prompt
                )
            })
            .collect();
        match lines.is_empty() {
            true => Ok("No scheduled tasks".to_string()),
            false => Ok(lines.join("\n")),
        }
    }
}

impl Reminder for Scheduled {
    fn name(&self) -> &'static str {
        "cron"
    }

    fn message(&self, ctx: &ToolCtx, _first: bool) -> Option<String> {
        let due = self.0.due(ctx.clock.now_ms());
        (!due.is_empty()).then(|| due.join("\n\n"))
    }

    fn after(&self, _ctx: &ToolCtx, _past: &Past, _main: bool) -> Option<String> {
        None
    }

    fn waiting(&self, ctx: &ToolCtx) -> bool {
        let now = ctx.clock.now_ms();
        self.0.held().jobs.iter().any(|job| job.next_ms <= now)
    }
}

#[cfg(test)]
mod tests;
