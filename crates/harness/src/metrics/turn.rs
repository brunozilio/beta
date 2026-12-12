use crate::codec::{object, string, text};
use json::Value;

pub const RECORD: &str = "record";
const TURN: &str = "turn";
const MARKERS: [(&str, Stop); 3] = [
    ("result:", Stop::Result),
    ("failed:", Stop::Failed),
    ("needs input:", Stop::Input),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Stop {
    #[default]
    Done,
    Result,
    Failed,
    Input,
    Cancelled,
    Limit,
    Error,
}

impl Stop {
    pub const ALL: [Stop; 7] = [
        Stop::Done,
        Stop::Result,
        Stop::Failed,
        Stop::Input,
        Stop::Cancelled,
        Stop::Limit,
        Stop::Error,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Stop::Done => "done",
            Stop::Result => "result",
            Stop::Failed => "failed",
            Stop::Input => "needs_input",
            Stop::Cancelled => "cancelled",
            Stop::Limit => "limit",
            Stop::Error => "error",
        }
    }

    fn named(name: &str) -> Option<Stop> {
        Stop::ALL.into_iter().find(|stop| stop.name() == name)
    }

    pub fn resolved(self) -> bool {
        matches!(self, Stop::Done | Stop::Result)
    }

    pub fn said(answer: &str) -> Stop {
        let marked = |line: &str| {
            let line = line.trim().to_lowercase();
            MARKERS
                .iter()
                .find(|(mark, _)| line.starts_with(mark))
                .map(|(_, stop)| *stop)
        };
        answer.lines().rev().find_map(marked).unwrap_or(Stop::Done)
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Turn {
    pub at: i64,
    pub took: u64,
    pub stop: Stop,
    pub steps: u64,
    pub asked: u64,
    pub planned: Option<u64>,
    pub cost: Option<f64>,
    pub ended: Option<Ended>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Ended {
    pub messages: u64,
    pub last: String,
}

fn number(value: f64) -> Value {
    Value::Number(value)
}

pub fn turn_json(turn: &Turn) -> Value {
    let mut fields = vec![
        (RECORD, string(TURN)),
        ("at", number(turn.at as f64)),
        ("took", number(turn.took as f64)),
        ("stop", string(turn.stop.name())),
        ("steps", number(turn.steps as f64)),
        ("asked", number(turn.asked as f64)),
    ];
    fields.extend(turn.planned.map(|ms| ("planned", number(ms as f64))));
    fields.extend(turn.cost.map(|cost| ("cost", number(cost))));
    if let Some(ended) = &turn.ended {
        fields.push(("messages", number(ended.messages as f64)));
        fields.push(("last", string(&ended.last)));
    }
    object(fields)
}

pub fn turn_from(value: &Value) -> Option<Turn> {
    if text(value, RECORD) != TURN {
        return None;
    }
    let real = |key: &str| value.get(key).and_then(Value::as_f64);
    let whole = |key: &str| real(key).map(|n| n.max(0.0) as u64);
    Some(Turn {
        at: real("at").map_or(0, |n| n as i64),
        took: whole("took").unwrap_or(0),
        stop: Stop::named(text(value, "stop")).unwrap_or_default(),
        steps: whole("steps").unwrap_or(0),
        asked: whole("asked").unwrap_or(0),
        planned: whole("planned"),
        cost: real("cost"),
        ended: whole("messages").map(|messages| Ended {
            messages,
            last: text(value, "last").to_string(),
        }),
    })
}

#[cfg(test)]
mod tests {
    use super::{Ended, Stop, Turn, turn_from, turn_json};

    #[test]
    fn a_turn_comes_back_as_it_was_written() {
        let turn = Turn {
            at: 1_700_000_000_000,
            took: 42_000,
            stop: Stop::Input,
            steps: 7,
            asked: 2,
            planned: Some(9_000),
            cost: Some(0.25),
            ended: Some(Ended {
                messages: 6,
                last: "00ff".to_string(),
            }),
        };
        assert_eq!(turn_from(&turn_json(&turn)), Some(turn));
    }

    #[test]
    fn a_line_that_is_not_a_turn_is_not_read_as_one() {
        let call = json::parse(r#"{"part":"main","model":"m","at":1}"#).unwrap();
        assert_eq!(turn_from(&call), None);
    }

    #[test]
    fn the_last_marker_of_an_answer_says_how_it_ended() {
        assert_eq!(
            Stop::said("checked\nresult: the build passes"),
            Stop::Result
        );
        assert_eq!(Stop::said("Failed: no such repository"), Stop::Failed);
        assert_eq!(Stop::said("needs input: the token"), Stop::Input);
        assert_eq!(Stop::said("all good"), Stop::Done);
        assert!(Stop::Result.resolved() && Stop::Done.resolved());
        assert!(!Stop::Cancelled.resolved());
    }
}
