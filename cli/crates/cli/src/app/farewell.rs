use super::Repl;
use crate::screen::lock;
use std::env;
use ui::terminal::Out;
use ui::theme::Theme;
use words::tr;

const RESUME: &str = "--resume";
const LABEL_WIDTH: usize = 10;
const MARGIN: &str = "  ";

pub(crate) fn asked() -> Option<String> {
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
        card(
            &theme,
            &repl.app.kept().heading(session.id(), session.messages()),
            session.id(),
        )
    };
    term.farewell(shown);
}

pub(crate) fn ended(theme: &Theme) -> String {
    said(theme, tr!("Session ended."))
}

pub(crate) fn said(theme: &Theme, text: &str) -> String {
    framed(&[format!("{MARGIN}{}", theme.dim(text))])
}

pub(crate) fn left(theme: &Theme, continued: &str) -> String {
    framed(&[labelled(theme, tr!("Continue"), continued)])
}

fn labelled(theme: &Theme, label: &str, value: &str) -> String {
    let label = theme.dim(&format!("{label:<LABEL_WIDTH$}"));
    format!("{MARGIN}{label}{}", theme.bold(value))
}

fn framed(rows: &[String]) -> String {
    rows.iter()
        .map(|row| format!("{row}\n"))
        .collect::<String>()
        + "\n"
}

pub(crate) fn card(theme: &Theme, title: &str, id: &str) -> String {
    let name = sys::brand::name();
    let row = |label: &str, value: &str| labelled(theme, label, value);
    let title = toolbox::ansi::strip(title);
    let rows = [
        row(tr!("Session"), title.trim()),
        row(tr!("Continue"), &format!("{name} {RESUME} {id}")),
    ];
    framed(&rows)
}

#[cfg(test)]
mod tests;
