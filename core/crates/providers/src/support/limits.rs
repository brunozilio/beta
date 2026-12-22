use super::time;
use crate::jv::Jv;
use json::Value;
use sdk::Window;

const HOUR: i64 = 3600;
const DAY: i64 = 24 * HOUR;
const SESSION: i64 = 18_000;
const WEEK: i64 = 604_800;

pub fn pick<'a>(language: &str, said: [&'a str; 6]) -> &'a str {
    let [english, spanish, portuguese, french, german, italian] = said;
    match language.get(..2).unwrap_or(language) {
        "es" => spanish,
        "pt" => portuguese,
        "fr" => french,
        "de" => german,
        "it" => italian,
        _ => english,
    }
}

pub fn credits(language: &str) -> &'static str {
    let said = [
        "Credits",
        "Créditos",
        "Créditos",
        "Crédits",
        "Credits",
        "Crediti",
    ];
    pick(language, said)
}

fn days(count: i64, language: &str) -> String {
    let said = match count {
        1 => ["day", "día", "dia", "jour", "Tag", "giorno"],
        _ => ["days", "días", "dias", "jours", "Tage", "giorni"],
    };
    format!("{count} {}", pick(language, said))
}

pub fn span(seconds: i64, language: &str) -> String {
    if seconds == WEEK {
        let said = ["Week", "Semana", "Semana", "Semaine", "Woche", "Settimana"];
        return pick(language, said).to_string();
    }
    if seconds >= DAY && seconds % DAY == 0 {
        return days(seconds / DAY, language);
    }
    if seconds >= HOUR {
        return format!("{} h", seconds / HOUR);
    }
    format!("{} min", (seconds / 60).max(1))
}

pub fn spanned(seconds: i64, language: &str) -> String {
    if seconds == SESSION {
        let said = [
            "Session", "Sesión", "Sessão", "Session", "Sitzung", "Sessione",
        ];
        format!("{} (5 h)", pick(language, said))
    } else {
        span(seconds, language)
    }
}

pub fn instant(text: &Value) -> Option<String> {
    let given = text.as_text().trim();
    if given.is_empty() {
        return None;
    }
    time::parse_day(given).map(time::shown)
}

pub fn epoch(seconds: i64) -> Option<String> {
    let ms = seconds.checked_mul(1000)?;
    time::valid(ms).then(|| time::shown(ms))
}

pub fn titled(text: &Value) -> Option<String> {
    let given = text.as_text().trim().replace(['_', '-'], " ");
    let mut chars = given.chars();
    let first = chars.next()?;
    Some(first.to_uppercase().chain(chars).collect())
}

pub fn window(id: &str, label: &str, used: f64, resets: Option<String>) -> Window {
    Window {
        id: id.to_string(),
        label: label.to_string(),
        used_percent: used,
        resets_at: resets,
        starts_at: None,
    }
}

pub fn lasting(mut found: Window, seconds: i64) -> Window {
    let start = found
        .resets_at
        .as_deref()
        .and_then(time::parse)
        .map(|reset| reset - seconds * 1000);
    found.starts_at = start.filter(|ms| time::valid(*ms)).map(time::shown);
    found
}

pub fn monthly(mut found: Window) -> Window {
    let Some(reset) = found.resets_at.as_deref().and_then(time::parse) else {
        found.starts_at = None;
        return found;
    };
    let at = time::parts(reset);
    let (year, month) = if at.month == 1 {
        (at.year - 1, 12)
    } else {
        (at.year, at.month - 1)
    };
    let last = last_day(year, month);
    let rest = ((at.hour * 60 + at.minute) * 60 + at.second) * 1000 + at.milli;
    found.starts_at = Some(time::shown(time::from_parts(
        year,
        month,
        at.day.min(last),
        rest,
    )));
    found
}

fn last_day(year: i64, month: i64) -> i64 {
    let (next_year, next) = if month == 12 {
        (year + 1, 1)
    } else {
        (year, month + 1)
    };
    time::parts(time::from_parts(next_year, next, 1, 0) - 1).day
}

pub fn number(value: &Value) -> Option<f64> {
    value.as_f64().filter(|n| n.is_finite())
}

#[cfg(test)]
mod tests;
