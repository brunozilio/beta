use crate::value::{list, said, text};
use json::Value;

const WORDS: usize = 20_000;
const PICK: usize = 4_000;
const COMMENTS: usize = 40;

pub fn short(words: &str, longest: usize) -> Result<(), String> {
    match words.trim().chars().count() > longest {
        true => Err(format!(
            "that text is over {longest} characters; shorten it or send it in parts"
        )),
        false => Ok(()),
    }
}

pub fn told(body: &Value) -> Result<(), String> {
    for name in ["text", "feedback"] {
        short(&said(body.get(name)), WORDS)?;
    }
    for answer in list(body, "answers") {
        let one = std::slice::from_ref(answer);
        for pick in answer.as_array().unwrap_or(one) {
            short(&said(Some(pick)), PICK)?;
        }
    }
    let comments = list(body, "comments");
    if comments.len() > COMMENTS {
        return Err(format!("send at most {COMMENTS} comments at a time"));
    }
    comments
        .iter()
        .try_for_each(|comment| short(text(comment, "text"), PICK))
}

#[cfg(test)]
mod tests;
