use super::Session;
use sdk::front::Show;
use sdk::ports::Watch;

const SHELL_TIMEOUT_MS: u64 = 120_000;
const SHELL_MAX_CHARS: usize = 30_000;

fn clip(text: &str) -> String {
    sdk::cut(
        text,
        SHELL_MAX_CHARS,
        "run it again filtered with grep, head or tail",
    )
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ran {
    pub shown: String,
    pub ok: bool,
}

impl<'a> Session<'a> {
    pub fn shell(&mut self, command: &str) -> Result<Ran, String> {
        let command = command.trim();
        if command.is_empty() {
            return Err("type a command after !, for example !git status".to_string());
        }
        let front = self.host.front;
        let watch = Watch {
            stop: &|| front.cancelled(),
            printed: &|text| front.show(&Show::Running(text)),
        };
        front.show(&Show::Running(""));
        let output =
            self.host
                .shell
                .run_watched(command, &self.host.root, SHELL_TIMEOUT_MS, &[], &watch)?;
        let interrupted = front.cancelled();
        let status = if interrupted {
            Some("(interrupted)".to_string())
        } else {
            (output.status != 0).then(|| format!("(exit {})", output.status))
        };
        let text = sys::ansi::as_shown(&output.text);
        let shown = [Some(text.trim_end().to_string()), status]
            .into_iter()
            .flatten()
            .filter(|piece| !piece.is_empty())
            .collect::<Vec<_>>()
            .join("\n");
        self.commanded = Some(command.to_string());
        self.ran.push(format!(
            "{}\n<bash-input>{command}</bash-input>\n<bash-output>{}</bash-output>",
            self.parts.prompts.shell_ran,
            clip(&shown)
        ));
        Ok(Ran {
            shown,
            ok: interrupted || output.status == 0,
        })
    }
}
