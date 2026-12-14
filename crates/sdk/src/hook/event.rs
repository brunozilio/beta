use super::Update;
use crate::event::StopReason;
use crate::extend::{Attempt, Past, Reading};
use crate::spend::Call;
use crate::turn::Message;
use json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stream {
    Text,
    Thinking,
    ToolInput,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ending<'a> {
    Answered(&'a str),
    Cancelled,
    Failed(&'a str),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Room {
    pub used: u64,
    pub window: u64,
    pub compact_at: Option<u64>,
}

#[derive(Clone, Copy)]
pub enum Event<'a> {
    SessionStart {
        resumed: bool,
    },
    SessionEnd,
    SystemPrompt {
        system: &'a str,
        agents: &'a [(&'a str, &'a str)],
        skills: &'a [(&'a str, &'a str)],
    },
    UserPromptSubmit {
        text: &'a str,
        message: &'a Message,
        room: Room,
    },
    SubagentStart {
        agent: &'a str,
        thread: &'a str,
        prompt: &'a str,
        fork: bool,
        args: &'a Value,
        root: &'a str,
        messages: &'a [Message],
    },
    SubagentStop {
        agent: &'a str,
        thread: &'a str,
        ok: bool,
        stopped: bool,
        kept: bool,
        report: &'a str,
        messages: &'a [Message],
    },
    PreModelCall {
        calls: usize,
    },
    ModelRequest {
        system: &'a str,
        messages: &'a [Message],
    },
    ModelStream {
        kind: Stream,
        text: &'a str,
        last: bool,
    },
    PostModelCall {
        label: &'a str,
        model: &'a str,
        reply: &'a Message,
        stop: StopReason,
        call: &'a Call,
    },
    PreToolBatch {
        calls: &'a [Attempt<'a>],
    },
    PreToolUse {
        attempt: &'a Attempt<'a>,
        past: &'a [Past],
    },
    PostToolUse {
        past: &'a Past,
        text: &'a str,
    },
    StepEnd {
        reading: &'a Reading,
    },
    Stop {
        answer: &'a str,
    },
    TurnEnd {
        outcome: Ending<'a>,
        began_ms: i64,
        asked: u64,
        first_edit_ms: Option<i64>,
        calls: &'a [Call],
    },
    ContextFull {
        used: u64,
        window: u64,
    },
    Compact {
        focus: &'a str,
        window: u64,
    },
    ConversationRewritten {
        messages: &'a [Message],
        by: &'a str,
    },
    MessagesAppended {
        messages: &'a [Message],
    },
    Idle,
    SettingsSaved {
        config: &'a Value,
        changed: bool,
    },
    FolderAdded {
        folder: &'a str,
    },
    Custom {
        name: &'a str,
        input: &'a Value,
    },
}

impl Event<'_> {
    pub fn name(&self) -> &str {
        match self {
            Event::SessionStart { .. } => "SessionStart",
            Event::SessionEnd => "SessionEnd",
            Event::SystemPrompt { .. } => "SystemPrompt",
            Event::UserPromptSubmit { .. } => "UserPromptSubmit",
            Event::SubagentStart { .. } => "SubagentStart",
            Event::SubagentStop { .. } => "SubagentStop",
            Event::PreModelCall { .. } => "PreModelCall",
            Event::ModelRequest { .. } => "ModelRequest",
            Event::ModelStream { .. } => "ModelStream",
            Event::PostModelCall { .. } => "PostModelCall",
            Event::PreToolBatch { .. } => "PreToolBatch",
            Event::PreToolUse { .. } => "PreToolUse",
            Event::PostToolUse { .. } => "PostToolUse",
            Event::StepEnd { .. } => "StepEnd",
            Event::Stop { .. } => "Stop",
            Event::TurnEnd { .. } => "TurnEnd",
            Event::ContextFull { .. } => "ContextFull",
            Event::Compact { .. } => "Compact",
            Event::ConversationRewritten { .. } => "ConversationRewritten",
            Event::MessagesAppended { .. } => "MessagesAppended",
            Event::Idle => "Idle",
            Event::SettingsSaved { .. } => "SettingsSaved",
            Event::FolderAdded { .. } => "FolderAdded",
            Event::Custom { name, .. } => name,
        }
    }

    pub fn tool(&self) -> Option<&str> {
        match self {
            Event::PreToolUse { attempt, .. } => Some(attempt.tool),
            Event::PostToolUse { past, .. } => Some(&past.tool),
            _ => None,
        }
    }

    pub fn guards(&self) -> bool {
        matches!(
            self,
            Event::PreToolUse { .. } | Event::UserPromptSubmit { .. }
        )
    }

    pub fn updated<'u>(&self, update: &'u Update) -> Option<Event<'u>>
    where
        Self: 'u,
    {
        let event = match (*self, update) {
            (Event::SystemPrompt { agents, skills, .. }, Update::System(system)) => {
                Event::SystemPrompt {
                    system,
                    agents,
                    skills,
                }
            }
            (Event::UserPromptSubmit { message, room, .. }, Update::Prompt(text)) => {
                Event::UserPromptSubmit {
                    text,
                    message,
                    room,
                }
            }
            (Event::SubagentStart { .. } | Event::SubagentStop { .. }, _) => {
                return self.agent_updated(update);
            }
            (Event::PostToolUse { past, .. }, Update::Text(text)) => {
                Event::PostToolUse { past, text }
            }
            (
                Event::ModelRequest { system, messages },
                Update::Request {
                    system: new_system,
                    messages: new_messages,
                },
            ) => Event::ModelRequest {
                system: new_system.as_deref().unwrap_or(system),
                messages: new_messages.as_deref().unwrap_or(messages),
            },
            (Event::ModelStream { kind, last, .. }, Update::Text(text) | Update::Shown(text)) => {
                Event::ModelStream { kind, text, last }
            }
            _ => return None,
        };
        Some(event)
    }

    fn agent_updated<'u>(&self, update: &'u Update) -> Option<Event<'u>>
    where
        Self: 'u,
    {
        match (*self, update) {
            (
                Event::SubagentStart {
                    agent,
                    thread,
                    prompt,
                    fork,
                    args,
                    root,
                    messages,
                },
                update,
            ) => {
                let (prompt, root) = match update {
                    Update::Prompt(prompt) => (prompt.as_str(), root),
                    Update::Root(root) => (prompt, root.as_str()),
                    _ => return None,
                };
                Some(Event::SubagentStart {
                    agent,
                    thread,
                    prompt,
                    fork,
                    args,
                    root,
                    messages,
                })
            }
            (
                Event::SubagentStop {
                    agent,
                    thread,
                    ok,
                    stopped,
                    kept,
                    messages,
                    ..
                },
                Update::Report(report),
            ) => Some(Event::SubagentStop {
                agent,
                thread,
                ok,
                stopped,
                kept,
                report,
                messages,
            }),
            _ => None,
        }
    }
}
