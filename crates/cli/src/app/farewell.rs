use super::Repl;
use crate::screen::lock;
use std::env;
use sys::tr;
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
    let mut term = lock(&repl.ui);
    let theme = *term.theme();
    let shown = if session.messages().is_empty() {
        ended(&theme)
    } else {
        card(&theme, &session.title(), session.id())
    };
    term.farewell(shown);
}

fn ended(theme: &Theme) -> String {
    framed(&[format!("{MARGIN}{}", theme.dim(tr!("Session ended.")))])
}

fn framed(rows: &[String]) -> String {
    rows.iter()
        .map(|row| format!("{row}\n"))
        .collect::<String>()
        + "\n"
}

fn card(theme: &Theme, title: &str, id: &str) -> String {
    let name = sys::brand::name();
    let row = |label: &str, value: &str| {
        let label = theme.dim(&format!("{label:<LABEL_WIDTH$}"));
        format!("{MARGIN}{label}{}", theme.bold(value))
    };
    let title = sys::ansi::strip(title);
    let rows = [
        row(tr!("Session"), title.trim()),
        row(tr!("Continue"), &format!("{name} {RESUME} {id}")),
    ];
    framed(&rows)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ui::theme::Level;

    #[test]
    fn the_card_names_the_session_and_the_command_that_brings_it_back_below_the_welcome() {
        let shown = card(&Theme::new(Level::Plain), "Fix the login\x1b[2J", "17-abc");
        let lines: Vec<&str> = shown.lines().collect();
        assert_eq!(lines[0], "  Session   Fix the login");
        assert_eq!(
            lines[1],
            format!("  Continue  {} --resume 17-abc", sys::brand::name())
        );
        assert!(!shown.contains('\x1b'));
    }

    #[test]
    fn a_session_without_messages_only_says_it_ended() {
        let shown = ended(&Theme::new(Level::Plain));
        let lines: Vec<&str> = shown.lines().collect();
        assert_eq!(lines, ["  Session ended.", ""]);
        assert!(!shown.contains(RESUME));
    }
}
