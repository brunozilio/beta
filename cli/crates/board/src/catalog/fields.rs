use json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Text,
    Whole,
    Flag,
    Texts,
    Pick(&'static [&'static str]),
    Shape(&'static str),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    Path,
    Query,
    Body,
}

#[derive(Debug, Clone, Copy)]
pub struct Field {
    pub name: &'static str,
    pub kind: Kind,
    pub place: Place,
    pub needed: bool,
    pub about: &'static str,
}

pub const TASK: Field = Field {
    name: "id",
    kind: Kind::Text,
    place: Place::Path,
    needed: true,
    about: "The task's id, from list_tasks",
};

pub const SQUAD: Field = Field {
    name: "id",
    kind: Kind::Text,
    place: Place::Path,
    needed: true,
    about: "The squad's id, from list_squads",
};

pub const fn must(name: &'static str, kind: Kind, about: &'static str) -> Field {
    Field {
        name,
        kind,
        place: Place::Body,
        needed: true,
        about,
    }
}

pub const fn may(name: &'static str, kind: Kind, about: &'static str) -> Field {
    Field {
        needed: false,
        ..must(name, kind, about)
    }
}

pub const fn query(name: &'static str, kind: Kind, about: &'static str) -> Field {
    Field {
        place: Place::Query,
        ..may(name, kind, about)
    }
}

fn typed(kind: &str) -> Vec<(String, Value)> {
    vec![("type".to_string(), Value::String(kind.to_string()))]
}

impl Kind {
    fn schema(self) -> Vec<(String, Value)> {
        match self {
            Kind::Text => typed("string"),
            Kind::Whole => typed("integer"),
            Kind::Flag => typed("boolean"),
            Kind::Texts => {
                let mut made = typed("array");
                made.push(("items".to_string(), Value::Object(typed("string"))));
                made
            }
            Kind::Pick(options) => {
                let mut made = typed("string");
                let options = options
                    .iter()
                    .map(|each| Value::String((*each).to_string()));
                made.push(("enum".to_string(), Value::Array(options.collect())));
                made
            }
            Kind::Shape(written) => match json::parse(written) {
                Ok(Value::Object(fields)) => fields,
                _ => typed("object"),
            },
        }
    }

    pub fn fits(self, given: &Value) -> Result<(), String> {
        let fine = match (self, given) {
            (Kind::Text, Value::String(_)) | (Kind::Flag, Value::Bool(_)) => true,
            (Kind::Whole, Value::Number(given)) => given.fract() == 0.0,
            (Kind::Texts, Value::Array(all)) => all.iter().all(|each| each.as_str().is_some()),
            (Kind::Pick(options), Value::String(given)) => options.contains(&given.as_str()),
            (Kind::Shape(_), given) => *given != Value::Null,
            _ => false,
        };
        fine.then_some(()).ok_or_else(|| match self {
            Kind::Text => "send it as text".to_string(),
            Kind::Whole => "send it as a whole number".to_string(),
            Kind::Flag => "send it as true or false".to_string(),
            Kind::Texts => "send it as a list of texts".to_string(),
            Kind::Pick(options) => format!("choose one of {}", options.join(", ")),
            Kind::Shape(_) => "it cannot be null".to_string(),
        })
    }
}

pub fn schema(fields: &[Field]) -> Value {
    let each = |field: &Field| {
        let mut made = field.kind.schema();
        let about = Value::String(field.about.to_string());
        made.push(("description".to_string(), about));
        (field.name.to_string(), Value::Object(made))
    };
    let needed = fields.iter().filter(|field| field.needed);
    let needed = needed.map(|field| Value::String(field.name.to_string()));
    let mut made = typed("object");
    made.push((
        "properties".to_string(),
        Value::Object(fields.iter().map(each).collect()),
    ));
    made.push(("required".to_string(), Value::Array(needed.collect())));
    made.push(("additionalProperties".to_string(), Value::Bool(false)));
    Value::Object(made)
}

#[cfg(test)]
mod tests;
