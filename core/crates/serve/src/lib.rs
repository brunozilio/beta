mod agent_calls;
mod agent_tool;
mod agents;
mod calls;
mod declare;
mod engine;
mod front;
mod hello;
mod hooks;
mod link;
mod machine;
mod opened;
mod providers;
mod reach;
mod refused;
mod seat;
mod show;
mod spans;
mod steering;
mod tools;
pub mod workflow;

pub use hello::PROTOCOL;
pub use machine::{Machine, Named};

use engine::Engine;
use std::io::{Read, Write};
use std::sync::Arc;
use wire::peer::{Party, Peer};

pub fn serve(
    machine: Machine,
    reader: Box<dyn Read + Send>,
    writer: Box<dyn Write + Send>,
) -> String {
    let (engine, peer) = started(machine, reader, writer);
    let reason = peer.wait();
    engine.closed();
    reason
}

fn started(
    machine: Machine,
    reader: Box<dyn Read + Send>,
    writer: Box<dyn Write + Send>,
) -> (Arc<Engine>, Arc<Peer>) {
    let engine = Arc::new(Engine::new(Arc::new(machine)));
    let party = Party::new("channel", "the channel", "start the engine again");
    let peer = Peer::start(
        party,
        reader,
        writer,
        Arc::clone(&engine) as Arc<dyn wire::peer::Handler>,
    );
    let _ = engine.peer.set(Arc::downgrade(&peer));
    (engine, peer)
}

#[cfg(test)]
mod tests;
