use chrono::{Local, LocalResult, NaiveDate, NaiveDateTime, NaiveTime};

/// Parse the date and time fields of the edit dialog into the format stored in
/// the database. An empty time defaults to 12:00, matching the old behaviour.
pub fn parse_expense_datetime(date: &str, time: &str) -> Option<String> {
    let date = NaiveDate::parse_from_str(date.trim(), "%Y-%m-%d").ok()?;
    let time = if time.trim().is_empty() {
        NaiveTime::from_hms_opt(12, 0, 0)?
    } else {
        NaiveTime::parse_from_str(time.trim(), "%H:%M").ok()?
    };
    Some(
        NaiveDateTime::new(date, time)
            .format("%Y-%m-%d %H:%M")
            .to_string(),
    )
}

/// Whether `value` is a valid `YYYY-MM-DD` date.
pub fn is_valid_date(value: &str) -> bool {
    NaiveDate::parse_from_str(value.trim(), "%Y-%m-%d").is_ok()
}

/// Repair an obviously malformed legacy date, such as `2026-27-10 10:21`
/// which should be `2026-10-27 10:21`.
///
/// Returns `None` when the value is already valid or when it cannot be
/// repaired unambiguously.
pub fn repair_legacy_datetime(value: &str) -> Option<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return None;
    }
    if NaiveDateTime::parse_from_str(trimmed, "%Y-%m-%d %H:%M").is_ok()
        || NaiveDate::parse_from_str(trimmed, "%Y-%m-%d").is_ok()
    {
        return None;
    }

    let (date_part, time_part) = trimmed.split_once(' ').unwrap_or((trimmed, ""));
    let mut parts = date_part.split('-');
    let year: i32 = parts.next()?.parse().ok()?;
    let mut month: u32 = parts.next()?.parse().ok()?;
    let mut day: u32 = parts.next()?.parse().ok()?;
    if parts.next().is_some() {
        return None;
    }

    if month > 12 && day <= 12 {
        std::mem::swap(&mut month, &mut day);
    }

    let date = NaiveDate::from_ymd_opt(year, month, day)?;
    let time = NaiveTime::parse_from_str(time_part, "%H:%M")
        .or_else(|_| NaiveTime::parse_from_str(time_part, "%H:%M:%S"))
        .unwrap_or(NaiveTime::from_hms_opt(0, 0, 0)?);
    Some(
        NaiveDateTime::new(date, time)
            .format("%Y-%m-%d %H:%M")
            .to_string(),
    )
}

/// Convert a local naive date/time to a Unix timestamp without panicking around
/// daylight-saving transitions.
pub fn local_timestamp(date_time: NaiveDateTime) -> i64 {
    match date_time.and_local_timezone(Local) {
        LocalResult::Single(value) => value.timestamp(),
        LocalResult::Ambiguous(earliest, _) => earliest.timestamp(),
        LocalResult::None => date_time.and_utc().timestamp(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_valid_expense_datetime() {
        assert_eq!(
            parse_expense_datetime("2026-11-24", "18:33").as_deref(),
            Some("2026-11-24 18:33")
        );
        assert_eq!(
            parse_expense_datetime("2026-11-24", "").as_deref(),
            Some("2026-11-24 12:00")
        );
    }

    #[test]
    fn rejects_invalid_expense_datetime() {
        assert_eq!(parse_expense_datetime("2026-27-10", "10:21"), None);
        assert_eq!(parse_expense_datetime("2026-11-24", "25:00"), None);
        assert_eq!(parse_expense_datetime("not a date", "10:21"), None);
    }

    #[test]
    fn repairs_swapped_month_and_day() {
        assert_eq!(
            repair_legacy_datetime("2026-27-10 10:21").as_deref(),
            Some("2026-10-27 10:21")
        );
        assert_eq!(
            repair_legacy_datetime("2026-13-05 08:00").as_deref(),
            Some("2026-05-13 08:00")
        );
    }

    #[test]
    fn leaves_valid_dates_alone() {
        assert_eq!(repair_legacy_datetime("2026-11-24 10:21"), None);
        assert_eq!(repair_legacy_datetime("2026-11-24"), None);
        assert_eq!(repair_legacy_datetime("2026-27-40 10:21"), None);
        assert_eq!(repair_legacy_datetime(""), None);
    }

    #[test]
    fn validates_dates() {
        assert!(is_valid_date("2026-02-28"));
        assert!(!is_valid_date("2026-02-30"));
        assert!(!is_valid_date("2026-27-10"));
    }

    #[test]
    fn local_timestamp_handles_dst_gaps() {
        // 02:30 on the spring-forward day does not exist in some timezones;
        // the conversion must not panic there.
        let date_time = NaiveDate::from_ymd_opt(2026, 3, 29)
            .unwrap()
            .and_hms_opt(2, 30, 0)
            .unwrap();
        let _ = local_timestamp(date_time);
    }
}
