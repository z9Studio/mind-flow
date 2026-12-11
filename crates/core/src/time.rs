use jiff::Timestamp;
use jiff::civil::Date;
use jiff::tz::TimeZone;

/// Parses `YYYY-MM-DD` into whole days since 1970-01-01 (the unit topics are scheduled in).
#[must_use]
pub fn parse_day(text: &str) -> Option<i32> {
    let date: Date = text.trim().parse().ok()?;
    let secs = date
        .to_zoned_datetime(TimeZone::UTC)
        .ok()?
        .timestamp()
        .as_second();
    i32::try_from(secs.div_euclid(86_400)).ok()
}

/// Formats days since 1970-01-01 as `YYYY-MM-DD`; `-` when out of range.
#[must_use]
pub fn format_day(day: i32) -> String {
    Timestamp::from_second(i64::from(day) * 86_400).map_or_else(
        |_| "-".to_owned(),
        |ts| ts.to_zoned_datetime(TimeZone::UTC).date().to_string(),
    )
}

/// Today in local time, as days since 1970-01-01.
#[must_use]
pub fn today() -> i32 {
    let local = Timestamp::now()
        .to_zoned_datetime(TimeZone::system())
        .date();
    parse_day(&local.to_string()).unwrap_or(0)
}

/// Formats a Unix epoch timestamp (seconds) in local time (`YYYY-MM-DD HH:MM`).
#[must_use]
pub fn format_unix_timestamp(epoch_secs: i64) -> String {
    let Ok(ts) = Timestamp::from_second(epoch_secs) else {
        return "-".to_owned();
    };
    let zoned = ts.to_zoned_datetime(TimeZone::system());
    zoned.strftime("%Y-%m-%d %H:%M").to_string()
}

/// Formats a Unix epoch timestamp (seconds) in UTC (`YYYY-MM-DD HH:MM UTC`).
#[must_use]
pub fn format_utc_timestamp(epoch_secs: i64) -> String {
    let Ok(ts) = Timestamp::from_second(epoch_secs) else {
        return "-".to_owned();
    };
    let zoned = ts.to_zoned_datetime(TimeZone::UTC);
    zoned.strftime("%Y-%m-%d %H:%M UTC").to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_day_round_trip_and_rejects_garbage() {
        assert_eq!(parse_day("1970-01-01"), Some(0));
        assert_eq!(parse_day(" 2024-03-01 "), Some(19_783));
        assert_eq!(format_day(19_783), "2024-03-01");
        assert_eq!(parse_day("1969-12-31"), Some(-1));
        assert_eq!(parse_day("2024-02-30"), None);
        assert_eq!(parse_day("soon"), None);
    }

    #[test]
    fn test_format_utc_timestamp() {
        assert_eq!(format_utc_timestamp(0), "1970-01-01 00:00 UTC");
        assert_eq!(format_utc_timestamp(1_700_000_000), "2023-11-14 22:13 UTC");
    }

    #[test]
    fn test_format_unix_timestamp_out_of_range() {
        assert_eq!(format_unix_timestamp(i64::MAX), "-");
    }
}
