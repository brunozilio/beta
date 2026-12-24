use crate::site::{GUARDS, Site, cookie, refuse};
use access::Admitted;
use httpd::{Request, Responder};
use words::{drawn, tr};

const STATE: &str = "sign";
const LASTS: u32 = 600;
const LARGEST: usize = 1024 * 1024;
const ELSEWHERE: &str = drawn!("This sign-in began in another browser; start again.");
const HOME: &str = "<!doctype html><meta charset=\"utf-8\"><title></title><script type=\"module\" src=\"/own/back.js\"></script><noscript><meta http-equiv=\"refresh\" content=\"0;url=/\"></noscript>";

fn decoded(text: &str) -> String {
    let mut bytes = Vec::new();
    let mut rest = text.bytes();
    while let Some(byte) = rest.next() {
        let byte = match byte {
            b'+' => b' ',
            b'%' => {
                let pair: Vec<u8> = rest.by_ref().take(2).collect();
                let pair = String::from_utf8(pair).unwrap_or_default();
                let whole = pair.len() == 2 && pair.bytes().all(|each| each.is_ascii_hexdigit());
                let byte = u8::from_str_radix(&pair, 16);
                byte.ok().filter(|_| whole).unwrap_or(b'?')
            }
            plain => plain,
        };
        bytes.push(byte);
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

fn field(query: &str, name: &str) -> Option<String> {
    let mut pairs = query.split('&').filter_map(|each| each.split_once('='));
    pairs
        .find(|(each, _)| *each == name)
        .map(|(_, value)| decoded(value))
}

fn escaped(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn began_here(request: &Request, state: &str) -> bool {
    !state.is_empty() && cookie(request, STATE) == Some(state)
}

fn page(
    responder: &mut Responder,
    status: u16,
    cookies: &[&str],
    html: &str,
) -> Result<(), String> {
    let mut headers = GUARDS.to_vec();
    headers.push(("Content-Type", "text/html; charset=utf-8"));
    headers.extend(cookies.iter().map(|cookie| ("Set-Cookie", *cookie)));
    responder.send(status, &headers, html.as_bytes())
}

impl Site {
    fn state(&self, value: &str, lasts: u32) -> String {
        let posted = self.sign_on.as_ref().is_some_and(|each| each.posted());
        let from = match (posted, self.secure()) {
            (true, _) => "None; Secure",
            (false, true) => "Lax; Secure",
            (false, false) => "Lax",
        };
        format!("{STATE}={value}; Path=/api/sso; HttpOnly; Max-Age={lasts}; SameSite={from}")
    }

    pub(crate) fn described(&self, responder: &mut Responder) -> Result<(), String> {
        let Some(metadata) = self.sign_on.as_ref().and_then(|each| each.metadata()) else {
            return refuse(responder, 404, "this server has no SAML sign-on");
        };
        let mut headers = GUARDS.to_vec();
        headers.push(("Content-Type", "application/samlmetadata+xml"));
        responder.send(200, &headers, metadata.as_bytes())
    }

    pub(crate) fn posted(
        &self,
        request: &Request,
        responder: &mut Responder,
    ) -> Result<(), String> {
        let Some(sign_on) = self.sign_on.as_ref().filter(|each| each.posted()) else {
            return refuse(responder, 404, "this server has no SAML sign-on");
        };
        if request.body.len() > LARGEST {
            return refuse(responder, 413, "the company's answer is too large");
        }
        let form = String::from_utf8_lossy(&request.body);
        let state = field(&form, "RelayState").unwrap_or_default();
        if !began_here(request, &state) {
            return self.failed(responder, ELSEWHERE);
        }
        let answer = field(&form, "SAMLResponse").unwrap_or_default();
        self.finished(request, sign_on.finish(&state, &answer), responder)
    }

    pub(crate) fn sso(&self, request: &Request, responder: &mut Responder) -> Result<(), String> {
        let Some(sign_on) = &self.sign_on else {
            return refuse(responder, 404, "this server has no single sign-on");
        };
        match sign_on.begin(request.caller()) {
            Ok(begun) => {
                let cookie = self.state(&begun.state, LASTS);
                let mut headers = GUARDS.to_vec();
                headers.push(("Set-Cookie", &cookie));
                headers.push(("Location", &begun.url));
                responder.send(302, &headers, b"")
            }
            Err(problem) => self.failed(responder, &problem),
        }
    }

    pub(crate) fn back(&self, request: &Request, responder: &mut Responder) -> Result<(), String> {
        let Some(sign_on) = &self.sign_on else {
            return refuse(responder, 404, "this server has no single sign-on");
        };
        let state = field(&request.query, "state").unwrap_or_default();
        if sign_on.posted() {
            return refuse(
                responder,
                404,
                "this server takes the company's answer elsewhere",
            );
        }
        if !began_here(request, &state) {
            return self.failed(responder, ELSEWHERE);
        }
        let Some(code) = field(&request.query, "code") else {
            let why = field(&request.query, "error").unwrap_or_default();
            return self.failed(responder, &tr!("The sign-in was not finished: {}", why));
        };
        self.finished(request, sign_on.finish(&state, &code), responder)
    }

    fn finished(
        &self,
        request: &Request,
        admitted: Result<Admitted, String>,
        responder: &mut Responder,
    ) -> Result<(), String> {
        match admitted {
            Ok(admitted) => {
                let who = admitted.principal.clone();
                let entry = self.door.admit(admitted)?;
                if self.door.inside(&entry).is_none() {
                    let told = tr!("Your account is not active on this server; ask who runs it.");
                    return self.failed(responder, told);
                }
                (self.noted)(Some(&who), "enter");
                let cookies = [self.seat(&entry, request), self.state("", 0)];
                page(responder, 200, &[&cookies[0], &cookies[1]], HOME)
            }
            Err(problem) => self.failed(responder, &problem),
        }
    }

    fn failed(&self, responder: &mut Responder, problem: &str) -> Result<(), String> {
        (self.noted)(None, "enter refused");
        let told = escaped(&words::translate(problem));
        let again = tr!("Back to the start");
        let html = format!(
            "<!doctype html><meta charset=\"utf-8\"><title></title><script src=\"/own/storage.js\"></script><script src=\"/own/theme.js\"></script><link rel=\"stylesheet\" href=\"/own/style.css\"><main class=\"enter\"><p role=\"alert\">{told}</p><p><a href=\"/\">{again}</a></p></main>"
        );
        page(responder, 403, &[&self.state("", 0)], &html)
    }
}

#[cfg(test)]
mod tests;
