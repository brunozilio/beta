mod handle;

use handle::Handle;
use json::Value;
use sdk::hook::{By, Event, Hook, HookCtx, HookResult, Llm, SpanRef, TurnRef, Update, Work};
use sdk::{Attempt, Front, Hit, Message, Show, ToolCtx};
use std::sync::Mutex;

pub(crate) type Started = [(String, String)];

pub(crate) trait Reach {
    fn messages(&self) -> Vec<Message>;

    fn skills(&self) -> Vec<String>;

    fn llm(&self, started: &Started, request: Llm) -> Result<String, String>;

    fn tool(&self, started: &Started, name: &str, args: &Value) -> Result<String, String>;

    fn agent(&self, _started: &Started, name: &str, _prompt: &str) -> Result<String, String> {
        Err(format!(
            "the agent {name} can run for a hook only while a turn runs"
        ))
    }

    fn work(&self, _started: &Started, work: Work) -> Option<Work> {
        Some(work)
    }

    fn searches(&self) -> bool {
        false
    }

    fn search(&self, _query: &str) -> Result<Vec<Hit>, String> {
        Err(sdk::hook::NO_SEARCH.to_string())
    }

    fn threads(&self) -> Vec<sdk::hook::Thread> {
        Vec::new()
    }

    fn tell(&self, _started: &Started, thread: &str, _message: &str) -> Result<String, String> {
        Err(format!(
            "the thread {thread} can be carried on only while a turn runs"
        ))
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Moment<'m> {
    pub hooks: &'m [Box<dyn Hook>],
    pub own: &'m [Box<dyn Hook>],
    pub front: &'m dyn Front,
    pub session: &'m str,
    pub metadata: &'m Mutex<Value>,
    pub task: &'m Mutex<Option<String>>,
    pub turn: TurnRef,
    pub thread: &'m str,
    pub main: bool,
    pub tools: &'m ToolCtx<'m>,
    pub started: &'m Started,
    pub reach: &'m dyn Reach,
    pub span: SpanRef<'m>,
}

impl<'m> Moment<'m> {
    fn by(&self) -> By<'m> {
        match self.started.last() {
            Some((hook, event)) => By::Hook { hook, event },
            None => By::Agent(self.thread),
        }
    }

    fn listens(&self, hook: &dyn Hook, event: &Event) -> bool {
        let named = hook.event() == event.name();
        let tools = match (hook.tools(), event.tool()) {
            (Some(names), Some(tool)) => names.contains(&tool),
            _ => true,
        };
        let own = self.started.iter().any(|(name, _)| name == hook.name());
        named && tools && !own && hook.agents().covers(self.main)
    }
}

pub(crate) fn task(named: &Mutex<Option<String>>) -> Option<String> {
    let named = runtime::held(named);
    named.clone().filter(|task| !task.is_empty())
}

pub(crate) fn listened(hooks: &[Box<dyn Hook>], name: &str) -> bool {
    hooks.iter().any(|hook| hook.event() == name)
}

pub(crate) fn fire(moment: &Moment, event: &Event) -> HookResult {
    each(moment, event).0
}

fn seen<'u>(event: Event<'u>, updates: &'u [Update]) -> Event<'u> {
    let after = |shown: Event<'u>, update: &'u Update| shown.updated(update).unwrap_or(shown);
    updates.iter().fold(event, after)
}

fn args(updates: &[Update]) -> Option<&Value> {
    updates.iter().rev().find_map(|update| match update {
        Update::Args(args) => Some(args),
        _ => None,
    })
}

pub(crate) fn each(moment: &Moment, event: &Event) -> (HookResult, Vec<Update>) {
    let mut combined = HookResult::default();
    let mut updates: Vec<Update> = Vec::new();
    let mut asked_for: Vec<(String, Vec<Work>)> = Vec::new();
    for hook in moment.hooks.iter().chain(moment.own) {
        let hook = hook.as_ref();
        if !moment.listens(hook, event) {
            continue;
        }
        let answered = {
            let rebuilt;
            let shown = match (seen(*event, &updates), args(&updates)) {
                (Event::PreToolUse { attempt, past }, Some(args)) => {
                    rebuilt = Attempt { args, ..*attempt };
                    Event::PreToolUse {
                        attempt: &rebuilt,
                        past,
                    }
                }
                (shown, _) => shown,
            };
            asked(hook, moment, &shown)
        };
        let mut answer =
            answered.unwrap_or_else(|error| failed(moment, hook.name(), event, &error));
        asked_for.push((hook.name().to_string(), std::mem::take(&mut answer.run)));
        if merged(
            &mut combined,
            &mut updates,
            answer,
            (moment, hook.name(), event),
        ) {
            break;
        }
    }
    combined.update = updates.iter().cloned().reduce(Update::then);
    combined.run = worked(moment, event, asked_for);
    (combined, updates)
}

pub(crate) fn sent_back(moment: &Moment, event: &Event, done: &[String]) -> Vec<(String, String)> {
    let mut back = Vec::new();
    let mut asked_for = Vec::new();
    for hook in moment.hooks.iter().chain(moment.own) {
        let (hook, name) = (hook.as_ref(), hook.name());
        if !moment.listens(hook, event) || done.iter().any(|each| each == name) {
            continue;
        }
        let mut answer =
            asked(hook, moment, event).unwrap_or_else(|error| failed(moment, name, event, &error));
        if let Some(show) = &answer.show {
            moment.front.show(&Show::Note(show));
        }
        asked_for.push((name.to_string(), std::mem::take(&mut answer.run)));
        if let Some(reason) = answer.block.filter(|reason| !reason.is_empty()) {
            back.push((name.to_string(), reason));
        }
    }
    worked(moment, event, asked_for);
    back
}

fn worked(moment: &Moment, event: &Event, asked_for: Vec<(String, Vec<Work>)>) -> Vec<Work> {
    let mut left = Vec::new();
    for (hook, run) in asked_for {
        let mut started = moment.started.to_vec();
        started.push((hook, event.name().to_string()));
        left.extend(
            run.into_iter()
                .filter_map(|work| moment.reach.work(&started, work)),
        );
    }
    left
}

fn asked(hook: &dyn Hook, moment: &Moment, event: &Event) -> Result<HookResult, String> {
    let handle = Handle::new(moment, hook.name(), event.name());
    let ctx = HookCtx {
        session: moment.session,
        metadata: moment.metadata,
        turn: moment.turn,
        thread: moment.thread,
        main: moment.main,
        by: moment.by(),
        root: moment.tools.root,
        tools: moment.tools,
        core: &handle,
        span: moment.span,
    };
    hook.run(&ctx, event)
}

fn failed(moment: &Moment, hook: &str, event: &Event, error: &str) -> HookResult {
    if event.guards() {
        return HookResult::block(format!("the {hook} hook failed: {error}"));
    }
    moment.front.show(&Show::Note(&format!(
        "The {hook} hook failed at {}: {error}",
        event.name()
    )));
    HookResult::default()
}

fn merged(
    combined: &mut HookResult,
    updates: &mut Vec<Update>,
    answer: HookResult,
    (moment, hook, event): (&Moment, &str, &Event),
) -> bool {
    if let Some(show) = &answer.show {
        moment.front.show(&Show::Note(show));
    }
    joined(&mut combined.show, answer.show);
    joined(&mut combined.context, answer.context);
    if answer.block.is_some() {
        combined.block = answer.block;
        return true;
    }
    if combined.confirm.is_none() {
        combined.confirm = answer.confirm;
    }
    combined.allow |= answer.allow;
    match (&combined.messages, answer.messages) {
        (None, messages) => combined.messages = messages,
        (Some(_), Some(_)) => moment.front.show(&Show::Note(&format!(
            "The {hook} hook also answered messages at {}; only the first answer is used",
            event.name()
        ))),
        (Some(_), None) => {}
    }
    updates.extend(answer.update);
    false
}

fn joined(into: &mut Option<String>, more: Option<String>) {
    let Some(more) = more.filter(|text| !text.is_empty()) else {
        return;
    };
    *into = Some(match into.take() {
        Some(before) => format!("{before}\n\n{more}"),
        None => more,
    });
}

#[cfg(test)]
mod tests;
