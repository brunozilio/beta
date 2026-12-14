use super::super::frontmatter::parse;
use super::{agent, agent_file, skill, skill_file};
use sdk::{Agent, Skill};

#[test]
fn a_skill_takes_its_folder_name_and_points_to_its_other_files() {
    let document = parse("---\ndescription: Write it\n---\n1. Do.").unwrap();
    let read = skill(
        document,
        "spec",
        Some(&toolbox::brand::fill("/w/{folder}/skills/spec")),
    )
    .unwrap();
    assert_eq!(read.name(), "spec");
    assert_eq!(read.description(), "Write it");
    assert!(read.instructions().starts_with("1. Do."));
    assert!(
        read.instructions()
            .contains(&toolbox::brand::fill("/w/{folder}/skills/spec"))
    );
}

#[test]
fn a_skill_whose_name_is_not_its_folder_or_without_a_description_is_refused() {
    let other = parse("---\nname: other\ndescription: x\n---\nDo.").unwrap();
    assert!(skill(other, "spec", None).unwrap_err().contains("folder"));
    let bare = parse("---\nname: spec\n---\nDo.").unwrap();
    assert!(
        skill(bare, "spec", None)
            .unwrap_err()
            .contains("description")
    );
    let empty = parse("---\ndescription: x\n---\n").unwrap();
    assert!(
        skill(empty, "spec", None)
            .unwrap_err()
            .contains("instructions")
    );
    for wrong in ["Spec", "my_spec", "-spec", "spec-", "my--spec"] {
        let document = parse("---\ndescription: x\n---\nDo.").unwrap();
        assert!(
            skill(document, wrong, None)
                .unwrap_err()
                .contains("lowercase"),
            "{wrong}"
        );
    }
    let joined = parse("---\ndescription: x\n---\nDo.").unwrap();
    assert!(skill(joined, "cross-specs-2", None).is_ok());
}

#[test]
fn an_agent_reads_its_tools_tier_effort_and_whether_it_only_reads() {
    let text = "---\nname: checker\ndescription: Checks\ntools: Read, grep\ntier: review\neffort: high\nread_only: true\n---\nCheck.";
    let read = agent(parse(text).unwrap(), "file").unwrap();
    assert_eq!(read.name(), "checker");
    assert_eq!(read.tools(), Some(vec!["Read", "Grep"]));
    assert_eq!(
        (read.model(), read.effort()),
        (Some("review"), Some("high"))
    );
    assert!(read.read_only());
    let plain = agent(parse("---\ndescription: d\n---\nGo.").unwrap(), "helper").unwrap();
    assert_eq!(plain.name(), "helper");
    assert_eq!(plain.tools(), None);
    assert!(!plain.read_only());
}

#[test]
fn a_skill_or_agent_written_to_a_file_reads_back_the_same() {
    for each in crate::skills::all() {
        let written = skill_file(each.as_ref());
        let back = skill(parse(&written).unwrap(), each.name(), None).unwrap();
        assert_eq!(back.description(), each.description());
        assert_eq!(back.instructions(), each.instructions().trim());
        assert_eq!(back.user_invocable(), each.user_invocable());
    }
    for each in crate::agents::all() {
        let back = agent(parse(&agent_file(each.as_ref())).unwrap(), "x").unwrap();
        assert_eq!(back.name(), each.name());
        assert_eq!(back.description(), each.description());
        assert_eq!(back.instructions(), each.instructions().trim());
        assert_eq!(back.tools(), each.tools());
        assert_eq!((back.model(), back.effort()), (each.model(), each.effort()));
        assert_eq!(back.read_only(), each.read_only());
    }
}

#[test]
fn an_agent_names_its_model_the_skills_it_may_load_and_the_agents_it_may_hand_work_to() {
    let text = "---\ndescription: Reviews\nmodel: claude-haiku\nskills: [review, mutation]\nsubagents: explore, plan\n---\nReview.";
    let read = agent(parse(text).unwrap(), "reviewer").unwrap();
    assert_eq!(read.model(), Some("claude-haiku"));
    assert_eq!(read.skills(), Some(vec!["review", "mutation"]));
    assert_eq!(read.subagents(), Some(vec!["explore", "plan"]));
    let back = agent(parse(&agent_file(&read)).unwrap(), "reviewer").unwrap();
    assert_eq!(back.model(), read.model());
    assert_eq!(back.skills(), read.skills());
    assert_eq!(back.subagents(), read.subagents());
    let plain = agent(parse("---\ndescription: d\n---\nGo.").unwrap(), "helper").unwrap();
    assert_eq!(
        (plain.model(), plain.skills(), plain.subagents()),
        (None, None, None)
    );
}
