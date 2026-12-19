use super::{Condition, Op, check_path};
use crate::workflow::fields::{Fields, object, string};
use json::Value;

const KEYS: [&str; 6] = ["all", "any", "not", "path", "op", "value"];
const OPS: [(&str, Op); 8] = [
    ("eq", Op::Eq),
    ("ne", Op::Ne),
    ("lt", Op::Lt),
    ("le", Op::Le),
    ("gt", Op::Gt),
    ("ge", Op::Ge),
    ("in", Op::In),
    ("contains", Op::Contains),
];
const EXISTS: &str = "exists";
const DEEPEST: usize = 32;

impl Condition {
    pub fn from_json(value: &Value) -> Result<Condition, String> {
        read(value, "condition", 0)
    }

    pub fn to_json(&self) -> Value {
        match self {
            Condition::Compare { path, op, value } => object(vec![
                ("path", string(path)),
                ("op", string(op.name())),
                ("value", value.clone()),
            ]),
            Condition::Exists { path } => {
                object(vec![("path", string(path)), ("op", string(EXISTS))])
            }
            Condition::All(each) => object(vec![("all", list(each))]),
            Condition::Any(each) => object(vec![("any", list(each))]),
            Condition::Not(inner) => object(vec![("not", inner.to_json())]),
        }
    }
}

impl Op {
    pub fn name(self) -> &'static str {
        let found = OPS.iter().find(|(_, op)| *op == self);
        found.map(|(name, _)| *name).unwrap_or_default()
    }
}

fn list(each: &[Condition]) -> Value {
    Value::Array(each.iter().map(Condition::to_json).collect())
}

fn read(value: &Value, what: &str, depth: usize) -> Result<Condition, String> {
    if depth > DEEPEST {
        return Err(format!(
            "{what} nests deeper than {DEEPEST} levels; compute the rule in a step and test its output"
        ));
    }
    let fields = Fields::of(value, what, &KEYS)?;
    let given: Vec<&str> = KEYS.into_iter().filter(|key| fields.has(key)).collect();
    let joined = given
        .iter()
        .filter(|key| ["all", "any", "not"].contains(key));
    if joined.count() > 0 && given.len() > 1 {
        return Err(format!(
            "{what} mixes {}; give exactly one of all, any, not, or a path with an op",
            given.join(", ")
        ));
    }
    if fields.has("not") {
        let inner = read(fields.required("not")?, &fields.inner("not"), depth + 1)?;
        return Ok(Condition::Not(Box::new(inner)));
    }
    for key in ["all", "any"] {
        if fields.has(key) {
            let each = several(&fields, key, depth)?;
            let joined = if key == "all" {
                Condition::All(each)
            } else {
                Condition::Any(each)
            };
            return Ok(joined);
        }
    }
    compare(&fields)
}

fn several(fields: &Fields, key: &str, depth: usize) -> Result<Vec<Condition>, String> {
    let items = fields.list(key)?;
    if items.is_empty() {
        return Err(format!(
            "{} needs at least one condition",
            fields.inner(key)
        ));
    }
    let numbered = items.iter().enumerate();
    numbered
        .map(|(index, item)| read(item, &format!("{}[{index}]", fields.inner(key)), depth + 1))
        .collect()
}

fn compare(fields: &Fields) -> Result<Condition, String> {
    let what = fields.what();
    if !fields.has("path") {
        return Err(format!(
            "{what} needs \"path\" and \"op\", or one of all, any, not"
        ));
    }
    let path = fields.name("path")?;
    check_path(&path).map_err(|error| format!("{what}: {error}"))?;
    let op = fields.name("op")?;
    if op == EXISTS {
        if fields.has("value") {
            return Err(format!(
                "{what} tests that {path} exists, so it takes no \"value\"; remove it"
            ));
        }
        return Ok(Condition::Exists { path });
    }
    let Some((_, op)) = OPS.iter().find(|(name, _)| *name == op) else {
        return Err(format!(
            "{what} has the unknown op \"{op}\"; use eq, ne, lt, le, gt, ge, in, contains or exists"
        ));
    };
    let Some(value) = fields.raw("value").cloned() else {
        return Err(format!(
            "{what} needs \"value\", the literal to compare {path} with"
        ));
    };
    if *op == Op::In && value.as_array().is_none() {
        return Err(format!(
            "{what} uses in, so \"value\" must be a list of the values allowed"
        ));
    }
    Ok(Condition::Compare {
        path,
        op: *op,
        value,
    })
}
