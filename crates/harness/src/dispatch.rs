mod handle;

use handle::Handle;
use json::Value;
use sdk::hook::{By, Event, Hook, HookCtx, HookResult, Llm, TurnRef, Update};
use sdk::{Front, Message, Show, ToolCtx};
use std::sync::Mutex;

pub(crate) type Started = [(String, String)];

pub(crate) trait Reach {
    fn messages(&self) -> Vec<Message>;

    fn skills(&self) -> Vec<String>;

    fn llm(&self, started: &Started, request: Llm) -> Result<String, String>;

    fn tool(&self, started: &Started, name: &str, args: &Value) -> Result<String, String>;
}

#[derive(Clone, Copy)]
pub(crate) struct Moment<'m> {
    pub hooks: &'m [Box<dyn Hook>],
    pub front: &'m dyn Front,
    pub session: &'m str,
    pub metadata: &'m Mutex<Value>,
    pub turn: TurnRef,
    pub thread: &'m str,
    pub main: bool,
    pub tools: &'m ToolCtx<'m>,
    pub started: &'m Started,
    pub reach: &'m dyn Reach,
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

pub(crate) fn listened(hooks: &[Box<dyn Hook>], name: &str) -> bool {
    hooks.iter().any(|hook| hook.event() == name)
}

pub(crate) fn fire(moment: &Moment, event: &Event) -> HookResult {
    let mut combined = HookResult::default();
    let mut current: Option<Update> = None;
    for hook in moment.hooks {
        let hook = hook.as_ref();
        if !moment.listens(hook, event) {
            continue;
        }
        let answered = {
            let shown = current.as_ref().and_then(|update| event.updated(update));
            asked(hook, moment, &shown.unwrap_or(*event))
        };
        let answer = answered.unwrap_or_else(|error| failed(moment, hook.name(), event, &error));
        if merged(
            &mut combined,
            &mut current,
            answer,
            (moment, hook.name(), event),
        ) {
            break;
        }
    }
    combined.update = current;
    combined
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
    current: &mut Option<Update>,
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
    combined.run.extend(answer.run);
    if answer.update.is_some() {
        *current = answer.update;
    }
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
