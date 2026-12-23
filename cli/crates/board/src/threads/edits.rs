use crate::card::item_id;
use crate::people::Person;
use crate::routes::{Refused, refuse};
use crate::threads::anchor::Changed;
use crate::threads::model::{Comment, Stamp, Thread, Who};

pub const LONGEST: usize = 4_000;
pub const THREADS: usize = 300;
pub const COMMENTS: usize = 100;
pub const AGENT: &str = "agent";
pub const REACTED: usize = 200;
pub const KINDS: [&str; 5] = ["+1", "eyes", "heart", "hooray", "rocket"];

pub const WORDS: &str = "write a comment of up to 4000 characters of plain text";
pub const GONE: &str = "that thread or comment is gone; reload the review";
const FULL: &str = "there are too many threads or comments here; resolve some and start another";
const AUTHOR: &str = "only whoever wrote a comment may change or remove it";
const KIND: &str = "react with one of the offered reactions";
const CLOSED: &str = "reopen the thread to reply";

pub fn plain(given: &str) -> Result<String, Refused> {
    let text = given.replace("\r\n", "\n");
    let text = text.trim();
    let allowed = |each: char| !each.is_control() || each == '\n' || each == '\t';
    let fits = !text.is_empty() && text.chars().count() <= LONGEST;
    match fits && text.chars().all(allowed) {
        true => Ok(text.to_string()),
        false => Err(refuse(400, WORDS)),
    }
}

fn comment(person: &Person, text: String, at: u64) -> Comment {
    Comment {
        id: item_id(),
        by: Who::of(person),
        from: String::new(),
        text,
        at,
        edited: None,
        reactions: Vec::new(),
    }
}

pub fn open(
    threads: &mut Vec<Thread>,
    person: &Person,
    line: &Changed,
    text: String,
    at: u64,
) -> Result<String, Refused> {
    if threads.len() >= THREADS {
        return Err(refuse(400, FULL));
    }
    let id = item_id();
    threads.push(Thread {
        id: id.clone(),
        path: line.path.clone(),
        side: line.side.to_string(),
        line: line.line,
        code: line.text.clone(),
        outdated: false,
        comments: vec![comment(person, text, at)],
        resolved: None,
        reopened: None,
        rev: 1,
        sent: 0,
        sent_at: None,
    });
    Ok(id)
}

fn thread<'a>(threads: &'a mut [Thread], id: &str) -> Result<&'a mut Thread, Refused> {
    let found = threads.iter_mut().find(|thread| thread.id == id);
    found.ok_or_else(|| refuse(404, GONE))
}

fn written<'a>(thread: &'a mut Thread, id: &str) -> Result<&'a mut Comment, Refused> {
    let found = thread.comments.iter_mut().find(|comment| comment.id == id);
    found.ok_or_else(|| refuse(404, GONE))
}

pub fn reply(
    threads: &mut [Thread],
    person: &Person,
    id: &str,
    text: String,
    at: u64,
) -> Result<(), Refused> {
    let thread = thread(threads, id)?;
    if thread.resolved.is_some() {
        return Err(refuse(409, CLOSED));
    }
    if thread.comments.len() >= COMMENTS {
        return Err(refuse(400, FULL));
    }
    thread.comments.push(comment(person, text, at));
    thread.rev += 1;
    Ok(())
}

pub fn answer(thread: &mut Thread, said: String, fixed: bool, at: u64) -> bool {
    if thread.comments.len() >= COMMENTS {
        return false;
    }
    let server = Person::server();
    let read = thread.comments.first();
    let read = read.is_some_and(|first| !first.from.is_empty());
    let settled = thread.sent >= thread.rev;
    let mut words = comment(&server, said, at);
    words.from = AGENT.to_string();
    thread.comments.push(words);
    thread.rev += 1;
    if settled {
        thread.sent = thread.rev;
        thread.resolved = (read && fixed).then(|| Stamp::now(&server, at));
    }
    true
}

pub fn edit(
    threads: &mut [Thread],
    person: &Person,
    (id, comment): (&str, &str),
    text: String,
    at: u64,
) -> Result<(), Refused> {
    let thread = thread(threads, id)?;
    let written = written(thread, comment)?;
    if written.by.id != person.id {
        return Err(refuse(403, AUTHOR));
    }
    if written.text != text {
        written.text = text;
        written.from = String::new();
        written.edited = Some(at);
        thread.rev += 1;
    }
    Ok(())
}

pub fn remove(
    threads: &mut Vec<Thread>,
    person: &Person,
    (id, comment): (&str, &str),
) -> Result<(), Refused> {
    let found = thread(threads, id)?;
    let author = written(found, comment)?.by.id.clone();
    if author != person.id {
        return Err(refuse(403, AUTHOR));
    }
    found.comments.retain(|each| each.id != comment);
    if found.comments.is_empty() {
        threads.retain(|each| each.id != id);
    }
    Ok(())
}

pub fn react(
    threads: &mut [Thread],
    person: &Person,
    (id, comment): (&str, &str),
    kind: &str,
) -> Result<(), Refused> {
    let kind = KINDS.into_iter().find(|each| *each == kind);
    let kind = kind.ok_or_else(|| refuse(400, KIND))?;
    let written = written(thread(threads, id)?, comment)?;
    let at = written.reactions.iter().position(|(each, _)| each == kind);
    let at = at.unwrap_or_else(|| {
        written.reactions.push((kind.to_string(), Vec::new()));
        written.reactions.len() - 1
    });
    let people = &mut written.reactions[at].1;
    match people.iter().position(|who| who.id == person.id) {
        Some(mine) => {
            people.remove(mine);
        }
        None if people.len() >= REACTED => return Err(refuse(400, FULL)),
        None => people.push(Who::of(person)),
    }
    written.reactions.retain(|(_, people)| !people.is_empty());
    Ok(())
}

pub fn resolve(
    threads: &mut [Thread],
    person: &Person,
    id: &str,
    resolved: bool,
    at: u64,
) -> Result<(), Refused> {
    let thread = thread(threads, id)?;
    match (resolved, thread.resolved.is_some()) {
        (true, false) => thread.resolved = Some(Stamp::now(person, at)),
        (false, true) => {
            thread.resolved = None;
            thread.reopened = Some(Stamp::now(person, at));
        }
        _ => {}
    }
    Ok(())
}

pub fn sent(threads: &mut [Thread], taken: &[(String, u64)], at: u64) {
    for thread in threads.iter_mut() {
        let given = taken.iter().find(|(id, _)| *id == thread.id);
        if let Some((_, rev)) = given {
            thread.sent = thread.sent.max(*rev);
            thread.sent_at = Some(at);
        }
    }
}

#[cfg(test)]
mod tests;
