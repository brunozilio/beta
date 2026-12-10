use crate::ask::{Link, ask};
use json::Value;
use sdk::front::Request;
use sdk::{
    Answer, Attempt, Block, Cache, Config, Decision, Intent, Message, Output, Past, Refusal, Role,
    Show, StopReason, Tool, ToolCtx, ToolSpec, Turn,
};
use std::cell::RefCell;

const LONGEST_RESULT: usize = 60_000;
const CANCELLED: &str = "the person cancelled before this call ran";
const DECLINED: &str = "the person declined this call; ask what to do instead";
const OUT_OF_ROOM: &str = "The answer hit the output limit and was cut.";

pub trait Control {
    fn judge(&mut self, attempt: &Attempt) -> Decision;

    fn always(&mut self, tool: &str);

    fn after(&mut self, past: Past, text: &str) -> Option<String>;

    fn stopping(&mut self, text: &str) -> Option<String>;

    fn calling(&mut self, _messages: &[Message]) {}
}

pub struct Job<'a> {
    pub link: Link<'a>,
    pub model: &'a str,
    pub system: &'a str,
    pub effort: &'a str,
    pub max_tokens: u64,
    pub conversation: &'a str,
    pub cache: Cache,
    pub tools: &'a [&'a dyn Tool],
    pub ctx: &'a ToolCtx<'a>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Outcome {
    pub text: String,
    pub input: u64,
    pub output: u64,
    pub cancelled: bool,
}

struct Call {
    id: String,
    name: String,
    input: Value,
}

pub fn run(
    job: &Job,
    config: &RefCell<Config>,
    messages: &mut Vec<Message>,
    control: &mut dyn Control,
) -> Result<Outcome, Refusal> {
    let front = job.ctx.front;
    let mut outcome = Outcome::default();
    loop {
        if front.cancelled() {
            outcome.cancelled = true;
            return Ok(outcome);
        }
        let reply = ask(&job.link, config, &job.turn(messages), front)?;
        outcome.input = reply.input;
        outcome.output += reply.output;
        front.show(&Show::Usage {
            input: reply.input,
            output: reply.output,
        });
        if reply.stop == StopReason::MaxTokens {
            front.show(&Show::Note(OUT_OF_ROOM));
        }
        let calls = calls_of(&reply.blocks);
        let said = text_of(&reply.blocks);
        if !reply.blocks.is_empty() {
            messages.push(message(Role::Assistant, reply.blocks));
        }
        if !calls.is_empty() {
            control.calling(messages);
            let results = calls.iter().map(|call| job.result(call, control));
            messages.push(message(Role::User, results.collect()));
            continue;
        }
        if front.cancelled() {
            continue;
        }
        match control.stopping(&said) {
            Some(feedback) => messages.push(message(Role::User, vec![Block::Reminder(feedback)])),
            None => {
                outcome.text = said;
                return Ok(outcome);
            }
        }
    }
}

fn message(role: Role, blocks: Vec<Block>) -> Message {
    Message { role, blocks }
}

fn calls_of(blocks: &[Block]) -> Vec<Call> {
    let call = |block: &Block| match block {
        Block::ToolUse { id, name, input } => Some(Call {
            id: id.clone(),
            name: name.clone(),
            input: input.clone(),
        }),
        _ => None,
    };
    blocks.iter().filter_map(call).collect()
}

fn text_of(blocks: &[Block]) -> String {
    let mut said = Vec::new();
    for block in blocks {
        if let Block::Text(text) = block {
            said.push(text.as_str());
        }
    }
    said.join("\n")
}

fn capped(text: String) -> String {
    if text.len() <= LONGEST_RESULT {
        return text;
    }
    let mut end = LONGEST_RESULT;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    let left = text.len() - end;
    format!(
        "{}\n... {left} more bytes were cut; ask for a smaller piece",
        &text[..end]
    )
}

impl Job<'_> {
    fn turn(&self, messages: &[Message]) -> Turn {
        let spec = |tool: &&dyn Tool| ToolSpec {
            name: tool.name().to_string(),
            description: tool.description().to_string(),
            schema: tool.schema().to_json(),
        };
        Turn {
            model: self.model.to_string(),
            system: self.system.to_string(),
            messages: messages.to_vec(),
            tools: self.tools.iter().map(spec).collect(),
            effort: self.effort.to_string(),
            max_tokens: self.max_tokens,
            intent: Some(Intent {
                cache: Some(self.cache),
                key: (!self.conversation.is_empty()).then(|| self.conversation.to_string()),
            }),
            conversation: self.conversation.to_string(),
        }
    }

    fn result(&self, call: &Call, control: &mut dyn Control) -> Block {
        let (content, is_error, images) = match self.attempt(call, control) {
            Ok(output) => (output.text, false, output.images),
            Err(text) => (text, true, Vec::new()),
        };
        Block::ToolResult {
            id: call.id.clone(),
            content: capped(content),
            is_error,
            images: (!images.is_empty()).then_some(images),
        }
    }

    fn attempt(&self, call: &Call, control: &mut dyn Control) -> Result<Output, String> {
        let front = self.ctx.front;
        if front.cancelled() {
            return Err(CANCELLED.to_string());
        }
        let name = call.name.as_str();
        let tool = self.tool(name)?;
        let valid = tool.schema().validate(&call.input);
        valid.map_err(|error| format!("the arguments of {name} are invalid: {error}"))?;
        let files = self.ctx.files;
        let root = files.real(self.ctx.root);
        let real = |path: &String| match path.starts_with(['/', '~']) {
            true => files.real(path),
            false => files.real(&format!("{root}/{path}")),
        };
        let paths: Vec<String> = tool.paths(&call.input).iter().map(real).collect();
        let preview = tool.preview(self.ctx, &call.input);
        let read_only = tool.read_only_for(&call.input);
        let attempt = Attempt {
            tool: name,
            args: &call.input,
            read_only,
            edits: tool.edits() && !paths.is_empty(),
            paths: &paths,
            root: &root,
        };
        let preview = preview.as_deref();
        front.show(&Show::Call {
            name,
            args: &call.input,
            preview,
        });
        let outcome = self
            .permit(&attempt, preview, control)
            .and_then(|()| tool.run_output(self.ctx, &call.input));
        let (ok, text) = match &outcome {
            Ok(output) => (true, output.text.as_str()),
            Err(text) => (false, text.as_str()),
        };
        front.show(&Show::Result {
            name,
            ok,
            text,
            preview,
        });
        let past = Past {
            tool: name.to_string(),
            args: call.input.to_json(),
            ok,
        };
        let Some(extra) = control.after(past, text) else {
            return outcome;
        };
        let joined = format!("{text}\n\n{extra}");
        match outcome {
            Ok(output) => Ok(Output {
                text: joined,
                images: output.images,
            }),
            Err(_) => Err(joined),
        }
    }

    fn tool(&self, name: &str) -> Result<&dyn Tool, String> {
        let found = self.tools.iter().find(|tool| tool.name() == name);
        found.copied().ok_or_else(|| {
            let known: Vec<&str> = self.tools.iter().map(|tool| tool.name()).collect();
            format!(
                "there is no tool named {name}; use one of: {}",
                known.join(", ")
            )
        })
    }

    fn permit(
        &self,
        attempt: &Attempt,
        preview: Option<&str>,
        control: &mut dyn Control,
    ) -> Result<(), String> {
        match control.judge(attempt) {
            Decision::Allow => Ok(()),
            Decision::Deny(reason) => Err(reason),
            Decision::Ask => {
                let request = Request {
                    tool: attempt.tool,
                    args: attempt.args,
                    preview,
                };
                match self.ctx.front.approve(&request) {
                    Answer::Yes => Ok(()),
                    Answer::Always => {
                        control.always(attempt.tool);
                        Ok(())
                    }
                    Answer::No => Err(DECLINED.to_string()),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Control, Job, Outcome, run};
    use crate::ask::Link;
    use json::Value;
    use json::schema::{Schema, required};
    use sdk::{Answer, Attempt, Block, Cache, Config, Decision, Message, Past, Tool, ToolCtx};
    use std::cell::RefCell;
    use testkit::{Bench, Lines, Memory, Screen, said};

    struct Shout;

    impl Tool for Shout {
        fn name(&self) -> &'static str {
            "shout"
        }

        fn description(&self) -> &'static str {
            "Repeats a word in capitals"
        }

        fn schema(&self) -> Schema {
            Schema::Object(vec![required("word", Schema::String, "The word")])
        }

        fn read_only(&self) -> bool {
            true
        }

        fn run(&self, _ctx: &ToolCtx, args: &Value) -> Result<String, String> {
            let word = sdk::tool::text(args, "word")?;
            if word == "boom" {
                return Err("boom is not a word to shout".to_string());
            }
            Ok(word.to_uppercase())
        }
    }

    #[derive(Default)]
    struct Rules {
        decision: Option<Decision>,
        always: Vec<String>,
        past: Vec<Past>,
        keep_going: Vec<String>,
    }

    impl Control for Rules {
        fn judge(&mut self, attempt: &Attempt) -> Decision {
            if self.always.iter().any(|tool| tool == attempt.tool) {
                return Decision::Allow;
            }
            self.decision.clone().unwrap_or(Decision::Allow)
        }

        fn always(&mut self, tool: &str) {
            self.always.push(tool.to_string());
        }

        fn after(&mut self, past: Past, _text: &str) -> Option<String> {
            self.past.push(past);
            None
        }

        fn stopping(&mut self, _text: &str) -> Option<String> {
            self.keep_going.pop()
        }
    }

    const CALL: &str = "{\"call\":\"shout\",\"input\":{\"word\":\"hi\"}}\n{\"done\":true}\n";
    const DONE: &str = "{\"text\":\"done\"}\n{\"output\":5}\n{\"done\":true}\n";

    fn job<'a>(
        ctx: &'a sdk::Ctx<'a>,
        tool_ctx: &'a ToolCtx<'a>,
        conversation: &'a str,
        cache: Cache,
    ) -> Job<'a> {
        Job {
            link: Link {
                provider: &Lines,
                ctx,
                model: None,
            },
            model: "model-1",
            system: "Help.",
            effort: "medium",
            max_tokens: 1000,
            conversation,
            cache,
            tools: &[&Shout],
            ctx: tool_ctx,
        }
    }

    fn ran(bench: &Bench, screen: &Screen, rules: &mut Rules) -> (Outcome, Vec<Message>) {
        let ctx = bench.ctx();
        let disk = Memory::default();
        let tool_ctx = ToolCtx {
            root: "/work",
            files: &disk,
            shell: &disk,
            front: screen,
            http: bench,
            clock: bench,
            random: bench,
        };
        let job = job(&ctx, &tool_ctx, "c1", Cache::Long);
        let mut messages = vec![said("hello")];
        let outcome = run(&job, &RefCell::new(Config::default()), &mut messages, rules).unwrap();
        (outcome, messages)
    }

    fn result_of(messages: &[Message], at: usize) -> (String, bool) {
        match &messages[at].blocks[0] {
            Block::ToolResult {
                content, is_error, ..
            } => (content.clone(), *is_error),
            other => panic!("expected a tool result, found {other:?}"),
        }
    }

    #[test]
    fn every_turn_names_its_cache_lifetime_and_its_conversation_as_the_cache_key() {
        let bench = Bench::default();
        let ctx = bench.ctx();
        let disk = Memory::default();
        let tool_ctx = ToolCtx {
            root: "/work",
            files: &disk,
            shell: &disk,
            front: &Screen::default(),
            http: &bench,
            clock: &bench,
            random: &bench,
        };
        let turn = job(&ctx, &tool_ctx, "c1", Cache::Short).turn(&[]);
        assert_eq!(turn.cache(), Cache::Short);
        let key = turn.intent.and_then(|intent| intent.key);
        assert_eq!(key.as_deref(), Some("c1"));
    }

    #[test]
    fn a_turn_without_a_conversation_names_no_cache_key() {
        let bench = Bench::default();
        let ctx = bench.ctx();
        let disk = Memory::default();
        let tool_ctx = ToolCtx {
            root: "/work",
            files: &disk,
            shell: &disk,
            front: &Screen::default(),
            http: &bench,
            clock: &bench,
            random: &bench,
        };
        let turn = job(&ctx, &tool_ctx, "", Cache::None).turn(&[]);
        assert_eq!(turn.cache(), Cache::None);
        assert!(turn.intent.and_then(|intent| intent.key).is_none());
    }

    #[test]
    fn a_tool_call_runs_and_its_result_goes_back_to_the_model() {
        let bench = Bench::default();
        bench.answer(200, &[CALL]);
        bench.answer(200, &[DONE]);
        let screen = Screen::default();
        let mut rules = Rules::default();
        let (outcome, messages) = ran(&bench, &screen, &mut rules);
        assert_eq!(outcome.text, "done");
        assert_eq!(outcome.output, 5);
        assert_eq!(messages.len(), 4);
        assert_eq!(result_of(&messages, 2), ("HI".to_string(), false));
        assert_eq!(rules.past.len(), 1);
        assert_eq!(screen.results(), vec!["shout:true:HI"]);
        assert!(bench.requests()[0].contains("shout"));
    }

    #[test]
    fn a_denied_call_tells_the_model_why_and_does_not_run() {
        let bench = Bench::default();
        bench.answer(200, &[CALL]);
        bench.answer(200, &[DONE]);
        let mut rules = Rules {
            decision: Some(Decision::Deny("plan first".to_string())),
            ..Rules::default()
        };
        let (_, messages) = ran(&bench, &Screen::default(), &mut rules);
        assert_eq!(result_of(&messages, 2), ("plan first".to_string(), true));
        assert!(!rules.past[0].ok);
    }

    #[test]
    fn asking_respects_no_and_remembers_always() {
        let bench = Bench::default();
        bench.answer(200, &[CALL]);
        bench.answer(200, &[CALL]);
        bench.answer(200, &[CALL]);
        bench.answer(200, &[DONE]);
        let screen = Screen::default();
        screen.answer(Answer::No);
        screen.answer(Answer::Always);
        let mut rules = Rules {
            decision: Some(Decision::Ask),
            ..Rules::default()
        };
        let (_, messages) = ran(&bench, &screen, &mut rules);
        assert!(result_of(&messages, 2).1);
        assert_eq!(result_of(&messages, 4), ("HI".to_string(), false));
        assert_eq!(result_of(&messages, 6), ("HI".to_string(), false));
        assert_eq!(rules.always, vec!["shout"]);
    }

    #[test]
    fn unknown_tools_and_bad_arguments_come_back_as_errors_the_model_can_fix() {
        let bench = Bench::default();
        bench.answer(200, &["{\"call\":\"sing\"}\n{\"done\":true}\n"]);
        bench.answer(
            200,
            &["{\"call\":\"shout\",\"input\":{\"word\":3}}\n{\"done\":true}\n"],
        );
        bench.answer(
            200,
            &["{\"call\":\"shout\",\"input\":{\"word\":\"boom\"}}\n{\"done\":true}\n"],
        );
        bench.answer(200, &[DONE]);
        let (_, messages) = ran(&bench, &Screen::default(), &mut Rules::default());
        let unknown = result_of(&messages, 2);
        assert!(unknown.1 && unknown.0.contains("use one of: shout"));
        let invalid = result_of(&messages, 4);
        assert!(invalid.1 && invalid.0.contains("arguments of shout are invalid"));
        assert_eq!(
            result_of(&messages, 6),
            ("boom is not a word to shout".to_string(), true)
        );
    }

    #[test]
    fn a_stop_check_can_send_the_model_back_to_work() {
        let bench = Bench::default();
        bench.answer(200, &[DONE]);
        bench.answer(200, &[DONE]);
        let mut rules = Rules {
            keep_going: vec!["run the tests first".to_string()],
            ..Rules::default()
        };
        let (_, messages) = ran(&bench, &Screen::default(), &mut rules);
        assert_eq!(messages.len(), 4);
        assert_eq!(
            messages[2].blocks,
            vec![Block::Reminder("run the tests first".to_string())]
        );
    }

    #[test]
    fn cancelling_before_a_call_answers_it_and_ends_the_run() {
        let bench = Bench::default();
        bench.answer(200, &["{\"text\":\"wait\"}\n", CALL]);
        let screen = Screen::default();
        screen.cancel_after_shows(1);
        let (outcome, messages) = ran(&bench, &screen, &mut Rules::default());
        assert!(outcome.cancelled);
        assert_eq!(bench.requests().len(), 1);
        assert!(messages.len() <= 3);
    }

    #[test]
    fn a_long_result_is_cut_with_a_note() {
        let long = "é".repeat(40_000);
        let cut = super::capped(long);
        assert!(cut.len() < 61_000 && cut.contains("more bytes were cut"));
    }
}
