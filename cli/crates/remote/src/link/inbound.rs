use std::ops::RangeInclusive;

use json::Value;

use super::{Answer, Link, Phone};
use crate::audit::By;
use crate::seat::Seat;
use crate::value::{kind, text, whole};

const LONGEST_KEYS: usize = 100_000;
const COLUMNS: RangeInclusive<usize> = 20..=400;
const ROWS: RangeInclusive<usize> = 8..=200;
const FIRST_SIZE: (usize, usize) = (60, 30);

fn size(value: &Value) -> Option<(usize, usize)> {
    let columns = usize::try_from(whole(value, "columns")?).ok()?;
    let rows = usize::try_from(whole(value, "rows")?).ok()?;
    Some((
        columns.clamp(*COLUMNS.start(), *COLUMNS.end()),
        rows.clamp(*ROWS.start(), *ROWS.end()),
    ))
}

impl Link {
    pub(super) fn receive(&self, line: &str) {
        let Ok(message) = json::parse(line) else {
            return;
        };
        let phone = whole(&message, "phone");
        let event = match (kind(&message), phone) {
            ("join", Some(phone)) => self.joined(phone, &message),
            ("leave", Some(phone)) => self.left(phone),
            ("in", Some(phone)) => message.get("body").and_then(|body| self.said(phone, body)),
            ("say", _) => {
                let said = text(&message, "text");
                (!said.is_empty() && said.len() <= LONGEST_KEYS).then(|| Phone::Said {
                    text: said.to_string(),
                    by: message.get("by").and_then(By::read),
                })
            }
            ("replaced", _) => {
                self.state().replaced = true;
                None
            }
            ("end", _) => {
                self.state().ended = true;
                None
            }
            _ => None,
        };
        if let Some(event) = event {
            self.tell(event);
        }
    }

    fn joined(&self, phone: u64, message: &Value) -> Option<Phone> {
        let (columns, rows) = size(message).unwrap_or(FIRST_SIZE);
        let mut state = self.state();
        state.people.retain(|(each, _)| *each != phone);
        if let Some(by) = message.get("by").and_then(By::read) {
            state.people.push((phone, by));
        }
        if text(message, "form") == "events" {
            if !state.follows(phone) {
                state.phones.push((phone, false));
            }
            return Some(Phone::Following { phone });
        }
        if state.follows(phone) {
            return Some(Phone::Resized {
                phone,
                columns,
                rows,
            });
        }
        let seat = message.get("seat").and_then(Seat::read);
        state.phones.push((phone, seat.is_some()));
        Some(Phone::Joined {
            phone,
            seat,
            columns,
            rows,
        })
    }

    fn left(&self, phone: u64) -> Option<Phone> {
        let mut state = self.state();
        let before = state.phones.len();
        state.phones.retain(|(each, _)| *each != phone);
        state.people.retain(|(each, _)| *each != phone);
        (state.phones.len() != before).then_some(Phone::Left { phone })
    }

    fn said(&self, phone: u64, body: &Value) -> Option<Phone> {
        if !self.state().follows(phone) {
            return None;
        }
        match kind(body) {
            "keys" => {
                let keys = text(body, "data");
                (!keys.is_empty() && keys.len() <= LONGEST_KEYS).then(|| Phone::Typed {
                    phone,
                    keys: keys.to_string(),
                })
            }
            "size" => size(body).map(|(columns, rows)| Phone::Resized {
                phone,
                columns,
                rows,
            }),
            "reply" => Some(Phone::Replied {
                phone,
                id: whole(body, "id")?,
                reply: body.get("reply")?.clone(),
            }),
            "mode" => Some(Phone::Moded {
                mode: text(body, "mode").to_string(),
            }),
            "cancel" => Some(Phone::Cancelled),
            "answer" => Answer::read(body).map(|answer| Phone::Answered { phone, answer }),
            _ => None,
        }
    }
}
