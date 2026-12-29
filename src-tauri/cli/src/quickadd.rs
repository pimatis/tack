use chrono::{Datelike, Duration, NaiveDate, NaiveDateTime, NaiveTime};
use serde::Deserialize;
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

// natural language quick-add parser; mirror of src/lib/quickadd/parse.ts.
// both sides read the shared vocabulary in src/lib/quickadd/langs.json so a
// new language is a data change, not a code change. every language is active
// at once - users can mix ("yarın at 5pm"). see the ts file for the grammar table
#[derive(Debug, Default)]
pub struct Parsed {
    pub title: String,
    pub project_key: Option<String>,
    pub template_name: Option<String>,
    pub label_names: Vec<String>,
    pub priority: Option<i32>,
    pub pinned: bool,
    pub due_date: Option<NaiveDate>,
    pub end_date: Option<NaiveDate>,
    // local naive datetime; callers convert to the utc iso storage form
    pub reminder: Option<NaiveDateTime>,
    pub recurrence: Option<String>,
    pub estimate_minutes: Option<i64>,
}

#[derive(Deserialize, Default)]
struct Lang {
    #[serde(default)]
    weekdays: Vec<Vec<String>>,
    #[serde(default)]
    today: Vec<String>,
    #[serde(default)]
    tomorrow: Vec<String>,
    #[serde(default, rename = "nextWeek")]
    next_week: Vec<String>,
    #[serde(default, rename = "nextMonth")]
    next_month: Vec<String>,
    #[serde(default)]
    next: Vec<String>,
    #[serde(default, rename = "in")]
    in_words: Vec<String>,
    #[serde(default)]
    every: Vec<String>,
    #[serde(default)]
    day: Vec<String>,
    #[serde(default)]
    week: Vec<String>,
    #[serde(default)]
    month: Vec<String>,
    #[serde(default)]
    end: Vec<String>,
    #[serde(default)]
    due: Vec<String>,
    #[serde(default)]
    at: Vec<String>,
    #[serde(default, rename = "weekdayAll")]
    weekday_all: Vec<String>,
    #[serde(default, rename = "businessDay")]
    business_day: Vec<String>,
    #[serde(default)]
    last: Vec<String>,
    #[serde(default)]
    ordinals: HashMap<String, u32>,
    #[serde(default, rename = "countUnits")]
    count_units: Vec<String>,
    #[serde(default)]
    after: Vec<String>,
    #[serde(default)]
    conjunction: Vec<String>,
    #[serde(default)]
    of: Vec<String>,
    #[serde(default)]
    article: Vec<String>,
    #[serde(default)]
    filler: Vec<String>,
    #[serde(default, rename = "namedTimes")]
    named_times: HashMap<String, u32>,
    #[serde(default)]
    rules: HashMap<String, Vec<String>>,
    #[serde(default)]
    priorities: HashMap<String, Vec<String>>,
    #[serde(default)]
    pin: Vec<String>,
}

#[derive(Default)]
struct Vocab {
    weekdays: HashMap<String, u32>,
    today: HashSet<String>,
    tomorrow: HashSet<String>,
    next_week: HashSet<String>,
    next_month: HashSet<String>,
    next: HashSet<String>,
    in_words: HashSet<String>,
    every: HashSet<String>,
    end: HashSet<String>,
    due: HashSet<String>,
    at: HashSet<String>,
    weekday_all: HashSet<String>,
    business_day: HashSet<String>,
    last: HashSet<String>,
    ordinals: HashMap<String, u32>,
    count_units: HashSet<String>,
    after: HashSet<String>,
    conjunction: HashSet<String>,
    of: HashSet<String>,
    article: HashSet<String>,
    filler: HashSet<String>,
    // localized unit words plus the d/w/m letters -> day / week / month
    units: HashMap<String, char>,
    named_times: HashMap<String, u32>,
    rules: HashMap<String, String>,
    priorities: HashMap<String, i32>,
    pin: HashSet<String>,
}

static VOCAB: OnceLock<Vocab> = OnceLock::new();

fn vocab() -> &'static Vocab {
    VOCAB.get_or_init(|| {
        let langs: HashMap<String, Lang> =
            serde_json::from_str(include_str!("../../../src/lib/quickadd/langs.json"))
                .expect("langs.json must stay valid");
        let mut v = Vocab::default();
        for lang in langs.values() {
            for (i, names) in lang.weekdays.iter().enumerate() {
                for n in names {
                    v.weekdays.insert(n.clone(), i as u32 + 1);
                }
            }
            v.today.extend(lang.today.iter().cloned());
            v.tomorrow.extend(lang.tomorrow.iter().cloned());
            v.next_week.extend(lang.next_week.iter().cloned());
            v.next_month.extend(lang.next_month.iter().cloned());
            v.next.extend(lang.next.iter().cloned());
            v.in_words.extend(lang.in_words.iter().cloned());
            v.every.extend(lang.every.iter().cloned());
            v.end.extend(lang.end.iter().cloned());
            v.due.extend(lang.due.iter().cloned());
            v.at.extend(lang.at.iter().cloned());
            v.weekday_all.extend(lang.weekday_all.iter().cloned());
            v.business_day.extend(lang.business_day.iter().cloned());
            v.last.extend(lang.last.iter().cloned());
            v.ordinals
                .extend(lang.ordinals.iter().map(|(k, n)| (k.clone(), *n)));
            v.count_units.extend(lang.count_units.iter().cloned());
            v.after.extend(lang.after.iter().cloned());
            v.conjunction.extend(lang.conjunction.iter().cloned());
            v.of.extend(lang.of.iter().cloned());
            v.article.extend(lang.article.iter().cloned());
            v.filler.extend(lang.filler.iter().cloned());
            v.units.extend(lang.day.iter().map(|w| (w.clone(), 'd')));
            v.units.extend(lang.week.iter().map(|w| (w.clone(), 'w')));
            v.units.extend(lang.month.iter().map(|w| (w.clone(), 'm')));
            v.named_times
                .extend(lang.named_times.iter().map(|(k, m)| (k.clone(), *m)));
            for (kind, words) in &lang.rules {
                for w in words {
                    v.rules.insert(w.clone(), kind.clone());
                }
            }
            for (p, words) in &lang.priorities {
                if let Ok(p) = p.parse::<i32>() {
                    for w in words {
                        v.priorities.insert(w.clone(), p);
                    }
                }
            }
            v.pin.extend(lang.pin.iter().cloned());
        }
        // language-neutral forms: unit letters and p0..p4 / digit priorities
        for (w, k) in [("d", 'd'), ("w", 'w'), ("m", 'm')] {
            v.units.insert(w.to_string(), k);
        }
        for p in 0..=4i32 {
            v.priorities.insert(format!("p{}", p), p);
            v.priorities.insert(p.to_string(), p);
        }
        v
    })
}

// first occurrence of the iso weekday strictly after today
fn next_weekday(today: NaiveDate, iso: u32) -> NaiveDate {
    let cur = today.weekday().num_days_from_monday() + 1;
    let delta = (iso + 7 - cur) % 7;
    today + Duration::days(if delta == 0 { 7 } else { delta as i64 })
}

fn days_in_month(year: i32, month: u32) -> u32 {
    let (y, m) = if month == 12 {
        (year + 1, 1)
    } else {
        (year, month + 1)
    };
    (NaiveDate::from_ymd_opt(y, m, 1).unwrap() - Duration::days(1)).day()
}

// shift the calendar month, clamping to the target month's last day
fn add_months(date: NaiveDate, months: i64) -> NaiveDate {
    let total = date.year() as i64 * 12 + date.month() as i64 - 1 + months;
    let (year, month) = (total.div_euclid(12) as i32, total.rem_euclid(12) as u32 + 1);
    let day = date.day().min(days_in_month(year, month));
    NaiveDate::from_ymd_opt(year, month, day).unwrap_or(date)
}

fn iso_weekday(date: NaiveDate) -> u32 {
    date.weekday().num_days_from_monday() + 1
}

fn unique_sorted(values: &[u32]) -> Vec<u32> {
    let mut out = values.to_vec();
    out.sort_unstable();
    out.dedup();
    out
}

fn daily_rule(interval: u32) -> String {
    if interval <= 1 {
        "daily".to_string()
    } else {
        format!("daily:{}", interval)
    }
}

fn weekly_rule(interval: u32, days: &[u32]) -> String {
    let list = unique_sorted(days)
        .iter()
        .map(|day| day.to_string())
        .collect::<Vec<_>>()
        .join(",");
    if interval <= 1 {
        format!("weekly:{}", list)
    } else {
        format!("weekly:{}:{}", interval, list)
    }
}

fn monthly_rule(interval: u32, target: &str) -> String {
    if interval <= 1 {
        format!("monthly:{}", target)
    } else {
        format!("monthly:{}:{}", interval, target)
    }
}

// vocabulary matching ignores sentence punctuation around a word
fn clean_word(token: &str) -> String {
    let lower = token.to_lowercase();
    lower
        .trim_start_matches(|c| c == ',' || c == ';')
        .trim_end_matches(|c| c == ',' || c == ';' || c == '.')
        .to_string()
}

fn match_phrase(tokens: &[String], start: usize, phrases: &HashSet<String>) -> Option<usize> {
    if phrases.is_empty() || start >= tokens.len() {
        return None;
    }
    let max = (tokens.len() - start).min(3);
    for length in (1..=max).rev() {
        let candidate = (start..start + length)
            .map(|i| clean_word(&tokens[i]))
            .collect::<Vec<_>>()
            .join(" ");
        if phrases.contains(&candidate) {
            return Some(length);
        }
    }
    None
}

fn weekday_word(word: &str, v: &Vocab) -> Option<u32> {
    v.weekdays.get(&clean_word(word)).copied()
}

fn parse_weekday_spec(token: &str, v: &Vocab) -> Option<Vec<u32>> {
    let raw = token
        .trim()
        .trim_start_matches(|c| c == ',' || c == ';')
        .trim_end_matches(|c| c == ',' || c == ';');
    if raw.is_empty() {
        return None;
    }
    let mut days = Vec::new();
    for raw_part in raw.split(',') {
        let part = raw_part.trim();
        if part.is_empty() {
            continue;
        }
        let sep = if part.contains('–') { "–" } else { "-" };
        if part.contains(sep) {
            let mut bits = part.split(sep);
            let start_raw = bits.next()?;
            let end_raw = bits.next()?;
            if bits.next().is_some() {
                return None;
            }
            let start = weekday_word(start_raw, v)?;
            let end = weekday_word(end_raw, v)?;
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
            days.push(weekday_word(part, v)?);
        }
    }
    let unique = unique_sorted(&days);
    (!unique.is_empty()).then_some(unique)
}

fn parse_weekday_list(tokens: &[String], start: usize, v: &Vocab) -> Option<(Vec<u32>, usize)> {
    let mut idx = start;
    let mut parsed_any = false;
    let mut days = Vec::new();
    while idx < tokens.len() {
        let cleaned = clean_word(&tokens[idx]);
        if v.conjunction.contains(&cleaned) {
            if !parsed_any {
                break;
            }
            if idx + 1 >= tokens.len() || parse_weekday_spec(&tokens[idx + 1], v).is_none() {
                break;
            }
            idx += 1;
            continue;
        }
        let Some(spec) = parse_weekday_spec(&tokens[idx], v) else {
            break;
        };
        days.extend(spec);
        parsed_any = true;
        idx += 1;
    }
    if parsed_any {
        Some((unique_sorted(&days), idx))
    } else {
        None
    }
}

fn apostrophe_letters(rest: &str) -> bool {
    if let Some(after) = rest.strip_prefix('\'').or_else(|| rest.strip_prefix('’')) {
        !after.is_empty() && after.chars().all(|c| c.is_alphabetic())
    } else {
        false
    }
}

fn parse_ordinal_token(token: &str, v: &Vocab) -> Option<u32> {
    let raw = token
        .trim()
        .trim_end_matches(|c| c == ',' || c == ';')
        .to_lowercase();
    let digits_len = raw.bytes().take_while(|b| b.is_ascii_digit()).count();
    if digits_len > 0 && digits_len <= 2 {
        let digits = &raw[..digits_len];
        let rest = &raw[digits_len..];
        let valid_rest = rest.is_empty()
            || rest == "."
            || matches!(rest, "st" | "nd" | "rd" | "th")
            || apostrophe_letters(rest);
        if valid_rest {
            let value: u32 = digits.parse().ok()?;
            return (value >= 1).then_some(value);
        }
    }
    v.ordinals.get(&clean_word(&raw)).copied()
}

// leading day of a month token, including inflected forms like "15'inde"
fn leading_day(token: &str) -> Option<u32> {
    let raw = token.trim_start_matches(|c| c == ',' || c == ';');
    let digits_len = raw.bytes().take_while(|b| b.is_ascii_digit()).count();
    if digits_len == 0 || digits_len > 2 {
        return None;
    }
    let rest = &raw[digits_len..];
    let valid_rest = rest.is_empty()
        || rest == "."
        || rest.chars().all(|c| c.is_alphabetic())
        || apostrophe_letters(rest);
    if !valid_rest {
        return None;
    }
    let day: u32 = raw[..digits_len].parse().ok()?;
    (1..=31).contains(&day).then_some(day)
}

fn consume_of_month(tokens: &[String], start: usize, v: &Vocab) -> Option<usize> {
    if start >= tokens.len() || !v.of.contains(&clean_word(&tokens[start])) {
        return None;
    }
    let mut idx = start + 1;
    if idx < tokens.len() && v.article.contains(&clean_word(&tokens[idx])) {
        idx += 1;
    }
    if idx < tokens.len() && v.units.get(&clean_word(&tokens[idx])) == Some(&'m') {
        Some(idx + 1)
    } else {
        None
    }
}

struct BusinessMatch {
    last: bool,
    nth: Option<u32>,
    consumed: usize,
}

fn match_business_rule(tokens: &[String], start: usize, v: &Vocab) -> Option<BusinessMatch> {
    let mut idx = start;
    while idx < tokens.len() && v.article.contains(&clean_word(&tokens[idx])) {
        idx += 1;
    }
    if idx >= tokens.len() {
        return None;
    }
    let word = clean_word(&tokens[idx]);
    if v.last.contains(&word) {
        let phrase = match_phrase(tokens, idx + 1, &v.business_day)?;
        let mut end = idx + 1 + phrase;
        if let Some(trailing) = consume_of_month(tokens, end, v) {
            end = trailing;
        }
        return Some(BusinessMatch {
            last: true,
            nth: None,
            consumed: end - start,
        });
    }
    let nth = parse_ordinal_token(&tokens[idx], v)?;
    if !(1..=23).contains(&nth) {
        return None;
    }
    let phrase = match_phrase(tokens, idx + 1, &v.business_day)?;
    let mut end = idx + 1 + phrase;
    if let Some(trailing) = consume_of_month(tokens, end, v) {
        end = trailing;
    }
    Some(BusinessMatch {
        last: false,
        nth: Some(nth),
        consumed: end - start,
    })
}

struct MonthMatch {
    target: String,
    consumed: usize,
    explicit: bool,
}

fn parse_month_after_unit(
    tokens: &[String],
    pos: usize,
    today: NaiveDate,
    v: &Vocab,
) -> MonthMatch {
    let mut offsets = vec![0usize];
    if pos < tokens.len() && v.due.contains(&clean_word(&tokens[pos])) {
        offsets.push(1);
    }
    for offset in &offsets {
        if let Some(matched) = match_business_rule(tokens, pos + offset, v) {
            return MonthMatch {
                target: if matched.last {
                    "last-business".to_string()
                } else {
                    format!("business:{}", matched.nth.unwrap_or(1))
                },
                consumed: offset + matched.consumed,
                explicit: true,
            };
        }
    }
    for offset in &offsets {
        let index = pos + offset;
        if index >= tokens.len() {
            continue;
        }
        if let Some(day) = leading_day(&tokens[index]) {
            return MonthMatch {
                target: day.to_string(),
                consumed: offset + 1,
                explicit: true,
            };
        }
    }
    MonthMatch {
        target: today.day().to_string(),
        consumed: 0,
        explicit: false,
    }
}

fn parse_week_after_unit(tokens: &[String], pos: usize, v: &Vocab) -> Option<(Vec<u32>, usize)> {
    if let Some(found) = parse_weekday_list(tokens, pos, v) {
        if !found.0.is_empty() {
            return Some(found);
        }
    }
    if pos < tokens.len() && v.due.contains(&clean_word(&tokens[pos])) {
        if let Some(found) = parse_weekday_list(tokens, pos + 1, v) {
            if !found.0.is_empty() {
                return Some(found);
            }
        }
    }
    None
}

fn parse_every_clause(
    tokens: &[String],
    start: usize,
    today: NaiveDate,
    v: &Vocab,
) -> Option<(String, usize)> {
    let j = start + 1;
    if j >= tokens.len() {
        return None;
    }

    if let Some(length) = match_phrase(tokens, j, &v.weekday_all) {
        return Some((weekly_rule(1, &[1, 2, 3, 4, 5]), j + length));
    }
    if let Some(length) = match_phrase(tokens, j, &v.business_day) {
        return Some((weekly_rule(1, &[1, 2, 3, 4, 5]), j + length));
    }
    if let Some((days, next)) = parse_weekday_list(tokens, j, v) {
        if !days.is_empty() {
            return Some((weekly_rule(1, &days), next));
        }
    }

    let mut interval = 1u32;
    let mut unit: Option<char> = None;
    let mut unit_index = 0usize;
    let maybe_number = clean_word(&tokens[j]);
    if !maybe_number.is_empty() && maybe_number.bytes().all(|b| b.is_ascii_digit()) {
        if let Ok(value) = maybe_number.parse::<u32>() {
            if (1..=999).contains(&value) && j + 1 < tokens.len() {
                if let Some(next_unit) = v.units.get(&clean_word(&tokens[j + 1])).copied() {
                    interval = value;
                    unit = Some(next_unit);
                    unit_index = j + 1;
                }
            }
        }
    }
    if unit.is_none() {
        if let Some(bare_unit) = v.units.get(&clean_word(&tokens[j])).copied() {
            interval = 1;
            unit = Some(bare_unit);
            unit_index = j;
        }
    }

    if let Some(unit) = unit {
        let mut pos = unit_index + 1;
        let unit_token = clean_word(&tokens[unit_index]);
        let filler_present = pos < tokens.len() && v.filler.contains(&clean_word(&tokens[pos]));
        let inflected = unit_token.ends_with("da")
            || unit_token.ends_with("de")
            || unit_token.ends_with("ta")
            || unit_token.ends_with("te");

        if unit == 'd' {
            if filler_present && (interval > 1 || inflected) {
                pos += 1;
            }
            return Some((daily_rule(interval), pos));
        }

        if unit == 'w' {
            let matched = parse_week_after_unit(tokens, pos, v);
            if let Some((days, end)) = matched {
                return Some((weekly_rule(interval, &days), end));
            }
            if filler_present {
                if let Some((days, end)) = parse_week_after_unit(tokens, pos + 1, v) {
                    return Some((weekly_rule(interval, &days), end));
                }
            }
            let end = if filler_present && (interval > 1 || inflected) {
                pos + 1
            } else {
                pos
            };
            return Some((weekly_rule(interval, &[iso_weekday(today)]), end));
        }

        // monthly: accept the rule after the unit, or after the filler word
        let mut bases = vec![pos];
        if filler_present {
            bases.push(pos + 1);
        }
        for base in &bases {
            let parsed = parse_month_after_unit(tokens, *base, today, v);
            if parsed.explicit {
                return Some((
                    monthly_rule(interval, &parsed.target),
                    *base + parsed.consumed,
                ));
            }
        }
        let consume_filler = filler_present && (interval > 1 || inflected);
        let base = if consume_filler { pos + 1 } else { pos };
        let fallback = parse_month_after_unit(tokens, base, today, v);
        return Some((
            monthly_rule(interval, &fallback.target),
            base + fallback.consumed,
        ));
    }

    if maybe_number.len() <= 2 && maybe_number.bytes().all(|b| b.is_ascii_digit()) {
        if let Ok(day) = maybe_number.parse::<u32>() {
            if (1..=31).contains(&day) {
                return Some((monthly_rule(1, &day.to_string()), j + 1));
            }
        }
    }
    None
}

fn valid_date_suffix(rest: &str) -> bool {
    rest.is_empty() || rest.chars().all(|c| c.is_alphabetic()) || apostrophe_letters(rest)
}

fn parse_date_token(token: &str, today: NaiveDate, v: &Vocab) -> Option<NaiveDate> {
    if v.today.contains(token) {
        return Some(today);
    }
    if v.tomorrow.contains(token) {
        return Some(today + Duration::days(1));
    }
    if v.next_week.contains(token) {
        return Some(today + Duration::days(7));
    }
    if v.next_month.contains(token) {
        return Some(add_months(today, 1));
    }
    let raw = token.trim_end_matches(|c| c == ',' || c == ';');
    if raw.len() >= 10 && raw.is_char_boundary(10) {
        let head = &raw[..10];
        let rest = &raw[10..];
        if valid_date_suffix(rest) {
            let bytes = head.as_bytes();
            if bytes[4] == b'-' && bytes[7] == b'-' {
                if let Ok(date) = NaiveDate::parse_from_str(head, "%Y-%m-%d") {
                    return Some(date);
                }
            } else if bytes[2] == b'.' && bytes[5] == b'.' {
                if let Ok(date) = NaiveDate::parse_from_str(head, "%d.%m.%Y") {
                    return Some(date);
                }
            }
        }
    }
    v.weekdays
        .get(raw)
        .copied()
        .map(|iso| next_weekday(today, iso))
}

// "15:00", "9:30", "3pm", "3:45pm", "18h30" -> minutes since midnight
fn parse_time_token(token: &str) -> Option<u32> {
    // "18h" / "18h30" (fr)
    if let Some((h_str, m_str)) = token.split_once('h') {
        if !h_str.is_empty()
            && h_str.bytes().all(|b| b.is_ascii_digit())
            && (m_str.is_empty() || (m_str.len() == 2 && m_str.bytes().all(|b| b.is_ascii_digit())))
        {
            let h: u32 = h_str.parse().ok()?;
            let m: u32 = if m_str.is_empty() {
                0
            } else {
                m_str.parse().ok()?
            };
            if h <= 23 && m <= 59 {
                return Some(h * 60 + m);
            }
        }
    }
    let (body, suffix) = if let Some(b) = token.strip_suffix("am") {
        (b, Some("am"))
    } else if let Some(b) = token.strip_suffix("pm") {
        (b, Some("pm"))
    } else {
        (token, None)
    };
    // a bare number without suffix or colon is not a time token
    if suffix.is_none() && !body.contains(':') {
        return None;
    }
    let (h_str, m_str) = match body.split_once(':') {
        Some((h, m)) => (h, m),
        None => (body, "0"),
    };
    if h_str.is_empty() || !m_str.is_empty() && !m_str.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    if !h_str.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let mut h: u32 = h_str.parse().ok()?;
    let m: u32 = if m_str.is_empty() {
        0
    } else {
        m_str.parse().ok()?
    };
    if m > 59 {
        return None;
    }
    match suffix {
        None => {
            if h > 23 {
                return None;
            }
        }
        Some("am") => {
            if !(1..=12).contains(&h) {
                return None;
            }
            if h == 12 {
                h = 0;
            }
        }
        _ => {
            if !(1..=12).contains(&h) {
                return None;
            }
            if h != 12 {
                h += 12;
            }
        }
    }
    Some(h * 60 + m)
}

// "~90", "~90m", "~2h", "~1h30m", "~1.5h" -> minutes, same format as --estimate
fn parse_estimate_token(token: &str) -> Option<i64> {
    let inner = token.strip_prefix('~')?;
    if inner.is_empty() {
        return None;
    }
    if let Some((h, rest)) = inner.split_once('h') {
        let hours: f64 = h.parse().ok()?;
        let mins: i64 = rest.trim_end_matches('m').parse().unwrap_or(0);
        return Some((hours * 60.0).round() as i64 + mins);
    }
    inner.trim_end_matches('m').parse().ok()
}

// bare "daily" / "weekly" / "monthly" only count as a rule as the last word,
// so titles like "weekly sync" survive; the storage form works anywhere
fn normalize_rule(token: &str, today: NaiveDate, is_last: bool, v: &Vocab) -> Option<String> {
    if let Some(kind) = v.rules.get(token) {
        if !is_last {
            return None;
        }
        return Some(match kind.as_str() {
            "daily" => "daily".to_string(),
            "weekly" => format!("weekly:{}", today.weekday().num_days_from_monday() + 1),
            _ => format!("monthly:{}", today.day()),
        });
    }
    if !token.contains(':') {
        return None;
    }
    crate::recurrence::normalize(token)
        .ok()
        .filter(|r| !r.is_empty())
}

// "<in> 3d" / "<in> 3 days" -> (due date, tokens consumed)
fn parse_in(
    token: &str,
    lookahead: Option<&str>,
    today: NaiveDate,
    v: &Vocab,
) -> Option<(NaiveDate, usize)> {
    let digits: usize = token.bytes().take_while(|b| b.is_ascii_digit()).count();
    if digits == 0 {
        return None;
    }
    let (num, suffix) = token.split_at(digits);
    let n: i64 = num.parse().ok()?;
    let (unit, consumed) = if suffix.is_empty() {
        (v.units.get(lookahead?)?, 3)
    } else {
        (v.units.get(suffix)?, 2)
    };
    let date = match unit {
        'd' => today + Duration::days(n),
        'w' => today + Duration::weeks(n),
        'm' => add_months(today, n),
        _ => return None,
    };
    Some((date, consumed))
}

pub fn parse(input: &str, today: NaiveDate, now: NaiveTime) -> Parsed {
    let v = vocab();
    // lowercase copy drives matching; the original casing feeds the title
    let raw_tokens: Vec<&str> = input.split_whitespace().collect();
    let tokens: Vec<String> = raw_tokens.iter().map(|t| t.to_lowercase()).collect();
    let mut title: Vec<&str> = Vec::new();
    let mut out = Parsed::default();
    let mut due: Option<NaiveDate> = None;
    let mut due_explicit = false;
    let mut pending_end: Option<NaiveDate> = None;
    let mut pending_count: Option<u32> = None;
    let mut time_of_day: Option<u32> = None;

    let mut i = 0;
    while i < tokens.len() {
        let t = tokens[i].as_str();
        // lead words consume the following token only when it matches, so a
        // plain "meet at home" keeps both words in the title
        if let Some(n) = tokens.get(i + 1).map(|s| s.as_str()) {
            if v.next.contains(t) {
                if let Some(iso) = v.weekdays.get(n) {
                    due = Some(next_weekday(today, *iso) + Duration::days(7));
                    due_explicit = true;
                    i += 2;
                    continue;
                }
                match v.units.get(n) {
                    Some('w') => {
                        due = Some(today + Duration::days(7));
                        due_explicit = true;
                        i += 2;
                        continue;
                    }
                    Some('m') => {
                        due = Some(add_months(today, 1));
                        due_explicit = true;
                        i += 2;
                        continue;
                    }
                    _ => {}
                }
            }
            if v.in_words.contains(t) {
                if let Some((d, consumed)) =
                    parse_in(n, tokens.get(i + 2).map(|s| s.as_str()), today, v)
                {
                    due = Some(d);
                    due_explicit = true;
                    i += consumed;
                    continue;
                }
            }
            if v.every.contains(t) {
                if let Some((rule, next)) = parse_every_clause(&tokens, i, today, v) {
                    out.recurrence = Some(rule);
                    i = next;
                    continue;
                }
            }
            if v.end.contains(t) {
                if let Some(d) = parse_date_token(n, today, v) {
                    pending_end = Some(d);
                    i += 2;
                    continue;
                }
            }
            if v.due.contains(t) {
                if let Some(d) = parse_date_token(n, today, v) {
                    due = Some(d);
                    due_explicit = true;
                    i += 2;
                    continue;
                }
            }
            if v.at.contains(t) {
                // "<at> 18" accepts a bare hour on top of regular time forms
                let bare = n.parse::<u32>().ok().filter(|h| *h <= 23).map(|h| h * 60);
                if let Some(m) = parse_time_token(n).or(bare) {
                    time_of_day = Some(m);
                    i += 2;
                    continue;
                }
            }
        }

        // "<N> kez" / "5 times" after a recurrence caps the series length
        if out.recurrence.is_some()
            && !t.is_empty()
            && t.len() <= 4
            && t.bytes().all(|b| b.is_ascii_digit())
        {
            let count_word = tokens.get(i + 1).map(|s| clean_word(s)).unwrap_or_default();
            if v.count_units.contains(&count_word) {
                if let Ok(value) = t.parse::<u32>() {
                    if (1..=9999).contains(&value) {
                        pending_count = Some(value);
                        i += 2;
                        if i < tokens.len() && v.after.contains(&clean_word(&tokens[i])) {
                            i += 1;
                        }
                        continue;
                    }
                }
            }
        }

        // "hafta içi her gün" / "weekdays" / "weekdays every day"
        if let Some(length) = match_phrase(&tokens, i, &v.weekday_all) {
            let mut end = i + length;
            if end + 1 < tokens.len()
                && v.every.contains(&clean_word(&tokens[end]))
                && v.units.get(&clean_word(&tokens[end + 1])) == Some(&'d')
            {
                end += 2;
            }
            out.recurrence = Some(weekly_rule(1, &[1, 2, 3, 4, 5]));
            i = end;
            continue;
        }

        // "ayın son iş günü" / "ayın 3. iş günü" without a leading "her"
        if v.units.get(&clean_word(t)) == Some(&'m') {
            let month_rule = parse_month_after_unit(&tokens, i + 1, today, v);
            if month_rule.explicit {
                out.recurrence = Some(monthly_rule(1, &month_rule.target));
                i = i + 1 + month_rule.consumed;
                continue;
            }
        }

        if let Some(d) = parse_date_token(t, today, v) {
            // suffix form: "2026-12-31'e kadar" / "2026-12-31 until"
            if i + 1 < tokens.len() && v.end.contains(&clean_word(&tokens[i + 1])) {
                pending_end = Some(d);
                i += 2;
                continue;
            }
            due = Some(d);
            due_explicit = true;
            i += 1;
            continue;
        }
        if let Some(rule) = normalize_rule(t, today, i == tokens.len() - 1, v) {
            out.recurrence = Some(rule);
            i += 1;
            continue;
        }
        if let Some(m) = parse_time_token(t) {
            time_of_day = Some(m);
            i += 1;
            continue;
        }
        if due_explicit {
            if let Some(m) = v.named_times.get(t) {
                time_of_day = Some(*m);
                i += 1;
                continue;
            }
        }
        if let Some(key) = t.strip_prefix('#').filter(|s| !s.is_empty()) {
            out.project_key = Some(key.to_string());
            i += 1;
            continue;
        }
        if let Some(name) = t.strip_prefix('@').filter(|s| !s.is_empty()) {
            out.template_name = Some(name.to_string());
            i += 1;
            continue;
        }
        if let Some(name) = t.strip_prefix('+').filter(|s| !s.is_empty()) {
            out.label_names.push(name.to_string());
            i += 1;
            continue;
        }
        if let Some(flag) = t.strip_prefix('!').filter(|s| !s.is_empty()) {
            if v.pin.contains(flag) {
                out.pinned = true;
                i += 1;
                continue;
            }
            if let Some(p) = v.priorities.get(flag) {
                out.priority = Some(*p);
                i += 1;
                continue;
            }
        }
        if let Some(est) = parse_estimate_token(t) {
            out.estimate_minutes = Some(est);
            i += 1;
            continue;
        }

        title.push(raw_tokens[i]);
        i += 1;
    }

    out.title = title.join(" ");
    out.due_date = due;

    if let Some(rule) = out.recurrence.take() {
        let mut rule = rule;
        if let Some(end) = pending_end {
            rule.push_str(&format!(";until={}", end.format("%Y-%m-%d")));
        }
        if let Some(count) = pending_count {
            rule.push_str(&format!(";count={}", count));
        }
        out.recurrence = Some(rule);
    } else if let Some(end) = pending_end {
        out.end_date = Some(end);
    }

    if let Some(m) = time_of_day {
        let mut day = due.unwrap_or(today);
        let time = NaiveTime::from_hms_opt(m / 60, m % 60, 0).unwrap();
        if !due_explicit && day.and_time(time) <= today.and_time(now) {
            day += Duration::days(1);
        }
        out.reminder = Some(day.and_time(time));
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn today() -> NaiveDate {
        // sunday 2026-11-01
        NaiveDate::from_ymd_opt(2026, 11, 1).unwrap()
    }

    fn now() -> NaiveTime {
        NaiveTime::from_hms_opt(9, 0, 0).unwrap()
    }

    fn date(d: u32) -> Option<NaiveDate> {
        NaiveDate::from_ymd_opt(2026, 11, d)
    }

    #[test]
    fn english_still_works() {
        let p = parse("buy milk tomorrow !high #home", today(), now());
        assert_eq!(p.title, "buy milk");
        assert_eq!(p.due_date, date(2));
        assert_eq!(p.priority, Some(2));
        assert_eq!(p.project_key.as_deref(), Some("home"));
    }

    #[test]
    fn turkish_still_works() {
        let p = parse("raporu yar\u{131}n saat 18 !acil", today(), now());
        assert_eq!(p.title, "raporu");
        assert_eq!(p.due_date, date(2));
        assert_eq!(
            p.reminder.unwrap().time(),
            NaiveTime::from_hms_opt(18, 0, 0).unwrap()
        );
        assert_eq!(p.priority, Some(1));
    }

    #[test]
    fn turkish_every() {
        let p = parse("spor her pazartesi", today(), now());
        assert_eq!(p.recurrence.as_deref(), Some("weekly:1"));
    }

    #[test]
    fn turkish_interval_week_rule() {
        let p = parse("spor her 2 haftada bir pazartesi", today(), now());
        assert_eq!(p.title, "spor");
        assert_eq!(p.recurrence.as_deref(), Some("weekly:2:1"));
    }

    #[test]
    fn turkish_multiple_weekdays_and_weekdays_range() {
        let p = parse(
            "toplant\u{131} her pazartesi ve \u{e7}ar\u{15f}amba",
            today(),
            now(),
        );
        assert_eq!(p.title, "toplant\u{131}");
        assert_eq!(p.recurrence.as_deref(), Some("weekly:1,3"));
        let p = parse("mesai her pzt-cum", today(), now());
        assert_eq!(p.title, "mesai");
        assert_eq!(p.recurrence.as_deref(), Some("weekly:1,2,3,4,5"));
        let p = parse("mesai hafta i\u{e7}i her g\u{fc}n", today(), now());
        assert_eq!(p.title, "mesai");
        assert_eq!(p.recurrence.as_deref(), Some("weekly:1,2,3,4,5"));
    }

    #[test]
    fn turkish_interval_day_and_month() {
        let p = parse("ila\u{e7} her 2 g\u{fc}nde bir", today(), now());
        assert_eq!(p.title, "ila\u{e7}");
        assert_eq!(p.recurrence.as_deref(), Some("daily:2"));
        let p = parse("fatura her 3 ayda bir", today(), now());
        assert_eq!(p.title, "fatura");
        assert_eq!(p.recurrence.as_deref(), Some("monthly:3:1"));
    }

    #[test]
    fn turkish_month_business_days() {
        let p = parse(
            "temizlik ay\u{131}n 3. i\u{15f} g\u{fc}n\u{fc}",
            today(),
            now(),
        );
        assert_eq!(p.title, "temizlik");
        assert_eq!(p.recurrence.as_deref(), Some("monthly:business:3"));
        let p = parse(
            "rapor her ay\u{131}n son i\u{15f} g\u{fc}n\u{fc}",
            today(),
            now(),
        );
        assert_eq!(p.title, "rapor");
        assert_eq!(p.recurrence.as_deref(), Some("monthly:last-business"));
    }

    #[test]
    fn turkish_repeat_end_conditions() {
        let p = parse(
            "kontrol her 2 haftada bir pazartesi 2026-12-31'e kadar",
            today(),
            now(),
        );
        assert_eq!(p.title, "kontrol");
        assert_eq!(p.recurrence.as_deref(), Some("weekly:2:1;until=2026-12-31"));
        let p = parse("vitamin her g\u{fc}n 5 kez", today(), now());
        assert_eq!(p.title, "vitamin");
        assert_eq!(p.recurrence.as_deref(), Some("daily;count=5"));
        let p = parse("kontrol her g\u{fc}n 5 tekrardan sonra", today(), now());
        assert_eq!(p.title, "kontrol");
        assert_eq!(p.recurrence.as_deref(), Some("daily;count=5"));
    }

    #[test]
    fn english_new_rules() {
        let p = parse("sync every 2 weeks on monday and wednesday", today(), now());
        assert_eq!(p.title, "sync");
        assert_eq!(p.recurrence.as_deref(), Some("weekly:2:1,3"));
        let p = parse(
            "payroll every month on the last business day",
            today(),
            now(),
        );
        assert_eq!(p.title, "payroll");
        assert_eq!(p.recurrence.as_deref(), Some("monthly:last-business"));
        let p = parse("report every month on the 3rd business day", today(), now());
        assert_eq!(p.title, "report");
        assert_eq!(p.recurrence.as_deref(), Some("monthly:business:3"));
        let p = parse("standup weekdays", today(), now());
        assert_eq!(p.title, "standup");
        assert_eq!(p.recurrence.as_deref(), Some("weekly:1,2,3,4,5"));
    }

    #[test]
    fn end_date_stays_task_end_date_without_rule() {
        let p = parse("project ends until 2026-12-31", today(), now());
        assert_eq!(
            p.end_date,
            Some(NaiveDate::from_ymd_opt(2026, 12, 31).unwrap())
        );
        assert_eq!(p.recurrence, None);
        let p = parse("project ends until 2026-12-31 every monday", today(), now());
        assert_eq!(p.end_date, None);
        assert_eq!(p.recurrence.as_deref(), Some("weekly:1;until=2026-12-31"));
    }

    #[test]
    fn german_next_week() {
        let p = parse("review n\u{e4}chste woche", today(), now());
        assert_eq!(p.title, "review");
        assert_eq!(p.due_date, date(8));
    }

    #[test]
    fn german_due_and_time() {
        let p = parse("anruf am montag um 9:00", today(), now());
        assert_eq!(p.title, "anruf");
        assert_eq!(p.due_date, date(2));
        assert_eq!(
            p.reminder.unwrap().time(),
            NaiveTime::from_hms_opt(9, 0, 0).unwrap()
        );
    }

    #[test]
    fn french_date_and_h_time() {
        let p = parse("r\u{e9}union demain \u{e0} 18h30", today(), now());
        assert_eq!(p.title, "r\u{e9}union");
        assert_eq!(p.due_date, date(2));
        assert_eq!(
            p.reminder.unwrap().time(),
            NaiveTime::from_hms_opt(18, 30, 0).unwrap()
        );
    }

    #[test]
    fn french_in_words() {
        let p = parse("appeler dans 3 jours", today(), now());
        assert_eq!(p.due_date, date(4));
    }

    #[test]
    fn spanish_every() {
        let p = parse("gym cada lunes", today(), now());
        assert_eq!(p.recurrence.as_deref(), Some("weekly:1"));
    }

    #[test]
    fn in_three_days_words() {
        let p = parse("call in 3 days", today(), now());
        assert_eq!(p.due_date, date(4));
    }

    #[test]
    fn russian_in_and_weekday() {
        let p = parse(
            "\u{43f}\u{43e}\u{437}\u{432}\u{43e}\u{43d}\u{438}\u{442}\u{44c} \u{447}\u{435}\u{440}\u{435}\u{437} 2 \u{43d}\u{435}\u{434}\u{435}\u{43b}\u{438}",
            today(),
            now(),
        );
        assert_eq!(p.due_date, date(15));
        let p = parse(
            "\u{432} \u{441}\u{440}\u{435}\u{434}\u{443}",
            today(),
            now(),
        );
        assert_eq!(p.due_date, date(4)); // wednesday
    }

    #[test]
    fn japanese_tomorrow() {
        let p = parse("\u{4f1a}\u{8b70} \u{660e}\u{65e5}", today(), now());
        assert_eq!(p.title, "\u{4f1a}\u{8b70}");
        assert_eq!(p.due_date, date(2));
    }

    #[test]
    fn chinese_every_day() {
        let p = parse("\u{8dd1}\u{6b65} \u{6bcf}\u{5929}", today(), now());
        assert_eq!(p.recurrence.as_deref(), Some("daily"));
    }

    #[test]
    fn title_survives() {
        let p = parse("meet at home", today(), now());
        assert_eq!(p.title, "meet at home");
        assert_eq!(p.due_date, None);
        assert_eq!(p.reminder, None);
    }

    #[test]
    fn template_token() {
        let p = parse(
            "Quarterly audit @release-checklist #work !high",
            today(),
            now(),
        );
        assert_eq!(p.title, "Quarterly audit");
        assert_eq!(p.template_name.as_deref(), Some("release-checklist"));
        assert_eq!(p.project_key.as_deref(), Some("work"));
        assert_eq!(p.priority, Some(2));
    }

    #[test]
    fn template_only_line() {
        let p = parse("@weekly-review", today(), now());
        assert_eq!(p.title, "");
        assert_eq!(p.template_name.as_deref(), Some("weekly-review"));
    }
}
