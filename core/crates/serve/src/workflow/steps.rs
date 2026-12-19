use crate::workflow::link::{Link, failed, shape};
use crate::workflow::spans;
use json::Value;
use sdk::workflow::fields::{object, string, unsigned};
use sdk::workflow::{Clock, Failure, SpanRef, StepCall, Steps, Tracer};
use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard, PoisonError};
use wire::peer::{Late, Until};
use wire::workflow::codec::Wire;

const METHOD: &str = "step.run";
const LATE: &str = "step.late";

pub(crate) struct RemoteSteps<'a> {
    link: Link,
    clock: &'a dyn Clock,
    tracer: Option<&'a dyn Tracer>,
    grace: u64,
    cancelled: Mutex<BTreeMap<String, i64>>,
}

fn attempt(call: &StepCall) -> Vec<(&'static str, Value)> {
    vec![
        ("run", string(&call.run)),
        ("node", string(&call.node)),
        ("visit", unsigned(u64::from(call.visit))),
        ("attempt", unsigned(u64::from(call.attempt))),
        ("key", string(&call.key)),
    ]
}

impl<'a> RemoteSteps<'a> {
    pub(crate) fn new(
        link: Link,
        clock: &'a dyn Clock,
        tracer: Option<&'a dyn Tracer>,
        grace: u64,
    ) -> Self {
        RemoteSteps {
            link,
            clock,
            tracer,
            grace,
            cancelled: Mutex::new(BTreeMap::new()),
        }
    }

    fn held(&self) -> MutexGuard<'_, BTreeMap<String, i64>> {
        self.cancelled
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    fn given_up(&self, call: &StepCall) -> Option<String> {
        let deadline = self.held().get(&call.key).copied()?;
        (self.clock.now_ms() >= deadline).then(|| {
            format!(
                "the step {} did not answer within {} ms of step.cancel; the engine stopped waiting for it",
                call.node, self.grace
            )
        })
    }
}

impl Steps for RemoteSteps<'_> {
    fn run(&self, call: &StepCall) -> Result<Value, Failure> {
        let at = SpanRef {
            trace: &call.trace,
            id: &call.span,
            tracer: self.tracer,
        };
        let serve = |method: &str, params: &Value| spans::filed(method, params, at, METHOD);
        let give_up = || self.given_up(call);
        let until = Until {
            give_up: &give_up,
            late: Some(Late {
                method: LATE.to_string(),
                params: object(attempt(call)),
            }),
        };
        let answered = self.link.call_until(METHOD, call.put(), &serve, until);
        self.held().remove(&call.key);
        let answer = answered.map_err(|fault| Failure::new(failed(METHOD, &fault)))?;
        let taken = Result::<Value, Failure>::take(&answer);
        taken.unwrap_or_else(|error| {
            let error = shape(METHOD, &error);
            Err(Failure::new(format!(
                "{error}; answer {{\"output\": ...}} or {{\"failure\": ...}} for the step {}",
                call.node
            )))
        })
    }

    fn cancel(&self, call: &StepCall, why: &Failure) {
        let deadline = self.clock.now_ms().saturating_add_unsigned(self.grace);
        self.held().insert(call.key.clone(), deadline);
        let mut params = attempt(call);
        params.push(("failure", why.to_json()));
        self.link.tell("step.cancel", params);
    }
}
