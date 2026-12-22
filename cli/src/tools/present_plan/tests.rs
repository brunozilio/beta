use super::*;
use crate::hooks::reminders::testing::fired;
use crate::tools::review::{BYPASS, MANUAL};
use sdk::hook::Event;
use testkit::{Rig, args};

fn picked(answer: &str) -> Option<Vec<Vec<String>>> {
    Some(vec![vec![answer.to_string()]])
}

const PLAN: &str = r##"{"plan":"# Plan\n1. Add the route"}"##;

#[test]
fn the_whole_plan_goes_to_the_person_and_an_approval_says_to_carry_it_out() {
    let rig = Rig::new().person_answers(picked(MANUAL));
    let out = PresentPlan::default().run(&rig.ctx(), &args(PLAN)).unwrap();
    assert!(
        out.contains("approved") && out.contains("each edit"),
        "{out}"
    );
    let asked = rig.front.questions.lock().unwrap();
    assert_eq!(asked[0].1, "# Plan\n1. Add the route");
}

#[test]
fn the_bypass_choice_says_no_more_prompts_will_come() {
    let rig = Rig::new().person_answers(picked(BYPASS));
    let out = PresentPlan::default().run(&rig.ctx(), &args(PLAN)).unwrap();
    assert!(out.contains("without permission prompts"), "{out}");
}

#[test]
fn a_requested_change_comes_back_with_the_ask_to_present_again() {
    let rig = Rig::new().person_answers(picked("Split step 1"));
    let out = PresentPlan::default().run(&rig.ctx(), &args(PLAN)).unwrap();
    assert!(out.contains("Split step 1"), "{out}");
    assert!(out.contains("present it again with ExitPlanMode"), "{out}");
}

#[test]
fn a_closed_plan_is_not_carried_out() {
    let rig = Rig::new().person_answers(None);
    let err = PresentPlan::default()
        .run(&rig.ctx(), &args(PLAN))
        .unwrap_err();
    assert!(err.contains("do not carry it out"), "{err}");
}

#[test]
fn an_empty_or_huge_plan_is_refused_before_the_person_sees_it() {
    let rig = Rig::new();
    let empty = PresentPlan::default().run(&rig.ctx(), &args(r#"{"plan":" "}"#));
    assert!(
        empty
            .unwrap_err()
            .contains("write the whole plan to .agents/plans/")
    );
    let huge = format!(r#"{{"plan":"{}"}}"#, "x".repeat(MOST + 1));
    let err = PresentPlan::default()
        .run(&rig.ctx(), &args(&huge))
        .unwrap_err();
    assert!(err.contains("shorten it"), "{err}");
    assert!(rig.front.questions.lock().unwrap().is_empty());
}

#[test]
fn with_no_plan_text_the_plan_file_written_last_is_presented() {
    let rig = Rig::new()
        .with_file("/work/.agents/plans/route.md", "# Route plan")
        .person_answers(picked(MANUAL));
    let (tool, watch) = pair();
    let past = sdk::Past {
        tool: "Write".to_string(),
        args: r#"{"file_path":".agents/plans/route.md"}"#.to_string(),
        ok: true,
    };
    let event = Event::PostToolUse {
        past: &past,
        text: "written",
    };
    assert!(fired(&watch.hooks, &rig.ctx(), &event, true).is_empty());
    let out = tool.run(&rig.ctx(), &args("{}")).unwrap();
    assert!(out.contains("approved the plan"));
    let asked = rig.front.questions.lock().unwrap().clone();
    assert!(asked[0].1.contains("# Route plan"), "{asked:?}");
}

#[test]
fn a_plan_edited_while_approved_comes_back_whole_as_the_one_to_carry_out() {
    let edited = vec![vec![MANUAL.to_string(), "1. Only this".to_string()]];
    let rig = Rig::new().person_answers(Some(edited));
    let out = PresentPlan::default().run(&rig.ctx(), &args(PLAN)).unwrap();
    assert!(out.ends_with("\n\n1. Only this"), "{out}");
    assert!(out.contains("not the one you presented"), "{out}");
    assert!(!out.contains("Add the route"), "{out}");
}
