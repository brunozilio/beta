use crate::workflow::fields::LARGEST;

const UNITS: [(&str, u64); 5] = [
    ("ms", 1),
    ("s", 1_000),
    ("m", 60_000),
    ("h", 3_600_000),
    ("d", 86_400_000),
];

pub fn duration(text: &str) -> Result<u64, String> {
    let written = text.trim();
    let digits = written.bytes().take_while(u8::is_ascii_digit).count();
    let (amount, unit) = written.split_at(digits);
    if amount.is_empty() {
        return Err(format!(
            "\"{written}\" is not a duration; write a whole number and a unit, such as \"500ms\", \"30s\", \"5m\", \"2h\" or \"7d\""
        ));
    }
    let Some((_, scale)) = UNITS.iter().find(|(name, _)| *name == unit) else {
        return Err(format!(
            "\"{written}\" has no known unit; end it with ms, s, m, h or d"
        ));
    };
    let too_long = || format!("\"{written}\" is too long; keep a duration under {LARGEST} ms");
    let amount: u64 = amount.parse().map_err(|_| too_long())?;
    amount
        .checked_mul(*scale)
        .filter(|ms| *ms <= LARGEST)
        .ok_or_else(too_long)
}

#[cfg(test)]
mod tests;
