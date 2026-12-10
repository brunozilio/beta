use crate::app::App;
use crate::console::Seen;
use crate::remote::Status;
use crate::slash::BACK;
use std::sync::atomic::Ordering;

const USAGE: &str = "Use /remote-control to show the code, /remote-control off to take this session off the phone, or /remote-control stop to stop the daemon.";
const LEFT: &str = "This session is off the phone";
const STOPPED: &str = "The remote daemon stopped";
const JOINED: &str = "The phone is following this session";

pub fn status(app: &App) -> Status {
    let session = &app.session;
    let modes = session.modes();
    let mode = modes.get(session.mode().load(Ordering::SeqCst));
    Status {
        title: app.host.store.title(session.id()).unwrap_or_default(),
        workspace: app.host.root.clone(),
        model: session.model().to_string(),
        effort: session.effort().to_string(),
        mode: mode
            .map(|(name, _)| (*name).to_string())
            .unwrap_or_default(),
        context: app.context_percent(),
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

pub fn offer_models(app: &mut App) {
    let (models, _) = app.session.models();
    let ids: Vec<String> = models.into_iter().map(|model| model.id).collect();
    app.menus(&ids);
}

fn start(app: &mut App) -> Result<(), String> {
    offer_models(app);
    let session = app.session.id().to_string();
    let link = app
        .remote
        .start(&session, app.session.messages(), status(app))?;
    let (console, remote) = (app.console, app.remote);
    let before = remote.watchers();
    let seen = console.code(&link, &[BACK], &mut || remote.watchers() > before)?;
    match seen {
        Seen::Changed => console.brief(JOINED),
        Seen::Picked(_) | Seen::Closed => Ok(()),
    }
}
