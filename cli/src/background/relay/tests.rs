use super::{Asker, Relay, answer_from, approval, picked_from, sealed};
use sdk::front::Request;
use sdk::ports::Files;
use sdk::Answer;
use testkit::{Memory, Screen};

fn relay(disk: &Memory) -> Relay<'_> {
    Relay {
        files: disk,
        home: "/home",
    }
}

#[test]
fn the_session_answers_a_background_agents_requests_with_its_own_dialogs() {
    let (disk, screen) = (Memory::default(), Screen::default());
    let folder = "/home/agents/asks/s1";
    let approval = r#"{"kind":"approve","agent":"builder-4","label":"Build","tool":"note","args":{"path":"n.txt"},"preview":null}"#;
    let question = r#"{"kind":"ask","agent":"builder-4","label":"Build","questions":[{"header":"Pick","text":"Which?","choices":[{"label":"a","hint":""}],"multi":false}]}"#;
    disk.write(&format!("{folder}/builder-4-x-1.json"), approval)
        .unwrap();
    disk.write(&format!("{folder}/builder-4-x-2.json"), question)
        .unwrap();
    screen.answer(Answer::Yes);
    assert_eq!(relay(&disk).serve("s1", &screen), 2);
    assert_eq!(screen.approvals(), vec!["note from builder-4-x"]);
    assert_eq!(relay(&disk).serve("s1", &screen), 0);
    let first = disk.read("/home/agents/answers/builder-4-x-1.json");
    let second = disk.read("/home/agents/answers/builder-4-x-2.json");
    assert_eq!(first.unwrap(), r#"{"answer":"yes","nonce":""}"#);
    assert_eq!(second.unwrap(), r#"{"picked":null,"nonce":""}"#);
    let notes = screen.notes();
    assert_eq!(notes.len(), 2);
    assert!(
        notes
            .iter()
            .all(|note| note == "The background agent builder-4 (Build) asks:")
    );
}

#[test]
fn a_posted_request_waits_for_its_answer_and_can_be_withdrawn() {
    let disk = Memory::default();
    let asker = Asker {
        id: "builder-4",
        label: "Build",
    };
    let args = json::Value::Null;
    let request = Request {
        tool: "note",
        args: &args,
        preview: None,
        reason: None,
        from: None,
    };
    let ask = approval(&asker, &request);
    relay(&disk).post("s1", "builder-4-x-1", &ask).unwrap();
    assert!(relay(&disk).answer("builder-4-x-1", "n0").is_none());
    relay(&disk).withdraw("s1", "builder-4-x-1");
    assert!(!disk.exists("/home/agents/asks/s1/builder-4-x-1.json"));
    assert!(relay(&disk).post("../x", "a", &ask).is_err());
    let written = r#"{"answer":"yes","picked":[["a"]],"nonce":"n0"}"#;
    disk.write("/home/agents/answers/n-1.json", written).unwrap();
    let answer = relay(&disk).answer("n-1", "n0").unwrap();
    assert_eq!(answer_from(&answer), Answer::Yes);
    assert_eq!(picked_from(&answer), Some(vec![vec!["a".to_string()]]));
    assert!(!disk.exists("/home/agents/answers/n-1.json"));
}

#[test]
fn an_answer_counts_only_for_the_request_it_was_given_for() {
    let (disk, screen) = (Memory::default(), Screen::default());
    let asker = Asker {
        id: "builder-4",
        label: "Build",
    };
    let args = json::Value::Null;
    let request = Request {
        tool: "deploy",
        args: &args,
        preview: None,
        reason: None,
        from: None,
    };
    let shown = sealed(approval(&asker, &request), "shown-nonce");
    relay(&disk).post("s1", "builder-4-x-1", &shown).unwrap();
    screen.answer(Answer::Yes);
    assert_eq!(relay(&disk).serve("s1", &screen), 1);
    assert!(relay(&disk).answer("builder-4-x-1", "hidden-nonce").is_none());
    assert!(relay(&disk).answer("builder-4-x-1", "").is_none());
    let answer = relay(&disk).answer("builder-4-x-1", "shown-nonce").unwrap();
    assert_eq!(answer_from(&answer), Answer::Yes);
    assert!(relay(&disk).answer("builder-4-x-1", "shown-nonce").is_none());
}
