mod center;
mod idc;
mod social;

use super::Kiro;
use crate::support::flow::post;
use crate::support::oauth::{challenge, query_value};
use crate::support::regional;
use idc::{Client, Portal};
use sdk::ports::{Arrival, Listening};
use sdk::{Ctx, Form, Session, TokenAnswer, Tokens};

const PORTAL_CALLBACK: &str = "/signin/callback";

fn profile(ctx: &Ctx, access: &str) -> Result<String, String> {
    let agent = ctx.settings.get("user_agent_runtime");
    for region in ctx.settings.words("profile_regions") {
        let headers = vec![
            crate::support::bearer(access),
            crate::support::pair("content-type", "application/x-amz-json-1.0"),
            crate::support::pair("x-amz-target", crate::kiro::PROFILES),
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
    let back = social::redirect(&listened.redirect, query)?;
    let reached = post(ctx, &social::exchange(ctx, &code, verifier, &back))?;
    social::tokens(&TokenAnswer {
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

fn agreed(ctx: &Ctx, answer: usize, start_url: &str, region: &str) -> Result<(), String> {
    let named = center::named(start_url);
    let asked = ctx.callback.confirm(
        answer,
        &format!(
            "Kiro's sign-in page asks to sign in through the organization {named} in the AWS region {region}. Continue only if that is your organization."
        ),
    );
    let refusal = match asked {
        Ok(true) => return Ok(()),
        Ok(false) => format!(
            "the sign-in stopped because the organization {named} in the AWS region {region} was not confirmed in the browser; start it again, or set idc_start_url and idc_region to your organization"
        ),
        Err(error) => format!(
            "the organization {named} could not be confirmed in the browser ({error}); update the program, or set idc_start_url and idc_region to your organization, and sign in again"
        ),
    };
    let _ = ctx.callback.finish(answer, Some(&refusal));
    Err(refusal)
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

fn in_own_tab(
    ctx: &Ctx,
    (arrived, state): (&Arrival, &str),
    listened: &Listening,
    work: impl FnOnce(usize) -> Result<Tokens, String>,
) -> Result<Tokens, String> {
    if query_value(&arrived.query, "state").as_deref() == Some(state) {
        return work(arrived.answer);
    }
    let again = ctx.random.token(32);
    let tab = format!("{}?state={again}", listened.redirect);
    let done = ctx
        .browser
        .open(&tab, None)
        .and_then(|()| ctx.callback.next(listened.listener, &again, &[]))
        .and_then(|bound| work(bound.answer));
    let _ = ctx
        .callback
        .finish(arrived.answer, done.as_ref().err().map(String::as_str));
    done
}

pub fn sign_in(ctx: &Ctx) -> Result<Tokens, String> {
    let pinned = center::pinned(ctx)?;
    let port = crate::support::flow::callback_port(ctx)?;
    let listened = ctx
        .callback
        .listen(port, ctx.settings.get("callback_path"))?;
    let verifier = ctx.random.token(64);
    let state = ctx.random.token(32);
    let url = social::portal(
        ctx,
        &challenge(&verifier),
        &state,
        &listened.redirect,
        pinned.as_ref(),
    );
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
            let fixed = pinned
                .as_ref()
                .is_some_and(|(url, at)| *url == start_url && *at == region);
            in_own_tab(ctx, (&arrived, &state), &listened, |answer| {
                if !fixed && start_url != ctx.settings.get("builder_id_url") {
                    agreed(ctx, answer, &start_url, &region)?;
                }
                organization_sign_in(ctx, answer, &listened, &start_url, &region)
            })
        }
    }
}

impl Session for Kiro {
    fn retries_after_refresh(&self, status: u16) -> bool {
        status == 401 || status == 403
    }

    fn refresh(&self, ctx: &Ctx, previous: &Tokens) -> Option<Form> {
        Some(match idc::client_of(previous) {
            Some(client) => idc::refresh(ctx, &client, previous),
            None => social::refresh(ctx, previous),
        })
    }

    fn tokens(&self, _ctx: &Ctx, answer: &TokenAnswer) -> Result<Tokens, String> {
        match answer.previous.and_then(idc::client_of) {
            Some(client) => idc::tokens(&client, answer),
            None => social::tokens(answer),
        }
    }
}

#[cfg(test)]
mod tests;
