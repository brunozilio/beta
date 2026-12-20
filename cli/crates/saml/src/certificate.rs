use encoding::rsa::PublicKey;

const SEQUENCE: u8 = 0x30;
const INTEGER: u8 = 0x02;
const BITS: u8 = 0x03;
const OBJECT: u8 = 0x06;
const VERSION: u8 = 0xa0;
const RSA: [u8; 9] = [0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x01];
const BEFORE_KEY: usize = 5;

struct Der<'a>(&'a [u8]);

impl<'a> Der<'a> {
    fn next(&mut self) -> Option<(u8, &'a [u8])> {
        let (tag, rest) = self.0.split_first()?;
        let (first, rest) = rest.split_first()?;
        let (length, rest) = match first {
            0..=0x7f => (usize::from(*first), rest),
            0x81..=0x83 => {
                let (long, rest) = rest.split_at_checked(usize::from(first & 0x7f))?;
                let wider = |total: usize, byte: &u8| total << 8 | usize::from(*byte);
                (long.iter().fold(0, wider), rest)
            }
            _ => return None,
        };
        let (value, rest) = rest.split_at_checked(length)?;
        self.0 = rest;
        Some((*tag, value))
    }

    fn take(&mut self, wanted: u8) -> Option<&'a [u8]> {
        self.next()
            .filter(|(tag, _)| *tag == wanted)
            .map(|(_, value)| value)
    }
}

fn opened(certificate: &[u8]) -> Option<(&[u8], &[u8])> {
    let mut whole = Der(Der(certificate).take(SEQUENCE)?);
    let mut body = Der(whole.take(SEQUENCE)?);
    if body.0.first() == Some(&VERSION) {
        body.next()?;
    }
    for _ in 0..BEFORE_KEY {
        body.next()?;
    }
    let mut information = Der(body.take(SEQUENCE)?);
    let kind = Der(information.take(SEQUENCE)?).take(OBJECT)?;
    let bits = information.take(BITS)?;
    Some((kind, bits.strip_prefix(&[0])?))
}

pub fn key(certificate: &[u8]) -> Result<PublicKey, String> {
    let unread = "the certificate cannot be read";
    let (kind, bits) = opened(certificate).ok_or(unread)?;
    if kind != RSA {
        return Err("the certificate has a key that is not RSA".to_string());
    }
    let numbers = || {
        let mut numbers = Der(Der(bits).take(SEQUENCE)?);
        Some((numbers.take(INTEGER)?, numbers.take(INTEGER)?))
    };
    let (modulus, exponent) = numbers().ok_or(unread)?;
    PublicKey::new(modulus, exponent)
}
