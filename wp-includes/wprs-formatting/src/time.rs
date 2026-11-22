//! formatting.php::human_time_diff, iso8601_timezone_to_offset, iso8601_to_datetime.
use chrono::{
    DateTime, FixedOffset, LocalResult, NaiveDate, NaiveDateTime, NaiveTime, TimeZone, Utc,
};
use chrono_tz::Tz;
use wprs_hooks::{HookContext, apply_filters};
use wprs_php::Value;

pub const MINUTE_IN_SECONDS: i64 = 60;
pub const HOUR_IN_SECONDS: i64 = 60 * MINUTE_IN_SECONDS;
pub const DAY_IN_SECONDS: i64 = 24 * HOUR_IN_SECONDS;
pub const WEEK_IN_SECONDS: i64 = 7 * DAY_IN_SECONDS;
pub const MONTH_IN_SECONDS: i64 = 30 * DAY_IN_SECONDS;
pub const YEAR_IN_SECONDS: i64 = 365 * DAY_IN_SECONDS;

/// Site time zone (matching `wp_timezone()`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SiteZone {
    Named(Tz),
    Fixed(i32),
}

impl SiteZone {
    /// Parse a site timezone from `timezone_string` (if non-empty) or `gmt_offset`.
    pub fn from_wp_options(timezone_string: &str, gmt_offset: f64) -> Option<Self> {
        if !timezone_string.is_empty() {
            if let Ok(tz) = timezone_string.parse::<Tz>() {
                return Some(Self::Named(tz));
            }
            if let Some(offset) = parse_fixed_offset(timezone_string.as_bytes()) {
                return Some(Self::Fixed(offset));
            }
            return None;
        }
        if !gmt_offset.is_finite() || gmt_offset.abs() > 99.0 {
            return None;
        }
        let hours = gmt_offset.trunc() as i32;
        let minutes = ((gmt_offset - f64::from(hours)) * 60.0).abs().trunc() as i32;
        let sign = if gmt_offset < 0.0 { -1 } else { 1 };
        Some(Self::Fixed(sign * (hours.abs() * 3600 + minutes * 60)))
    }

    fn local_to_utc(&self, naive: NaiveDateTime) -> Option<DateTime<Utc>> {
        match *self {
            Self::Fixed(secs) => {
                let offset = FixedOffset::east_opt(secs)?;
                Some(
                    offset
                        .from_local_datetime(&naive)
                        .single()?
                        .with_timezone(&Utc),
                )
            }
            Self::Named(tz) => match tz.from_local_datetime(&naive) {
                LocalResult::Single(dt) => Some(dt.with_timezone(&Utc)),
                LocalResult::Ambiguous(earliest, _) => Some(earliest.with_timezone(&Utc)),
                LocalResult::None => {
                    // Spring-forward gap: PHP DateTime advances by the DST gap (typically 1h).
                    // Probe the offset just before the gap to match PHP's timelib behaviour.
                    let before = naive - chrono::Duration::hours(2);
                    let offset = match tz.from_local_datetime(&before) {
                        LocalResult::Single(dt) => *dt.offset(),
                        LocalResult::Ambiguous(earliest, _) => *earliest.offset(),
                        LocalResult::None => return None,
                    };
                    use chrono::Offset;
                    let fixed = offset.fix();
                    Some(
                        fixed
                            .from_local_datetime(&naive)
                            .single()?
                            .with_timezone(&Utc),
                    )
                }
            },
        }
    }

    fn format_utc(&self, utc: DateTime<Utc>) -> Option<String> {
        match *self {
            Self::Fixed(secs) => {
                let offset = FixedOffset::east_opt(secs)?;
                Some(
                    utc.with_timezone(&offset)
                        .format("%Y-%m-%d %H:%M:%S")
                        .to_string(),
                )
            }
            Self::Named(tz) => Some(
                utc.with_timezone(&tz)
                    .format("%Y-%m-%d %H:%M:%S")
                    .to_string(),
            ),
        }
    }
}

/// wp-includes/formatting.php::human_time_diff.
/// When `to == 0` (PHP `empty($to)`), `now()` supplies the current Unix timestamp.
pub fn human_time_diff<C: HookContext>(
    ctx: &mut C,
    from: i64,
    to: i64,
    now: impl FnOnce() -> i64,
) -> Value {
    let to = if to == 0 { now() } else { to };
    let diff = to.wrapping_sub(from).abs();
    let since = if diff < MINUTE_IN_SECONDS {
        let secs = diff.max(1);
        plural(secs, "second", "seconds")
    } else if diff < HOUR_IN_SECONDS {
        let mins = ((diff as f64) / (MINUTE_IN_SECONDS as f64)).round() as i64;
        plural(mins.max(1), "minute", "minutes")
    } else if diff < DAY_IN_SECONDS {
        let hours = ((diff as f64) / (HOUR_IN_SECONDS as f64)).round() as i64;
        plural(hours.max(1), "hour", "hours")
    } else if diff < WEEK_IN_SECONDS {
        let days = ((diff as f64) / (DAY_IN_SECONDS as f64)).round() as i64;
        plural(days.max(1), "day", "days")
    } else if diff < MONTH_IN_SECONDS {
        let weeks = ((diff as f64) / (WEEK_IN_SECONDS as f64)).round() as i64;
        plural(weeks.max(1), "week", "weeks")
    } else if diff < YEAR_IN_SECONDS {
        let months = ((diff as f64) / (MONTH_IN_SECONDS as f64)).round() as i64;
        plural(months.max(1), "month", "months")
    } else {
        let years = ((diff as f64) / (YEAR_IN_SECONDS as f64)).round() as i64;
        plural(years.max(1), "year", "years")
    };
    apply_filters(
        ctx,
        "human_time_diff",
        Value::String(since.into_bytes()),
        &[Value::Int(diff), Value::Int(from), Value::Int(to)],
    )
}

fn plural(n: i64, singular: &str, plural: &str) -> String {
    if n == 1 {
        format!("{n} {singular}")
    } else {
        format!("{n} {plural}")
    }
}

/// wp-includes/formatting.php::iso8601_timezone_to_offset.
/// Preserves PHP's int-vs-float return type (`$minutes = (int) substr($tz, 3, 4) / 60`).
pub fn iso8601_timezone_to_offset(timezone: &[u8]) -> Value {
    if timezone == b"Z" {
        return Value::Int(0);
    }
    let sign: i64 = if timezone.starts_with(b"+") { 1 } else { -1 };
    let hours_slice = if timezone.len() > 1 {
        &timezone[1..timezone.len().min(3)]
    } else {
        b""
    };
    let minutes_slice = if timezone.len() > 3 {
        &timezone[3..timezone.len().min(7)]
    } else {
        b""
    };
    let hours = Value::String(hours_slice.to_vec()).to_int();
    let minutes_raw = Value::String(minutes_slice.to_vec()).to_int();
    if minutes_raw % 60 == 0 {
        let offset = sign * HOUR_IN_SECONDS * (hours + minutes_raw / 60);
        Value::Int(offset)
    } else {
        let minutes = (minutes_raw as f64) / 60.0;
        let offset = (sign * HOUR_IN_SECONDS) as f64 * (hours as f64 + minutes);
        Value::Float(offset)
    }
}

/// wp-includes/formatting.php::iso8601_to_datetime.
/// Parses ISO 8601 date/time strings and formats as `Y-m-d H:i:s` in UTC (`gmt`)
/// or `wp_timezone` (`user`). Returns `Value::Bool(false)` on invalid date or unknown
/// `$timezone` argument.
pub fn iso8601_to_datetime(date_string: &[u8], timezone: &[u8], wp_timezone: SiteZone) -> Value {
    let tz_lower = timezone.to_ascii_lowercase();
    let Some(utc) = parse_iso8601_to_utc(date_string, wp_timezone) else {
        return Value::Bool(false);
    };
    if tz_lower == b"gmt" {
        Value::String(utc.format("%Y-%m-%d %H:%M:%S").to_string().into_bytes())
    } else if tz_lower == b"user" {
        match wp_timezone.format_utc(utc) {
            Some(s) => Value::String(s.into_bytes()),
            None => Value::Bool(false),
        }
    } else {
        Value::Bool(false)
    }
}

fn parse_digits(bytes: &[u8]) -> Option<u32> {
    if bytes.is_empty() || !bytes.iter().all(u8::is_ascii_digit) {
        return None;
    }
    std::str::from_utf8(bytes).ok()?.parse().ok()
}

fn parse_fixed_offset(bytes: &[u8]) -> Option<i32> {
    if bytes.is_empty() {
        return None;
    }
    let sign = match bytes[0] {
        b'+' => 1,
        b'-' => -1,
        _ => return None,
    };
    let rest = &bytes[1..];
    let (h, m) = if rest.len() == 5 && rest[2] == b':' {
        (parse_digits(&rest[0..2])?, parse_digits(&rest[3..5])?)
    } else if rest.len() == 4 {
        (parse_digits(&rest[0..2])?, parse_digits(&rest[2..4])?)
    } else if rest.len() == 2 {
        (parse_digits(&rest[0..2])?, 0)
    } else {
        return None;
    };
    if h > 99 || m >= 60 {
        return None;
    }
    let secs = sign * ((h as i32) * 3600 + (m as i32) * 60);
    // chrono FixedOffset requires |secs| < 86400; PHP allows up to ±99:59 but standard ISO8601 is < 24h.
    if secs.abs() >= 86400 {
        return None;
    }
    Some(secs)
}

fn parse_iso8601_to_utc(input: &[u8], default_tz: SiteZone) -> Option<DateTime<Utc>> {
    // Trim leading/trailing ASCII whitespace (matching PHP date_create).
    let s = input
        .iter()
        .position(|b| !b.is_ascii_whitespace())
        .map(|start| {
            let end = input
                .iter()
                .rposition(|b| !b.is_ascii_whitespace())
                .map_or(start, |e| e + 1);
            &input[start..end]
        })
        .unwrap_or(b"");
    if s.len() < 8 {
        return None;
    }
    // Parse date: YYYY-MM-DD or YYYYMMDD.
    let year = parse_digits(&s[0..4])? as i32;
    let (month, day, mut pos) = if s.get(4) == Some(&b'-') {
        if s.len() < 10 || s[7] != b'-' {
            return None;
        }
        (parse_digits(&s[5..7])?, parse_digits(&s[8..10])?, 10)
    } else {
        (parse_digits(&s[4..6])?, parse_digits(&s[6..8])?, 8)
    };
    // PHP date_create() accepts day 1..=31 for any valid month 1..=12 and normalises
    // overflow days into the next month (e.g. 2024-02-30 -> 2024-03-01).
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    let date = NaiveDate::from_ymd_opt(year, month, 1)?
        .checked_add_days(chrono::Days::new(u64::from(day - 1)))?;

    // Optional time part separated by T, t, or space.
    let (time, rest) = if pos == s.len() {
        (NaiveTime::from_hms_opt(0, 0, 0)?, &s[pos..])
    } else {
        let sep = s[pos];
        if !matches!(sep, b'T' | b't' | b' ') {
            return None;
        }
        pos += 1;
        while pos < s.len() && s[pos] == b' ' {
            pos += 1;
        }
        if pos + 2 > s.len() {
            return None;
        }
        let hour = parse_digits(&s[pos..pos + 2])?;
        pos += 2;
        let has_colon = s.get(pos) == Some(&b':');
        if has_colon {
            pos += 1;
        }
        if pos + 2 > s.len() {
            return None;
        }
        let minute = parse_digits(&s[pos..pos + 2])?;
        pos += 2;
        let second = if has_colon {
            if s.get(pos) == Some(&b':') {
                pos += 1;
                if pos + 2 > s.len() {
                    return None;
                }
                let sec = parse_digits(&s[pos..pos + 2])?;
                pos += 2;
                sec
            } else {
                0
            }
        } else if pos + 2 <= s.len() && s[pos].is_ascii_digit() && s[pos + 1].is_ascii_digit() {
            let sec = parse_digits(&s[pos..pos + 2])?;
            pos += 2;
            sec
        } else {
            0
        };
        // Optional fractional seconds (.123456).
        if s.get(pos) == Some(&b'.') {
            pos += 1;
            let frac_start = pos;
            while pos < s.len() && s[pos].is_ascii_digit() {
                pos += 1;
            }
            if pos == frac_start {
                return None;
            }
        }
        (NaiveTime::from_hms_opt(hour, minute, second)?, &s[pos..])
    };

    let naive = NaiveDateTime::new(date, time);
    let tz_part = rest
        .iter()
        .position(|b| *b != b' ')
        .map_or(b"".as_slice(), |i| &rest[i..]);
    if tz_part.is_empty() {
        return default_tz.local_to_utc(naive);
    }
    if tz_part.eq_ignore_ascii_case(b"Z")
        || tz_part.eq_ignore_ascii_case(b"UTC")
        || tz_part.eq_ignore_ascii_case(b"GMT")
    {
        return Some(Utc.from_utc_datetime(&naive));
    }
    if let Some(secs) = parse_fixed_offset(tz_part) {
        let offset = FixedOffset::east_opt(secs)?;
        return Some(
            offset
                .from_local_datetime(&naive)
                .single()?
                .with_timezone(&Utc),
        );
    }
    if let Ok(name) = std::str::from_utf8(tz_part)
        && let Ok(tz) = name.parse::<Tz>()
    {
        return SiteZone::Named(tz).local_to_utc(naive);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timezone_offsets() {
        assert_eq!(iso8601_timezone_to_offset(b"Z"), Value::Int(0));
        assert_eq!(iso8601_timezone_to_offset(b"+0200"), Value::Int(7200));
        assert_eq!(iso8601_timezone_to_offset(b"-0500"), Value::Int(-18000));
        assert_eq!(iso8601_timezone_to_offset(b"+0530"), Value::Float(19800.0));
        assert_eq!(iso8601_timezone_to_offset(b"-0330"), Value::Float(-12600.0));
    }

    #[test]
    fn iso8601_conversion() {
        let ny = SiteZone::Named(chrono_tz::America::New_York);
        assert_eq!(
            iso8601_to_datetime(b"20240115T12:30:45Z", b"user", ny),
            Value::String(b"2024-01-15 07:30:45".to_vec())
        );
        assert_eq!(
            iso8601_to_datetime(b"20240115T12:30:45-0500", b"gmt", ny),
            Value::String(b"2024-01-15 17:30:45".to_vec())
        );
        assert_eq!(
            iso8601_to_datetime(b"2024-07-15T12:00:00", b"gmt", ny),
            Value::String(b"2024-07-15 16:00:00".to_vec())
        );
        assert_eq!(
            iso8601_to_datetime(b"not-a-date", b"user", ny),
            Value::Bool(false)
        );
        assert_eq!(
            iso8601_to_datetime(b"2024-01-15T12:00:00Z", b"invalid", ny),
            Value::Bool(false)
        );
    }
}
