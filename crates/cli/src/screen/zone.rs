use commands::Zone;
use std::process::Command;

const ZONEINFO: &str = "zoneinfo/";

pub fn local() -> Zone {
    Zone {
        name: name().unwrap_or_else(|| "UTC".to_string()),
        offset: offset().unwrap_or(0),
    }
}

fn name() -> Option<String> {
    let given = std::env::var("TZ").ok().filter(|zone| !zone.is_empty());
    let linked = || {
        let target = std::fs::read_link("/etc/localtime").ok()?;
        let text = target.to_string_lossy().into_owned();
        text.find(ZONEINFO)
            .map(|at| text[at + ZONEINFO.len()..].to_string())
    };
    given
        .map(|zone| zone.trim_start_matches(':').to_string())
        .or_else(linked)
}

fn offset() -> Option<i64> {
    let output = Command::new("date").arg("+%z").output().ok()?;
    parse(String::from_utf8_lossy(&output.stdout).trim())
}

fn parse(text: &str) -> Option<i64> {
    let (sign, digits) = match text.split_at_checked(1)? {
        ("+", rest) => (1, rest),
        ("-", rest) => (-1, rest),
        _ => return None,
    };
    let hours: i64 = digits.get(..2)?.parse().ok()?;
    let minutes: i64 = digits.get(2..4)?.parse().ok()?;
    Some(sign * (hours * 3600 + minutes * 60))
}

#[cfg(test)]
mod tests {
    use super::parse;

    #[test]
    fn an_offset_from_date_is_read_in_seconds() {
        assert_eq!(parse("-0300"), Some(-10_800));
        assert_eq!(parse("+0530"), Some(19_800));
        assert_eq!(parse("Z"), None);
    }
}
