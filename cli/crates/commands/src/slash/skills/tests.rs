use super::said;
use builtin::project::Copied;

#[test]
fn the_copy_says_what_was_written_kept_and_unknown() {
    let home = toolbox::brand::folder();
    let copied = Copied {
        written: vec![format!("{home}/skills/spec/SKILL.md")],
        kept: vec![format!("{home}/skills/task/SKILL.md")],
        unknown: vec!["nothing".to_string()],
    };
    let text = said(&copied);
    assert!(text.starts_with(&format!("copied 1 into {home};")));
    assert!(text.contains(&format!("left as they were: {home}/skills/task/SKILL.md")));
    assert!(text.ends_with("no skill or agent named nothing"));
    assert!(!said(&Copied::default()).contains("left as they were"));
}
