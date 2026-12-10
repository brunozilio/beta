use crate::app::App;
use crate::console::Seen;
use crate::remote::Status;
use crate::slash::BACK;

const USAGE: &str = "Use /remote-control to show the code, /remote-control off to take this session off the phone, or /remote-control stop to stop the daemon.";
const LEFT: &str = "This session is off the phone";
const STOPPED: &str = "The remote daemon stopped";
const JOINED: &str = "The phone is following this session";

pub fn status(app: &App) -> Status {
    let session = &app.session;
    Status {
        title: app.host.store.title(session.id()).unwrap_or_default(),
        workspace: app.host.root.clone(),
        model: session.model().to_string(),
    }
}

pub fn handle(app: &mut App, args: &str) -> Result<(), String> {
    match args {
        "" => start(app),
        "off" => {
            app.remote.leave();
            app.console.brief(LEFT)
        }
        "stop" => {
            app.remote.stop()?;
            app.console.brief(STOPPED)
        }
        _ => Err(USAGE.to_string()),
    }
}

fn start(app: &mut App) -> Result<(), String> {
    let session = app.session.id().to_string();
    let link = app.remote.start(&session, status(app))?;
    let (console, remote) = (app.console, app.remote);
    let before = remote.watchers();
    let seen = console.code(&link, &[BACK], &mut || remote.watchers() > before)?;
    match seen {
        Seen::Changed => console.brief(JOINED),
        Seen::Picked(_) | Seen::Closed => Ok(()),
    }
}
