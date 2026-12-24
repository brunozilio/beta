use computer::{Decision, Desk, Wanted};
use words::tr;

#[cfg(target_os = "linux")]
fn session() -> computer::Session {
    let set = |name: &str| std::env::var(name).unwrap_or_default();
    computer::Session {
        display: set("DISPLAY"),
        authority: set("XAUTHORITY"),
        home: set("HOME"),
        wayland: !set("WAYLAND_DISPLAY").is_empty(),
    }
}

#[cfg(target_os = "linux")]
pub fn present() -> bool {
    let session = session();
    !session.display.is_empty() && !session.wayland
}

#[cfg(target_os = "linux")]
pub fn screenless() -> bool {
    let session = session();
    session.display.is_empty() && !session.wayland
}

#[cfg(not(target_os = "linux"))]
pub fn screenless() -> bool {
    false
}

#[cfg(target_os = "linux")]
pub fn desk() -> Result<Desk, String> {
    Ok(Desk::new(Box::new(computer::X11::open(session())?)))
}

#[cfg(target_os = "macos")]
pub fn present() -> bool {
    std::env::var_os("SSH_CONNECTION").is_none()
}

#[cfg(target_os = "macos")]
pub fn desk() -> Result<Desk, String> {
    let home = std::env::var_os("HOME").unwrap_or_default();
    Ok(Desk::new(Box::new(computer::Mac::open(home.into())?)))
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
pub fn present() -> bool {
    false
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
pub fn desk() -> Result<Desk, String> {
    Err("computer use works on macOS and on Linux with X11".to_string())
}

pub struct Question {
    pub title: String,
    pub body: Vec<String>,
    pub choices: Vec<String>,
}

pub fn browser_question() -> Question {
    Question {
        title: tr!("Let the agent use your Chrome on this computer?").to_string(),
        body: vec![
            tr!("It would act in your browser, signed in to your accounts, until you disconnect.")
                .to_string(),
        ],
        choices: vec![tr!("Yes").to_string(), tr!("No").to_string()],
    }
}

const REASON: usize = 240;

fn shortened(reason: &str) -> String {
    let line = reason.split_whitespace().collect::<Vec<_>>().join(" ");
    match line.char_indices().nth(REASON) {
        Some((end, _)) => format!("{}…", &line[..end]),
        None => line,
    }
}

pub fn question(wanted: &Wanted) -> Question {
    let extras = [
        (
            wanted.clipboard_read,
            tr!("It also asks to read the clipboard."),
        ),
        (
            wanted.clipboard_write,
            tr!("It also asks to write the clipboard."),
        ),
        (
            wanted.system_keys,
            tr!("It also asks to send system key combinations."),
        ),
    ];
    let asked = extras.into_iter().filter(|(asked, _)| *asked);
    let mut body: Vec<String> = asked.map(|(_, told)| told.to_string()).collect();
    let apps = wanted.apps.iter();
    body.extend(apps.map(|app| format!("• {} ({})", app.name, app.id)));
    body.push(shortened(&wanted.reason));
    Question {
        title: tr!("Let the agent use these applications on this computer?").to_string(),
        body,
        choices: vec![
            tr!("Yes, in the background").to_string(),
            tr!("Yes, and use my pointer and keyboard when needed").to_string(),
            tr!("No").to_string(),
        ],
    }
}

pub fn decided(picked: Option<usize>) -> Decision {
    match picked {
        Some(0) => Decision::Background,
        Some(1) => Decision::Foreground,
        _ => Decision::Deny,
    }
}

#[cfg(test)]
mod tests;
