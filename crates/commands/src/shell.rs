use crate::Host;
use sdk::front::Show;
use sdk::ports::Watch;

const SHELL_TIMEOUT_MS: u64 = 120_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ran {
    pub shown: String,
    pub ok: bool,
}

pub fn run(host: &Host, command: &str) -> Result<Ran, String> {
    let command = command.trim();
    if command.is_empty() {
        return Err("type a command after !, for example !git status".to_string());
    }
    let front = host.front;
    let watch = Watch {
        stop: &|| front.cancelled(),
        printed: &|text| front.show(&Show::Running(text)),
    };
    front.show(&Show::Running(""));
    let output = host
        .lent
        .shell
        .run_watched(command, &host.root, SHELL_TIMEOUT_MS, &[], &watch)?;
    let interrupted = front.cancelled();
    let status = match interrupted {
        true => Some("(interrupted)".to_string()),
        false => (output.status != 0).then(|| format!("(exit {})", output.status)),
    };
    let text = toolbox::ansi::as_shown(&output.text);
    let shown = [Some(text.trim_end().to_string()), status]
        .into_iter()
        .flatten()
        .filter(|piece| !piece.is_empty())
        .collect::<Vec<_>>()
        .join("\n");
    Ok(Ran {
        shown,
        ok: interrupted || output.status == 0,
    })
}

#[cfg(test)]
mod tests;
