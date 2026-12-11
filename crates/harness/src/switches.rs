use json::Value;
use sdk::Reminder;

pub const REMINDERS: &str = "reminders";

pub fn reminded(setting: Option<&Value>, name: &str) -> bool {
    match setting {
        Some(Value::Bool(false)) => false,
        Some(Value::Object(fields)) => !fields
            .iter()
            .any(|(key, value)| key == name && *value == Value::Bool(false)),
        _ => true,
    }
}

pub(crate) fn heard<'p>(
    reminders: &'p [Box<dyn Reminder>],
    setting: Option<&Value>,
) -> Vec<&'p dyn Reminder> {
    let on = reminders
        .iter()
        .filter(|reminder| reminded(setting, reminder.name()));
    on.map(|reminder| reminder.as_ref()).collect()
}

pub(crate) fn switched(
    setting: Option<&Value>,
    names: &[&str],
    name: &str,
    on: bool,
) -> Option<Value> {
    let silent = |each: &&str| {
        if *each == name {
            !on
        } else {
            !reminded(setting, each)
        }
    };
    let off: Vec<&str> = names.iter().copied().filter(silent).collect();
    if off.is_empty() {
        return None;
    }
    if off.len() == names.len() {
        return Some(Value::Bool(false));
    }
    let fields = off
        .iter()
        .map(|each| (each.to_string(), Value::Bool(false)));
    Some(Value::Object(fields.collect()))
}

pub fn reminder_problems(setting: Option<&Value>, names: &[&str]) -> Vec<String> {
    let fields = match setting {
        None | Some(Value::Bool(_)) => return Vec::new(),
        Some(Value::Object(fields)) => fields,
        Some(_) => {
            return vec![format!(
                "ignored `{REMINDERS}` in config.json: give false to turn every reminder off, or an object such as {{\"verify\": false}}"
            )];
        }
    };
    let wrong = |(key, value): &(String, Value)| {
        if !names.contains(&key.as_str()) {
            return Some(format!(
                "ignored `{key}` under `{REMINDERS}` in config.json: there is no reminder by that name; use one of: {}",
                names.join(", ")
            ));
        }
        (!matches!(value, Value::Bool(_))).then(|| {
            format!("ignored `{key}` under `{REMINDERS}` in config.json: give true or false")
        })
    };
    fields.iter().filter_map(wrong).collect()
}

#[cfg(test)]
mod tests {
    use super::{reminded, reminder_problems, switched};
    use json::Value;

    const NAMES: [&str; 3] = ["verify", "todo", "meter"];

    fn parsed(text: &str) -> Value {
        json::parse(text).unwrap()
    }

    #[test]
    fn every_reminder_speaks_unless_the_setting_turns_it_or_all_of_them_off() {
        assert!(reminded(None, "verify"));
        assert!(reminded(Some(&Value::Bool(true)), "verify"));
        assert!(!reminded(Some(&Value::Bool(false)), "verify"));
        let some = parsed(r#"{"verify":false,"todo":true}"#);
        assert!(!reminded(Some(&some), "verify"));
        assert!(reminded(Some(&some), "todo"));
        assert!(reminded(Some(&some), "meter"));
    }

    #[test]
    fn switching_one_keeps_the_others_and_ends_with_the_shortest_setting() {
        assert_eq!(switched(None, &NAMES, "todo", true), None);
        let one = switched(None, &NAMES, "todo", false);
        assert_eq!(
            one.as_ref().map(Value::to_json).as_deref(),
            Some(r#"{"todo":false}"#)
        );
        assert_eq!(switched(one.as_ref(), &NAMES, "todo", true), None);
        let all = Value::Bool(false);
        let back = switched(Some(&all), &NAMES, "meter", true);
        assert_eq!(
            back.as_ref().map(Value::to_json).as_deref(),
            Some(r#"{"verify":false,"todo":false}"#)
        );
        assert_eq!(switched(back.as_ref(), &NAMES, "meter", false), Some(all));
    }

    #[test]
    fn an_unknown_name_or_a_wrong_value_is_named_with_what_to_write() {
        assert!(reminder_problems(None, &NAMES).is_empty());
        assert!(reminder_problems(Some(&Value::Bool(false)), &NAMES).is_empty());
        let wrong = parsed(r#"{"verfy":false,"todo":"no","meter":false}"#);
        let problems = reminder_problems(Some(&wrong), &NAMES);
        assert_eq!(problems.len(), 2, "{problems:?}");
        assert!(problems[0].contains("`verfy`") && problems[0].contains("verify, todo, meter"));
        assert!(problems[1].contains("`todo`") && problems[1].contains("true or false"));
        let shape = reminder_problems(Some(&Value::Array(Vec::new())), &NAMES);
        assert!(shape[0].contains("give false"), "{shape:?}");
    }
}
