//! Pins the JSON timestamp format the public API has always used (chrono's
//! `DateTime<Utc>` serde): RFC 3339 in UTC with a `Z` suffix and the
//! fractional seconds as 0, 3, 6 or 9 digits, whichever is exact. The web
//! app, the deployed server and released desktop clients all exchange this
//! format, so the timestamp type behind it must keep it byte for byte.

use clipline_cloud_api_types::{ListClipsRequest, SessionResponse};

fn session_json(created: &str, last_used: Option<&str>, expires: &str) -> String {
    let last_used = last_used.map_or("null".to_string(), |value| format!("\"{value}\""));
    format!(
        r#"{{"id":"s1","user_agent":null,"ip_address":null,"current":true,"created_at":"{created}","last_used_at":{last_used},"expires_at":"{expires}","revoked_at":null}}"#
    )
}

#[test]
fn utc_timestamps_round_trip_byte_for_byte() {
    for (created, last_used, expires) in [
        ("2026-11-27T02:24:00Z", None, "2026-12-27T02:24:00Z"),
        // Postgres keeps microseconds.
        (
            "2026-11-27T02:24:00.123456Z",
            Some("2026-11-27T02:25:00.000001Z"),
            "2026-12-27T02:24:00.100Z",
        ),
        (
            "2026-11-27T02:24:00.123456789Z",
            Some("2026-11-27T02:24:00.120Z"),
            "2026-12-27T02:24:00.120000001Z",
        ),
    ] {
        let json = session_json(created, last_used, expires);
        let parsed: SessionResponse = serde_json::from_str(&json).unwrap();
        assert_eq!(serde_json::to_string(&parsed).unwrap(), json);
    }
}

#[test]
fn offsets_are_accepted_and_normalized_to_utc() {
    let parsed: SessionResponse = serde_json::from_str(&session_json(
        "2026-11-26T21:24:00.5-05:00",
        Some("2026-11-27T02:24:00+00:00"),
        "2026-12-27T02:24:00Z",
    ))
    .unwrap();
    assert_eq!(
        serde_json::to_string(&parsed).unwrap(),
        session_json(
            "2026-11-27T02:24:00.500Z",
            Some("2026-11-27T02:24:00Z"),
            "2026-12-27T02:24:00Z"
        )
    );
}

#[test]
fn optional_query_timestamps_keep_their_format_and_skip_when_absent() {
    let request: ListClipsRequest =
        serde_json::from_str(r#"{"from":"2026-11-01T00:00:00Z","to":"2026-11-30T23:59:59.999Z"}"#)
            .unwrap();
    let value = serde_json::to_value(&request).unwrap();
    assert_eq!(value["from"], "2026-11-01T00:00:00Z");
    assert_eq!(value["to"], "2026-11-30T23:59:59.999Z");

    let empty: ListClipsRequest = serde_json::from_str("{}").unwrap();
    let value = serde_json::to_value(&empty).unwrap();
    assert!(value.get("from").is_none() && value.get("to").is_none());
}

#[test]
fn malformed_timestamps_are_rejected() {
    for bad in [
        "2026-11-27",
        "2026-11-27T02:24:00",
        "not a time",
        "2026-13-01T00:00:00Z",
    ] {
        assert!(
            serde_json::from_str::<SessionResponse>(&session_json(
                bad,
                None,
                "2026-12-27T02:24:00Z"
            ))
            .is_err(),
            "{bad} must be rejected"
        );
    }
}

#[test]
fn missing_optional_timestamps_still_read_as_none() {
    let parsed: SessionResponse = serde_json::from_str(
        r#"{"id":"s1","user_agent":null,"ip_address":null,"current":false,"created_at":"2026-11-27T02:24:00Z","expires_at":"2026-12-27T02:24:00Z"}"#,
    )
    .unwrap();
    assert_eq!(parsed.last_used_at, None);
    assert_eq!(parsed.revoked_at, None);
}
