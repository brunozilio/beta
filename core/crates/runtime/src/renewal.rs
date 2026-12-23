use sdk::{Config, Credentials, Ctx, Provider, Renewal, TokenAnswer, Tokens};

const NO_RENEWAL: &str = "this sign-in cannot be renewed; sign in again";
const HIDDEN: &str = "[hidden]";
const TRIES: u8 = 2;

#[derive(Default)]
pub struct Renewals {
    tried: u8,
    made: bool,
}

impl Renewals {
    pub fn open(&self) -> bool {
        !self.made && self.tried < TRIES
    }

    pub fn renew(
        &mut self,
        (provider, credentials): (&dyn Provider, &dyn Credentials),
        ctx: &Ctx,
        refused: &Config,
    ) -> Result<Renewal, String> {
        self.tried += 1;
        let renew = |kept: &Config| {
            let previous = kept.auth.as_ref().ok_or(NO_RENEWAL)?;
            let tokens = renewed(provider, ctx, previous);
            Ok(Config {
                auth: Some(tokens.map_err(|why| hidden(&why, previous))?),
                ..kept.clone()
            })
        };
        let renewal = credentials.renewed(refused, &renew)?;
        self.made = renewal.made;
        Ok(renewal)
    }
}

fn hidden(why: &str, tokens: &Tokens) -> String {
    let secrets = [&tokens.access_token, &tokens.refresh_token];
    let secrets = secrets.into_iter().filter(|secret| !secret.is_empty());
    secrets.fold(why.to_string(), |why, secret| why.replace(secret, HIDDEN))
}

pub fn unkept(why: &str) -> String {
    format!(
        "The sign-in was renewed but could not be kept, so another session may ask you to sign in again: {why}"
    )
}

fn renewed(provider: &dyn Provider, ctx: &Ctx, previous: &Tokens) -> Result<Tokens, String> {
    let session = provider.session().ok_or(NO_RENEWAL)?;
    let form = session.refresh(ctx, previous).ok_or(NO_RENEWAL)?;
    let mut headers = vec![("content-type".to_string(), form.content_type.to_string())];
    headers.extend(form.headers.iter().cloned());
    let reply = ctx.http.post(&form.url, &headers, &form.body)?;
    let answer = TokenAnswer {
        status: reply.status,
        body: &reply.body,
        previous: Some(previous),
        now_ms: ctx.clock.now_ms(),
    };
    session.tokens(ctx, &answer)
}

#[cfg(test)]
mod tests;
