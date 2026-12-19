use crate::workflow::definition::{At, Case, Join, Kind, Node};
use crate::workflow::expr::{Condition, check_path};
use crate::workflow::fields::{Fields, object, signed, string, strings, unsigned};
use crate::workflow::policy::Policy;
use json::Value;

const KINDS: [&str; 7] = [
    "step", "parallel", "branch", "sleep", "until", "signal", "sub",
];
const CASE: [&str; 2] = ["when", "to"];

fn known(kind: &str) -> &'static [&'static str] {
    match kind {
        "step" => &["id", "kind", "next", "policy", "undo", "on_error"],
        "parallel" => &["id", "kind", "next", "branches", "join"],
        "branch" => &["id", "kind", "cases", "otherwise"],
        "sleep" => &["id", "kind", "next", "duration"],
        "until" => &["id", "kind", "next", "at"],
        "signal" => &["id", "kind", "next", "name", "timeout"],
        _ => &["id", "kind", "next", "workflow", "version", "on_error"],
    }
}

pub(super) fn node(value: &Value, what: &str) -> Result<Node, String> {
    let kind = value
        .get("kind")
        .and_then(Value::as_str)
        .unwrap_or_default();
    if !KINDS.contains(&kind) {
        let given = value.get("kind").map(Value::to_json);
        let given = given.unwrap_or_else(|| "nothing".to_string());
        return Err(format!(
            "{what} has the kind {given}; use one of: {}",
            KINDS.join(", ")
        ));
    }
    let fields = Fields::of(value, what, known(kind))?;
    let id = fields.name("id")?;
    let next = fields.name_or("next")?;
    let kind = match kind {
        "step" => step(&fields)?,
        "parallel" => parallel(&fields)?,
        "branch" => branch(&fields)?,
        "sleep" => Kind::Sleep {
            duration: fields.duration("duration")?,
        },
        "until" => until(&fields)?,
        "signal" => Kind::Signal {
            name: fields.name("name")?,
            timeout: fields.duration_or("timeout")?,
        },
        _ => sub(&fields)?,
    };
    Ok(Node { id, kind, next })
}

fn step(fields: &Fields) -> Result<Kind, String> {
    let policy = fields.optional("policy");
    let policy = policy.map(|policy| {
        Policy::from_json(policy).map_err(|error| format!("{}: {error}", fields.what()))
    });
    Ok(Kind::Step {
        policy: policy.transpose()?.unwrap_or_default(),
        undo: fields.name_or("undo")?,
        on_error: fields.name_or("on_error")?,
    })
}

fn parallel(fields: &Fields) -> Result<Kind, String> {
    let branches = fields.names("branches")?;
    if branches.is_empty() {
        return Err(format!("{} needs at least one branch", fields.what()));
    }
    let join = match fields.optional("join") {
        None => Join::All,
        Some(join) => read_join(join, &fields.inner("join"))?,
    };
    Ok(Kind::Parallel { branches, join })
}

fn read_join(value: &Value, what: &str) -> Result<Join, String> {
    match value.as_str() {
        Some("all") => return Ok(Join::All),
        Some("any") => return Ok(Join::Any),
        _ => {}
    }
    let wrong = format!("{what} must be \"all\", \"any\" or {{ \"count\": n }}");
    if value.as_object().is_none() {
        return Err(wrong);
    }
    let fields = Fields::of(value, what, &["count"])?;
    let count = fields.count("count")?;
    if count == 0 {
        return Err(format!("{what}.count must be at least 1"));
    }
    Ok(Join::Count(count))
}

fn branch(fields: &Fields) -> Result<Kind, String> {
    let listed = fields.list("cases")?;
    if listed.is_empty() {
        return Err(format!(
            "{} needs at least one case; use a step's next to go on without one",
            fields.what()
        ));
    }
    let numbered = listed.iter().enumerate();
    let cases = numbered
        .map(|(index, case)| read_case(case, &format!("{}[{index}]", fields.inner("cases"))))
        .collect::<Result<Vec<Case>, String>>()?;
    Ok(Kind::Branch {
        cases,
        otherwise: fields.name_or("otherwise")?,
    })
}

fn read_case(value: &Value, what: &str) -> Result<Case, String> {
    let fields = Fields::of(value, what, &CASE)?;
    let when = Condition::from_json(fields.required("when")?);
    Ok(Case {
        when: when.map_err(|error| format!("{what}.when: {error}"))?,
        to: fields.name("to")?,
    })
}

fn until(fields: &Fields) -> Result<Kind, String> {
    let at = fields.required("at")?;
    let what = fields.inner("at");
    let at = match at {
        Value::String(path) => {
            check_path(path).map_err(|error| format!("{what}: {error}"))?;
            At::Path(path.clone())
        }
        _ => At::Time(fields.time("at")?),
    };
    Ok(Kind::Until { at })
}

fn sub(fields: &Fields) -> Result<Kind, String> {
    let version = fields.count("version")?;
    if version == 0 {
        return Err(format!("{} must be at least 1", fields.inner("version")));
    }
    Ok(Kind::Sub {
        workflow: fields.name("workflow")?,
        version,
        on_error: fields.name_or("on_error")?,
    })
}

pub(super) fn fields(kind: &Kind) -> Vec<(String, Value)> {
    let fields = match kind {
        Kind::Step {
            policy,
            undo,
            on_error,
        } => {
            let mut fields = vec![("policy", policy.to_json())];
            fields.extend(undo.as_deref().map(|undo| ("undo", string(undo))));
            fields.extend(on_error.as_deref().map(|to| ("on_error", string(to))));
            fields
        }
        Kind::Parallel { branches, join } => {
            vec![("branches", strings(branches)), ("join", join_json(*join))]
        }
        Kind::Branch { cases, otherwise } => {
            let cases = cases.iter().map(case_json).collect();
            let mut fields = vec![("cases", Value::Array(cases))];
            fields.extend(otherwise.as_deref().map(|to| ("otherwise", string(to))));
            fields
        }
        Kind::Sleep { duration } => vec![("duration", unsigned(*duration))],
        Kind::Until { at: At::Time(at) } => vec![("at", signed(*at))],
        Kind::Until { at: At::Path(path) } => vec![("at", string(path))],
        Kind::Signal { name, timeout } => {
            let mut fields = vec![("name", string(name))];
            fields.extend(timeout.map(|timeout| ("timeout", unsigned(timeout))));
            fields
        }
        Kind::Sub {
            workflow,
            version,
            on_error,
        } => {
            let mut fields = vec![
                ("workflow", string(workflow)),
                ("version", unsigned(u64::from(*version))),
            ];
            fields.extend(on_error.as_deref().map(|to| ("on_error", string(to))));
            fields
        }
    };
    let owned = fields
        .into_iter()
        .map(|(key, value)| (key.to_string(), value));
    owned.collect()
}

fn join_json(join: Join) -> Value {
    match join {
        Join::All => string("all"),
        Join::Any => string("any"),
        Join::Count(count) => object(vec![("count", unsigned(u64::from(count)))]),
    }
}

fn case_json(case: &Case) -> Value {
    object(vec![
        ("when", case.when.to_json()),
        ("to", string(&case.to)),
    ])
}
