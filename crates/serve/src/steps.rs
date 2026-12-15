use crate::link::{Link, failed, shape};
use crate::spans;
use json::Value;
use sdk::fields::{string, unsigned};
use sdk::{Clock, Failure, SpanRef, StepCall, Steps, Tracer};
use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard, PoisonError};
use wire::codec::Wire;

pub(crate) const GRACE: i64 = 10_000;
const METHOD: &str = "step.run";

pub(crate) struct RemoteSteps<'a> {
    link: Link,
    clock: &'a dyn Clock,
    tracer: Option<&'a dyn Tracer>,
    cancelled: Mutex<BTreeMap<String, i64>>,
}

impl<'a> RemoteSteps<'a> {
    pub(crate) fn new(link: Link, clock: &'a dyn Clock, tracer: Option<&'a dyn Tracer>) -> Self {
        RemoteSteps {
            link,
            clock,
            tracer,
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
                "the step {} did not answer within {GRACE} ms of step.cancel; the engine stopped waiting for it",
                call.node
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
        let answered = self.link.call_until(METHOD, call.put(), &serve, &give_up);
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

    fn cancel(&self, call: &StepCall) {
        let deadline = self.clock.now_ms().saturating_add(GRACE);
        self.held().insert(call.key.clone(), deadline);
        self.link.tell(
            "step.cancel",
            vec![
                ("run", string(&call.run)),
                ("node", string(&call.node)),
                ("visit", unsigned(u64::from(call.visit))),
                ("attempt", unsigned(u64::from(call.attempt))),
                ("key", string(&call.key)),
            ],
        );
    }
}
