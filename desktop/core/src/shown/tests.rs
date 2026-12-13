use super::*;
use sdk::front::Question;

#[test]
fn a_step_of_an_agent_keeps_its_tool_and_step() {
    let show = Show::AgentStep {
        id: "a1",
        label: "explore",
        tool: "Grep",
        step: "fn main",
        tokens: 7,
    };
    let expected = Shown::AgentStep {
        id: "a1".to_string(),
        step: "Grep fn main".to_string(),
        tokens: 7,
    };
    assert_eq!(Shown::from(&show), expected);
}

#[test]
fn a_question_is_copied_whole() {
    let choices = vec![("Sim".to_string(), "faz".to_string())];
    let question = Question {
        header: "H",
        text: "Q?",
        choices: &choices,
        multi: true,
    };
    let asked = Asked::from(&question);
    assert_eq!(asked.choices, choices);
    assert!(asked.multi);
    assert!(!asked.secret);
}
