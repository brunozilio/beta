use super::{checked, cut, paged, shapes};
use crate::catalog::{Kind, may, must};
use crate::value::{figure, list, object, string, text, whole};
use json::Value;

fn read(text: &str) -> Value {
    json::parse(text).unwrap()
}

#[test]
fn a_call_with_a_wrong_missing_or_unknown_field_is_refused_with_its_name() {
    let fields = [must("a", Kind::Text, "A"), may("b", Kind::Flag, "B")];
    let told = |given: &str| checked(&fields, &read(given));
    assert_eq!(told(r#"{"a":"x","b":true}"#), Ok(()));
    assert_eq!(told("{}"), Err("give a".to_string()));
    assert_eq!(told(r#"{"a":1}"#), Err("a: send it as text".to_string()));
    let unknown = Err("c is not a field of this tool".to_string());
    assert_eq!(told(r#"{"a":"x","c":1}"#), unknown);
}

#[test]
fn a_long_answer_is_cut_and_a_diff_comes_in_pages() {
    let long = object(vec![("text", string("x".repeat(70_000)))]);
    assert_eq!(cut(long).get("cut"), Some(&Value::Bool(true)));
    let diff = || object(vec![("diff", string("y".repeat(30_001)))]);
    let last = paged(diff(), 2);
    assert_eq!((text(&last, "diff"), whole(&last, "pages")), ("y", Some(2)));
    assert_eq!(whole(&paged(diff(), 9), "page"), Some(2));
}

#[test]
fn a_task_is_told_briefly_with_what_it_waits_for() {
    let card = read(
        r#"{"id":"1","title":"T","column":"working","plan":"p","items":[{"kind":"text","text":"a"},{"kind":"ask","status":"pending","asked":2}]}"#,
    );
    assert!(shapes::is_task(&card));
    let brief = shapes::brief(&card);
    assert!(brief.get("items").is_none() && brief.get("plan").is_none());
    assert_eq!(whole(&list(&brief, "waitingFor")[0], "asked"), Some(2));
    assert!(brief.get("queue").is_none());
    let queued = read(r#"{"id":"1","items":[],"lane":{"text":"long words","place":2}}"#);
    let told = shapes::brief(&queued);
    assert_eq!(whole(&told, "queue"), Some(2));
    assert!(!told.to_json().contains("long words"));
    let whole_task = shapes::whole(&card, (None, 1));
    assert_eq!(list(&whole_task, "conversation").len(), 1);
    assert_eq!(whole(&whole_task, "before"), Some(1));
    let page = shapes::page(vec![figure(1), figure(2)], (0, 1));
    assert_eq!(whole(&page, "next"), Some(1));
}

#[test]
fn a_task_reviewed_many_times_still_tells_the_end_of_its_conversation() {
    let words = "w".repeat(900);
    let thread = |at: usize, resolved: &str| {
        format!(
            r#"{{"id":"t{at}","path":"a.rs","line":{at},"code":"x","comments":[{{"text":"{words}"}}],"resolved":{resolved}}}"#
        )
    };
    let done = (0..80).map(|at| thread(at, r#"{"at":1}"#));
    let threads: Vec<String> = done.chain([thread(80, "null")]).collect();
    let card = read(&format!(
        r#"{{"id":"c1","column":"review","threads":[{}],"items":[{{"kind":"result","text":"the end"}}]}}"#,
        threads.join(",")
    ));
    let told = cut(shapes::whole(&card, (None, 1)));
    assert_eq!(text(&list(&told, "conversation")[0], "text"), "the end");
    let told = list(&told, "threads");
    assert_eq!(told.len(), 81);
    assert_eq!(
        told[0].to_json(),
        r#"{"id":"t0","path":"a.rs","line":0,"resolved":true}"#
    );
    assert_eq!(text(&list(&told[80], "comments")[0], "text"), words);
}
