use std::sync::{Arc, Mutex};

use super::*;

fn page() -> Vec<Value> {
    json::parse(r#"[
            { "ref": "ref_1", "role": "link", "name": "Home", "visible": true },
            { "ref": "ref_2", "role": "textbox", "name": "", "attrs": { "placeholder": "Buscar produtos" }, "visible": true, "context": "banner" },
            { "ref": "ref_3", "role": "button", "name": "Entrar", "visible": false }
        ]"#)
        .unwrap()
        .as_array()
        .unwrap()
        .to_vec()
}

#[test]
fn the_model_sees_every_element_and_its_refs_are_kept_in_its_order() {
    let seen = Arc::new(Mutex::new(String::new()));
    let heard = Arc::clone(&seen);
    let ask: Ask = Arc::new(move |_system, prompt| {
        *heard.lock().unwrap() = prompt.to_string();
        Some(r#"Here: {"refs": ["ref_3", "ref_9", "ref_2", "ref_3"], "more": false}"#.to_string())
    });
    let candidates = page();
    let chosen = choose(&ask, "login button", &candidates, &[]).unwrap();
    let refs: Vec<&str> = chosen
        .picked
        .iter()
        .map(|candidate| text(candidate, "ref"))
        .collect();
    assert_eq!(refs, ["ref_3", "ref_2"]);
    assert!(!chosen.more);
    let prompt = seen.lock().unwrap().clone();
    assert!(prompt.starts_with("Description: login button"), "{prompt}");
    assert!(
        prompt.contains("ref_2 | textbox |  |  | placeholder=Buscar produtos | banner | on screen"),
        "{prompt}"
    );
    assert!(
        prompt.contains("ref_3 | button | Entrar |  |  |  | off screen"),
        "{prompt}"
    );
}

#[test]
fn a_failed_or_unreadable_answer_falls_back() {
    let silent: Ask = Arc::new(|_, _| None);
    assert!(choose(&silent, "x", &page(), &[]).is_none());
    let rambling: Ask = Arc::new(|_, _| Some("I think it is the login button".to_string()));
    assert!(choose(&rambling, "x", &page(), &[]).is_none());
}

#[test]
fn the_best_scored_elements_are_listed_first_and_each_only_once() {
    let candidates = page();
    let listed = listed(&candidates, &[&candidates[2]]);
    let refs: Vec<&str> = listed
        .lines()
        .filter_map(|line| line.split(" | ").next())
        .collect();
    assert_eq!(refs, ["ref_3", "ref_1", "ref_2"]);
}
