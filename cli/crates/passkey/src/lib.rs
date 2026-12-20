mod cbor;
mod client;
mod data;

use cbor::Item;
use encoding::{p256, sha256::sha256};

pub use client::Expected;

pub const ALGORITHM: i32 = -7;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Registered {
    pub id: Vec<u8>,
    pub key: Vec<u8>,
    pub count: u32,
}

pub struct Asserted<'a> {
    pub client: &'a [u8],
    pub data: &'a [u8],
    pub signature: &'a [u8],
}

pub fn registered(
    client: &[u8],
    attestation: &[u8],
    expected: &Expected,
) -> Result<Registered, String> {
    client::checked(client, "webauthn.create", expected)?;
    let told = cbor::whole(attestation);
    let data = told
        .as_ref()
        .and_then(|told| told.get(&Item::Text("authData".to_string()))?.bytes())
        .ok_or("the passkey answered something unreadable")?;
    let read = data::read(data, expected.rp)?;
    let created = read.created.ok_or("the device made no passkey")?;
    Ok(Registered {
        id: created.id,
        key: created.key,
        count: read.count,
    })
}

pub fn asserted(given: &Asserted, key: &[u8], expected: &Expected) -> Result<u32, String> {
    client::checked(given.client, "webauthn.get", expected)?;
    let read = data::read(given.data, expected.rp)?;
    let message = [given.data, &sha256(given.client)].concat();
    match p256::signed(key, &message, given.signature) {
        true => Ok(read.count),
        false => Err("the passkey's signature does not match".to_string()),
    }
}

#[cfg(test)]
mod tests;
