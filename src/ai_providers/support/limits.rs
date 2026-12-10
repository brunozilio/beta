use super::time;
use crate::ai_providers::jv::Jv;
use json::Value;
use sdk::Window;

const HOUR: i64 = 3600;
const DAY: i64 = 24 * HOUR;
const SESSION: i64 = 18_000;
const WEEK: i64 = 604_800;

pub fn pick<'a>(
    language: &str,
    english: &'a str,
    spanish: &'a str,
    portuguese: &'a str,
) -> &'a str {
    match language {
        "en" => english,
        "es" => spanish,
        _ => portuguese,
    }
}

pub fn span(seconds: i64, language: &str) -> String {
    if seconds == WEEK {
        return pick(language, "Week", "Semana", "Semana").to_string();
    }
    if seconds == DAY {
        return pick(language, "1 day", "1 día", "1 dia").to_string();
    }
    if seconds > DAY && seconds % DAY == 0 {
        let days = seconds / DAY;
        return pick(
            language,
            &format!("{days} days"),
            &format!("{days} días"),
            &format!("{days} dias"),
        )
        .to_string();
    }
    if seconds >= HOUR {
        return format!("{} h", seconds / HOUR);
    }
    format!("{} min", (seconds / 60).max(1))
}

pub fn spanned(seconds: i64, language: &str) -> String {
    if seconds == SESSION {
        pick(language, "Session (5 h)", "Sesión (5 h)", "Sessão (5 h)").to_string()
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
mod tests {
    use super::{lasting, monthly, span, spanned, titled, window};
    use json::Value;

    #[test]
    fn spans_read_in_each_language() {
        assert_eq!(span(604_800, "en"), "Week");
        assert_eq!(span(86_400, "pt-BR"), "1 dia");
        assert_eq!(span(172_800, "es"), "2 días");
        assert_eq!(span(7200, "en"), "2 h");
        assert_eq!(span(30, "en"), "1 min");
        assert_eq!(spanned(18_000, "pt-BR"), "Sessão (5 h)");
    }

    #[test]
    fn a_window_starts_one_span_before_it_resets() {
        let found = window(
            "five_hour",
            "Session",
            42.0,
            Some("2026-11-23T18:00:00.123Z".to_string()),
        );
        assert_eq!(
            lasting(found, 18_000).starts_at.as_deref(),
            Some("2026-11-23T13:00:00.123Z")
        );
    }

    #[test]
    fn a_monthly_window_starts_the_month_before_and_clamps_the_day() {
        let found = window("m", "Month", 1.0, Some("2026-03-31T00:00:00Z".to_string()));
        assert_eq!(
            monthly(found).starts_at.as_deref(),
            Some("2026-02-28T00:00:00Z")
        );
        let january = window("m", "Month", 1.0, Some("2026-01-15T00:00:00Z".to_string()));
        assert_eq!(
            monthly(january).starts_at.as_deref(),
            Some("2025-12-15T00:00:00Z")
        );
    }

    #[test]
    fn titles_replace_separators_and_capitalise() {
        assert_eq!(
            titled(&Value::String("pro_plus".to_string())).as_deref(),
            Some("Pro plus")
        );
        assert_eq!(titled(&Value::Null), None);
    }
}
