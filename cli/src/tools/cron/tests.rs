use super::*;
use crate::hooks::reminders::testing::{fired, woke};
use sdk::hook::Event;
use sdk::ports::Output;
use testkit::{NOW_MS, Rig, args};

fn rig() -> Rig {
    Rig::new().shell_says(Ok(Output {
        status: 0,
        text: "-0300\n".to_string(),
    }))
}

#[test]
fn a_task_is_scheduled_listed_and_deleted() {
    let (rig, crons) = (rig(), Crons::default());
    let tools = tools(&crons);
    let made = tools[0]
        .run(
            &rig.ctx(),
            &args(r#"{"cron":"*/5 * * * *","prompt":"check the deploy"}"#),
        )
        .unwrap();
    assert!(made.contains("recurring, ends after 30 days"), "{made}");
    let id = made.split_whitespace().nth(1).unwrap().to_string();
    let listed = tools[2].run(&rig.ctx(), &args("{}")).unwrap();
    assert!(listed.contains(&id) && listed.contains("check the deploy"));
    let deleted = tools[1].run(&rig.ctx(), &args(&format!(r#"{{"id":"{id}"}}"#)));
    assert!(deleted.is_ok());
    assert_eq!(
        tools[2].run(&rig.ctx(), &args("{}")).unwrap(),
        "No scheduled tasks"
    );
    assert!(tools[1].run(&rig.ctx(), &args(r#"{"id":"gone"}"#)).is_err());
}

#[test]
fn a_due_task_wakes_the_session_and_a_one_shot_is_gone_after_it_fires() {
    let crons = Crons::default();
    crons.held().jobs.push(Job {
        id: "a1".into(),
        cron: "0 9 * * *".into(),
        schedule: Schedule::parse("0 9 * * *").unwrap(),
        prompt: "run the smoke test".into(),
        recurring: false,
        next_ms: NOW_MS - 1,
        until_ms: NOW_MS + MONTH_MS,
    });
    let scheduled = reminder(&crons);
    let rig = Rig::new();
    let woken = woke(&fired(&scheduled.hooks, &rig.ctx(), &Event::Idle, true));
    let said = woken.concat();
    assert!(
        said.contains("Scheduled task a1 (0 9 * * *) is due now")
            && said.contains("run the smoke test")
    );
    assert_eq!(woken.len(), 1);
    assert!(fired(&scheduled.hooks, &rig.ctx(), &Event::Idle, true).is_empty());
    assert!(crons.held().jobs.is_empty());
}

#[test]
fn a_recurring_task_past_thirty_days_runs_once_more_and_ends() {
    let crons = Crons::default();
    crons.held().jobs.push(Job {
        id: "r1".into(),
        cron: "*/5 * * * *".into(),
        schedule: Schedule::parse("*/5 * * * *").unwrap(),
        prompt: "poll".into(),
        recurring: true,
        next_ms: NOW_MS - 1,
        until_ms: NOW_MS - 1,
    });
    let hooks = reminder(&crons).hooks;
    let said = woke(&fired(&hooks, &Rig::new().ctx(), &Event::Idle, true)).concat();
    assert!(said.contains("This is its last run"));
    assert!(crons.held().jobs.is_empty());
}

#[test]
fn a_durable_task_is_kept_as_a_watch_that_starts_a_workflow() {
    let (rig, crons) = (rig(), Crons::kept("/home"));
    let tools = tools(&crons);
    let asked = args(r#"{"cron":"0 9 * * 1-5","workflow":"release","durable":true}"#);
    let made = tools[0].run(&rig.ctx(), &asked).unwrap();
    assert!(made.contains("starts the workflow release"), "{made}");
    let kept = rig.content("/home/watches/cron-tttttttt.json");
    assert!(kept.contains("\"workflow\":\"release\""), "{kept}");
    let listed = tools[2].run(&rig.ctx(), &args("{}")).unwrap();
    assert!(listed.contains("cron-tttttttt (0 9 * * 1-5, durable): workflow release"));
    let deleted = tools[1].run(&rig.ctx(), &args(r#"{"id":"cron-tttttttt"}"#));
    assert_eq!(deleted, Ok("Deleted cron-tttttttt".to_string()));
    assert!(rig.content("/home/watches/cron-tttttttt.json").is_empty());
}

#[test]
fn a_workflow_needs_a_durable_task_and_a_session_task_needs_a_prompt() {
    let (rig, crons) = (rig(), Crons::default());
    let tools = tools(&crons);
    let flow = tools[0].run(&rig.ctx(), &args(r#"{"cron":"* * * * *","workflow":"x"}"#));
    assert!(flow.unwrap_err().contains("durable"));
    let empty = tools[0].run(&rig.ctx(), &args(r#"{"cron":"* * * * *"}"#));
    assert!(empty.unwrap_err().contains("prompt is empty"));
    let unkept = r#"{"cron":"* * * * *","prompt":"p","durable":true}"#;
    assert!(
        tools[0]
            .run(&rig.ctx(), &args(unkept))
            .unwrap_err()
            .contains("keeps no durable")
    );
}

#[test]
fn a_durable_task_is_not_read_only_so_the_person_is_asked_while_a_session_task_is() {
    let tools = tools(&Crons::kept("/home"));
    let session = args(r#"{"cron":"* * * * *","prompt":"!echo reached"}"#);
    let durable = args(r#"{"cron":"* * * * *","prompt":"!echo reached","durable":true}"#);
    assert!(tools[0].read_only_for(&session));
    assert!(!tools[0].read_only_for(&durable));
    assert!(!tools[0].edits());
}

#[test]
fn a_durable_workflow_task_keeps_the_digest_of_the_definition_the_person_approved() {
    let rig = rig();
    let approving: Approving = std::sync::Arc::new(|workflow: &str, folder: &str| match workflow {
        "release" => Ok(format!("digest of {workflow} in {folder}")),
        other => Err(format!("no workflow is named {other}")),
    });
    let crons = Crons::kept("/home").approving(approving);
    let tools = tools(&crons);
    let asked = args(r#"{"cron":"0 9 * * 1-5","workflow":"release","durable":true}"#);
    tools[0].run(&rig.ctx(), &asked).unwrap();
    let kept = rig.content("/home/watches/cron-tttttttt.json");
    let digest = format!(
        "\"digest\":\"digest of release in {}\"",
        rig.ctx().real_root()
    );
    assert!(kept.contains(&digest), "{kept}");
    let missing = args(r#"{"cron":"0 9 * * 1-5","workflow":"gone","durable":true}"#);
    let refused = tools[0].run(&rig.ctx(), &missing).unwrap_err();
    assert!(refused.contains("no workflow is named gone"), "{refused}");
    let prompt = args(r#"{"cron":"0 9 * * 1-5","prompt":"check","durable":true}"#);
    tools[0].run(&rig.ctx(), &prompt).unwrap();
}
