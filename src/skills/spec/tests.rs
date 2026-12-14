use super::*;

#[test]
fn ends_the_spec_by_saying_whether_an_agent_can_take_it() {
    assert_eq!(Spec.name(), "spec");
    assert!(Spec.instructions().contains("Ready for an agent: yes"));
}

#[test]
fn reads_the_task_from_the_tracker_or_asks_for_a_paste() {
    let text = Spec.instructions();
    assert!(text.contains("ConnectorGet"));
    assert!(text.contains("ask the person to paste the task"));
    assert!(text.contains(&toolbox::brand::fill("{folder}/.gitignore")));
    for policy in [
        "Blocked",
        "Supervised",
        "Draft-first",
        "Autonomous",
        "Guided",
    ] {
        assert!(text.contains(&format!("{policy}:")), "{policy}");
    }
    assert!(text.find("Supervised:") < text.find("Autonomous:"));
    assert!(
        text.contains("Nothing is implemented until the person approves")
            && text.contains("data-testid")
    );
}

#[test]
fn asks_what_is_open_before_writing_and_keeps_each_pull_request_safe_alone() {
    let text = Spec.instructions();
    let asked = text.find("Ask the person with AskUserQuestion");
    let written = text.find("Write `specs/changes/<task id>.md`");
    assert!(asked.is_some() && asked < written);
    assert!(text.contains("merged and deployed alone"));
    assert!(text.contains("expand and contract"));
}

#[test]
fn writes_the_spec_once_in_the_specs_repository_with_every_submodule_up_to_date() {
    let text = Spec.instructions();
    assert!(text.contains("git submodule update --init --remote"));
    assert!(text.contains("never commit a submodule's pointer"));
    assert!(text.contains("Never copy it into another repository"));
    assert!(text.contains("gh pr create --draft"));
}

#[test]
fn starts_from_the_discovery_record_and_lets_its_scores_raise_review() {
    let text = Spec.instructions();
    assert!(text.contains(&toolbox::brand::fill("{folder}/discovery/")));
    assert!(text.find("discovery record") < text.find("Write `specs/changes/<task id>.md`"));
    assert!(text.contains("scored T at 3, R is at least 2"));
    assert!(text.contains("When C is 3, add the context the agent must load"));
}
