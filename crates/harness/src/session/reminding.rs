use super::Session;
use crate::switches::{reminded, switched};

impl Session<'_> {
    pub fn reminders(&self) -> Vec<(&'static str, bool)> {
        let setting = self.saved.reminders.as_ref();
        let all = self.parts.reminders.iter().map(|reminder| reminder.name());
        all.map(|name| (name, reminded(setting, name))).collect()
    }

    pub fn metering(&self) -> bool {
        self.saved.meter != Some(false)
    }

    pub fn set_metering(&mut self, on: bool) -> Result<(), String> {
        self.saved.meter = Some(on);
        self.save()
    }

    pub fn set_reminder(&mut self, name: &str, on: bool) -> Result<(), String> {
        let names: Vec<&str> = self.reminders().into_iter().map(|(name, _)| name).collect();
        if !names.contains(&name) {
            return Err(format!(
                "there is no reminder named {name}; use one of: {}",
                names.join(", ")
            ));
        }
        self.saved.reminders = switched(self.saved.reminders.as_ref(), &names, name, on);
        self.save()
    }
}
