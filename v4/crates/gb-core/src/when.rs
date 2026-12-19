//! Times typed in plain words for reminders and events: "in 2 hours", "tomorrow 8pm", "friday", "next monday at
//! 10am", "dec 25 6pm", "12/25", "noon", plus everything the short forms take ("2h", "2026-12-31 18:30"). Clock times
//! are in the member's own time zone (`/me` → Time zone), else the server's offset setting.

use jiff::tz::TimeZone;
use jiff::{Timestamp, Zoned};

const HOW: &str = "Try something like `in 2 hours`, `tomorrow 8pm`, `friday at 6pm`, `dec 25 9am` or `30m`.";
const WEEKDAYS: &[&str] = &["monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday"];
const MONTHS: &[&str] = &[
    "january",
    "february",
    "march",
    "april",
    "may",
    "june",
    "july",
    "august",
    "september",
    "october",
    "november",
    "december",
];

/// A delay in words: "in 2 hours", "1 hour 30 minutes", "an hour", "half an hour", "3 days", "a week".
pub fn words_duration(text: &str) -> Option<i64> {
    let t = text.trim().to_lowercase();
    let t = t.strip_prefix("in ").unwrap_or(&t).replace(" and ", " ").replace(',', " ");
    if t == "half an hour" || t == "half hour" {
        return Some(30 * 60_000);
    }
    let words: Vec<&str> = t.split_whitespace().collect();
    if words.is_empty() {
        return None;
    }
    let (mut total, mut i) = (0i64, 0);
    while i < words.len() {
        let n: f64 = match words[i] {
            "a" | "an" | "one" => 1.0,
            "two" => 2.0,
            "three" => 3.0,
            "few" => 3.0,
            w => w.parse().ok()?,
        };
        let unit = words.get(i + 1)?.trim_end_matches('s');
        let ms = match unit {
            "sec" | "second" => 1000.0,
            "min" | "minute" => 60_000.0,
            "hr" | "hour" => 3_600_000.0,
            "day" => 86_400_000.0,
            "week" | "wk" => 604_800_000.0,
            "month" => 30.0 * 86_400_000.0,
            _ => return None,
        };
        total += (n * ms) as i64;
        i += 2;
    }
    (total > 0).then_some(total)
}

fn clock(text: &str) -> Option<(i8, i8)> {
    match text {
        "noon" | "midday" => Some((12, 0)),
        "midnight" => Some((0, 0)),
        "tonight" => Some((20, 0)),
        "morning" => Some((9, 0)),
        "afternoon" => Some((15, 0)),
        "evening" => Some((19, 0)),
        t => crate::timezones::parse_clock(t),
    }
}
fn ordinal(s: &str) -> Option<i8> {
    let d = s.trim_end_matches(|c: char| c.is_ascii_alphabetic());
    d.parse::<i8>().ok().filter(|d| (1..=31).contains(d))
}

/// A moment from plain words, in `zone`. Nothing parsed: an error saying what works.
pub fn parse(text: &str, zone: &TimeZone, now_ms: i64) -> Result<i64, &'static str> {
    let raw = text.trim();
    if let Some(ms) = crate::time::parse_duration(raw).or_else(|| words_duration(raw)) {
        return Ok(now_ms + ms);
    }
    let low = raw.to_lowercase().replace(',', " ");
    let now: Zoned = Timestamp::from_millisecond(now_ms).map_err(|_| HOW)?.to_zoned(zone.clone());
    // the time of day: after "at", or the last word(s) when they read as a clock
    let mut words: Vec<String> =
        low.split_whitespace().filter(|w| *w != "on" && *w != "the").map(str::to_string).collect();
    // "8 pm" -> "8pm"
    let mut i = 0;
    while i + 1 < words.len() {
        if matches!(words[i + 1].as_str(), "pm" | "am") {
            let w = format!("{}{}", words[i], words[i + 1]);
            words[i] = w;
            words.remove(i + 1);
        }
        i += 1;
    }
    let mut time: Option<(i8, i8)> = None;
    if let Some(p) = words.iter().position(|w| w == "at") {
        time = Some(clock(words.get(p + 1).ok_or(HOW)?).ok_or(HOW)?);
        words.truncate(p);
    } else if let Some(t) = words.last().and_then(|w| clock(w)) {
        // a bare number is a day ("dec 25"), not a clock, unless it is alone
        let last = words.last().cloned().unwrap_or_default();
        if words.len() == 1 || !last.chars().all(|c| c.is_ascii_digit()) {
            time = Some(t);
            words.pop();
        }
    }
    if words.first().is_some_and(|w| w == "tonight") {
        time = time.or(Some((20, 0)));
    }
    let date = now.date();
    let day = match words.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        [] => None,
        ["today"] | ["tonight"] => Some(date),
        ["tomorrow"] | ["tmrw"] | ["tmr"] => date.tomorrow().ok(),
        ["next", "week"] => date.checked_add(jiff::Span::new().days(7)).ok(),
        [w] | ["next", w] | ["this", w] if WEEKDAYS.iter().any(|d| d.starts_with(*w) && w.len() >= 3) => {
            let want = WEEKDAYS.iter().position(|d| d.starts_with(*w)).unwrap_or(0) as i64;
            let today = date.weekday().to_monday_zero_offset() as i64;
            let mut ahead = (want - today).rem_euclid(7);
            if ahead == 0 {
                ahead = 7;
            }
            date.checked_add(jiff::Span::new().days(ahead)).ok()
        }
        [m, d] | [d, m] if MONTHS.iter().any(|x| x.starts_with(*m) && m.len() >= 3) && ordinal(d).is_some() => {
            let month = MONTHS.iter().position(|x| x.starts_with(*m)).unwrap_or(0) as i8 + 1;
            let dd = ordinal(d).ok_or(HOW)?;
            let mut out = jiff::civil::date(date.year(), month, dd);
            if out < date {
                out = jiff::civil::date(date.year() + 1, month, dd);
            }
            Some(out)
        }
        [md] if md.contains('/') => {
            // US style 12/25 (or 12/25/2027)
            let p: Vec<i16> = md.split('/').filter_map(|x| x.parse().ok()).collect();
            let (month, dd, year) = match p.as_slice() {
                [m, d] => (*m, *d, date.year()),
                [m, d, y] => (*m, *d, if *y < 100 { 2000 + *y } else { *y }),
                _ => return Err(HOW),
            };
            if !(1..=12).contains(&month) || !(1..=31).contains(&dd) {
                return Err(HOW);
            }
            let mut out = jiff::civil::Date::new(year, month as i8, dd as i8).map_err(|_| HOW)?;
            if p.len() == 2 && out < date {
                out = jiff::civil::Date::new(year + 1, month as i8, dd as i8).map_err(|_| HOW)?;
            }
            Some(out)
        }
        _ => return Err(HOW),
    };
    let (h, m) = time.unwrap_or((9, 0));
    let at = match day {
        Some(d) => d.at(h, m, 0, 0).to_zoned(zone.clone()).map_err(|_| HOW)?.timestamp().as_millisecond(),
        None => crate::timezones::next_at(zone, h, m, now_ms).ok_or(HOW)?,
    };
    if at <= now_ms {
        return Err("That time has already passed. Pick a time in the future.");
    }
    Ok(at)
}

/// The zone a member's times are in: theirs, or a fixed one from the server's offset setting.
pub fn zone_for(db: &crate::Db, settings: &crate::Settings, guild: &str, user: &str, offset_hours: i64) -> TimeZone {
    crate::timezones::TimeZones { db, settings, guild }
        .zone_for(user)
        .unwrap_or_else(|| TimeZone::fixed(jiff::tz::offset(offset_hours.clamp(-12, 14) as i8)))
}

#[cfg(test)]
mod tests {
    use super::*;
    // Friday 2026-12-18 15:00 UTC
    const NOW: i64 = 1_797_606_000_000;
    fn at(text: &str) -> Result<i64, &'static str> {
        parse(text, &TimeZone::UTC, NOW)
    }
    fn utc(y: i16, mo: i8, d: i8, h: i8, mi: i8) -> i64 {
        jiff::civil::date(y, mo, d).at(h, mi, 0, 0).to_zoned(TimeZone::UTC).unwrap().timestamp().as_millisecond()
    }
    #[test]
    fn plain_words() {
        assert_eq!(
            Timestamp::from_millisecond(NOW).unwrap().to_zoned(TimeZone::UTC).date().weekday(),
            jiff::civil::Weekday::Friday
        );
        assert_eq!(at("in 2 hours"), Ok(NOW + 2 * 3_600_000));
        assert_eq!(at("1 hour 30 minutes"), Ok(NOW + 90 * 60_000));
        assert_eq!(at("in an hour"), Ok(NOW + 3_600_000));
        assert_eq!(at("half an hour"), Ok(NOW + 30 * 60_000));
        assert_eq!(at("30m"), Ok(NOW + 30 * 60_000));
        assert_eq!(at("tomorrow 8pm"), Ok(utc(2026, 12, 19, 20, 0)));
        assert_eq!(at("tomorrow at 9:30 am"), Ok(utc(2026, 12, 19, 9, 30)));
        assert_eq!(at("tomorrow"), Ok(utc(2026, 12, 19, 9, 0)));
        assert_eq!(at("tonight"), Ok(utc(2026, 12, 18, 20, 0)));
        assert_eq!(at("8pm"), Ok(utc(2026, 12, 18, 20, 0)));
        assert_eq!(at("noon"), Ok(utc(2026, 12, 19, 12, 0)), "noon has passed today, so tomorrow");
        assert_eq!(at("monday"), Ok(utc(2026, 12, 21, 9, 0)));
        assert_eq!(at("friday 6pm"), Ok(utc(2026, 12, 25, 18, 0)), "today is Friday, so next week's");
        assert_eq!(at("next tuesday at 10am"), Ok(utc(2026, 12, 22, 10, 0)));
        assert_eq!(at("dec 25 9am"), Ok(utc(2026, 12, 25, 9, 0)));
        assert_eq!(at("january 3rd"), Ok(utc(2027, 1, 3, 9, 0)));
        assert_eq!(at("12/31 11:59pm"), Ok(utc(2026, 12, 31, 23, 59)));
        assert!(at("whenever").is_err());
        assert!(at("today 9am").is_err(), "already passed");
    }
}
