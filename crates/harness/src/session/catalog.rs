use super::Host;
use crate::engine::ctx;
use crate::saved::Saved;
use sdk::{Config, Ctx, Kind, Model, Provider, Refused};

const PAGES: usize = 20;

struct Unlisted {
    renewable: bool,
    message: String,
}

impl From<String> for Unlisted {
    fn from(message: String) -> Self {
        Unlisted {
            renewable: false,
            message,
        }
    }
}

pub(super) fn catalog(
    provider: &dyn Provider,
    host: &Host,
    saved: &Saved,
    config: &mut Config,
) -> Result<Vec<Model>, String> {
    let settings = saved.settings(provider.info().id, provider.settings());
    let ctx = ctx(host, &settings);
    let unlisted = match pages(provider, host, &ctx, config) {
        Ok(models) => return Ok(models),
        Err(unlisted) => unlisted,
    };
    let previous = match (&config.auth, unlisted.renewable) {
        (Some(previous), true) => previous,
        _ => return Err(unlisted.message),
    };
    let tokens = runtime::renewed(provider, &ctx, previous).map_err(|error| {
        format!("the sign-in expired and could not be renewed ({error}); sign in again")
    })?;
    config.auth = Some(tokens);
    pages(provider, host, &ctx, config).map_err(|unlisted| unlisted.message)
}

fn pages(
    provider: &dyn Provider,
    host: &Host,
    ctx: &Ctx,
    config: &Config,
) -> Result<Vec<Model>, Unlisted> {
    let id = provider.info().id;
    let mut models = Vec::new();
    let mut after = String::new();
    for _ in 0..PAGES {
        let Some(call) = provider.catalog(ctx, config, &after) else {
            break;
        };
        let reply = match &call.body {
            Some(body) => host.http.post(&call.url, &call.headers, body)?,
            None => host.http.get(&call.url, &call.headers)?,
        };
        if reply.status >= 400 {
            return Err(refused(provider, reply.status, &reply.body));
        }
        let value = json::parse(&reply.body)
            .map_err(|_| format!("{id} answered the model list with something that is not JSON"))?;
        let page = provider.page(ctx, config, &value)?;
        models.extend(page.models);
        match page.next {
            Some(next) if !next.is_empty() => after = next,
            _ => break,
        }
    }
    Ok(provider.finish(ctx, config, models))
}

fn refused(provider: &dyn Provider, status: u16, body: &str) -> Unlisted {
    let refusal = provider.classify(&Refused {
        status,
        headers: &[],
        body,
    });
    let retries = provider
        .session()
        .is_some_and(|session| session.retries_after_refresh(status));
    Unlisted {
        renewable: retries || refusal.kind == Kind::Unauthorized,
        message: refusal.message,
    }
}
