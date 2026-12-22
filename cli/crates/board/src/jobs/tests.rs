use super::{MOST, lost, running, told};
use crate::card::Card;
use crate::testing::parsed;
use crate::value::{list, text, whole};

fn begun(card: &mut Card, id: &str) {
    let event = format!(r#"{{"type":"job","id":"{id}","command":"make {id}","name":"build"}}"#);
    told(card, &parsed(&event));
}

fn ended(card: &mut Card, id: &str, exit: i32) {
    let event = format!(r#"{{"id":"{id}","command":"make","exit":{exit},"tail":"last"}}"#);
    told(card, &parsed(&event));
}

#[test]
fn a_job_is_kept_with_how_it_ended_and_one_of_the_same_id_starts_another() {
    let mut card = Card::blank("c", Vec::new());
    begun(&mut card, "bg_1");
    begun(&mut card, "bg_1");
    assert_eq!((running(&card), list(&card.0, "jobs").len()), (1, 1));
    let at = whole(&list(&card.0, "jobs")[0], "at");
    ended(&mut card, "bg_1", 2);
    let job = list(&card.0, "jobs")[0].clone();
    assert_eq!((text(&job, "state"), text(&job, "tail")), ("ended", "last"));
    assert_eq!((whole(&job, "exit"), whole(&job, "at")), (Some(2), at));
    assert_eq!(running(&card), 0);
    begun(&mut card, "bg_1");
    assert_eq!((running(&card), list(&card.0, "jobs").len()), (1, 2));
    ended(&mut card, "bg_1", -1);
    assert_eq!(text(&list(&card.0, "jobs")[1], "state"), "stopped");
}

#[test]
fn a_program_that_leaves_takes_its_jobs_with_it_and_only_ended_ones_are_forgotten() {
    let mut card = Card::blank("c", Vec::new());
    begun(&mut card, "bg_0");
    for at in 1..=MOST {
        begun(&mut card, &format!("bg_{at}"));
        ended(&mut card, &format!("bg_{at}"), 0);
    }
    let jobs = list(&card.0, "jobs");
    assert_eq!(jobs.len(), MOST);
    assert_eq!(text(&jobs[0], "id"), "bg_0");
    assert_eq!(running(&card), 1);
    lost(&mut card);
    assert_eq!(running(&card), 0);
}

#[test]
fn a_search_in_the_background_that_found_nothing_is_kept_as_no_failure() {
    let kept = |command: &str| {
        let mut card = Card::blank("c", Vec::new());
        let event = format!(r#"{{"id":"bg_1","command":"{command}","exit":1,"tail":""}}"#);
        told(&mut card, &parsed(&event));
        text(&list(&card.0, "jobs")[0], "quiet").to_string()
    };
    assert_eq!(kept("sleep 1; grep -r none src"), "nothing");
    assert_eq!(kept("npm test"), "");
}
