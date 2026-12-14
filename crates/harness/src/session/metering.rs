use super::Session;

impl Session<'_> {
    pub fn metering(&self) -> bool {
        self.saved.meter != Some(false)
    }

    pub fn set_metering(&mut self, on: bool) -> Result<(), String> {
        self.saved.meter = Some(on);
        self.save()
    }
}
