use super::FakeHost;
use sdk::{Ctx, Platform, Setting, Settings};

pub struct Env {
    pub host: FakeHost,
    pub settings: Settings,
    pub platform: Platform,
}

impl Env {
    pub fn new(schema: &[Setting], host: FakeHost) -> Self {
        Env {
            host,
            settings: Settings::from_defaults(schema),
            platform: Platform {
                os: "linux".to_string(),
                arch: "x86_64".to_string(),
            },
        }
    }

    pub fn ctx(&self) -> Ctx<'_> {
        Ctx {
            settings: &self.settings,
            platform: &self.platform,
            http: &self.host,
            clock: &self.host,
            random: &self.host,
            browser: &self.host,
            callback: &self.host,
        }
    }
}

pub fn header<'a>(headers: &'a [(String, String)], name: &str) -> Option<&'a str> {
    headers
        .iter()
        .find(|(key, _)| key.eq_ignore_ascii_case(name))
        .map(|(_, value)| value.as_str())
}

pub fn subscription() -> sdk::Config {
    let auth = sdk::Tokens {
        access_token: "access-1".to_string(),
        refresh_token: "refresh-1".to_string(),
        account_id: "account-1".to_string(),
        expires_at: Some("2099-01-01T00:00:00Z".to_string()),
        ..sdk::Tokens::default()
    };
    sdk::Config {
        auth: Some(auth),
        ..sdk::Config::default()
    }
}

pub fn keyed(key: &str) -> sdk::Config {
    sdk::Config {
        api_key: key.to_string(),
        ..sdk::Config::default()
    }
}

pub fn model_of(provider: &str, id: &str, caps: sdk::Capabilities) -> sdk::Model {
    let mut model = sdk::Model::new(provider, id, id);
    model.capabilities = Some(caps);
    model
}

pub fn encode(
    provider: &dyn sdk::Provider,
    env: &Env,
    turn: &sdk::Turn,
    model: Option<&sdk::Model>,
    config: &sdk::Config,
) -> Result<sdk::Request, sdk::Refusal> {
    let ctx = env.ctx();
    let base = if config.base_url.is_empty() {
        provider.base(&ctx, config)
    } else {
        config.base_url.trim_end_matches('/').to_string()
    };
    provider.encode(
        &ctx,
        &sdk::EncodeInput {
            turn,
            model,
            config,
            base: &base,
        },
    )
}

pub fn turn_of(model: &str, effort: &str) -> sdk::Turn {
    sdk::Turn {
        model: model.to_string(),
        effort: effort.to_string(),
        ..crate::ai_providers::wires::testing::turn()
    }
}

pub fn classified(
    provider: &dyn sdk::Provider,
    status: u16,
    body: &str,
    headers: &[(String, String)],
) -> sdk::Refusal {
    provider.classify(&sdk::Refused {
        status,
        headers,
        body,
    })
}
