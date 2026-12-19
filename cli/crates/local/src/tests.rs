use super::*;
use sdk::ports;

#[test]
fn a_machine_offers_every_port() {
    let machine = Machine::new(Vec::new());
    let _: &dyn ports::Files = &machine.files;
    let _: &dyn ports::Shell = &machine.shell;
    let _: &dyn ports::Http = &machine.http;
    let _: &dyn ports::Clock = &machine.clock;
    let _: &dyn ports::Random = &machine.random;
    let _: &dyn ports::Browser = &machine.browser;
    let _: &dyn ports::Callback = &machine.callback;
    let _: &dyn ports::Environment = &machine.env;
}
