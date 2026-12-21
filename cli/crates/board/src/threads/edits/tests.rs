use super::{COMMENTS, LONGEST, THREADS, edit, open, plain, react, remove, reply, resolve, sent};
use crate::people::Person;
use crate::threads::anchor::Changed;
use crate::threads::model::Thread;
use access::Role;

fn person(id: &str) -> Person {
    Person {
        id: id.to_string(),
        name: id.to_uppercase(),
        role: Role::Approver,
        alone: false,
    }
}

fn line() -> Changed {
    Changed {
        path: "api/a.ts".into(),
        side: "new",
        line: 3,
        text: "two".into(),
    }
}

fn opened(by: &str) -> (Vec<Thread>, String, String) {
    let mut threads = Vec::new();
    let id = open(
        &mut threads,
        &person(by),
        &line(),
        "Off by default".into(),
        5,
    )
    .map_err(|why| why.1)
    .unwrap();
    let comment = threads[0].comments[0].id.clone();
    (threads, id, comment)
}

#[test]
fn a_comment_is_trimmed_plain_text_of_bounded_size() {
    assert_eq!(
        plain("  hi\r\nthere \t").map_err(|why| why.1).unwrap(),
        "hi\nthere"
    );
    for wrong in ["", "   ", "bell\u{7}", "nul\u{0}"] {
        assert_eq!(plain(wrong).err().unwrap().0, 400, "{wrong:?}");
    }
    assert!(plain(&"a".repeat(LONGEST)).is_ok());
    assert!(plain(&"a".repeat(LONGEST + 1)).is_err());
}

#[test]
fn a_thread_opens_on_its_line_with_its_first_comment_and_takes_replies() {
    let (mut threads, id, _) = opened("ana");
    let thread = &threads[0];
    assert_eq!(
        (
            thread.path.as_str(),
            thread.side.as_str(),
            thread.line,
            thread.code.as_str()
        ),
        ("api/a.ts", "new", 3, "two")
    );
    assert_eq!(
        (thread.comments[0].by.name.as_str(), thread.rev),
        ("ANA", 1)
    );
    reply(&mut threads, &person("ivo"), &id, "Agreed".into(), 6)
        .map_err(|why| why.1)
        .unwrap();
    assert_eq!((threads[0].comments.len(), threads[0].rev), (2, 2));
    assert_eq!(
        reply(&mut threads, &person("ivo"), "nope", "x".into(), 6)
            .err()
            .unwrap()
            .0,
        404
    );
}

#[test]
fn only_the_author_edits_or_removes_a_comment_and_the_last_one_takes_the_thread() {
    let (mut threads, id, comment) = opened("ana");
    let which = (id.as_str(), comment.as_str());
    assert_eq!(
        edit(&mut threads, &person("ivo"), which, "x".into(), 7)
            .err()
            .unwrap()
            .0,
        403
    );
    edit(
        &mut threads,
        &person("ana"),
        which,
        "Off unless asked".into(),
        7,
    )
    .map_err(|why| why.1)
    .unwrap();
    assert_eq!(
        (
            threads[0].comments[0].text.as_str(),
            threads[0].comments[0].edited,
            threads[0].rev
        ),
        ("Off unless asked", Some(7), 2)
    );
    reply(&mut threads, &person("ivo"), &id, "Ok".into(), 8)
        .map_err(|why| why.1)
        .unwrap();
    assert_eq!(
        remove(&mut threads, &person("ivo"), which).err().unwrap().0,
        403
    );
    remove(&mut threads, &person("ana"), which)
        .map_err(|why| why.1)
        .unwrap();
    assert_eq!(threads[0].comments.len(), 1);
    let last = threads[0].comments[0].id.clone();
    remove(&mut threads, &person("ivo"), (&id, &last))
        .map_err(|why| why.1)
        .unwrap();
    assert!(threads.is_empty());
}

#[test]
fn a_reaction_is_one_of_a_fixed_set_once_per_person_and_toggles() {
    let (mut threads, id, comment) = opened("ana");
    let which = (id.as_str(), comment.as_str());
    react(&mut threads, &person("ivo"), which, "+1")
        .map_err(|why| why.1)
        .unwrap();
    react(&mut threads, &person("ana"), which, "+1")
        .map_err(|why| why.1)
        .unwrap();
    react(&mut threads, &person("ana"), which, "rocket")
        .map_err(|why| why.1)
        .unwrap();
    let counts = |threads: &[Thread]| -> Vec<(String, usize)> {
        threads[0].comments[0]
            .reactions
            .iter()
            .map(|(kind, who)| (kind.clone(), who.len()))
            .collect()
    };
    assert_eq!(
        counts(&threads),
        [("+1".to_string(), 2), ("rocket".to_string(), 1)]
    );
    react(&mut threads, &person("ana"), which, "rocket")
        .map_err(|why| why.1)
        .unwrap();
    react(&mut threads, &person("ivo"), which, "+1")
        .map_err(|why| why.1)
        .unwrap();
    assert_eq!(counts(&threads), [("+1".to_string(), 1)]);
    assert_eq!(
        react(&mut threads, &person("ana"), which, "skull")
            .err()
            .unwrap()
            .0,
        400
    );
    assert_eq!(threads[0].rev, 1);
}

#[test]
fn resolving_says_who_and_when_and_reopening_too_and_a_resolved_thread_takes_no_reply() {
    let (mut threads, id, _) = opened("ana");
    resolve(&mut threads, &person("ivo"), &id, true, 9)
        .map_err(|why| why.1)
        .unwrap();
    let resolved = threads[0].resolved.clone().unwrap();
    assert_eq!((resolved.by.id.as_str(), resolved.at), ("ivo", 9));
    assert!(!threads[0].pending());
    assert_eq!(
        reply(&mut threads, &person("ana"), &id, "x".into(), 10)
            .err()
            .unwrap()
            .0,
        409
    );
    resolve(&mut threads, &person("ana"), &id, false, 11)
        .map_err(|why| why.1)
        .unwrap();
    assert!(threads[0].resolved.is_none());
    assert_eq!(threads[0].reopened.as_ref().unwrap().at, 11);
}

#[test]
fn a_sent_thread_waits_again_only_after_something_new_is_said() {
    let (mut threads, id, _) = opened("ana");
    assert!(threads[0].pending());
    sent(&mut threads, &[(id.clone(), 1)], 12);
    assert!(!threads[0].pending());
    assert_eq!(threads[0].sent_at, Some(12));
    reply(&mut threads, &person("ivo"), &id, "One more".into(), 13)
        .map_err(|why| why.1)
        .unwrap();
    assert!(threads[0].pending());
}

#[test]
fn a_task_holds_a_bounded_number_of_threads_and_a_thread_of_comments() {
    let (mut threads, id, _) = opened("ana");
    for _ in 1..COMMENTS {
        reply(&mut threads, &person("ivo"), &id, "x".into(), 1)
            .map_err(|why| why.1)
            .unwrap();
    }
    assert_eq!(
        reply(&mut threads, &person("ivo"), &id, "x".into(), 1)
            .err()
            .unwrap()
            .0,
        400
    );
    while threads.len() < THREADS {
        open(&mut threads, &person("ana"), &line(), "x".into(), 1)
            .map_err(|why| why.1)
            .unwrap();
    }
    assert!(open(&mut threads, &person("ana"), &line(), "x".into(), 1).is_err());
}
