use super::*;
use sdk::Show;
use testkit::Memory;

fn job(exit: Option<i32>) -> Job {
    Job {
        id: "bg_1".to_string(),
        command: "DEMO_HOME='/h' exec '/demo' agent-run scout-1-s1".to_string(),
        exit,
    }
}

#[test]
fn a_background_agent_is_followed_from_its_feed_once_and_ends_when_its_process_does() {
    let disk = Memory::default();
    let feed = feed(&disk, "/h");
    let args = json::Value::Null;
    let start = Show::AgentStart {
        id: "scout-1",
        agent: "scout",
        label: "Look",
        args: &args,
    };
    feed.record("scout-1-s1", &start).unwrap();
    let followed = Followed::default();
    let first = followed.fed(&feed, &[job(None)]);
    assert!(matches!(first.as_slice(), [Fed::Start { id, .. }] if id == "scout-1"));
    assert!(followed.fed(&feed, &[job(None)]).is_empty());
    assert!(followed.follows("bg_1"));
    assert_eq!(followed.task_of("scout-1").as_deref(), Some("scout-1-s1"));
    assert_eq!(followed.job_of("scout-1").as_deref(), Some("bg_1"));
    assert_eq!(
        followed.fed(&feed, &[job(Some(-1))]),
        [Fed::Done {
            id: "scout-1".to_string(),
            end: End::Stopped
        }]
    );
    assert!(followed.fed(&feed, &[job(Some(-1))]).is_empty());
}
