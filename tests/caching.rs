use json::Value;
use provider_kiro::kiro::Kiro;
use sdk::{
    Block, Cache, Config, EncodeInput, Intent, Message, Provider, Role, Tokens, ToolSpec, Turn,
};
use testkit::Bench;

const ARN: &str = "arn:aws:codewhisperer:us-east-1:111122223333:profile/ABCDEF";

fn message(role: Role, blocks: &[Block]) -> Message {
    Message {
        role,
        blocks: blocks.to_vec(),
    }
}

fn first_turn() -> Result<Turn, String> {
    let schema = json::parse(r#"{"type":"object","properties":{"path":{"type":"string"}}}"#);
    let schema = schema.map_err(|error| error.to_string())?;
    Ok(Turn {
        model: "claude-sonnet-4.5".to_string(),
        system: "Help with the code.".to_string(),
        messages: vec![message(
            Role::User,
            &[
                Block::Text("hello".to_string()),
                Block::Reminder("Run the tests first.".to_string()),
            ],
        )],
        tools: vec![ToolSpec {
            name: "Read".to_string(),
            description: "Read a file.".to_string(),
            schema,
        }],
        effort: "medium".to_string(),
        max_tokens: 1000,
        intent: Some(Intent {
            cache: Some(Cache::Long),
            key: Some("session-1".to_string()),
        }),
        conversation: "session-1".to_string(),
    })
}

fn later(turn: &Turn, asked: &str) -> Turn {
    let mut later = turn.clone();
    later.messages.push(message(
        Role::Assistant,
        &[Block::Text("Hi, what next?".to_string())],
    ));
    later.messages.push(message(
        Role::User,
        &[
            Block::Text(asked.to_string()),
            Block::Reminder("The mode is now plan.".to_string()),
        ],
    ));
    later
}

fn encoded(turn: &Turn) -> Result<Value, String> {
    let bench = Bench::default();
    let ctx = bench.ctx();
    let config = Config {
        auth: Some(Tokens {
            access_token: "a".to_string(),
            account_id: ARN.to_string(),
            ..Tokens::default()
        }),
        ..Config::default()
    };
    let base = Kiro.base(&ctx, &config);
    let input = EncodeInput {
        turn,
        model: None,
        config: &config,
        base: &base,
    };
    let call = Kiro
        .encode(&ctx, &input)
        .map_err(|refused| refused.message)?;
    Ok(call.body)
}

fn only_a_mark(item: &Value) -> bool {
    matches!(item, Value::Object(fields) if fields.len() == 1 && fields[0].0 == "cachePoint")
}

fn unmarked(value: &Value) -> Value {
    match value {
        Value::Object(fields) => Value::Object(
            fields
                .iter()
                .filter(|(key, _)| key != "cachePoint")
                .map(|(key, value)| (key.clone(), unmarked(value)))
                .collect(),
        ),
        Value::Array(items) => Value::Array(
            items
                .iter()
                .filter(|item| !only_a_mark(item))
                .map(unmarked)
                .collect(),
        ),
        other => other.clone(),
    }
}

fn outside(body: &Value, inside: &[&str]) -> Value {
    let Value::Object(fields) = body else {
        return body.clone();
    };
    let kept = fields
        .iter()
        .filter(|(key, _)| !inside.contains(&key.as_str()));
    Value::Object(kept.cloned().collect())
}

fn prefix(body: &Value) -> Option<String> {
    let body = unmarked(body);
    let state = body.get("conversationState")?;
    let input = state
        .get("currentMessage")
        .and_then(|current| current.get("userInputMessage"))?;
    let context = input.get("userInputMessageContext");
    let tools = context.and_then(|context| context.get("tools")).cloned();
    let current = Value::Object(vec![(
        "userInputMessage".to_string(),
        outside(input, &["userInputMessageContext"]),
    )]);
    let mut messages = state
        .get("history")
        .and_then(Value::as_array)
        .map(<[Value]>::to_vec)
        .unwrap_or_default();
    messages.push(current);
    let whole = Value::Array(messages).to_json();
    Some(format!(
        "{}{}",
        tools.unwrap_or(Value::Null).to_json(),
        whole.trim_end_matches(']')
    ))
}

#[test]
fn a_later_turn_starts_with_the_bytes_of_the_earlier_one() {
    let first = first_turn().unwrap();
    let earlier = encoded(&first).unwrap();
    let now = encoded(&later(&first, "and now?")).unwrap();
    let (before, after) = (prefix(&earlier).unwrap(), prefix(&now).unwrap());
    assert!(after.starts_with(&before), "{before}\n---\n{after}");
    assert!(after.len() > before.len());
    let state = |body: &Value| {
        outside(
            body.get("conversationState").unwrap(),
            &["history", "currentMessage"],
        )
    };
    assert_eq!(state(&earlier), state(&now));
    assert_eq!(
        outside(&earlier, &["conversationState"]),
        outside(&now, &["conversationState"])
    );
}

#[test]
fn a_compaction_matches_the_main_request_up_to_its_instructions() {
    let main = later(&first_turn().unwrap(), "and now?");
    let mut compaction = main.clone();
    let asked = "Summarize the conversation so far.";
    if let Some(last) = compaction.messages.last_mut() {
        last.blocks.push(Block::Reminder(asked.to_string()));
    }
    let state = |turn: &Turn| {
        encoded(turn)
            .unwrap()
            .get("conversationState")
            .cloned()
            .unwrap()
    };
    let (first, body) = (state(&main), state(&compaction));
    assert_eq!(first.get("history"), body.get("history"));
    let input = |state: &Value| {
        let current = state.get("currentMessage").unwrap();
        current.get("userInputMessage").cloned().unwrap()
    };
    let (sent, summarized) = (input(&first), input(&body));
    let content = |input: &Value| {
        input
            .get("content")
            .and_then(Value::as_str)
            .unwrap()
            .to_string()
    };
    assert_eq!(
        content(&summarized),
        format!("{}\n\n{asked}", content(&sent))
    );
    assert_eq!(
        outside(&sent, &["content"]),
        outside(&summarized, &["content"])
    );
    let around = ["history", "currentMessage"];
    assert_eq!(outside(&first, &around), outside(&body, &around));
}
