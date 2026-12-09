use super::{auth, idc};
use crate::support::flow::post;
use crate::support::oauth::challenge;
use crate::support::regional;
use idc::{Client, Portal};
use sdk::ports::Listening;
use sdk::{Ctx, TokenAnswer, Tokens};

const PORTAL_CALLBACK: &str = "/signin/callback";

fn profile(ctx: &Ctx, access: &str) -> Result<String, String> {
    let agent = ctx.settings.get("user_agent_runtime");
    for region in ctx.settings.words("profile_regions") {
        let headers = vec![
            crate::support::bearer(access),
            crate::support::pair("content-type", "application/x-amz-json-1.0"),
            crate::support::pair("x-amz-target", super::PROFILES),
            crate::support::pair("user-agent", agent),
            crate::support::pair("x-amz-user-agent", agent),
        ];
        let url = regional(ctx.settings.get("q_url"), &region);
        let Ok(reached) = ctx.http.post(&url, &headers, r#"{"maxResults":10}"#) else {
            continue;
        };
        if let Some(arn) = idc::first_profile(reached.status, &reached.body) {
            return Ok(arn);
        }
    }
    Err("signed in, but this account has no Kiro profile; ask your organization's administrator to add you to one".to_string())
}

fn organization(
    ctx: &Ctx,
    client: &Client,
    code: &str,
    verifier: &str,
    redirect: &str,
) -> Result<Tokens, String> {
    let reached = post(ctx, &idc::exchange(ctx, client, code, verifier, redirect))?;
    let mut tokens = idc::tokens(
        client,
        &TokenAnswer {
            status: reached.status,
            body: &reached.body,
            previous: None,
            now_ms: ctx.clock.now_ms(),
        },
    )?;
    tokens.account_id = profile(ctx, &tokens.access_token)?;
    Ok(tokens)
}

fn social(
    ctx: &Ctx,
    answer: usize,
    query: &str,
    listened: &Listening,
    verifier: &str,
) -> Result<Tokens, String> {
    let code = match ctx.callback.code(answer) {
        Ok(code) => {
            ctx.callback.finish(answer, None)?;
            code
        }
        Err(error) => {
            ctx.callback.finish(answer, Some(&error))?;
            return Err(error);
        }
    };
    let back = auth::redirect(&listened.redirect, query)?;
    let reached = post(ctx, &auth::exchange(ctx, &code, verifier, &back))?;
    auth::tokens(&TokenAnswer {
        status: reached.status,
        body: &reached.body,
        previous: None,
        now_ms: ctx.clock.now_ms(),
    })
}

fn failing<T>(ctx: &Ctx, answer: usize, result: Result<T, String>) -> Result<T, String> {
    if let Err(error) = &result {
        ctx.callback.finish(answer, Some(error))?;
    }
    result
}

fn organization_sign_in(
    ctx: &Ctx,
    answer: usize,
    listened: &Listening,
    start_url: &str,
    region: &str,
) -> Result<Tokens, String> {
    let redirect = ctx
        .settings
        .get("organization_redirect")
        .replace("{port}", &listened.port.to_string());
    let client = failing(
        ctx,
        answer,
        (|| {
            let reached = post(ctx, &idc::register(ctx, region, start_url, &redirect))?;
            idc::registered(region, reached.status, &reached.body)
        })(),
    )?;
    let verifier = ctx.random.token(64);
    let state = ctx.random.token(32);
    let to = idc::authorize(ctx, &client, &redirect, &state, &challenge(&verifier));
    ctx.callback.redirect(answer, &to)?;
    let back = ctx.callback.next(listened.listener, &state, &[])?.answer;
    let signed = (|| {
        let code = ctx.callback.code(back)?;
        organization(ctx, &client, &code, &verifier, &redirect)
    })();
    let tokens = failing(ctx, back, signed)?;
    ctx.callback.finish(back, None)?;
    Ok(tokens)
}

pub fn sign_in(ctx: &Ctx) -> Result<Tokens, String> {
    let port = crate::support::flow::callback_port(ctx)?;
    let listened = ctx
        .callback
        .listen(port, ctx.settings.get("callback_path"))?;
    let verifier = ctx.random.token(64);
    let state = ctx.random.token(32);
    let url = auth::portal(ctx, &challenge(&verifier), &state, &listened.redirect);
    ctx.browser.open(&url, None)?;
    let arrived = ctx
        .callback
        .next(listened.listener, &state, &[PORTAL_CALLBACK])?;
    let found = failing(
        ctx,
        arrived.answer,
        idc::portal_answer(ctx, &arrived.path, &arrived.query),
    )?;
    match found {
        Portal::Social => social(ctx, arrived.answer, &arrived.query, &listened, &verifier),
        Portal::Organization { start_url, region } => {
            organization_sign_in(ctx, arrived.answer, &listened, &start_url, &region)
        }
    }
}
