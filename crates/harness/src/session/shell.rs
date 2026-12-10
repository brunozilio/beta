use super::Session;

const SHELL_TIMEOUT_MS: u64 = 120_000;
const SHELL_MAX_CHARS: usize = 30_000;

fn clip(text: &str) -> String {
    if text.chars().count() <= SHELL_MAX_CHARS {
        return text.to_string();
    }
    let kept: String = text.chars().take(SHELL_MAX_CHARS).collect();
    format!("{kept}\n... output cut at {SHELL_MAX_CHARS} characters")
}

impl<'a> Session<'a> {
    pub fn shell(&mut self, command: &str) -> Result<String, String> {
        let command = command.trim();
        if command.is_empty() {
            return Err("type a command after !, for example !git status".to_string());
        }
        let output = self
            .host
            .shell
            .run(command, &self.host.root, SHELL_TIMEOUT_MS)?;
        let status = (output.status != 0).then(|| format!("(exit {})", output.status));
        let shown = [Some(output.text.trim_end().to_string()), status]
            .into_iter()
            .flatten()
            .filter(|piece| !piece.is_empty())
            .collect::<Vec<_>>()
            .join("\n");
        self.ran.push(format!(
            "The user ran a shell command in the project root.\n<bash-input>{command}</bash-input>\n<bash-output>{}</bash-output>",
            clip(&shown)
        ));
        Ok(shown)
    }
}
