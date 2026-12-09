use json::Value;
use sdk::turn::Image;
use sdk::{Block, Config, Message, Role, Tokens};

pub fn object(fields: Vec<(&str, Value)>) -> Value {
    let named = |(name, value): (&str, Value)| (name.to_string(), value);
    Value::Object(fields.into_iter().map(named).collect())
}

pub fn string(text: &str) -> Value {
    Value::String(text.to_string())
}

fn maybe(text: Option<&String>) -> Value {
    text.map_or(Value::Null, |text| string(text))
}

pub fn text<'a>(value: &'a Value, key: &str) -> &'a str {
    value.get(key).and_then(Value::as_str).unwrap_or("")
}

fn owned(value: &Value, key: &str) -> Option<String> {
    value.get(key).and_then(Value::as_str).map(str::to_string)
}

fn image_json(image: &Image) -> Value {
    object(vec![
        ("media_type", string(&image.media_type)),
        ("data", string(&image.data)),
    ])
}

fn image_from(value: &Value) -> Image {
    Image {
        media_type: text(value, "media_type").to_string(),
        data: text(value, "data").to_string(),
    }
}

fn block_json(block: &Block) -> Value {
    match block {
        Block::Text(said) => object(vec![("type", string("text")), ("text", string(said))]),
        Block::Reminder(said) => object(vec![("type", string("reminder")), ("text", string(said))]),
        Block::Image(image) => object(vec![
            ("type", string("image")),
            ("image", image_json(image)),
        ]),
        Block::ToolUse { id, name, input } => object(vec![
            ("type", string("tool_use")),
            ("id", string(id)),
            ("name", string(name)),
            ("input", input.clone()),
        ]),
        Block::ToolResult {
            id,
            content,
            is_error,
            images,
        } => object(vec![
            ("type", string("tool_result")),
            ("id", string(id)),
            ("content", string(content)),
            ("is_error", Value::Bool(*is_error)),
            (
                "images",
                Value::Array(images.iter().flatten().map(image_json).collect()),
            ),
        ]),
        Block::Thinking {
            text: thought,
            payload,
            origin,
        } => object(vec![
            ("type", string("thinking")),
            ("text", string(thought)),
            ("payload", maybe(payload.as_ref())),
            ("origin", maybe(origin.as_ref())),
        ]),
        Block::Native { origin, item } => object(vec![
            ("type", string("native")),
            ("origin", string(origin)),
            ("item", item.clone()),
        ]),
    }
}

fn block_from(value: &Value) -> Result<Block, String> {
    let said = || text(value, "text").to_string();
    let id = || text(value, "id").to_string();
    let block = match text(value, "type") {
        "text" => Block::Text(said()),
        "reminder" => Block::Reminder(said()),
        "image" => Block::Image(image_from(value.get("image").unwrap_or(&Value::Null))),
        "tool_use" => Block::ToolUse {
            id: id(),
            name: text(value, "name").to_string(),
            input: value.get("input").cloned().unwrap_or(Value::Null),
        },
        "tool_result" => {
            let images = value
                .get("images")
                .and_then(Value::as_array)
                .unwrap_or_default();
            Block::ToolResult {
                id: id(),
                content: text(value, "content").to_string(),
                is_error: value.get("is_error") == Some(&Value::Bool(true)),
                images: (!images.is_empty()).then(|| images.iter().map(image_from).collect()),
            }
        }
        "thinking" => Block::Thinking {
            text: said(),
            payload: owned(value, "payload"),
            origin: owned(value, "origin"),
        },
        "native" => Block::Native {
            origin: text(value, "origin").to_string(),
            item: value.get("item").cloned().unwrap_or(Value::Null),
        },
        other => {
            return Err(format!(
                "the saved conversation has an unknown block `{other}`"
            ));
        }
    };
    Ok(block)
}

pub fn message_json(message: &Message) -> Value {
    let role = match message.role {
        Role::User => "user",
        Role::Assistant => "assistant",
    };
    object(vec![
        ("role", string(role)),
        (
            "blocks",
            Value::Array(message.blocks.iter().map(block_json).collect()),
        ),
    ])
}

pub fn message_from(value: &Value) -> Result<Message, String> {
    let role = match text(value, "role") {
        "user" => Role::User,
        "assistant" => Role::Assistant,
        other => {
            return Err(format!(
                "the saved conversation has an unknown role `{other}`"
            ));
        }
    };
    let blocks = value
        .get("blocks")
        .and_then(Value::as_array)
        .unwrap_or_default();
    Ok(Message {
        role,
        blocks: blocks.iter().map(block_from).collect::<Result<_, _>>()?,
    })
}

fn tokens_json(tokens: &Tokens) -> Value {
    object(vec![
        ("access_token", string(&tokens.access_token)),
        ("refresh_token", string(&tokens.refresh_token)),
        ("account_id", string(&tokens.account_id)),
        ("expires_at", maybe(tokens.expires_at.as_ref())),
        ("email", maybe(tokens.email.as_ref())),
        ("subject", maybe(tokens.subject.as_ref())),
        ("client", tokens.client.clone().unwrap_or(Value::Null)),
    ])
}

fn tokens_from(value: &Value) -> Tokens {
    Tokens {
        access_token: text(value, "access_token").to_string(),
        refresh_token: text(value, "refresh_token").to_string(),
        account_id: text(value, "account_id").to_string(),
        expires_at: owned(value, "expires_at"),
        email: owned(value, "email"),
        subject: owned(value, "subject"),
        client: value
            .get("client")
            .filter(|client| **client != Value::Null)
            .cloned(),
    }
}

pub fn config_json(config: &Config) -> Value {
    object(vec![
        ("api_key", string(&config.api_key)),
        ("base_url", string(&config.base_url)),
        ("method", string(&config.method)),
        (
            "auth",
            config.auth.as_ref().map_or(Value::Null, tokens_json),
        ),
    ])
}

pub fn config_from(value: &Value) -> Config {
    let auth = value.get("auth").filter(|auth| auth.as_object().is_some());
    Config {
        api_key: text(value, "api_key").to_string(),
        base_url: text(value, "base_url").to_string(),
        method: text(value, "method").to_string(),
        auth: auth.map(tokens_from),
    }
}

#[cfg(test)]
mod tests {
    use super::{config_from, config_json, message_from, message_json};
    use sdk::turn::Image;
    use sdk::{Block, Config, Message, Role, Tokens};

    fn every_block() -> Vec<Block> {
        let image = Image {
            media_type: "image/png".to_string(),
            data: "AAAA".to_string(),
        };
        vec![
            Block::Text("hi \"there\"\n".to_string()),
            Block::Reminder("remember".to_string()),
            Block::Image(image.clone()),
            Block::ToolUse {
                id: "1".to_string(),
                name: "read".to_string(),
                input: json::parse(r#"{"path":"a.rs","limit":3}"#).unwrap(),
            },
            Block::ToolResult {
                id: "1".to_string(),
                content: "text".to_string(),
                is_error: true,
                images: Some(vec![image]),
            },
            Block::ToolResult {
                id: "2".to_string(),
                content: String::new(),
                is_error: false,
                images: None,
            },
            Block::Thinking {
                text: "hm".to_string(),
                payload: Some("sig".to_string()),
                origin: None,
            },
            Block::Native {
                origin: "responses".to_string(),
                item: json::parse(r#"{"type":"reasoning"}"#).unwrap(),
            },
        ]
    }

    #[test]
    fn every_kind_of_block_survives_saving_and_loading() {
        let message = Message {
            role: Role::Assistant,
            blocks: every_block(),
        };
        let saved = message_json(&message).to_json();
        assert_eq!(message_from(&json::parse(&saved).unwrap()), Ok(message));
    }

    #[test]
    fn an_unknown_block_or_role_is_an_error_instead_of_a_guess() {
        let block = json::parse(r#"{"role":"user","blocks":[{"type":"video"}]}"#).unwrap();
        assert!(message_from(&block).is_err());
        let role = json::parse(r#"{"role":"system","blocks":[]}"#).unwrap();
        assert!(message_from(&role).is_err());
    }

    #[test]
    fn a_provider_config_survives_saving_and_loading() {
        let config = Config {
            api_key: "k".to_string(),
            base_url: String::new(),
            method: "oauth".to_string(),
            auth: Some(Tokens {
                access_token: "a".to_string(),
                refresh_token: "r".to_string(),
                account_id: "id".to_string(),
                expires_at: Some("2027-01-01".to_string()),
                email: None,
                subject: None,
                client: Some(json::parse(r#"{"id":"c"}"#).unwrap()),
            }),
        };
        let saved = config_json(&config).to_json();
        assert_eq!(config_from(&json::parse(&saved).unwrap()), config);
        assert_eq!(config_from(&json::parse("{}").unwrap()), Config::default());
    }
}
