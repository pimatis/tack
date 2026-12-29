use chrono::{DateTime, Datelike, Duration, NaiveDate, Utc};

// recurring schedules shared with the app (src/lib/task/recurrence.ts):
//   daily[:<interval>]
//   weekly[:<interval>]:<iso weekdays 1-7, comma separated or range>
//   monthly[:<interval>]:<day 1-31 | last-business | business:<1-23>>
// optional end conditions append as ;until=YYYY-MM-DD and ;count=N.
// legacy daily / weekly:<day> / monthly:<day> stay valid.

pub type Result<T> = std::result::Result<T, String>;

#[derive(Clone, Debug, PartialEq, Eq)]
enum Kind {
    Daily,
    Weekly(Vec<u32>),
    Monthly(MonthlyDay),
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum MonthlyDay {
    Day(u32),
    LastBusiness,
    Business(u32),
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Rule {
    kind: Kind,
    interval: u32,
    until: Option<NaiveDate>,
    count: Option<u32>,
}

const WEEKDAYS: [&str; 7] = [
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
    "Sunday",
];

const MAX_INTERVAL: u32 = 999;
const MAX_COUNT: u32 = 9999;
const MAX_BUSINESS_DAY: u32 = 23;

fn parse_interval(value: &str) -> Option<u32> {
    if value.is_empty() || !value.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let interval: u32 = value.parse().ok()?;
    (1..=MAX_INTERVAL).contains(&interval).then_some(interval)
}

fn parse_month_day(value: &str) -> Option<u32> {
    if value.is_empty() || value.len() > 2 || !value.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let day: u32 = value.parse().ok()?;
    (1..=31).contains(&day).then_some(day)
}

fn parse_business_day(value: &str) -> Option<u32> {
    if value.is_empty() || value.len() > 2 || !value.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let day: u32 = value.parse().ok()?;
    (1..=MAX_BUSINESS_DAY).contains(&day).then_some(day)
}

fn parse_weekday_word(value: &str) -> Option<u32> {
    let word = value.trim().to_lowercase();
    let named = match word.as_str() {
        "mon" | "monday" => Some(1),
        "tue" | "tues" | "tuesday" => Some(2),
        "wed" | "wednesday" => Some(3),
        "thu" | "thur" | "thurs" | "thursday" => Some(4),
        "fri" | "friday" => Some(5),
        "sat" | "saturday" => Some(6),
        "sun" | "sunday" => Some(7),
        _ => None,
    };
    if named.is_some() {
        return named;
    }
    if word.len() == 1 && word.bytes().all(|b| b.is_ascii_digit()) {
        let day: u32 = word.parse().ok()?;
        return (1..=7).contains(&day).then_some(day);
    }
    None
}

// accepts 1,3,5 ; mon,wed,fri ; 1-5 ; mon-fri
fn parse_weekdays(value: &str) -> Option<Vec<u32>> {
    let mut days = Vec::new();
    for raw in value.split(',') {
        let part = raw.trim();
        if part.is_empty() {
            return None;
        }
        let sep = if part.contains('–') { "–" } else { "-" };
        if let Some((start_raw, end_raw)) = part.split_once(sep) {
            if end_raw.contains(sep) {
                return None;
            }
            let start = parse_weekday_word(start_raw)?;
            let end = parse_weekday_word(end_raw)?;
            if start <= end {
                for day in start..=end {
                    days.push(day);
                }
            } else {
                for day in start..=7 {
                    days.push(day);
                }
                for day in 1..=end {
                    days.push(day);
                }
            }
        } else {
            days.push(parse_weekday_word(part)?);
        }
    }
    days.sort_unstable();
    days.dedup();
    (!days.is_empty()).then_some(days)
}

fn parse(rule: &str) -> Option<Rule> {
    let normalized = rule.trim().to_lowercase();
    if normalized.is_empty() {
        return None;
    }
    let mut pieces = normalized.split(';');
    let schedule = pieces.next()?.trim();
    if schedule.is_empty() {
        return None;
    }
    let parts: Vec<&str> = schedule.split(':').collect();
    let (kind, interval) = match parts[0] {
        "daily" => match parts.len() {
            1 => (Kind::Daily, 1),
            2 => (Kind::Daily, parse_interval(parts[1])?),
            _ => return None,
        },
        "weekly" => match parts.len() {
            2 => (Kind::Weekly(parse_weekdays(parts[1])?), 1),
            3 => (
                Kind::Weekly(parse_weekdays(parts[2])?),
                parse_interval(parts[1])?,
            ),
            _ => return None,
        },
        "monthly" => match parts.len() {
            2 => {
                if parts[1] == "last-business" {
                    (Kind::Monthly(MonthlyDay::LastBusiness), 1)
                } else {
                    (
                        Kind::Monthly(MonthlyDay::Day(parse_month_day(parts[1])?)),
                        1,
                    )
                }
            }
            3 => {
                if parts[1] == "business" {
                    (
                        Kind::Monthly(MonthlyDay::Business(parse_business_day(parts[2])?)),
                        1,
                    )
                } else {
                    let interval = parse_interval(parts[1])?;
                    let target = if parts[2] == "last-business" {
                        MonthlyDay::LastBusiness
                    } else {
                        MonthlyDay::Day(parse_month_day(parts[2])?)
                    };
                    (Kind::Monthly(target), interval)
                }
            }
            4 if parts[2] == "business" => (
                Kind::Monthly(MonthlyDay::Business(parse_business_day(parts[3])?)),
                parse_interval(parts[1])?,
            ),
            _ => return None,
        },
        _ => return None,
    };

    let mut until = None;
    let mut count = None;
    for raw_param in pieces {
        let param = raw_param.trim();
        if param.is_empty() {
            continue;
        }
        let (key, value) = param.split_once('=')?;
        match key.trim() {
            "until" => until = Some(parse_date(value)?),
            "count" => {
                let value = value.trim();
                if value.is_empty() || !value.bytes().all(|b| b.is_ascii_digit()) {
                    return None;
                }
                let parsed: u32 = value.parse().ok()?;
                if !(1..=MAX_COUNT).contains(&parsed) {
                    return None;
                }
                count = Some(parsed);
            }
            _ => return None,
        }
    }

    Some(Rule {
        kind,
        interval,
        until,
        count,
    })
}

fn serialize(rule: &Rule) -> String {
    let mut base = match &rule.kind {
        Kind::Daily => {
            if rule.interval == 1 {
                "daily".to_string()
            } else {
                format!("daily:{}", rule.interval)
            }
        }
        Kind::Weekly(days) => {
            let list = days
                .iter()
                .map(|day| day.to_string())
                .collect::<Vec<_>>()
                .join(",");
            if rule.interval == 1 {
                format!("weekly:{}", list)
            } else {
                format!("weekly:{}:{}", rule.interval, list)
            }
        }
        Kind::Monthly(target) => {
            let target = match target {
                MonthlyDay::Day(day) => day.to_string(),
                MonthlyDay::LastBusiness => "last-business".to_string(),
                MonthlyDay::Business(day) => format!("business:{}", day),
            };
            if rule.interval == 1 {
                format!("monthly:{}", target)
            } else {
                format!("monthly:{}:{}", rule.interval, target)
            }
        }
    };
    if let Some(until) = rule.until {
        base.push_str(&format!(";until={}", until.format("%Y-%m-%d")));
    }
    if let Some(count) = rule.count {
        base.push_str(&format!(";count={}", count));
    }
    base
}

// validate and canonicalize a user supplied rule; an empty value means the
// task does not repeat and is passed through so callers can clear the column
pub fn normalize(rule: &str) -> Result<String> {
    let value = rule.trim();
    if value.is_empty() {
        return Ok(String::new());
    }
    match parse(value) {
        Some(rule) => Ok(serialize(&rule)),
        None => Err(format!(
            "Invalid repeat rule '{}': use daily[:<n>], weekly[:<n>]:<mon..sun|1-7>, monthly[:<n>]:<1-31|last-business|business:<1-23>>, optionally with ;until=YYYY-MM-DD or ;count=N",
            rule
        )),
    }
}

pub fn label(rule: &str) -> Option<String> {
    let rule = parse(rule)?;
    let mut text = match &rule.kind {
        Kind::Daily => {
            if rule.interval == 1 {
                "Every day".to_string()
            } else {
                format!("Every {} days", rule.interval)
            }
        }
        Kind::Weekly(days) => {
            let is_weekdays =
                days.len() == 5 && days.iter().enumerate().all(|(i, d)| *d == i as u32 + 1);
            let day_label = if is_weekdays {
                "weekdays".to_string()
            } else {
                days.iter()
                    .map(|day| WEEKDAYS.get(*day as usize - 1).copied().unwrap_or("week"))
                    .collect::<Vec<_>>()
                    .join(", ")
            };
            if rule.interval == 1 {
                if is_weekdays {
                    "Every weekday".to_string()
                } else {
                    format!("Every {}", day_label)
                }
            } else {
                format!("Every {} weeks on {}", rule.interval, day_label)
            }
        }
        Kind::Monthly(target) => {
            let prefix = if rule.interval == 1 {
                "Every month".to_string()
            } else {
                format!("Every {} months", rule.interval)
            };
            match target {
                MonthlyDay::Day(day) => format!("{} on the {}", prefix, ordinal(*day)),
                MonthlyDay::LastBusiness => {
                    format!("{} on the last business day", prefix)
                }
                MonthlyDay::Business(day) => {
                    format!("{} on the {} business day", prefix, ordinal(*day))
                }
            }
        }
    };
    if let Some(until) = rule.until {
        text.push_str(&format!(" · until {}", until.format("%Y-%m-%d")));
    }
    if let Some(count) = rule.count {
        text.push_str(&format!(" · {} times", count));
    }
    Some(text)
}

pub fn count_limit(rule: &str) -> Option<u32> {
    parse(rule)?.count
}

fn ordinal(n: u32) -> String {
    let suffix = if (11..=13).contains(&(n % 100)) {
        "th"
    } else {
        match n % 10 {
            1 => "st",
            2 => "nd",
            3 => "rd",
            _ => "th",
        }
    };
    format!("{}{}", n, suffix)
}

pub fn parse_date(value: &str) -> Option<NaiveDate> {
    let value = value.trim();
    let end = value.find('T').unwrap_or(value.len());
    NaiveDate::parse_from_str(&value[..end], "%Y-%m-%d").ok()
}

fn iso_weekday(date: NaiveDate) -> u32 {
    date.weekday().num_days_from_monday() + 1
}

// the date the next occurrence lands on; a stale occurrence counts from today
// so completing an old task never spawns a date in the past
pub fn next_due(rule: &str, due: Option<&str>, today: NaiveDate) -> Option<(NaiveDate, i64)> {
    let parsed = parse(rule)?;
    let due_date = due.and_then(parse_date);
    let base = match due_date {
        Some(date) if date > today => date,
        _ => today,
    };

    let next = match &parsed.kind {
        Kind::Daily => base + Duration::days(parsed.interval as i64),
        Kind::Weekly(days) => {
            if days.is_empty() {
                return None;
            }
            let monday = base - Duration::days((iso_weekday(base) - 1) as i64);
            let mut candidate = None;
            for day in days {
                let date = monday + Duration::days((*day - 1) as i64);
                if date > base {
                    candidate = Some(date);
                    break;
                }
            }
            candidate.unwrap_or_else(|| {
                monday
                    + Duration::weeks(parsed.interval as i64)
                    + Duration::days((days[0] - 1) as i64)
            })
        }
        Kind::Monthly(target) => {
            let total =
                base.year() as i64 * 12 + (base.month() as i64 - 1) + parsed.interval as i64;
            let year = total.div_euclid(12) as i32;
            let month = (total.rem_euclid(12) as u32) + 1;
            match target {
                MonthlyDay::Day(day) => {
                    let last = last_day(year, month);
                    NaiveDate::from_ymd_opt(year, month, (*day).min(last))?
                }
                MonthlyDay::LastBusiness => last_business_day(year, month)?,
                MonthlyDay::Business(day) => business_day(year, month, *day)?,
            }
        }
    };

    if let Some(until) = parsed.until {
        if next > until {
            return None;
        }
    }

    let previous = due_date.unwrap_or(today);
    Some((next, (next - previous).num_days()))
}

fn last_day(year: i32, month: u32) -> u32 {
    let (next_year, next_month) = if month == 12 {
        (year + 1, 1)
    } else {
        (year, month + 1)
    };
    NaiveDate::from_ymd_opt(next_year, next_month, 1)
        .and_then(|date| date.pred_opt())
        .map(|date| date.day())
        .unwrap_or(28)
}

fn last_business_day(year: i32, month: u32) -> Option<NaiveDate> {
    let mut date = NaiveDate::from_ymd_opt(year, month, last_day(year, month))?;
    while matches!(iso_weekday(date), 6 | 7) {
        date = date.pred_opt()?;
    }
    Some(date)
}

fn business_day(year: i32, month: u32, nth: u32) -> Option<NaiveDate> {
    let last = last_day(year, month);
    let mut count = 0;
    let mut last_weekday = None;
    for day in 1..=last {
        let date = NaiveDate::from_ymd_opt(year, month, day)?;
        if matches!(iso_weekday(date), 6 | 7) {
            continue;
        }
        last_weekday = Some(date);
        count += 1;
        if count == nth {
            return Some(date);
        }
    }
    last_weekday.or_else(|| NaiveDate::from_ymd_opt(year, month, last))
}

// reminders are utc instants: shift the calendar day, keep the clock time
pub fn shift_reminder(reminder: Option<&str>, days: i64) -> Option<String> {
    let value = reminder?;
    let parsed = DateTime::parse_from_rfc3339(value).ok()?;
    Some(
        (parsed.with_timezone(&Utc) + Duration::days(days))
            .format("%Y-%m-%dT%H:%M:%S%.3fZ")
            .to_string(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(value: &str) -> NaiveDate {
        NaiveDate::parse_from_str(value, "%Y-%m-%d").unwrap()
    }

    #[test]
    fn legacy_rules_stay_the_same() {
        assert_eq!(normalize("daily").unwrap(), "daily");
        assert_eq!(normalize("weekly:1").unwrap(), "weekly:1");
        assert_eq!(normalize("weekly:mon").unwrap(), "weekly:1");
        assert_eq!(normalize("monthly:15").unwrap(), "monthly:15");
        assert_eq!(label("daily").unwrap(), "Every day");
        assert_eq!(label("weekly:1").unwrap(), "Every Monday");
        assert_eq!(label("monthly:15").unwrap(), "Every month on the 15th");
        let today = date("2026-12-29");
        assert_eq!(
            next_due("daily", Some("2026-12-29"), today).unwrap().0,
            date("2026-12-30")
        );
        assert_eq!(
            next_due("weekly:1", Some("2026-12-29"), today).unwrap().0,
            date("2027-01-04")
        );
        assert_eq!(
            next_due("monthly:15", Some("2026-12-29"), today).unwrap().0,
            date("2027-01-15")
        );
    }

    #[test]
    fn intervals_multiple_days_and_ranges() {
        assert_eq!(normalize("daily:2").unwrap(), "daily:2");
        assert_eq!(normalize("weekly:2:wed,mon,wed").unwrap(), "weekly:2:1,3");
        assert_eq!(normalize("weekly:1-5").unwrap(), "weekly:1,2,3,4,5");
        assert_eq!(
            label("weekly:2:1,3").unwrap(),
            "Every 2 weeks on Monday, Wednesday"
        );
        assert_eq!(label("weekly:1,2,3,4,5").unwrap(), "Every weekday");
        assert_eq!(label("daily:2").unwrap(), "Every 2 days");
        let today = date("2026-12-29"); // tuesday
        assert_eq!(
            next_due("weekly:2:1", Some("2026-12-28"), today).unwrap().0,
            date("2027-01-11")
        );
        assert_eq!(
            next_due("weekly:1,2,3,4,5", Some("2027-01-01"), today)
                .unwrap()
                .0,
            date("2027-01-04")
        );
        assert_eq!(
            next_due("weekly:1,3", Some("2026-12-28"), today).unwrap().0,
            date("2026-12-30")
        );
    }

    #[test]
    fn business_day_rules() {
        assert_eq!(
            normalize("monthly:last-business").unwrap(),
            "monthly:last-business"
        );
        assert_eq!(
            normalize("monthly:3:business:2").unwrap(),
            "monthly:3:business:2"
        );
        assert_eq!(
            label("monthly:last-business").unwrap(),
            "Every month on the last business day"
        );
        assert_eq!(
            label("monthly:business:3").unwrap(),
            "Every month on the 3rd business day"
        );
        let today = date("2026-12-29");
        assert_eq!(
            next_due("monthly:last-business", Some("2026-12-01"), today)
                .unwrap()
                .0,
            date("2027-01-29")
        );
        let november = date("2026-11-01");
        assert_eq!(
            next_due("monthly:business:3", Some("2026-11-01"), november)
                .unwrap()
                .0,
            date("2026-12-03")
        );
        // 23rd business day clamps to the last business day when a month has fewer
        assert_eq!(
            next_due("monthly:business:23", Some("2026-11-01"), november)
                .unwrap()
                .0,
            date("2026-12-31")
        );
    }

    #[test]
    fn end_conditions() {
        assert_eq!(
            normalize("weekly:2:1,3;until=2027-03-01;count=5").unwrap(),
            "weekly:2:1,3;until=2027-03-01;count=5"
        );
        assert_eq!(
            label("daily;until=2027-03-01;count=5").unwrap(),
            "Every day · until 2027-03-01 · 5 times"
        );
        assert_eq!(count_limit("daily;until=2027-03-01;count=5"), Some(5));
        let today = date("2026-12-29");
        assert!(next_due("daily;until=2026-12-30", Some("2026-12-29"), today).is_some());
        assert!(next_due("daily;until=2026-12-29", Some("2026-12-29"), today).is_none());
        assert!(next_due("daily;until=2026-12-29", None, today).is_none());
    }

    #[test]
    fn invalid_rules_are_rejected() {
        for rule in [
            "weekly:0",
            "weekly:8",
            "weekly:2:",
            "weekly:1-8",
            "monthly:32",
            "monthly:business:24",
            "monthly:business",
            "daily;until=2026-02-30",
            "daily;count=0",
            "daily;bogus=1",
        ] {
            assert!(normalize(rule).is_err(), "{rule} should be rejected");
        }
        assert_eq!(normalize("").unwrap(), "");
    }
}
