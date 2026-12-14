mod guest;
mod guest_calls;
mod guest_ports;
mod host_ports;
mod states;
#[cfg(test)]
mod tests;

pub use guest::Served;
pub use host_ports::answer as lent;
pub use wire::provider::{Declared, RELEASE, Remote, fault_of, param, refusal_of};
