pub(crate) mod by_hand;
mod dispatch;
mod extension;
pub mod gateways;
mod guest;
pub mod launcher;
pub(crate) mod launching;
mod lighter;
pub(crate) mod machine;
mod paired;
pub mod plugins;
pub mod sandbox;
pub mod serving;
pub mod startup;
mod telemetry;
pub(crate) mod trust;
pub(crate) mod workspace;

pub use extension::Hub;
pub use startup::Providers;

pub fn run() -> Result<(), String> {
    if let Ok(asked) = std::env::var(local::log::variable()) {
        local::log::start(&startup::home()?, &asked)?;
    }
    dispatch::run()
}
