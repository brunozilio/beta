use super::*;

fn args(text: &str) -> Value {
    json::parse(text).unwrap_or(Value::Null)
}

#[test]
fn streamed_text_joins_the_last_block() {
    let mut transcript = Transcript::default();
    transcript.apply(Shown::Text("Olá".to_string()));
    transcript.apply(Shown::Text(", mundo".to_string()));
    assert_eq!(transcript.items, vec![Item::Text("Olá, mundo".to_string())]);
}

#[test]
fn a_result_closes_the_last_open_call_of_its_tool() {
    let mut transcript = Transcript::default();
    let call = |transcript: &mut Transcript| {
        transcript.apply(Shown::Call {
            name: "Bash".to_string(),
            args: args(r#"{"command":"cargo test"}"#),
            preview: None,
        });
    };
    call(&mut transcript);
    call(&mut transcript);
    transcript.apply(Shown::Result {
        name: "Bash".to_string(),
        ok: true,
        text: "ok".to_string(),
        preview: None,
    });
    let outcomes: Vec<bool> = transcript
        .items
        .iter()
        .filter_map(|item| match item {
            Item::Call(call) => Some(call.outcome.is_some()),
            _ => None,
        })
        .collect();
    assert_eq!(outcomes, vec![false, true]);
}

#[test]
fn a_call_is_named_by_its_most_telling_argument() {
    let named = summary("Edit", &args(r#"{"file_path":"src/x.rs","old":"a"}"#));
    assert_eq!(named, "Edit(src/x.rs)");
    assert_eq!(summary("TodoWrite", &args("{}")), "TodoWrite");
}

#[test]
fn an_agent_gathers_its_steps_and_outcome() {
    let mut transcript = Transcript::default();
    transcript.apply(Shown::AgentStart {
        id: "a".to_string(),
        agent: "explore".to_string(),
        label: "acha main".to_string(),
    });
    transcript.apply(Shown::AgentStep {
        id: "a".to_string(),
        step: "Grep main".to_string(),
        tokens: 40,
    });
    transcript.apply(Shown::AgentDone {
        id: "a".to_string(),
        ok: true,
        text: "achei".to_string(),
    });
    let agent = transcript.agents().next().cloned();
    assert_eq!(
        agent.map(|each| (each.steps.len(), each.tokens, each.outcome.is_some())),
        Some((1, 40, true))
    );
}
