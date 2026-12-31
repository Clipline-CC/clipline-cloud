use chrono::{DateTime, Utc};
use sqlx::{Postgres, QueryBuilder, Sqlite};

// Decide from the row being written, never a snapshot taken before a concurrent revocation.
macro_rules! update_visibility_sql {
    ($returning:literal) => {
        concat!(
            "UPDATE clips
             SET visibility = ?,
                 public_share_id = CASE
                     WHEN ? = 'private' THEN NULL
                     WHEN visibility IN ('public', 'unlisted') AND public_share_id IS NOT NULL
                         THEN public_share_id
                     ELSE ?
                 END,
                 updated_at = ?
             WHERE id = ? AND owner_user_id = ? AND status = 'ready' AND deleted_at IS NULL
             RETURNING ",
            $returning
        )
    };
}

mod password_attempts;
mod transactions;
pub use password_attempts::{PasswordAttemptAdmission, PASSWORD_ATTEMPT_MAX};
mod cursors;
pub use cursors::ClipCursor;
use cursors::{push_cursor_postgres, push_cursor_sqlite};

use crate::{
    db_execute, db_execute_rows, db_fetch_all, db_fetch_optional, now_utc, AppSettings,
    AuditLogEntry, Clip, ClipComment, ClipMarker, Database, DbResult, DeviceToken, GameCategory,
    GameCategoryName, InvitationToken, Job, NewAuditLogEntry, NewClip, NewClipComment,
    NewClipMarker, NewDeviceToken, NewGameCategory, NewGameCategoryName, NewInvitationToken,
    NewJob, NewResetPasswordToken, NewSession, NewUploadPart, NewUploadSession, NewUser,
    ResetPasswordToken, Session, UploadPart, UploadSession, User,
};

pub const DEFAULT_ABOUT_TEXT: &str = "Self-hosted clip sharing for Clipline. Upload clips from the desktop app, manage your own library, and share public links without relying on a hosted service.";

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ClipSort {
    RecordedAtDesc,
    RecordedAtAsc,
    UploadedAtDesc,
    UploadedAtAsc,
    DurationDesc,
    DurationAsc,
    FileSizeDesc,
    FileSizeAsc,
    TitleAsc,
    TitleDesc,
    CreatedAtDesc,
    CreatedAtAsc,
    UpdatedAtDesc,
    UpdatedAtAsc,
}

#[derive(Debug, Clone)]
pub struct ClipListParams {
    pub owner_user_id: String,
    pub game: Option<String>,
    pub game_category_id: Option<String>,
    pub source_type: Option<String>,
    pub visibility: Option<String>,
    pub status: Option<String>,
    pub from: Option<DateTime<Utc>>,
    pub to: Option<DateTime<Utc>>,
    pub min_duration_ms: Option<i64>,
    pub max_duration_ms: Option<i64>,
    pub min_size_bytes: Option<i64>,
    pub max_size_bytes: Option<i64>,
    pub query: Option<String>,
    pub sort: ClipSort,
    pub limit: i64,
    pub offset: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClipListStats {
    pub total: i64,
    pub total_size_bytes: i64,
}

#[derive(Debug, Clone)]
pub struct PublicClipListParams {
    pub owner_user_id: Option<String>,
    pub game: Option<String>,
    pub game_category_id: Option<String>,
    pub query: Option<String>,
    pub sort: ClipSort,
    pub limit: i64,
    pub offset: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PublicGameSummary {
    pub category_id: String,
    pub display_name: String,
    pub clip_count: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameNameSummary {
    pub game_name: String,
    pub clip_count: i64,
}

#[derive(Debug, Clone)]
pub struct BulkVisibilityUpdate {
    pub clip_id: String,
    pub public_share_id: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FinalizeUploadOutcome {
    Finalized,
    AlreadyCompleted,
    NotMutable,
}

#[derive(Debug, Clone)]
pub struct CreateUploadBundleOutcome {
    pub created_game_category: Option<NewGameCategory>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AbortUploadOutcome {
    Aborted,
    AlreadyAborted,
    NotMutable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MergeGameCategoryOutcome {
    Merged,
    SourceNotFound,
    DestinationNotFound,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SeparateGameCategoryNameOutcome {
    Created(String),
    CategoryNotFound,
    NameNotFound,
    NameNotInCategory,
    AlreadySeparate,
}

#[derive(Clone)]
pub struct Repositories {
    pub settings: AppSettingsRepository,
    pub users: UserRepository,
    pub sessions: SessionRepository,
    pub device_tokens: DeviceTokenRepository,
    pub clips: ClipRepository,
    pub game_categories: GameCategoryRepository,
    pub clip_comments: ClipCommentRepository,
    pub clip_markers: ClipMarkerRepository,
    pub upload_sessions: UploadSessionRepository,
    pub upload_parts: UploadPartRepository,
    pub jobs: JobRepository,
    pub audit_log: AuditLogRepository,
    pub reset_password_tokens: ResetPasswordTokenRepository,
    pub invitation_tokens: InvitationTokenRepository,
}

impl Repositories {
    pub fn new(database: Database) -> Self {
        Self {
            settings: AppSettingsRepository::new(database.clone()),
            users: UserRepository::new(database.clone()),
            sessions: SessionRepository::new(database.clone()),
            device_tokens: DeviceTokenRepository::new(database.clone()),
            clips: ClipRepository::new(database.clone()),
            game_categories: GameCategoryRepository::new(database.clone()),
            clip_comments: ClipCommentRepository::new(database.clone()),
            clip_markers: ClipMarkerRepository::new(database.clone()),
            upload_sessions: UploadSessionRepository::new(database.clone()),
            upload_parts: UploadPartRepository::new(database.clone()),
            jobs: JobRepository::new(database.clone()),
            audit_log: AuditLogRepository::new(database.clone()),
            reset_password_tokens: ResetPasswordTokenRepository::new(database.clone()),
            invitation_tokens: InvitationTokenRepository::new(database),
        }
    }
}

#[derive(Clone)]
pub struct GameCategoryRepository {
    pub(crate) database: Database,
}

impl GameCategoryRepository {
    pub fn new(database: Database) -> Self {
        Self { database }
    }

    pub async fn list(&self) -> DbResult<Vec<GameCategory>> {
        Ok(db_fetch_all!(
            &self.database,
            GameCategory,
            "SELECT id, display_name, steamgriddb_game_id, artwork_kind, artwork_id,
                    artwork_url, artwork_thumb_url,
                    video_artwork_id, video_artwork_url, video_artwork_thumb_url,
                    icon_artwork_id, icon_artwork_url, icon_artwork_thumb_url,
                    created_at, updated_at
             FROM game_categories
             ORDER BY LOWER(display_name) ASC, display_name ASC, id ASC",
            []
        )?)
    }

    pub async fn get(&self, id: &str) -> DbResult<Option<GameCategory>> {
        Ok(db_fetch_optional!(
            &self.database,
            GameCategory,
            "SELECT id, display_name, steamgriddb_game_id, artwork_kind, artwork_id,
                    artwork_url, artwork_thumb_url,
                    video_artwork_id, video_artwork_url, video_artwork_thumb_url,
                    icon_artwork_id, icon_artwork_url, icon_artwork_thumb_url,
                    created_at, updated_at
             FROM game_categories WHERE id = ?",
            [id]
        )?)
    }

    pub async fn get_by_reported_name(&self, name: &str) -> DbResult<Option<GameCategory>> {
        Ok(db_fetch_optional!(
            &self.database,
            GameCategory,
            "SELECT c.id, c.display_name, c.steamgriddb_game_id, c.artwork_kind, c.artwork_id,
                    c.artwork_url, c.artwork_thumb_url,
                    c.video_artwork_id, c.video_artwork_url, c.video_artwork_thumb_url,
                    c.icon_artwork_id, c.icon_artwork_url, c.icon_artwork_thumb_url,
                    c.created_at, c.updated_at
             FROM game_categories c
             JOIN game_category_names n ON n.category_id = c.id
             WHERE LOWER(n.reported_name) = LOWER(?)",
            [name]
        )?)
    }

    pub async fn list_names(&self, category_id: &str) -> DbResult<Vec<GameCategoryName>> {
        Ok(db_fetch_all!(
            &self.database,
            GameCategoryName,
            "SELECT id, category_id, reported_name, created_at, updated_at
             FROM game_category_names
             WHERE category_id = ?
             ORDER BY LOWER(reported_name) ASC, reported_name ASC, id ASC",
            [category_id]
        )?)
    }

    pub async fn list_all_names(&self) -> DbResult<Vec<GameCategoryName>> {
        Ok(db_fetch_all!(
            &self.database,
            GameCategoryName,
            "SELECT id, category_id, reported_name, created_at, updated_at
             FROM game_category_names
             ORDER BY LOWER(reported_name) ASC, reported_name ASC, id ASC",
            []
        )?)
    }

    pub async fn list_name_clip_counts(&self, category_id: &str) -> DbResult<Vec<(String, i64)>> {
        Ok(db_fetch_all!(
            &self.database,
            (String, i64),
            "SELECT names.reported_name, CAST(COUNT(clips.id) AS BIGINT)
             FROM game_category_names names
             LEFT JOIN clips ON LOWER(clips.game_name) = LOWER(names.reported_name) AND clips.deleted_at IS NULL AND clips.status <> 'deleted'
             WHERE names.category_id = ?
             GROUP BY names.id, names.reported_name
             ORDER BY LOWER(names.reported_name) ASC, names.reported_name ASC, names.id ASC",
            [category_id]
        )?)
    }

    pub async fn get_name(&self, id: &str) -> DbResult<Option<GameCategoryName>> {
        Ok(db_fetch_optional!(
            &self.database,
            GameCategoryName,
            "SELECT id, category_id, reported_name, created_at, updated_at
             FROM game_category_names WHERE id = ?",
            [id]
        )?)
    }

    pub async fn list_distinct_clip_names(&self) -> DbResult<Vec<String>> {
        let rows = db_fetch_all!(
            &self.database,
            (String,),
            "SELECT game_name
             FROM clips
             WHERE game_name IS NOT NULL AND TRIM(game_name) <> ''
             GROUP BY game_name
             ORDER BY MIN(created_at) ASC, game_name ASC",
            []
        )?;
        Ok(rows.into_iter().map(|row| row.0).collect())
    }

    pub async fn create(&self, new: &NewGameCategory) -> DbResult<GameCategory> {
        db_execute!(
            &self.database,
            "INSERT INTO game_categories
               (id, display_name, steamgriddb_game_id, artwork_kind, artwork_id,
                artwork_url, artwork_thumb_url,
                video_artwork_id, video_artwork_url, video_artwork_thumb_url,
                icon_artwork_id, icon_artwork_url, icon_artwork_thumb_url,
                created_at, updated_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            [
                &new.id,
                &new.display_name,
                new.steamgriddb_game_id,
                new.artwork_kind.as_deref(),
                new.artwork_id,
                new.artwork_url.as_deref(),
                new.artwork_thumb_url.as_deref(),
                new.video_artwork_id,
                new.video_artwork_url.as_deref(),
                new.video_artwork_thumb_url.as_deref(),
                new.icon_artwork_id,
                new.icon_artwork_url.as_deref(),
                new.icon_artwork_thumb_url.as_deref(),
                new.created_at,
                new.updated_at
            ]
        )?;
        Ok(self.get(&new.id).await?.ok_or(sqlx::Error::RowNotFound)?)
    }

    pub async fn create_name(&self, new: &NewGameCategoryName) -> DbResult<GameCategoryName> {
        db_execute!(
            &self.database,
            "INSERT INTO game_category_names
               (id, category_id, reported_name, created_at, updated_at)
             VALUES (?, ?, ?, ?, ?)",
            [
                &new.id,
                &new.category_id,
                &new.reported_name,
                new.created_at,
                new.updated_at
            ]
        )?;
        Ok(self
            .get_name(&new.id)
            .await?
            .ok_or(sqlx::Error::RowNotFound)?)
    }

    pub async fn update(
        &self,
        id: &str,
        update: &NewGameCategory,
    ) -> DbResult<Option<GameCategory>> {
        let affected = db_execute_rows!(
            &self.database,
            "UPDATE game_categories
             SET display_name = ?, steamgriddb_game_id = ?, artwork_kind = ?,
                 artwork_id = ?, artwork_url = ?, artwork_thumb_url = ?,
                 video_artwork_id = ?, video_artwork_url = ?, video_artwork_thumb_url = ?,
                 icon_artwork_id = ?, icon_artwork_url = ?, icon_artwork_thumb_url = ?,
                 updated_at = ?
             WHERE id = ?",
            [
                &update.display_name,
                update.steamgriddb_game_id,
                update.artwork_kind.as_deref(),
                update.artwork_id,
                update.artwork_url.as_deref(),
                update.artwork_thumb_url.as_deref(),
                update.video_artwork_id,
                update.video_artwork_url.as_deref(),
                update.video_artwork_thumb_url.as_deref(),
                update.icon_artwork_id,
                update.icon_artwork_url.as_deref(),
                update.icon_artwork_thumb_url.as_deref(),
                now_utc(),
                id
            ]
        )?;
        if affected == 0 {
            return Ok(None);
        }
        self.get(id).await
    }

    pub async fn apply_automatic_metadata_if_unchanged(
        &self,
        id: &str,
        expected_updated_at: DateTime<Utc>,
        update: &NewGameCategory,
    ) -> DbResult<Option<GameCategory>> {
        let affected = db_execute_rows!(
            &self.database,
            "UPDATE game_categories
             SET steamgriddb_game_id = ?, artwork_kind = ?, artwork_id = ?,
                 artwork_url = ?, artwork_thumb_url = ?,
                 video_artwork_id = ?, video_artwork_url = ?, video_artwork_thumb_url = ?,
                 icon_artwork_id = ?, icon_artwork_url = ?, icon_artwork_thumb_url = ?,
                 updated_at = ?
             WHERE id = ? AND updated_at = ?
               AND steamgriddb_game_id IS NULL
               AND artwork_id IS NULL AND video_artwork_id IS NULL AND icon_artwork_id IS NULL",
            [
                update.steamgriddb_game_id,
                update.artwork_kind.as_deref(),
                update.artwork_id,
                update.artwork_url.as_deref(),
                update.artwork_thumb_url.as_deref(),
                update.video_artwork_id,
                update.video_artwork_url.as_deref(),
                update.video_artwork_thumb_url.as_deref(),
                update.icon_artwork_id,
                update.icon_artwork_url.as_deref(),
                update.icon_artwork_thumb_url.as_deref(),
                now_utc(),
                id,
                expected_updated_at
            ]
        )?;
        if affected == 0 {
            return Ok(None);
        }
        self.get(id).await
    }

    pub async fn delete(&self, id: &str) -> DbResult<bool> {
        Ok(db_execute_rows!(
            &self.database,
            "DELETE FROM game_categories WHERE id = ?",
            [id]
        )? > 0)
    }
}

#[derive(Clone, Default)]
pub struct UpdateAppSettings {
    pub allow_vod_uploads: Option<bool>,
    pub vod_threshold_minutes: Option<i64>,
    pub about_text: Option<String>,
    pub smtp_enabled: Option<bool>,
    pub smtp_host: Option<Option<String>>,
    pub smtp_port: Option<i64>,
    pub smtp_tls_mode: Option<String>,
    pub smtp_username: Option<Option<String>>,
    pub smtp_password: Option<Option<String>>,
    pub smtp_from_email: Option<Option<String>>,
    pub smtp_from_name: Option<Option<String>>,
    pub user_storage_quota_bytes: Option<Option<i64>>,
}

#[derive(Clone)]
pub struct AppSettingsRepository {
    database: Database,
}

impl AppSettingsRepository {
    pub fn new(database: Database) -> Self {
        Self { database }
    }

    pub async fn get(&self) -> DbResult<AppSettings> {
        self.ensure_default().await?;
        Ok(db_fetch_optional!(
            &self.database,
            AppSettings,
            "SELECT id, owner_user_id, allow_vod_uploads, vod_threshold_minutes, about_text,
                    smtp_enabled, smtp_host, smtp_port, smtp_tls_mode, smtp_username, smtp_password,
                    smtp_from_email, smtp_from_name, user_storage_quota_bytes, created_at, updated_at
             FROM app_settings WHERE id = 1",
            []
        )?
        .ok_or(sqlx::Error::RowNotFound)?)
    }

    pub async fn update(&self, update: &UpdateAppSettings) -> DbResult<AppSettings> {
        self.ensure_default().await?;
        let update_smtp_host = update.smtp_host.is_some();
        let smtp_host = update.smtp_host.as_ref().and_then(Option::as_deref);
        let update_smtp_username = update.smtp_username.is_some();
        let smtp_username = update.smtp_username.as_ref().and_then(Option::as_deref);
        let update_smtp_password = update.smtp_password.is_some();
        let smtp_password = update.smtp_password.as_ref().and_then(Option::as_deref);
        let update_smtp_from_email = update.smtp_from_email.is_some();
        let smtp_from_email = update.smtp_from_email.as_ref().and_then(Option::as_deref);
        let update_smtp_from_name = update.smtp_from_name.is_some();
        let smtp_from_name = update.smtp_from_name.as_ref().and_then(Option::as_deref);
        let update_user_storage_quota_bytes = update.user_storage_quota_bytes.is_some();
        let user_storage_quota_bytes = update
            .user_storage_quota_bytes
            .as_ref()
            .and_then(|value| value.as_ref().copied());
        db_execute!(
            &self.database,
            "UPDATE app_settings
             SET allow_vod_uploads = COALESCE(?, allow_vod_uploads),
                 vod_threshold_minutes = COALESCE(?, vod_threshold_minutes),
                 about_text = COALESCE(?, about_text),
                 smtp_enabled = COALESCE(?, smtp_enabled),
                 smtp_host = CASE WHEN ? THEN ? ELSE smtp_host END,
                 smtp_port = COALESCE(?, smtp_port),
                 smtp_tls_mode = COALESCE(?, smtp_tls_mode),
                 smtp_username = CASE WHEN ? THEN ? ELSE smtp_username END,
                 smtp_password = CASE WHEN ? THEN ? ELSE smtp_password END,
                 smtp_from_email = CASE WHEN ? THEN ? ELSE smtp_from_email END,
                 smtp_from_name = CASE WHEN ? THEN ? ELSE smtp_from_name END,
                 user_storage_quota_bytes = CASE WHEN ? THEN ? ELSE user_storage_quota_bytes END,
                 updated_at = ?
             WHERE id = 1",
            [
                update.allow_vod_uploads,
                update.vod_threshold_minutes,
                update.about_text.as_deref(),
                update.smtp_enabled,
                update_smtp_host,
                smtp_host,
                update.smtp_port,
                update.smtp_tls_mode.as_deref(),
                update_smtp_username,
                smtp_username,
                update_smtp_password,
                smtp_password,
                update_smtp_from_email,
                smtp_from_email,
                update_smtp_from_name,
                smtp_from_name,
                update_user_storage_quota_bytes,
                user_storage_quota_bytes,
                now_utc(),
            ]
        )?;
        self.get().await
    }

    pub async fn set_owner_user_id(&self, owner_user_id: &str) -> DbResult<AppSettings> {
        self.ensure_default().await?;
        let now = now_utc();
        match &self.database {
            Database::Sqlite(pool) => {
                let mut tx = pool.begin_with("BEGIN IMMEDIATE").await?;
                let changed = sqlx::query(
                    "UPDATE app_settings SET owner_user_id = ?, updated_at = ?
                     WHERE id = 1 AND owner_user_id IS NOT ?",
                )
                .bind(owner_user_id)
                .bind(now)
                .bind(owner_user_id)
                .execute(&mut *tx)
                .await?
                .rows_affected();
                if changed == 1 {
                    sqlx::query("UPDATE reset_password_tokens SET used_at = ? WHERE user_id = ? AND used_at IS NULL")
                        .bind(now).bind(owner_user_id).execute(&mut *tx).await?;
                }
                tx.commit().await?;
            }
            Database::Postgres(pool) => {
                let mut tx = pool.begin().await?;
                let changed = sqlx::query(
                    "UPDATE app_settings SET owner_user_id = $1, updated_at = $2
                     WHERE id = 1 AND owner_user_id IS DISTINCT FROM $1",
                )
                .bind(owner_user_id)
                .bind(now)
                .execute(&mut *tx)
                .await?
                .rows_affected();
                if changed == 1 {
                    // Lock settings, user, then tokens in the same order as admin issuance.
                    sqlx::query("SELECT id FROM users WHERE id = $1 FOR UPDATE")
                        .bind(owner_user_id)
                        .fetch_one(&mut *tx)
                        .await?;
                    sqlx::query("UPDATE reset_password_tokens SET used_at = $1 WHERE user_id = $2 AND used_at IS NULL")
                        .bind(now).bind(owner_user_id).execute(&mut *tx).await?;
                }
                tx.commit().await?;
            }
        }
        self.get().await
    }

    async fn ensure_default(&self) -> DbResult<()> {
        let now = now_utc();
        db_execute!(
            &self.database,
            "INSERT INTO app_settings (
                 id, owner_user_id, allow_vod_uploads, vod_threshold_minutes, about_text,
                 smtp_enabled, smtp_host, smtp_port, smtp_tls_mode, smtp_username, smtp_password,
                 smtp_from_email, smtp_from_name, created_at, updated_at
             )
             VALUES (1, NULL, ?, ?, ?, ?, NULL, ?, ?, NULL, NULL, NULL, NULL, ?, ?)
             ON CONFLICT(id) DO NOTHING",
            [
                true,
                30_i64,
                DEFAULT_ABOUT_TEXT,
                false,
                587_i64,
                "starttls",
                now,
                now
            ]
        )?;
        Ok(())
    }
}

#[derive(Clone, Copy)]
pub struct AdminAction<'a> {
    pub actor: &'a User,
    pub target: &'a User,
    pub owner_user_id: Option<&'a str>,
}

impl AdminAction<'_> {
    fn authorized(&self) -> bool {
        !self.actor.is_disabled
            && (self.owner_user_id == Some(self.actor.id.as_str())
                || (matches!(self.actor.role.as_str(), "admin" | "owner")
                    && self.owner_user_id != Some(self.target.id.as_str())
                    && self.target.role == "user"))
    }
}

#[derive(sqlx::FromRow)]
pub struct PurgeCleanup {
    pub storage_key: String,
    pub upload_id: Option<String>,
}

#[derive(Clone)]
pub struct UserRepository {
    database: Database,
}

impl UserRepository {
    pub fn new(database: Database) -> Self {
        Self { database }
    }

    pub async fn create(&self, new: &NewUser) -> DbResult<User> {
        db_execute!(
            &self.database,
            "INSERT INTO users (id, username, display_name, email, bio, avatar_key, password_hash, role, is_disabled, storage_quota_bytes, created_at, updated_at, last_login_at, password_change_required)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            [
                &new.id,
                &new.username,
                new.display_name.as_deref(),
                new.email.as_deref(),
                new.bio.as_deref(),
                new.avatar_key.as_deref(),
                &new.password_hash,
                &new.role,
                new.is_disabled,
                new.storage_quota_bytes,
                new.created_at,
                new.updated_at,
                new.last_login_at,
                new.password_change_required,
            ]
        )?;

        Ok(self.get(&new.id).await?.ok_or(sqlx::Error::RowNotFound)?)
    }

    pub async fn get(&self, id: &str) -> DbResult<Option<User>> {
        Ok(db_fetch_optional!(
            &self.database,
            User,
            "SELECT id, username, display_name, email, bio, avatar_key, password_hash, role, is_disabled, storage_quota_bytes, created_at, updated_at, last_login_at, password_change_required
             FROM users WHERE id = ?",
            [id]
        )?)
    }

    pub async fn get_by_username(&self, username: &str) -> DbResult<Option<User>> {
        Ok(db_fetch_optional!(
            &self.database,
            User,
            "SELECT id, username, display_name, email, bio, avatar_key, password_hash, role, is_disabled, storage_quota_bytes, created_at, updated_at, last_login_at, password_change_required
             FROM users WHERE LOWER(username) = LOWER(?)",
            [username]
        )?)
    }

    pub async fn list(&self) -> DbResult<Vec<User>> {
        Ok(db_fetch_all!(
            &self.database,
            User,
            "SELECT id, username, display_name, email, bio, avatar_key, password_hash, role, is_disabled, storage_quota_bytes, created_at, updated_at, last_login_at, password_change_required
             FROM users ORDER BY username ASC",
            []
        )?)
    }

    pub async fn get_many(&self, ids: &[String]) -> DbResult<Vec<User>> {
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        const USER_SELECT: &str =
            "SELECT id, username, display_name, email, bio, avatar_key, password_hash, role, is_disabled, storage_quota_bytes, created_at, updated_at, last_login_at, password_change_required FROM users WHERE id IN (";
        match &self.database {
            Database::Sqlite(pool) => {
                let mut builder = QueryBuilder::<Sqlite>::new(USER_SELECT);
                let mut separated = builder.separated(", ");
                for id in ids {
                    separated.push_bind(id);
                }
                separated.push_unseparated(")");
                Ok(builder.build_query_as::<User>().fetch_all(pool).await?)
            }
            Database::Postgres(pool) => {
                let mut builder = QueryBuilder::<Postgres>::new(USER_SELECT);
                let mut separated = builder.separated(", ");
                for id in ids {
                    separated.push_bind(id);
                }
                separated.push_unseparated(")");
                Ok(builder.build_query_as::<User>().fetch_all(pool).await?)
            }
        }
    }

    pub async fn count_all(&self) -> DbResult<i64> {
        Ok(
            db_fetch_optional!(&self.database, (i64,), "SELECT COUNT(*) FROM users", [])?
                .map(|row| row.0)
                .unwrap_or_default(),
        )
    }

    pub async fn count_admins(&self) -> DbResult<i64> {
        Ok(db_fetch_optional!(
            &self.database,
            (i64,),
            "SELECT COUNT(*) FROM users WHERE role = 'admin'",
            []
        )?
        .map(|row| row.0)
        .unwrap_or_default())
    }

    pub async fn first_admin(&self) -> DbResult<Option<User>> {
        Ok(db_fetch_optional!(
            &self.database,
            User,
            "SELECT id, username, display_name, email, bio, avatar_key, password_hash, role, is_disabled, storage_quota_bytes, created_at, updated_at, last_login_at, password_change_required
             FROM users WHERE role = 'admin' AND is_disabled = ? ORDER BY created_at ASC, id ASC LIMIT 1",
            [false]
        )?)
    }

    pub async fn update_self_profile(
        &self,
        id: &str,
        display_name: Option<&str>,
        bio: Option<&str>,
    ) -> DbResult<()> {
        db_execute!(
            &self.database,
            "UPDATE users SET display_name = ?, bio = ?, updated_at = ? WHERE id = ?",
            [display_name, bio, now_utc(), id]
        )?;
        Ok(())
    }

    pub async fn set_avatar_key(&self, id: &str, avatar_key: Option<&str>) -> DbResult<()> {
        db_execute!(
            &self.database,
            "UPDATE users SET avatar_key = ?, updated_at = ? WHERE id = ?",
            [avatar_key, now_utc(), id]
        )?;
        Ok(())
    }

    pub async fn update_password_hash(&self, id: &str, password_hash: &str) -> DbResult<()> {
        db_execute!(
            &self.database,
            "UPDATE users SET password_hash = ?, password_change_required = FALSE, updated_at = ? WHERE id = ?",
            [password_hash, now_utc(), id]
        )?;
        Ok(())
    }

    pub async fn set_disabled(&self, id: &str, is_disabled: bool) -> DbResult<()> {
        db_execute!(
            &self.database,
            "UPDATE users SET is_disabled = ?, updated_at = ? WHERE id = ?",
            [is_disabled, now_utc(), id]
        )?;
        Ok(())
    }

    pub async fn update_last_login(&self, id: &str) -> DbResult<()> {
        let now = now_utc();
        db_execute!(
            &self.database,
            "UPDATE users SET last_login_at = ?, updated_at = ? WHERE id = ?",
            [now, now, id]
        )?;
        Ok(())
    }
}

#[derive(Clone)]
pub struct SessionRepository {
    database: Database,
}

impl SessionRepository {
    pub fn new(database: Database) -> Self {
        Self { database }
    }

    pub async fn create(&self, new: &NewSession) -> DbResult<Session> {
        let insert_sql = match &self.database {
            Database::Sqlite(_) => {
                "INSERT INTO sessions (id, user_id, token_hash, user_agent, ip_address, created_at, last_used_at, expires_at, revoked_at)
                 VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)"
            }
            Database::Postgres(_) => {
                "INSERT INTO sessions (id, user_id, token_hash, user_agent, ip_address, created_at, last_used_at, expires_at, revoked_at)
                 VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)"
            }
        };

        db_execute!(
            &self.database,
            insert_sql,
            [
                &new.id,
                &new.user_id,
                &new.token_hash,
                new.user_agent.as_deref(),
                new.ip_address.as_deref(),
                new.created_at,
                new.last_used_at,
                new.expires_at,
                new.revoked_at,
            ]
        )?;

        Ok(self.get(&new.id).await?.ok_or(sqlx::Error::RowNotFound)?)
    }

    pub async fn get(&self, id: &str) -> DbResult<Option<Session>> {
        Ok(db_fetch_optional!(
            &self.database,
            Session,
            "SELECT id, user_id, token_hash, user_agent, CAST(ip_address AS TEXT) AS ip_address, created_at, last_used_at, expires_at, revoked_at
             FROM sessions WHERE id = ?",
            [id]
        )?)
    }

    pub async fn get_by_token_hash(&self, token_hash: &str) -> DbResult<Option<Session>> {
        Ok(db_fetch_optional!(
            &self.database,
            Session,
            "SELECT id, user_id, token_hash, user_agent, CAST(ip_address AS TEXT) AS ip_address, created_at, last_used_at, expires_at, revoked_at
             FROM sessions WHERE token_hash = ?",
            [token_hash]
        )?)
    }

    pub async fn list_for_user(&self, user_id: &str) -> DbResult<Vec<Session>> {
        Ok(db_fetch_all!(
            &self.database,
            Session,
            "SELECT id, user_id, token_hash, user_agent, CAST(ip_address AS TEXT) AS ip_address, created_at, last_used_at, expires_at, revoked_at
             FROM sessions
             WHERE user_id = ? AND revoked_at IS NULL AND expires_at > ?
             ORDER BY COALESCE(last_used_at, created_at) DESC, created_at DESC, id ASC",
            [user_id, now_utc()]
        )?)
    }

    pub async fn touch(&self, id: &str) -> DbResult<()> {
        let now = now_utc();
        let cutoff = now - chrono::Duration::minutes(1);
        db_execute!(
            &self.database,
            "UPDATE sessions SET last_used_at = ? WHERE id = ?
             AND (last_used_at IS NULL OR last_used_at <= ?) AND revoked_at IS NULL",
            [now, id, cutoff]
        )?;
        Ok(())
    }

    pub async fn revoke(&self, id: &str) -> DbResult<()> {
        db_execute!(
            &self.database,
            "UPDATE sessions SET revoked_at = ? WHERE id = ?",
            [now_utc(), id]
        )?;
        Ok(())
    }

    pub async fn revoke_by_token_hash(&self, token_hash: &str) -> DbResult<()> {
        db_execute!(
            &self.database,
            "UPDATE sessions SET revoked_at = ? WHERE token_hash = ? AND revoked_at IS NULL",
            [now_utc(), token_hash]
        )?;
        Ok(())
    }

    pub async fn revoke_for_user(&self, user_id: &str) -> DbResult<()> {
        db_execute!(
            &self.database,
            "UPDATE sessions SET revoked_at = ? WHERE user_id = ? AND revoked_at IS NULL",
            [now_utc(), user_id]
        )?;
        Ok(())
    }

    pub async fn delete_for_user(&self, user_id: &str) -> DbResult<()> {
        db_execute!(
            &self.database,
            "DELETE FROM sessions WHERE user_id = ?",
            [user_id]
        )?;
        Ok(())
    }

    pub async fn revoke_for_user_by_id(&self, user_id: &str, id: &str) -> DbResult<u64> {
        Ok(db_execute_rows!(
            &self.database,
            "UPDATE sessions SET revoked_at = ? WHERE user_id = ? AND id = ? AND revoked_at IS NULL",
            [now_utc(), user_id, id]
        )?)
    }

    pub async fn delete(&self, id: &str) -> DbResult<()> {
        db_execute!(&self.database, "DELETE FROM sessions WHERE id = ?", [id])?;
        Ok(())
    }
}

#[derive(Clone)]
pub struct DeviceTokenRepository {
    database: Database,
}

impl DeviceTokenRepository {
    pub fn new(database: Database) -> Self {
        Self { database }
    }

    pub async fn create(&self, new: &NewDeviceToken) -> DbResult<DeviceToken> {
        db_execute!(
            &self.database,
            "INSERT INTO device_tokens (id, user_id, name, token_hash, created_at, last_used_at, expires_at, revoked_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
            [
                &new.id,
                &new.user_id,
                &new.name,
                &new.token_hash,
                new.created_at,
                new.last_used_at,
                new.expires_at,
                new.revoked_at,
            ]
        )?;

        Ok(self.get(&new.id).await?.ok_or(sqlx::Error::RowNotFound)?)
    }

    pub async fn create_if_under_active_limit(
        &self,
        new: &NewDeviceToken,
        active_limit: i64,
    ) -> DbResult<Option<DeviceToken>> {
        let now = now_utc();
        let inserted = match &self.database {
            Database::Sqlite(pool) => sqlx::query(
                "INSERT INTO device_tokens (id, user_id, name, token_hash, created_at, last_used_at, expires_at, revoked_at)
                 SELECT ?, ?, ?, ?, ?, ?, ?, ?
                 WHERE (
                   SELECT COUNT(*) FROM device_tokens
                   WHERE user_id = ? AND revoked_at IS NULL
                     AND (expires_at IS NULL OR expires_at > ?)
                 ) < ?",
            )
            .bind(&new.id)
            .bind(&new.user_id)
            .bind(&new.name)
            .bind(&new.token_hash)
            .bind(new.created_at)
            .bind(new.last_used_at)
            .bind(new.expires_at)
            .bind(new.revoked_at)
            .bind(&new.user_id)
            .bind(now)
            .bind(active_limit)
            .execute(pool)
            .await?
            .rows_affected(),
            Database::Postgres(pool) => {
                let mut transaction = pool.begin().await?;
                sqlx::query("SELECT id FROM users WHERE id = $1 FOR UPDATE")
                    .bind(&new.user_id)
                    .execute(&mut *transaction)
                    .await?;
                let active = sqlx::query_as::<_, (i64,)>(
                    "SELECT COUNT(*) FROM device_tokens
                     WHERE user_id = $1 AND revoked_at IS NULL
                       AND (expires_at IS NULL OR expires_at > $2)",
                )
                .bind(&new.user_id)
                .bind(now)
                .fetch_one(&mut *transaction)
                .await?
                .0;
                if active >= active_limit {
                    return Ok(None);
                }
                sqlx::query(
                    "INSERT INTO device_tokens (id, user_id, name, token_hash, created_at, last_used_at, expires_at, revoked_at)
                     VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
                )
                .bind(&new.id)
                .bind(&new.user_id)
                .bind(&new.name)
                .bind(&new.token_hash)
                .bind(new.created_at)
                .bind(new.last_used_at)
                .bind(new.expires_at)
                .bind(new.revoked_at)
                .execute(&mut *transaction)
                .await?;
                transaction.commit().await?;
                1
            }
        };
        if inserted == 0 {
            return Ok(None);
        }
        self.get(&new.id).await
    }

    pub async fn get(&self, id: &str) -> DbResult<Option<DeviceToken>> {
        Ok(db_fetch_optional!(
            &self.database,
            DeviceToken,
            "SELECT id, user_id, name, token_hash, created_at, last_used_at, expires_at, revoked_at
             FROM device_tokens WHERE id = ?",
            [id]
        )?)
    }

    pub async fn get_by_token_hash(&self, token_hash: &str) -> DbResult<Option<DeviceToken>> {
        Ok(db_fetch_optional!(
            &self.database,
            DeviceToken,
            "SELECT id, user_id, name, token_hash, created_at, last_used_at, expires_at, revoked_at
             FROM device_tokens WHERE token_hash = ?",
            [token_hash]
        )?)
    }

    pub async fn list_for_user(&self, user_id: &str) -> DbResult<Vec<DeviceToken>> {
        Ok(db_fetch_all!(
            &self.database,
            DeviceToken,
            "SELECT id, user_id, name, token_hash, created_at, last_used_at, expires_at, revoked_at
             FROM device_tokens WHERE user_id = ? ORDER BY created_at DESC",
            [user_id]
        )?)
    }

    pub async fn count_active_for_user(&self, user_id: &str) -> DbResult<i64> {
        let now = now_utc();
        Ok(db_fetch_optional!(
            &self.database,
            (i64,),
            "SELECT COUNT(*) FROM device_tokens
             WHERE user_id = ? AND revoked_at IS NULL
               AND (expires_at IS NULL OR expires_at > ?)",
            [user_id, now]
        )?
        .map(|row| row.0)
        .unwrap_or_default())
    }

    pub async fn touch(&self, id: &str) -> DbResult<()> {
        let now = now_utc();
        let cutoff = now - chrono::Duration::minutes(1);
        db_execute!(
            &self.database,
            "UPDATE device_tokens SET last_used_at = ? WHERE id = ?
             AND (last_used_at IS NULL OR last_used_at <= ?) AND revoked_at IS NULL",
            [now, id, cutoff]
        )?;
        Ok(())
    }

    pub async fn revoke(&self, id: &str) -> DbResult<()> {
        db_execute!(
            &self.database,
            "UPDATE device_tokens SET revoked_at = ? WHERE id = ?",
            [now_utc(), id]
        )?;
        Ok(())
    }

    pub async fn revoke_for_user(&self, user_id: &str, id: &str) -> DbResult<u64> {
        Ok(db_execute_rows!(
            &self.database,
            "UPDATE device_tokens SET revoked_at = ? WHERE user_id = ? AND id = ? AND revoked_at IS NULL",
            [now_utc(), user_id, id]
        )?)
    }

    pub async fn revoke_all_for_user(&self, user_id: &str) -> DbResult<()> {
        db_execute!(
            &self.database,
            "UPDATE device_tokens SET revoked_at = ? WHERE user_id = ? AND revoked_at IS NULL",
            [now_utc(), user_id]
        )?;
        Ok(())
    }

    pub async fn delete_for_user(&self, user_id: &str) -> DbResult<()> {
        db_execute!(
            &self.database,
            "DELETE FROM device_tokens WHERE user_id = ?",
            [user_id]
        )?;
        Ok(())
    }

    pub async fn delete(&self, id: &str) -> DbResult<()> {
        db_execute!(
            &self.database,
            "DELETE FROM device_tokens WHERE id = ?",
            [id]
        )?;
        Ok(())
    }
}

#[derive(Clone)]
pub struct ClipRepository {
    database: Database,
}

impl ClipRepository {
    pub fn new(database: Database) -> Self {
        Self { database }
    }

    pub async fn create(&self, new: &NewClip) -> DbResult<Clip> {
        db_execute!(
            &self.database,
            "INSERT INTO clips (
               id, owner_user_id, client_clip_id, title, description, game_name, game_id, game_executable, source_type,
               recorded_at, uploaded_at, duration_ms, file_size_bytes, width, height, fps, container,
               video_codec, audio_codec, checksum_sha256, visibility, status, storage_backend, storage_key,
               poster_key, thumbnail_key, public_share_id, view_count, created_at, updated_at, deleted_at
             )
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            [
                &new.id,
                &new.owner_user_id,
                new.client_clip_id.as_deref(),
                &new.title,
                new.description.as_deref(),
                new.game_name.as_deref(),
                new.game_id.as_deref(),
                new.game_executable.as_deref(),
                new.source_type.as_deref(),
                new.recorded_at,
                new.uploaded_at,
                new.duration_ms,
                new.file_size_bytes,
                new.width,
                new.height,
                new.fps,
                new.container.as_deref(),
                new.video_codec.as_deref(),
                new.audio_codec.as_deref(),
                new.checksum_sha256.as_deref(),
                &new.visibility,
                &new.status,
                &new.storage_backend,
                new.storage_key.as_deref(),
                new.poster_key.as_deref(),
                new.thumbnail_key.as_deref(),
                new.public_share_id.as_deref(),
                new.view_count,
                new.created_at,
                new.updated_at,
                new.deleted_at,
            ]
        )?;

        Ok(self.get(&new.id).await?.ok_or(sqlx::Error::RowNotFound)?)
    }

    pub async fn get(&self, id: &str) -> DbResult<Option<Clip>> {
        Ok(db_fetch_optional!(
            &self.database,
            Clip,
            clip_select(" WHERE id = ?"),
            [id]
        )?)
    }

    pub async fn get_owned_ready(&self, owner_user_id: &str, id: &str) -> DbResult<Option<Clip>> {
        Ok(db_fetch_optional!(
            &self.database,
            Clip,
            clip_select(
                " WHERE owner_user_id = ? AND id = ? AND status = 'ready' AND deleted_at IS NULL"
            ),
            [owner_user_id, id]
        )?)
    }

    pub async fn get_owned_non_deleted(
        &self,
        owner_user_id: &str,
        id: &str,
    ) -> DbResult<Option<Clip>> {
        Ok(db_fetch_optional!(
            &self.database,
            Clip,
            clip_select(" WHERE owner_user_id = ? AND id = ? AND deleted_at IS NULL"),
            [owner_user_id, id]
        )?)
    }

    pub async fn list_owned_for_bulk(
        &self,
        owner_user_id: &str,
        ids: &[String],
        ready_only: bool,
    ) -> DbResult<Vec<Clip>> {
        if ids.is_empty() {
            return Ok(Vec::new());
        }

        match &self.database {
            Database::Sqlite(pool) => {
                let mut builder = QueryBuilder::<Sqlite>::new(CLIP_SELECT_SQL);
                push_bulk_clip_filters_sqlite(&mut builder, owner_user_id, ids, ready_only);
                Ok(builder.build_query_as::<Clip>().fetch_all(pool).await?)
            }
            Database::Postgres(pool) => {
                let mut builder = QueryBuilder::<Postgres>::new(CLIP_SELECT_SQL);
                push_bulk_clip_filters_postgres(&mut builder, owner_user_id, ids, ready_only);
                Ok(builder.build_query_as::<Clip>().fetch_all(pool).await?)
            }
        }
    }

    pub async fn get_by_owner_client_clip_id(
        &self,
        owner_user_id: &str,
        client_clip_id: &str,
    ) -> DbResult<Option<Clip>> {
        Ok(db_fetch_optional!(
            &self.database,
            Clip,
            clip_select(
                " WHERE owner_user_id = ? AND client_clip_id = ?
                    AND deleted_at IS NULL AND status <> 'deleted'"
            ),
            [owner_user_id, client_clip_id]
        )?)
    }

    pub async fn get_by_public_share_id(&self, public_share_id: &str) -> DbResult<Option<Clip>> {
        Ok(db_fetch_optional!(
            &self.database,
            Clip,
            clip_select(" WHERE public_share_id = ? AND status = 'ready' AND deleted_at IS NULL
                    AND visibility IN ('public','unlisted')
                    AND EXISTS (SELECT 1 FROM users WHERE users.id = clips.owner_user_id AND users.is_disabled = FALSE)"),
            [public_share_id]
        )?)
    }

    pub async fn list_for_owner(&self, params: &ClipListParams) -> DbResult<Vec<Clip>> {
        self.list_for_owner_segment(params, None).await
    }

    pub async fn list_for_owner_after(
        &self,
        params: &ClipListParams,
        cursor: Option<&ClipCursor>,
    ) -> DbResult<Vec<Clip>> {
        let mut params = params.clone();
        if cursor.is_some() {
            params.offset = 0;
        }
        let mut rows = self.list_for_owner_segment(&params, cursor).await?;
        if let Some(cursor) = cursor {
            if cursor.has_null_tail() && rows.len() < params.limit as usize {
                params.limit -= rows.len() as i64;
                params.offset = 0;
                rows.extend(
                    self.list_for_owner_segment(&params, Some(&cursor.null_start()))
                        .await?,
                );
            }
        }
        Ok(rows)
    }

    async fn list_for_owner_segment(
        &self,
        params: &ClipListParams,
        cursor: Option<&ClipCursor>,
    ) -> DbResult<Vec<Clip>> {
        let started = std::time::Instant::now();
        let result: DbResult<Vec<Clip>> = async {
            match &self.database {
                Database::Sqlite(pool) => {
                    let mut builder = QueryBuilder::<Sqlite>::new(CLIP_SELECT_SQL);
                    push_clip_list_filters_sqlite(&mut builder, params);
                    if let Some(cursor) = cursor {
                        push_cursor_sqlite(&mut builder, cursor);
                    }
                    builder.push(if cursor.is_some() {
                        clip_cursor_order_by(params.sort, self.database.kind())
                    } else {
                        clip_order_by(params.sort, self.database.kind())
                    });
                    builder.push(" LIMIT ");
                    builder.push_bind(params.limit);
                    builder.push(" OFFSET ");
                    builder.push_bind(params.offset);
                    Ok(builder.build_query_as::<Clip>().fetch_all(pool).await?)
                }
                Database::Postgres(pool) => {
                    let mut builder = QueryBuilder::<Postgres>::new(CLIP_SELECT_SQL);
                    push_clip_list_filters_postgres(&mut builder, params);
                    if let Some(cursor) = cursor {
                        push_cursor_postgres(&mut builder, cursor);
                    }
                    builder.push(if cursor.is_some() {
                        clip_cursor_order_by(params.sort, self.database.kind())
                    } else {
                        clip_order_by(params.sort, self.database.kind())
                    });
                    builder.push(" LIMIT ");
                    builder.push_bind(params.limit);
                    builder.push(" OFFSET ");
                    builder.push_bind(params.offset);
                    Ok(builder.build_query_as::<Clip>().fetch_all(pool).await?)
                }
            }
        }
        .await;
        tracing::debug!(event = "db.query", operation = "list_for_owner", backend = ?self.database.kind(),
            duration_us = started.elapsed().as_micros() as u64, success = result.is_ok());
        result
    }

    pub async fn stats_for_owner(&self, params: &ClipListParams) -> DbResult<ClipListStats> {
        let started = std::time::Instant::now();
        let result: DbResult<ClipListStats> = async {
            let row = match &self.database {
                Database::Sqlite(pool) => {
                    let mut builder = QueryBuilder::<Sqlite>::new(
                    "SELECT COUNT(*), CAST(COALESCE(SUM(file_size_bytes), 0) AS BIGINT) FROM clips",
                );
                    push_clip_list_filters_sqlite(&mut builder, params);
                    builder
                        .build_query_as::<(i64, i64)>()
                        .fetch_one(pool)
                        .await?
                }
                Database::Postgres(pool) => {
                    let mut builder = QueryBuilder::<Postgres>::new(
                    "SELECT COUNT(*), CAST(COALESCE(SUM(file_size_bytes), 0) AS BIGINT) FROM clips",
                );
                    push_clip_list_filters_postgres(&mut builder, params);
                    builder
                        .build_query_as::<(i64, i64)>()
                        .fetch_one(pool)
                        .await?
                }
            };
            Ok(ClipListStats {
                total: row.0,
                total_size_bytes: row.1,
            })
        }
        .await;
        tracing::debug!(event = "db.query", operation = "stats_for_owner", backend = ?self.database.kind(),
            duration_us = started.elapsed().as_micros() as u64, success = result.is_ok());
        result
    }

    pub async fn list_public(&self, params: &PublicClipListParams) -> DbResult<Vec<Clip>> {
        self.list_public_segment(params, None).await
    }

    pub async fn list_public_after(
        &self,
        params: &PublicClipListParams,
        cursor: Option<&ClipCursor>,
    ) -> DbResult<Vec<Clip>> {
        let mut params = params.clone();
        if cursor.is_some() {
            params.offset = 0;
        }
        let mut rows = self.list_public_segment(&params, cursor).await?;
        if let Some(cursor) = cursor {
            if cursor.has_null_tail() && rows.len() < params.limit as usize {
                params.limit -= rows.len() as i64;
                params.offset = 0;
                rows.extend(
                    self.list_public_segment(&params, Some(&cursor.null_start()))
                        .await?,
                );
            }
        }
        Ok(rows)
    }

    async fn list_public_segment(
        &self,
        params: &PublicClipListParams,
        cursor: Option<&ClipCursor>,
    ) -> DbResult<Vec<Clip>> {
        let started = std::time::Instant::now();
        let result: DbResult<Vec<Clip>> = async {
            match &self.database {
                Database::Sqlite(pool) => {
                    let mut builder = QueryBuilder::<Sqlite>::new(CLIP_SELECT_SQL);
                    push_public_clip_list_filters_sqlite(&mut builder, params);
                    if let Some(cursor) = cursor {
                        push_cursor_sqlite(&mut builder, cursor);
                    }
                    builder.push(if cursor.is_some() {
                        clip_cursor_order_by(params.sort, self.database.kind())
                    } else {
                        clip_order_by(params.sort, self.database.kind())
                    });
                    builder.push(" LIMIT ");
                    builder.push_bind(params.limit);
                    builder.push(" OFFSET ");
                    builder.push_bind(params.offset);
                    Ok(builder.build_query_as::<Clip>().fetch_all(pool).await?)
                }
                Database::Postgres(pool) => {
                    let mut builder = QueryBuilder::<Postgres>::new(CLIP_SELECT_SQL);
                    push_public_clip_list_filters_postgres(&mut builder, params);
                    if let Some(cursor) = cursor {
                        push_cursor_postgres(&mut builder, cursor);
                    }
                    builder.push(if cursor.is_some() {
                        clip_cursor_order_by(params.sort, self.database.kind())
                    } else {
                        clip_order_by(params.sort, self.database.kind())
                    });
                    builder.push(" LIMIT ");
                    builder.push_bind(params.limit);
                    builder.push(" OFFSET ");
                    builder.push_bind(params.offset);
                    Ok(builder.build_query_as::<Clip>().fetch_all(pool).await?)
                }
            }
        }
        .await;
        tracing::debug!(event = "db.query", operation = "list_public", backend = ?self.database.kind(),
            duration_us = started.elapsed().as_micros() as u64, success = result.is_ok());
        result
    }

    pub async fn list_public_games(&self) -> DbResult<Vec<PublicGameSummary>> {
        let rows = db_fetch_all!(
            &self.database,
            (String, String, i64),
            "SELECT category.id, category.display_name, CAST(COUNT(*) AS BIGINT) AS clip_count
             FROM clips clip
             JOIN game_category_names category_name
               ON LOWER(category_name.reported_name) = LOWER(clip.game_name)
             JOIN game_categories category ON category.id = category_name.category_id
             WHERE clip.visibility = 'public'
               AND clip.status = 'ready'
               AND clip.deleted_at IS NULL
               AND clip.public_share_id IS NOT NULL
               AND EXISTS (SELECT 1 FROM users WHERE users.id = clip.owner_user_id AND users.is_disabled = FALSE)
             GROUP BY category.id, category.display_name
             ORDER BY LOWER(category.display_name) ASC, category.display_name ASC, category.id ASC",
            []
        )?;
        Ok(rows
            .into_iter()
            .map(
                |(category_id, display_name, clip_count)| PublicGameSummary {
                    category_id,
                    display_name,
                    clip_count,
                },
            )
            .collect())
    }

    pub async fn list_game_names(&self) -> DbResult<Vec<GameNameSummary>> {
        let rows = db_fetch_all!(
            &self.database,
            (String, i64),
            "SELECT MIN(game_name), CAST(COUNT(*) AS BIGINT) AS clip_count
             FROM clips
             WHERE game_name IS NOT NULL AND TRIM(game_name) <> ''
               AND deleted_at IS NULL AND status <> 'deleted'
             GROUP BY LOWER(game_name)
             ORDER BY LOWER(MIN(game_name)) ASC, MIN(game_name) ASC",
            []
        )?;
        Ok(rows
            .into_iter()
            .map(|(game_name, clip_count)| GameNameSummary {
                game_name,
                clip_count,
            })
            .collect())
    }

    pub async fn count_public_for_owner(&self, owner_user_id: &str) -> DbResult<i64> {
        Ok(db_fetch_optional!(
            &self.database,
            (i64,),
            "SELECT CAST(COUNT(*) AS BIGINT)
             FROM clips
             WHERE visibility = 'public'
               AND status = 'ready'
               AND deleted_at IS NULL
               AND public_share_id IS NOT NULL
               AND owner_user_id = ?
               AND EXISTS (SELECT 1 FROM users WHERE users.id = clips.owner_user_id AND users.is_disabled = FALSE)",
            [owner_user_id]
        )?
        .map(|row| row.0)
        .unwrap_or_default())
    }

    pub async fn increment_view_count(&self, id: &str) -> DbResult<i64> {
        let row = db_fetch_optional!(
            &self.database,
            (i64,),
            "UPDATE clips
             SET view_count = view_count + 1
             WHERE id = ?
             RETURNING view_count",
            [id]
        )?;
        Ok(row.map(|row| row.0).unwrap_or_default())
    }

    pub async fn list_ready_with_storage_key_after(
        &self,
        after_id: &str,
        limit: i64,
    ) -> DbResult<Vec<Clip>> {
        Ok(db_fetch_all!(&self.database, Clip, clip_select(" WHERE status = 'ready' AND deleted_at IS NULL AND storage_key IS NOT NULL AND id > ? ORDER BY id ASC LIMIT ?"), [after_id, limit])?)
    }

    pub async fn list_ready_with_storage_key(&self, limit: i64) -> DbResult<Vec<Clip>> {
        Ok(db_fetch_all!(
            &self.database,
            Clip,
            clip_select(
                " WHERE status = 'ready' AND deleted_at IS NULL AND storage_key IS NOT NULL
                    ORDER BY updated_at ASC, id ASC LIMIT ?"
            ),
            [limit]
        )?)
    }

    pub async fn list_deleted_after(&self, after_id: &str, limit: i64) -> DbResult<Vec<Clip>> {
        Ok(db_fetch_all!(&self.database, Clip, clip_select(" WHERE (status = 'deleted' OR deleted_at IS NOT NULL) AND id > ? ORDER BY id ASC LIMIT ?"), [after_id, limit])?)
    }

    pub async fn list_failed_with_reserved_storage_after(
        &self,
        after_id: &str,
        limit: i64,
    ) -> DbResult<Vec<Clip>> {
        Ok(db_fetch_all!(&self.database, Clip, clip_select(" WHERE status = 'failed' AND deleted_at IS NULL AND COALESCE(quota_bytes, file_size_bytes, 0) > 0 AND id > ? AND NOT EXISTS (SELECT 1 FROM jobs WHERE target_type = 'clip' AND target_id = clips.id AND status = 'running') ORDER BY id ASC LIMIT ?"), [after_id, limit])?)
    }

    pub async fn list_ready_sources_after(&self, after: &str, limit: i64) -> DbResult<Vec<Clip>> {
        Ok(db_fetch_all!(
            &self.database,
            Clip,
            clip_select(
                " WHERE status = 'ready' AND deleted_at IS NULL AND storage_key IS NOT NULL
                AND id > ? ORDER BY id ASC LIMIT ?"
            ),
            [after, limit]
        )?)
    }

    /// Oldest ready clip whose source has never been through optimization.
    pub async fn next_unoptimized_ready_source(&self) -> DbResult<Option<Clip>> {
        Ok(db_fetch_optional!(
            &self.database,
            Clip,
            clip_select(" WHERE status = 'ready' AND deleted_at IS NULL AND storage_key IS NOT NULL
                AND NOT EXISTS (
                  SELECT 1 FROM clip_video_optimizations WHERE clip_video_optimizations.clip_id = clips.id
                ) ORDER BY id ASC LIMIT 1"),
            []
        )?)
    }

    /// Records the final optimization outcome; a clip that no longer exists records nothing.
    pub async fn record_video_optimization(&self, id: &str, outcome: &str) -> DbResult<()> {
        db_execute!(
            &self.database,
            RECORD_VIDEO_OPTIMIZATION_SQL,
            [outcome, now_utc(), id]
        )?;
        Ok(())
    }

    pub async fn video_optimization_outcome(&self, id: &str) -> DbResult<Option<String>> {
        Ok(db_fetch_optional!(
            &self.database,
            (String,),
            "SELECT outcome FROM clip_video_optimizations WHERE clip_id = ?",
            [id]
        )?
        .map(|row| row.0))
    }

    pub async fn storage_key_is_referenced(&self, key: &str) -> DbResult<bool> {
        Ok(db_fetch_optional!(
            &self.database,
            (i64,),
            "SELECT CAST(1 AS BIGINT) FROM clips WHERE deleted_at IS NULL AND status <> 'deleted'
             AND (status <> 'failed' OR EXISTS (SELECT 1 FROM upload_sessions WHERE upload_sessions.clip_id = clips.id AND upload_sessions.failure_reason = 'ready clip source object is missing'))
             AND (storage_key = ? OR poster_key = ? OR thumbnail_key = ?) LIMIT 1",
            [key, key, key]
        )?
        .is_some())
    }

    pub async fn list_deleted(&self, limit: i64) -> DbResult<Vec<Clip>> {
        Ok(db_fetch_all!(
            &self.database,
            Clip,
            clip_select(
                " WHERE status = 'deleted' OR deleted_at IS NOT NULL
                    ORDER BY COALESCE(deleted_at, updated_at) ASC, id ASC LIMIT ?"
            ),
            [limit]
        )?)
    }

    pub async fn list_active_storage_references(&self) -> DbResult<Vec<String>> {
        let rows = db_fetch_all!(
            &self.database,
            (String,),
            "SELECT storage_key FROM clips
             WHERE deleted_at IS NULL AND status NOT IN ('deleted', 'failed') AND storage_key IS NOT NULL
             UNION
             SELECT poster_key FROM clips
             WHERE deleted_at IS NULL AND status NOT IN ('deleted', 'failed') AND poster_key IS NOT NULL
             UNION
             SELECT thumbnail_key FROM clips
             WHERE deleted_at IS NULL AND status NOT IN ('deleted', 'failed') AND thumbnail_key IS NOT NULL",
            []
        )?;
        Ok(rows.into_iter().map(|row| row.0).collect())
    }

    pub async fn count_non_deleted(&self) -> DbResult<i64> {
        Ok(db_fetch_optional!(
            &self.database,
            (i64,),
            "SELECT COUNT(*) FROM clips WHERE deleted_at IS NULL AND status <> 'deleted'",
            []
        )?
        .map(|row| row.0)
        .unwrap_or_default())
    }

    pub async fn total_storage_bytes(&self) -> DbResult<i64> {
        Ok(db_fetch_optional!(
            &self.database,
            (i64,),
            "SELECT CAST(COALESCE(SUM(COALESCE(quota_bytes, file_size_bytes)), 0) AS BIGINT)
             FROM clips",
            []
        )?
        .map(|row| row.0)
        .unwrap_or_default())
    }

    pub async fn active_storage_bytes_for_owner(&self, owner_user_id: &str) -> DbResult<i64> {
        // Failed uploads retain their reservation until cleanup confirms their
        // storage is gone. Keep file_size_bytes intact for retry diagnostics.
        Ok(db_fetch_optional!(
            &self.database,
            (i64,),
            "SELECT CAST(COALESCE(SUM(COALESCE(quota_bytes, file_size_bytes)), 0) AS BIGINT)
             FROM clips
             WHERE owner_user_id = ?",
            [owner_user_id]
        )?
        .map(|row| row.0)
        .unwrap_or_default())
    }

    pub async fn active_storage_bytes_by_owner(&self) -> DbResult<Vec<(String, i64)>> {
        Ok(db_fetch_all!(
            &self.database,
            (String, i64),
            "SELECT owner_user_id, CAST(COALESCE(SUM(COALESCE(quota_bytes, file_size_bytes)), 0) AS BIGINT)
             FROM clips
             GROUP BY owner_user_id
             ORDER BY owner_user_id ASC",
            []
        )?)
    }

    pub async fn update_status(&self, id: &str, status: &str) -> DbResult<()> {
        db_execute!(
            &self.database,
            "UPDATE clips SET status = ?, updated_at = ? WHERE id = ?",
            [status, now_utc(), id]
        )?;
        Ok(())
    }

    pub async fn reserve_storage_bytes(&self, id: &str, size_bytes: i64) -> DbResult<()> {
        db_execute!(
            &self.database,
            "UPDATE clips SET file_size_bytes = CASE WHEN COALESCE(file_size_bytes, 0) < ? THEN ? ELSE file_size_bytes END, quota_bytes = NULL, updated_at = ? WHERE id = ?",
            [size_bytes, size_bytes, now_utc(), id]
        )?;
        Ok(())
    }

    /// Call only after both objects and multipart bytes have been cleaned.
    pub async fn release_failed_storage_reservation(&self, id: &str) -> DbResult<()> {
        db_execute!(&self.database,
            "UPDATE clips SET quota_bytes = 0 WHERE id = ? AND status = 'failed' AND deleted_at IS NULL", [id])?;
        Ok(())
    }

    pub async fn mark_uploaded_processing(&self, id: &str) -> DbResult<bool> {
        let now = now_utc();
        let rows = db_execute_rows!(
            &self.database,
            "UPDATE clips
             SET status = 'processing', uploaded_at = COALESCE(uploaded_at, ?), updated_at = ?
             WHERE id = ? AND deleted_at IS NULL AND status IN ('created','uploading','processing')",
            [now, now, id]
        )?;
        Ok(rows > 0)
    }

    pub async fn mark_ready(&self, id: &str) -> DbResult<bool> {
        let rows = db_execute_rows!(
            &self.database,
            "UPDATE clips
             SET status = 'ready', quota_bytes = NULL, updated_at = ?
             WHERE id = ? AND deleted_at IS NULL AND status IN ('processing','ready')",
            [now_utc(), id]
        )?;
        Ok(rows > 0)
    }

    pub async fn mark_failed(&self, id: &str) -> DbResult<bool> {
        let rows = db_execute_rows!(
            &self.database,
            "UPDATE clips
             SET status = 'failed', updated_at = ?
             WHERE id = ? AND deleted_at IS NULL AND status <> 'deleted'",
            [now_utc(), id]
        )?;
        Ok(rows > 0)
    }

    pub async fn set_visibility(
        &self,
        owner_user_id: &str,
        id: &str,
        visibility: &str,
        generate_share_id: fn() -> String,
    ) -> DbResult<Option<Clip>> {
        let fresh_id = (visibility != "private").then(generate_share_id);
        Ok(db_fetch_optional!(
            &self.database,
            Clip,
            update_visibility_sql!("*"),
            [
                visibility,
                visibility,
                fresh_id,
                now_utc(),
                id,
                owner_user_id
            ]
        )?)
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn update_metadata(
        &self,
        id: &str,
        title: &str,
        description: Option<&str>,
        game_id: Option<&str>,
        game_executable: Option<&str>,
        source_type: Option<&str>,
        recorded_at: Option<DateTime<Utc>>,
        duration_ms: Option<i64>,
    ) -> DbResult<()> {
        db_execute!(
            &self.database,
            "UPDATE clips
             SET title = ?, description = ?, game_id = ?, game_executable = ?,
                 source_type = ?, recorded_at = ?, duration_ms = ?, updated_at = ?
             WHERE id = ? AND deleted_at IS NULL AND status <> 'deleted'",
            [
                title,
                description,
                game_id,
                game_executable,
                source_type,
                recorded_at,
                duration_ms,
                now_utc(),
                id
            ]
        )?;
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn update_probe_metadata(
        &self,
        id: &str,
        duration_ms: Option<i64>,
        width: Option<i64>,
        height: Option<i64>,
        fps: Option<f64>,
        video_codec: Option<&str>,
        audio_codec: Option<&str>,
    ) -> DbResult<()> {
        db_execute!(
            &self.database,
            "UPDATE clips
             SET duration_ms = ?, width = ?, height = ?, fps = ?,
                 video_codec = ?, audio_codec = ?, updated_at = ?
             WHERE id = ? AND deleted_at IS NULL AND status <> 'deleted'",
            [
                duration_ms,
                width,
                height,
                fps,
                video_codec,
                audio_codec,
                now_utc(),
                id,
            ]
        )?;
        Ok(())
    }

    pub async fn set_media_artifact_keys(
        &self,
        id: &str,
        poster_key: Option<&str>,
        thumbnail_key: Option<&str>,
    ) -> DbResult<()> {
        db_execute!(
            &self.database,
            "UPDATE clips
             SET poster_key = COALESCE(?, poster_key),
                 thumbnail_key = COALESCE(?, thumbnail_key),
                 updated_at = ?
             WHERE id = ? AND deleted_at IS NULL AND status <> 'deleted'",
            [poster_key, thumbnail_key, now_utc(), id]
        )?;
        Ok(())
    }

    pub async fn soft_delete(&self, id: &str) -> DbResult<()> {
        let now = now_utc();
        db_execute!(
            &self.database,
            "UPDATE clips SET status = 'deleted', deleted_at = ?, updated_at = ? WHERE id = ?",
            [now, now, id]
        )?;
        Ok(())
    }

    pub async fn delete(&self, id: &str) -> DbResult<()> {
        db_execute!(&self.database, "DELETE FROM clips WHERE id = ?", [id])?;
        Ok(())
    }

    pub async fn list_all_for_owner(&self, owner_user_id: &str) -> DbResult<Vec<Clip>> {
        Ok(db_fetch_all!(
            &self.database,
            Clip,
            "SELECT
               id, owner_user_id, client_clip_id, title, description, game_name, game_id, game_executable, source_type,
               recorded_at, uploaded_at, duration_ms, file_size_bytes, width, height, fps, container,
               video_codec, audio_codec, checksum_sha256, visibility, status, storage_backend, storage_key,
               poster_key, thumbnail_key, public_share_id, view_count, created_at, updated_at, deleted_at
             FROM clips
             WHERE owner_user_id = ?
             ORDER BY id ASC",
            [owner_user_id]
        )?)
    }
}

pub(crate) const UPDATE_SOURCE_METADATA_SQL: &str = "UPDATE clips
  SET file_size_bytes = ?,
      checksum_sha256 = ?,
      container = COALESCE(?, container),
      duration_ms = COALESCE(?, duration_ms),
      width = COALESCE(?, width),
      height = COALESCE(?, height),
      fps = COALESCE(?, fps),
      video_codec = COALESCE(?, video_codec),
      audio_codec = COALESCE(?, audio_codec),
      updated_at = ?
  WHERE id = ? AND deleted_at IS NULL AND status <> 'deleted'";

pub(crate) const RECORD_VIDEO_OPTIMIZATION_SQL: &str =
    "INSERT INTO clip_video_optimizations (clip_id, outcome, completed_at)
  SELECT id, ?, ? FROM clips WHERE id = ?
  ON CONFLICT(clip_id) DO UPDATE SET
    outcome = excluded.outcome, completed_at = excluded.completed_at";

const CLIP_SELECT_SQL: &str = "SELECT
  id, owner_user_id, client_clip_id, title, description, game_name, game_id, game_executable, source_type,
  recorded_at, uploaded_at, duration_ms, file_size_bytes, width, height, fps, container,
  video_codec, audio_codec, checksum_sha256, visibility, status, storage_backend, storage_key,
  poster_key, thumbnail_key, public_share_id, view_count, created_at, updated_at, deleted_at
  FROM clips";

/// `CLIP_SELECT_SQL` followed by a fixed clause. The tail is `&'static str`, so
/// no runtime value can reach the SQL text; values go through binds.
fn clip_select(tail: &'static str) -> sqlx::AssertSqlSafe<String> {
    sqlx::AssertSqlSafe(format!("{CLIP_SELECT_SQL}{tail}"))
}

fn push_clip_list_filters_sqlite(builder: &mut QueryBuilder<Sqlite>, params: &ClipListParams) {
    builder.push(" WHERE owner_user_id = ");
    builder.push_bind(params.owner_user_id.clone());
    builder.push(" AND deleted_at IS NULL");
    push_clip_status_filter_sqlite(builder, params);
    push_clip_optional_filters_sqlite(builder, params);
}

fn push_clip_list_filters_postgres(builder: &mut QueryBuilder<Postgres>, params: &ClipListParams) {
    builder.push(" WHERE owner_user_id = ");
    builder.push_bind(params.owner_user_id.clone());
    builder.push(" AND deleted_at IS NULL");
    push_clip_status_filter_postgres(builder, params);
    push_clip_optional_filters_postgres(builder, params);
}

fn push_public_clip_list_filters_sqlite(
    builder: &mut QueryBuilder<Sqlite>,
    params: &PublicClipListParams,
) {
    builder.push(
        " WHERE visibility = 'public'
          AND status = 'ready'
          AND deleted_at IS NULL
          AND public_share_id IS NOT NULL
          AND EXISTS (SELECT 1 FROM users WHERE users.id = clips.owner_user_id AND users.is_disabled = FALSE)",
    );
    if let Some(owner_user_id) = &params.owner_user_id {
        builder.push(" AND owner_user_id = ");
        builder.push_bind(owner_user_id.clone());
    }
    push_public_clip_optional_filters_sqlite(builder, params);
}

fn push_public_clip_list_filters_postgres(
    builder: &mut QueryBuilder<Postgres>,
    params: &PublicClipListParams,
) {
    builder.push(
        " WHERE visibility = 'public'
          AND status = 'ready'
          AND deleted_at IS NULL
          AND public_share_id IS NOT NULL
          AND EXISTS (SELECT 1 FROM users WHERE users.id = clips.owner_user_id AND users.is_disabled = FALSE)",
    );
    if let Some(owner_user_id) = &params.owner_user_id {
        builder.push(" AND owner_user_id = ");
        builder.push_bind(owner_user_id.clone());
    }
    push_public_clip_optional_filters_postgres(builder, params);
}

fn push_bulk_clip_filters_sqlite(
    builder: &mut QueryBuilder<Sqlite>,
    owner_user_id: &str,
    ids: &[String],
    ready_only: bool,
) {
    builder.push(" WHERE owner_user_id = ");
    builder.push_bind(owner_user_id.to_string());
    builder.push(" AND deleted_at IS NULL AND id IN (");
    let mut separated = builder.separated(", ");
    for id in ids {
        separated.push_bind(id.clone());
    }
    separated.push_unseparated(")");
    if ready_only {
        builder.push(" AND status = 'ready'");
    }
}

fn push_bulk_clip_filters_postgres(
    builder: &mut QueryBuilder<Postgres>,
    owner_user_id: &str,
    ids: &[String],
    ready_only: bool,
) {
    builder.push(" WHERE owner_user_id = ");
    builder.push_bind(owner_user_id.to_string());
    builder.push(" AND deleted_at IS NULL AND id IN (");
    let mut separated = builder.separated(", ");
    for id in ids {
        separated.push_bind(id.clone());
    }
    separated.push_unseparated(")");
    if ready_only {
        builder.push(" AND status = 'ready'");
    }
}

fn push_clip_status_filter_sqlite(builder: &mut QueryBuilder<Sqlite>, params: &ClipListParams) {
    if let Some(status) = &params.status {
        builder.push(" AND status = ");
        builder.push_bind(status.clone());
    } else {
        builder.push(" AND status <> 'deleted'");
    }
}

fn push_clip_status_filter_postgres(builder: &mut QueryBuilder<Postgres>, params: &ClipListParams) {
    if let Some(status) = &params.status {
        builder.push(" AND status = ");
        builder.push_bind(status.clone());
    } else {
        builder.push(" AND status <> 'deleted'");
    }
}

fn push_clip_optional_filters_sqlite(builder: &mut QueryBuilder<Sqlite>, params: &ClipListParams) {
    if let Some(game) = &params.game {
        builder.push(" AND (game_id = ");
        builder.push_bind(game.clone());
        builder.push(" OR game_name = ");
        builder.push_bind(game.clone());
        builder.push(")");
    }
    if let Some(category_id) = &params.game_category_id {
        builder.push(" AND EXISTS (SELECT 1 FROM game_category_names category_name WHERE category_name.category_id = ");
        builder.push_bind(category_id.clone());
        builder.push(" AND LOWER(category_name.reported_name) = LOWER(game_name))");
    }
    if let Some(source_type) = &params.source_type {
        builder.push(" AND source_type = ");
        builder.push_bind(source_type.clone());
    }
    if let Some(visibility) = &params.visibility {
        builder.push(" AND visibility = ");
        builder.push_bind(visibility.clone());
    }
    if let Some(from) = params.from {
        builder.push(" AND COALESCE(recorded_at, uploaded_at, created_at) >= ");
        builder.push_bind(from);
    }
    if let Some(to) = params.to {
        builder.push(" AND COALESCE(recorded_at, uploaded_at, created_at) <= ");
        builder.push_bind(to);
    }
    if let Some(min_duration_ms) = params.min_duration_ms {
        builder.push(" AND duration_ms >= ");
        builder.push_bind(min_duration_ms);
    }
    if let Some(max_duration_ms) = params.max_duration_ms {
        builder.push(" AND duration_ms <= ");
        builder.push_bind(max_duration_ms);
    }
    if let Some(min_size_bytes) = params.min_size_bytes {
        builder.push(" AND file_size_bytes >= ");
        builder.push_bind(min_size_bytes);
    }
    if let Some(max_size_bytes) = params.max_size_bytes {
        builder.push(" AND file_size_bytes <= ");
        builder.push_bind(max_size_bytes);
    }
    if let Some(query) = &params.query {
        let pattern = escaped_like_pattern(query);
        push_sqlite_search_candidates(builder, query, &pattern);
        builder.push(" AND (LOWER(title) LIKE ");
        builder.push_bind(pattern.clone());
        builder.push(" ESCAPE '\\' OR LOWER(COALESCE(game_name, '')) LIKE ");
        builder.push_bind(pattern.clone());
        builder.push(" ESCAPE '\\' OR LOWER(COALESCE(game_id, '')) LIKE ");
        builder.push_bind(pattern.clone());
        builder.push(" ESCAPE '\\' OR EXISTS (SELECT 1 FROM game_category_names search_name JOIN game_categories search_category ON search_category.id = search_name.category_id WHERE LOWER(search_name.reported_name) = LOWER(game_name) AND LOWER(search_category.display_name) LIKE ");
        builder.push_bind(pattern);
        builder.push(" ESCAPE '\\'))");
    }
}

fn push_clip_optional_filters_postgres(
    builder: &mut QueryBuilder<Postgres>,
    params: &ClipListParams,
) {
    if let Some(game) = &params.game {
        builder.push(" AND (game_id = ");
        builder.push_bind(game.clone());
        builder.push(" OR game_name = ");
        builder.push_bind(game.clone());
        builder.push(")");
    }
    if let Some(category_id) = &params.game_category_id {
        builder.push(" AND EXISTS (SELECT 1 FROM game_category_names category_name WHERE category_name.category_id = ");
        builder.push_bind(category_id.clone());
        builder.push(" AND LOWER(category_name.reported_name) = LOWER(game_name))");
    }
    if let Some(source_type) = &params.source_type {
        builder.push(" AND source_type = ");
        builder.push_bind(source_type.clone());
    }
    if let Some(visibility) = &params.visibility {
        builder.push(" AND visibility = ");
        builder.push_bind(visibility.clone());
    }
    if let Some(from) = params.from {
        builder.push(" AND COALESCE(recorded_at, uploaded_at, created_at) >= ");
        builder.push_bind(from);
    }
    if let Some(to) = params.to {
        builder.push(" AND COALESCE(recorded_at, uploaded_at, created_at) <= ");
        builder.push_bind(to);
    }
    if let Some(min_duration_ms) = params.min_duration_ms {
        builder.push(" AND duration_ms >= ");
        builder.push_bind(min_duration_ms);
    }
    if let Some(max_duration_ms) = params.max_duration_ms {
        builder.push(" AND duration_ms <= ");
        builder.push_bind(max_duration_ms);
    }
    if let Some(min_size_bytes) = params.min_size_bytes {
        builder.push(" AND file_size_bytes >= ");
        builder.push_bind(min_size_bytes);
    }
    if let Some(max_size_bytes) = params.max_size_bytes {
        builder.push(" AND file_size_bytes <= ");
        builder.push_bind(max_size_bytes);
    }
    if let Some(query) = &params.query {
        let pattern = escaped_like_pattern(query);
        builder.push(" AND clips.id IN (SELECT search_clip.id FROM clips search_clip WHERE LOWER(search_clip.title) LIKE ");
        builder.push_bind(pattern.clone());
        builder.push(" ESCAPE '\\' OR LOWER(COALESCE(search_clip.game_name, '')) LIKE ");
        builder.push_bind(pattern.clone());
        builder.push(" ESCAPE '\\' OR LOWER(COALESCE(search_clip.game_id, '')) LIKE ");
        builder.push_bind(pattern.clone());
        builder.push(" ESCAPE '\\' UNION SELECT category_clip.id FROM game_categories candidate_category
            JOIN game_category_names candidate_name ON candidate_name.category_id = candidate_category.id
            JOIN clips category_clip ON LOWER(category_clip.game_name) = LOWER(candidate_name.reported_name)
            WHERE LOWER(candidate_category.display_name) LIKE ");
        builder.push_bind(pattern);
        builder.push(" ESCAPE '\\')");
    }
}

fn push_public_clip_optional_filters_sqlite(
    builder: &mut QueryBuilder<Sqlite>,
    params: &PublicClipListParams,
) {
    if let Some(game) = &params.game {
        builder.push(" AND (game_id = ");
        builder.push_bind(game.clone());
        builder.push(" OR game_name = ");
        builder.push_bind(game.clone());
        builder.push(")");
    }
    if let Some(category_id) = &params.game_category_id {
        builder.push(" AND EXISTS (SELECT 1 FROM game_category_names category_name WHERE category_name.category_id = ");
        builder.push_bind(category_id.clone());
        builder.push(" AND LOWER(category_name.reported_name) = LOWER(game_name))");
    }
    if let Some(query) = &params.query {
        let pattern = escaped_like_pattern(query);
        push_sqlite_search_candidates(builder, query, &pattern);
        builder.push(" AND (LOWER(title) LIKE ");
        builder.push_bind(pattern.clone());
        builder.push(" ESCAPE '\\' OR LOWER(COALESCE(game_name, '')) LIKE ");
        builder.push_bind(pattern.clone());
        builder.push(" ESCAPE '\\' OR LOWER(COALESCE(game_id, '')) LIKE ");
        builder.push_bind(pattern.clone());
        builder.push(" ESCAPE '\\' OR EXISTS (SELECT 1 FROM game_category_names search_name JOIN game_categories search_category ON search_category.id = search_name.category_id WHERE LOWER(search_name.reported_name) = LOWER(game_name) AND LOWER(search_category.display_name) LIKE ");
        builder.push_bind(pattern);
        builder.push(" ESCAPE '\\'))");
    }
}

fn push_public_clip_optional_filters_postgres(
    builder: &mut QueryBuilder<Postgres>,
    params: &PublicClipListParams,
) {
    if let Some(game) = &params.game {
        builder.push(" AND (game_id = ");
        builder.push_bind(game.clone());
        builder.push(" OR game_name = ");
        builder.push_bind(game.clone());
        builder.push(")");
    }
    if let Some(category_id) = &params.game_category_id {
        builder.push(" AND EXISTS (SELECT 1 FROM game_category_names category_name WHERE category_name.category_id = ");
        builder.push_bind(category_id.clone());
        builder.push(" AND LOWER(category_name.reported_name) = LOWER(game_name))");
    }
    if let Some(query) = &params.query {
        let pattern = escaped_like_pattern(query);
        builder.push(" AND clips.id IN (SELECT search_clip.id FROM clips search_clip WHERE LOWER(search_clip.title) LIKE ");
        builder.push_bind(pattern.clone());
        builder.push(" ESCAPE '\\' OR LOWER(COALESCE(search_clip.game_name, '')) LIKE ");
        builder.push_bind(pattern.clone());
        builder.push(" ESCAPE '\\' OR LOWER(COALESCE(search_clip.game_id, '')) LIKE ");
        builder.push_bind(pattern.clone());
        builder.push(" ESCAPE '\\' UNION SELECT category_clip.id FROM game_categories candidate_category
            JOIN game_category_names candidate_name ON candidate_name.category_id = candidate_category.id
            JOIN clips category_clip ON LOWER(category_clip.game_name) = LOWER(candidate_name.reported_name)
            WHERE LOWER(candidate_category.display_name) LIKE ");
        builder.push_bind(pattern);
        builder.push(" ESCAPE '\\')");
    }
}

fn push_sqlite_search_candidates(builder: &mut QueryBuilder<Sqlite>, query: &str, pattern: &str) {
    // Short strings have no trigram. NUL is not representable in an FTS phrase;
    // fall back to the authoritative LIKE query for both cases.
    if query.chars().count() < 3 || query.contains('\0') {
        return;
    }
    let phrase = format!("\"{}\"", query.to_lowercase().replace('"', "\"\""));
    builder.push(" AND clips.id IN (SELECT document.clip_id FROM clip_search JOIN clip_search_documents document ON document.id = clip_search.rowid WHERE clip_search MATCH ");
    builder.push_bind(phrase);
    builder.push(" UNION SELECT category_clip.id FROM game_categories candidate_category
        JOIN game_category_names candidate_name ON candidate_name.category_id = candidate_category.id
        JOIN clips category_clip ON LOWER(category_clip.game_name) = LOWER(candidate_name.reported_name)
        WHERE LOWER(candidate_category.display_name) LIKE ");
    builder.push_bind(pattern.to_string());
    builder.push(" ESCAPE '\\')");
}

fn clip_cursor_order_by(sort: ClipSort, database: crate::DatabaseKind) -> &'static str {
    // Cursor queries constrain the NULL segment. Keeping its constant expression
    // in ORDER BY makes SQLite sort the matched rows instead of stopping early.
    match sort {
        ClipSort::RecordedAtDesc => " ORDER BY recorded_at DESC, id DESC",
        ClipSort::RecordedAtAsc => " ORDER BY recorded_at ASC, id ASC",
        ClipSort::UploadedAtDesc => " ORDER BY uploaded_at DESC, id DESC",
        ClipSort::UploadedAtAsc => " ORDER BY uploaded_at ASC, id ASC",
        ClipSort::DurationDesc => " ORDER BY duration_ms DESC, id DESC",
        ClipSort::DurationAsc => " ORDER BY duration_ms ASC, id ASC",
        ClipSort::FileSizeDesc => " ORDER BY file_size_bytes DESC, id DESC",
        ClipSort::FileSizeAsc => " ORDER BY file_size_bytes ASC, id ASC",
        _ => clip_order_by(sort, database),
    }
}

fn clip_order_by(sort: ClipSort, database: crate::DatabaseKind) -> &'static str {
    match sort {
        ClipSort::RecordedAtDesc => " ORDER BY recorded_at IS NULL ASC, recorded_at DESC, id DESC",
        ClipSort::RecordedAtAsc => " ORDER BY recorded_at IS NULL ASC, recorded_at ASC, id ASC",
        ClipSort::UploadedAtDesc => " ORDER BY uploaded_at IS NULL ASC, uploaded_at DESC, id DESC",
        ClipSort::UploadedAtAsc => " ORDER BY uploaded_at IS NULL ASC, uploaded_at ASC, id ASC",
        ClipSort::DurationDesc => " ORDER BY duration_ms IS NULL ASC, duration_ms DESC, id DESC",
        ClipSort::DurationAsc => " ORDER BY duration_ms IS NULL ASC, duration_ms ASC, id ASC",
        ClipSort::FileSizeDesc => {
            " ORDER BY file_size_bytes IS NULL ASC, file_size_bytes DESC, id DESC"
        }
        ClipSort::FileSizeAsc => {
            " ORDER BY file_size_bytes IS NULL ASC, file_size_bytes ASC, id ASC"
        }
        ClipSort::TitleAsc => {
            if database == crate::DatabaseKind::Sqlite {
                " ORDER BY title COLLATE BINARY ASC, id ASC"
            } else {
                " ORDER BY title COLLATE \"C\" ASC, id ASC"
            }
        }
        ClipSort::TitleDesc => {
            if database == crate::DatabaseKind::Sqlite {
                " ORDER BY title COLLATE BINARY DESC, id DESC"
            } else {
                " ORDER BY title COLLATE \"C\" DESC, id DESC"
            }
        }
        ClipSort::CreatedAtDesc => " ORDER BY created_at DESC, id DESC",
        ClipSort::CreatedAtAsc => " ORDER BY created_at ASC, id ASC",
        ClipSort::UpdatedAtDesc => " ORDER BY updated_at DESC, id DESC",
        ClipSort::UpdatedAtAsc => " ORDER BY updated_at ASC, id ASC",
    }
}

fn escaped_like_pattern(query: &str) -> String {
    let mut pattern = String::with_capacity(query.len() + 2);
    pattern.push('%');
    for ch in query.to_lowercase().chars() {
        if matches!(ch, '%' | '_' | '\\') {
            pattern.push('\\');
        }
        pattern.push(ch);
    }
    pattern.push('%');
    pattern
}

#[derive(Clone)]
pub struct ClipCommentRepository {
    database: Database,
}

impl ClipCommentRepository {
    pub fn new(database: Database) -> Self {
        Self { database }
    }

    pub async fn create(&self, new: &NewClipComment) -> DbResult<ClipComment> {
        db_execute!(
            &self.database,
            "INSERT INTO clip_comments (id, clip_id, parent_comment_id, user_id, body, created_at, updated_at, deleted_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
            [
                &new.id,
                &new.clip_id,
                new.parent_comment_id.as_deref(),
                &new.user_id,
                &new.body,
                new.created_at,
                new.updated_at,
                new.deleted_at,
            ]
        )?;

        Ok(self.get(&new.id).await?.ok_or(sqlx::Error::RowNotFound)?)
    }

    pub async fn get(&self, id: &str) -> DbResult<Option<ClipComment>> {
        Ok(db_fetch_optional!(
            &self.database,
            ClipComment,
            "SELECT id, clip_id, parent_comment_id, user_id, body, created_at, updated_at, deleted_at
             FROM clip_comments WHERE id = ?",
            [id]
        )?)
    }

    pub async fn list_for_clip(&self, clip_id: &str, limit: i64) -> DbResult<Vec<ClipComment>> {
        Ok(db_fetch_all!(
            &self.database,
            ClipComment,
            "WITH recent AS (
               SELECT id, clip_id, parent_comment_id, user_id, body, created_at, updated_at, deleted_at
               FROM clip_comments WHERE clip_id = ? AND deleted_at IS NULL
                 AND (parent_comment_id IS NULL OR EXISTS (SELECT 1 FROM clip_comments parent WHERE parent.id = clip_comments.parent_comment_id AND parent.deleted_at IS NULL))
               ORDER BY created_at DESC, id DESC LIMIT ?
             )
             SELECT * FROM (
               SELECT * FROM recent
               UNION
               SELECT parent.id, parent.clip_id, parent.parent_comment_id, parent.user_id, parent.body, parent.created_at, parent.updated_at, parent.deleted_at
               FROM clip_comments parent WHERE parent.id IN (SELECT parent_comment_id FROM recent)
             ) thread_comments ORDER BY created_at ASC, id ASC",
            [clip_id, limit]
        )?)
    }

    pub async fn soft_delete(&self, id: &str) -> DbResult<bool> {
        let now = now_utc();
        let rows_affected = db_execute_rows!(
            &self.database,
            "UPDATE clip_comments
             SET deleted_at = ?, updated_at = ?
             WHERE id = ? AND deleted_at IS NULL",
            [now, now, id]
        )?;
        Ok(rows_affected > 0)
    }

    pub async fn delete_for_user(&self, user_id: &str) -> DbResult<()> {
        db_execute!(
            &self.database,
            "DELETE FROM clip_comments WHERE user_id = ?",
            [user_id]
        )?;
        Ok(())
    }
}

#[derive(Clone)]
pub struct ClipMarkerRepository {
    database: Database,
}

impl ClipMarkerRepository {
    pub fn new(database: Database) -> Self {
        Self { database }
    }

    pub async fn create(&self, new: &NewClipMarker) -> DbResult<ClipMarker> {
        db_execute!(
            &self.database,
            "INSERT INTO clip_markers (id, clip_id, kind, label, timestamp_ms, metadata_json, created_at)
             VALUES (?, ?, ?, ?, ?, ?, ?)",
            [
                &new.id,
                &new.clip_id,
                &new.kind,
                new.label.as_deref(),
                new.timestamp_ms,
                new.metadata_json.as_ref(),
                new.created_at,
            ]
        )?;

        Ok(self.get(&new.id).await?.ok_or(sqlx::Error::RowNotFound)?)
    }

    pub async fn get(&self, id: &str) -> DbResult<Option<ClipMarker>> {
        Ok(db_fetch_optional!(
            &self.database,
            ClipMarker,
            "SELECT id, clip_id, kind, label, timestamp_ms, metadata_json, created_at FROM clip_markers WHERE id = ?",
            [id]
        )?)
    }

    pub async fn list_for_clip(&self, clip_id: &str) -> DbResult<Vec<ClipMarker>> {
        Ok(db_fetch_all!(
            &self.database,
            ClipMarker,
            "SELECT id, clip_id, kind, label, timestamp_ms, metadata_json, created_at
             FROM clip_markers WHERE clip_id = ? ORDER BY timestamp_ms ASC, id ASC",
            [clip_id]
        )?)
    }

    pub async fn delete(&self, id: &str) -> DbResult<()> {
        db_execute!(
            &self.database,
            "DELETE FROM clip_markers WHERE id = ?",
            [id]
        )?;
        Ok(())
    }
}

#[derive(Clone)]
pub struct UploadSessionRepository {
    database: Database,
}

impl UploadSessionRepository {
    pub fn new(database: Database) -> Self {
        Self { database }
    }

    pub async fn create(&self, new: &NewUploadSession) -> DbResult<UploadSession> {
        db_execute!(
            &self.database,
            "INSERT INTO upload_sessions (
               id, clip_id, user_id, status, expected_size_bytes, received_size_bytes, part_size_bytes,
               storage_key, storage_upload_id, checksum_sha256, failure_reason, created_at, updated_at, completed_at, failed_at, expires_at
             )
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            [
                &new.id,
                &new.clip_id,
                &new.user_id,
                &new.status,
                new.expected_size_bytes,
                new.received_size_bytes,
                new.part_size_bytes,
                &new.storage_key,
                new.storage_upload_id.as_deref(),
                new.checksum_sha256.as_deref(),
                new.failure_reason.as_deref(),
                new.created_at,
                new.updated_at,
                new.completed_at,
                new.failed_at,
                new.expires_at,
            ]
        )?;

        Ok(self.get(&new.id).await?.ok_or(sqlx::Error::RowNotFound)?)
    }

    pub async fn get(&self, id: &str) -> DbResult<Option<UploadSession>> {
        Ok(db_fetch_optional!(
            &self.database,
            UploadSession,
            "SELECT id, clip_id, user_id, status, expected_size_bytes, received_size_bytes, part_size_bytes,
                    storage_key, storage_upload_id, checksum_sha256, failure_reason, created_at, updated_at, completed_at, failed_at, expires_at
             FROM upload_sessions WHERE id = ?",
            [id]
        )?)
    }

    pub async fn get_by_clip_id(&self, clip_id: &str) -> DbResult<Option<UploadSession>> {
        Ok(db_fetch_optional!(
            &self.database,
            UploadSession,
            "SELECT id, clip_id, user_id, status, expected_size_bytes, received_size_bytes, part_size_bytes,
                    storage_key, storage_upload_id, checksum_sha256, failure_reason, created_at, updated_at, completed_at, failed_at, expires_at
             FROM upload_sessions WHERE clip_id = ?
             ORDER BY created_at DESC, id DESC LIMIT 1",
            [clip_id]
        )?)
    }

    pub async fn list_for_user(&self, user_id: &str) -> DbResult<Vec<UploadSession>> {
        Ok(db_fetch_all!(
            &self.database,
            UploadSession,
            "SELECT id, clip_id, user_id, status, expected_size_bytes, received_size_bytes, part_size_bytes,
                    storage_key, storage_upload_id, checksum_sha256, failure_reason, created_at, updated_at, completed_at, failed_at, expires_at
             FROM upload_sessions
             WHERE user_id = ?
             ORDER BY created_at ASC, id ASC",
            [user_id]
        )?)
    }

    pub async fn count_active_for_user(
        &self,
        user_id: &str,
        now: chrono::DateTime<chrono::Utc>,
    ) -> DbResult<i64> {
        Ok(db_fetch_optional!(
            &self.database,
            (i64,),
            "SELECT COUNT(*) FROM upload_sessions
             WHERE user_id = ? AND status IN ('created','uploading') AND expires_at > ?",
            [user_id, now]
        )?
        .map(|row| row.0)
        .unwrap_or_default())
    }

    pub async fn list_expired_active(
        &self,
        now: chrono::DateTime<chrono::Utc>,
        limit: i64,
    ) -> DbResult<Vec<UploadSession>> {
        Ok(db_fetch_all!(
            &self.database,
            UploadSession,
            "SELECT id, clip_id, user_id, status, expected_size_bytes, received_size_bytes, part_size_bytes,
                    storage_key, storage_upload_id, checksum_sha256, failure_reason, created_at, updated_at, completed_at, failed_at, expires_at
             FROM upload_sessions
             WHERE status IN ('created','uploading') AND expires_at <= ?
             ORDER BY expires_at ASC, id ASC LIMIT ?",
            [now, limit]
        )?)
    }

    pub async fn storage_upload_is_active(&self, upload_id: &str) -> DbResult<bool> {
        Ok(db_fetch_optional!(&self.database, (i64,),
            "SELECT CAST(1 AS BIGINT) FROM upload_sessions WHERE storage_upload_id = ? AND status IN ('created','uploading') LIMIT 1", [upload_id])?.is_some())
    }

    pub async fn list_active_storage_upload_ids(&self) -> DbResult<Vec<String>> {
        let rows = db_fetch_all!(
            &self.database,
            (String,),
            "SELECT storage_upload_id FROM upload_sessions
             WHERE status IN ('created','uploading') AND storage_upload_id IS NOT NULL",
            []
        )?;
        Ok(rows.into_iter().map(|row| row.0).collect())
    }

    pub async fn update_received_size(&self, id: &str, received_size_bytes: i64) -> DbResult<bool> {
        let rows = db_execute_rows!(
            &self.database,
            "UPDATE upload_sessions
             SET received_size_bytes = ?, updated_at = ?
             WHERE id = ? AND status IN ('created','uploading')",
            [received_size_bytes, now_utc(), id]
        )?;
        Ok(rows > 0)
    }

    pub async fn mark_uploading(&self, id: &str, received_size_bytes: i64) -> DbResult<bool> {
        let rows = db_execute_rows!(
            &self.database,
            "UPDATE upload_sessions
             SET status = 'uploading', received_size_bytes = ?, updated_at = ?
             WHERE id = ? AND status IN ('created','uploading')",
            [received_size_bytes, now_utc(), id]
        )?;
        Ok(rows > 0)
    }

    pub async fn complete(&self, id: &str) -> DbResult<bool> {
        let now = now_utc();
        let rows = db_execute_rows!(
            &self.database,
            "UPDATE upload_sessions
             SET status = 'completed', completed_at = ?, failure_reason = NULL, failed_at = NULL, updated_at = ?
             WHERE id = ? AND status IN ('created','uploading')",
            [now, now, id]
        )?;
        Ok(rows > 0)
    }

    pub async fn abort(&self, id: &str) -> DbResult<()> {
        db_execute!(
            &self.database,
            "UPDATE upload_sessions SET status = 'aborted', updated_at = ? WHERE id = ?",
            [now_utc(), id]
        )?;
        Ok(())
    }

    pub async fn abort_if_expired(
        &self,
        id: &str,
        now: chrono::DateTime<chrono::Utc>,
    ) -> DbResult<bool> {
        let rows = db_execute_rows!(
            &self.database,
            "UPDATE upload_sessions
             SET status = 'aborted', updated_at = ?
             WHERE id = ? AND status IN ('created','uploading') AND expires_at <= ?",
            [now, id, now]
        )?;
        Ok(rows > 0)
    }

    pub async fn fail(&self, id: &str, reason: &str) -> DbResult<()> {
        let now = now_utc();
        db_execute!(
            &self.database,
            "UPDATE upload_sessions SET status = 'failed', failure_reason = ?, failed_at = ?, updated_at = ? WHERE id = ? AND status <> 'aborted'",
            [reason, now, now, id]
        )?;
        Ok(())
    }

    pub async fn list_failed(&self, limit: i64) -> DbResult<Vec<UploadSession>> {
        Ok(db_fetch_all!(
            &self.database,
            UploadSession,
            "SELECT id, clip_id, user_id, status, expected_size_bytes, received_size_bytes, part_size_bytes,
                    storage_key, storage_upload_id, checksum_sha256, failure_reason, created_at, updated_at, completed_at, failed_at, expires_at
             FROM upload_sessions WHERE status = 'failed'
             ORDER BY updated_at DESC, id DESC LIMIT ?",
            [limit]
        )?)
    }

    pub async fn list_failed_with_reason_after(
        &self,
        reason: &str,
        after_id: &str,
        limit: i64,
    ) -> DbResult<Vec<UploadSession>> {
        Ok(db_fetch_all!(&self.database, UploadSession,
            "SELECT id, clip_id, user_id, status, expected_size_bytes, received_size_bytes, part_size_bytes, storage_key, storage_upload_id, checksum_sha256, failure_reason, created_at, updated_at, completed_at, failed_at, expires_at FROM upload_sessions WHERE status = 'failed' AND failure_reason = ? AND id > ? ORDER BY id ASC LIMIT ?", [reason, after_id, limit])?)
    }

    pub async fn list_failed_with_reason(
        &self,
        reason: &str,
        limit: i64,
    ) -> DbResult<Vec<UploadSession>> {
        Ok(db_fetch_all!(
            &self.database,
            UploadSession,
            "SELECT id, clip_id, user_id, status, expected_size_bytes, received_size_bytes, part_size_bytes,
                    storage_key, storage_upload_id, checksum_sha256, failure_reason, created_at, updated_at, completed_at, failed_at, expires_at
             FROM upload_sessions
             WHERE status = 'failed' AND failure_reason = ?
             ORDER BY updated_at ASC, id ASC LIMIT ?",
            [reason, limit]
        )?)
    }

    pub async fn delete(&self, id: &str) -> DbResult<()> {
        db_execute!(
            &self.database,
            "DELETE FROM upload_sessions WHERE id = ?",
            [id]
        )?;
        Ok(())
    }

    pub async fn delete_for_clip(&self, clip_id: &str) -> DbResult<()> {
        db_execute!(
            &self.database,
            "DELETE FROM upload_sessions WHERE clip_id = ?",
            [clip_id]
        )?;
        Ok(())
    }

    pub async fn delete_for_user(&self, user_id: &str) -> DbResult<()> {
        db_execute!(
            &self.database,
            "DELETE FROM upload_sessions WHERE user_id = ?",
            [user_id]
        )?;
        Ok(())
    }
}

#[derive(Clone)]
pub struct UploadPartRepository {
    database: Database,
}

impl UploadPartRepository {
    pub fn new(database: Database) -> Self {
        Self { database }
    }

    pub async fn claim_write(
        &self,
        session_id: &str,
        part_number: i64,
        token: &str,
    ) -> DbResult<bool> {
        let now = now_utc();
        let expires = now + chrono::Duration::minutes(5);
        let claimed = db_fetch_optional!(&self.database, (String,),
            "INSERT INTO upload_part_claims (upload_session_id, part_number, token, expires_at)
             VALUES (?, ?, ?, ?)
             ON CONFLICT (upload_session_id, part_number) DO UPDATE SET token = excluded.token, expires_at = excluded.expires_at
             WHERE upload_part_claims.expires_at <= ? RETURNING token", [session_id, part_number, token, expires, now])?;
        Ok(claimed.is_some())
    }

    pub async fn release_write(
        &self,
        session_id: &str,
        part_number: i64,
        token: &str,
    ) -> DbResult<()> {
        db_execute!(&self.database, "DELETE FROM upload_part_claims WHERE upload_session_id = ? AND part_number = ? AND token = ?", [session_id, part_number, token])?;
        Ok(())
    }

    pub async fn upsert(&self, new: &NewUploadPart) -> DbResult<UploadPart> {
        db_execute!(
            &self.database,
            "INSERT INTO upload_parts (upload_session_id, part_number, size_bytes, checksum_sha256, etag, received_at)
             VALUES (?, ?, ?, ?, ?, ?)
             ON CONFLICT (upload_session_id, part_number)
             DO UPDATE SET size_bytes = excluded.size_bytes,
                           checksum_sha256 = excluded.checksum_sha256,
                           etag = excluded.etag,
                           received_at = excluded.received_at",
            [
                &new.upload_session_id,
                new.part_number,
                new.size_bytes,
                new.checksum_sha256.as_deref(),
                new.etag.as_deref(),
                new.received_at,
            ]
        )?;

        Ok(self
            .get(&new.upload_session_id, new.part_number)
            .await?
            .ok_or(sqlx::Error::RowNotFound)?)
    }

    pub async fn get(
        &self,
        upload_session_id: &str,
        part_number: i64,
    ) -> DbResult<Option<UploadPart>> {
        Ok(db_fetch_optional!(
            &self.database,
            UploadPart,
            "SELECT upload_session_id, part_number, size_bytes, checksum_sha256, etag, received_at
             FROM upload_parts WHERE upload_session_id = ? AND part_number = ?",
            [upload_session_id, part_number]
        )?)
    }

    pub async fn list_for_session(&self, upload_session_id: &str) -> DbResult<Vec<UploadPart>> {
        Ok(db_fetch_all!(
            &self.database,
            UploadPart,
            "SELECT upload_session_id, part_number, size_bytes, checksum_sha256, etag, received_at
             FROM upload_parts WHERE upload_session_id = ? ORDER BY part_number ASC",
            [upload_session_id]
        )?)
    }

    pub async fn sum_size_for_session(&self, upload_session_id: &str) -> DbResult<i64> {
        Ok(db_fetch_optional!(
            &self.database,
            (i64,),
            "SELECT CAST(COALESCE(SUM(size_bytes), 0) AS BIGINT)
             FROM upload_parts WHERE upload_session_id = ?",
            [upload_session_id]
        )?
        .map(|row| row.0)
        .unwrap_or_default())
    }

    pub async fn delete(&self, upload_session_id: &str, part_number: i64) -> DbResult<()> {
        db_execute!(
            &self.database,
            "DELETE FROM upload_parts WHERE upload_session_id = ? AND part_number = ?",
            [upload_session_id, part_number]
        )?;
        Ok(())
    }

    pub async fn delete_for_session(&self, upload_session_id: &str) -> DbResult<()> {
        db_execute!(
            &self.database,
            "DELETE FROM upload_parts WHERE upload_session_id = ?",
            [upload_session_id]
        )?;
        Ok(())
    }
}

#[derive(Clone)]
pub struct JobRepository {
    database: Database,
}

impl JobRepository {
    pub fn new(database: Database) -> Self {
        Self { database }
    }

    pub async fn due_purge_cleanup(
        &self,
        now: DateTime<Utc>,
        limit: i64,
    ) -> DbResult<Vec<PurgeCleanup>> {
        Ok(db_fetch_all!(
            &self.database,
            PurgeCleanup,
            // An abort in backoff still blocks deletion: a racing completion can
            // publish the object until every multipart ID for its key has settled.
            "SELECT p.storage_key, NULLIF(p.upload_id, '') AS upload_id FROM purge_cleanup p
             WHERE p.next_run_at <= ? AND (p.upload_id <> '' OR NOT EXISTS (
                 SELECT 1 FROM purge_cleanup a WHERE a.storage_key = p.storage_key AND a.upload_id <> ''
             ))
             ORDER BY p.next_run_at, p.storage_key, p.upload_id LIMIT ?",
            [now, limit]
        )?)
    }

    pub async fn finish_purge_cleanup(
        &self,
        item: &PurgeCleanup,
        retry_at: Option<DateTime<Utc>>,
    ) -> DbResult<()> {
        let upload_id = item.upload_id.as_deref().unwrap_or_default();
        if let Some(next_run_at) = retry_at {
            db_execute!(
                &self.database,
                "UPDATE purge_cleanup SET next_run_at = ? WHERE storage_key = ? AND upload_id = ?",
                [next_run_at, &item.storage_key, upload_id]
            )?;
        } else {
            db_execute!(
                &self.database,
                "DELETE FROM purge_cleanup WHERE storage_key = ? AND upload_id = ?",
                [&item.storage_key, upload_id]
            )?;
        }
        Ok(())
    }

    pub async fn sweep_cursor(&self, name: &str) -> DbResult<Option<String>> {
        Ok(db_fetch_optional!(
            &self.database,
            (Option<String>,),
            "SELECT value FROM maintenance_cursors WHERE name = ?",
            [name]
        )?
        .and_then(|row| row.0))
    }

    pub async fn set_sweep_cursor(&self, name: &str, value: Option<&str>) -> DbResult<()> {
        db_execute!(&self.database,
            "INSERT INTO maintenance_cursors(name, value, updated_at) VALUES (?, ?, ?)
             ON CONFLICT(name) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
            [name, value, now_utc()])?;
        Ok(())
    }

    pub async fn prune_succeeded_before(&self, before: DateTime<Utc>, limit: i64) -> DbResult<u64> {
        Ok(db_execute_rows!(&self.database,
            "DELETE FROM jobs WHERE id IN (SELECT id FROM jobs WHERE status = 'succeeded' AND updated_at < ?
             ORDER BY updated_at ASC, id ASC LIMIT ?)", [before, limit])?)
    }

    pub async fn create(&self, new: &NewJob) -> DbResult<Job> {
        db_execute!(
            &self.database,
            "INSERT INTO jobs (
               id, kind, status, target_type, target_id, attempts, max_attempts, next_run_at,
               locked_by, locked_at, last_error, created_at, updated_at
             )
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            [
                &new.id,
                &new.kind,
                &new.status,
                new.target_type.as_deref(),
                new.target_id.as_deref(),
                new.attempts,
                new.max_attempts,
                new.next_run_at,
                new.locked_by.as_deref(),
                new.locked_at,
                new.last_error.as_deref(),
                new.created_at,
                new.updated_at,
            ]
        )?;

        Ok(self.get(&new.id).await?.ok_or(sqlx::Error::RowNotFound)?)
    }

    pub async fn create_if_absent_active(&self, new: &NewJob) -> DbResult<Job> {
        match self.create(new).await {
            Ok(job) => Ok(job),
            Err(error) if error.is_unique_violation() => {
                if let Some(job) = self
                    .get_active_by_kind_and_target(
                        &new.kind,
                        new.target_type.as_deref(),
                        new.target_id.as_deref(),
                    )
                    .await?
                {
                    return Ok(job);
                }

                // The conflicting job may have completed between the unique-index
                // check and the lookup. In that case a fresh active job is valid.
                self.create(new).await
            }
            Err(error) => Err(error),
        }
    }

    pub async fn get_active_by_kind_and_target(
        &self,
        kind: &str,
        target_type: Option<&str>,
        target_id: Option<&str>,
    ) -> DbResult<Option<Job>> {
        match target_id {
            Some(target_id) => Ok(db_fetch_optional!(
                &self.database,
                Job,
                "SELECT id, kind, status, target_type, target_id, attempts, max_attempts, next_run_at,
                        locked_by, locked_at, last_error, created_at, updated_at
                 FROM jobs
                 WHERE kind = ?
                   AND COALESCE(target_type, '') = COALESCE(?, '')
                   AND target_id = ?
                   AND status IN ('pending','running')
                 ORDER BY created_at ASC, id ASC LIMIT 1",
                [kind, target_type, target_id]
            )?),
            None => Ok(db_fetch_optional!(
                &self.database,
                Job,
                "SELECT id, kind, status, target_type, target_id, attempts, max_attempts, next_run_at,
                        locked_by, locked_at, last_error, created_at, updated_at
                 FROM jobs
                 WHERE kind = ? AND target_id IS NULL
                   AND status = 'pending'
                 ORDER BY created_at ASC, id ASC LIMIT 1",
                [kind]
            )?),
        }
    }

    pub async fn get(&self, id: &str) -> DbResult<Option<Job>> {
        Ok(db_fetch_optional!(
            &self.database,
            Job,
            "SELECT id, kind, status, target_type, target_id, attempts, max_attempts, next_run_at,
                    locked_by, locked_at, last_error, created_at, updated_at
             FROM jobs WHERE id = ?",
            [id]
        )?)
    }

    pub async fn list_due(
        &self,
        now: chrono::DateTime<chrono::Utc>,
        limit: i64,
    ) -> DbResult<Vec<Job>> {
        Ok(db_fetch_all!(
            &self.database,
            Job,
            "SELECT id, kind, status, target_type, target_id, attempts, max_attempts, next_run_at,
                    locked_by, locked_at, last_error, created_at, updated_at
             FROM jobs WHERE status = 'pending' AND next_run_at <= ?
             ORDER BY next_run_at ASC, id ASC LIMIT ?",
            [now, limit]
        )?)
    }

    pub async fn claim_next(
        &self,
        runner_id: &str,
        now: chrono::DateTime<chrono::Utc>,
        stale_before: chrono::DateTime<chrono::Utc>,
    ) -> DbResult<Option<Job>> {
        // Idle polls stop at this indexed read instead of taking the SQLite writer
        // lock or a PostgreSQL transaction and advisory lock.
        if db_fetch_optional!(
            &self.database,
            (i64,),
            "SELECT CAST(1 AS BIGINT) FROM jobs
             WHERE (status = 'pending' AND next_run_at <= ?)
                OR (status = 'running' AND locked_at < ?)
             LIMIT 1",
            [now, stale_before]
        )?
        .is_none()
        {
            return Ok(None);
        }
        match &self.database {
            Database::Sqlite(_) => Ok(db_fetch_optional!(
                &self.database,
                Job,
                "UPDATE jobs
                 SET status = 'running', attempts = attempts + 1, locked_by = ?, locked_at = ?, updated_at = ?
                 WHERE id = (
                   WITH cutoff AS (SELECT ? AS due, ? AS stale)
                   SELECT id FROM jobs
                   WHERE ((status = 'pending' AND next_run_at <= (SELECT due FROM cutoff)) OR (status = 'running' AND locked_at < (SELECT stale FROM cutoff)))
                     AND NOT EXISTS (
                       SELECT 1 FROM jobs busy JOIN clips busy_clip ON busy_clip.id = busy.target_id
                       WHERE busy.status = 'running' AND busy.locked_at >= (SELECT stale FROM cutoff)
                         AND busy_clip.owner_user_id = (SELECT owner_user_id FROM clips WHERE id = jobs.target_id)
                     )
                   ORDER BY COALESCE((SELECT MAX(previous.updated_at) FROM jobs previous JOIN clips previous_clip ON previous_clip.id = previous.target_id WHERE previous.attempts > 0 AND previous_clip.owner_user_id = (SELECT owner_user_id FROM clips WHERE id = jobs.target_id)), created_at) ASC, next_run_at ASC, id ASC
                   LIMIT 1
                 )
                 AND (
                   (status = 'pending' AND next_run_at <= ?)
                   OR (status = 'running' AND locked_at < ?)
                 )
                 RETURNING id, kind, status, target_type, target_id, attempts, max_attempts, next_run_at,
                           locked_by, locked_at, last_error, created_at, updated_at",
                [runner_id, now, now, now, stale_before, now, stale_before]
            )?),
            Database::Postgres(pool) => {
                let mut tx = pool.begin().await?;
                sqlx::query("SELECT pg_advisory_xact_lock(4849337615266231621)").execute(&mut *tx).await?;
                let job = sqlx::query_as::<_, Job>(
                "UPDATE jobs
                 SET status = 'running', attempts = attempts + 1, locked_by = $1, locked_at = $2, updated_at = $3
                 WHERE id = (
                   SELECT id FROM jobs
                   WHERE ((status = 'pending' AND next_run_at <= $4) OR (status = 'running' AND locked_at < $5))
                     AND NOT EXISTS (
                       SELECT 1 FROM jobs busy JOIN clips busy_clip ON busy_clip.id = busy.target_id
                       WHERE busy.status = 'running' AND busy.locked_at >= $5
                         AND busy_clip.owner_user_id = (SELECT owner_user_id FROM clips WHERE id = jobs.target_id)
                     )
                   ORDER BY COALESCE((SELECT MAX(previous.updated_at) FROM jobs previous JOIN clips previous_clip ON previous_clip.id = previous.target_id WHERE previous.attempts > 0 AND previous_clip.owner_user_id = (SELECT owner_user_id FROM clips WHERE id = jobs.target_id)), created_at) ASC, next_run_at ASC, id ASC
                   LIMIT 1
                   FOR UPDATE SKIP LOCKED
                 )
                 AND (
                   (status = 'pending' AND next_run_at <= $6)
                   OR (status = 'running' AND locked_at < $7)
                 )
                 RETURNING id, kind, status, target_type, target_id, attempts, max_attempts, next_run_at,
                           locked_by, locked_at, last_error, created_at, updated_at",
            )
            .bind(runner_id)
            .bind(now)
            .bind(now)
            .bind(now)
            .bind(stale_before)
            .bind(now)
            .bind(stale_before)
            .fetch_optional(&mut *tx)
            .await?;
                tx.commit().await?;
                Ok(job)
            },
        }
    }

    pub async fn set_status(
        &self,
        id: &str,
        status: &str,
        last_error: Option<&str>,
    ) -> DbResult<()> {
        db_execute!(
            &self.database,
            "UPDATE jobs SET status = ?, last_error = ?, updated_at = ? WHERE id = ?",
            [status, last_error, now_utc(), id]
        )?;
        Ok(())
    }

    pub async fn mark_succeeded(&self, id: &str) -> DbResult<()> {
        db_execute!(
            &self.database,
            "UPDATE jobs
             SET status = 'succeeded', locked_by = NULL, locked_at = NULL, last_error = NULL, updated_at = ?
             WHERE id = ?",
            [now_utc(), id]
        )?;
        Ok(())
    }

    pub async fn mark_succeeded_if_locked(&self, id: &str, runner_id: &str) -> DbResult<bool> {
        let rows = db_execute_rows!(
            &self.database,
            "UPDATE jobs
             SET status = 'succeeded', locked_by = NULL, locked_at = NULL, last_error = NULL, updated_at = ?
             WHERE id = ? AND status = 'running' AND locked_by = ?",
            [now_utc(), id, runner_id]
        )?;
        Ok(rows > 0)
    }

    pub async fn mark_retry(
        &self,
        id: &str,
        attempts: i64,
        next_run_at: chrono::DateTime<chrono::Utc>,
        last_error: &str,
    ) -> DbResult<()> {
        db_execute!(
            &self.database,
            "UPDATE jobs
             SET status = 'pending', attempts = ?, next_run_at = ?, locked_by = NULL, locked_at = NULL,
                 last_error = ?, updated_at = ?
             WHERE id = ?",
            [attempts, next_run_at, last_error, now_utc(), id]
        )?;
        Ok(())
    }

    pub async fn mark_retry_if_locked(
        &self,
        id: &str,
        runner_id: &str,
        attempts: i64,
        next_run_at: chrono::DateTime<chrono::Utc>,
        last_error: &str,
    ) -> DbResult<bool> {
        let rows = db_execute_rows!(
            &self.database,
            "UPDATE jobs
             SET status = 'pending', attempts = ?, next_run_at = ?, locked_by = NULL, locked_at = NULL,
                 last_error = ?, updated_at = ?
             WHERE id = ? AND status = 'running' AND locked_by = ?",
            [attempts, next_run_at, last_error, now_utc(), id, runner_id]
        )?;
        Ok(rows > 0)
    }

    pub async fn mark_dead(&self, id: &str, attempts: i64, last_error: &str) -> DbResult<()> {
        db_execute!(
            &self.database,
            "UPDATE jobs
             SET status = 'dead', attempts = ?, locked_by = NULL, locked_at = NULL,
                 last_error = ?, updated_at = ?
             WHERE id = ?",
            [attempts, last_error, now_utc(), id]
        )?;
        Ok(())
    }

    pub async fn mark_dead_if_locked(
        &self,
        id: &str,
        runner_id: &str,
        attempts: i64,
        last_error: &str,
        upload_rejection: Option<&str>,
    ) -> DbResult<bool> {
        let now = now_utc();
        let failure_reason = upload_rejection
            .unwrap_or("uploaded object could not be validated after maximum attempts");
        match &self.database {
            Database::Sqlite(pool) => {
                let mut tx = pool.begin_with("BEGIN IMMEDIATE").await?;
                let dead: Option<(String, Option<String>)> = sqlx::query_as("UPDATE jobs SET status = 'dead', attempts = ?, locked_by = NULL, locked_at = NULL, last_error = ?, updated_at = ? WHERE id = ? AND status = 'running' AND locked_by = ? RETURNING kind, target_id")
                    .bind(attempts).bind(last_error).bind(now).bind(id).bind(runner_id).fetch_optional(&mut *tx).await?;
                let Some((kind, target)) = dead else {
                    return Ok(false);
                };
                if kind == "validate_object" {
                    if let Some(clip_id) = target {
                        let failed = sqlx::query("UPDATE clips SET status = 'failed', updated_at = ? WHERE id = ? AND deleted_at IS NULL AND status IN ('created','uploading','processing')")
                            .bind(now).bind(&clip_id).execute(&mut *tx).await?;
                        if failed.rows_affected() > 0 {
                            sqlx::query("UPDATE upload_sessions SET status = 'failed', failed_at = ?, updated_at = ?, failure_reason = ? WHERE clip_id = ? AND status NOT IN ('aborted','failed')")
                                .bind(now).bind(now).bind(failure_reason).bind(&clip_id).execute(&mut *tx).await?;
                        }
                    }
                }
                tx.commit().await?;
            }
            Database::Postgres(pool) => {
                let mut tx = pool.begin().await?;
                let dead: Option<(String, Option<String>)> = sqlx::query_as("UPDATE jobs SET status = 'dead', attempts = $1, locked_by = NULL, locked_at = NULL, last_error = $2, updated_at = $3 WHERE id = $4 AND status = 'running' AND locked_by = $5 RETURNING kind, target_id")
                    .bind(attempts).bind(last_error).bind(now).bind(id).bind(runner_id).fetch_optional(&mut *tx).await?;
                let Some((kind, target)) = dead else {
                    return Ok(false);
                };
                if kind == "validate_object" {
                    if let Some(clip_id) = target {
                        let failed = sqlx::query("UPDATE clips SET status = 'failed', updated_at = $1 WHERE id = $2 AND deleted_at IS NULL AND status IN ('created','uploading','processing')")
                            .bind(now).bind(&clip_id).execute(&mut *tx).await?;
                        if failed.rows_affected() > 0 {
                            sqlx::query("UPDATE upload_sessions SET status = 'failed', failed_at = $1, updated_at = $2, failure_reason = $3 WHERE clip_id = $4 AND status NOT IN ('aborted','failed')")
                                .bind(now).bind(now).bind(failure_reason).bind(&clip_id).execute(&mut *tx).await?;
                        }
                    }
                }
                tx.commit().await?;
            }
        }
        Ok(true)
    }

    pub async fn touch_lock(&self, id: &str, runner_id: &str) -> DbResult<bool> {
        let now = now_utc();
        let rows = db_execute_rows!(
            &self.database,
            "UPDATE jobs
             SET locked_at = ?, updated_at = ?
             WHERE id = ? AND status = 'running' AND locked_by = ?",
            [now, now, id, runner_id]
        )?;
        Ok(rows > 0)
    }

    pub async fn list_dead(&self, limit: i64) -> DbResult<Vec<Job>> {
        Ok(db_fetch_all!(
            &self.database,
            Job,
            "SELECT id, kind, status, target_type, target_id, attempts, max_attempts, next_run_at,
                    locked_by, locked_at, last_error, created_at, updated_at
             FROM jobs WHERE status = 'dead'
             ORDER BY updated_at DESC, id DESC LIMIT ?",
            [limit]
        )?)
    }

    pub async fn list_recent_errors(&self, limit: i64) -> DbResult<Vec<Job>> {
        Ok(db_fetch_all!(
            &self.database,
            Job,
            "SELECT id, kind, status, target_type, target_id, attempts, max_attempts, next_run_at,
                    locked_by, locked_at, last_error, created_at, updated_at
             FROM jobs WHERE last_error IS NOT NULL
             ORDER BY updated_at DESC, id DESC LIMIT ?",
            [limit]
        )?)
    }

    pub async fn count_active_global_kind(&self, kind: &str) -> DbResult<i64> {
        Ok(db_fetch_optional!(
            &self.database,
            (i64,),
            "SELECT COUNT(*) FROM jobs
             WHERE kind = ? AND status IN ('pending','running')
               AND target_type IS NULL AND target_id IS NULL",
            [kind]
        )?
        .map(|row| row.0)
        .unwrap_or_default())
    }

    pub async fn count_active_kind(&self, kind: &str) -> DbResult<i64> {
        Ok(db_fetch_optional!(
            &self.database,
            (i64,),
            "SELECT COUNT(*) FROM jobs WHERE kind = ? AND status IN ('pending','running')",
            [kind]
        )?
        .map(|row| row.0)
        .unwrap_or_default())
    }

    pub async fn delete(&self, id: &str) -> DbResult<()> {
        db_execute!(&self.database, "DELETE FROM jobs WHERE id = ?", [id])?;
        Ok(())
    }

    pub async fn delete_for_clip(&self, clip_id: &str) -> DbResult<()> {
        db_execute!(
            &self.database,
            "DELETE FROM jobs WHERE target_type = 'clip' AND target_id = ?",
            [clip_id]
        )?;
        Ok(())
    }
}

#[derive(Clone)]
pub struct AuditLogRepository {
    database: Database,
}

impl AuditLogRepository {
    pub fn new(database: Database) -> Self {
        Self { database }
    }

    pub async fn create(&self, new: &NewAuditLogEntry) -> DbResult<AuditLogEntry> {
        let insert_sql = match &self.database {
            Database::Sqlite(_) => {
                "INSERT INTO audit_log (id, actor_user_id, action, target_type, target_id, ip_address, metadata_json, created_at)
                 VALUES (?, ?, ?, ?, ?, ?, ?, ?)"
            }
            Database::Postgres(_) => {
                "INSERT INTO audit_log (id, actor_user_id, action, target_type, target_id, ip_address, metadata_json, created_at)
                 VALUES (?, ?, ?, ?, ?, ?, ?, ?)"
            }
        };

        db_execute!(
            &self.database,
            insert_sql,
            [
                &new.id,
                new.actor_user_id.as_deref(),
                &new.action,
                new.target_type.as_deref(),
                new.target_id.as_deref(),
                new.ip_address.as_deref(),
                new.metadata_json.as_ref(),
                new.created_at,
            ]
        )?;

        Ok(self.get(&new.id).await?.ok_or(sqlx::Error::RowNotFound)?)
    }

    pub async fn get(&self, id: &str) -> DbResult<Option<AuditLogEntry>> {
        Ok(db_fetch_optional!(
            &self.database,
            AuditLogEntry,
            "SELECT id, actor_user_id, action, target_type, target_id, CAST(ip_address AS TEXT) AS ip_address, metadata_json, created_at
             FROM audit_log WHERE id = ?",
            [id]
        )?)
    }

    pub async fn list_recent(&self, limit: i64) -> DbResult<Vec<AuditLogEntry>> {
        Ok(db_fetch_all!(
            &self.database,
            AuditLogEntry,
            "SELECT id, actor_user_id, action, target_type, target_id, CAST(ip_address AS TEXT) AS ip_address, metadata_json, created_at
             FROM audit_log ORDER BY created_at DESC, id DESC LIMIT ?",
            [limit]
        )?)
    }

    pub async fn clear_actor(&self, user_id: &str) -> DbResult<()> {
        db_execute!(
            &self.database,
            "UPDATE audit_log SET actor_user_id = NULL WHERE actor_user_id = ?",
            [user_id]
        )?;
        Ok(())
    }
}

#[derive(Clone)]
pub struct ResetPasswordTokenRepository {
    database: Database,
}

impl ResetPasswordTokenRepository {
    pub fn new(database: Database) -> Self {
        Self { database }
    }

    pub async fn create(&self, new: &NewResetPasswordToken) -> DbResult<ResetPasswordToken> {
        self.issue(new, None).await?;
        Ok(self.get(&new.id).await?.ok_or(sqlx::Error::RowNotFound)?)
    }

    pub async fn create_if_current(
        &self,
        new: &NewResetPasswordToken,
        action: AdminAction<'_>,
    ) -> DbResult<bool> {
        if new.user_id != action.target.id || !action.authorized() {
            return Ok(false);
        }
        self.issue(new, Some(action)).await
    }

    async fn issue(
        &self,
        new: &NewResetPasswordToken,
        authorization: Option<AdminAction<'_>>,
    ) -> DbResult<bool> {
        match &self.database {
            Database::Sqlite(pool) => {
                let mut transaction = pool.begin_with("BEGIN IMMEDIATE").await?;
                if let Some(action) = authorization {
                    if !transactions::admin_action_current_sqlite(&mut transaction, action).await? {
                        return Ok(false);
                    }
                }
                sqlx::query("UPDATE reset_password_tokens SET used_at = COALESCE(used_at, ?) WHERE user_id = ?")
                    .bind(new.created_at).bind(&new.user_id).execute(&mut *transaction).await?;
                sqlx::query("INSERT INTO reset_password_tokens (id, user_id, token_hash, created_at, expires_at, used_at) VALUES (?, ?, ?, ?, ?, ?)")
                    .bind(&new.id).bind(&new.user_id).bind(&new.token_hash).bind(new.created_at).bind(new.expires_at).bind(new.used_at).execute(&mut *transaction).await?;
                transaction.commit().await?;
            }
            Database::Postgres(pool) => {
                let mut transaction = pool.begin().await?;
                if let Some(action) = authorization {
                    if !transactions::lock_admin_action_postgres(&mut transaction, action).await? {
                        return Ok(false);
                    }
                } else {
                    sqlx::query("SELECT id FROM users WHERE id = $1 FOR UPDATE")
                        .bind(&new.user_id)
                        .fetch_one(&mut *transaction)
                        .await?;
                }
                sqlx::query("UPDATE reset_password_tokens SET used_at = COALESCE(used_at, $1) WHERE user_id = $2")
                    .bind(new.created_at).bind(&new.user_id).execute(&mut *transaction).await?;
                sqlx::query("INSERT INTO reset_password_tokens (id, user_id, token_hash, created_at, expires_at, used_at) VALUES ($1, $2, $3, $4, $5, $6)")
                    .bind(&new.id).bind(&new.user_id).bind(&new.token_hash).bind(new.created_at).bind(new.expires_at).bind(new.used_at).execute(&mut *transaction).await?;
                transaction.commit().await?;
            }
        }
        Ok(true)
    }

    pub async fn get(&self, id: &str) -> DbResult<Option<ResetPasswordToken>> {
        Ok(db_fetch_optional!(
            &self.database,
            ResetPasswordToken,
            "SELECT id, user_id, token_hash, created_at, expires_at, used_at
             FROM reset_password_tokens WHERE id = ?",
            [id]
        )?)
    }

    pub async fn get_by_token_hash(
        &self,
        token_hash: &str,
    ) -> DbResult<Option<ResetPasswordToken>> {
        Ok(db_fetch_optional!(
            &self.database,
            ResetPasswordToken,
            "SELECT id, user_id, token_hash, created_at, expires_at, used_at
             FROM reset_password_tokens WHERE token_hash = ?",
            [token_hash]
        )?)
    }

    pub async fn mark_used(&self, id: &str) -> DbResult<()> {
        db_execute!(
            &self.database,
            "UPDATE reset_password_tokens SET used_at = ? WHERE id = ?",
            [now_utc(), id]
        )?;
        Ok(())
    }

    pub async fn mark_used_if_valid(
        &self,
        id: &str,
        now: chrono::DateTime<chrono::Utc>,
    ) -> DbResult<bool> {
        let rows = db_execute_rows!(
            &self.database,
            "UPDATE reset_password_tokens SET used_at = ? WHERE id = ? AND used_at IS NULL AND expires_at > ?",
            [now, id, now]
        )?;
        Ok(rows > 0)
    }

    pub async fn delete_for_user(&self, user_id: &str) -> DbResult<()> {
        db_execute!(
            &self.database,
            "DELETE FROM reset_password_tokens WHERE user_id = ?",
            [user_id]
        )?;
        Ok(())
    }
}

#[derive(Clone)]
pub struct InvitationTokenRepository {
    database: Database,
}

impl InvitationTokenRepository {
    pub fn new(database: Database) -> Self {
        Self { database }
    }

    pub async fn create(&self, new: &NewInvitationToken) -> DbResult<InvitationToken> {
        db_execute!(
            &self.database,
            "INSERT INTO invitation_tokens (id, token_hash, claim_token_hash, role, created_by_user_id, created_at, expires_at, claimed_at, used_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
            [
                &new.id,
                &new.token_hash,
                new.claim_token_hash.as_deref(),
                &new.role,
                new.created_by_user_id.as_deref(),
                new.created_at,
                new.expires_at,
                new.claimed_at,
                new.used_at,
            ]
        )?;

        Ok(self.get(&new.id).await?.ok_or(sqlx::Error::RowNotFound)?)
    }

    pub async fn get(&self, id: &str) -> DbResult<Option<InvitationToken>> {
        Ok(db_fetch_optional!(
            &self.database,
            InvitationToken,
            "SELECT id, token_hash, claim_token_hash, role, created_by_user_id, created_at, expires_at, claimed_at, used_at
             FROM invitation_tokens WHERE id = ?",
            [id]
        )?)
    }

    pub async fn get_by_token_hash(&self, token_hash: &str) -> DbResult<Option<InvitationToken>> {
        Ok(db_fetch_optional!(
            &self.database,
            InvitationToken,
            "SELECT id, token_hash, claim_token_hash, role, created_by_user_id, created_at, expires_at, claimed_at, used_at
             FROM invitation_tokens WHERE token_hash = ?",
            [token_hash]
        )?)
    }

    pub async fn get_by_claim_token_hash(
        &self,
        token_hash: &str,
    ) -> DbResult<Option<InvitationToken>> {
        Ok(db_fetch_optional!(
            &self.database,
            InvitationToken,
            "SELECT id, token_hash, claim_token_hash, role, created_by_user_id, created_at, expires_at, claimed_at, used_at
             FROM invitation_tokens WHERE claim_token_hash = ?",
            [token_hash]
        )?)
    }

    pub async fn claim_if_valid(
        &self,
        id: &str,
        claim_token_hash: &str,
        now: chrono::DateTime<chrono::Utc>,
    ) -> DbResult<bool> {
        let rows = db_execute_rows!(
            &self.database,
            "UPDATE invitation_tokens
             SET claim_token_hash = ?, claimed_at = ?
             WHERE id = ?
               AND claim_token_hash IS NULL
               AND claimed_at IS NULL
               AND used_at IS NULL
               AND expires_at > ?
               AND EXISTS (SELECT 1 FROM users WHERE users.id = invitation_tokens.created_by_user_id AND users.is_disabled = FALSE AND users.role = 'admin')",
            [claim_token_hash, now, id, now]
        )?;
        Ok(rows > 0)
    }

    pub async fn mark_claim_used_if_valid(
        &self,
        id: &str,
        now: chrono::DateTime<chrono::Utc>,
    ) -> DbResult<bool> {
        let rows = db_execute_rows!(
            &self.database,
            "UPDATE invitation_tokens
             SET used_at = ?
             WHERE id = ?
               AND claim_token_hash IS NOT NULL
               AND claimed_at IS NOT NULL
               AND used_at IS NULL
               AND expires_at > ?",
            [now, id, now]
        )?;
        Ok(rows > 0)
    }

    pub async fn delete(&self, id: &str) -> DbResult<()> {
        db_execute!(
            &self.database,
            "DELETE FROM invitation_tokens WHERE id = ?",
            [id]
        )?;
        Ok(())
    }

    pub async fn clear_created_by(&self, user_id: &str) -> DbResult<()> {
        db_execute!(
            &self.database,
            "DELETE FROM invitation_tokens WHERE created_by_user_id = ?",
            [user_id]
        )?;
        Ok(())
    }
}

impl std::fmt::Debug for UpdateAppSettings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("UpdateAppSettings").finish_non_exhaustive()
    }
}
