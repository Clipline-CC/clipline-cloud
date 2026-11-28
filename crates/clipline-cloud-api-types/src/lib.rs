use std::fmt;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ErrorResponse {
    pub error: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HealthResponse {
    pub status: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReadinessResponse {
    pub status: String,
    pub database: String,
    pub storage: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StatusResponse {
    pub status: String,
}

impl StatusResponse {
    pub fn ok() -> Self {
        Self {
            status: "ok".to_string(),
        }
    }
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChangePasswordResponse {
    pub status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub csrf_token: Option<String>,
}

impl fmt::Debug for ChangePasswordResponse {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ChangePasswordResponse")
            .field("status", &self.status)
            .field("has_csrf_token", &self.csrf_token.is_some())
            .finish_non_exhaustive()
    }
}

impl ChangePasswordResponse {
    pub fn ok(csrf_token: Option<String>) -> Self {
        Self {
            status: "ok".to_string(),
            csrf_token,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiscoveryResponse {
    pub name: String,
    pub api_version: String,
    pub server_version: String,
    pub min_client_version: String,
    pub public_url: String,
    pub features: DiscoveryFeatures,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiscoveryFeatures {
    pub single_put_upload: bool,
    pub chunked_upload: bool,
    #[serde(default)]
    pub direct_s3_upload: bool,
    pub public_sharing: bool,
    pub clip_markers: bool,
    pub max_upload_size_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UserResponse {
    pub id: String,
    pub username: String,
    pub display_name: Option<String>,
    #[serde(default)]
    pub email: Option<String>,
    #[serde(default)]
    pub bio: Option<String>,
    #[serde(default)]
    pub avatar_url: Option<String>,
    pub role: String,
    pub is_disabled: bool,
    #[serde(default)]
    pub password_change_required: bool,
    #[serde(default)]
    pub storage_bytes: u64,
    #[serde(default)]
    pub storage_quota_bytes: Option<u64>,
    #[serde(with = "crate::wire_time")]
    pub created_at: jiff::Timestamp,
    #[serde(with = "crate::wire_time")]
    pub updated_at: jiff::Timestamp,
    #[serde(default, with = "crate::wire_time::option")]
    pub last_login_at: Option<jiff::Timestamp>,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MeResponse {
    pub user: UserResponse,
    pub auth_kind: String,
    pub csrf_token: Option<String>,
}

impl fmt::Debug for MeResponse {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MeResponse")
            .field("user", &self.user)
            .field("auth_kind", &self.auth_kind)
            .finish_non_exhaustive()
    }
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CreateDeviceTokenRequest {
    pub username: String,
    pub password: String,
    pub name: String,
}

impl fmt::Debug for CreateDeviceTokenRequest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CreateDeviceTokenRequest")
            .field("username", &self.username)
            .field("name", &self.name)
            .finish_non_exhaustive()
    }
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CreateDeviceTokenResponse {
    pub token: String,
    pub device_token: DeviceTokenResponse,
}

impl fmt::Debug for CreateDeviceTokenResponse {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CreateDeviceTokenResponse")
            .field("device_token", &self.device_token)
            .finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceTokenResponse {
    pub id: String,
    pub name: String,
    #[serde(with = "crate::wire_time")]
    pub created_at: jiff::Timestamp,
    #[serde(default, with = "crate::wire_time::option")]
    pub last_used_at: Option<jiff::Timestamp>,
    #[serde(default, with = "crate::wire_time::option")]
    pub expires_at: Option<jiff::Timestamp>,
    #[serde(default, with = "crate::wire_time::option")]
    pub revoked_at: Option<jiff::Timestamp>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionResponse {
    pub id: String,
    pub user_agent: Option<String>,
    pub ip_address: Option<String>,
    pub current: bool,
    #[serde(with = "crate::wire_time")]
    pub created_at: jiff::Timestamp,
    #[serde(default, with = "crate::wire_time::option")]
    pub last_used_at: Option<jiff::Timestamp>,
    #[serde(with = "crate::wire_time")]
    pub expires_at: jiff::Timestamp,
    #[serde(default, with = "crate::wire_time::option")]
    pub revoked_at: Option<jiff::Timestamp>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CreateUploadRequest {
    pub client_clip_id: Option<String>,
    pub title: String,
    pub description: Option<String>,
    pub game_name: Option<String>,
    pub game_id: Option<String>,
    pub game_executable: Option<String>,
    pub source_type: Option<String>,
    #[serde(default, with = "crate::wire_time::option")]
    pub recorded_at: Option<jiff::Timestamp>,
    pub duration_ms: Option<i64>,
    pub file_size_bytes: u64,
    pub checksum_sha256: String,
    pub container: String,
    pub video_codec: Option<String>,
    pub audio_codec: Option<String>,
    pub width: Option<i64>,
    pub height: Option<i64>,
    pub fps: Option<f64>,
    pub visibility: Option<String>,
    pub markers: Option<Vec<CreateMarkerRequest>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CreateMarkerRequest {
    pub kind: String,
    pub label: Option<String>,
    pub timestamp_ms: i64,
    pub metadata: Option<serde_json::Value>,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CreateUploadResponse {
    pub clip_id: String,
    pub upload_id: String,
    pub mode: String,
    pub part_size_bytes: u64,
    pub single_put_url: Option<String>,
    pub parts_url_template: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub direct_part_presign_url_template: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub direct_part_ack_url_template: Option<String>,
}

impl fmt::Debug for CreateUploadResponse {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CreateUploadResponse")
            .field("clip_id", &self.clip_id)
            .field("upload_id", &self.upload_id)
            .field("mode", &self.mode)
            .field("part_size_bytes", &self.part_size_bytes)
            .finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UploadProgressResponse {
    pub upload_id: String,
    pub clip_id: String,
    pub mode: String,
    pub status: String,
    pub file_size_bytes: u64,
    pub part_size_bytes: u64,
    pub received_size_bytes: u64,
    pub total_parts: u16,
    pub received_part_count: u16,
    pub missing_part_count: u16,
    pub next_part_number: Option<u16>,
    pub progress_basis_points: u16,
    pub failure_reason: Option<String>,
    pub recovery_action: Option<String>,
    #[serde(with = "crate::wire_time")]
    pub expires_at: jiff::Timestamp,
    pub received_parts: Vec<u16>,
    pub missing_parts: Vec<u16>,
}

impl UploadProgressResponse {
    pub fn progress_percent(&self) -> f32 {
        f32::from(self.progress_basis_points) / 100.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PartUploadResponse {
    pub upload_id: String,
    pub part_number: u16,
    pub size_bytes: u64,
    pub checksum_sha256: String,
    pub etag: Option<String>,
    pub idempotent: bool,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DirectUploadHeader {
    pub name: String,
    pub value: String,
}

impl fmt::Debug for DirectUploadHeader {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DirectUploadHeader")
            .field("name", &self.name)
            .finish_non_exhaustive()
    }
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DirectPartUploadUrlResponse {
    pub upload_id: String,
    pub part_number: u16,
    pub method: String,
    pub url: String,
    #[serde(with = "crate::wire_time")]
    pub expires_at: jiff::Timestamp,
    pub expected_size_bytes: u64,
    pub headers: Vec<DirectUploadHeader>,
}

impl fmt::Debug for DirectPartUploadUrlResponse {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DirectPartUploadUrlResponse")
            .field("upload_id", &self.upload_id)
            .field("part_number", &self.part_number)
            .field("method", &self.method)
            .field("expires_at", &self.expires_at)
            .field("expected_size_bytes", &self.expected_size_bytes)
            .field("headers", &self.headers)
            .finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DirectPartUploadAckRequest {
    pub size_bytes: u64,
    pub checksum_sha256: String,
    pub etag: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ListClipsRequest {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sort: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub game: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub game_category_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_type: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub visibility: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(with = "crate::wire_time::option")]
    pub from: Option<jiff::Timestamp>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(with = "crate::wire_time::option")]
    pub to: Option<jiff::Timestamp>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_duration_ms: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_duration_ms: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_size_bytes: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_size_bytes: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub q: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page_size: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClipListResponse {
    pub page: i64,
    pub page_size: i64,
    #[serde(default)]
    pub has_more: bool,
    #[serde(default)]
    pub total: i64,
    #[serde(default)]
    pub total_size_bytes: i64,
    pub clips: Vec<ClipSummaryResponse>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClipSummaryResponse {
    pub id: String,
    #[serde(default)]
    pub client_clip_id: Option<String>,
    pub title: String,
    pub description: Option<String>,
    pub game_name: Option<String>,
    #[serde(default)]
    pub game_category_id: Option<String>,
    #[serde(default)]
    pub game_display_name: Option<String>,
    #[serde(default)]
    pub game_icon_url: Option<String>,
    #[serde(default)]
    pub game_video_art_url: Option<String>,
    pub game_id: Option<String>,
    #[serde(default)]
    pub source_type: Option<String>,
    #[serde(default, with = "crate::wire_time::option")]
    pub recorded_at: Option<jiff::Timestamp>,
    #[serde(default, with = "crate::wire_time::option")]
    pub uploaded_at: Option<jiff::Timestamp>,
    pub duration_ms: Option<i64>,
    pub file_size_bytes: Option<i64>,
    pub width: Option<i64>,
    pub height: Option<i64>,
    pub fps: Option<f64>,
    pub visibility: String,
    pub status: String,
    pub public_url: Option<String>,
    #[serde(default)]
    pub view_count: i64,
    #[serde(with = "crate::wire_time")]
    pub created_at: jiff::Timestamp,
    #[serde(with = "crate::wire_time")]
    pub updated_at: jiff::Timestamp,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClipDetailResponse {
    pub id: String,
    pub client_clip_id: Option<String>,
    pub title: String,
    pub description: Option<String>,
    pub game_name: Option<String>,
    #[serde(default)]
    pub game_category_id: Option<String>,
    #[serde(default)]
    pub game_display_name: Option<String>,
    #[serde(default)]
    pub game_icon_url: Option<String>,
    #[serde(default)]
    pub game_video_art_url: Option<String>,
    pub game_id: Option<String>,
    pub game_executable: Option<String>,
    pub source_type: Option<String>,
    #[serde(default, with = "crate::wire_time::option")]
    pub recorded_at: Option<jiff::Timestamp>,
    #[serde(default, with = "crate::wire_time::option")]
    pub uploaded_at: Option<jiff::Timestamp>,
    pub duration_ms: Option<i64>,
    pub file_size_bytes: Option<i64>,
    pub width: Option<i64>,
    pub height: Option<i64>,
    pub fps: Option<f64>,
    pub container: Option<String>,
    pub video_codec: Option<String>,
    pub audio_codec: Option<String>,
    pub checksum_sha256: Option<String>,
    pub visibility: String,
    pub status: String,
    pub public_share_id: Option<String>,
    pub public_url: Option<String>,
    #[serde(default)]
    pub view_count: i64,
    pub markers: Vec<ClipMarkerResponse>,
    #[serde(with = "crate::wire_time")]
    pub created_at: jiff::Timestamp,
    #[serde(with = "crate::wire_time")]
    pub updated_at: jiff::Timestamp,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClipMarkerResponse {
    pub id: String,
    pub kind: String,
    pub label: Option<String>,
    pub timestamp_ms: i64,
    pub metadata: Option<serde_json::Value>,
    #[serde(with = "crate::wire_time")]
    pub created_at: jiff::Timestamp,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateVisibilityRequest {
    pub visibility: String,
}

/// Serde for API timestamps. The public API has always sent chrono's
/// `DateTime<Utc>` format: RFC 3339 in UTC with a `Z` suffix and fractional
/// seconds as 0, 3, 6 or 9 digits, whichever is exact. `jiff` would trim
/// trailing zeros instead, so these helpers keep the wire format byte for
/// byte. Any RFC 3339 offset is accepted on input.
pub mod wire_time {
    use jiff::fmt::temporal::DateTimePrinter;
    use jiff::Timestamp;
    use serde::{Deserialize, Deserializer, Serializer};

    /// Formats `timestamp` the way the API sends it.
    pub fn format(timestamp: &Timestamp) -> String {
        let nanos = timestamp.subsec_nanosecond().unsigned_abs();
        let digits = if nanos == 0 {
            0
        } else if nanos.is_multiple_of(1_000_000) {
            3
        } else if nanos.is_multiple_of(1_000) {
            6
        } else {
            9
        };
        DateTimePrinter::new()
            .precision(Some(digits))
            .timestamp_to_string(timestamp)
    }

    pub fn serialize<S: Serializer>(
        timestamp: &Timestamp,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&format(timestamp))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Timestamp, D::Error> {
        let value = String::deserialize(deserializer)?;
        value.parse().map_err(serde::de::Error::custom)
    }

    /// The same format for optional fields. Pair it with `#[serde(default)]`
    /// so a missing field still reads as `None`.
    pub mod option {
        use jiff::Timestamp;
        use serde::{Deserialize, Deserializer, Serializer};

        pub fn serialize<S: Serializer>(
            timestamp: &Option<Timestamp>,
            serializer: S,
        ) -> Result<S::Ok, S::Error> {
            match timestamp {
                Some(timestamp) => serializer.serialize_some(&super::format(timestamp)),
                None => serializer.serialize_none(),
            }
        }

        pub fn deserialize<'de, D: Deserializer<'de>>(
            deserializer: D,
        ) -> Result<Option<Timestamp>, D::Error> {
            Option::<String>::deserialize(deserializer)?
                .map(|value| value.parse().map_err(serde::de::Error::custom))
                .transpose()
        }
    }
}
