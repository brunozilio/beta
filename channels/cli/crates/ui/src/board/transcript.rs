use crate::live::{Entry, Run};
use crate::theme::{self, BULLET, Theme};
use words::tr;

fn wrapped(text: &str, columns: usize) -> Vec<String> {
    text.split('\n')
        .flat_map(|line| theme::wrap(line, columns))
        .collect()
}

fn echoed(theme: &Theme, text: &str, columns: usize) -> Vec<String> {
    let shown = theme::echo(theme, text.trim(), columns.saturating_sub(3));
    shown.split('\n').map(str::to_string).collect()
}

pub fn transcript(theme: &Theme, run: &Run, columns: usize) -> Vec<String> {
    let mut out = vec![theme.dim(tr!("> From main"))];
    out.extend(echoed(theme, &run.prompt, columns));
    for entry in &run.entries {
        out.push(String::new());
        match entry {
            Entry::Person(text) => out.extend(echoed(theme, text, columns)),
            Entry::Step(step) => {
                let line = format!("{} {step}", theme.green(BULLET));
                out.extend(wrapped(&line, columns));
            }
            Entry::Text(text) => out.extend(wrapped(text.trim(), columns)),
            Entry::Result { ok, text } => {
                let preview = theme::result_preview(theme, text, !ok, columns);
                let branched = theme::branch(&preview);
                out.extend(branched.split('\n').map(str::to_string));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests;
