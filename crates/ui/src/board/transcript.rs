use crate::live::{Entry, Run};
use crate::theme::{self, BULLET, Theme};
use sys::tr;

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
                let branched = theme::branch(theme, &preview);
                out.extend(branched.split('\n').map(str::to_string));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::live::Live;
    use crate::theme::Level;

    #[test]
    fn a_run_shows_where_it_came_from_its_prompt_and_everything_it_did_and_was_told() {
        let theme = Theme::new(Level::Plain);
        let mut live = Live::default();
        live.start("explore-1", "explore", "Look", "find the proxy");
        live.step("explore-1", "grep proxy");
        live.result("explore-1", true, "src/proxy.rs");
        live.told(1, "only src");
        live.said("explore-1", "It is in src/proxy.rs.");
        let run = live.find(1).expect("run");
        let text = transcript(&theme, run, 60).join("\n");
        let call = format!("{BULLET} grep proxy");
        for part in [
            "> From main\n❯ find the proxy",
            call.as_str(),
            "⎿  src/proxy.rs",
            "❯ only src",
            "It is in src/proxy.rs.",
        ] {
            assert!(text.contains(part), "{part} missing in {text}");
        }
    }
}
