use super::{CronList, durable, when};
use json::Value;
use json::schema::Schema;
use sdk::{Tool, ToolCtx};

impl Tool for CronList {
    fn name(&self) -> &'static str {
        "CronList"
    }

    fn description(&self) -> &'static str {
        "List the tasks scheduled with CronCreate: this session's and the durable ones."
    }

    fn schema(&self) -> Schema {
        Schema::Object(Vec::new())
    }

    fn read_only(&self) -> bool {
        true
    }

    fn run(&self, ctx: &ToolCtx, _input: &Value) -> Result<String, String> {
        let kept = durable::listed(ctx, &self.0.home());
        let book = self.0.held();
        let offset = book.offset.unwrap_or(0);
        let mut lines: Vec<String> = book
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
        lines.extend(kept);
        match lines.is_empty() {
            true => Ok("No scheduled tasks".to_string()),
            false => Ok(lines.join("\n")),
        }
    }
}
