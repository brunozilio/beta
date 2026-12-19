use crate::workflow::held;
use json::Value;
use sdk::workflow::Failure;
use sdk::workflow::ports::{StepCall, Steps};
use std::collections::{BTreeMap, VecDeque};
use std::sync::Mutex;

type Answer = Result<Value, Failure>;

#[derive(Default)]
pub struct ScriptedSteps {
    scripts: Mutex<BTreeMap<String, VecDeque<Answer>>>,
    last: Mutex<BTreeMap<String, Answer>>,
    calls: Mutex<Vec<StepCall>>,
    cancelled: Mutex<Vec<StepCall>>,
}

impl ScriptedSteps {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn answers(self, node: &str, answer: Answer) -> Self {
        let mut scripts = held(&self.scripts);
        scripts
            .entry(node.to_string())
            .or_default()
            .push_back(answer);
        drop(scripts);
        self
    }

    pub fn returns(self, node: &str, output: Value) -> Self {
        self.answers(node, Ok(output))
    }

    pub fn fails(self, node: &str, failure: Failure) -> Self {
        self.answers(node, Err(failure))
    }

    pub fn fails_then(self, node: &str, times: usize, failure: Failure, output: Value) -> Self {
        let failed = (0..times).fold(self, |steps, _| steps.fails(node, failure.clone()));
        failed.returns(node, output)
    }

    pub fn calls(&self) -> Vec<StepCall> {
        held(&self.calls).clone()
    }

    pub fn calls_to(&self, node: &str) -> Vec<StepCall> {
        let calls = self.calls().into_iter();
        calls.filter(|call| call.node == node).collect()
    }

    pub fn cancelled(&self) -> Vec<StepCall> {
        held(&self.cancelled).clone()
    }
}

impl Steps for ScriptedSteps {
    fn run(&self, call: &StepCall) -> Result<Value, Failure> {
        held(&self.calls).push(call.clone());
        let next = held(&self.scripts)
            .get_mut(&call.node)
            .and_then(VecDeque::pop_front);
        let mut last = held(&self.last);
        match next {
            Some(answer) => {
                last.insert(call.node.clone(), answer.clone());
                answer
            }
            None => last.get(&call.node).cloned().unwrap_or_else(|| {
                Err(Failure::fatal(format!(
                    "no answer is scripted for the step {}",
                    call.node
                )))
            }),
        }
    }

    fn cancel(&self, call: &StepCall, _why: &Failure) {
        held(&self.cancelled).push(call.clone());
    }
}
