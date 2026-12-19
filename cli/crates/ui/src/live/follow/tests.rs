use super::*;
use crate::live::{Entry, Run};

#[test]
fn a_background_agent_is_followed_from_its_feed_and_nothing_else_is_touched() {
    let mut live = Live::default();
    live.start("local-1", "explore", "Local", "");
    let id = "scout-1".to_string();
    live.follow(&Fed::Step {
        id: id.clone(),
        step: "early".to_string(),
        tokens: 1,
    });
    live.follow(&Fed::Start {
        id: id.clone(),
        agent: "scout".to_string(),
        label: "Look".to_string(),
        prompt: "find it".to_string(),
    });
    live.follow(&Fed::Step {
        id: id.clone(),
        step: "Grep".to_string(),
        tokens: 5,
    });
    live.follow(&Fed::Done {
        id: "missing".to_string(),
        end: End::Done,
    });
    assert_eq!(live.running(), 2);
    live.follow(&Fed::Done { id, end: End::Done });
    let run = live.find(2).expect("followed");
    assert!(run.detached && !run.running());
    assert_eq!(run.entries, [Entry::Step("Grep".to_string())]);
    assert!(live.find(1).is_some_and(Run::running));
}
