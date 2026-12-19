use super::oauth::challenge;
use sdk::ports::Reply;
use sdk::{Ctx, Form, TokenAnswer, Tokens};

pub fn post(ctx: &Ctx, form: &Form) -> Result<Reply, String> {
    let mut headers = vec![
        ("content-type".to_string(), form.content_type.to_string()),
        ("accept".to_string(), "application/json".to_string()),
    ];
    headers.extend(form.headers.iter().cloned());
    ctx.http.post(&form.url, &headers, &form.body)
}

pub fn callback_port(ctx: &Ctx) -> Result<u16, String> {
    let port = ctx.settings.get("callback_port");
    port.parse().map_err(|_| format!("callback_port `{port}` is not a port; set a number from 0 to 65535 in the provider settings"))
}

pub fn answered<T>(ctx: &Ctx, answer: usize, result: Result<T, String>) -> Result<T, String> {
    match &result {
        Ok(_) => ctx.callback.finish(answer, None)?,
        Err(error) => ctx.callback.finish(answer, Some(error))?,
    }
    result
}

pub struct Browser<'a> {
    pub state_bytes: usize,
    pub authorize: &'a dyn Fn(&str, &str, &str) -> String,
    pub exchange: &'a dyn Fn(&str, &str, &str, &str) -> Form,
    pub tokens: &'a dyn Fn(&TokenAnswer) -> Result<Tokens, String>,
}

pub fn browser(ctx: &Ctx, flow: &Browser) -> Result<Tokens, String> {
    let port = callback_port(ctx)?;
    let listened = ctx
        .callback
        .listen(port, ctx.settings.get("callback_path"))?;
    let verifier = ctx.random.token(64);
    let state = ctx.random.token(flow.state_bytes);
    let url = (flow.authorize)(&challenge(&verifier), &state, &listened.redirect);
    ctx.browser.open(&url, None)?;
    let arrived = ctx.callback.next(listened.listener, &state, &[])?;
    let signed = (|| {
        let code = ctx.callback.code(arrived.answer)?;
        let form = (flow.exchange)(&code, &state, &verifier, &listened.redirect);
        let reply = post(ctx, &form)?;
        (flow.tokens)(&TokenAnswer {
            status: reply.status,
            body: &reply.body,
            previous: None,
            now_ms: ctx.clock.now_ms(),
        })
    })();
    answered(ctx, arrived.answer, signed)
}
