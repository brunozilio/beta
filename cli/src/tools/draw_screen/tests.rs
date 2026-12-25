use super::*;
use testkit::{Rig, args};

const INPUT: &str = r#"{"screen":"<main>{{Filter}}{{List}}</main>","width":1280,"height":800,"decisions":[{"name":"Filter","options":[{"name":"Tabs","html":"<nav></nav>"}]},{"name":"List","options":[{"name":"Table","html":"<table></table>"},{"name":"By day","html":"<ol></ol>"}]}]}"#;

fn answers(picked: &[&[&str]]) -> Option<Vec<Vec<String>>> {
    let each = |labels: &&[&str]| labels.iter().map(|label| label.to_string()).collect();
    Some(picked.iter().map(each).collect())
}

#[test]
fn only_what_is_open_is_asked_and_every_pick_comes_back_by_name() {
    let rig = Rig::new().person_answers(answers(&[&["By day"]]));
    let out = DrawScreen.run(&rig.ctx(), &args(INPUT)).unwrap();
    assert!(out.starts_with("The person picked:\nFilter: Tabs\nList: By day\n\nWrite the plan"));
    assert_eq!(*rig.front.askers.lock().unwrap(), ["DrawScreen"]);
    let asked = rig.front.questions.lock().unwrap();
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0].0, "List");
    assert_eq!(asked[0].2[1], ("By day".to_string(), String::new()));
}

#[test]
fn a_whole_document_with_its_meta_tags_is_shown_the_first_time() {
    let rig = Rig::new().person_answers(answers(&[&["Table"]]));
    let page = INPUT.replace("<main>", "<head><meta charset='utf-8'></head><main>");
    let out = DrawScreen.run(&rig.ctx(), &args(&page)).unwrap();
    assert!(out.contains("List: Table"));
    assert_eq!(rig.front.questions.lock().unwrap().len(), 1);
}

#[test]
fn a_settled_decision_the_person_changed_comes_back_with_their_option() {
    let given = answers(&[&["By day"], &["Filter", "Search"]]);
    let rig = Rig::new().person_answers(given);
    let out = DrawScreen.run(&rig.ctx(), &args(INPUT)).unwrap();
    assert!(out.starts_with("The person picked:\nFilter: Search\nList: By day\n\nWrite the plan"));
}

#[test]
fn another_idea_the_person_types_asks_for_a_new_drawing() {
    let rig = Rig::new().person_answers(answers(&[&["cards with a photo"]]));
    let out = DrawScreen.run(&rig.ctx(), &args(INPUT)).unwrap();
    assert!(out.contains(
        "The person picked:\nFilter: Tabs\n\nThey ask for something else:\ncards with a photo"
    ));
    assert!(out.contains("drawing again with DrawScreen"));
}

#[test]
fn with_no_one_to_pick_the_model_decides_and_nothing_waits() {
    let rig = Rig::new().alone();
    let why = DrawScreen.run(&rig.ctx(), &args(INPUT)).unwrap_err();
    assert!(why.contains("decide how the screen looks on your own"));
    assert!(rig.front.questions.lock().unwrap().is_empty());
    let rig = Rig::new().person_answers(None);
    let why = DrawScreen.run(&rig.ctx(), &args(INPUT)).unwrap_err();
    assert!(why.contains("picked nothing"));
}

#[test]
fn a_drawing_with_nothing_open_or_with_a_script_is_never_shown() {
    let rig = Rig::new().person_answers(answers(&[&["Table"]]));
    let settled = r#"{"screen":"{{A}}","width":400,"height":800,"decisions":[{"name":"A","options":[{"name":"B","html":"c"}]}]}"#;
    let why = DrawScreen.run(&rig.ctx(), &args(settled)).unwrap_err();
    assert!(why.contains("nothing to pick"));
    let script = INPUT.replace("<ol></ol>", "<script></script>");
    assert!(DrawScreen.run(&rig.ctx(), &args(&script)).is_err());
    assert!(rig.front.questions.lock().unwrap().is_empty());
}

#[test]
fn it_reads_only_belongs_to_the_main_agent_and_draws_one_screen_at_a_time() {
    assert!(DrawScreen.read_only() && DrawScreen.main_only());
    assert!(DrawScreen.one_at_a_time());
}
