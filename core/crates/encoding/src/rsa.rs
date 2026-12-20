use crate::sha256::sha256;

const SMALLEST: usize = 2_048;
const LARGEST: usize = 8_192;
const LIMB: usize = 4;
const SHA256: [u8; 19] = [
    0x30, 0x31, 0x30, 0x0d, 0x06, 0x09, 0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x02, 0x01, 0x05,
    0x00, 0x04, 0x20,
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PublicKey {
    modulus: Vec<u32>,
    bytes: usize,
    exponent: u32,
}

fn trimmed(bytes: &[u8]) -> &[u8] {
    let start = bytes.iter().position(|byte| *byte != 0);
    &bytes[start.unwrap_or(bytes.len())..]
}

fn limbs(bytes: &[u8], length: usize) -> Vec<u32> {
    let mut found: Vec<u32> = bytes
        .rchunks(LIMB)
        .map(|chunk| {
            let wider = |word: u32, byte: &u8| word << 8 | u32::from(*byte);
            chunk.iter().fold(0, wider)
        })
        .collect();
    found.resize(length, 0);
    found
}

fn written(number: &[u32], length: usize) -> Vec<u8> {
    let mut bytes: Vec<u8> = number.iter().flat_map(|limb| limb.to_le_bytes()).collect();
    bytes.truncate(length);
    bytes.reverse();
    bytes
}

fn below(number: &[u32], limit: &[u32]) -> bool {
    number.iter().rev().lt(limit.iter().rev())
}

fn reduce(number: &mut [u32], over: u32, modulus: &[u32]) {
    if over == 0 && below(number, modulus) {
        return;
    }
    let mut borrow = 0i64;
    for (limb, less) in number.iter_mut().zip(modulus) {
        let left = i64::from(*limb) - i64::from(*less) + borrow;
        *limb = left as u32;
        borrow = left >> 32;
    }
}

fn inverse(odd: u32) -> u32 {
    let mut found = 1u32;
    for _ in 0..5 {
        found = found.wrapping_mul(2u32.wrapping_sub(odd.wrapping_mul(found)));
    }
    found.wrapping_neg()
}

struct Field<'a> {
    modulus: &'a [u32],
    inverse: u32,
}

impl Field<'_> {
    fn doubled(&self, number: &mut [u32]) {
        let mut carry = 0;
        for limb in number.iter_mut() {
            let next = *limb >> 31;
            *limb = *limb << 1 | carry;
            carry = next;
        }
        reduce(number, carry, self.modulus);
    }

    fn times(&self, a: &[u32], b: &[u32]) -> Vec<u32> {
        let size = self.modulus.len();
        let mut out = vec![0u32; size + 2];
        for limb in a {
            add(&mut out, *limb, b);
            let factor = out[0].wrapping_mul(self.inverse);
            add(&mut out, factor, self.modulus);
            out.rotate_left(1);
            out[size + 1] = 0;
        }
        let over = out[size];
        out.truncate(size);
        reduce(&mut out, over, self.modulus);
        out
    }

    fn raised(&self, base: &[u32], exponent: u32) -> Vec<u32> {
        let size = self.modulus.len();
        let mut inside = base.to_vec();
        for _ in 0..size * 32 {
            self.doubled(&mut inside);
        }
        let mut out = inside.clone();
        for bit in (0..exponent.ilog2()).rev() {
            out = self.times(&out, &out);
            if exponent >> bit & 1 == 1 {
                out = self.times(&out, &inside);
            }
        }
        let mut one = vec![0u32; size];
        one[0] = 1;
        self.times(&out, &one)
    }
}

fn add(out: &mut [u32], factor: u32, number: &[u32]) {
    let mut carry = 0u64;
    let padded = number.iter().chain(&[0, 0]);
    for (slot, limb) in out.iter_mut().zip(padded) {
        let sum = u64::from(*slot) + u64::from(factor) * u64::from(*limb) + carry;
        *slot = sum as u32;
        carry = sum >> 32;
    }
}

impl PublicKey {
    pub fn new(modulus: &[u8], exponent: &[u8]) -> Result<PublicKey, String> {
        let (modulus, exponent) = (trimmed(modulus), trimmed(exponent));
        let top = modulus.first().map_or(0, |byte| byte.leading_zeros());
        let bits = (modulus.len() * 8).saturating_sub(top as usize);
        if !(SMALLEST..=LARGEST).contains(&bits) {
            return Err(format!(
                "an RSA key must have {SMALLEST} to {LARGEST} bits, and this one has {bits}"
            ));
        }
        let wrong = || "the RSA key is not valid".to_string();
        if exponent.is_empty() || exponent.len() > LIMB {
            return Err(wrong());
        }
        let exponent = limbs(exponent, 1)[0];
        let modulus_limbs = limbs(modulus, modulus.len().div_ceil(LIMB));
        if exponent < 3 || exponent & 1 == 0 || modulus_limbs[0] & 1 == 0 {
            return Err(wrong());
        }
        Ok(PublicKey {
            bytes: modulus.len(),
            modulus: modulus_limbs,
            exponent,
        })
    }

    pub fn signed_sha256(&self, message: &[u8], signature: &[u8]) -> bool {
        if signature.len() != self.bytes {
            return false;
        }
        let given = limbs(signature, self.modulus.len());
        if !below(&given, &self.modulus) {
            return false;
        }
        let field = Field {
            modulus: &self.modulus,
            inverse: inverse(self.modulus[0]),
        };
        let opened = written(&field.raised(&given, self.exponent), self.bytes);
        let mut expected = vec![0xff; self.bytes];
        let digest = [&SHA256[..], &sha256(message)].concat();
        let start = self.bytes - digest.len();
        expected[..2].copy_from_slice(&[0, 1]);
        expected[start - 1] = 0;
        expected[start..].copy_from_slice(&digest);
        opened == expected
    }
}

#[cfg(test)]
mod tests;
