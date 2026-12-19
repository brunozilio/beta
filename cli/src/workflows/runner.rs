use sdk::ports::{Output, Shell};
use std::fmt;
use std::sync::Arc;

pub const COMMAND: &str = "workflow";
const ASK_MS: u64 = 120_000;

type Granting = Arc<dyn Fn(&str) + Send + Sync>;

#[derive(Clone, Default)]
pub struct Granted(Option<Granting>);

impl Granted {
    pub fn by(grant: impl Fn(&str) + Send + Sync + 'static) -> Granted {
        Granted(Some(Arc::new(grant)))
    }

    fn line(&self, line: String) -> String {
        if let Some(grant) = &self.0 {
            grant(&line);
        }
        line
    }
}

impl fmt::Debug for Granted {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str("Granted")
    }
}

impl PartialEq for Granted {
    fn eq(&self, _: &Granted) -> bool {
        true
    }
}

impl Eq for Granted {}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Runner {
    pub granted: Granted,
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
        let line = self.granted.line(self.line(args)?);
        shell.start_with(&line, folder, &self.pairs())
    }

    pub fn ask(&self, shell: &dyn Shell, folder: &str, args: &[&str]) -> Result<Output, String> {
        let line = self.granted.line(self.line(args)?);
        shell.run_with(&line, folder, ASK_MS, &self.pairs())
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
