use sdk::hook::{Event, Hook, HookCtx, HookResult};

struct Configured(&'static str);

pub fn configured(path: &'static str) -> Box<dyn Hook> {
    Box::new(Configured(path))
}

impl Hook for Configured {
    fn name(&self) -> &str {
        "settings_file"
    }

    fn event(&self) -> &str {
        "SettingsSaved"
    }

    fn run(&self, ctx: &HookCtx, event: &Event) -> Result<HookResult, String> {
        if let Event::SettingsSaved {
            config,
            changed: true,
        } = event
        {
            ctx.tools.files.write(self.0, &config.to_json())?;
        }
        Ok(HookResult::default())
    }
}
