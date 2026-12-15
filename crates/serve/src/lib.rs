mod breakers;
mod engine;
mod hello;
mod hooks;
mod journal;
mod link;
mod machine;
mod params;
mod register;
mod runs;
mod spans;
mod steps;

pub use hello::PROTOCOL;
pub use machine::{Machine, Named};

use engine::Engine;
use std::io::{Read, Write};
use std::sync::Arc;
use wire::peer::{Handler, Party, Peer};

pub fn serve(
    machine: Machine,
    reader: Box<dyn Read + Send>,
    writer: Box<dyn Write + Send>,
) -> String {
    let engine = Arc::new(Engine::new(Arc::new(machine)));
    let party = Party::new("channel", "the channel", "start the engine again");
    let handler = Arc::clone(&engine) as Arc<dyn Handler>;
    let peer = Peer::start(party, reader, writer, handler);
    let _ = engine.peer.set(Arc::downgrade(&peer));
    peer.wait()
}

#[cfg(test)]
mod tests;
