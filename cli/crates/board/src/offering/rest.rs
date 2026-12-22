use super::{Scope, listed};
use crate::board::Board;
use crate::catalog::{Effect, Field, Group, Kind, Tool, may, must};
use crate::people::Person;
use crate::value::{object, string, text};
use json::Value;

const MOST: usize = 10;
const MAIN: [&str; 15] = [
    "create_task",
    "update_task",
    "start_task",
    "send_message",
    "stop_task",
    "move_task",
    "delete_task",
    "get_diff",
    "read_changed_file",
    "decide_plan",
    "answer_agent",
    "open_pull_request",
    "merge_task",
    "send_review",
    "list_accounts",
];
const ARGUMENTS: Kind = Kind::Shape(r#"{"type":"object"}"#);

const PASSED: &[Field] = &[
    must("name", Kind::Text, "The action's name, from find_actions"),
    may("arguments", ARGUMENTS, "What its inputSchema asks for"),
];

pub const FIND: &str = "find_actions";
pub const READ: &str = "read_action";
pub const RUN: &str = "run_action";

const fn passes(name: &'static str, effect: Effect, about: &'static str) -> Tool {
    Tool {
        name,
        group: Group::See,
        effect,
        about,
        fields: PASSED,
    }
}

pub const ALL: [Tool; 3] = [
    Tool {
        name: FIND,
        group: Group::See,
        effect: Effect::Reads,
        about: "Find every other action of this server: squads, people, permissions, activity, rules, inbox, repositories, review threads, subagents and background commands. With no words it lists their names.",
        fields: &[may(
            "words",
            Kind::Text,
            "What the action is about, in English",
        )],
    },
    passes(
        READ,
        Effect::Reads,
        "Run an action found with find_actions that only reads.",
    ),
    passes(
        RUN,
        Effect::Destroys,
        "Run an action found with find_actions that changes something.",
    ),
];

pub fn main(tool: &Tool) -> bool {
    MAIN.contains(&tool.name)
}

fn score(tool: &Tool, words: &[String]) -> usize {
    let name = tool.name.replace('_', " ");
    let about = tool.about.to_lowercase();
    let each = |word: &String| {
        let stem = word.trim_end_matches('s');
        usize::from(name.contains(stem)) * 3 + usize::from(about.contains(stem))
    };
    words.iter().map(each).sum()
}

impl Board {
    pub(super) fn found(&self, person: &Person, scope: &Scope, given: &Value) -> Value {
        let offered = self.routed_tools(person, scope).filter(|tool| !main(tool));
        let words = text(given, "words").to_lowercase();
        let words: Vec<String> = words
            .split_whitespace()
            .filter(|word| word.len() > 2)
            .map(str::to_string)
            .collect();
        let shown: Vec<Value> = match words.is_empty() {
            true => offered
                .map(|tool| {
                    object(vec![
                        ("name", string(tool.name)),
                        ("description", string(tool.about)),
                    ])
                })
                .collect(),
            false => {
                let scored = offered.map(|tool| (score(tool, &words), tool));
                let mut fit: Vec<_> = scored.filter(|(score, _)| *score > 0).collect();
                fit.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
                fit.into_iter()
                    .take(MOST)
                    .map(|(_, tool)| listed(tool))
                    .collect()
            }
        };
        object(vec![("actions", Value::Array(shown))])
    }
}
