use super::clients::registered;
use crate::links::{SCOPES, STAYS};
use crate::site::{Site, object, refuse, reply};
use httpd::{Request, Responder};
use json::Value;

pub const RESOURCE: &str = "/mcp";
const PROTECTED: &str = "/.well-known/oauth-protected-resource";
const SERVER: &str = "/.well-known/oauth-authorization-server";
const LONGEST: usize = 16_384;

pub fn takes(path: &str) -> bool {
    path.starts_with(PROTECTED)
        || path.starts_with(SERVER)
        || path.starts_with("/oauth/")
        || path.starts_with("/api/oauth/")
}

fn texts(all: &[&str]) -> Value {
    Value::Array(
        all.iter()
            .map(|each| Value::String((*each).to_string()))
            .collect(),
    )
}

fn scopes() -> Value {
    texts(&[&SCOPES[..], &[STAYS]].concat())
}

fn protected(base: &str) -> Value {
    object(vec![
        ("resource", Value::String(format!("{base}{RESOURCE}"))),
        ("authorization_servers", texts(&[base])),
        ("scopes_supported", scopes()),
        ("bearer_methods_supported", texts(&["header"])),
    ])
}

fn server(base: &str, documents: bool) -> Value {
    let at = |path: &str| Value::String(format!("{base}{path}"));
    object(vec![
        ("issuer", at("")),
        ("authorization_endpoint", at("/own/authorize")),
        ("token_endpoint", at("/oauth/token")),
        ("registration_endpoint", at("/oauth/register")),
        ("revocation_endpoint", at("/oauth/revoke")),
        ("scopes_supported", scopes()),
        ("response_types_supported", texts(&["code"])),
        (
            "grant_types_supported",
            texts(&["authorization_code", "refresh_token"]),
        ),
        ("token_endpoint_auth_methods_supported", texts(&["none"])),
        (
            "revocation_endpoint_auth_methods_supported",
            texts(&["none"]),
        ),
        ("code_challenge_methods_supported", texts(&["S256"])),
        (
            "client_id_metadata_document_supported",
            Value::Bool(documents),
        ),
        (
            "authorization_response_iss_parameter_supported",
            Value::Bool(true),
        ),
    ])
}

pub fn denied(responder: &mut Responder, error: &str, why: &str) -> Result<(), String> {
    let told = object(vec![
        ("error", Value::String(error.to_string())),
        ("error_description", Value::String(why.to_string())),
    ]);
    reply(responder, 400, &[], &told)
}

impl Site {
    pub(crate) fn oauth(&self, request: &Request, responder: &mut Responder) -> Result<(), String> {
        if request.body.len() > LONGEST {
            return refuse(responder, 413, "that request is too long");
        }
        let base = self.origin(request);
        match (request.method.as_str(), request.path.as_str()) {
            ("GET", path) if path.starts_with(PROTECTED) => {
                reply(responder, 200, &[], &protected(&base))
            }
            ("GET", path) if path.starts_with(SERVER) => reply(
                responder,
                200,
                &[],
                &server(&base, self.documents.is_some()),
            ),
            ("POST", "/oauth/register") => register(request, responder),
            ("POST", "/oauth/token") => self.token(request, responder),
            ("POST", "/oauth/revoke") => self.revoke(request, responder),
            ("GET", "/api/oauth/ask") => self.consent(request, responder),
            ("POST", "/api/oauth/approve") => self.approve(request, responder),
            ("GET", "/api/oauth/links") => self.links(request, responder),
            ("POST", "/api/oauth/unlink") => self.unlink(request, responder),
            _ => refuse(responder, 404, "there is no such page"),
        }
    }
}

fn register(request: &Request, responder: &mut Responder) -> Result<(), String> {
    let told = json::parse(&String::from_utf8_lossy(&request.body)).unwrap_or(Value::Null);
    let client = match registered(&told) {
        Ok(client) => client,
        Err(why) => return denied(responder, "invalid_client_metadata", &why),
    };
    let redirects: Vec<&str> = client.redirects.iter().map(String::as_str).collect();
    let made = object(vec![
        ("client_id", Value::String(client.id.clone())),
        ("client_name", Value::String(client.name.clone())),
        ("redirect_uris", texts(&redirects)),
        (
            "grant_types",
            texts(&["authorization_code", "refresh_token"]),
        ),
        ("response_types", texts(&["code"])),
        (
            "token_endpoint_auth_method",
            Value::String("none".to_string()),
        ),
    ]);
    reply(responder, 201, &[], &made)
}
