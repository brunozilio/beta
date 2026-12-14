use crate::app::App;
use crate::slash;

const ROUNDS: usize = 5;
const NOTE: &str = "These are the outcomes of the commands you asked for with RunSlashCommand, not a message from the person. The person may have closed a command's screen without changing anything, so check its effect before relying on it, such as with ConnectorGet for a service.";

impl App<'_> {
    pub(crate) fn asked(&mut self) -> Result<(), String> {
        for _ in 0..ROUNDS {
            let asked = self.commands.take();
            if asked.is_empty() {
                return Ok(());
            }
            let outcomes: Vec<String> = asked.iter().map(|command| self.ran(command)).collect();
            if self.once(&outcomes.join("\n"), Some(NOTE))? {
                break;
            }
        }
        self.commands.take();
        Ok(())
    }

    fn ran(&mut self, command: &str) -> String {
        match slash::by_agent(self, command) {
            Ok(()) => format!("{command} → finished"),
            Err(problem) => {
                slash::failed(self, command, &problem).ok();
                format!("{command} → failed: {problem}")
            }
        }
    }
}
