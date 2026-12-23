use super::{NAMED, STAGED, named, staged};
use crate::card::Card;
use crate::leading::Led;
use crate::settings::{Settings, load};
use crate::testing::{Scratch, card, programs};
use json::Value;

const PLAIN: &str = r#"{"model":"a:one","effort":"low"}"#;

fn usual(config: &str) -> Settings {
    let folder = Scratch::new("settling");
    folder.write("config.json", config);
    load(&programs(), &folder.0, &folder.0)
}

fn old(fields: &str, config: &str) -> Card {
    let mut card = card(fields);
    staged(&mut card, &usual(config));
    named(&mut card, &usual(config));
    card
}

fn led(card: &Card, built: bool) -> (String, String) {
    let led = Led::of(card, built);
    (led.model, led.effort)
}

fn said(model: &str, effort: &str) -> (String, String) {
    (model.to_string(), effort.to_string())
}

#[test]
fn a_task_left_to_the_defaults_keeps_by_name_the_models_it_would_have_run_on() {
    let config = r#"{"model":"a:one","effort":"high","execute_model":"b:two","small_model":"c:small","build_small_model":"d:small","review_model":"r:one"}"#;
    let mut card = card("{}");
    named(&mut card, &usual(config));
    assert_eq!(led(&card, false), said("a:one", "high"));
    assert_eq!(led(&card, true), said("b:two", "high"));
    let tiers = |built| Led::of(&card, built).tiers.join(" ");
    assert!(tiers(false).contains("small_model=c:small"));
    assert!(tiers(true).contains("small_model=d:small"));
    assert!(tiers(true).contains("review_model=r:one"));
    assert_eq!(card.0.get(NAMED), Some(&Value::Bool(true)));
}

#[test]
fn a_build_left_to_the_default_stays_on_it_when_the_plan_had_a_model_of_its_own() {
    let mut planned = card(r#"{"model":"p:main","effort":"max"}"#);
    named(&mut planned, &usual(PLAIN));
    assert_eq!(led(&planned, false), said("p:main", "max"));
    assert_eq!(led(&planned, true), said("a:one", "low"));
}

#[test]
fn with_no_default_the_build_takes_the_plan_s_model_and_a_blank_task_stays_blank() {
    let unset = usual(r#"{"model":""}"#);
    let mut planned = card(r#"{"model":"p:main"}"#);
    named(&mut planned, &unset);
    assert_eq!(led(&planned, true).0, "p:main");
    let mut blank = card("{}");
    named(&mut blank, &unset);
    assert_eq!(led(&blank, false).0, "");
}

#[test]
fn an_execute_model_chosen_before_leads_the_build_of_a_task_still_planning() {
    let given = r#"{"column":"planning","model":"p:main","effort":"high","tiers":{"execute":{"model":"b:two"}}}"#;
    let card = old(given, PLAIN);
    assert_eq!(led(&card, true), said("b:two", "high"));
    assert_eq!(led(&card, false).0, "p:main");
    assert_eq!(card.0.get(STAGED), Some(&Value::Bool(true)));
}

#[test]
fn a_task_whose_build_began_before_goes_on_with_the_model_it_had() {
    let config =
        r#"{"model":"a:one","effort":"low","execute_model":"b:two","execute_effort":"max"}"#;
    let chosen = r#"{"column":"working","model":"p:main","effort":"high","tiers":{"execute":{"model":"c:three"}}}"#;
    for (given, wanted) in [
        (chosen, said("p:main", "high")),
        (r#"{"column":"review"}"#, said("a:one", "low")),
    ] {
        assert_eq!(led(&old(given, config), true), wanted);
    }
}

#[test]
fn a_small_model_and_a_review_chosen_before_are_kept() {
    let given = r#"{"column":"working","tiers":{"small":{"model":"s:one"},"review":{"model":"r:one","effort":"max"}}}"#;
    let card = old(given, PLAIN);
    for built in [false, true] {
        let tiers = Led::of(&card, built).tiers.join(" ");
        assert!(tiers.contains("small_model=s:one"), "{tiers}");
        assert!(tiers.contains("review_model=r:one review_effort=max"));
    }
}
