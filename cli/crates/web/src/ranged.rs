use crate::board::{Answer, answered, head};
use std::io::Write;
use std::net::TcpStream;

#[derive(Debug, PartialEq)]
enum Wanted {
    Whole,
    Part(usize, usize),
    Outside,
}

fn wanted(range: Option<&str>, length: usize) -> Wanted {
    let spec = range.and_then(|range| range.trim().strip_prefix("bytes="));
    let Some((first, last)) = spec.and_then(|spec| spec.split_once('-')) else {
        return Wanted::Whole;
    };
    let end = length.saturating_sub(1);
    let found = match (first.parse::<usize>(), last.parse::<usize>()) {
        (Ok(first), Ok(last)) if first <= last => (first, last.min(end)),
        (Ok(first), Err(_)) if last.is_empty() => (first, end),
        (Err(_), Ok(tail)) if first.is_empty() => match tail {
            0 => return Wanted::Outside,
            tail => (length.saturating_sub(tail), end),
        },
        _ => return Wanted::Whole,
    };
    match found.0 < length {
        true => Wanted::Part(found.0, found.1),
        false => Wanted::Outside,
    }
}

fn part<'a>(answer: &'a Answer, range: Option<&str>) -> (u16, String, &'a [u8]) {
    let length = answer.body.len();
    match wanted(range, length) {
        Wanted::Whole => (answer.status, String::new(), &answer.body),
        Wanted::Part(first, last) => (
            206,
            format!("Content-Range: bytes {first}-{last}/{length}\r\n"),
            &answer.body[first..=last],
        ),
        Wanted::Outside => (416, format!("Content-Range: bytes */{length}\r\n"), &[]),
    }
}

pub(crate) fn sent(mut person: TcpStream, answer: &Answer, range: Option<&str>) {
    if answer.status != 200 || !answer.kind.starts_with("video/") {
        return answered(person, answer);
    }
    let (status, told, body) = part(answer, range);
    let head = head(status, (answer.kind, false), Some(body.len()));
    let head = head.replacen("\r\n", &format!("\r\nAccept-Ranges: bytes\r\n{told}"), 1);
    let begun = person.write_all(head.as_bytes());
    let _ = begun.and_then(|()| person.write_all(body));
}

#[cfg(test)]
mod tests;
