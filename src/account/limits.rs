use jiff::Timestamp;
use jiff::Zoned;
use jiff::civil::{Date, Time};
use jiff::tz::TimeZone;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LimitWindow {
    pub used_percent: u8,
    pub resets_ms: Option<i64>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct UsageLimits {
    pub five_hour: Option<LimitWindow>,
    pub seven_day: Option<LimitWindow>,
}

impl UsageLimits {
    pub fn drop_finished(self, now_ms: i64) -> UsageLimits {
        let is_running =
            |window: &LimitWindow| window.resets_ms.is_none_or(|resets_ms| resets_ms > now_ms);
        UsageLimits {
            five_hour: self.five_hour.filter(is_running),
            seven_day: self.seven_day.filter(is_running),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.five_hour.is_none() && self.seven_day.is_none()
    }
}

fn parse_clock(text: &str) -> Option<Time> {
    let (digits, half) = text.split_at_checked(text.len().checked_sub(2)?)?;
    let full = match digits.contains(':') {
        true => format!("{digits}{half}"),
        false => format!("{digits}:00{half}"),
    };
    Time::strptime("%I:%M%p", full).ok()
}

fn parse_day(text: &str, today: Date) -> Option<Date> {
    if let Ok(day) = Date::strptime("%b %d, %Y", text) {
        return Some(day);
    }
    let day = Date::strptime("%b %d %Y", format!("{text} {}", today.year())).ok()?;
    let is_next_year = day < today.yesterday().ok()?;
    match is_next_year {
        true => Date::strptime("%b %d %Y", format!("{text} {}", today.year() + 1)).ok(),
        false => Some(day),
    }
}

fn parse_reset(text: &str, now: &Zoned) -> Option<i64> {
    let (moment, zone_name) = match text.split_once(" (") {
        Some((moment, zone)) => (moment, zone.trim_end_matches(')')),
        None => (text, ""),
    };
    let zone = TimeZone::get(zone_name).unwrap_or_else(|_| now.time_zone().clone());
    let today = now.with_time_zone(zone.clone()).date();
    let (day_text, clock_text) = moment
        .trim()
        .rsplit_once(' ')
        .unwrap_or(("", moment.trim()));
    let clock = parse_clock(clock_text)?;
    let day_text = day_text.trim_end_matches(" at").trim_end_matches(',');
    let day = match day_text.is_empty() {
        true => today,
        false => parse_day(day_text, today)?,
    };
    let resets = day.to_datetime(clock).to_zoned(zone).ok()?;
    let is_tomorrow = day_text.is_empty() && resets.timestamp() < now.timestamp();
    let resets = match is_tomorrow {
        true => resets.tomorrow().ok()?,
        false => resets,
    };
    Some(resets.timestamp().as_millisecond())
}

fn parse_window(text: &str, label: &str, now: &Zoned) -> Option<LimitWindow> {
    let line = text
        .lines()
        .find_map(|line| line.trim().strip_prefix(label))?;
    let (percent, rest) = line.split_once('%')?;
    let used_percent = percent.trim().parse::<u8>().ok()?.min(100);
    let resets_ms = rest
        .split_once("resets ")
        .and_then(|(_, resets)| parse_reset(resets, now));
    Some(LimitWindow {
        used_percent,
        resets_ms,
    })
}

pub fn parse_usage_text(text: &str, now: &Zoned) -> UsageLimits {
    UsageLimits {
        five_hour: parse_window(text, "Current session:", now),
        seven_day: parse_window(text, "Current week (all models):", now),
    }
}

pub fn describe_reset(resets_ms: i64, now: &Zoned) -> Option<String> {
    let resets = Timestamp::from_millisecond(resets_ms)
        .ok()?
        .to_zoned(now.time_zone().clone());
    let clock = resets.strftime("%-I:%M%P").to_string();
    match resets.date() == now.date() {
        true => Some(clock),
        false => Some(format!("{} {clock}", resets.strftime("%a"))),
    }
}
