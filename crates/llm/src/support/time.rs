const LIMIT_MS: i64 = 253_402_300_799_999;
const DAY_MS: i64 = 86_400_000;

pub fn valid(ms: i64) -> bool {
    ms.abs() <= LIMIT_MS
}

fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let year_of_era = year.rem_euclid(400);
    let shifted = (month + 9) % 12;
    let day_of_year = (153 * shifted + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let shifted = days + 719_468;
    let era = shifted.div_euclid(146_097);
    let day_of_era = shifted.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_shifted = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_shifted + 2) / 5 + 1;
    let month = if month_shifted < 10 {
        month_shifted + 3
    } else {
        month_shifted - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

pub struct Parts {
    pub year: i64,
    pub month: i64,
    pub day: i64,
    pub hour: i64,
    pub minute: i64,
    pub second: i64,
    pub milli: i64,
}

pub fn parts(ms: i64) -> Parts {
    let days = ms.div_euclid(DAY_MS);
    let within = ms.rem_euclid(DAY_MS);
    let (year, month, day) = civil_from_days(days);
    Parts {
        year,
        month,
        day,
        hour: within / 3_600_000,
        minute: within / 60_000 % 60,
        second: within / 1000 % 60,
        milli: within % 1000,
    }
}

pub fn from_parts(year: i64, month: i64, day: i64, rest_ms: i64) -> i64 {
    days_from_civil(year, month, day) * DAY_MS + rest_ms
}

fn fraction(milli: i64, trim: bool) -> String {
    let digits = format!("{milli:03}");
    let digits = if trim {
        digits.trim_end_matches('0')
    } else {
        &digits
    };
    if digits.is_empty() || (!trim && milli == 0) {
        String::new()
    } else {
        format!(".{digits}")
    }
}

fn iso(ms: i64, trim: bool) -> String {
    let at = parts(ms);
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}{}Z",
        at.year,
        at.month,
        at.day,
        at.hour,
        at.minute,
        at.second,
        fraction(at.milli, trim)
    )
}

pub fn shown(ms: i64) -> String {
    iso(ms, true)
}

pub fn saved(ms: i64) -> String {
    iso(ms, false)
}

fn number(text: &str, from: usize, length: usize) -> Option<i64> {
    let slice = text.get(from..from + length)?;
    if !slice.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    slice.parse().ok()
}

fn offset_minutes(zone: &str) -> Option<i64> {
    if zone.eq_ignore_ascii_case("z") {
        return Some(0);
    }
    let sign = match zone.as_bytes().first()? {
        b'+' => 1,
        b'-' => -1,
        _ => return None,
    };
    let digits: String = zone[1..].chars().filter(|c| *c != ':').collect();
    if !(digits.len() == 2 || digits.len() == 4) || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let hours: i64 = digits[..2].parse().ok()?;
    let minutes: i64 = if digits.len() == 4 {
        digits[2..].parse().ok()?
    } else {
        0
    };
    Some(sign * (hours * 60 + minutes))
}

pub fn parse(text: &str) -> Option<i64> {
    let text = text.trim();
    let separator = *text.as_bytes().get(10)?;
    if !matches!(separator, b'T' | b't' | b' ')
        || text.as_bytes().get(4) != Some(&b'-')
        || text.as_bytes().get(7) != Some(&b'-')
    {
        return None;
    }
    let (year, month, day) = (
        number(text, 0, 4)?,
        number(text, 5, 2)?,
        number(text, 8, 2)?,
    );
    let (hour, minute) = (number(text, 11, 2)?, number(text, 14, 2)?);
    if text.as_bytes().get(13) != Some(&b':')
        || !(1..=12).contains(&month)
        || !(1..=31).contains(&day)
        || hour > 23
        || minute > 59
    {
        return None;
    }
    let mut at = 16;
    let (mut second, mut milli) = (0, 0);
    if text.as_bytes().get(at) == Some(&b':') {
        second = number(text, at + 1, 2)?;
        at += 3;
        if text.as_bytes().get(at) == Some(&b'.') {
            let digits: String = text[at + 1..]
                .chars()
                .take_while(char::is_ascii_digit)
                .collect();
            if digits.is_empty() {
                return None;
            }
            milli = format!("{digits:0<3}")[..3].parse().ok()?;
            at += 1 + digits.len();
        }
    }
    let offset = offset_minutes(&text[at..])?;
    let local = from_parts(
        year,
        month,
        day,
        ((hour * 60 + minute) * 60 + second) * 1000 + milli,
    );
    Some(local - offset * 60_000)
}

pub fn parse_day(text: &str) -> Option<i64> {
    parse(text).or_else(|| parse(&format!("{text}T00:00:00Z")))
}

#[cfg(test)]
mod tests {
    use super::{parse, parse_day, saved, shown, valid};

    #[test]
    fn a_stamp_with_an_offset_reads_back_as_utc() {
        let ms = parse("2026-11-23T18:00:00.123+00:00");
        assert_eq!(ms.map(shown).as_deref(), Some("2026-11-23T18:00:00.123Z"));
        let shifted = parse("2026-11-23T18:00:00-03:00");
        assert_eq!(shifted.map(shown).as_deref(), Some("2026-11-23T21:00:00Z"));
        assert_eq!(parse("1970-01-01T00:00:00Z"), Some(0));
    }

    #[test]
    fn shown_trims_the_fraction_and_saved_keeps_it() {
        assert_eq!(shown(120), "1970-01-01T00:00:00.12Z");
        assert_eq!(shown(0), "1970-01-01T00:00:00Z");
        assert_eq!(saved(0), "1970-01-01T00:00:00Z");
        assert_eq!(saved(120), "1970-01-01T00:00:00.120Z");
    }

    #[test]
    fn text_that_is_not_a_stamp_is_refused() {
        for bad in [
            "",
            "tomorrow",
            "2026-11-23",
            "2026-11-23T18:00",
            "2026-13-01T00:00:00Z",
        ] {
            assert_eq!(parse(bad), None, "{bad}");
        }
        assert!(parse_day("2026-11-23").is_some());
        assert!(valid(0) && !valid(i64::MAX));
    }
}
