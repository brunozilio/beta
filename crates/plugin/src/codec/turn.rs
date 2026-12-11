use super::Wire;
use super::fields::{Fields, field, get, text};
use json::Value;
use sdk::{Block, Cache, Image, Intent, Message, Role, ToolSpec, Turn};

impl Wire for Image {
    fn put(&self) -> Value {
        Fields::new()
            .with("media_type", &self.media_type)
            .with("data", &self.data)
            .done()
    }

    fn take(value: &Value) -> Result<Self, String> {
        Ok(Image {
            media_type: get(value, "media_type")?,
            data: get(value, "data")?,
        })
    }
}

fn kind(name: &str) -> Fields {
    Fields::new().value("type", Value::String(name.to_string()))
}

impl Wire for Block {
    fn put(&self) -> Value {
        match self {
            Block::Text(said) => kind("text").with("text", said),
            Block::Reminder(said) => kind("reminder").with("text", said),
            Block::Image(image) => kind("image").with("image", image),
            Block::ToolUse { id, name, input } => kind("tool_use")
                .with("id", id)
                .with("name", name)
                .with("input", input),
            Block::ToolResult {
                id,
                content,
                is_error,
                images,
            } => kind("tool_result")
                .with("id", id)
                .with("content", content)
                .with("is_error", is_error)
                .with("images", images),
            Block::Thinking {
                text,
                payload,
                origin,
            } => kind("thinking")
                .with("text", text)
                .with("payload", payload)
                .with("origin", origin),
            Block::Native { origin, item } => {
                kind("native").with("origin", origin).with("item", item)
            }
        }
        .done()
    }

    fn take(value: &Value) -> Result<Self, String> {
        Ok(match text(field(value, "type"))? {
            "text" => Block::Text(get(value, "text")?),
            "reminder" => Block::Reminder(get(value, "text")?),
            "image" => Block::Image(get(value, "image")?),
            "tool_use" => Block::ToolUse {
                id: get(value, "id")?,
                name: get(value, "name")?,
                input: get(value, "input")?,
            },
            "tool_result" => Block::ToolResult {
                id: get(value, "id")?,
                content: get(value, "content")?,
                is_error: get(value, "is_error")?,
                images: get(value, "images")?,
            },
            "thinking" => Block::Thinking {
                text: get(value, "text")?,
                payload: get(value, "payload")?,
                origin: get(value, "origin")?,
            },
            "native" => Block::Native {
                origin: get(value, "origin")?,
                item: get(value, "item")?,
            },
            other => return Err(format!("unknown block type {other}")),
        })
    }
}

impl Wire for Role {
    fn put(&self) -> Value {
        let name = match self {
            Role::User => "user",
            Role::Assistant => "assistant",
        };
        Value::String(name.to_string())
    }

    fn take(value: &Value) -> Result<Self, String> {
        match text(value)? {
            "user" => Ok(Role::User),
            "assistant" => Ok(Role::Assistant),
            other => Err(format!("unknown role {other}")),
        }
    }
}

impl Wire for Message {
    fn put(&self) -> Value {
        Fields::new()
            .with("role", &self.role)
            .with("blocks", &self.blocks)
            .done()
    }

    fn take(value: &Value) -> Result<Self, String> {
        Ok(Message {
            role: get(value, "role")?,
            blocks: get(value, "blocks")?,
        })
    }
}

impl Wire for ToolSpec {
    fn put(&self) -> Value {
        Fields::new()
            .with("name", &self.name)
            .with("description", &self.description)
            .with("schema", &self.schema)
            .done()
    }

    fn take(value: &Value) -> Result<Self, String> {
        Ok(ToolSpec {
            name: get(value, "name")?,
            description: get(value, "description")?,
            schema: get(value, "schema")?,
        })
    }
}

impl Wire for Cache {
    fn put(&self) -> Value {
        let name = match self {
            Cache::Long => "long",
            Cache::Short => "short",
            Cache::None => "none",
        };
        Value::String(name.to_string())
    }

    fn take(value: &Value) -> Result<Self, String> {
        match text(value)? {
            "long" => Ok(Cache::Long),
            "short" => Ok(Cache::Short),
            "none" => Ok(Cache::None),
            other => Err(format!("unknown cache {other}")),
        }
    }
}

impl Wire for Intent {
    fn put(&self) -> Value {
        Fields::new()
            .with("cache", &self.cache)
            .with("key", &self.key)
            .done()
    }

    fn take(value: &Value) -> Result<Self, String> {
        Ok(Intent {
            cache: get(value, "cache")?,
            key: get(value, "key")?,
        })
    }
}

impl Wire for Turn {
    fn put(&self) -> Value {
        Fields::new()
            .with("model", &self.model)
            .with("system", &self.system)
            .with("messages", &self.messages)
            .with("tools", &self.tools)
            .with("effort", &self.effort)
            .with("max_tokens", &self.max_tokens)
            .with("intent", &self.intent)
            .with("conversation", &self.conversation)
            .done()
    }

    fn take(value: &Value) -> Result<Self, String> {
        Ok(Turn {
            model: get(value, "model")?,
            system: get(value, "system")?,
            messages: get(value, "messages")?,
            tools: get(value, "tools")?,
            effort: get(value, "effort")?,
            max_tokens: get(value, "max_tokens")?,
            intent: get(value, "intent")?,
            conversation: get(value, "conversation")?,
        })
    }
}
