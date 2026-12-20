use super::{Overlaid, Personal, Store, kept};
use json::Value;
use sdk::hook::{Event, Hook, HookCtx, HookResult};

struct Configured {
    home: String,
    given: Vec<(String, Value)>,
    person: Option<Personal>,
}

pub fn configured(home: &str, given: Vec<(String, Value)>) -> Box<dyn Hook> {
    configured_for(None, home, given)
}

pub fn configured_for(
    person: Option<Personal>,
    home: &str,
    given: Vec<(String, Value)>,
) -> Box<dyn Hook> {
    Box::new(Configured {
        home: home.to_string(),
        given,
        person,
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
        let files = ctx.tools.files;
        let file: Box<dyn Store + '_> = match &self.person {
            Some(person) => Box::new(person.store(files, &self.home)),
            None => Box::new(kept(files, &self.home)),
        };
        let store = Overlaid {
            store: file.as_ref(),
            given: self.given.clone(),
        };
        match store.save_config(config) {
            Ok(()) => Ok(HookResult::default()),
            Err(problem) => Ok(HookResult::block(problem)),
        }
    }
}
