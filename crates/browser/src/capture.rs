use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use json::Value;

use crate::host;
use crate::session::{CONNECT_WAIT, Session};
use crate::tools::session_key;
use crate::value::{is_true, number, object, string, texts};

const SPARE: u64 = 30;

pub struct Capture<'a> {
    pub url: &'a str,
    pub pattern: &'a str,
    pub renames: &'a [(String, String)],
    pub seconds: u64,
}

fn input(asked: &Capture) -> Value {
    let rename = |(find, replace): &(String, String)| {
        object(vec![("find", string(find)), ("replace", string(replace))])
    };
    object(vec![
        ("url", string(asked.url)),
        ("urlPattern", string(asked.pattern)),
        (
            "renames",
            Value::Array(asked.renames.iter().map(rename).collect()),
        ),
        ("seconds", number(asked.seconds as f64)),
    ])
}

pub fn capture(asked: &Capture, cancel: &AtomicBool) -> Result<String, String> {
    let session = Session {
        key: session_key(),
        link: host::link()?,
        root: Path::new("."),
        ask: None,
        cancel,
        connect_wait: CONNECT_WAIT,
    };
    let device = session.device()?;
    let wait = Duration::from_secs(asked.seconds + SPARE);
    let answer = session.ask_within(&device, "capture_response", &input(asked), wait)?;
    match is_true(&answer, "isError") {
        true => Err(texts(&answer)),
        false => Ok(texts(&answer)),
    }
}

#[cfg(test)]
mod tests {
    use super::{Capture, input};
    use crate::value::text;

    #[test]
    fn the_capture_names_the_page_the_answer_wanted_and_the_texts_to_rename() {
        let renames = vec![("desktop app".to_string(), "beta".to_string())];
        let asked = Capture {
            url: "https://design.test/grant",
            pattern: "https://design.test/api/grant*",
            renames: &renames,
            seconds: 900,
        };
        let sent = input(&asked);
        assert_eq!(text(&sent, "urlPattern"), "https://design.test/api/grant*");
        assert!(
            sent.to_json()
                .contains(r#"{"find":"desktop app","replace":"beta"}"#)
        );
        assert!(sent.to_json().contains(r#""seconds":900"#));
    }
}
