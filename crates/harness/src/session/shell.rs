use super::Session;

const SHELL_TIMEOUT_MS: u64 = 120_000;
const SHELL_MAX_CHARS: usize = 30_000;

fn clip(text: &str) -> String {
    sdk::cut(
        text,
        SHELL_MAX_CHARS,
        "run it again filtered with grep, head or tail",
    )
}

impl<'a> Session<'a> {
    pub fn shell(&mut self, command: &str) -> Result<String, String> {
        let command = command.trim();
        if command.is_empty() {
            return Err("type a command after !, for example !git status".to_string());
        }
        let front = self.host.front;
        let output =
            self.host
                .shell
                .run_until(command, &self.host.root, SHELL_TIMEOUT_MS, &|| {
                    front.cancelled()
                })?;
        let status = if front.cancelled() {
            Some("(interrupted)".to_string())
        } else {
            (output.status != 0).then(|| format!("(exit {})", output.status))
        };
        let shown = [Some(output.text.trim_end().to_string()), status]
            .into_iter()
            .flatten()
            .filter(|piece| !piece.is_empty())
            .collect::<Vec<_>>()
            .join("\n");
        self.ran.push(format!(
            "{}\n<bash-input>{command}</bash-input>\n<bash-output>{}</bash-output>",
            self.parts.prompts.shell_ran,
            clip(&shown)
        ));
        Ok(shown)
    }
}
