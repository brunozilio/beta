use crate::batch::outcomes;
use crate::call::Call;
use crate::run::{Control, Job};
use json::Value;
use sdk::{Calls, Output, Tool};
use std::cell::{Cell, RefCell};

const ITSELF: &str = "a script cannot start another script; call the tools it needs directly";

pub(crate) struct Nested<'n, 'j> {
    job: &'n Job<'j>,
    control: RefCell<&'n mut dyn Control>,
    caller: &'n str,
    made: Cell<usize>,
}

impl<'n, 'j> Nested<'n, 'j> {
    pub(crate) fn new(job: &'n Job<'j>, control: &'n mut dyn Control, caller: &'n str) -> Self {
        Nested {
            job,
            control: RefCell::new(control),
            caller,
            made: Cell::new(0),
        }
    }

    fn numbered(&self, name: &str, input: &Value) -> Call {
        let made = self.made.get() + 1;
        self.made.set(made);
        Call {
            id: format!("{}-{made}", self.caller),
            name: name.to_string(),
            input: input.clone(),
        }
    }
}

impl Calls for Nested<'_, '_> {
    fn tools(&self) -> Vec<&dyn Tool> {
        let all = self.job.tools.iter().copied();
        all.filter(|tool| tool.name() != self.caller).collect()
    }

    fn call(&self, calls: &[(String, Value)]) -> Vec<Result<Output, String>> {
        let allowed = calls.iter().filter(|(name, _)| name != self.caller);
        let listed: Vec<Call> = allowed
            .map(|(name, input)| self.numbered(name, input))
            .collect();
        let mut control = self.control.borrow_mut();
        let mut ran = outcomes(self.job, &listed, &mut **control, true).into_iter();
        calls
            .iter()
            .map(|(name, _)| match name == self.caller {
                true => Err(ITSELF.to_string()),
                false => ran.next().unwrap_or_else(|| Err(ITSELF.to_string())),
            })
            .collect()
    }
}
