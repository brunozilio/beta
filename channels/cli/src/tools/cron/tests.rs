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
