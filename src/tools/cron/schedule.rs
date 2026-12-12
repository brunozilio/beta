const MINUTE_MS: i64 = 60_000;
const DAY_MINUTES: i64 = 1_440;
const LOOKAHEAD: i64 = 366 * DAY_MINUTES;

#[derive(Debug, Clone, PartialEq)]
pub struct Schedule {
    minutes: Vec<bool>,
    hours: Vec<bool>,
    days: Vec<bool>,
    months: Vec<bool>,
    weekdays: Vec<bool>,
    any_day: bool,
    any_weekday: bool,
}

fn number(text: &str, field: &str) -> Result<usize, String> {
    text.parse::<usize>()
        .map_err(|_| format!("{text:?} in the {field} field is not a number"))
}

fn field(text: &str, name: &str, low: usize, high: usize) -> Result<Vec<bool>, String> {
    let mut set = vec![false; high + 1];
    for part in text.split(',') {
        let (range, step) = match part.split_once('/') {
            Some((range, step)) => (range, number(step, name)?.max(1)),
            None => (part, 1),
        };
        let (from, to) = match range {
            "*" => (low, high),
            _ => match range.split_once('-') {
                Some((from, to)) => (number(from, name)?, number(to, name)?),
                None => {
                    let at = number(range, name)?;
                    (at, if step > 1 { high } else { at })
                }
            },
        };
        if from < low || to > high || from > to {
            return Err(format!(
                "{part:?} is outside the {name} field, which runs from {low} to {high}"
            ));
        }
        for at in (from..=to).step_by(step) {
            set[at] = true;
        }
    }
    Ok(set)
}

impl Schedule {
    pub fn parse(text: &str) -> Result<Schedule, String> {
        let fields: Vec<&str> = text.split_whitespace().collect();
        let [minute, hour, day, month, weekday] = fields[..] else {
            return Err(format!(
                "{text:?} is not a cron expression; give five fields: minute hour day-of-month month day-of-week"
            ));
        };
        let mut weekdays = field(weekday, "day-of-week", 0, 7)?;
        if weekdays[7] {
            weekdays[0] = true;
        }
        Ok(Schedule {
            minutes: field(minute, "minute", 0, 59)?,
            hours: field(hour, "hour", 0, 23)?,
            days: field(day, "day-of-month", 1, 31)?,
            months: field(month, "month", 1, 12)?,
            weekdays,
            any_day: day == "*",
            any_weekday: weekday == "*",
        })
    }

    fn matches(&self, local_minute: i64) -> bool {
        let days = local_minute.div_euclid(DAY_MINUTES);
        let of_day = local_minute.rem_euclid(DAY_MINUTES);
        let (_, month, day) = sys::calendar::civil_from_days(days);
        let weekday = (days + 4).rem_euclid(7) as usize;
        let on_day = self.days[day as usize];
        let on_weekday = self.weekdays[weekday];
        let day_fits = match (self.any_day, self.any_weekday) {
            (true, true) => true,
            (true, false) => on_weekday,
            (false, true) => on_day,
            (false, false) => on_day || on_weekday,
        };
        day_fits
            && self.months[month as usize]
            && self.hours[(of_day / 60) as usize]
            && self.minutes[(of_day % 60) as usize]
    }

    pub fn next_after(&self, now_ms: i64, offset_minutes: i64) -> Option<i64> {
        let local = now_ms.div_euclid(MINUTE_MS) + offset_minutes;
        (local + 1..=local + LOOKAHEAD)
            .find(|minute| self.matches(*minute))
            .map(|minute| (minute - offset_minutes) * MINUTE_MS)
    }
}

pub fn offset(said: &str) -> Option<i64> {
    let said = said.trim();
    let (sign, digits) = match said.as_bytes().first()? {
        b'+' => (1, &said[1..]),
        b'-' => (-1, &said[1..]),
        _ => return None,
    };
    let hours: i64 = digits.get(..2)?.parse().ok()?;
    let minutes: i64 = digits.get(2..4)?.parse().ok()?;
    Some(sign * (hours * 60 + minutes))
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOON_UTC: i64 = 1_765_540_800_000;

    #[test]
    fn every_five_minutes_fires_at_the_next_multiple() {
        let every = Schedule::parse("*/5 * * * *").unwrap();
        let next = every.next_after(NOON_UTC + 61_000, 0).unwrap();
        assert_eq!(next, NOON_UTC + 5 * MINUTE_MS);
    }

    #[test]
    fn a_local_time_is_read_with_the_offset_and_weekdays_count() {
        let nine = Schedule::parse("0 9 * * 1-5").unwrap();
        let next = nine.next_after(NOON_UTC, -180).unwrap();
        let local = next / MINUTE_MS - 180;
        assert_eq!(local.rem_euclid(DAY_MINUTES), 9 * 60);
        let weekday = (local.div_euclid(DAY_MINUTES) + 4).rem_euclid(7);
        assert!((1..=5).contains(&weekday));
        assert_eq!(offset("-0300"), Some(-180));
        assert_eq!(offset("+0530"), Some(330));
    }

    #[test]
    fn a_bad_expression_says_what_cron_wants() {
        assert!(
            Schedule::parse("* * *")
                .unwrap_err()
                .contains("five fields")
        );
        assert!(
            Schedule::parse("61 * * * *")
                .unwrap_err()
                .contains("minute")
        );
        assert!(
            Schedule::parse("x * * * *")
                .unwrap_err()
                .contains("not a number")
        );
        let sunday = Schedule::parse("0 0 * * 7").unwrap();
        assert!(sunday.weekdays[0]);
    }
}
