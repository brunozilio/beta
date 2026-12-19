use crate::{Host, Plugins};
use builtin::signin::Signins;
use harness::Session;
use sdk::{Config, Ctx};

const PROVIDERS: &str = "providers";

pub fn connect(
    (session, signins, host, plugins): (&mut Session, &Signins, &Host, &dyn Plugins),
    id: &str,
    fields: &[(String, String)],
) -> Result<(), String> {
    let provider = signins.provider(id)?;
    let settings = signins.settings(id);
    let ctx = Ctx {
        settings: &settings,
        platform: &host.platform,
        http: host.http,
        clock: host.clock,
        random: host.random,
        browser: host.lent.browser,
        callback: host.lent.callback,
    };
    let field = |wanted: &str| {
        let found = fields.iter().find(|(name, _)| name == wanted);
        found.map_or("", |(_, value)| value.trim())
    };
    let (key, address) = (field("key"), field("address"));
    let config = match key.is_empty() && address.is_empty() {
        true => plugins.sign_in(id, &ctx)?,
        false => Config {
            api_key: key.to_string(),
            base_url: address.trim_end_matches('/').to_string(),
            ..Config::default()
        },
    };
    provider.check(&config)?;
    let before = signins.config(id).filter(|_| !signins.lent(id));
    signins.connect(id, config)?;
    session.forget(id);
    let listed = match address.is_empty() {
        true => Ok(Vec::new()),
        false => session.relist(id),
    };
    if let Err(error) = listed {
        match before {
            Some(before) => signins.connect(id, before)?,
            None => signins.disconnect(id)?,
        }
        session.forget(id);
        return Err(format!("{address} did not list its models: {error}"));
    }
    keep(session, signins)
}

pub fn disconnect(session: &mut Session, signins: &Signins, id: &str) -> Result<(), String> {
    signins.disconnect(id)?;
    session.forget(id);
    if session.model().starts_with(&format!("{id}:")) {
        session.set_model("")?;
    }
    keep(session, signins)
}

pub fn keep(session: &mut Session, signins: &Signins) -> Result<(), String> {
    session.set_section(PROVIDERS, Some(signins.providers()))
}
