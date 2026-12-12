use crate::mail::Mail;
use testkit::Memory;

fn mail(files: &Memory) -> Mail<'_> {
    Mail {
        files,
        home: "/home",
    }
}

#[test]
fn a_closed_session_keeps_its_badge_and_leaves_the_list_of_open_ones() {
    let files = Memory::default();
    let mail = mail(&files);
    mail.present("100-aaaaaa", "/work", 10, Some("SIS-1"))
        .unwrap();
    mail.close("100-aaaaaa", 20);
    assert!(mail.peers("200-bbbbbb", 30).is_empty());
    let kept = mail.badge("100-aaaaaa").unwrap();
    assert!(!kept.open && kept.seen == 20 && kept.task.as_deref() == Some("SIS-1"));
}

#[test]
fn a_worktree_is_owned_by_the_newest_session_of_its_task_and_workspace() {
    let files = Memory::default();
    let mail = mail(&files);
    mail.present("100-aaaaaa", "/work", 10, Some("SIS-1"))
        .unwrap();
    mail.present("200-bbbbbb", "/work/repo", 20, Some("SIS-1"))
        .unwrap();
    mail.present("300-cccccc", "/elsewhere", 30, Some("SIS-1"))
        .unwrap();
    mail.close("200-bbbbbb", 25);
    let owner = mail.owner("/work/repo", "SIS-1", 40).unwrap();
    assert_eq!(owner.id, "200-bbbbbb");
    assert!(mail.owner("/work/repo", "SIS-2", 40).is_none());
    assert!(mail.owner("/workshop", "SIS-1", 40).is_none());
}

#[test]
fn an_outside_agent_is_listed_as_open_and_cannot_take_a_session_name() {
    let files = Memory::default();
    let mail = mail(&files);
    mail.enrol("reviewer", 10).unwrap();
    let peers = mail.peers("100-aaaaaa", 20);
    assert!(peers.len() == 1 && peers[0].outside && peers[0].open);
    mail.present("100-aaaaaa", "/work", 10, None).unwrap();
    assert!(
        mail.enrol("100-aaaaaa", 20)
            .unwrap_err()
            .contains("another name")
    );
    mail.close("reviewer", 30);
    assert!(mail.badge("reviewer").is_none());
}

#[test]
fn letters_waiting_for_closed_sessions_of_a_workspace_are_found() {
    let files = Memory::default();
    let mail = mail(&files);
    mail.present("100-aaaaaa", "/work", 10, None).unwrap();
    mail.present("200-bbbbbb", "/work", 10, None).unwrap();
    mail.close("100-aaaaaa", 20);
    mail.close("200-bbbbbb", 20);
    let letter = crate::mail::Letter {
        from: "reviewer".to_string(),
        text: "hi".to_string(),
        outside: true,
    };
    mail.send(&letter, "100-aaaaaa", "1-x").unwrap();
    let waiting: Vec<String> = mail.unread("/work", 30).into_iter().map(|p| p.id).collect();
    assert_eq!(waiting, vec!["100-aaaaaa"]);
    assert!(mail.unread("/other", 30).is_empty());
}
