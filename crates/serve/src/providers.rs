use crate::link::{Link, field, text};
use crate::reach;
use json::Value;
use sdk::{Config, Credentials, Instance, Settings};
use std::sync::Arc;
use wire::codec::{Wire, get};
use wire::peer::Peer;
use wire::provider::{Declared, Remote, unlent};

struct Kept {
    provider: String,
    link: Arc<Link>,
}

impl Credentials for Kept {
    fn get(&self) -> Result<Option<Config>, String> {
        let params = vec![field("provider", text(&self.provider))];
        let answer = self.link.call("credentials.get", params, &reach::absent)?;
        <Option<Config> as Wire>::take(&answer).map_err(|error| {
            format!(
                "the sign-in of {} came in a shape the engine does not read ({error}); answer a Config or null",
                self.provider
            )
        })
    }

    fn put(&self, config: &Config) -> Result<(), String> {
        let params = vec![
            field("provider", text(&self.provider)),
            field("config", config.put()),
        ];
        self.link
            .call("credentials.put", params, &reach::absent)
            .map(|_| ())
            .map_err(String::from)
    }
}

pub(crate) fn instance(
    value: &Value,
    peer: &Arc<Peer>,
    link: &Arc<Link>,
) -> Result<Instance<'static>, String> {
    let declared: Declared = get(value, "declared")?;
    let given: Option<Settings> = get(value, "settings")?;
    let defaults = Settings::from_defaults(&declared.settings);
    let settings = given
        .unwrap_or_default()
        .pairs()
        .iter()
        .fold(defaults, |settings, (key, value)| settings.with(key, value));
    let provider = declared.info.id.to_string();
    Ok(Instance {
        provider: Arc::new(Remote::new(Arc::clone(peer), declared, unlent)),
        credentials: Arc::new(Kept {
            provider,
            link: Arc::clone(link),
        }),
        settings,
    })
}
