use super::signals::{Seen, all};
use super::{OPEN, SOLVED, merged};
use crate::Board;
use crate::board::Asked;
use crate::card::Card;
use crate::lanes::tests::{opened, task, who};
use crate::testing::{Scratch, card};
use crate::value::{text, whole};
use access::Role;

const NOW: u64 = 100 * 60 * 1000;

fn seen(cards: &[Card]) -> Vec<Seen> {
    all(cards, (NOW, false))
}

fn signals(fields: &str) -> Vec<&'static str> {
    seen(&[card(fields)]).iter().map(|one| one.signal).collect()
}

fn one(signal: &'static str, evidence: &str) -> Seen {
    Seen {
        signal,
        subject: "a".to_string(),
        title: "Ship it".to_string(),
        evidence: evidence.to_string(),
        last: None,
    }
}

#[test]
fn a_quiet_task_says_nothing() {
    assert!(signals(r#"{"state":"idle","column":"review","title":"Ship it"}"#).is_empty());
}

#[test]
fn a_task_that_failed_is_seen_with_its_last_error() {
    let failed = r#"{"state":"failed","column":"working","items":[{"kind":"error","text":"old"},{"kind":"error","text":"out of credit"},{"kind":"text","text":"x"}]}"#;
    let found = seen(&[card(failed)]);
    assert_eq!((found.len(), found[0].signal), (1, "failure"));
    assert_eq!(found[0].evidence, "out of credit");
}

#[test]
fn only_an_open_pull_request_in_conflict_is_seen() {
    let with = |state: &str, mergeable: &str| {
        format!(
            r#"{{"state":"idle","column":"review","trees":[{{"path":"/w","pull":{{"state":"{state}","mergeable":"{mergeable}","url":"https://g/1"}}}}]}}"#
        )
    };
    assert_eq!(signals(&with("OPEN", "CONFLICTING")), ["conflict"]);
    assert!(signals(&with("OPEN", "MERGEABLE")).is_empty());
    assert!(signals(&with("MERGED", "CONFLICTING")).is_empty());
}

#[test]
fn a_review_with_points_left_out_is_seen_with_what_they_were() {
    let with = |left: u8| {
        format!(
            r#"{{"state":"idle","column":"review","opinion":{{"state":"done","left":{left},"dropped":["{{\"file\":\"b/a.ts\"}}"]}}}}"#
        )
    };
    let found = seen(&[card(&with(2))]);
    assert_eq!(found[0].signal, "unread");
    assert!(found[0].evidence.contains("2 points") && found[0].evidence.contains("b/a.ts"));
    assert!(signals(&with(0)).is_empty());
}

#[test]
fn reviews_in_a_row_are_counted_since_a_person_last_wrote() {
    let reviews = |count: usize| vec![r#"{"kind":"review"}"#; count].join(",");
    let with = |items: &str| format!(r#"{{"state":"idle","column":"review","items":[{items}]}}"#);
    assert_eq!(signals(&with(&reviews(5))), ["rounds"]);
    assert!(signals(&with(&reviews(4))).is_empty());
    let written = format!(r#"{},{{"kind":"user"}},{}"#, reviews(4), reviews(2));
    assert!(signals(&with(&written)).is_empty());
}

#[test]
fn a_review_that_stopped_with_points_open_is_seen_until_a_person_writes() {
    let review = |stopped: &str| {
        format!(
            r#"{{"kind":"review"{stopped},"findings":[{{"title":"Stop is ignored","state":"open","serious":true}},{{"title":"A typo","state":"open","serious":false}},{{"title":"Old","state":"sent"}},{{"title":"Away","state":"open","gone":true}}]}}"#
        )
    };
    let task = |state: &str, items: &str| {
        signals(&format!(
            r#"{{"state":"{state}","column":"review","items":[{items}]}}"#
        ))
    };
    let stopped = review(r#","stopped":6"#);
    assert_eq!(task("idle", &stopped), ["stopped"]);
    let later = format!(r#"{stopped},{{"kind":"pull"}}"#);
    assert_eq!(task("idle", &later), ["stopped"]);
    assert!(task("running", &stopped).is_empty());
    assert!(task("idle", &review("")).is_empty());
    let written = format!(r#"{stopped},{{"kind":"user"}}"#);
    assert!(task("idle", &written).is_empty());
    let read = format!("{stopped},{}", review(""));
    assert!(task("idle", &read).is_empty());
    let found = seen(&[card(&format!(
        r#"{{"state":"idle","column":"review","items":[{stopped}]}}"#
    ))]);
    assert_eq!(
        found[0].evidence,
        "the review stopped after 6 rounds with 2 points open, 1 of them serious. Stop is ignored; A typo"
    );
}

#[test]
fn a_task_long_in_the_queue_is_seen_and_a_new_one_is_not() {
    let with = |at: u64| {
        format!(r#"{{"state":"idle","column":"working","lane":{{"name":"working","at":{at}}}}}"#)
    };
    assert_eq!(signals(&with(NOW - 31 * 60 * 1000)), ["waiting"]);
    assert!(signals(&with(NOW - 5 * 60 * 1000)).is_empty());
}

#[test]
fn an_agent_that_waits_for_an_answer_is_seen_after_ten_minutes_and_a_plan_is_not() {
    let with = |ask: &str, status: &str, minutes: u64| {
        let at = NOW - minutes * 60 * 1000;
        card(&format!(
            r#"{{"state":"waiting","column":"working","items":[{{"kind":"ask","ask":"{ask}","status":"{status}","tool":"Bash","reason":"the git guardrail asks","at":{at}}}]}}"#
        ))
    };
    let found = seen(&[with("permission", "pending", 14)]);
    assert_eq!((found.len(), found[0].signal), (1, "asks"));
    assert_eq!(
        found[0].evidence,
        "waiting for a person for 14 minutes. Bash the git guardrail asks"
    );
    assert!(seen(&[with("permission", "pending", 9)]).is_empty());
    assert!(seen(&[with("permission", "answered", 14)]).is_empty());
    assert!(seen(&[with("review", "pending", 14)]).is_empty());
}

#[test]
fn a_cost_is_high_only_against_enough_other_tasks() {
    let with = |cost: u8| {
        card(&format!(
            r#"{{"state":"idle","column":"review","spent":{{"cost":{cost}}}}}"#
        ))
    };
    let costs = |all: &[u8]| {
        let cards: Vec<Card> = all.iter().map(|cost| with(*cost)).collect();
        seen(&cards).len()
    };
    assert_eq!(costs(&[10, 10, 10, 10, 40]), 1);
    assert_eq!(costs(&[10, 10, 10, 10, 29]), 0);
    assert_eq!(costs(&[1, 1, 1, 1, 9]), 0);
    assert_eq!(costs(&[10, 40]), 0);
}

#[test]
fn a_test_that_fails_in_two_tasks_is_seen_once_and_words_that_look_like_one_are_not() {
    let with = |title: &str, output: &str, ok: bool| {
        card(&format!(
            r#"{{"state":"idle","column":"working","title":"{title}","items":[{{"kind":"tool","at":6000000,"output":"{output}","tests":{{"ok":{ok}}}}}]}}"#
        ))
    };
    let line = "running 2\\ntest a::b ... FAILED\\ntest a::c ... ok";
    let found = seen(&[with("One", line, false), with("Two", line, false)]);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].key(), "test:a::b");
    assert_eq!(found[0].evidence, "One; Two");
    assert!(seen(&[with("One", line, false)]).is_empty());
    assert!(seen(&[with("One", line, false), with("Two", line, true)]).is_empty());
    let words = "test run this command now ... FAILED";
    assert!(seen(&[with("One", words, false), with("Two", words, false)]).is_empty());
    let old = |title: &str| {
        let mut old = with(title, line, false);
        old.items_with(|items| crate::value::set(&mut items[0], "at", crate::value::figure(1)));
        old
    };
    let day = 24 * 60 * 60 * 1000;
    assert!(all(&[old("One"), old("Two")], (day, false)).is_empty());
}

#[test]
fn a_delivered_task_is_left_alone_and_a_short_disk_is_the_server_s() {
    let done = r#"{"state":"failed","column":"done","opinion":{"state":"done","left":0}}"#;
    assert!(signals(done).is_empty());
    let found = all(&[], (NOW, true));
    assert_eq!(
        (found.len(), found[0].key()),
        (1, "disk:server".to_string())
    );
}

const LATER: u64 = 11 * 60 * 1000;

#[test]
fn a_finding_is_kept_once_solved_when_it_stays_away_and_opened_again_when_it_returns() {
    let first = merged(Vec::new(), &[one("failure", "x"), one("cost", "y")], 1);
    assert_eq!(first.len(), 2);
    let same = merged(first, &[one("failure", "z")], LATER);
    assert_eq!(same.len(), 2);
    assert_eq!(
        (text(&same[0], "state"), text(&same[0], "evidence")),
        (OPEN, "z")
    );
    let times = (whole(&same[0], "first"), whole(&same[0], "last"));
    assert_eq!(times, (Some(1), Some(LATER as i64)));
    assert_eq!(whole(&same[0], "times"), Some(1));
    assert_eq!(
        (text(&same[1], "signal"), text(&same[1], "state")),
        ("cost", SOLVED)
    );
    let back = merged(same, &[one("cost", "w")], 2 * LATER);
    assert_eq!(
        (text(&back[0], "signal"), whole(&back[0], "times")),
        ("cost", Some(2))
    );
    assert_eq!(text(&back[1], "state"), SOLVED);
}

#[test]
fn a_finding_missed_by_one_look_is_still_open_and_never_counted_twice() {
    let first = merged(Vec::new(), &[one("conflict", "x")], 1);
    let missed = merged(first, &[], 5 * 60 * 1000);
    assert_eq!(text(&missed[0], "state"), OPEN);
    let back = merged(missed, &[one("conflict", "x")], LATER);
    assert_eq!(whole(&back[0], "times"), Some(1));
}

#[test]
fn an_administrator_reads_what_was_noticed_and_it_outlives_a_restart() {
    let folder = Scratch::new("supervising");
    let board = opened(&folder);
    let id = task(&board, "hold");
    board
        .flow
        .store
        .edit(&id, |card| card.say("state", "failed"));
    board.looks_over(NOW);
    let read = |board: &Board, role| {
        let asked = Asked {
            method: "GET",
            path: "/api/server/findings",
            query: "",
            body: b"",
        };
        let told = board.answer(&asked, &who("ana", role));
        (told.status, String::from_utf8(told.body).unwrap())
    };
    let (status, told) = read(&board, Role::Admin);
    assert!(
        status == 200 && told.contains(&format!("failure:{id}")),
        "{told}"
    );
    assert_eq!(read(&board, Role::Operator).0, 403);
    board.stop();
    let kept = super::Supervising::open(&folder.0.join("home/board"));
    assert!(kept.value().to_json().contains(&format!("failure:{id}")));
}

#[test]
fn a_task_shipped_with_serious_points_open_stays_open_until_they_are_settled() {
    let with = |column: &str, state: &str, serious: bool, left: u8| {
        format!(
            r#"{{"state":"idle","column":"{column}","opinion":{{"state":"done","left":{left},"findings":[{{"state":"{state}","serious":{serious},"title":"A restart loses it"}}]}}}}"#
        )
    };
    let found = seen(&[card(&with("done", "open", true, 0))]);
    assert_eq!((found.len(), found[0].signal), (1, "shipped"));
    assert!(found[0].evidence.contains("1 serious") && found[0].evidence.contains("A restart"));
    assert_eq!(signals(&with("done", "sent", true, 2)), ["shipped"]);
    assert!(signals(&with("done", "open", false, 0)).is_empty());
    assert!(signals(&with("done", "sent", true, 0)).is_empty());
    assert!(signals(&with("review", "open", true, 0)).is_empty());
    let late = all(
        &[card(&with("done", "sent", true, 2))],
        (crate::machine::now() + 8 * 24 * 60 * 60 * 1000, false),
    );
    assert!(late.is_empty());
    let gone = with("done", "open", true, 0).replace("\"title\"", "\"gone\":true,\"title\"");
    assert!(signals(&gone).is_empty());
}

#[test]
fn a_shipped_task_whose_changes_left_the_diff_keeps_its_points_as_they_were() {
    let with = |column: &str| {
        let fields = format!(
            r#"{{"state":"idle","column":"{column}","opinion":{{"state":"done","findings":[{{"id":"f","state":"open","serious":true,"path":"a","side":"new","line":1,"code":"x"}}]}}}}"#
        );
        let mut card = card(&fields);
        crate::opinion::followed(&mut card, "");
        signals(&card.0.to_json())
    };
    assert_eq!(with("done"), ["shipped"]);
    assert!(with("review").is_empty());
}
