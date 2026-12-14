use super::Wire;
use super::fields::{Fields, get};
use json::Value;
use sdk::ports::{Arrival, Handoff, Listening, Reply};

fn small(value: &Value, name: &str) -> Result<usize, String> {
    let number: u64 = get(value, name)?;
    usize::try_from(number).map_err(|_| format!("{name}: too large"))
}

impl Wire for Reply {
    fn put(&self) -> Value {
        Fields::new()
            .with("status", &u64::from(self.status))
            .with("body", &self.body)
            .done()
    }

    fn take(value: &Value) -> Result<Self, String> {
        let status: u64 = get(value, "status")?;
        Ok(Reply {
            status: u16::try_from(status).map_err(|_| "status: not an HTTP status".to_string())?,
            body: get(value, "body")?,
        })
    }
}

impl Wire for Listening {
    fn put(&self) -> Value {
        Fields::new()
            .with("listener", &(self.listener as u64))
            .with("redirect", &self.redirect)
            .with("port", &u64::from(self.port))
            .done()
    }

    fn take(value: &Value) -> Result<Self, String> {
        let port: u64 = get(value, "port")?;
        Ok(Listening {
            listener: small(value, "listener")?,
            redirect: get(value, "redirect")?,
            port: u16::try_from(port).map_err(|_| "port: not a port".to_string())?,
        })
    }
}

impl Wire for Arrival {
    fn put(&self) -> Value {
        Fields::new()
            .with("answer", &(self.answer as u64))
            .with("path", &self.path)
            .with("query", &self.query)
            .done()
    }

    fn take(value: &Value) -> Result<Self, String> {
        Ok(Arrival {
            answer: small(value, "answer")?,
            path: get(value, "path")?,
            query: get(value, "query")?,
        })
    }
}

impl Wire for Handoff {
    fn put(&self) -> Value {
        Fields::new()
            .with("origin", &self.origin)
            .with("status", &self.status)
            .with("told", &self.told)
            .with("path", &self.path)
            .done()
    }

    fn take(value: &Value) -> Result<Self, String> {
        Ok(Handoff {
            origin: get(value, "origin")?,
            status: get(value, "status")?,
            told: get(value, "told")?,
            path: get(value, "path")?,
        })
    }
}

pub fn index(value: &Value, name: &str) -> Result<usize, String> {
    small(value, name)
}
