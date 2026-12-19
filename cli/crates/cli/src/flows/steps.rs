use builtin::workflows::{Action, Kind, filled};
use json::Value;
use std::io::Read;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

const KEPT: usize = 64 * 1024;
const POLL: Duration = Duration::from_millis(100);

pub struct Place<'a> {
    pub program: &'a str,
    pub folder: &'a str,
    pub trusted: bool,
}

pub struct Call<'a> {
    pub run: &'a str,
    pub node: &'a str,
    pub input: &'a Value,
    pub state: &'a Value,
    pub timeout_ms: Option<u64>,
}

pub fn variable(suffix: &str) -> String {
    sys::brand::variable(&format!("WORKFLOW_{suffix}"))
}

fn tail(text: String) -> String {
    if text.len() <= KEPT {
        return text;
    }
    let mut start = text.len() - KEPT;
    while !text.is_char_boundary(start) {
        start += 1;
    }
    text[start..].to_string()
}

fn drained(stream: Option<impl Read + Send + 'static>) -> thread::JoinHandle<String> {
    thread::spawn(move || {
        let mut text = String::new();
        if let Some(mut stream) = stream {
            let mut bytes = Vec::new();
            let _ = stream.read_to_end(&mut bytes);
            text = String::from_utf8_lossy(&bytes).into_owned();
        }
        text
    })
}

fn ran(mut command: Command, timeout_ms: Option<u64>) -> Result<(i32, String, String), String> {
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|problem| format!("cannot start the step: {problem}"))?;
    let (out, err) = (drained(child.stdout.take()), drained(child.stderr.take()));
    let deadline = timeout_ms.map(|ms| Instant::now() + Duration::from_millis(ms));
    let status = loop {
        if let Some(status) = child.try_wait().map_err(|problem| problem.to_string())? {
            break status;
        }
        if deadline.is_some_and(|deadline| Instant::now() >= deadline) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(format!(
                "the step ran past its {} ms and was stopped",
                timeout_ms.unwrap_or_default()
            ));
        }
        thread::sleep(POLL);
    };
    let out = out.join().unwrap_or_default();
    let err = err.join().unwrap_or_default();
    Ok((status.code().unwrap_or(-1), tail(out), tail(err)))
}

fn object(fields: Vec<(&str, Value)>) -> Value {
    let fields = fields
        .into_iter()
        .map(|(key, value)| (key.to_string(), value));
    Value::Object(fields.collect())
}

pub fn failure(message: &str, fatal: bool) -> Value {
    object(vec![(
        "failure",
        object(vec![
            ("message", Value::String(message.to_string())),
            ("fatal", Value::Bool(fatal)),
        ]),
    )])
}

fn command(action: &Action, place: &Place, call: &Call) -> Command {
    if let Kind::Run(line) = &action.kind {
        let mut command = Command::new("sh");
        command
            .arg("-c")
            .arg(line)
            .env(variable("INPUT"), call.input.to_json())
            .env(variable("STATE"), call.state.to_json())
            .env(variable("RUN"), call.run)
            .env(variable("STEP"), call.node);
        command.current_dir(place.folder);
        return command;
    }
    let prompt = filled(&action.prompt, call.state);
    let mut command = Command::new(place.program);
    let prompt = match &action.kind {
        Kind::Skill(skill) => format!("Use the {skill} skill.\n\n{prompt}"),
        _ => prompt,
    };
    command
        .arg("-p")
        .arg(prompt)
        .arg("--permission-mode")
        .arg(&action.mode);
    if let Kind::Agent(agent) = &action.kind {
        command.arg("--agent").arg(agent);
    }
    if place.trusted {
        command.arg("--trust-workspace");
    }
    command.current_dir(place.folder);
    command
}

fn answered(action: &Action, (status, out, err): (i32, String, String)) -> Value {
    let shown = |text: &str| Value::String(text.trim_end().to_string());
    match (&action.kind, status) {
        (Kind::Run(_), 0) => object(vec![(
            "output",
            object(vec![
                ("status", Value::Number(0.0)),
                ("output", shown(&out)),
            ]),
        )]),
        (Kind::Run(_), code) => {
            let said = format!("{out}{err}");
            failure(
                &format!("the command ended with {code}: {}", said.trim_end()),
                false,
            )
        }
        (_, 0) => object(vec![("output", object(vec![("text", shown(&out))]))]),
        (_, code) => failure(
            &format!("the agent ended with {code}: {}", err.trim_end()),
            false,
        ),
    }
}

pub fn run(action: &Action, place: &Place, call: &Call) -> Value {
    match ran(command(action, place, call), call.timeout_ms) {
        Ok(done) => answered(action, done),
        Err(problem) => failure(&problem, false),
    }
}

#[cfg(test)]
mod tests;
