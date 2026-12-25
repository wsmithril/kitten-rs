use chrono::{DateTime, Datelike, Local, TimeZone, Utc};
use kitten_core::eldermass::EldermassDate;
use std::io;

pub fn at(now_ms: u64) -> io::Result<EldermassDate> {
    in_timezone(now_ms, &Local)
}
fn in_timezone(now_ms: u64, timezone: &impl TimeZone) -> io::Result<EldermassDate> {
    let millis = i64::try_from(now_ms).map_err(io::Error::other)?;
    let utc = DateTime::<Utc>::from_timestamp_millis(millis)
        .ok_or_else(|| io::Error::other("Clock is outside the supported calendar range."))?;
    let local = utc.with_timezone(timezone);
    EldermassDate::new(local.month() as u8, local.day() as u8)
        .ok_or_else(|| io::Error::other("The local calendar returned an invalid date."))
}
#[cfg(test)]
mod tests {
    use super::*;
    use chrono::FixedOffset;
    #[test]
    fn local_dates_follow_offsets_across_holiday_and_year_boundaries() {
        let instant = Utc
            .with_ymd_and_hms(2026, 12, 15, 0, 30, 0)
            .single()
            .unwrap()
            .timestamp_millis() as u64;
        let west = FixedOffset::west_opt(8 * 3600).unwrap();
        let east = FixedOffset::east_opt(8 * 3600).unwrap();
        assert_eq!(
            in_timezone(instant, &west).unwrap(),
            EldermassDate::new(12, 14).unwrap()
        );
        assert_eq!(
            in_timezone(instant, &east).unwrap(),
            EldermassDate::new(12, 15).unwrap()
        );
        let instant = Utc
            .with_ymd_and_hms(2026, 12, 31, 23, 30, 0)
            .single()
            .unwrap()
            .timestamp_millis() as u64;
        assert_eq!(
            in_timezone(instant, &east).unwrap(),
            EldermassDate::new(1, 1).unwrap()
        );
        assert!(in_timezone(u64::MAX, &east).is_err());
    }
}
