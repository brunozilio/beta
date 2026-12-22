use super::*;
use crate::value::{list, text};

const REFUNDS: &str = "# Partial refunds\n\nLet support refund part of an order.\n\n## Steps\n\n1. Add an amount in `api/refund.rs`\n   - reject zero\n2. Check what was paid\n3. Cover it with tests\n\nShip behind a flag.\n\n## Files\n\n- `api/refund.rs`\n";

fn given(steps: &str) -> Value {
    json::parse(steps).unwrap()
}

fn changed(plan: &str, steps: &str) -> Edited {
    edited(plan, &given(steps)).unwrap().unwrap()
}

fn steps(edited: &Edited) -> Vec<&str> {
    let steps = list(&edited.outline, "steps").iter();
    steps.filter_map(Value::as_str).collect()
}

#[test]
fn a_step_left_out_reworded_added_or_moved_changes_only_the_steps_of_the_plan() {
    let edited = changed(
        REFUNDS,
        r#"[{"from":2,"text":"Cover it with tests"},{"from":0,"text":"Add an amount in cents"},{"text":"Tell support"}]"#,
    );
    assert_eq!(
        edited.plan,
        "# Partial refunds\n\nLet support refund part of an order.\n\n## Steps\n\n1. Cover it with tests\n2. Add an amount in cents\n   - reject zero\n3. Tell support\n\nShip behind a flag.\n\n## Files\n\n- `api/refund.rs`"
    );
    assert_eq!(
        steps(&edited),
        [
            "Cover it with tests",
            "Add an amount in cents",
            "Tell support"
        ]
    );
    assert_eq!(
        text(&edited.outline, "goal"),
        "Let support refund part of an order."
    );
    assert!(!edited.plan.contains("Check what was paid"));
}

#[test]
fn a_step_written_as_a_heading_takes_its_whole_section_with_it() {
    let plan = "# Webhooks\n\nRotate keys.\n\n## Step 1: Store two keys\n\nKeep both.\n\n```sh\n# not a heading\n```\n\n## Step 2: Check either\n\nOld one first.\n\n## Risks\n\nNone.\n";
    let edited = changed(plan, r#"[{"from":1,"text":"Check either"}]"#);
    assert_eq!(
        edited.plan,
        "# Webhooks\n\nRotate keys.\n\n## Step 1: Check either\n\nOld one first.\n\n## Risks\n\nNone."
    );
    let both = changed(
        plan,
        r#"[{"from":1,"text":"Check either"},{"from":0,"text":"Store two keys"}]"#,
    );
    let at = |words: &str| both.plan.find(words).unwrap();
    assert!(at("Old one first") < at("Step 2: Store two keys"));
    assert!(at("# not a heading") < at("## Risks"));
}

#[test]
fn steps_under_several_headings_keep_the_headings_when_one_is_left_out() {
    let plan = "Goal.\n\n## Change the api\n\n- One\n- Two\n\n## Change the page\n\n- Three\n";
    let edited = changed(
        plan,
        r#"[{"from":0,"text":"One"},{"from":2,"text":"Three"}]"#,
    );
    assert_eq!(
        edited.plan,
        "Goal.\n\n## Change the api\n\n- One\n\n## Change the page\n\n- Three"
    );
}

#[test]
fn a_plan_accepted_as_it_is_is_not_an_edit() {
    let all = r#"[{"from":0,"text":"Add an amount in `api/refund.rs`"},{"from":1,"text":"Check what was paid"},{"from":2,"text":"Cover it with tests"}]"#;
    assert_eq!(edited(REFUNDS, &given(all)), Ok(None));
}

#[test]
fn a_step_shown_cut_keeps_its_whole_text_unless_it_is_reworded() {
    let long = "é".repeat(900);
    let plan = format!("1. {long}\n2. Two\n3. Three\n");
    let shown: String = long.chars().take(LONG).collect();
    let edited = changed(
        &plan,
        &format!(r#"[{{"from":0,"text":"{shown}"}},{{"from":1,"text":"Two"}}]"#),
    );
    assert_eq!(edited.plan, format!("1. {long}\n2. Two"));
}

#[test]
fn steps_past_the_ones_shown_stay_in_the_plan() {
    let plan: Vec<String> = (1..=32).map(|at| format!("{at}. Step {at}")).collect();
    let edited = changed(&plan.join("\n"), r#"[{"from":0,"text":"Only this"}]"#);
    assert_eq!(edited.plan, "1. Only this\n2. Step 31\n3. Step 32");
}

#[test]
fn what_is_not_a_short_list_of_plain_steps_of_this_plan_is_refused() {
    let many = format!("[{}]", vec![r#"{"text":"a"}"#; STEPS + 1].join(","));
    let long = format!(r#"[{{"text":"{}"}}]"#, "a".repeat(LONG + 1));
    for steps in [
        "null",
        "[]",
        r#"["a"]"#,
        r#"[{"text":"  "}]"#,
        r#"[{"text":"a\n2. b"}]"#,
        r#"[{"from":-1,"text":"a"}]"#,
        r#"[{"from":"x","text":"a"}]"#,
        r#"[{"from":3,"text":"a"}]"#,
        r#"[{"from":0,"text":"a"},{"from":0,"text":"b"}]"#,
        many.as_str(),
        long.as_str(),
    ] {
        assert!(edited(REFUNDS, &given(steps)).is_err(), "{steps}");
    }
    assert!(edited("Just words.", &given(r#"[{"text":"a"}]"#)).is_err());
}

#[test]
fn every_other_section_goes_back_word_for_word_and_stays_in_the_outline() {
    let plan = "# X\n\n## Bloqueio\n\nSem acesso.\n\n## O que muda\n\n1. Um\n2. Dois\n3. Tres\n\n## Files\n\n- `a/b.rs`: novo\n\n## Testes\n\n1. roda\n2. olha\n\n```sh\nmake check\n```\n\n## Fora do escopo\n\n- resto\n";
    let edited = changed(plan, r#"[{"from":0,"text":"Um so"}]"#);
    assert_eq!(
        edited.plan,
        plan.replace("1. Um\n2. Dois\n3. Tres", "1. Um so")
            .trim_end()
    );
    assert_eq!(steps(&edited), ["Um so"]);
    let titles = |name: &str| {
        let each = list(&edited.outline, name).iter();
        each.map(|section| text(section, "title").to_string())
            .collect::<Vec<_>>()
    };
    assert_eq!(titles("before"), ["Bloqueio"]);
    assert_eq!(titles("after"), ["Testes", "Fora do escopo"]);
}

#[test]
fn a_plan_down_to_one_heading_step_still_shows_that_step_and_the_rest() {
    let plan = "# X\n\nGoal.\n\n## Step 1: Store\n\nKeep both.\n\n## Step 2: Check\n\n## Risks\n\n1. a\n2. b\n";
    let edited = changed(plan, r#"[{"from":0,"text":"Store"}]"#);
    assert_eq!(steps(&edited), ["Store"]);
    let details = list(&edited.outline, "details");
    assert_eq!(details[0].as_str(), Some("Keep both."));
    assert_eq!(text(&list(&edited.outline, "after")[0], "title"), "Risks");
}
