use crate::board::Board;
use crate::routes::{Call, Told, refuse};
use json::Value;
use std::sync::Arc;

pub trait Company: Send + Sync {
    fn read(&self) -> Result<Value, String>;

    fn change(&self, given: &Value) -> Result<Value, String>;

    fn token(&self) -> Result<Value, String>;

    fn test(&self, given: &Value) -> Result<Value, String>;
}

impl Board {
    pub fn sign_ons(&self, company: Arc<dyn Company>) {
        let _ = self.company.set(company);
    }

    pub(crate) fn company_call(&self, call: &Call) -> Told {
        let company = self
            .company
            .get()
            .ok_or_else(|| refuse(404, "no such route"))?;
        let told = match call.route {
            "GET /api/company" => return company.read().map_err(|why| refuse(500, &why)),
            "PUT /api/company" => company.change(&call.body),
            "POST /api/company/token" => company.token(),
            _ => company.test(&call.body),
        };
        told.map_err(|why| refuse(400, &why))
    }
}

#[cfg(test)]
mod tests;
