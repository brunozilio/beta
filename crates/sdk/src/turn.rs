use json::Value;

#[derive(Debug, Clone, PartialEq)]
pub struct Image {
    pub media_type: String,
    pub data: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Block {
    Text(String),
    Reminder(String),
    Image(Image),
    ToolUse {
        id: String,
        name: String,
        input: Value,
    },
    ToolResult {
        id: String,
        content: String,
        is_error: bool,
        images: Option<Vec<Image>>,
    },
    Thinking {
        text: String,
        payload: Option<String>,
        origin: Option<String>,
    },
    Native {
        origin: String,
        item: Value,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    User,
    Assistant,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Message {
    pub role: Role,
    pub blocks: Vec<Block>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ToolSpec {
    pub name: String,
    pub description: String,
    pub schema: Value,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cache {
    Long,
    Short,
    None,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Intent {
    pub cache: Option<Cache>,
    pub key: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Turn {
    pub model: String,
    pub system: String,
    pub messages: Vec<Message>,
    pub tools: Vec<ToolSpec>,
    pub effort: String,
    pub max_tokens: u64,
    pub intent: Option<Intent>,
    pub conversation: String,
}

impl Turn {
    pub fn cache(&self) -> Cache {
        self.intent
            .as_ref()
            .and_then(|intent| intent.cache)
            .unwrap_or(Cache::Short)
    }
}
