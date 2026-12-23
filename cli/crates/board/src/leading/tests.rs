use super::{Led, STAGED, staged};
use crate::card::Card;
use crate::settings::{Settings, load};
use crate::testing::{Scratch, parsed, programs};
use json::Value;

const PLAIN: &str = r#"{"model":"a:one","effort":"low"}"#;

fn usual(config: &str) -> Settings {
    let folder = Scratch::new("leading");
    folder.write("config.json", config);
    load(&programs(), &folder.0, &folder.0)
}

fn card(fields: &str) -> Card {
    let mut card = Card::blank("c", Vec::new());
    if let Value::Object(fields) = parsed(fields) {
        for (name, value) in fields {
            card.set(&name, value);
        }
    }
    card
}

fn old(fields: &str, config: &str) -> Card {
    let mut card = card(fields);
    staged(&mut card, &usual(config));
    card
}

fn told(card: &Card, config: &str, built: bool) -> (String, String, String) {
    let led = Led::of(card, &usual(config), built);
    (led.model, led.effort, led.tiers.join(" "))
}

fn said(model: &str, effort: &str, tiers: &str) -> (String, String, String) {
    (model.to_string(), effort.to_string(), tiers.to_string())
}

#[test]
fn each_stage_is_led_by_its_own_choices_and_helped_by_its_own_small_model() {
    let chosen = r#"{"model":"p:main","effort":"max","tiers":{"execute":{"model":"b:main"},"plan_small":{"model":"p:small"},"build_small":{"model":"b:small","effort":"high"}}}"#;
    let execute = "execute_model=b:main execute_effort=low";
    assert_eq!(
        told(&card(chosen), PLAIN, false),
        said("p:main", "max", &format!("{execute} small_model=p:small"))
    );
    let small = "small_model=b:small small_effort=high";
    assert_eq!(
        told(&card(chosen), PLAIN, true),
        said("b:main", "low", &format!("{execute} {small}"))
    );
}

#[test]
fn what_was_not_chosen_follows_the_settings_and_a_choice_for_the_plan_leaves_the_build_alone() {
    let blank = card("{}");
    assert_eq!(told(&blank, PLAIN, false), told(&blank, PLAIN, true));
    let planned = card(r#"{"model":"p:main"}"#);
    assert_eq!(told(&planned, PLAIN, true).0, "a:one");
    let shared = r#"{"model":"a:one","execute_model":"b:two","small_model":"c:small","build_small_model":"d:small"}"#;
    assert_eq!(told(&blank, shared, true).0, "b:two");
    assert!(
        told(&blank, shared, false)
            .2
            .contains("small_model=c:small")
    );
    assert!(told(&blank, shared, true).2.contains("small_model=d:small"));
}

#[test]
fn a_build_with_no_model_chosen_anywhere_goes_on_with_the_one_that_planned() {
    let planned = card(r#"{"column":"working","model":"p:main","effort":"medium"}"#);
    let unset = r#"{"model":"","effort":""}"#;
    let (model, _, tiers) = told(&planned, unset, true);
    assert_eq!(model, "p:main");
    assert!(tiers.contains("execute_model=p:main"), "{tiers}");
}

#[test]
fn an_execute_model_chosen_before_leads_the_build_of_a_task_still_planning() {
    let given = r#"{"column":"planning","model":"p:main","effort":"high","tiers":{"execute":{"model":"b:two"}}}"#;
    let card = old(given, PLAIN);
    let (model, effort, _) = told(&card, PLAIN, true);
    assert_eq!((model.as_str(), effort.as_str()), ("b:two", "high"));
    assert_eq!(told(&card, PLAIN, false).0, "p:main");
    assert_eq!(card.0.get(STAGED), Some(&Value::Bool(true)));
}

#[test]
fn a_task_whose_build_began_before_goes_on_with_the_model_it_had() {
    let config =
        r#"{"model":"a:one","effort":"low","execute_model":"b:two","execute_effort":"max"}"#;
    let chosen = r#"{"column":"working","model":"p:main","effort":"high","tiers":{"execute":{"model":"c:three"}}}"#;
    for (given, wanted) in [
        (chosen, ("p:main", "high")),
        (r#"{"column":"review"}"#, ("a:one", "low")),
    ] {
        let (model, effort, _) = told(&old(given, config), config, true);
        assert_eq!((model.as_str(), effort.as_str()), wanted);
    }
}

#[test]
fn a_small_model_and_a_review_chosen_before_are_kept() {
    let given = r#"{"column":"working","tiers":{"small":{"model":"s:one"},"review":{"model":"r:one","effort":"max"}}}"#;
    let card = old(given, PLAIN);
    for built in [false, true] {
        let tiers = told(&card, PLAIN, built).2;
        assert!(tiers.contains("small_model=s:one"), "{tiers}");
        assert!(tiers.contains("review_model=r:one review_effort=max"));
    }
}

#[test]
fn a_review_left_to_a_person_reaches_no_program_as_a_model() {
    let config = r#"{"model":"a:one","review_model":"off"}"#;
    let card = card(r#"{"tiers":{"review":{"model":"off"}}}"#);
    assert!(!told(&card, config, true).2.contains("off"));
    assert_eq!(usual(config).models, ["a:one"]);
}

#[test]
fn only_what_runs_the_agent_counts_as_another_hand() {
    let led = Led::of(&card("{}"), &usual(PLAIN), true);
    let mut other = led.tiers.clone();
    other.push("review_model=r:one".to_string());
    assert!(led.same(("a:one", "low"), &other));
    assert!(!led.same(("a:one", "high"), &other));
    other.push("small_model=s:one".to_string());
    assert!(!led.same(("a:one", "low"), &other));
}
