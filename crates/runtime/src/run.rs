use crate::ask::{Link, ask};
use crate::batch::results;
use crate::call::Call;
use crate::fold::Reply;
use sdk::{
    Attempt, Block, Cache, Config, Decision, Intent, Message, Past, Refusal, Role, Show,
    StopReason, Tool, ToolCtx, ToolSpec, Turn,
};
use std::sync::Mutex;

const OUT_OF_ROOM: &str = "The answer hit the output limit and was cut.";

pub trait Control {
    fn judge(&mut self, attempt: &Attempt) -> Decision;

    fn always(&mut self, tool: &str);

    fn after(&mut self, past: Past, text: &str) -> Option<String>;

    fn stopping(&mut self, text: &str) -> Option<String>;

    fn turn(&mut self, made: usize) -> Result<(), String>;

    fn calling(&mut self, _messages: &[Message]) {}

    fn preparing(&mut self, _messages: &mut Vec<Message>) {}

    fn stepped(&mut self, _messages: &[Message]) {}

    fn closing(&mut self) -> Option<String> {
        None
    }

    fn spent(&mut self, _started_ms: i64, _reply: Result<&Reply, &Refusal>) {}

    fn ran(&mut self, _tool: &str, _ok: bool, _started_ms: i64) {}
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

pub fn run(
    job: &Job,
    config: &Mutex<Config>,
    messages: &mut Vec<Message>,
    control: &mut dyn Control,
) -> Result<Outcome, Refusal> {
    let front = job.ctx.front;
    let mut outcome = Outcome::default();
    let mut made = 0;
    loop {
        if front.cancelled() {
            outcome.cancelled = true;
            return Ok(outcome);
        }
        if let Err(note) = control.turn(made) {
            front.show(&Show::Note(&note));
            outcome.text = note;
            return Ok(outcome);
        }
        made += 1;
        control.preparing(messages);
        let started = job.ctx.clock.now_ms();
        let asked = ask(&job.link, config, &job.turn(messages), front);
        control.spent(started, asked.as_ref());
        let reply = asked?;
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
            let mut blocks = results(job, &calls, control);
            if let Some(note) = control.closing() {
                close(&mut blocks, &note);
            }
            messages.push(message(Role::User, blocks));
            control.stepped(messages);
            continue;
        }
        control.stepped(messages);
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

fn close(blocks: &mut [Block], note: &str) {
    let last = blocks.iter_mut().rev().find_map(|block| match block {
        Block::ToolResult { content, .. } => Some(content),
        _ => None,
    });
    if let Some(content) = last {
        content.push_str("\n\n");
        content.push_str(note);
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

impl Job<'_> {
    pub fn turn(&self, messages: &[Message]) -> Turn {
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
}
#[cfg(test)]
mod tests {
    use super::{Control, Job, Outcome, run};
    use crate::ask::Link;
    use crate::fold::Reply;
    use json::Value;
    use json::schema::{Schema, required};
    use sdk::{
        Answer, Attempt, Block, Cache, Config, Decision, Kind, Message, Past, Refusal, Tool,
        ToolCtx, Usage,
    };
    use std::sync::Mutex;
    use testkit::{Bench, Lines, Memory, Screen, Shelf, said};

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
        turns: Option<usize>,
        spent: Vec<Result<Usage, Kind>>,
        ran: Vec<(String, bool)>,
        stepped: Vec<usize>,
        closing: Option<String>,
        prepared: Vec<usize>,
        trimmed: bool,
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

        fn turn(&mut self, made: usize) -> Result<(), String> {
            match self.turns {
                Some(limit) if made >= limit => Err("too many turns".to_string()),
                _ => Ok(()),
            }
        }

        fn spent(&mut self, _started_ms: i64, reply: Result<&Reply, &Refusal>) {
            let usage = reply.map(|reply| reply.usage.clone());
            self.spent.push(usage.map_err(|refusal| refusal.kind));
        }

        fn ran(&mut self, tool: &str, ok: bool, _started_ms: i64) {
            self.ran.push((tool.to_string(), ok));
        }

        fn stepped(&mut self, messages: &[Message]) {
            self.stepped.push(messages.len());
        }

        fn closing(&mut self) -> Option<String> {
            self.closing.clone()
        }

        fn preparing(&mut self, messages: &mut Vec<Message>) {
            self.prepared.push(messages.len());
            if self.trimmed && messages.len() > 2 {
                messages.drain(1..3);
            }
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
            vault: &Shelf::default(),
        };
        let job = job(&ctx, &tool_ctx, "c1", Cache::Long);
        let mut messages = vec![said("hello")];
        let outcome = run(&job, &Mutex::new(Config::default()), &mut messages, rules).unwrap();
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
            vault: &Shelf::default(),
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
            vault: &Shelf::default(),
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
        let output = |each: &Result<Usage, Kind>| each.as_ref().ok().and_then(|usage| usage.output);
        let outputs: Vec<Option<u64>> = rules.spent.iter().map(output).collect();
        assert_eq!(outputs, vec![None, Some(5)]);
        assert_eq!(rules.ran, vec![("shout".to_string(), true)]);
        assert!(bench.requests()[0].contains("shout"));
    }

    #[test]
    fn a_closing_note_ends_the_last_tool_result_of_the_step() {
        let bench = Bench::default();
        bench.answer(200, &[CALL]);
        bench.answer(200, &[DONE]);
        let mut rules = Rules {
            closing: Some("[meter] turn 1".to_string()),
            ..Rules::default()
        };
        let (_, messages) = ran(&bench, &Screen::default(), &mut rules);
        assert_eq!(
            result_of(&messages, 2),
            ("HI\n\n[meter] turn 1".to_string(), false)
        );
    }

    #[test]
    fn every_finished_step_is_handed_over_before_the_next_model_call() {
        let bench = Bench::default();
        bench.answer(200, &[CALL]);
        bench.answer(200, &[CALL]);
        bench.answer(200, &[DONE]);
        bench.answer(200, &[DONE]);
        let mut rules = Rules {
            keep_going: vec!["check it".to_string()],
            ..Rules::default()
        };
        let (_, messages) = ran(&bench, &Screen::default(), &mut rules);
        assert_eq!(messages.len(), 8);
        assert_eq!(rules.stepped, vec![3, 5, 6, 8]);
    }

    #[test]
    fn the_messages_can_change_before_each_model_call_and_the_call_sends_the_changed_ones() {
        let bench = Bench::default();
        bench.answer(200, &[CALL]);
        bench.answer(200, &[DONE]);
        let mut rules = Rules {
            trimmed: true,
            ..Rules::default()
        };
        let (_, messages) = ran(&bench, &Screen::default(), &mut rules);
        assert_eq!(rules.prepared, vec![1, 3]);
        assert_eq!(messages.len(), 2);
        assert!(!bench.requests()[1].contains("HI"));
    }

    #[test]
    fn a_refused_model_call_is_reported_before_the_run_fails() {
        let bench = Bench::default();
        bench.answer(400, &["bad request"]);
        let ctx = bench.ctx();
        let disk = Memory::default();
        let screen = Screen::default();
        let tool_ctx = ToolCtx {
            root: "/work",
            files: &disk,
            shell: &disk,
            front: &screen,
            http: &bench,
            clock: &bench,
            random: &bench,
            vault: &Shelf::default(),
        };
        let mut rules = Rules::default();
        let config = Mutex::new(Config::default());
        let job = job(&ctx, &tool_ctx, "c1", Cache::Long);
        assert!(run(&job, &config, &mut vec![said("hi")], &mut rules).is_err());
        assert_eq!(rules.spent, vec![Err(Kind::Provider)]);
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
    fn with_no_one_to_ask_a_call_that_needs_approval_is_refused_without_asking() {
        let bench = Bench::default();
        bench.answer(200, &[CALL]);
        bench.answer(200, &[DONE]);
        let screen = Screen::default();
        screen.leave();
        screen.answer(Answer::Yes);
        let mut rules = Rules {
            decision: Some(Decision::Ask),
            ..Rules::default()
        };
        let (_, messages) = ran(&bench, &screen, &mut rules);
        let (text, failed) = result_of(&messages, 2);
        assert!(failed && text.contains("no one can give it"), "{text}");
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
    fn the_run_ends_with_the_controls_note_once_it_refuses_another_turn() {
        let bench = Bench::default();
        bench.answer(200, &[CALL]);
        bench.answer(200, &[CALL]);
        bench.answer(200, &[DONE]);
        let screen = Screen::default();
        let mut rules = Rules {
            turns: Some(2),
            ..Rules::default()
        };
        let (outcome, messages) = ran(&bench, &screen, &mut rules);
        assert_eq!(outcome.text, "too many turns");
        assert_eq!(bench.requests().len(), 2);
        assert_eq!(messages.len(), 5);
        assert_eq!(screen.notes(), vec!["too many turns".to_string()]);
    }

    #[test]
    fn turns_sent_back_by_the_stop_check_count_toward_the_limit() {
        let bench = Bench::default();
        bench.answer(200, &[DONE]);
        bench.answer(200, &[DONE]);
        bench.answer(200, &[DONE]);
        let mut rules = Rules {
            keep_going: vec!["again".to_string(), "again".to_string()],
            turns: Some(2),
            ..Rules::default()
        };
        let (outcome, _) = ran(&bench, &Screen::default(), &mut rules);
        assert_eq!(outcome.text, "too many turns");
        assert_eq!(bench.requests().len(), 2);
    }
}
