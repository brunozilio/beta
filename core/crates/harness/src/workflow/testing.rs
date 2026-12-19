use crate::workflow::{Carrying, Definitions, Host, Notes, Run, Start, Started};
use json::Value;
use sdk::workflow::hook::Event as Moment;
use sdk::workflow::{
    Definition, Event, Failure, Hook, HookCtx, HookResult, Journal, Outcome, Span, StepCall, Steps,
    Tracer,
};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;
use testkit::workflow::{MemoryBreakers, MemoryJournal, RecordingTracer, SeededRandom, TestClock};

pub(crate) const RUN: &str = "r1";

#[derive(Default)]
pub(crate) struct Noted {
    held: Mutex<Vec<(String, String)>>,
    pub(crate) carried: Mutex<Vec<(String, Outcome)>>,
}

impl Notes for Noted {
    fn note(&self, run: &str, note: &str) {
        self.held
            .lock()
            .unwrap()
            .push((run.to_string(), note.to_string()));
    }

    fn carried(&self, run: &str, outcome: &Outcome) {
        let carried = (run.to_string(), outcome.clone());
        self.carried.lock().unwrap().push(carried);
    }
}

pub(crate) struct Rig {
    pub(crate) journal: MemoryJournal,
    pub(crate) clock: TestClock,
    pub(crate) random: SeededRandom,
    pub(crate) breakers: MemoryBreakers,
    pub(crate) definitions: Definitions,
    pub(crate) hooks: Vec<Box<dyn Hook>>,
    pub(crate) tracer: Option<Box<dyn Tracer>>,
    pub(crate) noted: Noted,
    pub(crate) carrying: Carrying,
}

impl Rig {
    pub(crate) fn new(definitions: Vec<Definition>) -> Rig {
        let mut registered = Definitions::new();
        registered.register(definitions).unwrap();
        Rig {
            journal: MemoryJournal::new(),
            clock: TestClock::default(),
            random: SeededRandom::new(7),
            breakers: MemoryBreakers::new(),
            definitions: registered,
            hooks: Vec::new(),
            tracer: None,
            noted: Noted::default(),
            carrying: Carrying::new(),
        }
    }

    pub(crate) fn hook(mut self, hook: impl Hook + 'static) -> Rig {
        self.hooks.push(Box::new(hook));
        self
    }

    pub(crate) fn traced(mut self, tracer: impl Tracer + 'static) -> Rig {
        self.tracer = Some(Box::new(tracer));
        self
    }

    pub(crate) fn host<'a>(&'a self, steps: &'a dyn Steps) -> Host<'a> {
        self.host_on(steps, &self.journal)
    }

    pub(crate) fn host_on<'a>(
        &'a self,
        steps: &'a dyn Steps,
        journal: &'a dyn Journal,
    ) -> Host<'a> {
        Host {
            journal,
            steps,
            breakers: &self.breakers,
            clock: &self.clock,
            random: &self.random,
            notes: &self.noted,
            definitions: &self.definitions,
            hooks: &self.hooks,
            tracer: self.tracer.as_deref(),
            carrying: &self.carrying,
        }
    }

    pub(crate) fn run<'a>(&'a self, steps: &'a dyn Steps) -> Run<'a> {
        Run::new(self.host(steps))
    }

    pub(crate) fn carried(&self) -> Vec<(String, Outcome)> {
        self.noted.carried.lock().unwrap().clone()
    }

    pub(crate) fn notes(&self) -> Vec<String> {
        let held = self.noted.held.lock().unwrap();
        held.iter().map(|(_, note)| note.clone()).collect()
    }

    pub(crate) fn names(&self, run: &str) -> Vec<&'static str> {
        let events = self.journal.events(run);
        events.iter().map(Event::name).collect()
    }
}

pub(crate) fn begin(run: &Run, workflow: &str, input: Value) -> Result<Started, String> {
    run.start(Start {
        workflow: workflow.to_string(),
        version: None,
        run: Some(RUN.to_string()),
        input,
    })
}

pub(crate) fn settle(run: &Run, clock: &TestClock, mut outcome: Outcome) -> Outcome {
    for _ in 0..100 {
        let Outcome::Parked {
            wake: Some(wake), ..
        } = outcome
        else {
            return outcome;
        };
        clock.set(wake.max(clock_now(clock)));
        outcome = run.resume(RUN).unwrap().unwrap();
    }
    panic!("the run did not settle in 100 calls");
}

fn clock_now(clock: &TestClock) -> i64 {
    sdk::workflow::Clock::now_ms(clock)
}

pub(crate) fn text(value: &str) -> Value {
    Value::String(value.to_string())
}

pub(crate) fn number(value: f64) -> Value {
    Value::Number(value)
}

pub(crate) type Answering = dyn Fn(&StepCall) -> Result<Value, Failure> + Send + Sync;

pub(crate) struct Oracle {
    answer: Box<Answering>,
    calls: Mutex<Vec<StepCall>>,
}

impl Oracle {
    pub(crate) fn new(
        answer: impl Fn(&StepCall) -> Result<Value, Failure> + Send + Sync + 'static,
    ) -> Oracle {
        Oracle {
            answer: Box::new(answer),
            calls: Mutex::new(Vec::new()),
        }
    }

    pub(crate) fn echo() -> Oracle {
        Oracle::new(|call| Ok(text(&format!("{}#{}", call.node, call.visit))))
    }

    pub(crate) fn calls(&self) -> Vec<StepCall> {
        self.calls.lock().unwrap().clone()
    }

    pub(crate) fn ran(&self) -> Vec<String> {
        self.calls().into_iter().map(|call| call.node).collect()
    }
}

impl Steps for Oracle {
    fn run(&self, call: &StepCall) -> Result<Value, Failure> {
        self.calls.lock().unwrap().push(call.clone());
        (self.answer)(call)
    }

    fn cancel(&self, _: &StepCall, _: &Failure) {}
}

pub(crate) type Seen = Arc<Mutex<Vec<(Option<String>, Moment)>>>;
type Answer = dyn Fn(&Moment) -> Result<HookResult, String> + Send + Sync;

pub(crate) struct Probe {
    event: String,
    steps: Option<Vec<String>>,
    answer: Box<Answer>,
    pub(crate) seen: Seen,
}

impl Probe {
    pub(crate) fn on(
        event: &str,
        answer: impl Fn(&Moment) -> Result<HookResult, String> + Send + Sync + 'static,
    ) -> Probe {
        Probe {
            event: event.to_string(),
            steps: None,
            answer: Box::new(answer),
            seen: Arc::default(),
        }
    }

    pub(crate) fn watching(event: &str) -> Probe {
        Probe::on(event, |_| Ok(HookResult::default()))
    }

    pub(crate) fn only(mut self, steps: &[&str]) -> Probe {
        self.steps = Some(steps.iter().map(|step| step.to_string()).collect());
        self
    }

    pub(crate) fn seen(&self) -> Seen {
        Arc::clone(&self.seen)
    }
}

impl Hook for Probe {
    fn name(&self) -> &str {
        "probe"
    }

    fn event(&self) -> &str {
        &self.event
    }

    fn steps(&self) -> Option<Vec<&str>> {
        let steps = self.steps.as_ref()?;
        Some(steps.iter().map(String::as_str).collect())
    }

    fn run(&self, ctx: &HookCtx, event: &Moment) -> Result<HookResult, String> {
        let node = ctx.node.map(str::to_string);
        self.seen.lock().unwrap().push((node, event.clone()));
        (self.answer)(event)
    }
}

pub(crate) struct Shared<T>(pub(crate) Arc<T>);

impl Tracer for Shared<RecordingTracer> {
    fn record(&self, span: Span) {
        self.0.record(span);
    }

    fn export(&self) -> Result<(), String> {
        self.0.export()
    }
}

pub(crate) struct Gate {
    arrived: Mutex<usize>,
    wakes: Condvar,
}

impl Gate {
    pub(crate) fn new() -> Gate {
        Gate {
            arrived: Mutex::new(0),
            wakes: Condvar::new(),
        }
    }

    pub(crate) fn meet(&self, wanted: usize) -> bool {
        let mut arrived = self.arrived.lock().unwrap();
        *arrived += 1;
        self.wakes.notify_all();
        let (arrived, waited) = self
            .wakes
            .wait_timeout_while(arrived, Duration::from_secs(5), |count| *count < wanted)
            .unwrap();
        drop(arrived);
        !waited.timed_out()
    }

    pub(crate) fn open(&self) {
        *self.arrived.lock().unwrap() += 1_000;
        self.wakes.notify_all();
    }
}
