use crate::site::{GUARDS, Site, refuse};
use httpd::{Request, Responder};
use scim::{Asked, Directory, answer};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

const SLOW: Duration = Duration::from_millis(400);
const KIND: &str = "application/scim+json";

pub struct Provisioned {
    pub token: String,
    pub directory: Arc<dyn Directory>,
}

fn same(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

impl Site {
    pub(crate) fn scim(&self, request: &Request, responder: &mut Responder) -> Result<(), String> {
        let Some(provisioned) = &self.provisioned else {
            return refuse(responder, 404, "this server takes no directory");
        };
        let given = request.header("authorization").unwrap_or_default();
        let given = given.strip_prefix("Bearer ").unwrap_or_default().trim();
        if provisioned.token.is_empty() || !same(given, &provisioned.token) {
            thread::sleep(SLOW);
            (self.noted)(None, "directory refused");
            return refuse(responder, 401, "the directory's token is wrong");
        }
        let asked = Asked {
            method: &request.method,
            path: &request.path,
            query: &request.query,
            body: &request.body,
        };
        let (status, body) = answer(provisioned.directory.as_ref(), &asked);
        if request.method != "GET" {
            let path = request.path.trim_start_matches("/scim/v2");
            let did = format!("directory {} {path} {status}", request.method);
            (self.noted)(None, &did);
        }
        let mut headers = GUARDS.to_vec();
        headers.push(("Content-Type", KIND));
        let body = body.map(|body| body.to_json()).unwrap_or_default();
        responder.send(status, &headers, body.as_bytes())
    }
}
