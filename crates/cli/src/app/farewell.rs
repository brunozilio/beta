use super::Repl;
use crate::screen::lock;
use std::env;
use ui::terminal::Out;
use ui::theme::Theme;

const RESUME: &str = "--resume";
const LABEL_WIDTH: usize = 10;
const MARGIN: &str = "  ";

pub(super) fn asked() -> Option<String> {
    let mut args = env::args().skip(1);
    args.find(|each| each == RESUME)?;
    Some(args.next().unwrap_or_default())
}

pub(super) fn leave(repl: &Repl<'_, Out>) {
    let session = &repl.app.session;
    if session.messages().is_empty() {
        return;
    }
    let mut term = lock(&repl.ui);
    let shown = card(term.theme(), &session.title(), session.id());
    term.farewell(shown);
}

fn card(theme: &Theme, title: &str, id: &str) -> String {
    let name = sys::brand::name();
    let logo = ui::banner::lines(name).unwrap_or_else(|| vec![name.to_string()]);
    let row = |label: &str, value: &str| {
        let label = theme.dim(&format!("{label:<LABEL_WIDTH$}"));
        format!("{MARGIN}{label}{}", theme.bold(value))
    };
    let title = sys::ansi::strip(title);
    let mut lines = vec![String::new()];
    lines.extend(
        logo.iter()
            .map(|each| format!("{MARGIN}{}", theme.accent(each))),
    );
    lines.push(String::new());
    lines.push(row("Session", title.trim()));
    lines.push(row("Continue", &format!("{name} {RESUME} {id}")));
    lines.push(String::new());
    lines.join("\n") + "\n"
}

#[cfg(test)]
mod tests {
    use super::*;
    use ui::theme::Level;

    #[test]
    fn the_card_names_the_session_and_the_command_that_brings_it_back() {
        let shown = card(&Theme::new(Level::Plain), "Fix the login\x1b[2J", "17-abc");
        let lines: Vec<&str> = shown.lines().collect();
        assert!(lines[1].starts_with("  ██"));
        assert!(lines.contains(&"  Session   Fix the login"));
        assert!(lines.contains(&"  Continue  beta --resume 17-abc"));
        assert!(!shown.contains('\x1b'));
    }
}
