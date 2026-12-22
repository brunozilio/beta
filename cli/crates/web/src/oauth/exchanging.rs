use super::describing::{RESOURCE, denied};
use super::form::field;
use super::{Proof, Tokens};
use crate::site::{Site, object, reply};
use httpd::{Request, Responder};
use json::Value;

fn told(tokens: Tokens) -> Value {
    let mut told = vec![
        ("access_token", Value::String(tokens.access)),
        ("token_type", Value::String("Bearer".to_string())),
        ("expires_in", Value::Number(tokens.lasts as f64)),
        ("scope", Value::String(tokens.scopes)),
    ];
    let renewal = tokens.renewal.map(Value::String);
    told.extend(renewal.map(|renewal| ("refresh_token", renewal)));
    object(told)
}

impl Site {
    pub(crate) fn meant(&self, request: &Request, resource: &str) -> bool {
        let base = self.origin(request);
        let given = resource.trim_end_matches('/');
        given.is_empty() || given == base || given == format!("{base}{RESOURCE}")
    }

    pub(crate) fn token(&self, request: &Request, responder: &mut Responder) -> Result<(), String> {
        let form = String::from_utf8_lossy(&request.body);
        let given = |name: &str| field(&form, name);
        if !self.meant(request, &given("resource")) {
            return denied(
                responder,
                "invalid_target",
                "this server has only its own MCP",
            );
        }
        let client = given("client_id");
        let made = match given("grant_type").as_str() {
            "authorization_code" => {
                let (redirect, verifier) = (given("redirect_uri"), given("code_verifier"));
                let proof = Proof {
                    client: &client,
                    redirect: &redirect,
                    verifier: &verifier,
                };
                self.door.exchanged(&given("code"), &proof)?
            }
            "refresh_token" => self.door.renewed(&given("refresh_token"), &client)?,
            _ => {
                let why = "ask with authorization_code or refresh_token";
                return denied(responder, "unsupported_grant_type", why);
            }
        };
        match made {
            Some(tokens) => reply(responder, 200, &[], &told(tokens)),
            None => denied(responder, "invalid_grant", "connect again"),
        }
    }

    pub(crate) fn revoke(
        &self,
        request: &Request,
        responder: &mut Responder,
    ) -> Result<(), String> {
        let form = String::from_utf8_lossy(&request.body);
        self.door.revoked(&field(&form, "token"));
        reply(responder, 200, &[], &object(Vec::new()))
    }
}
