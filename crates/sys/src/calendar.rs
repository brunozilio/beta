pub fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let year_of_era = year.rem_euclid(400);
    let shifted = (month + 9) % 12;
    let day_of_year = (153 * shifted + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

pub fn civil_from_days(days: i64) -> (i64, i64, i64) {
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
mod tests {
    use super::{instant_seconds, spoken};

    #[test]
    fn an_instant_is_read_and_said_the_way_a_person_says_it() {
        let reset = instant_seconds("2026-12-11T01:00:00.382Z").unwrap();
        assert_eq!(spoken(reset), "Dec 11 at 1am");
        assert_eq!(spoken(reset - 3 * 3600), "Dec 10 at 10pm");
        assert_eq!(spoken(reset + 11 * 3600 + 30 * 60), "Dec 11 at 12:30pm");
        assert_eq!(instant_seconds("soon"), None);
    }
}
