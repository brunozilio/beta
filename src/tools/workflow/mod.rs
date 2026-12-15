mod start;
mod status;

use crate::workflows::Runner;
use sdk::Tool;
use std::sync::Arc;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Desk {
    pub runner: Runner,
    pub personal: String,
}

pub fn tools(desk: &Arc<Desk>) -> Vec<Box<dyn Tool>> {
    vec![
        Box::new(start::WorkflowRun(Arc::clone(desk))),
        Box::new(start::WorkflowSignal(Arc::clone(desk))),
        Box::new(start::WorkflowCancel(Arc::clone(desk))),
        Box::new(status::WorkflowStatus(Arc::clone(desk))),
        Box::new(status::WorkflowCheck(Arc::clone(desk))),
    ]
}

#[cfg(test)]
mod tests;
