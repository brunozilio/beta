use super::Host;
use crate::engine::ctx;
use sdk::{Config, Ctx, Instance, Kind, Model, Provider, Refused};

const PAGES: usize = 20;

pub(super) struct Unlisted {
    pub(super) renewable: bool,
    pub(super) message: String,
}

impl From<String> for Unlisted {
    fn from(message: String) -> Self {
        Unlisted {
            renewable: false,
            message,
        }
    }
}

pub(crate) fn catalog(
    instance: &Instance,
    host: &Host,
    config: &mut Config,
) -> Result<Vec<Model>, String> {
    let provider = instance.provider.as_ref();
    let ctx = ctx(host, &instance.settings);
    let unlisted = match pages(provider, host, &ctx, config) {
        Ok(models) => return Ok(models),
        Err(unlisted) => unlisted,
    };
    if !unlisted.renewable || !renewed(provider, &ctx, config)? {
        return Err(unlisted.message);
    }
    pages(provider, host, &ctx, config).map_err(|unlisted| unlisted.message)
}

pub(super) fn renewed(
    provider: &dyn Provider,
    ctx: &Ctx,
    config: &mut Config,
) -> Result<bool, String> {
    let Some(previous) = &config.auth else {
        return Ok(false);
    };
    let tokens = runtime::renewed(provider, ctx, previous).map_err(|error| {
        format!("the sign-in expired and could not be renewed ({error}); sign in again")
    })?;
    config.auth = Some(tokens);
    Ok(true)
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
        let Some(call) = provider.catalog(ctx, config, &after)? else {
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
    Ok(provider.finish(ctx, config, models)?)
}

pub(super) fn refused(provider: &dyn Provider, status: u16, body: &str) -> Unlisted {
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
