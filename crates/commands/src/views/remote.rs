use crate::app::App;
use crate::console::Seen;
use crate::remote::Status;
use crate::slash::back;
use sys::figures::plural;

const USAGE: &str = "Use /remote-control or /remote-control start to put this session on the phone, /remote-control connect to show the code that connects a phone, /remote-control disconnect to disconnect this session from the phone, or /remote-control stop to turn remote control off.";
const LEFT: &str = "This session is disconnected from the phone";
const STOPPED: &str = "Remote control is off; no phone can connect";
const JOINED: &str = "The phone is following this session";
const ON: &str = "This session is on the phone · /remote-control connect adds another phone";
const TITLE: &str = "Remote control";
const CONNECT: &str = "Connect a phone";
const DISCONNECT: &str = "Disconnect this session";
const STOP: &str = "Turn remote control off";

pub fn status(app: &App) -> Status {
    let session = &app.session;
    let said = super::fleet::said(session.messages());
    Status {
        session: session.id().to_string(),
        title: app.host.store.title(session.id()).unwrap_or_default(),
        workspace: app.host.root.clone(),
        model: session.model().to_string(),
        said: said.text,
        outcome: said.outcome,
    }
}

pub fn handle(app: &mut App, args: &str) -> Result<(), String> {
    match args {
        "" | "start" => start(app),
        "connect" => {
            let link = link(app)?;
            code(app, &link)
        }
        "disconnect" => {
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

fn link(app: &App) -> Result<String, String> {
    let session = app.session.id().to_string();
    app.remote.start(&session, status(app))
}

#[derive(Debug, PartialEq, Eq)]
enum Opening {
    Options,
    Notice,
    Code,
}

fn opening(linked: bool, paired: bool) -> Opening {
    match (linked, paired) {
        (true, _) => Opening::Options,
        (false, true) => Opening::Notice,
        (false, false) => Opening::Code,
    }
}

fn start(app: &mut App) -> Result<(), String> {
    let opens = opening(app.remote.linked(), app.remote.paired());
    let link = link(app)?;
    match opens {
        Opening::Options => options(app, &link),
        Opening::Notice => app.console.brief(ON),
        Opening::Code => code(app, &link),
    }
}

fn options(app: &mut App, link: &str) -> Result<(), String> {
    let following = match app.remote.watchers() {
        0 => "No phone is following it now.".to_string(),
        count => format!("{} following it.", plural(count, "phone")),
    };
    let body = ["This session is on the phone.", following.as_str()];
    let choices = [CONNECT, DISCONNECT, STOP, back()];
    match app.console.choose(TITLE, &body, &choices)? {
        Some(0) => code(app, link),
        Some(1) => handle(app, "disconnect"),
        Some(2) => handle(app, "stop"),
        _ => Ok(()),
    }
}

fn code(app: &mut App, link: &str) -> Result<(), String> {
    let (console, remote) = (app.console, app.remote);
    let before = remote.watchers();
    let seen = console.code(link, &[back()], &mut || remote.watchers() > before)?;
    match seen {
        Seen::Changed => console.brief(JOINED),
        Seen::Picked(_) | Seen::Closed => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_code_shows_only_until_a_phone_pairs_and_a_linked_session_offers_options() {
        assert_eq!(opening(false, false), Opening::Code);
        assert_eq!(opening(false, true), Opening::Notice);
        assert_eq!(opening(true, true), Opening::Options);
        assert_eq!(opening(true, false), Opening::Options);
    }
}
