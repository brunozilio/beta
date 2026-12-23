use super::Led;
use crate::card::Card;
use crate::testing::card;

fn told(card: &Card, built: bool) -> (String, String, String) {
    let led = Led::of(card, built);
    (led.model, led.effort, led.tiers.join(" "))
}

fn said(model: &str, effort: &str, tiers: &str) -> (String, String, String) {
    (model.to_string(), effort.to_string(), tiers.to_string())
}

#[test]
fn each_stage_is_led_by_its_own_choices_and_helped_by_its_own_small_model() {
    let chosen = card(
        r#"{"model":"p:main","effort":"max","tiers":{"execute":{"model":"b:main","effort":"low"},"plan_small":{"model":"p:small"},"build_small":{"model":"b:small","effort":"high"}}}"#,
    );
    let execute = "execute_model=b:main execute_effort=low";
    let small = "small_model=p:small small_effort=low";
    assert_eq!(
        told(&chosen, false),
        said("p:main", "max", &format!("{execute} {small}"))
    );
    let small = "small_model=b:small small_effort=high";
    assert_eq!(
        told(&chosen, true),
        said("b:main", "low", &format!("{execute} {small}"))
    );
}

#[test]
fn a_build_with_nothing_of_its_own_goes_on_as_the_plan_did() {
    let planned = card(r#"{"model":"p:main","effort":"high"}"#);
    assert_eq!(told(&planned, true), told(&planned, false));
    assert_eq!(told(&planned, true).0, "p:main");
}

#[test]
fn a_small_model_that_was_not_chosen_is_told_as_none_so_no_setting_of_the_machine_stands_in() {
    let planned = card(r#"{"model":"p:main"}"#);
    let tiers = Led::of(&planned, false).tiers;
    assert!(tiers.contains(&"small_model=".to_string()), "{tiers:?}");
    assert!(tiers.contains(&"small_effort=low".to_string()));
}

#[test]
fn a_task_with_no_model_is_led_by_none() {
    assert_eq!(told(&card("{}"), true).0, "");
}

#[test]
fn a_review_left_to_a_person_reaches_no_program_as_a_model() {
    let card = card(r#"{"model":"a:one","tiers":{"review":{"model":"off"}}}"#);
    assert!(!told(&card, true).2.contains("off"));
}

#[test]
fn only_what_runs_the_agent_counts_as_another_hand() {
    let led = Led::of(&card(r#"{"model":"a:one","effort":"low"}"#), true);
    let mut other = led.tiers.clone();
    other.push("review_model=r:one".to_string());
    assert!(led.same(("a:one", "low"), &other));
    assert!(!led.same(("a:one", "high"), &other));
    other.push("small_model=s:one".to_string());
    assert!(!led.same(("a:one", "low"), &other));
}
