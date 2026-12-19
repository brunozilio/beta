use harness::workflow::Start;
use json::Value;
use sdk::workflow::fields::Fields;

pub(crate) const RUN_LIMIT: usize = 256;
const ALLOWED: &[u8] = b"-_.:@/";

pub(crate) fn run_id(value: &Value, what: &str) -> Result<String, String> {
    let Some(run) = value.as_str() else {
        return Err(format!("{what} must be a text, the run's id"));
    };
    if run.is_empty() || run.len() > RUN_LIMIT {
        return Err(format!(
            "{what} must hold 1 to {RUN_LIMIT} bytes; it holds {}",
            run.len()
        ));
    }
    let fits = |byte: u8| byte.is_ascii_alphanumeric() || ALLOWED.contains(&byte);
    if !run.bytes().all(fits) {
        return Err(format!(
            "{what} may hold only letters, digits and - _ . : @ /; choose another id"
        ));
    }
    if run
        .split('/')
        .any(|part| part.is_empty() || part == "." || part == "..")
    {
        return Err(format!(
            "{what} has an empty, . or .. part between slashes; choose another id"
        ));
    }
    Ok(run.to_string())
}

fn run_of(fields: &Fields) -> Result<String, String> {
    run_id(fields.required("run")?, &fields.inner("run"))
}

pub(crate) fn run(params: &Value, method: &str) -> Result<String, String> {
    run_of(&Fields::of(params, method, &["run"])?)
}

pub(crate) fn start(params: &Value) -> Result<Start, String> {
    let fields = Fields::of(
        params,
        "run.start",
        &["workflow", "version", "run", "input"],
    )?;
    let version = fields.count_or("version")?;
    if version == Some(0) {
        return Err("run.start.version must be at least 1; leave it out to take the latest".into());
    }
    let run = fields.optional("run").map(|_| run_of(&fields));
    Ok(Start {
        workflow: fields.name("workflow")?,
        version,
        run: run.transpose()?,
        input: fields.raw("input").cloned().unwrap_or(Value::Null),
    })
}

pub(crate) struct Signal {
    pub(crate) run: String,
    pub(crate) name: String,
    pub(crate) payload: Value,
}

pub(crate) fn signal(params: &Value) -> Result<Signal, String> {
    let fields = Fields::of(params, "run.signal", &["run", "name", "payload"])?;
    Ok(Signal {
        run: run_of(&fields)?,
        name: fields.name("name")?,
        payload: fields.raw("payload").cloned().unwrap_or(Value::Null),
    })
}

pub(crate) fn cancel(params: &Value) -> Result<(String, Option<String>), String> {
    let fields = Fields::of(params, "run.cancel", &["run", "reason"])?;
    Ok((run_of(&fields)?, fields.text_or("reason")?))
}

#[cfg(test)]
mod tests;
