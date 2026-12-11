use super::rpc::{object, string, text};
use json::Value;
use sdk::Front;
use sdk::Question;
use sdk::ports::Clock;

const HEADER: usize = 12;
const DONE: &str = "Done";
const DECLINE: &str = "Decline";
const YES: &str = "Yes";
const NO: &str = "No";

pub struct Person<'a> {
    pub front: &'a dyn Front,
    pub clock: &'a dyn Clock,
    pub who: &'a str,
}

enum Kind {
    Text,
    Number { whole: bool },
    Flag,
    One(Vec<(String, String)>),
    Many(Vec<(String, String)>),
}

struct Field {
    key: String,
    kind: Kind,
    header: String,
    text: String,
    required: bool,
}

pub fn answered(person: &Person, requests: &Value) -> Result<Value, String> {
    let mut answers = Vec::new();
    for (key, request) in requests.as_object().unwrap_or_default() {
        let params = request.get("params").unwrap_or(&Value::Null);
        let answer = match text(request, "method") {
            "elicitation/create" => elicited(person, params),
            other => {
                return Err(format!(
                    "{} asked for {other}, which this program does not offer",
                    person.who
                ));
            }
        };
        answers.push((key.clone(), answer));
    }
    Ok(Value::Object(answers))
}

fn action(name: &str, content: Option<Value>) -> Value {
    let mut fields = vec![("action", string(name))];
    if let Some(content) = content {
        fields.push(("content", content));
    }
    object(fields)
}

fn elicited(person: &Person, params: &Value) -> Value {
    if !person.front.attended() {
        return action("decline", None);
    }
    match text(params, "mode") {
        "url" => linked(person, params),
        _ => form(person, params),
    }
}

fn choice(label: &str, about: &str) -> (String, String) {
    (label.to_string(), about.to_string())
}

fn linked(person: &Person, params: &Value) -> Value {
    let url = text(params, "url");
    if !url.starts_with("https://") && !url.starts_with("http://localhost") {
        return action("decline", None);
    }
    let asked = format!(
        "{} asks: {}\nOpen {url} in your browser, then choose {DONE}.",
        person.who,
        text(params, "message")
    );
    let choices = [
        choice(DONE, "I opened the page"),
        choice(DECLINE, "Do not go on"),
    ];
    let question = Question {
        header: person.who,
        text: &asked,
        choices: &choices,
        multi: false,
    };
    let picked = person.front.ask(&[question]).unwrap_or_default();
    match picked
        .first()
        .and_then(|picks| picks.first())
        .map(String::as_str)
    {
        Some(DONE) => action("accept", None),
        _ => action("decline", None),
    }
}

fn options(schema: &Value) -> Vec<(String, String)> {
    let listed = schema.get("enum").and_then(Value::as_array);
    if let Some(values) = listed {
        let values = values.iter().filter_map(Value::as_str);
        return values.map(|value| choice(value, "")).collect();
    }
    let any = schema.get("oneOf").or_else(|| schema.get("anyOf"));
    let consts = any.and_then(Value::as_array).unwrap_or_default().iter();
    let labelled = consts.filter_map(|each| {
        let value = each.get("const")?.as_str()?;
        let title = text(each, "title");
        Some(choice(if title.is_empty() { value } else { title }, value))
    });
    labelled.collect()
}

fn kind(schema: &Value) -> Kind {
    match text(schema, "type") {
        "number" => Kind::Number { whole: false },
        "integer" => Kind::Number { whole: true },
        "boolean" => Kind::Flag,
        "array" => Kind::Many(options(schema.get("items").unwrap_or(&Value::Null))),
        _ => match options(schema) {
            listed if listed.is_empty() => Kind::Text,
            listed => Kind::One(listed),
        },
    }
}

fn fields(schema: &Value) -> Vec<Field> {
    let required = schema.get("required").and_then(Value::as_array);
    let required: Vec<&str> = required
        .unwrap_or_default()
        .iter()
        .filter_map(Value::as_str)
        .collect();
    let properties = schema.get("properties").and_then(Value::as_object);
    let each = properties
        .unwrap_or_default()
        .iter()
        .map(|(key, property)| {
            let title = match text(property, "title") {
                "" => key.as_str(),
                title => title,
            };
            let about = match text(property, "description") {
                "" => title,
                about => about,
            };
            Field {
                key: key.clone(),
                kind: kind(property),
                header: title.chars().take(HEADER).collect(),
                text: about.to_string(),
                required: required.contains(&key.as_str()),
            }
        });
    each.collect()
}

fn offered(field: &Field) -> (Vec<(String, String)>, bool) {
    match &field.kind {
        Kind::Flag => (vec![choice(YES, ""), choice(NO, "")], false),
        Kind::One(listed) => (listed.clone(), false),
        Kind::Many(listed) => (listed.clone(), true),
        Kind::Text | Kind::Number { .. } => (Vec::new(), false),
    }
}

fn value_of(listed: &[(String, String)], picked: &str) -> Value {
    let found = listed.iter().find(|(label, _)| label == picked);
    let value = found.map(|(label, value)| if value.is_empty() { label } else { value });
    string(value.map_or(picked, String::as_str))
}

fn read(field: &Field, picks: &[String]) -> Option<Value> {
    let first = picks.first()?.trim();
    if first.is_empty() {
        return None;
    }
    match &field.kind {
        Kind::Text => Some(string(first)),
        Kind::Number { whole } => {
            let number = first.parse::<f64>().ok()?;
            (!whole || number.fract() == 0.0).then_some(Value::Number(number))
        }
        Kind::Flag => Some(Value::Bool(first == YES)),
        Kind::One(listed) => Some(value_of(listed, first)),
        Kind::Many(listed) => Some(Value::Array(
            picks.iter().map(|pick| value_of(listed, pick)).collect(),
        )),
    }
}

fn form(person: &Person, params: &Value) -> Value {
    let schema = params.get("requestedSchema").unwrap_or(&Value::Null);
    let fields = fields(schema);
    if fields.is_empty() {
        return action("decline", None);
    }
    let offered: Vec<(Vec<(String, String)>, bool)> = fields.iter().map(offered).collect();
    let opening = format!("{} asks: {}", person.who, text(params, "message"));
    let texts: Vec<String> = fields
        .iter()
        .enumerate()
        .map(|(at, field)| match at {
            0 => format!("{opening}\n{}", field.text),
            _ => field.text.clone(),
        })
        .collect();
    let questions: Vec<Question> = fields
        .iter()
        .zip(&offered)
        .zip(&texts)
        .map(|((field, (choices, multi)), text)| Question {
            header: &field.header,
            text,
            choices,
            multi: *multi,
        })
        .collect();
    let Some(picked) = person.front.ask(&questions) else {
        return action("cancel", None);
    };
    let mut content = Vec::new();
    for (at, field) in fields.iter().enumerate() {
        match read(field, picked.get(at).map_or(&[][..], Vec::as_slice)) {
            Some(value) => content.push((field.key.clone(), value)),
            None if field.required => return action("cancel", None),
            None => {}
        }
    }
    action("accept", Some(Value::Object(content)))
}

#[cfg(test)]
mod tests {
    use super::super::tests::{Answering, answering};
    use super::*;
    use testkit::Fixed;

    fn asked(front: &Answering, requests: &str) -> String {
        let person = Person {
            front,
            clock: &Fixed,
            who: "docs",
        };
        let requests = json::parse(requests).unwrap();
        answered(&person, &requests).unwrap().to_json()
    }

    const FORM: &str = r#"{"who":{"method":"elicitation/create","params":{"mode":"form","message":"Who runs it?",
        "requestedSchema":{"type":"object","required":["name"],"properties":{
            "name":{"type":"string","title":"Name"},
            "count":{"type":"integer"},
            "urgent":{"type":"boolean"},
            "level":{"type":"string","oneOf":[{"const":"p1","title":"Page now"},{"const":"p3"}]},
            "tags":{"type":"array","items":{"enum":["a","b"]}}}}}}}"#;

    #[test]
    fn a_form_becomes_one_question_per_field_and_the_answers_take_the_types_asked() {
        let front = answering(Some(&[
            &["Ana"],
            &["3"],
            &["Yes"],
            &["Page now"],
            &["a", "b"],
        ]));
        assert_eq!(
            asked(&front, FORM),
            r#"{"who":{"action":"accept","content":{"name":"Ana","count":3,"urgent":true,"level":"p1","tags":["a","b"]}}}"#
        );
        let questions = front.asked.lock().unwrap();
        assert!(questions[0].0.starts_with("docs asks: Who runs it?\nName"));
        assert_eq!(questions[3].1, ["Page now", "p3"]);
    }

    #[test]
    fn a_missing_required_answer_cancels_and_an_unattended_session_declines() {
        let front = answering(Some(&[&[], &["x"]]));
        assert!(asked(&front, FORM).contains(r#""action":"cancel""#));
        let mut away = answering(None);
        away.attended = false;
        assert!(asked(&away, FORM).contains(r#""action":"decline""#));
        assert!(away.asked.lock().unwrap().is_empty());
    }

    #[test]
    fn a_page_to_open_is_accepted_only_when_the_person_says_done_and_only_over_https() {
        let link = r#"{"k":{"method":"elicitation/create","params":{"mode":"url","message":"Add your key","url":"https://mcp.test/key"}}}"#;
        let accepted = r#"{"k":{"action":"accept"}}"#;
        let declined = r#"{"k":{"action":"decline"}}"#;
        assert_eq!(asked(&answering(Some(&[&["Done"]])), link), accepted);
        assert_eq!(asked(&answering(None), link), declined);
        let plain = link.replace("https://mcp.test", "http://mcp.test");
        assert_eq!(asked(&answering(Some(&[&["Done"]])), &plain), declined);
    }

    #[test]
    fn a_request_this_program_does_not_offer_is_an_error_that_names_it() {
        let front = answering(None);
        let person = Person {
            front: &front,
            clock: &Fixed,
            who: "docs",
        };
        let sampling = json::parse(r#"{"s":{"method":"sampling/createMessage","params":{}}}"#);
        let error = answered(&person, &sampling.unwrap()).unwrap_err();
        assert!(error.contains("sampling/createMessage"));
    }
}
