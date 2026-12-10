use crate::app::App;
use crate::console::Tone;
use crate::remote::Status;
use std::sync::atomic::Ordering;

const USAGE: &str = "Use /remote-control to show the code, /remote-control off to take this session off the phone, or /remote-control stop to stop the daemon.";
const LEFT: &str =
    "This session is off the phone. The daemon keeps running; /remote-control stop stops it.";
const STOPPED: &str = "The remote daemon stopped. Sessions started from the phone ended with it.";

pub fn status(app: &App) -> Status {
    let session = &app.session;
    let modes = session.modes();
    let mode = modes.get(session.mode().load(Ordering::SeqCst));
    Status {
        title: app.host.store.title(session.id()).unwrap_or_default(),
        workspace: app.host.root.clone(),
        model: session.model().to_string(),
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
            app.console.notice(LEFT)
        }
        "stop" => {
            app.remote.stop()?;
            app.console.notice(STOPPED)
        }
        _ => Err(USAGE.to_string()),
    }
}

fn start(app: &mut App) -> Result<(), String> {
    let session = app.session.id().to_string();
    let pairing = app
        .remote
        .start(&session, app.session.messages(), status(app))?;
    app.console.code(&pairing.link)?;
    let lines = [
        "Scan it with the Beta Remote app, on the same Wi-Fi or VPN.".to_string(),
        format!(
            "The daemon runs at {} and stays up: the phone sees this session and can start new ones.",
            pairing.address
        ),
        "/remote-control off takes this session off the phone; /remote-control stop stops the daemon.".to_string(),
        app.console.tone(Tone::Dim, &pairing.link),
    ];
    app.console.notice(&lines.join("\n"))
}
