use crate::app::App;
use crate::console::Seen;
use crate::remote::Status;
use crate::slash::back;
use sys::tr;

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
            app.console.brief(tr!("This session is disconnected from the phone"))
        }
        "stop" => {
            app.remote.stop()?;
            app.console.brief(tr!("Remote control is off; no phone can connect"))
        }
        _ => Err(tr!("Use /remote-control or /remote-control start to put this session on the phone, /remote-control connect to show the code that connects a phone, /remote-control disconnect to disconnect this session from the phone, or /remote-control stop to turn remote control off.").to_string()),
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
        Opening::Notice => app.console.brief(tr!(
            "This session is on the phone · /remote-control connect adds another phone"
        )),
        Opening::Code => code(app, &link),
    }
}

fn options(app: &mut App, link: &str) -> Result<(), String> {
    let following = match app.remote.watchers() {
        0 => tr!("No phone is following it now.").to_string(),
        1 => tr!("1 phone following it.").to_string(),
        count => tr!("{} phones following it.", count),
    };
    let body = [tr!("This session is on the phone."), following.as_str()];
    let choices = [
        tr!("Connect a phone"),
        tr!("Disconnect this session"),
        tr!("Turn remote control off"),
        back(),
    ];
    match app.console.choose(tr!("Remote control"), &body, &choices)? {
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
        Seen::Changed => console.brief(tr!("The phone is following this session")),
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
