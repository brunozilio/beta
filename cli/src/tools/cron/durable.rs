use crate::watches::{Shelf, Trigger, Watch};
use sdk::ToolCtx;
use std::sync::Arc;

pub const PREFIX: &str = "cron-";

pub type Approving = Arc<dyn Fn(&str, &str) -> Result<String, String> + Send + Sync>;

pub struct Asked<'a> {
    pub cron: &'a str,
    pub prompt: &'a str,
    pub workflow: &'a str,
}

fn shelf<'a>(ctx: &'a ToolCtx, home: &'a str) -> Result<Shelf<'a>, String> {
    match home.is_empty() {
        true => Err(
            "this session keeps no durable tasks; leave out `durable` to schedule one here"
                .to_string(),
        ),
        false => Ok(Shelf {
            files: ctx.files,
            home,
        }),
    }
}

pub fn create(
    ctx: &ToolCtx,
    home: &str,
    asked: &Asked,
    approving: Option<&Approving>,
) -> Result<String, String> {
    let shelf = shelf(ctx, home)?;
    let name = format!("{PREFIX}{}", ctx.random.token(8).to_lowercase());
    let folder = ctx.real_root();
    let workflow = asked.workflow.trim();
    let digest = match approving.filter(|_| !workflow.is_empty()) {
        Some(approving) => approving(workflow, &folder)?,
        None => String::new(),
    };
    let watch = Watch {
        name: name.clone(),
        folder,
        prompt: asked.prompt.trim().to_string(),
        every: 0,
        paused: false,
        trigger: Trigger::Clock,
        workflow: asked.workflow.trim().to_string(),
        cron: asked.cron.to_string(),
        digest,
    };
    let checked = Watch::read(&watch.value())?;
    shelf.save(&checked)?;
    let what = match checked.workflow.is_empty() {
        true => "runs the prompt in a session of its own".to_string(),
        false => format!("starts the workflow {}", checked.workflow),
    };
    Ok(format!(
        "Kept {name} ({}) as a watch: it {what} at each match, from the daemon, with or without this session; it shows in /watch. Delete it with CronDelete {name}.",
        asked.cron
    ))
}

pub fn delete(ctx: &ToolCtx, home: &str, id: &str) -> Option<Result<String, String>> {
    if !id.starts_with(PREFIX) {
        return None;
    }
    let shelf = shelf(ctx, home).ok()?;
    shelf.get(id).ok()?;
    Some(shelf.remove(id).map(|()| format!("Deleted {id}")))
}

pub fn listed(ctx: &ToolCtx, home: &str) -> Vec<String> {
    let Ok(shelf) = shelf(ctx, home) else {
        return Vec::new();
    };
    let kept = shelf.all().0.into_iter();
    let timed = kept.filter(|watch| watch.name.starts_with(PREFIX) && !watch.cron.is_empty());
    timed
        .map(|watch| {
            let what = match watch.workflow.is_empty() {
                true => watch.prompt.clone(),
                false => format!("workflow {}", watch.workflow),
            };
            format!("- {} ({}, durable): {what}", watch.name, watch.cron)
        })
        .collect()
}
