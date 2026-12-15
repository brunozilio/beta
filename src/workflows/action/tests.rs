use super::*;

fn parsed(text: &str) -> Value {
    json::parse(text).unwrap()
}

#[test]
fn a_step_that_runs_a_command_keeps_it_and_the_default_mode() {
    let action = Action::read(&parsed(r#"{"run":"make check"}"#), "test").unwrap();
    assert_eq!(action.kind, Kind::Run("make check".to_string()));
    assert_eq!(action.mode, "default");
    assert!(action.prompt.is_empty());
}

#[test]
fn a_step_for_an_agent_or_a_skill_needs_a_prompt() {
    let agent = parsed(r#"{"agent":"reviewer","prompt":"Review it","mode":"plan"}"#);
    let action = Action::read(&agent, "review").unwrap();
    assert_eq!(action.kind, Kind::Agent("reviewer".to_string()));
    assert_eq!(action.mode, "plan");
    let skill = Action::read(&parsed(r#"{"skill":"commit"}"#), "ship");
    assert!(skill.unwrap_err().contains("needs a `prompt`"));
    let main = Action::read(&parsed(r#"{"prompt":"Say hi"}"#), "hi").unwrap();
    assert_eq!(main.kind, Kind::Main);
}

#[test]
fn a_step_with_two_kinds_an_unknown_mode_or_a_prompt_on_a_command_is_refused() {
    let both = Action::read(&parsed(r#"{"run":"ls","agent":"x","prompt":"p"}"#), "a");
    assert!(both.unwrap_err().contains("more than one"));
    let mode = Action::read(&parsed(r#"{"prompt":"p","mode":"yolo"}"#), "a");
    assert!(mode.unwrap_err().contains("named yolo"));
    let prompted = Action::read(&parsed(r#"{"run":"ls","prompt":"p"}"#), "a");
    assert!(prompted.unwrap_err().contains("takes no `prompt`"));
    let shape = Action::read(&parsed(r#""ls""#), "a");
    assert!(shape.unwrap_err().contains("must be an object"));
}
