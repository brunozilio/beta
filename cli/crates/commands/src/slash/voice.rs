use super::Command;
use crate::app::App;
use crate::voice::{Place, chosen};
use words::tr;

pub struct Voice;

impl Command for Voice {
    fn name(&self) -> &'static str {
        "voice"
    }

    fn description(&self) -> &'static str {
        tr!("talk with the agent out loud; /voice again stops")
    }

    fn run(&self, app: &mut App<'_>, _args: &str) -> Result<(), String> {
        if app.voice.on() {
            app.voice.stop();
            return app.console.brief(tr!("Voice turned off."));
        }
        let chosen = chosen(&app.session);
        app.console.brief(tr!("Turning the voice on..."))?;
        app.voice.start(&chosen)?;
        let place = match chosen.runs {
            Place::Here => tr!("on this computer"),
            Place::Server => tr!("on the server"),
        };
        app.console.brief(&tr!(
            "Voice on, {0}, with {1}: speak and pause to send; speak over the answer to cut it short. /voice stops.",
            place,
            chosen.name
        ))
    }
}
