#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Printed {
    pub first: u64,
    pub from: u64,
    pub end: u64,
    pub text: String,
}

impl Printed {
    pub const MOST: usize = 65_536;

    pub fn of(log: &[u8], first: u64, asked: Option<u64>) -> Printed {
        let end = first + log.len() as u64;
        let last = end.saturating_sub(Self::MOST as u64);
        let from = asked.unwrap_or(last).clamp(first, end);
        let at = (from - first) as usize;
        let rest = log.get(at..).unwrap_or_default();
        let skipped = match asked {
            Some(_) => 0,
            None => rest.iter().take_while(|byte| *byte & 0xc0 == 0x80).count(),
        };
        let rest = rest.get(skipped..).unwrap_or_default();
        let piece = whole(rest.get(..Self::MOST).unwrap_or(rest));
        let from = from + skipped as u64;
        Printed {
            first,
            from,
            end: from + piece.len() as u64,
            text: String::from_utf8_lossy(piece).into_owned(),
        }
    }
}

fn whole(bytes: &[u8]) -> &[u8] {
    match std::str::from_utf8(bytes) {
        Err(error) if error.error_len().is_none() => {
            bytes.get(..error.valid_up_to()).unwrap_or(bytes)
        }
        _ => bytes,
    }
}

#[cfg(test)]
mod tests;
