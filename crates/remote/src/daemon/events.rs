use std::sync::Arc;

use json::Value;

use crate::value::{number, object, string, text};

const MOST_HEADERS: usize = 100;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Delivery {
    pub watch: String,
    pub token: String,
    pub headers: Vec<(String, String)>,
    pub body: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refused {
    pub status: u16,
    pub text: String,
}

pub type Events = Arc<dyn Fn(&Delivery) -> Result<(), Refused> + Send + Sync>;

fn pair(value: &Value) -> Option<(String, String)> {
    let [name, said] = value.as_array()? else {
        return None;
    };
    Some((name.as_str()?.to_string(), said.as_str()?.to_string()))
}

fn delivery(hello: &Value) -> Result<Delivery, Refused> {
    let listed = hello.get("headers").and_then(Value::as_array);
    let headers: Option<Vec<(String, String)>> = listed.unwrap_or(&[]).iter().map(pair).collect();
    let headers = headers.filter(|headers| headers.len() <= MOST_HEADERS);
    let Some(headers) = headers else {
        return Err(Refused {
            status: 400,
            text: format!("headers must be a list of up to {MOST_HEADERS} [name, value] pairs"),
        });
    };
    Ok(Delivery {
        watch: text(hello, "watch").to_string(),
        token: text(hello, "token").to_string(),
        headers,
        body: text(hello, "body").to_string(),
    })
}

pub fn delivered(events: &Events, hello: &Value) -> Value {
    match delivery(hello).and_then(|delivery| events(&delivery)) {
        Ok(()) => object(vec![("type", string("accepted"))]),
        Err(refused) => object(vec![
            ("type", string("error")),
            ("status", number(u64::from(refused.status))),
            ("text", string(refused.text)),
        ]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    #[test]
    fn a_delivery_reaches_the_program_and_its_answer_goes_back() {
        let seen = Arc::new(Mutex::new(Vec::new()));
        let kept = Arc::clone(&seen);
        let events: Events = Arc::new(move |delivery: &Delivery| {
            kept.lock().unwrap().push(delivery.clone());
            match delivery.token.as_str() {
                "good" => Ok(()),
                _ => Err(Refused {
                    status: 404,
                    text: "no such webhook".to_string(),
                }),
            }
        });
        let hello = json::parse(
            r#"{"type":"event","watch":"w","token":"good","headers":[["X-A","1"]],"body":"{}"}"#,
        )
        .unwrap();
        assert_eq!(
            delivered(&events, &hello).to_json(),
            r#"{"type":"accepted"}"#
        );
        assert_eq!(
            seen.lock().unwrap()[0].headers,
            [("X-A".to_string(), "1".to_string())]
        );
        let wrong = json::parse(r#"{"type":"event","watch":"w","token":"bad"}"#).unwrap();
        assert_eq!(
            delivered(&events, &wrong).to_json(),
            r#"{"type":"error","status":404,"text":"no such webhook"}"#
        );
        let broken = json::parse(r#"{"type":"event","headers":[["X-A"]]}"#).unwrap();
        assert!(
            delivered(&events, &broken)
                .to_json()
                .contains(r#""status":400"#)
        );
        assert_eq!(seen.lock().unwrap().len(), 2);
    }
}
