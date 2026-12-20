use super::numbers::{cardinal, feminine};

const MONTHS: &[&str] = &[
    "janeiro",
    "fevereiro",
    "março",
    "abril",
    "maio",
    "junho",
    "julho",
    "agosto",
    "setembro",
    "outubro",
    "novembro",
    "dezembro",
];

pub fn date(text: &str) -> Option<String> {
    let parts: Vec<u64> = text
        .split('/')
        .map(|part| part.parse().ok())
        .collect::<Option<_>>()?;
    let (day, month, year) = match parts[..] {
        [day, month] => (day, month, None),
        [day, month, year] => (day, month, Some(year)),
        _ => return None,
    };
    let name = MONTHS.get(usize::try_from(month.checked_sub(1)?).ok()?)?;
    if !(1..=31).contains(&day) {
        return None;
    }
    let day = if day == 1 {
        "primeiro".to_string()
    } else {
        cardinal(day)
    };
    Some(match year {
        Some(year) => format!("{day} de {name} de {}", cardinal(year)),
        None => format!("{day} de {name}"),
    })
}

pub fn time(text: &str) -> Option<String> {
    let (hour, minute) = text.split_once(['h', ':'])?;
    let hour: u64 = hour.parse().ok().filter(|hour| *hour < 25)?;
    let name = if hour == 1 { "hora" } else { "horas" };
    let hour = feminine(hour);
    let minute = minute.trim_end_matches("min");
    if minute.is_empty() {
        return Some(format!("{hour} {name}"));
    }
    let minute: u64 = minute.parse().ok().filter(|minute| *minute < 60)?;
    Some(match minute {
        0 => format!("{hour} {name}"),
        _ => format!("{hour} e {}", cardinal(minute)),
    })
}
