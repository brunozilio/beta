use super::{Overlaid, Store, kept};
use json::Value;
use sdk::hook::{Event, Hook, HookCtx, HookResult};

struct Configured {
    home: String,
    given: Vec<(String, Value)>,
}

pub fn configured(home: &str, given: Vec<(String, Value)>) -> Box<dyn Hook> {
    Box::new(Configured {
        home: home.to_string(),
        given,
    })
}

impl Hook for Configured {
    fn name(&self) -> &str {
        "settings_file"
    }

    fn event(&self) -> &str {
        "SettingsSaved"
    }

    fn run(&self, ctx: &HookCtx, event: &Event) -> Result<HookResult, String> {
        let Event::SettingsSaved {
            config,
            changed: true,
        } = event
        else {
            return Ok(HookResult::default());
        };
        let file = kept(ctx.tools.files, &self.home);
        let store = Overlaid {
            store: &file,
            given: self.given.clone(),
        };
        match store.save_config(config) {
            Ok(()) => Ok(HookResult::default()),
            Err(problem) => Ok(HookResult::block(problem)),
        }
    }
}
