use json::Value;
use sdk::workflow::expr::state as compose;
use sdk::workflow::{Cause, Failure, Join, Outcome};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq)]
pub enum Stage {
    Entered,
    Ready {
        attempt: u32,
    },
    Running {
        attempt: u32,
        key: String,
        input: Value,
    },
    Backoff {
        failed: u32,
        timer: Option<String>,
    },
    Waiting {
        timer: String,
    },
    Child {
        run: String,
    },
    Joining,
    Done,
    Failed {
        failure: Failure,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    pub parallel: String,
    pub visit: u32,
    pub branch: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Cursor {
    pub node: String,
    pub visit: u32,
    pub stage: Stage,
    pub carry: Value,
    pub frames: Vec<Frame>,
    pub first_scheduled: Option<i64>,
    pub failure: Option<Failure>,
}

impl Cursor {
    pub fn is(&self, node: &str, visit: u32) -> bool {
        self.node == node && self.visit == visit
    }

    pub fn within(&self, parallel: &str, visit: u32) -> bool {
        let inside = |frame: &Frame| frame.parallel == parallel && frame.visit == visit;
        self.frames.iter().any(inside)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Timer {
    pub id: String,
    pub node: String,
    pub visit: u32,
    pub cause: Cause,
    pub at: i64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Received {
    pub name: String,
    pub payload: Value,
    pub at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Child {
    pub run: String,
    pub node: String,
    pub visit: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Completed {
    pub node: String,
    pub visit: u32,
    pub undo: String,
    pub output: Value,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Fan {
    pub node: String,
    pub visit: u32,
    pub join: Join,
    pub branches: usize,
    pub started: usize,
    pub joined: Vec<(String, Value)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Attempt {
    pub(crate) node: String,
    pub(crate) visit: u32,
    pub(crate) attempt: u32,
    pub(crate) resolved: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Ending {
    Failed(Failure),
    Cancelled,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Compensation {
    pub index: usize,
    pub stage: Stage,
    pub first_scheduled: Option<i64>,
    pub failure: Option<Failure>,
    pub failures: Vec<String>,
    pub started: bool,
}

impl Compensation {
    fn new() -> Compensation {
        Compensation {
            index: 0,
            stage: Stage::Ready { attempt: 1 },
            first_scheduled: None,
            failure: None,
            failures: Vec::new(),
            started: false,
        }
    }

    pub(crate) fn advance(&mut self) {
        self.index = self.index.saturating_add(1);
        self.stage = Stage::Ready { attempt: 1 };
        self.first_scheduled = None;
        self.failure = None;
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct State {
    pub workflow: String,
    pub version: u32,
    pub input: Value,
    pub cursors: Vec<Cursor>,
    pub steps: Vec<(String, Value)>,
    pub signals: Vec<(String, Value)>,
    pub received: Vec<Received>,
    pub timers: Vec<Timer>,
    pub children: Vec<Child>,
    pub completed: Vec<Completed>,
    pub fans: Vec<Fan>,
    pub visits: BTreeMap<String, u32>,
    pub transitions: u64,
    pub ending: Option<Ending>,
    pub compensation: Compensation,
    pub cancel_requested: bool,
    pub finished: Option<Outcome>,
    pub(crate) attempts: Vec<Attempt>,
    pub(crate) timer_ids: BTreeSet<String>,
    pub(crate) mark: Value,
}

impl State {
    pub(crate) fn new(workflow: &str, version: u32, input: &Value) -> State {
        let root = Cursor {
            node: String::new(),
            visit: 0,
            stage: Stage::Entered,
            carry: input.clone(),
            frames: Vec::new(),
            first_scheduled: None,
            failure: None,
        };
        State {
            workflow: workflow.to_string(),
            version,
            input: input.clone(),
            cursors: vec![root],
            steps: Vec::new(),
            signals: Vec::new(),
            received: Vec::new(),
            timers: Vec::new(),
            children: Vec::new(),
            completed: Vec::new(),
            fans: Vec::new(),
            visits: BTreeMap::new(),
            transitions: 0,
            ending: None,
            compensation: Compensation::new(),
            cancel_requested: false,
            finished: None,
            attempts: Vec::new(),
            timer_ids: BTreeSet::new(),
            mark: compose(input.clone(), Vec::new(), Vec::new()),
        }
    }

    pub fn value(&self) -> Value {
        compose(self.input.clone(), self.steps.clone(), self.signals.clone())
    }

    pub fn frozen(&self) -> bool {
        self.ending.is_some() || self.compensation.started
    }

    pub fn current(&self) -> Option<&Completed> {
        self.completed.iter().rev().nth(self.compensation.index)
    }

    pub(crate) fn find(&self, node: &str, visit: u32) -> Option<usize> {
        self.cursors
            .iter()
            .position(|cursor| cursor.is(node, visit))
    }

    pub(crate) fn fan(&self, node: &str, visit: u32) -> Option<&Fan> {
        self.fans
            .iter()
            .find(|fan| fan.node == node && fan.visit == visit)
    }

    pub(crate) fn next_visit(&mut self, node: &str) -> Result<u32, String> {
        let count = self.visits.entry(node.to_string()).or_insert(0);
        *count = count
            .checked_add(1)
            .ok_or_else(|| format!("node {node} is visited more times than a run can count"))?;
        Ok(*count)
    }

    pub(crate) fn end(&mut self, ending: Ending) {
        if self.ending.is_none() {
            self.ending = Some(ending);
            self.timers.clear();
        }
    }

    pub(crate) fn prune(&mut self) {
        let cursors = &self.cursors;
        let live = |node: &str, visit: u32| cursors.iter().any(|cursor| cursor.is(node, visit));
        self.timers.retain(|timer| live(&timer.node, timer.visit));
        self.fans.retain(|fan| live(&fan.node, fan.visit));
    }

    pub(crate) fn owns_child(&self, run: &str) -> bool {
        let owned =
            |cursor: &Cursor| matches!(&cursor.stage, Stage::Child { run: held } if held == run);
        !self.frozen() && self.finished.is_none() && self.cursors.iter().any(owned)
    }
}

pub(crate) fn locate<'a>(
    cursors: &'a mut [Cursor],
    node: &str,
    visit: u32,
) -> Result<&'a mut Cursor, String> {
    let found = cursors.iter_mut().find(|cursor| cursor.is(node, visit));
    found.ok_or_else(|| absent(node, visit))
}

pub(crate) fn absent(node: &str, visit: u32) -> String {
    format!("no token is at {node} (visit {visit})")
}

pub(crate) fn unset(list: &mut Vec<(String, Value)>, key: &str) {
    list.retain(|(name, _)| name != key);
}

pub(crate) fn set(list: &mut Vec<(String, Value)>, key: &str, value: Value) {
    match list.iter_mut().find(|(name, _)| name == key) {
        Some((_, held)) => *held = value,
        None => list.push((key.to_string(), value)),
    }
}

#[cfg(test)]
mod tests;
