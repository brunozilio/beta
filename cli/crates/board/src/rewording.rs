use crate::value::{set, string, text, within};
use json::Value;

pub const GAP: &str = "  ";

pub type Work<'a> = &'a dyn Fn(&str) -> String;

pub fn reword(value: &mut Value, name: &str, work: Work) {
    let words = text(value, name);
    if !words.is_empty() {
        let said = work(words);
        set(value, name, string(said));
    }
}

pub fn reworded(value: &mut Value, name: &str, work: Work) {
    let Some(Value::Array(all)) = within(value, name) else {
        return;
    };
    for each in all {
        if let Value::String(words) = each {
            *words = work(words);
        }
    }
}

pub fn each_in(value: &mut Value, name: &str, work: impl Fn(&mut Value)) {
    if let Some(Value::Array(all)) = within(value, name) {
        all.iter_mut().for_each(work);
    }
}

pub fn columns(line: &str, work: Work) -> String {
    let mut out = String::new();
    let mut rest = line;
    while !rest.is_empty() {
        let (cell, tail) = rest.split_at(rest.find(GAP).unwrap_or(rest.len()));
        let after = tail.trim_start_matches(' ');
        let gap = tail.len() - after.len();
        let said = match cell {
            "" => String::new(),
            cell => work(cell),
        };
        let wide = cell.chars().count() + gap;
        let least = gap.min(GAP.len());
        let gap = wide.saturating_sub(said.chars().count()).max(least);
        out.push_str(&said);
        out.extend(std::iter::repeat_n(
            ' ',
            if tail.is_empty() { 0 } else { gap },
        ));
        rest = after;
    }
    out
}

pub fn lowered(words: &str, work: Work) -> Option<String> {
    let first = words.chars().next().filter(|first| first.is_uppercase())?;
    let rest = &words[first.len_utf8()..];
    let plain = format!("{}{rest}", first.to_lowercase());
    let said = Some(work(&plain)).filter(|said| *said != plain)?;
    let mut letters = said.chars();
    let first = letters.next()?;
    Some(first.to_uppercase().chain(letters).collect())
}
