pub mod commands;
mod compaction;
pub mod context;
pub mod continued;
pub mod guardrails;
pub mod housed;
pub mod isolated;
pub mod language;
pub mod limit;
mod prompted;
pub mod reminders;
pub mod shelled;
pub mod stopped;
pub mod system;
pub mod timely;
pub mod widened;

pub use compaction::hooks as compaction;
pub use prompted::prompted;

pub fn limits(config: &json::Value) -> impl Iterator<Item = Box<dyn sdk::hook::Hook>> {
    std::iter::once(limit::hook()).chain(timely::hook(config))
}
