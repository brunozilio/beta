use crate::machine::Machine;
use json::Value;
use sdk::workflow::fields::{Fields, object, string, unsigned};
use sdk::workflow::hook::BUILT_IN;
use telemetry::workflow::Telemetry;

pub const PROTOCOL: u64 = 1;
pub(crate) const GRACE: u64 = 10_000;
pub(crate) const LONGEST_GRACE: u64 = 600_000;

const HELLO: [&str; 5] = ["protocol", "listens", "telemetry", "breakers", "grace"];
const LISTEN: [&str; 2] = ["event", "steps"];
const TELEMETRY: [&str; 3] = ["endpoint", "headers", "attributes"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Listen {
    pub(crate) event: String,
    pub(crate) steps: Option<Vec<String>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Hello {
    pub(crate) listens: Vec<Listen>,
    pub(crate) telemetry: Option<Telemetry>,
    pub(crate) breakers: bool,
    pub(crate) grace: u64,
}

impl Hello {
    pub(crate) fn take(params: &Value) -> Result<Hello, String> {
        let fields = Fields::of(params, "hello", &HELLO)?;
        let protocol = fields.whole("protocol")?;
        if protocol != PROTOCOL {
            return Err(format!(
                "the channel speaks protocol {protocol} and this engine speaks {PROTOCOL}; use the SDK made for this engine"
            ));
        }
        let mut listens: Vec<Listen> = Vec::new();
        for (index, item) in fields.list_or("listens")?.iter().enumerate() {
            let listen = listen(item, &format!("hello.listens[{index}]"))?;
            if listens.iter().any(|held| held.event == listen.event) {
                return Err(format!(
                    "hello.listens names {} twice; list each event once, with every step it keeps to",
                    listen.event
                ));
            }
            listens.push(listen);
        }
        let telemetry = fields.optional("telemetry").map(telemetry_of);
        let grace = fields.whole_or("grace")?.unwrap_or(GRACE);
        if grace > LONGEST_GRACE {
            return Err(format!(
                "hello.grace is {grace} ms; give from 0 to {LONGEST_GRACE} ms, or leave it out for {GRACE}"
            ));
        }
        Ok(Hello {
            listens,
            telemetry: telemetry.transpose()?,
            breakers: fields.flag_or("breakers")?.unwrap_or(false),
            grace,
        })
    }
}

fn listen(item: &Value, what: &str) -> Result<Listen, String> {
    let (event, steps) = match item {
        Value::String(_) => (sdk::workflow::fields::name(item, what)?, None),
        _ => {
            let fields = Fields::of(item, what, &LISTEN)?;
            let steps = fields.optional("steps").map(|_| fields.names("steps"));
            (fields.name("event")?, steps.transpose()?)
        }
    };
    if !BUILT_IN.contains(&event.as_str()) {
        return Err(format!(
            "{what} names the event {event}, which the engine never fires; use one of: {}",
            BUILT_IN.join(", ")
        ));
    }
    Ok(Listen { event, steps })
}

fn telemetry_of(given: &Value) -> Result<Telemetry, String> {
    let fields = Fields::of(given, "hello.telemetry", &TELEMETRY)?;
    Telemetry::new(
        &fields.text("endpoint")?,
        texts(&fields, "headers")?,
        texts(&fields, "attributes")?,
    )
}

fn texts(fields: &Fields, key: &str) -> Result<Vec<(String, String)>, String> {
    let pairs = fields.attributes(key)?.into_iter();
    let text = |(name, value): (String, Value)| {
        let what = format!("{}.{name}", fields.inner(key));
        sdk::workflow::fields::text(&value, &what).map(|text| (name, text))
    };
    pairs.map(text).collect()
}

pub(crate) fn welcome(machine: &Machine) -> Value {
    let engine = object(vec![
        ("name", string(&machine.engine.name)),
        ("version", string(&machine.engine.version)),
        ("build", string(&machine.engine.build)),
    ]);
    object(vec![
        ("protocol", unsigned(PROTOCOL)),
        ("engine", engine),
        ("home", string(&machine.home)),
    ])
}

#[cfg(test)]
mod tests;
