use super::{Post, Target, list, read, send};
use harness::mail::{Letter, Mail};
use testkit::{Bench, Memory};

fn post<'a>(files: &'a Memory, bench: &'a Bench) -> Post<'a> {
    Post {
        mail: Mail {
            files,
            home: "/home",
        },
        clock: bench,
        random: bench,
    }
}

fn said(out: Vec<u8>) -> String {
    String::from_utf8(out).unwrap()
}

#[test]
fn a_closed_session_gets_the_letter_and_the_sender_learns_how_to_read_answers() {
    let (files, bench) = (Memory::default(), Bench::default());
    let post = post(&files, &bench);
    post.mail
        .present("100-aaaaaa", "/work", 0, Some("SIS-1"))
        .unwrap();
    post.mail.close("100-aaaaaa", 0);
    let mut out = Vec::new();
    let to = Target::Session("100-aaaaaa".to_string());
    send(&post, (&to, "ci", "rebase on main"), &mut out).unwrap();
    let told = said(out);
    assert!(told.contains("which is closed") && told.contains("mail read --as ci --follow"));
    let letters = post.mail.take("100-aaaaaa");
    assert!(letters[0].outside && letters[0].from == "ci" && letters[0].text == "rebase on main");
}

#[test]
fn an_answer_from_the_session_is_read_once_by_the_outside_agent() {
    let (files, bench) = (Memory::default(), Bench::default());
    let post = post(&files, &bench);
    post.mail.present("100-aaaaaa", "/work", 0, None).unwrap();
    let to = Target::Session("100-aaaaaa".to_string());
    send(&post, (&to, "ci", "status?"), &mut Vec::new()).unwrap();
    let answer = Letter {
        from: "100-aaaaaa".to_string(),
        text: "rebased".to_string(),
        outside: false,
    };
    post.mail.send(&answer, "ci", "1-x").unwrap();
    let mut out = Vec::new();
    read(&post, "ci", (false, true), &mut out).unwrap();
    assert_eq!(
        said(out),
        "{\"from\":\"100-aaaaaa\",\"text\":\"rebased\"}\n"
    );
    let mut again = Vec::new();
    read(&post, "ci", (false, false), &mut again).unwrap();
    assert!(said(again).contains("no letters for ci"));
}

#[test]
fn a_letter_to_an_unknown_session_is_refused_before_anything_is_written() {
    let (files, bench) = (Memory::default(), Bench::default());
    let post = post(&files, &bench);
    let to = Target::Session("100-aaaaaa".to_string());
    let refused = send(&post, (&to, "ci", "hi"), &mut Vec::new()).unwrap_err();
    assert!(refused.contains("list_agents"));
}

#[test]
fn a_worktree_is_resolved_to_the_session_that_works_in_it() {
    let base = std::env::temp_dir().join(format!("mail-owner-{}", std::process::id()));
    let tree = base.join("repo/.agents/worktrees/SIS-7");
    std::fs::create_dir_all(&tree).unwrap();
    let root = std::fs::canonicalize(base.join("repo")).unwrap();
    let (files, bench) = (Memory::default(), Bench::default());
    let post = post(&files, &bench);
    let workspace = root.to_string_lossy().to_string();
    post.mail
        .present("100-aaaaaa", &workspace, 0, Some("SIS-7"))
        .unwrap();
    let to = Target::Worktree(tree.to_string_lossy().to_string());
    send(&post, (&to, "ci", "hi"), &mut Vec::new()).unwrap();
    assert_eq!(post.mail.take("100-aaaaaa").len(), 1);
    let stray = Target::Worktree(base.to_string_lossy().to_string());
    let refused = send(&post, (&stray, "ci", "hi"), &mut Vec::new()).unwrap_err();
    assert!(refused.contains("not a worktree"));
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn the_list_shows_each_session_with_its_state_and_task() {
    let (files, bench) = (Memory::default(), Bench::default());
    let post = post(&files, &bench);
    let mut empty = Vec::new();
    list(&post, false, &mut empty).unwrap();
    assert!(said(empty).contains("no session is known yet"));
    post.mail
        .present("100-aaaaaa", "/work", 0, Some("SIS-1"))
        .unwrap();
    post.mail.enrol("ci", 0).unwrap();
    bench.at(120_000);
    let mut out = Vec::new();
    list(&post, false, &mut out).unwrap();
    let shown = said(out);
    assert!(shown.contains("100-aaaaaa  open  SIS-1  /work  2 min ago"));
    assert!(shown.contains("ci  outside  -  -  2 min ago"));
    let mut json = Vec::new();
    list(&post, true, &mut json).unwrap();
    assert!(said(json).contains(r#""id":"100-aaaaaa","open":true,"outside":false,"task":"SIS-1""#));
}
