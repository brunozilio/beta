use sys::calendar::civil_from_days;
pub use sys::calendar::days_from_civil;

const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

pub fn instant_seconds(iso: &str) -> Option<i64> {
    let number = |from: usize, to: usize| iso.get(from..to)?.parse::<i64>().ok();
    let days = days_from_civil(number(0, 4)?, number(5, 7)?, number(8, 10)?);
    let seconds = number(11, 13)? * 3600 + number(14, 16)? * 60 + number(17, 19).unwrap_or(0);
    Some(days * 86_400 + seconds)
}

pub fn spoken(seconds: i64) -> String {
    let (_, month, day) = civil_from_days(seconds.div_euclid(86_400));
    let within = seconds.rem_euclid(86_400);
    let (hour, minute) = (within / 3600, within / 60 % 60);
    let half = if hour < 12 { "am" } else { "pm" };
    let twelve = match hour % 12 {
        0 => 12,
        other => other,
    };
    let clock = match minute {
        0 => format!("{twelve}{half}"),
        _ => format!("{twelve}:{minute:02}{half}"),
    };
    let name = MONTHS[usize::try_from(month - 1).unwrap_or(0) % 12];
    format!("{name} {day} at {clock}")
}

#[cfg(test)]
mod tests;
