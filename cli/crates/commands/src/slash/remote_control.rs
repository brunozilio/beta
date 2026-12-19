use super::Command;
use crate::app::App;
use crate::console::Entry;
use crate::views::remote;
use words::tr;

pub struct RemoteControl;

impl Command for RemoteControl {
    fn name(&self) -> &'static str {
        "remote-control"
    }

    fn description(&self) -> &'static str {
        tr!("follow and drive sessions from the phone app")
    }

    fn arguments(&self, _app: &App<'_>, _models: &[String]) -> Option<Vec<Entry>> {
        Some(vec![
            Entry::new("start", tr!("put this session on the phone")),
            Entry::new("connect", tr!("show the QR code to connect a phone")),
            Entry::new("disconnect", tr!("disconnect this session from the phone")),
            Entry::new("stop", tr!("turn remote control off")),
        ])
    }

    fn run(&self, app: &mut App<'_>, args: &str) -> Result<(), String> {
        remote::handle(app, args.trim())
    }
}
