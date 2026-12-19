use crate::cbor::{self, Item};
use encoding::{p256, sha256::sha256};

const HEAD: usize = 37;
const LONGEST: usize = 1_023;
const PRESENT: u8 = 0x01;
const VERIFIED: u8 = 0x04;
const MOVABLE: u8 = 0x08;
const MOVED: u8 = 0x10;
const CREATED: u8 = 0x40;
const EXTENDED: u8 = 0x80;
const ES256: i64 = -7;

#[derive(Debug, PartialEq, Eq)]
pub struct Created {
    pub id: Vec<u8>,
    pub key: Vec<u8>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Data {
    pub count: u32,
    pub created: Option<Created>,
}

fn coordinate(key: &Item, at: i64) -> Option<&[u8]> {
    let found = key.get(&Item::Whole(at))?.bytes()?;
    (found.len() == 32).then_some(found)
}

fn point(key: &Item) -> Option<Vec<u8>> {
    let says = |at: i64, value: i64| key.get(&Item::Whole(at)) == Some(&Item::Whole(value));
    if !says(1, 2) || !says(3, ES256) || !says(-1, 1) {
        return None;
    }
    let point = [&[4u8][..], coordinate(key, -2)?, coordinate(key, -3)?].concat();
    p256::is_key(&point).then_some(point)
}

fn created(bytes: &[u8]) -> Option<(Created, &[u8])> {
    let (_, rest) = bytes.split_at_checked(16)?;
    let (length, rest) = rest.split_at_checked(2)?;
    let length = usize::from(length[0]) << 8 | usize::from(length[1]);
    let (id, rest) = rest.split_at_checked(length)?;
    if id.is_empty() || id.len() > LONGEST {
        return None;
    }
    let (key, rest) = cbor::first(rest)?;
    let (id, key) = (id.to_vec(), point(&key)?);
    Some((Created { id, key }, rest))
}

pub fn read(bytes: &[u8], rp: &str) -> Result<Data, String> {
    let unreadable = || "the passkey answered something unreadable".to_string();
    let (head, rest) = bytes.split_at_checked(HEAD).ok_or_else(unreadable)?;
    if head[..32] != sha256(rp.as_bytes()) {
        return Err("the passkey belongs to another address".to_string());
    }
    let flags = head[32];
    let says = |flag: u8| flags & flag != 0;
    if !says(PRESENT) || !says(VERIFIED) {
        return Err("the device did not check who you are; unlock it and try again".to_string());
    }
    if says(MOVED) && !says(MOVABLE) {
        return Err(unreadable());
    }
    let (created, rest) = match says(CREATED) {
        true => {
            let (created, rest) =
                created(rest).ok_or("this kind of passkey is not supported; use another device")?;
            (Some(created), rest)
        }
        false => (None, rest),
    };
    let ended = match says(EXTENDED) {
        true => matches!(cbor::whole(rest), Some(Item::Map(_))),
        false => rest.is_empty(),
    };
    if !ended {
        return Err(unreadable());
    }
    let count = head[33..]
        .iter()
        .fold(0, |all, byte| all << 8 | u32::from(*byte));
    Ok(Data { count, created })
}

#[cfg(test)]
mod tests;
