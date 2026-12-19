use super::Wire;
use json::Value;
use sdk::workflow::fields::{Fields, object, signed, string, unsigned};
use sdk::workflow::{Phase, Status, Token, Waiting};

const STATUS: [&str; 7] = [
    "run",
    "workflow",
    "version",
    "phase",
    "state",
    "tokens",
    "transitions",
];
const TOKEN: [&str; 4] = ["node", "visit", "attempt", "waiting"];
const PHASES: [(Phase, &str); 6] = [
    (Phase::Running, "running"),
    (Phase::Parked, "parked"),
    (Phase::Compensating, "compensating"),
    (Phase::Completed, "completed"),
    (Phase::Failed, "failed"),
    (Phase::Cancelled, "cancelled"),
];

impl Wire for Phase {
    fn put(&self) -> Value {
        string(match self {
            Phase::Running => PHASES[0].1,
            Phase::Parked => PHASES[1].1,
            Phase::Compensating => PHASES[2].1,
            Phase::Completed => PHASES[3].1,
            Phase::Failed => PHASES[4].1,
            Phase::Cancelled => PHASES[5].1,
        })
    }

    fn take(value: &Value) -> Result<Self, String> {
        let named = value.as_str().unwrap_or_default();
        let found = PHASES.iter().find(|(_, name)| *name == named);
        found.map(|(phase, _)| *phase).ok_or_else(|| {
            "phase must be running, parked, compensating, completed, failed or cancelled"
                .to_string()
        })
    }
}

impl Wire for Waiting {
    fn put(&self) -> Value {
        let kind = |name: &str| ("type", string(name));
        match self {
            Waiting::Ready => object(vec![kind("ready")]),
            Waiting::Step => object(vec![kind("step")]),
            Waiting::Timer(at) => object(vec![kind("timer"), ("at", signed(*at))]),
            Waiting::Signal(name) => object(vec![kind("signal"), ("name", string(name))]),
            Waiting::Child(run) => object(vec![kind("child"), ("run", string(run))]),
            Waiting::Join => object(vec![kind("join")]),
        }
    }

    fn take(value: &Value) -> Result<Self, String> {
        let kind = value
            .get("type")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let known: &[&str] = match kind {
            "ready" | "step" | "join" => &["type"],
            "timer" => &["type", "at"],
            "signal" => &["type", "name"],
            "child" => &["type", "run"],
            _ => {
                return Err(
                    "waiting.type must be ready, step, timer, signal, child or join".to_string(),
                );
            }
        };
        let fields = Fields::of(value, &format!("waiting ({kind})"), known)?;
        Ok(match kind {
            "ready" => Waiting::Ready,
            "step" => Waiting::Step,
            "join" => Waiting::Join,
            "timer" => Waiting::Timer(fields.time("at")?),
            "signal" => Waiting::Signal(fields.name("name")?),
            _ => Waiting::Child(fields.name("run")?),
        })
    }
}

impl Wire for Token {
    fn put(&self) -> Value {
        object(vec![
            ("node", string(&self.node)),
            ("visit", unsigned(u64::from(self.visit))),
            ("attempt", unsigned(u64::from(self.attempt))),
            ("waiting", self.waiting.put()),
        ])
    }

    fn take(value: &Value) -> Result<Self, String> {
        let fields = Fields::of(value, "token", &TOKEN)?;
        Ok(Token {
            node: fields.name("node")?,
            visit: fields.count("visit")?,
            attempt: fields.count("attempt")?,
            waiting: Waiting::take(fields.required("waiting")?)?,
        })
    }
}

impl Wire for Status {
    fn put(&self) -> Value {
        object(vec![
            ("run", string(&self.run)),
            ("workflow", string(&self.workflow)),
            ("version", unsigned(u64::from(self.version))),
            ("phase", self.phase.put()),
            ("state", self.state.clone()),
            ("tokens", self.tokens.put()),
            ("transitions", unsigned(self.transitions)),
        ])
    }

    fn take(value: &Value) -> Result<Self, String> {
        let fields = Fields::of(value, "status", &STATUS)?;
        let tokens = fields.list_or("tokens")?.iter().map(Token::take);
        Ok(Status {
            run: fields.name("run")?,
            workflow: fields.name("workflow")?,
            version: fields.count("version")?,
            phase: Phase::take(fields.required("phase")?)?,
            state: fields.value("state")?,
            tokens: tokens.collect::<Result<_, _>>()?,
            transitions: fields.whole("transitions")?,
        })
    }
}
