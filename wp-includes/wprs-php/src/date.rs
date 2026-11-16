//! PHP date() formatting. Only the MySQL `Y-m-d H:i:s` shape is ported so far.

/// gmdate('Y-m-d H:i:s', $timestamp) for any i64 timestamp PHP accepts.
pub fn gmdate_mysql(timestamp: i64) -> String {
    let days = timestamp.div_euclid(86_400);
    let seconds = timestamp.rem_euclid(86_400);
    // Howard Hinnant's civil_from_days.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02} {:02}:{:02}:{:02}",
        seconds / 3600,
        seconds % 3600 / 60,
        seconds % 60
    )
}

#[cfg(test)]
mod tests {
    #[test]
    fn formats() {
        assert_eq!(super::gmdate_mysql(0), "1970-01-01 00:00:00");
        assert_eq!(super::gmdate_mysql(1_794_811_993), "2026-11-16 06:53:13");
        assert_eq!(super::gmdate_mysql(951_782_400), "2000-02-29 00:00:00");
        assert_eq!(super::gmdate_mysql(-1), "1969-12-31 23:59:59");
    }
}
