use crate::workflow::carrying::Carrying;
use crate::workflow::definitions::Definitions;
use sdk::workflow::{Breakers, Clock, Hook, Journal, Outcome, Random, Steps, Tracer};

pub trait Notes: Send + Sync {
    fn note(&self, run: &str, note: &str);

    fn carried(&self, _run: &str, _outcome: &Outcome) {}
}

impl<F: Fn(&str, &str) + Send + Sync> Notes for F {
    fn note(&self, run: &str, note: &str) {
        self(run, note);
    }
}

#[derive(Clone, Copy)]
pub struct Host<'a> {
    pub journal: &'a dyn Journal,
    pub steps: &'a dyn Steps,
    pub breakers: &'a dyn Breakers,
    pub clock: &'a dyn Clock,
    pub random: &'a dyn Random,
    pub notes: &'a dyn Notes,
    pub definitions: &'a Definitions,
    pub hooks: &'a [Box<dyn Hook>],
    pub tracer: Option<&'a dyn Tracer>,
    pub carrying: &'a Carrying,
}
