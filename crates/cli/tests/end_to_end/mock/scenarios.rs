use sdk::{Block, Role, Turn};

pub enum Part {
    Think(&'static str),
    Say(&'static str),
    Call(&'static str, &'static str),
}

type Reply = &'static [Part];

pub struct Scenario {
    pub name: &'static str,
    replies: &'static [Reply],
}

pub const SCENARIOS: [Scenario; 8] = [
    Scenario {
        name: "edit",
        replies: &[
            &[
                Part::Think("The person wants to see an edit. I will create a small file first."),
                Part::Say("I will create a notes file, read it back and then change one line."),
                Part::Call(
                    "write_file",
                    r##"{"path":"beta-demo/notes.md","content":"# Notes\n\n- first line\n- second line\n"}"##,
                ),
            ],
            &[Part::Call("read_file", r#"{"path":"beta-demo/notes.md"}"#)],
            &[Part::Call(
                "edit_file",
                r#"{"path":"beta-demo/notes.md","old":"- first line","new":"- first line, edited by the agent"}"#,
            )],
            &[Part::Say(
                "Done: the file was created, read and edited. Every step went through the permission mode and the guardrails.",
            )],
        ],
    },
    Scenario {
        name: "tasks",
        replies: &[
            &[Part::Call(
                "todo_write",
                r#"{"todos":[{"content":"List the workspace","status":"in_progress"},{"content":"Search for TODO notes","status":"pending"},{"content":"Report","status":"pending"}]}"#,
            )],
            &[Part::Call("list_files", r#"{"folder":"."}"#)],
            &[Part::Call(
                "todo_write",
                r#"{"todos":[{"content":"List the workspace","status":"completed"},{"content":"Search for TODO notes","status":"in_progress"},{"content":"Report","status":"pending"}]}"#,
            )],
            &[Part::Call("grep", r#"{"pattern":"TODO"}"#)],
            &[Part::Call(
                "todo_write",
                r#"{"todos":[{"content":"List the workspace","status":"completed"},{"content":"Search for TODO notes","status":"completed"},{"content":"Report","status":"completed"}]}"#,
            )],
            &[Part::Say(
                "All three tasks are done: I listed the workspace and searched it for TODO notes.",
            )],
        ],
    },
    Scenario {
        name: "agents",
        replies: &[
            &[
                Part::Say("I will ask the explore agent to look around while I wait."),
                Part::Call(
                    "agent",
                    r#"{"agent":"explore","label":"Survey the workspace","prompt":"List the top level of the workspace and say what kind of project it is."}"#,
                ),
            ],
            &[Part::Say(
                "The explore agent reported back; its findings are above.",
            )],
        ],
    },
    Scenario {
        name: "question",
        replies: &[
            &[Part::Call(
                "ask_user",
                r#"{"questions":[{"header":"Part","question":"Which part should I explain first?","choices":[{"label":"Tools","description":"What the agent can do"},{"label":"Modes","description":"When it has to ask"},{"label":"Guardrails","description":"What it may never do"}]},{"header":"Depth","question":"How deep should I go?","choices":[{"label":"Overview","description":"A few lines"},{"label":"Details","description":"With the files to read"}]}]}"#,
            )],
            &[Part::Say(
                "Thanks. In a real session the model would continue from your choice.",
            )],
        ],
    },
    Scenario {
        name: "guardrails",
        replies: &[
            &[
                Part::Say("I will try a few things the guardrails should stop."),
                Part::Call("read_file", r#"{"path":"/etc/hosts"}"#),
            ],
            &[Part::Call("read_file", r#"{"path":".env"}"#)],
            &[Part::Call("bash", r#"{"command":"exit 3"}"#)],
            &[Part::Call("bash", r#"{"command":"exit 3"}"#)],
            &[Part::Say(
                "Four calls, four stops: outside the workspace, a credentials file, a failing command, and the same failing command again.",
            )],
        ],
    },
    Scenario {
        name: "background",
        replies: &[
            &[
                Part::Say("I will start a server, the way an agent checks a change."),
                Part::Call("bash", r#"{"command":"npm start"}"#),
            ],
            &[Part::Call("bash_background", r#"{"command":"npm start"}"#)],
            &[Part::Call("bash_output", r#"{"id":"bg_1"}"#)],
            &[Part::Call("bash_kill", r#"{"id":"bg_1"}"#)],
            &[Part::Say(
                "The server ran in the background, its output was read and it was stopped.",
            )],
        ],
    },
    Scenario {
        name: "trim",
        replies: &[
            &[Part::Call("read_file", r#"{"path":"big.txt"}"#)],
            &[
                Part::Say("I read it; now I trim that output from my context."),
                Part::Call(
                    "write_file",
                    r#"{"path":"/home/sessions/{session}.context.json","content":"{\"messages\":[{\"role\":\"user\",\"blocks\":[{\"type\":\"text\",\"text\":\"Summary: big.txt counts from 1 to 20000.\"}]}]}"}"#,
                ),
            ],
        ],
    },
    Scenario {
        name: "serve",
        replies: &[
            &[Part::Call("bash_background", r#"{"command":"npm start"}"#)],
            &[Part::Say("The server is running in the background.")],
        ],
    },
];

const HELPER: [Reply; 2] = [
    &[Part::Call("list_files", r#"{"folder":"."}"#)],
    &[Part::Say(
        "The top level was listed. This is the mock model, so the summary stops here.",
    )],
];

const CHAT: &str = "This is the mock model: it runs the real loop, tools, modes and guardrails, but the words are scripted. \
Try /demo edit, /demo tasks, /demo agents, /demo question, /demo guardrails, /demo background or /demo serve, or connect a real provider with /connect.";

fn said(turn: &Turn) -> (String, usize) {
    let mut prompt = String::new();
    let mut step = 0;
    for message in turn
        .messages
        .iter()
        .filter(|message| message.role == Role::User)
    {
        match message.blocks.first() {
            Some(Block::Text(text)) => {
                prompt = text.to_lowercase();
                step = 0;
            }
            Some(Block::ToolResult { .. }) => step += 1,
            _ => {}
        }
    }
    (prompt, step)
}

pub fn reply(turn: &Turn) -> Reply {
    const DONE: Reply = &[Part::Say("Done.")];
    const TALK: Reply = &[Part::Say(CHAT)];
    const ASIDE: Reply = &[Part::Say(
        "A side answer from the mock model: a real model would answer here from the conversation so far, without tools and without adding to it.",
    )];
    const SUMMARY: Reply = &[Part::Say(
        "<summary>The mock model would summarize the conversation here.</summary>",
    )];
    let texts = builtin::prompts::standard();
    let last = turn
        .messages
        .last()
        .map_or(&[][..], |message| &message.blocks[..]);
    let summarizing = |block: &Block| matches!(block, Block::Reminder(text) if text.starts_with(texts.summarizer));
    if last.iter().any(summarizing) {
        return SUMMARY;
    }
    let aside = Block::Reminder(texts.aside.to_string());
    if turn.tools.is_empty() || last.contains(&aside) {
        return ASIDE;
    }
    let (prompt, step) = said(turn);
    if !turn.tools.iter().any(|tool| tool.name == "agent") {
        return HELPER.get(step).copied().unwrap_or(DONE);
    }
    let word = |name: &str| {
        prompt
            .split(|letter: char| !letter.is_alphanumeric())
            .any(|word| word == name)
    };
    match SCENARIOS.iter().find(|scenario| word(scenario.name)) {
        Some(scenario) => scenario.replies.get(step).copied().unwrap_or(DONE),
        None if step == 0 => TALK,
        None => DONE,
    }
}

#[cfg(test)]
mod tests {
    use super::SCENARIOS;

    #[test]
    fn every_scripted_call_is_valid_for_the_tool_it_names() {
        let tools = builtin::tools::all();
        let known = |name: &str| tools.iter().find(|tool| tool.name() == name);
        for scenario in &SCENARIOS {
            for part in scenario.replies.iter().flat_map(|reply| reply.iter()) {
                let super::Part::Call(name, input) = part else {
                    continue;
                };
                let input = json::parse(input).unwrap();
                match known(name) {
                    Some(tool) => tool.schema().validate(&input).unwrap(),
                    None => assert_eq!(*name, "agent"),
                }
            }
        }
    }
}
