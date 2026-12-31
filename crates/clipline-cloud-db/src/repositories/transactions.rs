use chrono::{DateTime, Utc};
use serde_json::json;
use sqlx::{types::Json, Postgres, Sqlite};

use super::{
    AbortUploadOutcome, AdminAction, BulkVisibilityUpdate, CreateUploadBundleOutcome,
    FinalizeUploadOutcome, MergeGameCategoryOutcome, Repositories, SeparateGameCategoryNameOutcome,
    RECORD_VIDEO_OPTIMIZATION_SQL, UPDATE_SOURCE_METADATA_SQL,
};
use crate::{
    now_utc, Database, DbResult, NewAuditLogEntry, NewClip, NewClipMarker, NewGameCategory,
    NewGameCategoryName, NewJob, NewUploadSession, NewUser, UploadSession, User,
};

impl Repositories {
    pub async fn reconcile_game_categories(&self) -> DbResult<()> {
        for name in self.game_categories.list_distinct_clip_names().await? {
            self.ensure_game_category(&name).await?;
        }
        Ok(())
    }

    pub async fn ensure_game_category(&self, reported_name: &str) -> DbResult<()> {
        match &self.game_categories.database {
            Database::Sqlite(pool) => {
                let mut transaction = pool.begin_with("BEGIN IMMEDIATE").await?;
                let _ = ensure_game_category_sqlite(&mut transaction, reported_name).await?;
                transaction.commit().await?;
            }
            Database::Postgres(pool) => {
                let mut transaction = pool.begin().await?;
                let _ = ensure_game_category_postgres(&mut transaction, reported_name).await?;
                transaction.commit().await?;
            }
        }
        Ok(())
    }

    pub async fn update_game_category_with_audit(
        &self,
        id: &str,
        update: &NewGameCategory,
        audit: &NewAuditLogEntry,
    ) -> DbResult<bool> {
        match &self.game_categories.database {
            Database::Sqlite(pool) => {
                let mut transaction = pool.begin_with("BEGIN IMMEDIATE").await?;
                let rows = sqlx::query(
                    "UPDATE game_categories
                     SET display_name = ?, steamgriddb_game_id = ?, artwork_kind = ?,
                         artwork_id = ?, artwork_url = ?, artwork_thumb_url = ?,
                         video_artwork_id = ?, video_artwork_url = ?, video_artwork_thumb_url = ?,
                         icon_artwork_id = ?, icon_artwork_url = ?, icon_artwork_thumb_url = ?,
                         updated_at = ?
                     WHERE id = ?",
                )
                .bind(&update.display_name)
                .bind(update.steamgriddb_game_id)
                .bind(update.artwork_kind.as_deref())
                .bind(update.artwork_id)
                .bind(update.artwork_url.as_deref())
                .bind(update.artwork_thumb_url.as_deref())
                .bind(update.video_artwork_id)
                .bind(update.video_artwork_url.as_deref())
                .bind(update.video_artwork_thumb_url.as_deref())
                .bind(update.icon_artwork_id)
                .bind(update.icon_artwork_url.as_deref())
                .bind(update.icon_artwork_thumb_url.as_deref())
                .bind(now_utc())
                .bind(id)
                .execute(&mut *transaction)
                .await?
                .rows_affected();
                if rows == 0 {
                    transaction.rollback().await?;
                    return Ok(false);
                }
                insert_audit_sqlite(&mut transaction, audit).await?;
                transaction.commit().await?;
            }
            Database::Postgres(pool) => {
                let mut transaction = pool.begin().await?;
                let rows = sqlx::query(
                    "UPDATE game_categories
                     SET display_name = $1, steamgriddb_game_id = $2, artwork_kind = $3,
                         artwork_id = $4, artwork_url = $5, artwork_thumb_url = $6,
                         video_artwork_id = $7, video_artwork_url = $8, video_artwork_thumb_url = $9,
                         icon_artwork_id = $10, icon_artwork_url = $11, icon_artwork_thumb_url = $12,
                         updated_at = $13
                     WHERE id = $14",
                )
                .bind(&update.display_name)
                .bind(update.steamgriddb_game_id)
                .bind(update.artwork_kind.as_deref())
                .bind(update.artwork_id)
                .bind(update.artwork_url.as_deref())
                .bind(update.artwork_thumb_url.as_deref())
                .bind(update.video_artwork_id)
                .bind(update.video_artwork_url.as_deref())
                .bind(update.video_artwork_thumb_url.as_deref())
                .bind(update.icon_artwork_id)
                .bind(update.icon_artwork_url.as_deref())
                .bind(update.icon_artwork_thumb_url.as_deref())
                .bind(now_utc())
                .bind(id)
                .execute(&mut *transaction)
                .await?
                .rows_affected();
                if rows == 0 {
                    transaction.rollback().await?;
                    return Ok(false);
                }
                insert_audit_postgres(&mut transaction, audit).await?;
                transaction.commit().await?;
            }
        }
        Ok(true)
    }

    /// Deletes terminal jobs (`dead`/`failed`) and clears `last_error` on jobs
    /// that are still pending or running, atomically with the audit entry.
    /// Only errors recorded before the request cutoff are cleared, so a
    /// failure a worker records while the clear is running survives. Returns
    /// (terminal jobs deleted, error messages cleared).
    pub async fn clear_job_errors_with_audit(
        &self,
        actor_user_id: Option<&str>,
        ip_address: Option<&str>,
    ) -> DbResult<(u64, u64)> {
        match &self.jobs.database {
            Database::Sqlite(pool) => {
                let mut transaction = pool.begin_with("BEGIN IMMEDIATE").await?;
                let cutoff = now_utc();
                let deleted = sqlx::query("DELETE FROM jobs WHERE status IN ('dead', 'failed')")
                    .execute(&mut *transaction)
                    .await?
                    .rows_affected();
                let cleared = sqlx::query(
                    "UPDATE jobs
                     SET last_error = NULL, updated_at = ?
                     WHERE last_error IS NOT NULL
                       AND status IN ('pending', 'running')
                       AND updated_at < ?",
                )
                .bind(cutoff)
                .bind(cutoff)
                .execute(&mut *transaction)
                .await?
                .rows_affected();
                let entry =
                    clear_job_errors_audit_entry(actor_user_id, ip_address, deleted, cleared);
                insert_audit_sqlite(&mut transaction, &entry).await?;
                transaction.commit().await?;
                Ok((deleted, cleared))
            }
            Database::Postgres(pool) => {
                let mut transaction = pool.begin().await?;
                let cutoff = now_utc();
                let deleted = sqlx::query("DELETE FROM jobs WHERE status IN ('dead', 'failed')")
                    .execute(&mut *transaction)
                    .await?
                    .rows_affected();
                let cleared = sqlx::query(crate::postgres_static(
                    "UPDATE jobs
                     SET last_error = NULL, updated_at = ?
                     WHERE last_error IS NOT NULL
                       AND status IN ('pending', 'running')
                       AND updated_at < ?",
                ))
                .bind(cutoff)
                .bind(cutoff)
                .execute(&mut *transaction)
                .await?
                .rows_affected();
                let entry =
                    clear_job_errors_audit_entry(actor_user_id, ip_address, deleted, cleared);
                insert_audit_postgres(&mut transaction, &entry).await?;
                transaction.commit().await?;
                Ok((deleted, cleared))
            }
        }
    }

    pub async fn merge_game_categories(
        &self,
        source_id: &str,
        destination_id: &str,
        audit: Option<&NewAuditLogEntry>,
    ) -> DbResult<MergeGameCategoryOutcome> {
        match &self.game_categories.database {
            Database::Sqlite(pool) => {
                let mut transaction = pool.begin_with("BEGIN IMMEDIATE").await?;
                let outcome =
                    merge_game_categories_sqlite(&mut transaction, source_id, destination_id)
                        .await?;
                if outcome == MergeGameCategoryOutcome::Merged {
                    if let Some(audit) = audit {
                        insert_audit_sqlite(&mut transaction, audit).await?;
                    }
                    transaction.commit().await?;
                } else {
                    transaction.rollback().await?;
                }
                Ok(outcome)
            }
            Database::Postgres(pool) => {
                let mut transaction = pool.begin().await?;
                let outcome =
                    merge_game_categories_postgres(&mut transaction, source_id, destination_id)
                        .await?;
                if outcome == MergeGameCategoryOutcome::Merged {
                    if let Some(audit) = audit {
                        insert_audit_postgres(&mut transaction, audit).await?;
                    }
                    transaction.commit().await?;
                } else {
                    transaction.rollback().await?;
                }
                Ok(outcome)
            }
        }
    }

    pub async fn separate_game_category_name(
        &self,
        category_id: &str,
        name_id: &str,
        audit: Option<&NewAuditLogEntry>,
    ) -> DbResult<SeparateGameCategoryNameOutcome> {
        match &self.game_categories.database {
            Database::Sqlite(pool) => {
                let mut transaction = pool.begin_with("BEGIN IMMEDIATE").await?;
                let outcome =
                    separate_game_category_name_sqlite(&mut transaction, category_id, name_id)
                        .await?;
                if matches!(outcome, SeparateGameCategoryNameOutcome::Created(_)) {
                    if let Some(audit) = audit {
                        insert_audit_sqlite(&mut transaction, audit).await?;
                    }
                    transaction.commit().await?;
                } else {
                    transaction.rollback().await?;
                }
                Ok(outcome)
            }
            Database::Postgres(pool) => {
                let mut transaction = pool.begin().await?;
                let outcome =
                    separate_game_category_name_postgres(&mut transaction, category_id, name_id)
                        .await?;
                if matches!(outcome, SeparateGameCategoryNameOutcome::Created(_)) {
                    if let Some(audit) = audit {
                        insert_audit_postgres(&mut transaction, audit).await?;
                    }
                    transaction.commit().await?;
                } else {
                    transaction.rollback().await?;
                }
                Ok(outcome)
            }
        }
    }

    pub async fn bulk_soft_delete_clips_with_audit(
        &self,
        owner_user_id: &str,
        clip_ids: &[String],
        actor_user_id: Option<&str>,
        ip_address: Option<&str>,
    ) -> DbResult<usize> {
        match &self.clips.database {
            Database::Sqlite(pool) => {
                let mut transaction = pool.begin_with("BEGIN IMMEDIATE").await?;
                for clip_id in clip_ids {
                    let now = now_utc();
                    let rows = sqlx::query(
                        "UPDATE clips
                         SET status = 'deleted', deleted_at = ?, updated_at = ?
                         WHERE id = ? AND owner_user_id = ? AND deleted_at IS NULL",
                    )
                    .bind(now)
                    .bind(now)
                    .bind(clip_id)
                    .bind(owner_user_id)
                    .execute(&mut *transaction)
                    .await?
                    .rows_affected();
                    if rows != 1 {
                        return Err(sqlx::Error::RowNotFound.into());
                    }

                    let entry = bulk_audit_entry(
                        actor_user_id,
                        ip_address,
                        "clip.deleted",
                        clip_id,
                        Json(json!({ "bulk": true })),
                    );
                    insert_audit_sqlite(&mut transaction, &entry).await?;
                }
                transaction.commit().await?;
            }
            Database::Postgres(pool) => {
                let mut transaction = pool.begin().await?;
                let update_sql = crate::postgres_static(
                    "UPDATE clips
                     SET status = 'deleted', deleted_at = ?, updated_at = ?
                     WHERE id = ? AND owner_user_id = ? AND deleted_at IS NULL",
                );
                for clip_id in clip_ids {
                    let now = now_utc();
                    let rows = sqlx::query(update_sql.clone())
                        .bind(now)
                        .bind(now)
                        .bind(clip_id)
                        .bind(owner_user_id)
                        .execute(&mut *transaction)
                        .await?
                        .rows_affected();
                    if rows != 1 {
                        return Err(sqlx::Error::RowNotFound.into());
                    }

                    let entry = bulk_audit_entry(
                        actor_user_id,
                        ip_address,
                        "clip.deleted",
                        clip_id,
                        Json(json!({ "bulk": true })),
                    );
                    insert_audit_postgres(&mut transaction, &entry).await?;
                }
                transaction.commit().await?;
            }
        }

        Ok(clip_ids.len())
    }

    pub async fn bulk_set_visibility_with_audit(
        &self,
        owner_user_id: &str,
        ids: Vec<String>,
        visibility: &str,
        generate_share_id: fn() -> String,
        actor_user_id: Option<&str>,
        ip_address: Option<&str>,
    ) -> DbResult<Option<Vec<BulkVisibilityUpdate>>> {
        const UPDATE_SQL: &str = update_visibility_sql!("public_share_id");
        let mut updates = ids
            .into_iter()
            .map(|clip_id| BulkVisibilityUpdate {
                clip_id,
                public_share_id: (visibility != "private").then(generate_share_id),
            })
            .collect::<Vec<_>>();
        match &self.clips.database {
            Database::Sqlite(pool) => {
                let mut transaction = pool.begin_with("BEGIN IMMEDIATE").await?;
                for update in &mut updates {
                    let Some(share_id) = sqlx::query_scalar(UPDATE_SQL)
                        .bind(visibility)
                        .bind(visibility)
                        .bind(update.public_share_id.take())
                        .bind(now_utc())
                        .bind(&update.clip_id)
                        .bind(owner_user_id)
                        .fetch_optional(&mut *transaction)
                        .await?
                    else {
                        return Ok(None);
                    };
                    update.public_share_id = share_id;

                    let entry = bulk_audit_entry(
                        actor_user_id,
                        ip_address,
                        "clip.visibility_changed",
                        &update.clip_id,
                        Json(json!({ "visibility": visibility, "bulk": true })),
                    );
                    insert_audit_sqlite(&mut transaction, &entry).await?;
                }
                transaction.commit().await?;
            }
            Database::Postgres(pool) => {
                let mut transaction = pool.begin().await?;
                let update_sql = crate::postgres_static(UPDATE_SQL);
                // Acquire row locks in a consistent order without changing response order.
                let mut ordered: Vec<_> = updates.iter_mut().collect();
                ordered.sort_unstable_by(|a, b| a.clip_id.cmp(&b.clip_id));
                for update in ordered {
                    let Some(share_id) = sqlx::query_scalar(update_sql.clone())
                        .bind(visibility)
                        .bind(visibility)
                        .bind(update.public_share_id.take())
                        .bind(now_utc())
                        .bind(&update.clip_id)
                        .bind(owner_user_id)
                        .fetch_optional(&mut *transaction)
                        .await?
                    else {
                        return Ok(None);
                    };
                    update.public_share_id = share_id;

                    let entry = bulk_audit_entry(
                        actor_user_id,
                        ip_address,
                        "clip.visibility_changed",
                        &update.clip_id,
                        Json(json!({ "visibility": visibility, "bulk": true })),
                    );
                    insert_audit_postgres(&mut transaction, &entry).await?;
                }
                transaction.commit().await?;
            }
        }

        Ok(Some(updates))
    }

    pub async fn purge_user_if_current(
        &self,
        action: AdminAction<'_>,
        ip_address: &str,
    ) -> DbResult<bool> {
        let target = action.target;
        if !action.authorized()
            || action.actor.id == target.id
            || action.owner_user_id == Some(target.id.as_str())
        {
            return Ok(false);
        }
        let mut audit = NewAuditLogEntry::new("user.purged");
        audit.actor_user_id = Some(action.actor.id.clone());
        audit.target_type = Some("user".into());
        audit.target_id = Some(target.id.clone());
        audit.metadata_json = Some(Json(json!({ "username": target.username })));
        audit.ip_address = Some(ip_address.into());

        // Snapshot the exact keys under the same locks as deletion. The queue has no
        // foreign keys to the account, and the worker never needs to recover its rows.
        macro_rules! purge {
            ($tx:ident, $sql:path, $lock:literal, $insert_audit:ident) => {{
                let queued = sqlx::query($sql(concat!(
                    "WITH uploads AS (SELECT storage_key, storage_upload_id, status
                         FROM upload_sessions WHERE user_id = ? ", $lock, "),
                     owned AS (SELECT storage_key, poster_key, thumbnail_key
                         FROM clips WHERE owner_user_id = ? ", $lock, "),
                     work(storage_key, upload_id) AS (
                         SELECT storage_key, '' FROM uploads
                         UNION ALL SELECT storage_key, storage_upload_id FROM uploads
                             WHERE status <> 'completed' AND storage_upload_id IS NOT NULL
                         UNION ALL SELECT storage_key, '' FROM owned
                         UNION ALL SELECT poster_key, '' FROM owned
                         UNION ALL SELECT thumbnail_key, '' FROM owned
                         UNION ALL SELECT avatar_key, '' FROM users WHERE id = ?
                     )
                     INSERT INTO purge_cleanup(storage_key, upload_id, next_run_at)
                     SELECT storage_key, upload_id, ? FROM work WHERE storage_key IS NOT NULL
                     ON CONFLICT DO NOTHING"
                )))
                .bind(&target.id)
                .bind(&target.id)
                .bind(&target.id)
                .bind(audit.created_at)
                .execute(&mut *$tx)
                .await?;
                if queued.rows_affected() > 0 {
                    sqlx::query($sql(
                        "UPDATE jobs SET next_run_at = ? WHERE kind = 'cleanup_clip'
                         AND status = 'pending' AND next_run_at > ?",
                    ))
                    .bind(audit.created_at)
                    .bind(audit.created_at)
                    .execute(&mut *$tx)
                    .await?;
                }
                for statement in [
                    "DELETE FROM upload_sessions WHERE user_id = ?",
                    "DELETE FROM jobs WHERE target_type = 'clip' AND target_id IN
                        (SELECT id FROM clips WHERE owner_user_id = ?)",
                    "DELETE FROM clip_comments WHERE user_id = ?",
                    "DELETE FROM sessions WHERE user_id = ?",
                    "DELETE FROM device_tokens WHERE user_id = ?",
                    "DELETE FROM reset_password_tokens WHERE user_id = ?",
                    "DELETE FROM invitation_tokens WHERE created_by_user_id = ?",
                    "UPDATE audit_log SET actor_user_id = NULL WHERE actor_user_id = ?",
                    "DELETE FROM clips WHERE owner_user_id = ?",
                    "DELETE FROM users WHERE id = ?",
                ] {
                    sqlx::query($sql(statement))
                        .bind(&target.id)
                        .execute(&mut *$tx)
                        .await?;
                }
                $insert_audit(&mut $tx, &audit).await?;
                $tx.commit().await?;
                Ok(true)
            }};
        }
        match &self.users.database {
            Database::Sqlite(pool) => {
                let mut tx = pool.begin_with("BEGIN IMMEDIATE").await?;
                if !admin_action_current_sqlite(&mut tx, action).await? {
                    return Ok(false);
                }
                purge!(tx, std::convert::identity, "", insert_audit_sqlite)
            }
            Database::Postgres(pool) => {
                let mut tx = pool.begin().await?;
                if !lock_admin_action_postgres(&mut tx, action).await? {
                    return Ok(false);
                }
                purge!(
                    tx,
                    crate::postgres_static,
                    "ORDER BY id FOR UPDATE",
                    insert_audit_postgres
                )
            }
        }
    }

    pub async fn update_password_and_revoke_credentials(
        &self,
        user_id: &str,
        password_hash: &str,
    ) -> DbResult<()> {
        self.reset_password_and_revoke_credentials(user_id, password_hash, false)
            .await
    }

    pub async fn reset_password_and_revoke_credentials(
        &self,
        user_id: &str,
        password_hash: &str,
        requires_setup: bool,
    ) -> DbResult<()> {
        let now = now_utc();
        match &self.users.database {
            Database::Sqlite(pool) => {
                let mut transaction = pool.begin_with("BEGIN IMMEDIATE").await?;
                update_password_and_revoke_sqlite(&mut transaction, user_id, password_hash, now)
                    .await?;
                sqlx::query("UPDATE users SET password_change_required = ? WHERE id = ?")
                    .bind(requires_setup)
                    .bind(user_id)
                    .execute(&mut *transaction)
                    .await?;
                transaction.commit().await?;
            }
            Database::Postgres(pool) => {
                let mut transaction = pool.begin().await?;
                update_password_and_revoke_postgres(&mut transaction, user_id, password_hash, now)
                    .await?;
                sqlx::query("UPDATE users SET password_change_required = $1 WHERE id = $2")
                    .bind(requires_setup)
                    .bind(user_id)
                    .execute(&mut *transaction)
                    .await?;
                transaction.commit().await?;
            }
        }
        Ok(())
    }

    pub async fn update_user_if_current(
        &self,
        existing: &User,
        display_name: Option<&str>,
        role: &str,
        disabled: bool,
        quota: Option<i64>,
    ) -> DbResult<bool> {
        let now = now_utc();
        match &self.users.database {
            Database::Sqlite(pool) => {
                let mut tx = pool.begin_with("BEGIN IMMEDIATE").await?;
                let changed = sqlx::query("UPDATE users SET display_name = ?, role = ?, is_disabled = ?, storage_quota_bytes = ?, updated_at = ? WHERE id = ? AND updated_at = ?")
                    .bind(display_name).bind(role).bind(disabled).bind(quota).bind(now).bind(&existing.id).bind(existing.updated_at).execute(&mut *tx).await?.rows_affected();
                if changed != 1 {
                    return Ok(false);
                }
                if disabled || role != existing.role {
                    sqlx::query("UPDATE sessions SET revoked_at = COALESCE(revoked_at, ?) WHERE user_id = ?").bind(now).bind(&existing.id).execute(&mut *tx).await?;
                    sqlx::query("UPDATE device_tokens SET revoked_at = COALESCE(revoked_at, ?) WHERE user_id = ?").bind(now).bind(&existing.id).execute(&mut *tx).await?;
                    sqlx::query("UPDATE reset_password_tokens SET used_at = COALESCE(used_at, ?) WHERE user_id = ?").bind(now).bind(&existing.id).execute(&mut *tx).await?;
                    sqlx::query("UPDATE invitation_tokens SET used_at = COALESCE(used_at, ?) WHERE created_by_user_id = ?").bind(now).bind(&existing.id).execute(&mut *tx).await?;
                }
                tx.commit().await?;
            }
            Database::Postgres(pool) => {
                let mut tx = pool.begin().await?;
                let changed = sqlx::query("UPDATE users SET display_name = $1, role = $2, is_disabled = $3, storage_quota_bytes = $4, updated_at = $5 WHERE id = $6 AND updated_at = $7")
                    .bind(display_name).bind(role).bind(disabled).bind(quota).bind(now).bind(&existing.id).bind(existing.updated_at).execute(&mut *tx).await?.rows_affected();
                if changed != 1 {
                    return Ok(false);
                }
                if disabled || role != existing.role {
                    sqlx::query("UPDATE sessions SET revoked_at = COALESCE(revoked_at, $1) WHERE user_id = $2").bind(now).bind(&existing.id).execute(&mut *tx).await?;
                    sqlx::query("UPDATE device_tokens SET revoked_at = COALESCE(revoked_at, $1) WHERE user_id = $2").bind(now).bind(&existing.id).execute(&mut *tx).await?;
                    sqlx::query("UPDATE reset_password_tokens SET used_at = COALESCE(used_at, $1) WHERE user_id = $2").bind(now).bind(&existing.id).execute(&mut *tx).await?;
                    sqlx::query("UPDATE invitation_tokens SET used_at = COALESCE(used_at, $1) WHERE created_by_user_id = $2").bind(now).bind(&existing.id).execute(&mut *tx).await?;
                }
                tx.commit().await?;
            }
        }
        Ok(true)
    }

    pub async fn redeem_reset_password_token(
        &self,
        token_id: &str,
        user_id: &str,
        password_hash: &str,
        now: DateTime<Utc>,
    ) -> DbResult<bool> {
        match &self.users.database {
            Database::Sqlite(pool) => {
                let mut transaction = pool.begin_with("BEGIN IMMEDIATE").await?;
                let consumed = sqlx::query(
                    "UPDATE reset_password_tokens
                     SET used_at = ?
                     WHERE id = ? AND user_id = ? AND used_at IS NULL AND expires_at > ? AND EXISTS (SELECT 1 FROM users WHERE users.id = reset_password_tokens.user_id AND users.is_disabled = FALSE)",
                )
                .bind(now)
                .bind(token_id)
                .bind(user_id)
                .bind(now)
                .execute(&mut *transaction)
                .await?
                .rows_affected();
                if consumed != 1 {
                    return Ok(false);
                }
                update_password_and_revoke_sqlite(&mut transaction, user_id, password_hash, now)
                    .await?;
                transaction.commit().await?;
            }
            Database::Postgres(pool) => {
                let mut transaction = pool.begin().await?;
                sqlx::query("SELECT id FROM users WHERE id = $1 FOR UPDATE")
                    .bind(user_id)
                    .fetch_one(&mut *transaction)
                    .await?;
                let consumed = sqlx::query(
                    "UPDATE reset_password_tokens
                     SET used_at = $1
                     WHERE id = $2 AND user_id = $3 AND used_at IS NULL AND expires_at > $4 AND EXISTS (SELECT 1 FROM users WHERE users.id = reset_password_tokens.user_id AND users.is_disabled = FALSE)",
                )
                .bind(now)
                .bind(token_id)
                .bind(user_id)
                .bind(now)
                .execute(&mut *transaction)
                .await?
                .rows_affected();
                if consumed != 1 {
                    return Ok(false);
                }
                update_password_and_revoke_postgres(&mut transaction, user_id, password_hash, now)
                    .await?;
                transaction.commit().await?;
            }
        }
        Ok(true)
    }

    pub async fn redeem_invitation_token(
        &self,
        token_id: &str,
        presented_token_hash: &str,
        new_user: &NewUser,
        now: DateTime<Utc>,
    ) -> DbResult<bool> {
        match &self.users.database {
            Database::Sqlite(pool) => {
                let mut transaction = pool.begin_with("BEGIN IMMEDIATE").await?;
                let consumed = sqlx::query(
                    "UPDATE invitation_tokens
                     SET claimed_at = COALESCE(claimed_at, ?), used_at = ?
                     WHERE id = ? AND used_at IS NULL AND expires_at > ?
                       AND EXISTS (SELECT 1 FROM users WHERE users.id = invitation_tokens.created_by_user_id AND users.is_disabled = FALSE AND users.role = 'admin')
                       AND (
                         (token_hash = ? AND claim_token_hash IS NULL AND claimed_at IS NULL)
                         OR claim_token_hash = ?
                       )",
                )
                .bind(now)
                .bind(now)
                .bind(token_id)
                .bind(now)
                .bind(presented_token_hash)
                .bind(presented_token_hash)
                .execute(&mut *transaction)
                .await?
                .rows_affected();
                if consumed != 1 {
                    return Ok(false);
                }
                if let Some(email) = &new_user.email {
                    let taken: (bool,) = sqlx::query_as(
                        "SELECT EXISTS(SELECT 1 FROM users WHERE LOWER(email) = LOWER(?))",
                    )
                    .bind(email)
                    .fetch_one(&mut *transaction)
                    .await?;
                    if taken.0 {
                        // A conflicting email consumes the submitted invitation;
                        // it cannot be reused as an account-enumeration oracle.
                        transaction.commit().await?;
                        return Ok(false);
                    }
                }
                insert_user_sqlite(&mut transaction, new_user).await?;
                transaction.commit().await?;
            }
            Database::Postgres(pool) => {
                let mut transaction = pool.begin().await?;
                let consumed = sqlx::query(
                    "UPDATE invitation_tokens
                     SET claimed_at = COALESCE(claimed_at, $1), used_at = $2
                     WHERE id = $3 AND used_at IS NULL AND expires_at > $4
                       AND EXISTS (SELECT 1 FROM users WHERE users.id = invitation_tokens.created_by_user_id AND users.is_disabled = FALSE AND users.role = 'admin')
                       AND (
                         (token_hash = $5 AND claim_token_hash IS NULL AND claimed_at IS NULL)
                         OR claim_token_hash = $6
                       )",
                )
                .bind(now)
                .bind(now)
                .bind(token_id)
                .bind(now)
                .bind(presented_token_hash)
                .bind(presented_token_hash)
                .execute(&mut *transaction)
                .await?
                .rows_affected();
                if consumed != 1 {
                    return Ok(false);
                }
                if let Some(email) = &new_user.email {
                    let taken: (bool,) = sqlx::query_as(
                        "SELECT EXISTS(SELECT 1 FROM users WHERE LOWER(email) = LOWER($1))",
                    )
                    .bind(email)
                    .fetch_one(&mut *transaction)
                    .await?;
                    if taken.0 {
                        // A conflicting email consumes the submitted invitation;
                        // it cannot be reused as an account-enumeration oracle.
                        transaction.commit().await?;
                        return Ok(false);
                    }
                }
                insert_user_postgres(&mut transaction, new_user).await?;
                transaction.commit().await?;
            }
        }
        Ok(true)
    }

    pub async fn create_upload_bundle(
        &self,
        clip: &NewClip,
        session: &NewUploadSession,
        markers: &[NewClipMarker],
    ) -> DbResult<CreateUploadBundleOutcome> {
        let created_game_category = match &self.clips.database {
            Database::Sqlite(pool) => {
                let mut transaction = pool.begin_with("BEGIN IMMEDIATE").await?;
                let created = if let Some(game_name) = clip.game_name.as_deref() {
                    ensure_game_category_sqlite(&mut transaction, game_name).await?
                } else {
                    None
                };
                insert_clip_sqlite(&mut transaction, clip).await?;
                insert_upload_session_sqlite(&mut transaction, session).await?;
                for marker in markers {
                    insert_clip_marker_sqlite(&mut transaction, marker).await?;
                }
                transaction.commit().await?;
                created
            }
            Database::Postgres(pool) => {
                let mut transaction = pool.begin().await?;
                let created = if let Some(game_name) = clip.game_name.as_deref() {
                    ensure_game_category_postgres(&mut transaction, game_name).await?
                } else {
                    None
                };
                insert_clip_postgres(&mut transaction, clip).await?;
                insert_upload_session_postgres(&mut transaction, session).await?;
                for marker in markers {
                    insert_clip_marker_postgres(&mut transaction, marker).await?;
                }
                transaction.commit().await?;
                created
            }
        };
        Ok(CreateUploadBundleOutcome {
            created_game_category,
        })
    }

    pub async fn finalize_upload(
        &self,
        session_id: &str,
        clip_id: &str,
        expected_size_bytes: i64,
        validate_job: &NewJob,
    ) -> DbResult<FinalizeUploadOutcome> {
        match &self.upload_sessions.database {
            Database::Sqlite(pool) => {
                let mut transaction = pool.begin_with("BEGIN IMMEDIATE").await?;
                let outcome = finalize_upload_sqlite(
                    &mut transaction,
                    session_id,
                    clip_id,
                    expected_size_bytes,
                    validate_job,
                )
                .await?;
                if outcome != FinalizeUploadOutcome::NotMutable {
                    transaction.commit().await?;
                } else {
                    transaction.rollback().await?;
                }
                Ok(outcome)
            }
            Database::Postgres(pool) => {
                let mut transaction = pool.begin().await?;
                let outcome = finalize_upload_postgres(
                    &mut transaction,
                    session_id,
                    clip_id,
                    expected_size_bytes,
                    validate_job,
                )
                .await?;
                if outcome != FinalizeUploadOutcome::NotMutable {
                    transaction.commit().await?;
                } else {
                    transaction.rollback().await?;
                }
                Ok(outcome)
            }
        }
    }

    pub async fn expire_upload(
        &self,
        session: &UploadSession,
        now: DateTime<Utc>,
    ) -> DbResult<bool> {
        match &self.users.database {
            Database::Sqlite(pool) => {
                let mut tx = pool.begin_with("BEGIN IMMEDIATE").await?;
                let changed = sqlx::query("UPDATE upload_sessions SET status = 'aborted', updated_at = ? WHERE id = ? AND status IN ('created','uploading') AND expires_at <= ?")
                    .bind(now).bind(&session.id).bind(now).execute(&mut *tx).await?.rows_affected();
                if changed != 1 {
                    return Ok(false);
                }
                sqlx::query("DELETE FROM upload_parts WHERE upload_session_id = ?")
                    .bind(&session.id)
                    .execute(&mut *tx)
                    .await?;
                sqlx::query("UPDATE clips SET status = 'deleted', deleted_at = ?, updated_at = ? WHERE id = ?").bind(now).bind(now).bind(&session.clip_id).execute(&mut *tx).await?;
                tx.commit().await?;
            }
            Database::Postgres(pool) => {
                let mut tx = pool.begin().await?;
                let changed = sqlx::query("UPDATE upload_sessions SET status = 'aborted', updated_at = $1 WHERE id = $2 AND status IN ('created','uploading') AND expires_at <= $3")
                    .bind(now).bind(&session.id).bind(now).execute(&mut *tx).await?.rows_affected();
                if changed != 1 {
                    return Ok(false);
                }
                sqlx::query("DELETE FROM upload_parts WHERE upload_session_id = $1")
                    .bind(&session.id)
                    .execute(&mut *tx)
                    .await?;
                sqlx::query("UPDATE clips SET status = 'deleted', deleted_at = $1, updated_at = $2 WHERE id = $3").bind(now).bind(now).bind(&session.clip_id).execute(&mut *tx).await?;
                tx.commit().await?;
            }
        }
        Ok(true)
    }

    pub async fn abort_upload(
        &self,
        session_id: &str,
        clip_id: &str,
    ) -> DbResult<AbortUploadOutcome> {
        match &self.upload_sessions.database {
            Database::Sqlite(pool) => {
                let mut transaction = pool.begin_with("BEGIN IMMEDIATE").await?;
                let outcome = abort_upload_sqlite(&mut transaction, session_id, clip_id).await?;
                if outcome != AbortUploadOutcome::NotMutable {
                    transaction.commit().await?;
                } else {
                    transaction.rollback().await?;
                }
                Ok(outcome)
            }
            Database::Postgres(pool) => {
                let mut transaction = pool.begin().await?;
                let outcome = abort_upload_postgres(&mut transaction, session_id, clip_id).await?;
                if outcome != AbortUploadOutcome::NotMutable {
                    transaction.commit().await?;
                } else {
                    transaction.rollback().await?;
                }
                Ok(outcome)
            }
        }
    }

    pub async fn restore_failed_upload_bundle(
        &self,
        session_id: &str,
        clip_id: &str,
        failure_reason: &str,
    ) -> DbResult<bool> {
        let now = now_utc();
        match &self.upload_sessions.database {
            Database::Sqlite(pool) => {
                let mut transaction = pool.begin_with("BEGIN IMMEDIATE").await?;
                let clip_rows = sqlx::query(
                    "UPDATE clips
                     SET status = 'ready', quota_bytes = NULL, updated_at = ?
                     WHERE id = ? AND status = 'failed' AND deleted_at IS NULL",
                )
                .bind(now)
                .bind(clip_id)
                .execute(&mut *transaction)
                .await?
                .rows_affected();
                let upload_rows = sqlx::query(
                    "UPDATE upload_sessions
                     SET status = 'completed', failure_reason = NULL, failed_at = NULL, updated_at = ?
                     WHERE id = ? AND clip_id = ? AND status = 'failed' AND failure_reason = ?",
                )
                .bind(now)
                .bind(session_id)
                .bind(clip_id)
                .bind(failure_reason)
                .execute(&mut *transaction)
                .await?
                .rows_affected();
                if clip_rows == 1 && upload_rows == 1 {
                    transaction.commit().await?;
                    Ok(true)
                } else {
                    transaction.rollback().await?;
                    Ok(false)
                }
            }
            Database::Postgres(pool) => {
                let mut transaction = pool.begin().await?;
                let clip_rows = sqlx::query(
                    "UPDATE clips
                     SET status = 'ready', quota_bytes = NULL, updated_at = $1
                     WHERE id = $2 AND status = 'failed' AND deleted_at IS NULL",
                )
                .bind(now)
                .bind(clip_id)
                .execute(&mut *transaction)
                .await?
                .rows_affected();
                let upload_rows = sqlx::query(
                    "UPDATE upload_sessions
                     SET status = 'completed', failure_reason = NULL, failed_at = NULL, updated_at = $1
                     WHERE id = $2 AND clip_id = $3 AND status = 'failed' AND failure_reason = $4",
                )
                .bind(now)
                .bind(session_id)
                .bind(clip_id)
                .bind(failure_reason)
                .execute(&mut *transaction)
                .await?
                .rows_affected();
                if clip_rows == 1 && upload_rows == 1 {
                    transaction.commit().await?;
                    Ok(true)
                } else {
                    transaction.rollback().await?;
                    Ok(false)
                }
            }
        }
    }

    pub async fn delete_upload_bundle(&self, session_id: &str, clip_id: &str) -> DbResult<()> {
        match &self.upload_sessions.database {
            Database::Sqlite(pool) => {
                let mut transaction = pool.begin_with("BEGIN IMMEDIATE").await?;
                sqlx::query("DELETE FROM upload_sessions WHERE id = ? AND clip_id = ?")
                    .bind(session_id)
                    .bind(clip_id)
                    .execute(&mut *transaction)
                    .await?;
                sqlx::query("DELETE FROM clips WHERE id = ?")
                    .bind(clip_id)
                    .execute(&mut *transaction)
                    .await?;
                transaction.commit().await?;
            }
            Database::Postgres(pool) => {
                let mut transaction = pool.begin().await?;
                sqlx::query("DELETE FROM upload_sessions WHERE id = $1 AND clip_id = $2")
                    .bind(session_id)
                    .bind(clip_id)
                    .execute(&mut *transaction)
                    .await?;
                sqlx::query("DELETE FROM clips WHERE id = $1")
                    .bind(clip_id)
                    .execute(&mut *transaction)
                    .await?;
                transaction.commit().await?;
            }
        }
        Ok(())
    }

    /// Points a clip at its optimized source and records the outcome in one
    /// transaction, so a retry never mistakes an optimized source for an
    /// unprocessed one and encodes it again.
    #[allow(clippy::too_many_arguments)]
    pub async fn record_optimized_source(
        &self,
        id: &str,
        file_size_bytes: i64,
        checksum_sha256: &str,
        container: Option<&str>,
        duration_ms: Option<i64>,
        width: Option<i64>,
        height: Option<i64>,
        fps: Option<f64>,
        video_codec: Option<&str>,
        audio_codec: Option<&str>,
        outcome: &str,
    ) -> DbResult<()> {
        let now = now_utc();
        match &self.clips.database {
            Database::Sqlite(pool) => {
                let mut transaction = pool.begin_with("BEGIN IMMEDIATE").await?;
                sqlx::query(UPDATE_SOURCE_METADATA_SQL)
                    .bind(file_size_bytes)
                    .bind(checksum_sha256)
                    .bind(container)
                    .bind(duration_ms)
                    .bind(width)
                    .bind(height)
                    .bind(fps)
                    .bind(video_codec)
                    .bind(audio_codec)
                    .bind(now)
                    .bind(id)
                    .execute(&mut *transaction)
                    .await?;
                sqlx::query(RECORD_VIDEO_OPTIMIZATION_SQL)
                    .bind(outcome)
                    .bind(now)
                    .bind(id)
                    .execute(&mut *transaction)
                    .await?;
                transaction.commit().await?;
            }
            Database::Postgres(pool) => {
                let mut transaction = pool.begin().await?;
                sqlx::query(crate::postgres_static(UPDATE_SOURCE_METADATA_SQL))
                    .bind(file_size_bytes)
                    .bind(checksum_sha256)
                    .bind(container)
                    .bind(duration_ms)
                    .bind(width)
                    .bind(height)
                    .bind(fps)
                    .bind(video_codec)
                    .bind(audio_codec)
                    .bind(now)
                    .bind(id)
                    .execute(&mut *transaction)
                    .await?;
                sqlx::query(crate::postgres_static(RECORD_VIDEO_OPTIMIZATION_SQL))
                    .bind(outcome)
                    .bind(now)
                    .bind(id)
                    .execute(&mut *transaction)
                    .await?;
                transaction.commit().await?;
            }
        }
        Ok(())
    }
}

async fn ensure_game_category_sqlite(
    transaction: &mut sqlx::Transaction<'_, Sqlite>,
    reported_name: &str,
) -> Result<Option<NewGameCategory>, sqlx::Error> {
    if sqlx::query_scalar::<_, String>(
        "SELECT category_id FROM game_category_names WHERE LOWER(reported_name) = LOWER(?)",
    )
    .bind(reported_name)
    .fetch_optional(&mut **transaction)
    .await?
    .is_some()
    {
        return Ok(None);
    }

    let category = NewGameCategory::new(reported_name);
    let name = NewGameCategoryName::new(&category.id, reported_name);
    sqlx::query(
        "INSERT INTO game_categories
           (id, display_name, steamgriddb_game_id, artwork_kind, artwork_id,
            artwork_url, artwork_thumb_url, created_at, updated_at)
         VALUES (?, ?, NULL, NULL, NULL, NULL, NULL, ?, ?)",
    )
    .bind(&category.id)
    .bind(&category.display_name)
    .bind(category.created_at)
    .bind(category.updated_at)
    .execute(&mut **transaction)
    .await?;
    let inserted = sqlx::query(
        "INSERT INTO game_category_names
           (id, category_id, reported_name, created_at, updated_at)
         VALUES (?, ?, ?, ?, ?)
         ON CONFLICT DO NOTHING",
    )
    .bind(&name.id)
    .bind(&name.category_id)
    .bind(&name.reported_name)
    .bind(name.created_at)
    .bind(name.updated_at)
    .execute(&mut **transaction)
    .await?
    .rows_affected();
    if inserted == 0 {
        sqlx::query("DELETE FROM game_categories WHERE id = ?")
            .bind(&category.id)
            .execute(&mut **transaction)
            .await?;
        return Ok(None);
    }
    Ok(Some(category))
}

async fn ensure_game_category_postgres(
    transaction: &mut sqlx::Transaction<'_, Postgres>,
    reported_name: &str,
) -> Result<Option<NewGameCategory>, sqlx::Error> {
    if sqlx::query_scalar::<_, String>(
        "SELECT category_id FROM game_category_names WHERE LOWER(reported_name) = LOWER($1)",
    )
    .bind(reported_name)
    .fetch_optional(&mut **transaction)
    .await?
    .is_some()
    {
        return Ok(None);
    }

    let category = NewGameCategory::new(reported_name);
    let name = NewGameCategoryName::new(&category.id, reported_name);
    sqlx::query(
        "INSERT INTO game_categories
           (id, display_name, steamgriddb_game_id, artwork_kind, artwork_id,
            artwork_url, artwork_thumb_url, created_at, updated_at)
         VALUES ($1, $2, NULL, NULL, NULL, NULL, NULL, $3, $4)",
    )
    .bind(&category.id)
    .bind(&category.display_name)
    .bind(category.created_at)
    .bind(category.updated_at)
    .execute(&mut **transaction)
    .await?;
    let inserted = sqlx::query(
        "INSERT INTO game_category_names
           (id, category_id, reported_name, created_at, updated_at)
         VALUES ($1, $2, $3, $4, $5)
         ON CONFLICT DO NOTHING",
    )
    .bind(&name.id)
    .bind(&name.category_id)
    .bind(&name.reported_name)
    .bind(name.created_at)
    .bind(name.updated_at)
    .execute(&mut **transaction)
    .await?
    .rows_affected();
    if inserted == 0 {
        sqlx::query("DELETE FROM game_categories WHERE id = $1")
            .bind(&category.id)
            .execute(&mut **transaction)
            .await?;
        return Ok(None);
    }
    Ok(Some(category))
}

async fn merge_game_categories_sqlite(
    transaction: &mut sqlx::Transaction<'_, Sqlite>,
    source_id: &str,
    destination_id: &str,
) -> Result<MergeGameCategoryOutcome, sqlx::Error> {
    if !category_exists_sqlite(transaction, source_id).await? {
        return Ok(MergeGameCategoryOutcome::SourceNotFound);
    }
    if !category_exists_sqlite(transaction, destination_id).await? {
        return Ok(MergeGameCategoryOutcome::DestinationNotFound);
    }
    let now = now_utc();
    sqlx::query(
        "UPDATE game_category_names SET category_id = ?, updated_at = ? WHERE category_id = ?",
    )
    .bind(destination_id)
    .bind(now)
    .bind(source_id)
    .execute(&mut **transaction)
    .await?;
    sqlx::query("UPDATE game_categories SET updated_at = ? WHERE id = ?")
        .bind(now)
        .bind(destination_id)
        .execute(&mut **transaction)
        .await?;
    sqlx::query("DELETE FROM game_categories WHERE id = ?")
        .bind(source_id)
        .execute(&mut **transaction)
        .await?;
    Ok(MergeGameCategoryOutcome::Merged)
}

async fn merge_game_categories_postgres(
    transaction: &mut sqlx::Transaction<'_, Postgres>,
    source_id: &str,
    destination_id: &str,
) -> Result<MergeGameCategoryOutcome, sqlx::Error> {
    if !category_exists_postgres(transaction, source_id).await? {
        return Ok(MergeGameCategoryOutcome::SourceNotFound);
    }
    if !category_exists_postgres(transaction, destination_id).await? {
        return Ok(MergeGameCategoryOutcome::DestinationNotFound);
    }
    let now = now_utc();
    sqlx::query(
        "UPDATE game_category_names SET category_id = $1, updated_at = $2 WHERE category_id = $3",
    )
    .bind(destination_id)
    .bind(now)
    .bind(source_id)
    .execute(&mut **transaction)
    .await?;
    sqlx::query("UPDATE game_categories SET updated_at = $1 WHERE id = $2")
        .bind(now)
        .bind(destination_id)
        .execute(&mut **transaction)
        .await?;
    sqlx::query("DELETE FROM game_categories WHERE id = $1")
        .bind(source_id)
        .execute(&mut **transaction)
        .await?;
    Ok(MergeGameCategoryOutcome::Merged)
}

async fn separate_game_category_name_sqlite(
    transaction: &mut sqlx::Transaction<'_, Sqlite>,
    category_id: &str,
    name_id: &str,
) -> Result<SeparateGameCategoryNameOutcome, sqlx::Error> {
    if !category_exists_sqlite(transaction, category_id).await? {
        return Ok(SeparateGameCategoryNameOutcome::CategoryNotFound);
    }
    let name = sqlx::query_as::<_, (String, String)>(
        "SELECT category_id, reported_name FROM game_category_names WHERE id = ?",
    )
    .bind(name_id)
    .fetch_optional(&mut **transaction)
    .await?;
    let Some((actual_category_id, reported_name)) = name else {
        return Ok(SeparateGameCategoryNameOutcome::NameNotFound);
    };
    if actual_category_id != category_id {
        return Ok(SeparateGameCategoryNameOutcome::NameNotInCategory);
    }
    let count = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM game_category_names WHERE category_id = ?",
    )
    .bind(category_id)
    .fetch_one(&mut **transaction)
    .await?;
    if count < 2 {
        return Ok(SeparateGameCategoryNameOutcome::AlreadySeparate);
    }
    let category = NewGameCategory::new(&reported_name);
    insert_default_category_sqlite(transaction, &category).await?;
    let now = now_utc();
    sqlx::query("UPDATE game_category_names SET category_id = ?, updated_at = ? WHERE id = ?")
        .bind(&category.id)
        .bind(now)
        .bind(name_id)
        .execute(&mut **transaction)
        .await?;
    sqlx::query("UPDATE game_categories SET updated_at = ? WHERE id = ?")
        .bind(now)
        .bind(category_id)
        .execute(&mut **transaction)
        .await?;
    Ok(SeparateGameCategoryNameOutcome::Created(category.id))
}

async fn separate_game_category_name_postgres(
    transaction: &mut sqlx::Transaction<'_, Postgres>,
    category_id: &str,
    name_id: &str,
) -> Result<SeparateGameCategoryNameOutcome, sqlx::Error> {
    if sqlx::query_scalar::<_, String>("SELECT id FROM game_categories WHERE id = $1 FOR UPDATE")
        .bind(category_id)
        .fetch_optional(&mut **transaction)
        .await?
        .is_none()
    {
        return Ok(SeparateGameCategoryNameOutcome::CategoryNotFound);
    }
    let name = sqlx::query_as::<_, (String, String)>(
        "SELECT category_id, reported_name FROM game_category_names WHERE id = $1 FOR UPDATE",
    )
    .bind(name_id)
    .fetch_optional(&mut **transaction)
    .await?;
    let Some((actual_category_id, reported_name)) = name else {
        return Ok(SeparateGameCategoryNameOutcome::NameNotFound);
    };
    if actual_category_id != category_id {
        return Ok(SeparateGameCategoryNameOutcome::NameNotInCategory);
    }
    let count = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM game_category_names WHERE category_id = $1",
    )
    .bind(category_id)
    .fetch_one(&mut **transaction)
    .await?;
    if count < 2 {
        return Ok(SeparateGameCategoryNameOutcome::AlreadySeparate);
    }
    let category = NewGameCategory::new(&reported_name);
    insert_default_category_postgres(transaction, &category).await?;
    let now = now_utc();
    sqlx::query("UPDATE game_category_names SET category_id = $1, updated_at = $2 WHERE id = $3")
        .bind(&category.id)
        .bind(now)
        .bind(name_id)
        .execute(&mut **transaction)
        .await?;
    sqlx::query("UPDATE game_categories SET updated_at = $1 WHERE id = $2")
        .bind(now)
        .bind(category_id)
        .execute(&mut **transaction)
        .await?;
    Ok(SeparateGameCategoryNameOutcome::Created(category.id))
}

async fn category_exists_sqlite(
    transaction: &mut sqlx::Transaction<'_, Sqlite>,
    id: &str,
) -> Result<bool, sqlx::Error> {
    Ok(
        sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM game_categories WHERE id = ?")
            .bind(id)
            .fetch_one(&mut **transaction)
            .await?
            > 0,
    )
}

async fn category_exists_postgres(
    transaction: &mut sqlx::Transaction<'_, Postgres>,
    id: &str,
) -> Result<bool, sqlx::Error> {
    Ok(
        sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM game_categories WHERE id = $1")
            .bind(id)
            .fetch_one(&mut **transaction)
            .await?
            > 0,
    )
}

async fn insert_default_category_sqlite(
    transaction: &mut sqlx::Transaction<'_, Sqlite>,
    category: &NewGameCategory,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO game_categories
           (id, display_name, steamgriddb_game_id, artwork_kind, artwork_id,
            artwork_url, artwork_thumb_url, created_at, updated_at)
         VALUES (?, ?, NULL, NULL, NULL, NULL, NULL, ?, ?)",
    )
    .bind(&category.id)
    .bind(&category.display_name)
    .bind(category.created_at)
    .bind(category.updated_at)
    .execute(&mut **transaction)
    .await?;
    Ok(())
}

async fn insert_default_category_postgres(
    transaction: &mut sqlx::Transaction<'_, Postgres>,
    category: &NewGameCategory,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO game_categories
           (id, display_name, steamgriddb_game_id, artwork_kind, artwork_id,
            artwork_url, artwork_thumb_url, created_at, updated_at)
         VALUES ($1, $2, NULL, NULL, NULL, NULL, NULL, $3, $4)",
    )
    .bind(&category.id)
    .bind(&category.display_name)
    .bind(category.created_at)
    .bind(category.updated_at)
    .execute(&mut **transaction)
    .await?;
    Ok(())
}

pub(super) async fn admin_action_current_sqlite(
    tx: &mut sqlx::Transaction<'_, Sqlite>,
    action: AdminAction<'_>,
) -> DbResult<bool> {
    Ok(sqlx::query(
        "SELECT 1 FROM users WHERE id = ? AND role = ? AND is_disabled = ? AND updated_at = ?
         AND EXISTS (SELECT 1 FROM users WHERE id = ? AND role = ? AND NOT is_disabled AND updated_at = ?)
         AND EXISTS (SELECT 1 FROM app_settings WHERE id = 1 AND owner_user_id IS ?)",
    )
    .bind(&action.target.id)
    .bind(&action.target.role)
    .bind(action.target.is_disabled)
    .bind(action.target.updated_at)
    .bind(&action.actor.id)
    .bind(&action.actor.role)
    .bind(action.actor.updated_at)
    .bind(action.owner_user_id)
    .fetch_optional(&mut **tx)
    .await?
    .is_some())
}

pub(super) async fn lock_admin_action_postgres(
    tx: &mut sqlx::Transaction<'_, Postgres>,
    action: AdminAction<'_>,
) -> DbResult<bool> {
    // Ownership is stored separately from role. Serialize both with the mutation.
    if sqlx::query(
        "SELECT 1 FROM app_settings WHERE id = 1 AND owner_user_id IS NOT DISTINCT FROM $1 FOR SHARE",
    )
    .bind(action.owner_user_id)
    .fetch_optional(&mut **tx)
    .await?
    .is_none()
    {
        return Ok(false);
    }
    let mut users = [action.actor, action.target];
    users.sort_unstable_by_key(|user| &user.id);
    for user in users {
        if sqlx::query(
            "SELECT 1 FROM users WHERE id = $1 AND role = $2 AND is_disabled = $3 AND updated_at = $4 FOR UPDATE",
        )
        .bind(&user.id)
        .bind(&user.role)
        .bind(user.is_disabled)
        .bind(user.updated_at)
        .fetch_optional(&mut **tx)
        .await?
        .is_none()
        {
            return Ok(false);
        }
    }
    Ok(true)
}

async fn update_password_and_revoke_sqlite(
    transaction: &mut sqlx::Transaction<'_, Sqlite>,
    user_id: &str,
    password_hash: &str,
    now: DateTime<Utc>,
) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE users SET password_hash = ?, password_change_required = FALSE, updated_at = ? WHERE id = ?")
        .bind(password_hash)
        .bind(now)
        .bind(user_id)
        .execute(&mut **transaction)
        .await?;
    sqlx::query("DELETE FROM auth_password_attempts WHERE user_id = ?")
        .bind(user_id)
        .execute(&mut **transaction)
        .await?;
    sqlx::query("UPDATE sessions SET revoked_at = COALESCE(revoked_at, ?) WHERE user_id = ?")
        .bind(now)
        .bind(user_id)
        .execute(&mut **transaction)
        .await?;
    sqlx::query("UPDATE device_tokens SET revoked_at = COALESCE(revoked_at, ?) WHERE user_id = ?")
        .bind(now)
        .bind(user_id)
        .execute(&mut **transaction)
        .await?;
    sqlx::query(
        "UPDATE reset_password_tokens SET used_at = COALESCE(used_at, ?) WHERE user_id = ?",
    )
    .bind(now)
    .bind(user_id)
    .execute(&mut **transaction)
    .await?;
    Ok(())
}

async fn update_password_and_revoke_postgres(
    transaction: &mut sqlx::Transaction<'_, Postgres>,
    user_id: &str,
    password_hash: &str,
    now: DateTime<Utc>,
) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE users SET password_hash = $1, password_change_required = FALSE, updated_at = $2 WHERE id = $3")
        .bind(password_hash)
        .bind(now)
        .bind(user_id)
        .execute(&mut **transaction)
        .await?;
    sqlx::query("DELETE FROM auth_password_attempts WHERE user_id = $1")
        .bind(user_id)
        .execute(&mut **transaction)
        .await?;
    sqlx::query("UPDATE sessions SET revoked_at = COALESCE(revoked_at, $1) WHERE user_id = $2")
        .bind(now)
        .bind(user_id)
        .execute(&mut **transaction)
        .await?;
    sqlx::query(
        "UPDATE device_tokens SET revoked_at = COALESCE(revoked_at, $1) WHERE user_id = $2",
    )
    .bind(now)
    .bind(user_id)
    .execute(&mut **transaction)
    .await?;
    sqlx::query(
        "UPDATE reset_password_tokens SET used_at = COALESCE(used_at, $1) WHERE user_id = $2",
    )
    .bind(now)
    .bind(user_id)
    .execute(&mut **transaction)
    .await?;
    Ok(())
}

async fn insert_user_sqlite(
    transaction: &mut sqlx::Transaction<'_, Sqlite>,
    new: &NewUser,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO users (id, username, display_name, email, bio, avatar_key, password_hash, role, is_disabled, storage_quota_bytes, created_at, updated_at, last_login_at, password_change_required)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&new.id)
    .bind(&new.username)
    .bind(new.display_name.as_deref())
    .bind(new.email.as_deref())
    .bind(new.bio.as_deref())
    .bind(new.avatar_key.as_deref())
    .bind(&new.password_hash)
    .bind(&new.role)
    .bind(new.is_disabled)
    .bind(new.storage_quota_bytes)
    .bind(new.created_at)
    .bind(new.updated_at)
    .bind(new.last_login_at)
    .bind(new.password_change_required)
    .execute(&mut **transaction)
    .await?;
    Ok(())
}

async fn insert_user_postgres(
    transaction: &mut sqlx::Transaction<'_, Postgres>,
    new: &NewUser,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO users (id, username, display_name, email, bio, avatar_key, password_hash, role, is_disabled, storage_quota_bytes, created_at, updated_at, last_login_at, password_change_required)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14)",
    )
    .bind(&new.id)
    .bind(&new.username)
    .bind(new.display_name.as_deref())
    .bind(new.email.as_deref())
    .bind(new.bio.as_deref())
    .bind(new.avatar_key.as_deref())
    .bind(&new.password_hash)
    .bind(&new.role)
    .bind(new.is_disabled)
    .bind(new.storage_quota_bytes)
    .bind(new.created_at)
    .bind(new.updated_at)
    .bind(new.last_login_at)
    .bind(new.password_change_required)
    .execute(&mut **transaction)
    .await?;
    Ok(())
}

const INSERT_CLIP_SQL: &str =
    "INSERT INTO clips (
       id, owner_user_id, client_clip_id, title, description, game_name, game_id, game_executable, source_type,
       recorded_at, uploaded_at, duration_ms, file_size_bytes, width, height, fps, container,
       video_codec, audio_codec, checksum_sha256, visibility, status, storage_backend, storage_key,
       poster_key, thumbnail_key, public_share_id, view_count, created_at, updated_at, deleted_at
     )
     VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)";

const INSERT_UPLOAD_SESSION_SQL: &str =
    "INSERT INTO upload_sessions (
       id, clip_id, user_id, status, expected_size_bytes, received_size_bytes, part_size_bytes,
       storage_key, storage_upload_id, checksum_sha256, failure_reason, created_at, updated_at, completed_at, failed_at, expires_at
     )
     VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)";

const INSERT_CLIP_MARKER_SQL: &str =
    "INSERT INTO clip_markers (id, clip_id, kind, label, timestamp_ms, metadata_json, created_at)
     VALUES (?, ?, ?, ?, ?, ?, ?)";

const INSERT_ACTIVE_JOB_SQL: &str = "INSERT INTO jobs (
       id, kind, status, target_type, target_id, attempts, max_attempts, next_run_at,
       locked_by, locked_at, last_error, created_at, updated_at
     )
     VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
     ON CONFLICT DO NOTHING";

async fn insert_clip_sqlite(
    transaction: &mut sqlx::Transaction<'_, Sqlite>,
    new: &NewClip,
) -> Result<(), sqlx::Error> {
    let query = sqlx::query(INSERT_CLIP_SQL)
        .bind(&new.id)
        .bind(&new.owner_user_id)
        .bind(new.client_clip_id.as_deref())
        .bind(&new.title)
        .bind(new.description.as_deref())
        .bind(new.game_name.as_deref())
        .bind(new.game_id.as_deref())
        .bind(new.game_executable.as_deref())
        .bind(new.source_type.as_deref())
        .bind(new.recorded_at)
        .bind(new.uploaded_at)
        .bind(new.duration_ms)
        .bind(new.file_size_bytes)
        .bind(new.width)
        .bind(new.height)
        .bind(new.fps)
        .bind(new.container.as_deref())
        .bind(new.video_codec.as_deref())
        .bind(new.audio_codec.as_deref())
        .bind(new.checksum_sha256.as_deref())
        .bind(&new.visibility)
        .bind(&new.status)
        .bind(&new.storage_backend)
        .bind(new.storage_key.as_deref())
        .bind(new.poster_key.as_deref())
        .bind(new.thumbnail_key.as_deref())
        .bind(new.public_share_id.as_deref())
        .bind(new.view_count)
        .bind(new.created_at)
        .bind(new.updated_at)
        .bind(new.deleted_at);
    query.execute(&mut **transaction).await?;
    Ok(())
}

async fn insert_clip_postgres(
    transaction: &mut sqlx::Transaction<'_, Postgres>,
    new: &NewClip,
) -> Result<(), sqlx::Error> {
    let sql = crate::postgres_static(INSERT_CLIP_SQL);
    let query = sqlx::query(sql)
        .bind(&new.id)
        .bind(&new.owner_user_id)
        .bind(new.client_clip_id.as_deref())
        .bind(&new.title)
        .bind(new.description.as_deref())
        .bind(new.game_name.as_deref())
        .bind(new.game_id.as_deref())
        .bind(new.game_executable.as_deref())
        .bind(new.source_type.as_deref())
        .bind(new.recorded_at)
        .bind(new.uploaded_at)
        .bind(new.duration_ms)
        .bind(new.file_size_bytes)
        .bind(new.width)
        .bind(new.height)
        .bind(new.fps)
        .bind(new.container.as_deref())
        .bind(new.video_codec.as_deref())
        .bind(new.audio_codec.as_deref())
        .bind(new.checksum_sha256.as_deref())
        .bind(&new.visibility)
        .bind(&new.status)
        .bind(&new.storage_backend)
        .bind(new.storage_key.as_deref())
        .bind(new.poster_key.as_deref())
        .bind(new.thumbnail_key.as_deref())
        .bind(new.public_share_id.as_deref())
        .bind(new.view_count)
        .bind(new.created_at)
        .bind(new.updated_at)
        .bind(new.deleted_at);
    query.execute(&mut **transaction).await?;
    Ok(())
}

async fn insert_upload_session_sqlite(
    transaction: &mut sqlx::Transaction<'_, Sqlite>,
    new: &NewUploadSession,
) -> Result<(), sqlx::Error> {
    sqlx::query(INSERT_UPLOAD_SESSION_SQL)
        .bind(&new.id)
        .bind(&new.clip_id)
        .bind(&new.user_id)
        .bind(&new.status)
        .bind(new.expected_size_bytes)
        .bind(new.received_size_bytes)
        .bind(new.part_size_bytes)
        .bind(&new.storage_key)
        .bind(new.storage_upload_id.as_deref())
        .bind(new.checksum_sha256.as_deref())
        .bind(new.failure_reason.as_deref())
        .bind(new.created_at)
        .bind(new.updated_at)
        .bind(new.completed_at)
        .bind(new.failed_at)
        .bind(new.expires_at)
        .execute(&mut **transaction)
        .await?;
    Ok(())
}

async fn insert_upload_session_postgres(
    transaction: &mut sqlx::Transaction<'_, Postgres>,
    new: &NewUploadSession,
) -> Result<(), sqlx::Error> {
    let sql = crate::postgres_static(INSERT_UPLOAD_SESSION_SQL);
    sqlx::query(sql)
        .bind(&new.id)
        .bind(&new.clip_id)
        .bind(&new.user_id)
        .bind(&new.status)
        .bind(new.expected_size_bytes)
        .bind(new.received_size_bytes)
        .bind(new.part_size_bytes)
        .bind(&new.storage_key)
        .bind(new.storage_upload_id.as_deref())
        .bind(new.checksum_sha256.as_deref())
        .bind(new.failure_reason.as_deref())
        .bind(new.created_at)
        .bind(new.updated_at)
        .bind(new.completed_at)
        .bind(new.failed_at)
        .bind(new.expires_at)
        .execute(&mut **transaction)
        .await?;
    Ok(())
}

async fn insert_clip_marker_sqlite(
    transaction: &mut sqlx::Transaction<'_, Sqlite>,
    new: &NewClipMarker,
) -> Result<(), sqlx::Error> {
    sqlx::query(INSERT_CLIP_MARKER_SQL)
        .bind(&new.id)
        .bind(&new.clip_id)
        .bind(&new.kind)
        .bind(new.label.as_deref())
        .bind(new.timestamp_ms)
        .bind(new.metadata_json.as_ref())
        .bind(new.created_at)
        .execute(&mut **transaction)
        .await?;
    Ok(())
}

async fn insert_clip_marker_postgres(
    transaction: &mut sqlx::Transaction<'_, Postgres>,
    new: &NewClipMarker,
) -> Result<(), sqlx::Error> {
    let sql = crate::postgres_static(INSERT_CLIP_MARKER_SQL);
    sqlx::query(sql)
        .bind(&new.id)
        .bind(&new.clip_id)
        .bind(&new.kind)
        .bind(new.label.as_deref())
        .bind(new.timestamp_ms)
        .bind(new.metadata_json.as_ref())
        .bind(new.created_at)
        .execute(&mut **transaction)
        .await?;
    Ok(())
}

async fn insert_active_job_sqlite(
    transaction: &mut sqlx::Transaction<'_, Sqlite>,
    new: &NewJob,
) -> Result<(), sqlx::Error> {
    sqlx::query(INSERT_ACTIVE_JOB_SQL)
        .bind(&new.id)
        .bind(&new.kind)
        .bind(&new.status)
        .bind(new.target_type.as_deref())
        .bind(new.target_id.as_deref())
        .bind(new.attempts)
        .bind(new.max_attempts)
        .bind(new.next_run_at)
        .bind(new.locked_by.as_deref())
        .bind(new.locked_at)
        .bind(new.last_error.as_deref())
        .bind(new.created_at)
        .bind(new.updated_at)
        .execute(&mut **transaction)
        .await?;
    Ok(())
}

async fn insert_active_job_postgres(
    transaction: &mut sqlx::Transaction<'_, Postgres>,
    new: &NewJob,
) -> Result<(), sqlx::Error> {
    let sql = crate::postgres_static(INSERT_ACTIVE_JOB_SQL);
    sqlx::query(sql)
        .bind(&new.id)
        .bind(&new.kind)
        .bind(&new.status)
        .bind(new.target_type.as_deref())
        .bind(new.target_id.as_deref())
        .bind(new.attempts)
        .bind(new.max_attempts)
        .bind(new.next_run_at)
        .bind(new.locked_by.as_deref())
        .bind(new.locked_at)
        .bind(new.last_error.as_deref())
        .bind(new.created_at)
        .bind(new.updated_at)
        .execute(&mut **transaction)
        .await?;
    Ok(())
}

async fn finalize_upload_sqlite(
    transaction: &mut sqlx::Transaction<'_, Sqlite>,
    session_id: &str,
    clip_id: &str,
    expected_size_bytes: i64,
    validate_job: &NewJob,
) -> Result<FinalizeUploadOutcome, sqlx::Error> {
    let now = now_utc();
    let updated = sqlx::query(
        "UPDATE upload_sessions
         SET status = 'completed', received_size_bytes = ?, completed_at = ?,
             failure_reason = NULL, failed_at = NULL, updated_at = ?
         WHERE id = ? AND clip_id = ? AND status IN ('created','uploading','failed')",
    )
    .bind(expected_size_bytes)
    .bind(now)
    .bind(now)
    .bind(session_id)
    .bind(clip_id)
    .execute(&mut **transaction)
    .await?
    .rows_affected();
    let outcome = if updated == 1 {
        FinalizeUploadOutcome::Finalized
    } else {
        let status = sqlx::query_as::<_, (String,)>(
            "SELECT status FROM upload_sessions WHERE id = ? AND clip_id = ?",
        )
        .bind(session_id)
        .bind(clip_id)
        .fetch_optional(&mut **transaction)
        .await?;
        match status.as_ref().map(|row| row.0.as_str()) {
            Some("completed") => FinalizeUploadOutcome::AlreadyCompleted,
            _ => return Ok(FinalizeUploadOutcome::NotMutable),
        }
    };

    let clip_status = sqlx::query_as::<_, (String,)>(
        "SELECT status FROM clips WHERE id = ? AND deleted_at IS NULL",
    )
    .bind(clip_id)
    .fetch_optional(&mut **transaction)
    .await?;
    match clip_status.as_ref().map(|row| row.0.as_str()) {
        Some("ready") => return Ok(outcome),
        Some("created" | "uploading" | "processing") => {}
        _ => return Ok(FinalizeUploadOutcome::NotMutable),
    }
    sqlx::query(
        "UPDATE clips
         SET status = 'processing', uploaded_at = COALESCE(uploaded_at, ?), updated_at = ?
         WHERE id = ? AND deleted_at IS NULL AND status IN ('created','uploading','processing')",
    )
    .bind(now)
    .bind(now)
    .bind(clip_id)
    .execute(&mut **transaction)
    .await?;
    insert_active_job_sqlite(transaction, validate_job).await?;
    Ok(outcome)
}

async fn finalize_upload_postgres(
    transaction: &mut sqlx::Transaction<'_, Postgres>,
    session_id: &str,
    clip_id: &str,
    expected_size_bytes: i64,
    validate_job: &NewJob,
) -> Result<FinalizeUploadOutcome, sqlx::Error> {
    let now = now_utc();
    let updated = sqlx::query(
        "UPDATE upload_sessions
         SET status = 'completed', received_size_bytes = $1, completed_at = $2,
             failure_reason = NULL, failed_at = NULL, updated_at = $3
         WHERE id = $4 AND clip_id = $5 AND status IN ('created','uploading','failed')",
    )
    .bind(expected_size_bytes)
    .bind(now)
    .bind(now)
    .bind(session_id)
    .bind(clip_id)
    .execute(&mut **transaction)
    .await?
    .rows_affected();
    let outcome = if updated == 1 {
        FinalizeUploadOutcome::Finalized
    } else {
        let status = sqlx::query_as::<_, (String,)>(
            "SELECT status FROM upload_sessions WHERE id = $1 AND clip_id = $2 FOR UPDATE",
        )
        .bind(session_id)
        .bind(clip_id)
        .fetch_optional(&mut **transaction)
        .await?;
        match status.as_ref().map(|row| row.0.as_str()) {
            Some("completed") => FinalizeUploadOutcome::AlreadyCompleted,
            _ => return Ok(FinalizeUploadOutcome::NotMutable),
        }
    };

    let clip_status = sqlx::query_as::<_, (String,)>(
        "SELECT status FROM clips WHERE id = $1 AND deleted_at IS NULL FOR UPDATE",
    )
    .bind(clip_id)
    .fetch_optional(&mut **transaction)
    .await?;
    match clip_status.as_ref().map(|row| row.0.as_str()) {
        Some("ready") => return Ok(outcome),
        Some("created" | "uploading" | "processing") => {}
        _ => return Ok(FinalizeUploadOutcome::NotMutable),
    }
    sqlx::query(
        "UPDATE clips
         SET status = 'processing', uploaded_at = COALESCE(uploaded_at, $1), updated_at = $2
         WHERE id = $3 AND deleted_at IS NULL AND status IN ('created','uploading','processing')",
    )
    .bind(now)
    .bind(now)
    .bind(clip_id)
    .execute(&mut **transaction)
    .await?;
    insert_active_job_postgres(transaction, validate_job).await?;
    Ok(outcome)
}

async fn abort_upload_sqlite(
    transaction: &mut sqlx::Transaction<'_, Sqlite>,
    session_id: &str,
    clip_id: &str,
) -> Result<AbortUploadOutcome, sqlx::Error> {
    let now = now_utc();
    let updated = sqlx::query(
        "UPDATE upload_sessions SET status = 'aborted', updated_at = ?
         WHERE id = ? AND clip_id = ? AND status IN ('created','uploading','failed')",
    )
    .bind(now)
    .bind(session_id)
    .bind(clip_id)
    .execute(&mut **transaction)
    .await?
    .rows_affected();
    let outcome = if updated == 1 {
        AbortUploadOutcome::Aborted
    } else {
        let status = sqlx::query_as::<_, (String,)>(
            "SELECT status FROM upload_sessions WHERE id = ? AND clip_id = ?",
        )
        .bind(session_id)
        .bind(clip_id)
        .fetch_optional(&mut **transaction)
        .await?;
        match status.as_ref().map(|row| row.0.as_str()) {
            Some("aborted") => AbortUploadOutcome::AlreadyAborted,
            _ => return Ok(AbortUploadOutcome::NotMutable),
        }
    };
    sqlx::query("DELETE FROM upload_parts WHERE upload_session_id = ?")
        .bind(session_id)
        .execute(&mut **transaction)
        .await?;
    sqlx::query(
        "UPDATE clips SET status = 'deleted', deleted_at = COALESCE(deleted_at, ?), updated_at = ?
         WHERE id = ? AND status <> 'ready'",
    )
    .bind(now)
    .bind(now)
    .bind(clip_id)
    .execute(&mut **transaction)
    .await?;
    Ok(outcome)
}

async fn abort_upload_postgres(
    transaction: &mut sqlx::Transaction<'_, Postgres>,
    session_id: &str,
    clip_id: &str,
) -> Result<AbortUploadOutcome, sqlx::Error> {
    let now = now_utc();
    let updated = sqlx::query(
        "UPDATE upload_sessions SET status = 'aborted', updated_at = $1
         WHERE id = $2 AND clip_id = $3 AND status IN ('created','uploading','failed')",
    )
    .bind(now)
    .bind(session_id)
    .bind(clip_id)
    .execute(&mut **transaction)
    .await?
    .rows_affected();
    let outcome = if updated == 1 {
        AbortUploadOutcome::Aborted
    } else {
        let status = sqlx::query_as::<_, (String,)>(
            "SELECT status FROM upload_sessions WHERE id = $1 AND clip_id = $2 FOR UPDATE",
        )
        .bind(session_id)
        .bind(clip_id)
        .fetch_optional(&mut **transaction)
        .await?;
        match status.as_ref().map(|row| row.0.as_str()) {
            Some("aborted") => AbortUploadOutcome::AlreadyAborted,
            _ => return Ok(AbortUploadOutcome::NotMutable),
        }
    };
    sqlx::query("DELETE FROM upload_parts WHERE upload_session_id = $1")
        .bind(session_id)
        .execute(&mut **transaction)
        .await?;
    sqlx::query(
        "UPDATE clips SET status = 'deleted', deleted_at = COALESCE(deleted_at, $1), updated_at = $2
         WHERE id = $3 AND status <> 'ready'",
    )
    .bind(now)
    .bind(now)
    .bind(clip_id)
    .execute(&mut **transaction)
    .await?;
    Ok(outcome)
}

fn bulk_audit_entry(
    actor_user_id: Option<&str>,
    ip_address: Option<&str>,
    action: &str,
    target_id: &str,
    metadata: Json<serde_json::Value>,
) -> NewAuditLogEntry {
    let mut entry = NewAuditLogEntry::new(action);
    entry.actor_user_id = actor_user_id.map(ToOwned::to_owned);
    entry.target_type = Some("clip".to_string());
    entry.target_id = Some(target_id.to_string());
    entry.ip_address = ip_address.map(ToOwned::to_owned);
    entry.metadata_json = Some(metadata);
    entry
}

fn clear_job_errors_audit_entry(
    actor_user_id: Option<&str>,
    ip_address: Option<&str>,
    deleted: u64,
    cleared: u64,
) -> NewAuditLogEntry {
    let mut entry = NewAuditLogEntry::new("jobs.errors_cleared");
    entry.actor_user_id = actor_user_id.map(ToOwned::to_owned);
    entry.target_type = Some("jobs".to_string());
    entry.ip_address = ip_address.map(ToOwned::to_owned);
    entry.metadata_json = Some(Json(json!({
        "terminal_jobs_deleted": deleted,
        "errors_cleared": cleared,
    })));
    entry
}

async fn insert_audit_sqlite(
    transaction: &mut sqlx::Transaction<'_, Sqlite>,
    entry: &NewAuditLogEntry,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO audit_log (id, actor_user_id, action, target_type, target_id, ip_address, metadata_json, created_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&entry.id)
    .bind(entry.actor_user_id.as_deref())
    .bind(&entry.action)
    .bind(entry.target_type.as_deref())
    .bind(entry.target_id.as_deref())
    .bind(entry.ip_address.as_deref())
    .bind(entry.metadata_json.as_ref())
    .bind(entry.created_at)
    .execute(&mut **transaction)
    .await
    .map(|_| ())
}

async fn insert_audit_postgres(
    transaction: &mut sqlx::Transaction<'_, Postgres>,
    entry: &NewAuditLogEntry,
) -> Result<(), sqlx::Error> {
    let sql = crate::postgres_static(
        "INSERT INTO audit_log (id, actor_user_id, action, target_type, target_id, ip_address, metadata_json, created_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
    );
    sqlx::query(sql)
        .bind(&entry.id)
        .bind(entry.actor_user_id.as_deref())
        .bind(&entry.action)
        .bind(entry.target_type.as_deref())
        .bind(entry.target_id.as_deref())
        .bind(entry.ip_address.as_deref())
        .bind(entry.metadata_json.as_ref())
        .bind(entry.created_at)
        .execute(&mut **transaction)
        .await
        .map(|_| ())
}
