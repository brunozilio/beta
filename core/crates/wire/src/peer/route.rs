use super::message::{answer_of, whole};
use super::{Asked, Fault, Handler, Incoming, LINE_LIMIT, Peer};
use json::Value;
use std::io::{BufRead, BufReader, Read};
use std::sync::{Arc, Weak};
use std::thread;

pub(super) const NOT_WAITING: &str = "no call is waiting for that request";

pub(super) fn read_loop(
    peer: &Weak<Peer>,
    reader: Box<dyn Read + Send>,
    handler: &Arc<dyn Handler>,
) {
    let mut lines = BufReader::new(reader);
    let mut line = String::new();
    loop {
        line.clear();
        let read = (&mut lines).take(LINE_LIMIT).read_line(&mut line);
        let Some(alive) = peer.upgrade() else {
            return;
        };
        let reason = match read {
            Ok(0) | Err(_) => Some(alive.stopped()),
            Ok(_) if !line.ends_with('\n') => Some(format!(
                "{} sent a message longer than the limit; it was stopped",
                alive.party.called
            )),
            Ok(_) => route(&alive, handler, line.trim()).err(),
        };
        if let Some(reason) = reason {
            alive.close(&reason);
            return;
        }
    }
}

fn route(peer: &Arc<Peer>, handler: &Arc<dyn Handler>, line: &str) -> Result<(), String> {
    if line.is_empty() {
        return Ok(());
    }
    let message = json::parse(line).map_err(|_| {
        format!(
            "{} wrote a line that is not JSON or names a key twice; it must write only protocol messages to its output",
            peer.party.called
        )
    })?;
    let id = message.get("id").and_then(whole);
    let method = message.get("method").and_then(Value::as_str);
    let params = message.get("params").cloned().unwrap_or(Value::Null);
    let within = message.get("within").and_then(whole);
    match (id, method, within) {
        (Some(id), None, _) => {
            if !peer.deliver(id, Incoming::Answer(answer_of(&message))) {
                peer.dropped(id);
            }
        }
        (Some(id), Some(method), Some(within)) => {
            let method = method.to_string();
            let asked = Incoming::Asked { id, method, params };
            if !peer.deliver(within, asked) {
                peer.reply(id, Err(Fault::from(NOT_WAITING)));
            }
        }
        (Some(id), Some(method), None) if handler.in_order(method) => {
            let asked = Asked {
                id,
                method,
                params: &params,
            };
            peer.reply(id, handler.handle(peer, asked));
        }
        (Some(id), Some(method), None) => {
            let (asker, handler, method) =
                (Arc::clone(peer), Arc::clone(handler), method.to_string());
            let answering = thread::Builder::new().spawn(move || {
                let asked = Asked {
                    id,
                    method: &method,
                    params: &params,
                };
                asker.reply(id, handler.handle(&asker, asked));
            });
            answered(peer, id, answering.map(drop));
        }
        (None, Some(method), _) => handler.notified(method, &params),
        (None, None, _) => {}
    }
    Ok(())
}

pub(super) fn answered(peer: &Peer, id: u64, answering: std::io::Result<()>) {
    if answering.is_err() {
        let busy =
            "no thread could be started to answer this request; ask again once fewer are in flight";
        peer.reply(id, Err(Fault::from(busy)));
    }
}
