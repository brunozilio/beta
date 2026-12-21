mod out;

use super::serve::refused;
use super::worker::{Job, Piece, Worker};
use httpd::{Request, Responder};
use json::Value;
use out::{Out, Streamed, Whole};
use std::path::PathBuf;
use std::sync::OnceLock;
use std::sync::mpsc::channel;
use think::chat::{self, Event, Reply, TAGS};
use think::tokens::{Reading, Tokens};
use think::{Ending, Finish, Sampling};
use words::tr;

const LONGEST: usize = 32_000;

pub struct Shared {
    pub worker: Worker,
    pub path: PathBuf,
    pub tokens: OnceLock<Result<Tokens, String>>,
}

fn number(request: &Value, key: &str) -> Option<f64> {
    request.get(key).and_then(Value::as_f64)
}

fn sampling(request: &Value) -> Option<Sampling> {
    let temperature = number(request, "temperature")? as f32;
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    let seed = number(request, "seed").map_or_else(
        || now.map_or(1, |since| since.as_nanos() as u64),
        |seed| seed as u64,
    );
    Some(Sampling {
        temperature,
        top_k: number(request, "top_k").map_or(20, |value| value as usize),
        top_p: number(request, "top_p").map_or(1.0, |value| value as f32),
        seed: seed | 1,
    })
}

fn limit(request: &Value, prompt: usize) -> Result<usize, String> {
    let room = (providers::local::WINDOW as usize).saturating_sub(prompt);
    if room == 0 {
        return Err(tr!(
            "the conversation is longer than the local model keeps; compact it with /compact"
        )
        .to_string());
    }
    let asked = number(request, "max_completion_tokens").or_else(|| number(request, "max_tokens"));
    Ok(asked
        .map_or(LONGEST, |value| value as usize)
        .min(room)
        .max(1))
}

fn events(tokens: &Tokens, reply: &mut Reply, reading: &mut Reading, id: u32) -> Vec<Event> {
    let tag = TAGS.iter().find(|tag| tokens.special(tag) == Some(id));
    if let Some(tag) = tag {
        let mut found = reply.put(&reading.flush(), false);
        found.extend(reply.put(tag, true));
        return found;
    }
    if tokens.is_special(id) {
        return Vec::new();
    }
    reply.put(&reading.read(tokens, id), false)
}

fn told(out: &mut dyn Out, events: Vec<Event>) -> Result<(), String> {
    for event in events {
        match event {
            Event::Text(text) => out.text(&text)?,
            Event::Call(call) => out.call(call)?,
        }
    }
    Ok(())
}

fn ran(
    shared: &Shared,
    tokens: &Tokens,
    request: &Value,
    out: &mut dyn Out,
) -> Result<Finish, String> {
    let prompt = chat::prompt(tokens, request)?;
    let (sent, taken) = channel();
    let job = Job {
        limit: limit(request, prompt.len())?,
        prompt,
        sampling: sampling(request),
        out: sent,
    };
    shared.worker.ask(job)?;
    let mut reply = Reply::new(request, &out.id())?;
    let mut reading = Reading::default();
    for piece in taken {
        match piece {
            Piece::Token(id) => told(out, events(tokens, &mut reply, &mut reading, id))?,
            Piece::Done(finish) => {
                let mut last = reply.put(&reading.flush(), false);
                last.extend(reply.finish(finish.ending == Ending::Length));
                told(out, last)?;
                return Ok(finish);
            }
            Piece::Failed(error) => return Err(error),
        }
    }
    Err(tr!("the local model stopped; start the program again").to_string())
}

pub fn answer(shared: &Shared, request: &Request, responder: &mut Responder) -> Result<(), String> {
    let text = String::from_utf8_lossy(&request.body);
    let asked = match json::parse(&text) {
        Ok(asked) => asked,
        Err(error) => return refused(responder, 400, &error),
    };
    let loaded = shared.tokens.get_or_init(|| think::tokens(&shared.path));
    let tokens = match loaded {
        Ok(tokens) => tokens,
        Err(error) => return refused(responder, 500, error),
    };
    let streams = asked.get("stream") == Some(&Value::Bool(true));
    if !streams {
        let mut whole = Whole::default();
        return match ran(shared, tokens, &asked, &mut whole) {
            Ok(finish) => whole.send(responder, &finish),
            Err(error) => refused(responder, 400, &error),
        };
    }
    let mut streamed = Streamed::begin(responder)?;
    match ran(shared, tokens, &asked, &mut streamed) {
        Ok(finish) => streamed.end(&finish),
        Err(error) => streamed.fail(&error),
    }
}
