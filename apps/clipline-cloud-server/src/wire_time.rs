//! Converts between the server's chrono timestamps and the API types'
//! `jiff::Timestamp`. The database layer (sqlx) keeps chrono, so only values
//! crossing the API boundary are converted, exactly to the nanosecond.

use chrono::{DateTime, Utc};
use jiff::Timestamp;

const NANOS_PER_SECOND: i128 = 1_000_000_000;

/// A stored time as an API timestamp. A value beyond jiff's ±9999-year range
/// saturates at the nearest bound instead of failing the whole response.
pub(crate) fn to_wire(value: DateTime<Utc>) -> Timestamp {
    let nanos = i128::from(value.timestamp()) * NANOS_PER_SECOND
        + i128::from(value.timestamp_subsec_nanos());
    Timestamp::from_nanosecond(nanos).unwrap_or(if nanos < 0 {
        Timestamp::MIN
    } else {
        Timestamp::MAX
    })
}

pub(crate) fn to_wire_opt(value: Option<DateTime<Utc>>) -> Option<Timestamp> {
    value.map(to_wire)
}

/// An API timestamp as a stored time. jiff's range lies inside chrono's.
pub(crate) fn from_wire(value: Timestamp) -> DateTime<Utc> {
    let nanos = value.as_nanosecond();
    let seconds =
        i64::try_from(nanos.div_euclid(NANOS_PER_SECOND)).expect("jiff seconds fit in i64");
    let subsec =
        u32::try_from(nanos.rem_euclid(NANOS_PER_SECOND)).expect("sub-second nanos fit in u32");
    DateTime::from_timestamp(seconds, subsec).expect("jiff's range fits inside chrono's")
}

pub(crate) fn from_wire_opt(value: Option<Timestamp>) -> Option<DateTime<Utc>> {
    value.map(from_wire)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chrono_at(text: &str) -> DateTime<Utc> {
        DateTime::parse_from_rfc3339(text)
            .unwrap()
            .with_timezone(&Utc)
    }

    #[test]
    fn conversion_is_exact_both_ways() {
        for text in [
            "2026-11-27T02:24:00Z",
            "2026-11-27T02:24:00.123456789Z",
            "1969-12-31T23:59:59.5Z",
            "0001-01-01T00:00:00Z",
            "9999-12-30T22:00:00.999999999Z", // jiff::Timestamp::MAX
        ] {
            let stored = chrono_at(text);
            let wire = to_wire(stored);
            assert_eq!(wire, text.parse::<Timestamp>().unwrap(), "{text}");
            assert_eq!(from_wire(wire), stored, "{text}");
        }
        assert_eq!(to_wire_opt(None), None);
        assert_eq!(from_wire_opt(None), None);
    }

    #[test]
    fn out_of_range_stored_times_saturate() {
        let far_future = DateTime::from_timestamp(400_000_000_000, 0).unwrap();
        let far_past = DateTime::from_timestamp(-400_000_000_000, 0).unwrap();
        assert_eq!(to_wire(far_future), Timestamp::MAX);
        assert_eq!(to_wire(far_past), Timestamp::MIN);
    }
}
