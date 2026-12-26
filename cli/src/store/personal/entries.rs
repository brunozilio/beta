use json::Value;

const LISTED: &str = "connectors";

pub struct Entries {
    listed: bool,
    all: Vec<(String, Value)>,
}

pub fn fields(value: Option<Value>) -> Vec<(String, Value)> {
    match value {
        Some(Value::Object(fields)) => fields,
        _ => Vec::new(),
    }
}

pub fn named<'a>(all: &'a [(String, Value)], name: &str) -> Option<&'a Value> {
    all.iter()
        .find(|(each, _)| each == name)
        .map(|(_, value)| value)
}

impl Entries {
    pub fn none(kind: &str) -> Entries {
        Entries {
            listed: kind == LISTED,
            all: Vec::new(),
        }
    }

    pub fn read(config: &[(String, Value)], kind: &str) -> Entries {
        let all = match named(config, kind) {
            Some(Value::Object(all)) => all.clone(),
            Some(Value::Array(all)) => {
                let name = |each: &Value| Some(each.get("name")?.as_str()?.to_string());
                let each = all
                    .iter()
                    .filter_map(|each| Some((name(each)?, each.clone())));
                each.collect()
            }
            _ => Vec::new(),
        };
        Entries {
            all,
            ..Entries::none(kind)
        }
    }

    pub fn find(&self, name: &str) -> Option<&Value> {
        named(&self.all, name)
    }

    pub fn lay(&mut self, over: Entries) {
        for (name, value) in over.all {
            self.all.retain(|(each, _)| *each != name);
            self.all.push((name, value));
        }
    }

    pub fn keep(&mut self, mut fits: impl FnMut(&str, &Value) -> bool) {
        self.all.retain(|(name, value)| fits(name, value));
    }

    pub fn each(&self, mut seen: impl FnMut(&str, &Value)) {
        self.all.iter().for_each(|(name, value)| seen(name, value));
    }

    pub fn value(self) -> Value {
        match self.listed {
            true => Value::Array(self.all.into_iter().map(|(_, value)| value).collect()),
            false => Value::Object(self.all),
        }
    }
}
