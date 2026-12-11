use super::{ContextFile, Tracked, adopt, render};
use sdk::ports::Files;
use sdk::{Block, Message, Role};
use testkit::Memory;

const ID: &str = "0001-a";
const PATH: &str = "/home/sessions/0001-a.context.json";

fn said(role: Role, text: &str) -> Message {
    Message {
        role,
        blocks: vec![Block::Text(text.to_string())],
    }
}

fn call(id: &str) -> Message {
    Message {
        role: Role::Assistant,
        blocks: vec![Block::ToolUse {
            id: id.to_string(),
            name: "bash".to_string(),
            input: json::Value::Null,
        }],
    }
}

fn result(id: &str, content: &str) -> Message {
    Message {
        role: Role::User,
        blocks: vec![Block::ToolResult {
            id: id.to_string(),
            content: content.to_string(),
            is_error: false,
            images: None,
        }],
    }
}

fn read_big() -> Vec<Message> {
    vec![
        said(Role::User, "read big.txt, then trim it"),
        call("a"),
        result("a", "1\n2\n3\n...20000"),
    ]
}

#[test]
fn the_steps_after_the_last_write_follow_the_edited_messages() {
    let written = read_big();
    let edited = render(&[said(Role::User, "read big.txt: it counts to 20000")]);
    let mut now = written.clone();
    now.extend([call("b"), result("b", "edited")]);
    let adopted = adopt(&edited, &now, written.len()).unwrap();
    assert_eq!(
        adopted,
        vec![
            said(Role::User, "read big.txt: it counts to 20000"),
            call("b"),
            result("b", "edited"),
        ]
    );
}

#[test]
fn an_edit_that_breaks_a_pair_is_repaired_and_one_that_leaves_nothing_to_answer_is_refused() {
    let written = read_big();
    let mut now = written.clone();
    now.push(said(Role::User, "and now?"));
    let unpaired = render(&[said(Role::User, "hi"), call("a")]);
    let adopted = adopt(&unpaired, &now, written.len()).unwrap();
    let joined = Message {
        role: Role::User,
        blocks: vec![Block::Text("hi".into()), Block::Text("and now?".into())],
    };
    assert_eq!(adopted, vec![joined]);
    let ends_with_answer = render(&[said(Role::User, "hi"), said(Role::Assistant, "yes")]);
    assert!(adopt(&ends_with_answer, &written, written.len()).is_err());
    assert!(adopt(&render(&[]), &written, written.len()).is_err());
    assert!(adopt("not json", &now, 0).is_err());
}

#[test]
fn a_file_counts_as_edited_only_when_it_differs_from_the_last_write() {
    let files = Memory::default();
    let file = ContextFile {
        files: &files,
        home: "/home",
    };
    let mut tracked = Tracked::default();
    assert_eq!(file.edited(ID, &tracked), None);
    file.mirror(ID, &read_big(), &mut tracked).unwrap();
    assert_eq!(tracked.count, 3);
    assert!(files.read(PATH).unwrap().starts_with("{\"messages\":[\n"));
    assert_eq!(file.edited(ID, &tracked), None);
    files.write(PATH, &render(&read_big()[..1])).unwrap();
    assert!(file.edited(ID, &tracked).is_some());
    assert!(file.path("../config").is_err());
}

#[test]
fn a_resume_takes_the_context_then_the_last_good_copy_and_nothing_when_both_are_broken() {
    let files = Memory::default();
    let file = ContextFile {
        files: &files,
        home: "/home",
    };
    assert_eq!(file.load(ID), None);
    file.mirror(ID, &read_big(), &mut Tracked::default())
        .unwrap();
    assert_eq!(file.load(ID), Some(read_big()));
    file.keep_good(ID).unwrap();
    files.write(PATH, "{broken").unwrap();
    assert_eq!(file.load(ID), Some(read_big()));
    files
        .write("/home/sessions/0001-a.context.good.json", "{broken")
        .unwrap();
    assert_eq!(file.load(ID), None);
}

#[test]
fn only_this_sessions_context_file_is_granted() {
    let files = Memory::default();
    let file = ContextFile {
        files: &files,
        home: "/home",
    };
    assert_eq!(file.granted(ID).as_deref(), Some(PATH));
    assert_eq!(file.granted("../x"), None);
}
