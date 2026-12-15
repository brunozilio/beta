use sdk::ports::{Output, Shell};

pub const COMMAND: &str = "workflow";
const ASK_MS: u64 = 120_000;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Runner {
    pub program: String,
    pub home: String,
    pub environment: Vec<(String, String)>,
}

pub fn quoted(text: &str) -> String {
    format!("'{}'", text.replace('\'', "'\\''"))
}

pub fn fresh_run(workflow: &str, now_ms: i64, token: &str) -> String {
    format!("{workflow}-{now_ms}-{token}")
}

impl Runner {
    pub fn line(&self, args: &[&str]) -> Result<String, String> {
        if self.program.is_empty() {
            return Err(
                "this session cannot start a workflow run; open the program in a terminal to run one"
                    .to_string(),
            );
        }
        let words: Vec<String> = args.iter().map(|arg| quoted(arg)).collect();
        Ok(format!(
            "{}={} exec {} {COMMAND} {}",
            sys::brand::variable("HOME"),
            quoted(&self.home),
            quoted(&self.program),
            words.join(" ")
        ))
    }

    fn pairs(&self) -> Vec<(&str, &str)> {
        let pairs = self.environment.iter();
        pairs
            .map(|(name, value)| (name.as_str(), value.as_str()))
            .collect()
    }

    pub fn start(&self, shell: &dyn Shell, folder: &str, args: &[&str]) -> Result<String, String> {
        shell.start_with(&self.line(args)?, folder, &self.pairs())
    }

    pub fn ask(&self, shell: &dyn Shell, folder: &str, args: &[&str]) -> Result<Output, String> {
        shell.run_with(&self.line(args)?, folder, ASK_MS, &self.pairs())
    }
}

pub fn job(command: &str) -> Option<String> {
    let (_, rest) = command.rsplit_once(&format!(" {COMMAND} "))?;
    let words: Vec<&str> = rest.split(' ').take(2).collect();
    let words: Vec<String> = words
        .iter()
        .map(|word| word.trim_matches('\'').to_string())
        .collect();
    Some(words.join(" "))
}

#[cfg(test)]
mod tests;
