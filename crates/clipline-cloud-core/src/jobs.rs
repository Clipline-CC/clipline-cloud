use std::{
    collections::{HashMap, HashSet},
    future::Future,
    time::Duration,
};

use chrono::Duration as ChronoDuration;
use clipline_cloud_db::{now_utc, Clip, Job, NewJob, Repositories, UploadSession};
use clipline_cloud_storage::{
    ByteRange, ObjectKey, ObjectMetadata, ObjectSummary, PutObjectMetadata, SharedStorageBackend,
    StorageError,
};
use rand::{rngs::OsRng, Rng};
use sha2::{Digest, Sha256};
use thiserror::Error;
use tokio::{
    io::AsyncReadExt,
    sync::watch,
    time::{sleep, MissedTickBehavior},
};
use tracing::{debug, error, info, warn};

use crate::media_processing::{
    media_keys_for_clip, MediaProcessingError, MediaProcessor, OptimizedVideoCandidate,
    ValidatedMediaMetadata, VideoOptimizationSettings,
};

pub const VALIDATE_OBJECT_KIND: &str = "validate_object";
pub const REFRESH_ARTIFACTS_KIND: &str = "refresh_artifacts";
pub const PROBE_METADATA_KIND: &str = "probe_metadata";
pub const OPTIMIZE_VIDEO_KIND: &str = "optimize_video";
pub const OPTIMIZE_VIDEO_BACKFILL_KIND: &str = "optimize_video_backfill";
pub const THUMBNAIL_KIND: &str = "thumbnail";
pub const POSTER_KIND: &str = "poster";
pub const CLEANUP_SESSION_KIND: &str = "cleanup_session";
pub const CLEANUP_CLIP_KIND: &str = "cleanup_clip";
const CLEANUP_SESSION_BATCH_SIZE: i64 = 100;
const CLEANUP_SESSION_INTERVAL: Duration = Duration::from_secs(15 * 60);
const CLEANUP_CLIP_BATCH_SIZE: i64 = 100;
const CLEANUP_CLIP_INTERVAL: Duration = Duration::from_secs(30 * 60);
const CLEANUP_ORPHAN_GRACE: Duration = Duration::from_secs(60 * 60);
const OPTIMIZE_VIDEO_BACKFILL_INTERVAL: Duration = Duration::from_secs(30);
const MEDIA_OBJECT_PREFIX: &str = "objects/media/";
const MISSING_SOURCE_FAILURE_REASON: &str = "ready clip source object is missing";

#[derive(Debug, Clone)]
pub struct JobRunnerConfig {
    pub runner_id: String,
    pub poll_interval: Duration,
    pub concurrency: usize,
    pub lock_timeout: Duration,
    pub retry_base_delay: Duration,
    pub retry_max_delay: Duration,
    pub video_optimization: VideoOptimizationConfig,
    pub media_processing: crate::media_processing::MediaProcessingConfig,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoOptimizationConfig {
    pub enabled: bool,
    pub settings: VideoOptimizationSettings,
    pub min_savings_percent: u8,
    pub keep_original: bool,
    /// Also optimize clips that were ready before optimization was enabled.
    pub backfill: bool,
}

impl Default for VideoOptimizationConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            settings: VideoOptimizationSettings::default(),
            min_savings_percent: 5,
            keep_original: false,
            backfill: false,
        }
    }
}

impl Default for JobRunnerConfig {
    fn default() -> Self {
        Self {
            runner_id: format!("runner-{}", clipline_cloud_db::new_ulid()),
            poll_interval: Duration::from_secs(1),
            concurrency: 4,
            lock_timeout: Duration::from_secs(5 * 60),
            retry_base_delay: Duration::from_secs(5),
            retry_max_delay: Duration::from_secs(5 * 60),
            video_optimization: VideoOptimizationConfig::default(),
            media_processing: crate::media_processing::MediaProcessingConfig::default(),
        }
    }
}

#[derive(Debug, Error)]
pub enum JobRunnerError {
    #[error(transparent)]
    Database(#[from] clipline_cloud_db::DbError),
    #[error(transparent)]
    Storage(#[from] StorageError),
    #[error(transparent)]
    MediaProcessing(#[from] MediaProcessingError),
    #[error("{0}")]
    InvalidJob(String),
    #[error("{0}")]
    Validation(String),
}

pub fn check_vod_policy(
    allow_vod_uploads: bool,
    vod_threshold_minutes: i64,
    duration_ms: Option<i64>,
) -> Result<(), &'static str> {
    if allow_vod_uploads {
        return Ok(());
    }
    let duration_ms =
        duration_ms.ok_or("duration_ms is required when full-length VOD uploads are disabled")?;
    if duration_ms >= vod_threshold_minutes.saturating_mul(60_000) {
        return Err("full-length VOD uploads are disabled for this instance");
    }
    Ok(())
}

pub async fn enqueue_validate_object(
    repositories: &Repositories,
    clip_id: impl Into<String>,
) -> Result<Job, JobRunnerError> {
    enqueue_clip_job(repositories, VALIDATE_OBJECT_KIND, clip_id.into()).await
}

pub async fn enqueue_probe_metadata(
    repositories: &Repositories,
    clip_id: impl Into<String>,
) -> Result<Job, JobRunnerError> {
    enqueue_clip_job(repositories, PROBE_METADATA_KIND, clip_id.into()).await
}

pub async fn enqueue_optimize_video(
    repositories: &Repositories,
    clip_id: impl Into<String>,
) -> Result<Job, JobRunnerError> {
    enqueue_clip_job(repositories, OPTIMIZE_VIDEO_KIND, clip_id.into()).await
}

pub async fn enqueue_thumbnail(
    repositories: &Repositories,
    clip_id: impl Into<String>,
) -> Result<Job, JobRunnerError> {
    enqueue_clip_job(repositories, THUMBNAIL_KIND, clip_id.into()).await
}

pub async fn enqueue_poster(
    repositories: &Repositories,
    clip_id: impl Into<String>,
) -> Result<Job, JobRunnerError> {
    enqueue_clip_job(repositories, POSTER_KIND, clip_id.into()).await
}

pub async fn ensure_cleanup_session_sweep(
    repositories: &Repositories,
) -> Result<Option<Job>, JobRunnerError> {
    if repositories
        .jobs
        .count_active_global_kind(CLEANUP_SESSION_KIND)
        .await?
        > 0
    {
        return Ok(None);
    }
    enqueue_cleanup_session_sweep(repositories, now_utc())
        .await
        .map(Some)
}

pub async fn ensure_cleanup_clip_sweep(
    repositories: &Repositories,
) -> Result<Option<Job>, JobRunnerError> {
    if repositories
        .jobs
        .count_active_global_kind(CLEANUP_CLIP_KIND)
        .await?
        > 0
    {
        return Ok(None);
    }
    enqueue_cleanup_clip_sweep(repositories, now_utc())
        .await
        .map(Some)
}

pub async fn ensure_optimize_video_backfill(
    repositories: &Repositories,
) -> Result<Option<Job>, JobRunnerError> {
    if repositories
        .jobs
        .count_active_global_kind(OPTIMIZE_VIDEO_BACKFILL_KIND)
        .await?
        > 0
    {
        return Ok(None);
    }
    enqueue_optimize_video_backfill(repositories, now_utc())
        .await
        .map(Some)
}

pub async fn enqueue_optimize_video_backfill(
    repositories: &Repositories,
    next_run_at: chrono::DateTime<chrono::Utc>,
) -> Result<Job, JobRunnerError> {
    enqueue_global_job(repositories, OPTIMIZE_VIDEO_BACKFILL_KIND, next_run_at).await
}

pub async fn enqueue_cleanup_session_sweep(
    repositories: &Repositories,
    next_run_at: chrono::DateTime<chrono::Utc>,
) -> Result<Job, JobRunnerError> {
    enqueue_global_job(repositories, CLEANUP_SESSION_KIND, next_run_at).await
}

pub async fn enqueue_cleanup_clip_sweep(
    repositories: &Repositories,
    next_run_at: chrono::DateTime<chrono::Utc>,
) -> Result<Job, JobRunnerError> {
    enqueue_global_job(repositories, CLEANUP_CLIP_KIND, next_run_at).await
}

async fn enqueue_clip_job(
    repositories: &Repositories,
    kind: &'static str,
    clip_id: String,
) -> Result<Job, JobRunnerError> {
    let mut job = NewJob::new(kind, now_utc());
    job.target_type = Some("clip".to_string());
    job.target_id = Some(clip_id);
    Ok(repositories.jobs.create_if_absent_active(&job).await?)
}

async fn enqueue_global_job(
    repositories: &Repositories,
    kind: &'static str,
    next_run_at: chrono::DateTime<chrono::Utc>,
) -> Result<Job, JobRunnerError> {
    let job = NewJob::new(kind, next_run_at);
    Ok(repositories.jobs.create_if_absent_active(&job).await?)
}

#[derive(Clone)]
pub struct JobRunner {
    repositories: Repositories,
    storage: SharedStorageBackend,
    config: JobRunnerConfig,
    media_processor: MediaProcessor,
}

impl JobRunner {
    pub fn new(
        repositories: Repositories,
        storage: SharedStorageBackend,
        config: JobRunnerConfig,
    ) -> Self {
        Self {
            repositories,
            storage,
            media_processor: MediaProcessor::new(config.media_processing.clone()),
            config,
        }
    }

    pub async fn run_until_shutdown(self, mut shutdown: watch::Receiver<bool>) {
        info!(
            event = "jobs.runner_started",
            runner_id = %self.config.runner_id,
            poll_interval_ms = self.config.poll_interval.as_millis(),
            lock_timeout_ms = self.config.lock_timeout.as_millis(),
        );

        let mut tasks = tokio::task::JoinSet::new();
        loop {
            if *shutdown.borrow() {
                break;
            }
            // One dispatcher polls for all slots, so idle load does not grow with
            // concurrency. A claimed job looks for the next one immediately.
            let has_capacity = tasks.len() < self.config.concurrency.max(1);
            if has_capacity {
                let runner_id = format!(
                    "{}-{}",
                    self.config.runner_id,
                    clipline_cloud_db::new_ulid()
                );
                match self.claim_job(&runner_id).await {
                    Ok(Some(job)) => {
                        let mut runner = self.clone();
                        runner.config.runner_id = runner_id;
                        tasks.spawn(async move {
                            if let Err(error) = runner.run_claimed_job(job).await {
                                error!(event = "jobs.runner_error", error = %error);
                            }
                        });
                        continue;
                    }
                    Ok(None) => {}
                    Err(error) => error!(event = "jobs.runner_error", error = %error),
                }
            }
            tokio::select! {
                _ = shutdown.changed() => {},
                Some(result) = tasks.join_next() => {
                    if let Err(error) = result {
                        error!(event = "jobs.task_failed", error = %error);
                    }
                },
                _ = sleep(self.config.poll_interval), if has_capacity => {},
            }
        }
        while let Some(result) = tasks.join_next().await {
            if let Err(error) = result {
                error!(event = "jobs.task_failed", error = %error);
            }
        }

        info!(event = "jobs.runner_stopped", runner_id = %self.config.runner_id);
    }

    pub async fn run_once(&self) -> Result<bool, JobRunnerError> {
        let Some(job) = self.claim_job(&self.config.runner_id).await? else {
            return Ok(false);
        };

        self.run_claimed_job(job).await?;
        Ok(true)
    }

    async fn claim_job(&self, runner_id: &str) -> Result<Option<Job>, JobRunnerError> {
        let now = now_utc();
        let stale_before = now - chrono_duration(self.config.lock_timeout);
        Ok(self
            .repositories
            .jobs
            .claim_next(runner_id, now, stale_before)
            .await?)
    }

    async fn run_claimed_job(&self, job: Job) -> Result<(), JobRunnerError> {
        debug!(
            event = "jobs.claimed",
            queue_age_ms = (now_utc() - job.next_run_at).num_milliseconds().max(0),
            job_id = %job.id,
            kind = %job.kind,
            attempts = job.attempts,
            max_attempts = job.max_attempts,
        );
        if job.attempts > job.max_attempts {
            self.handle_dead_job(&job, "job lock expired after maximum attempts", None)
                .await?;
            return Ok(());
        }

        let result = run_with_heartbeat(
            self.repositories.jobs.clone(),
            job.id.clone(),
            self.config.runner_id.clone(),
            self.config.lock_timeout,
            Box::pin(self.execute_claimed_job(&job)),
        )
        .await;

        match result {
            Ok(()) => {
                if self
                    .repositories
                    .jobs
                    .mark_succeeded_if_locked(&job.id, &self.config.runner_id)
                    .await?
                {
                    info!(event = "jobs.succeeded", job_id = %job.id, kind = %job.kind);
                } else {
                    warn!(
                        event = "jobs.lock_lost_before_success_mark",
                        job_id = %job.id,
                        kind = %job.kind,
                    );
                }
            }
            Err(error) => {
                let error_message = error.to_string();
                let attempts = job.attempts;
                if attempts >= job.max_attempts
                    || matches!(
                        error,
                        JobRunnerError::Validation(_)
                            | JobRunnerError::InvalidJob(_)
                            | JobRunnerError::MediaProcessing(MediaProcessingError::Validation(_))
                    )
                    || (job.kind != VALIDATE_OBJECT_KIND
                        && matches!(
                            error,
                            JobRunnerError::MediaProcessing(
                                MediaProcessingError::Json(_)
                                    | MediaProcessingError::ProcessFailed { .. }
                                    | MediaProcessingError::Timeout { .. }
                            )
                        ))
                {
                    let rejection = match &error {
                        JobRunnerError::Validation(reason) => Some(reason.as_str()),
                        _ => None,
                    };
                    self.handle_dead_job(&job, &error_message, rejection)
                        .await?;
                } else {
                    let next_run_at = now_utc() + chrono_duration(self.retry_delay(attempts));
                    if self
                        .repositories
                        .jobs
                        .mark_retry_if_locked(
                            &job.id,
                            &self.config.runner_id,
                            attempts,
                            next_run_at,
                            &error_message,
                        )
                        .await?
                    {
                        warn!(
                            event = "jobs.retry_scheduled",
                            job_id = %job.id,
                            kind = %job.kind,
                            attempts,
                            next_run_at = %next_run_at,
                            error = %error_message,
                        );
                    } else {
                        warn!(
                            event = "jobs.lock_lost_before_retry_mark",
                            job_id = %job.id,
                            kind = %job.kind,
                            attempts,
                            error = %error_message,
                        );
                    }
                }
            }
        }

        Ok(())
    }

    async fn execute_claimed_job(&self, job: &Job) -> Result<(), JobRunnerError> {
        let started = std::time::Instant::now();
        let result = match job.kind.as_str() {
            VALIDATE_OBJECT_KIND => self.validate_object(job).await,
            REFRESH_ARTIFACTS_KIND => self.refresh_artifacts(job).await,
            PROBE_METADATA_KIND => self.probe_metadata(job).await,
            OPTIMIZE_VIDEO_KIND => self.optimize_video(job).await,
            OPTIMIZE_VIDEO_BACKFILL_KIND => self.backfill_optimize_video(job).await,
            THUMBNAIL_KIND => self.generate_thumbnail(job).await,
            POSTER_KIND => self.generate_poster(job).await,
            CLEANUP_SESSION_KIND => self.cleanup_sessions(job).await,
            CLEANUP_CLIP_KIND => self.cleanup_clips(job).await,
            other => Err(JobRunnerError::InvalidJob(format!(
                "unknown job kind {other:?}"
            ))),
        };
        info!(event = "jobs.duration", kind = %job.kind, duration_ms = started.elapsed().as_millis() as u64, success = result.is_ok());
        result
    }

    async fn handle_dead_job(
        &self,
        job: &Job,
        error_message: &str,
        rejection: Option<&str>,
    ) -> Result<(), JobRunnerError> {
        let attempts = job.attempts;
        if !self
            .repositories
            .jobs
            .mark_dead_if_locked(
                &job.id,
                &self.config.runner_id,
                attempts,
                error_message,
                rejection,
            )
            .await?
        {
            warn!(
                event = "jobs.lock_lost_before_dead_mark",
                job_id = %job.id,
                kind = %job.kind,
                attempts,
                error = %error_message,
            );
            return Ok(());
        }

        self.run_dead_job_side_effects(job).await?;
        warn!(
            event = "jobs.dead",
            job_id = %job.id,
            kind = %job.kind,
            attempts,
            error = %error_message,
        );
        Ok(())
    }

    async fn run_dead_job_side_effects(&self, job: &Job) -> Result<(), JobRunnerError> {
        if job.kind == VALIDATE_OBJECT_KIND {
            let Some(clip_id) = job.target_id.as_deref() else {
                return Ok(());
            };
            let Some(clip) = self.repositories.clips.get(clip_id).await? else {
                return Ok(());
            };
            // The last attempt may have published the clip before its lock expired.
            if clip.status == "ready" && clip.deleted_at.is_none() {
                return self.resume_ready_upload(&clip).await;
            }
            if clip.status == "failed" && clip.deleted_at.is_none() {
                if let Err(error) = self.delete_clip_objects(&clip).await {
                    warn!(event = "jobs.failed_upload_cleanup_failed", clip_id = %clip.id, error = %error);
                }
            }
        }
        if job.kind == OPTIMIZE_VIDEO_KIND {
            if let Some(clip_id) = job.target_id.as_deref() {
                // Marking the failure keeps backfill from retrying a clip forever.
                if let Err(error) = self
                    .repositories
                    .clips
                    .record_video_optimization(clip_id, "failed")
                    .await
                {
                    warn!(event = "jobs.optimize_video.failure_record_failed", clip_id = %clip_id, error = %error);
                }
                self.enqueue_media_refresh_jobs_best_effort(
                    clip_id,
                    "jobs.optimize_video.refresh_enqueue_failed_after_dead",
                )
                .await;
            }
        }
        if self
            .enqueue_next_cleanup_sweep_for_kind(&job.kind, now_utc())
            .await?
        {
            info!(
                event = "jobs.cleanup_sweep_rearmed",
                job_id = %job.id,
                kind = %job.kind,
            );
        }
        Ok(())
    }

    async fn enqueue_next_cleanup_sweep_for_kind(
        &self,
        kind: &str,
        now: chrono::DateTime<chrono::Utc>,
    ) -> Result<bool, JobRunnerError> {
        match kind {
            CLEANUP_SESSION_KIND => {
                enqueue_cleanup_session_sweep(
                    &self.repositories,
                    now + chrono_duration(CLEANUP_SESSION_INTERVAL),
                )
                .await?;
                Ok(true)
            }
            CLEANUP_CLIP_KIND => {
                enqueue_cleanup_clip_sweep(
                    &self.repositories,
                    now + chrono_duration(CLEANUP_CLIP_INTERVAL),
                )
                .await?;
                Ok(true)
            }
            OPTIMIZE_VIDEO_BACKFILL_KIND => {
                enqueue_optimize_video_backfill(
                    &self.repositories,
                    now + chrono_duration(OPTIMIZE_VIDEO_BACKFILL_INTERVAL),
                )
                .await?;
                Ok(true)
            }
            _ => Ok(false),
        }
    }

    fn retry_delay(&self, attempts: i64) -> Duration {
        let exponent = attempts.saturating_sub(1).clamp(0, 16) as u32;
        let base_ms = self.config.retry_base_delay.as_millis();
        let max_ms = self.config.retry_max_delay.as_millis();
        let delay_ms = base_ms.saturating_mul(2_u128.saturating_pow(exponent));
        let capped_ms = delay_ms.min(max_ms).try_into().unwrap_or(u64::MAX);
        if capped_ms <= 1 {
            return Duration::from_millis(capped_ms);
        }
        Duration::from_millis(OsRng.gen_range((capped_ms / 2)..=capped_ms))
    }

    async fn validate_object(&self, job: &Job) -> Result<(), JobRunnerError> {
        if job.target_type.as_deref() != Some("clip") {
            return Err(JobRunnerError::InvalidJob(
                "validate_object requires target_type=clip".to_string(),
            ));
        }
        let clip_id = job.target_id.as_deref().ok_or_else(|| {
            JobRunnerError::InvalidJob("validate_object requires target_id".to_string())
        })?;
        let clip =
            self.repositories.clips.get(clip_id).await?.ok_or_else(|| {
                JobRunnerError::Validation("target clip does not exist".to_string())
            })?;

        if clip.deleted_at.is_some() || clip.status == "deleted" {
            return Ok(());
        }
        if clip.status == "ready" {
            return self.resume_ready_upload(&clip).await;
        }
        if clip.status != "processing" {
            return Err(JobRunnerError::Validation(format!(
                "clip {} is in status {:?}, expected processing or ready",
                clip.id, clip.status
            )));
        }

        let storage_key = clip
            .storage_key
            .as_deref()
            .ok_or_else(|| JobRunnerError::Validation("clip is missing storage_key".to_string()))?;
        let expected_size = clip.file_size_bytes.ok_or_else(|| {
            JobRunnerError::Validation("clip is missing file_size_bytes".to_string())
        })?;
        let expected_size = u64::try_from(expected_size).map_err(|_| {
            JobRunnerError::Validation("clip file_size_bytes is negative".to_string())
        })?;
        let key = ObjectKey::parse(storage_key)?;
        let metadata = self.storage.head_object(&key).await?;
        if metadata.size_bytes != expected_size {
            self.repositories
                .clips
                .reserve_storage_bytes(&clip.id, metadata.size_bytes as i64)
                .await?;
            return Err(JobRunnerError::Validation(format!(
                "uploaded object size mismatch: expected {}, got {}",
                expected_size, metadata.size_bytes
            )));
        }

        let probe = match self
            .media_processor
            .probe_upload(
                &self.storage,
                &key,
                metadata,
                clip.checksum_sha256.as_deref(),
            )
            .await
        {
            Ok(probe) => probe,
            Err(MediaProcessingError::Validation(reason)) => {
                self.media_processor.evict_source(&key).await;
                return Err(JobRunnerError::Validation(reason));
            }
            Err(error) => return Err(error.into()),
        };
        let settings = self.repositories.settings.get().await?;
        if let Err(reason) = check_vod_policy(
            settings.allow_vod_uploads,
            settings.vod_threshold_minutes,
            probe.duration_ms,
        ) {
            self.media_processor.evict_source(&key).await;
            return Err(JobRunnerError::Validation(reason.into()));
        }
        self.update_probe_metadata(&clip, probe).await?;

        // A share can be unfurled as soon as mark_ready commits. An encoder
        // will reuse the staged source and refresh both images after activation.
        let optimizing = self.config.video_optimization.enabled;
        let preview = if optimizing {
            self.write_poster(&clip).await
        } else {
            self.write_artifacts(&clip).await.map(|_| ())
        };
        if let Err(error) = &preview {
            // A failed preview must not turn a validated upload into a dead job
            // (which deletes its source). The background refresh will retry it.
            warn!(event = "jobs.initial_preview_failed", clip_id = %clip.id, error = %error);
        }

        if !self.repositories.clips.mark_ready(&clip.id).await? {
            return Err(JobRunnerError::Validation(
                "clip could not transition to ready".to_string(),
            ));
        }

        if optimizing {
            enqueue_optimize_video(&self.repositories, &clip.id).await?;
        } else if preview.is_err() {
            self.enqueue_media_refresh_jobs(&clip.id).await?;
        }

        Ok(())
    }

    async fn resume_ready_upload(&self, clip: &Clip) -> Result<(), JobRunnerError> {
        if self.config.video_optimization.enabled
            && self
                .repositories
                .clips
                .video_optimization_outcome(&clip.id)
                .await?
                .is_none()
        {
            enqueue_optimize_video(&self.repositories, &clip.id).await?;
            return Ok(());
        }
        // Uploads reserve both keys before either preview has been written.
        for key in [clip.poster_key.as_deref(), clip.thumbnail_key.as_deref()] {
            if let Some(key) = key {
                if self.storage.object_exists(&ObjectKey::parse(key)?).await? {
                    continue;
                }
            }
            return self.enqueue_media_refresh_jobs(&clip.id).await;
        }
        Ok(())
    }

    async fn enqueue_media_refresh_jobs(&self, clip_id: &str) -> Result<(), JobRunnerError> {
        enqueue_clip_job(
            &self.repositories,
            REFRESH_ARTIFACTS_KIND,
            clip_id.to_string(),
        )
        .await?;
        Ok(())
    }

    async fn enqueue_media_refresh_jobs_best_effort(&self, clip_id: &str, event: &'static str) {
        if let Err(error) = self.enqueue_media_refresh_jobs(clip_id).await {
            warn!(
                event = %event,
                clip_id = %clip_id,
                error = %error,
            );
        }
    }

    async fn refresh_artifacts(&self, job: &Job) -> Result<(), JobRunnerError> {
        let Some(clip) = self.load_ready_clip(job, REFRESH_ARTIFACTS_KIND).await? else {
            return Ok(());
        };
        if let Some(metadata) = self.write_artifacts(&clip).await? {
            self.update_probe_metadata(&clip, metadata).await?;
        }
        Ok(())
    }

    async fn write_artifacts(
        &self,
        clip: &Clip,
    ) -> Result<Option<ValidatedMediaMetadata>, JobRunnerError> {
        let source_key = clip_source_key(clip)?;
        let keys = media_keys_for_clip(&source_key)?;
        let thumbnail = clip
            .thumbnail_key
            .as_deref()
            .map(ObjectKey::parse)
            .transpose()?
            .unwrap_or(keys.thumbnail);
        let poster = clip
            .poster_key
            .as_deref()
            .map(ObjectKey::parse)
            .transpose()?
            .unwrap_or(keys.poster);
        let processing_result = self
            .media_processor
            .refresh_artifacts(
                &self.storage,
                &source_key,
                &thumbnail,
                &poster,
                clip.checksum_sha256.as_deref(),
            )
            .await;
        if self
            .repositories
            .clips
            .get(&clip.id)
            .await?
            .is_none_or(|clip| clip.deleted_at.is_some() || clip.status == "deleted")
        {
            delete_if_present(&self.storage, &thumbnail).await?;
            delete_if_present(&self.storage, &poster).await?;
            return Ok(None);
        }
        let metadata = processing_result?;
        self.repositories
            .clips
            .set_media_artifact_keys(&clip.id, Some(poster.as_str()), Some(thumbnail.as_str()))
            .await?;
        Ok(Some(metadata))
    }

    async fn probe_metadata(&self, job: &Job) -> Result<(), JobRunnerError> {
        let Some(clip) = self.load_ready_clip(job, PROBE_METADATA_KIND).await? else {
            return Ok(());
        };
        let source_key = clip_source_key(&clip)?;
        let metadata = self
            .media_processor
            .probe_metadata(&self.storage, &source_key)
            .await?;
        self.update_probe_metadata(&clip, metadata).await
    }

    async fn optimize_video(&self, job: &Job) -> Result<(), JobRunnerError> {
        let Some(clip) = self.load_ready_clip(job, OPTIMIZE_VIDEO_KIND).await? else {
            return Ok(());
        };
        if !self.config.video_optimization.enabled {
            self.enqueue_media_refresh_jobs(&clip.id).await?;
            return Ok(());
        }
        let source_key = clip_source_key(&clip)?;
        let source_metadata = self.storage.head_object(&source_key).await?;
        if let Some(db_size) = clip.file_size_bytes {
            if u64::try_from(db_size).ok() != Some(source_metadata.size_bytes) {
                self.refresh_source_metadata_from_storage(
                    &clip,
                    &source_key,
                    source_metadata.size_bytes,
                )
                .await?;
                info!(
                    event = "jobs.optimize_video.reconciled",
                    clip_id = %clip.id,
                    source_size_bytes = source_metadata.size_bytes,
                );
                self.enqueue_media_refresh_jobs_best_effort(
                    &clip.id,
                    "jobs.optimize_video.refresh_enqueue_failed_after_reconcile",
                )
                .await;
                return Ok(());
            }
        }
        let encoded = self
            .media_processor
            .optimize_video(
                &self.storage,
                &source_key,
                &self.config.video_optimization.settings,
            )
            .await?;
        if is_meaningfully_smaller(
            encoded.size_bytes,
            source_metadata.size_bytes,
            self.config.video_optimization.min_savings_percent,
        ) {
            return self
                .activate_video_candidate(
                    &clip,
                    &source_key,
                    &source_metadata,
                    encoded,
                    "reencoded",
                )
                .await;
        }
        let encoded_size = encoded.size_bytes;
        drop(encoded);

        // Re-encoding did not pay off, but a tail-indexed source still stalls
        // playback start and seeks; moving the index forward is lossless.
        if let Some(remuxed) = self
            .media_processor
            .remux_faststart(&self.storage, &source_key)
            .await?
        {
            return self
                .activate_video_candidate(
                    &clip,
                    &source_key,
                    &source_metadata,
                    remuxed,
                    "faststart_remux",
                )
                .await;
        }

        info!(
            event = "jobs.optimize_video.skipped",
            clip_id = %clip.id,
            original_size_bytes = source_metadata.size_bytes,
            candidate_size_bytes = encoded_size,
            min_savings_percent = self.config.video_optimization.min_savings_percent,
        );
        self.repositories
            .clips
            .record_video_optimization(&clip.id, "skipped")
            .await?;
        self.enqueue_media_refresh_jobs(&clip.id).await?;
        Ok(())
    }

    async fn activate_video_candidate(
        &self,
        clip: &Clip,
        source_key: &ObjectKey,
        source_metadata: &ObjectMetadata,
        candidate: OptimizedVideoCandidate,
        outcome: &'static str,
    ) -> Result<(), JobRunnerError> {
        let candidate_key = optimized_candidate_key(source_key)?;
        let original_key = original_source_key(source_key)?;
        let candidate_size = candidate.size_bytes;
        let candidate_checksum = candidate.checksum_sha256.clone();
        let mut candidate_metadata = PutObjectMetadata::new("video/mp4");
        candidate_metadata.checksum_sha256 = Some(candidate_checksum.clone());
        self.storage
            .put_file(&candidate_key, candidate.path(), candidate_metadata)
            .await?;
        let activation_result = async {
            let stored_candidate = self.storage.head_object(&candidate_key).await?;
            if stored_candidate.size_bytes != candidate_size {
                return Err(JobRunnerError::Validation(format!(
                    "optimized candidate size mismatch: expected {}, got {}",
                    candidate_size, stored_candidate.size_bytes
                )));
            }
            self.storage
                .get_object(&candidate_key, Some(ByteRange::new(0, Some(0))))
                .await?;

            if self.config.video_optimization.keep_original
                && !self.storage.object_exists(&original_key).await?
            {
                let mut metadata = PutObjectMetadata::new(source_metadata.content_type.clone());
                let checksum = match source_metadata
                    .checksum_sha256
                    .clone()
                    .or_else(|| clip.checksum_sha256.clone())
                {
                    Some(checksum) => checksum,
                    None => sha256_object_hex(&self.storage, source_key).await?,
                };
                metadata.checksum_sha256 = Some(checksum);
                self.storage
                    .copy_object(source_key, &original_key, metadata)
                    .await?;
            }

            if self
                .repositories
                .clips
                .get(&clip.id)
                .await?
                .is_none_or(|clip| clip.deleted_at.is_some() || clip.status == "deleted")
            {
                delete_if_present(&self.storage, &candidate_key).await?;
                delete_if_present(&self.storage, &original_key).await?;
                return Ok(());
            }
            let mut source_put_metadata = PutObjectMetadata::new("video/mp4");
            source_put_metadata.checksum_sha256 = Some(candidate_checksum.clone());
            self.storage
                .copy_object(&candidate_key, source_key, source_put_metadata)
                .await?;
            if self
                .repositories
                .clips
                .get(&clip.id)
                .await?
                .is_none_or(|clip| clip.deleted_at.is_some() || clip.status == "deleted")
            {
                delete_if_present(&self.storage, source_key).await?;
                delete_if_present(&self.storage, &candidate_key).await?;
                delete_if_present(&self.storage, &original_key).await?;
                return Ok(());
            }
            let stored_source = self.storage.head_object(source_key).await?;
            if stored_source.size_bytes != candidate_size {
                return Err(JobRunnerError::Validation(format!(
                    "optimized source size mismatch: expected {}, got {}",
                    candidate_size, stored_source.size_bytes
                )));
            }
            self.repositories
                .record_optimized_source(
                    &clip.id,
                    i64::try_from(candidate_size).map_err(|_| {
                        JobRunnerError::Validation("optimized source is too large".to_string())
                    })?,
                    &candidate_checksum,
                    Some("mp4"),
                    candidate.metadata.duration_ms,
                    candidate.metadata.width,
                    candidate.metadata.height,
                    candidate.metadata.fps,
                    candidate.metadata.video_codec.as_deref(),
                    candidate.metadata.audio_codec.as_deref(),
                    outcome,
                )
                .await?;
            if let Err(error) = self
                .media_processor
                .adopt_activated_source(source_key, &stored_source, candidate)
                .await
            {
                warn!(event = "jobs.optimize_video.adopt_failed", clip_id = %clip.id, error = %error);
            }
            if let Err(error) = delete_if_present(&self.storage, &candidate_key).await {
                warn!(
                    event = "jobs.optimize_video.candidate_cleanup_failed_after_activation",
                    clip_id = %clip.id,
                    candidate_key = %candidate_key,
                    error = %error,
                );
            }
            self.enqueue_media_refresh_jobs_best_effort(
                &clip.id,
                "jobs.optimize_video.refresh_enqueue_failed_after_activation",
            )
            .await;
            info!(
                event = "jobs.optimize_video.replaced",
                clip_id = %clip.id,
                outcome,
                original_size_bytes = source_metadata.size_bytes,
                optimized_size_bytes = candidate_size,
                checksum_sha256 = %candidate_checksum,
            );
            Ok(())
        }
        .await;

        if activation_result.is_err() {
            if let Err(cleanup_error) = delete_if_present(&self.storage, &candidate_key).await {
                warn!(
                    event = "jobs.optimize_video.candidate_cleanup_failed_after_error",
                    clip_id = %clip.id,
                    candidate_key = %candidate_key,
                    error = %cleanup_error,
                );
            }
        }

        activation_result
    }

    async fn backfill_optimize_video(&self, job: &Job) -> Result<(), JobRunnerError> {
        if job.target_type.is_some() || job.target_id.is_some() {
            return Err(JobRunnerError::InvalidJob(
                "optimize_video_backfill requires a global job target".to_string(),
            ));
        }
        if !self.config.video_optimization.enabled || !self.config.video_optimization.backfill {
            return Ok(());
        }

        // Feeding one clip at a time leaves encode capacity for new uploads.
        if self
            .repositories
            .jobs
            .count_active_kind(OPTIMIZE_VIDEO_KIND)
            .await?
            == 0
        {
            // No cursor: a clip whose job ended without an outcome (for example
            // because optimization was switched off) is picked up again.
            let Some(clip) = self
                .repositories
                .clips
                .next_unoptimized_ready_source()
                .await?
            else {
                info!(event = "jobs.optimize_video_backfill.completed");
                return Ok(());
            };
            enqueue_optimize_video(&self.repositories, &clip.id).await?;
            info!(event = "jobs.optimize_video_backfill.enqueued", clip_id = %clip.id);
        }

        enqueue_optimize_video_backfill(
            &self.repositories,
            now_utc() + chrono_duration(OPTIMIZE_VIDEO_BACKFILL_INTERVAL),
        )
        .await?;
        Ok(())
    }

    /// Ready clips only drift from their stored size when an earlier attempt
    /// replaced the source before recording it, so the source is already
    /// optimized. Metadata and outcome are written together: a matching size
    /// without an outcome would make a retry encode the optimized source again.
    async fn refresh_source_metadata_from_storage(
        &self,
        clip: &Clip,
        source_key: &ObjectKey,
        source_size_bytes: u64,
    ) -> Result<(), JobRunnerError> {
        let checksum = self
            .media_processor
            .source_checksum(&self.storage, source_key)
            .await?;
        let metadata = self
            .media_processor
            .probe_metadata(&self.storage, source_key)
            .await?;
        self.repositories
            .record_optimized_source(
                &clip.id,
                i64::try_from(source_size_bytes).map_err(|_| {
                    JobRunnerError::Validation("source object is too large".to_string())
                })?,
                &checksum,
                Some("mp4"),
                metadata.duration_ms,
                metadata.width,
                metadata.height,
                metadata.fps,
                metadata.video_codec.as_deref(),
                metadata.audio_codec.as_deref(),
                "reconciled",
            )
            .await?;
        Ok(())
    }

    async fn update_probe_metadata(
        &self,
        clip: &Clip,
        metadata: ValidatedMediaMetadata,
    ) -> Result<(), JobRunnerError> {
        self.repositories
            .clips
            .update_probe_metadata(
                &clip.id,
                metadata.duration_ms,
                metadata.width,
                metadata.height,
                metadata.fps,
                metadata.video_codec.as_deref(),
                metadata.audio_codec.as_deref(),
            )
            .await?;
        Ok(())
    }

    async fn generate_thumbnail(&self, job: &Job) -> Result<(), JobRunnerError> {
        let Some(clip) = self.load_ready_clip(job, THUMBNAIL_KIND).await? else {
            return Ok(());
        };
        let source_key = clip_source_key(&clip)?;
        let target_key = match clip
            .thumbnail_key
            .as_deref()
            .map(ObjectKey::parse)
            .transpose()?
        {
            Some(key) => key,
            None => media_keys_for_clip(&source_key)?.thumbnail,
        };

        self.media_processor
            .generate_thumbnail(&self.storage, &source_key, &target_key)
            .await?;
        if self
            .repositories
            .clips
            .get(&clip.id)
            .await?
            .is_none_or(|clip| clip.deleted_at.is_some() || clip.status == "deleted")
        {
            delete_if_present(&self.storage, &target_key).await?;
            return Ok(());
        }
        self.repositories
            .clips
            .set_media_artifact_keys(&clip.id, None, Some(target_key.as_str()))
            .await?;
        Ok(())
    }

    async fn generate_poster(&self, job: &Job) -> Result<(), JobRunnerError> {
        let Some(clip) = self.load_ready_clip(job, POSTER_KIND).await? else {
            return Ok(());
        };
        self.write_poster(&clip).await
    }

    async fn write_poster(&self, clip: &Clip) -> Result<(), JobRunnerError> {
        let source_key = clip_source_key(clip)?;
        let target_key = match clip
            .poster_key
            .as_deref()
            .map(ObjectKey::parse)
            .transpose()?
        {
            Some(key) => key,
            None => media_keys_for_clip(&source_key)?.poster,
        };

        self.media_processor
            .generate_poster(&self.storage, &source_key, &target_key)
            .await?;
        if self
            .repositories
            .clips
            .get(&clip.id)
            .await?
            .is_none_or(|clip| clip.deleted_at.is_some() || clip.status == "deleted")
        {
            delete_if_present(&self.storage, &target_key).await?;
            return Ok(());
        }
        self.repositories
            .clips
            .set_media_artifact_keys(&clip.id, Some(target_key.as_str()), None)
            .await?;
        Ok(())
    }

    async fn load_ready_clip(&self, job: &Job, kind: &str) -> Result<Option<Clip>, JobRunnerError> {
        if job.target_type.as_deref() != Some("clip") {
            return Err(JobRunnerError::InvalidJob(format!(
                "{kind} requires target_type=clip"
            )));
        }
        let clip_id = job
            .target_id
            .as_deref()
            .ok_or_else(|| JobRunnerError::InvalidJob(format!("{kind} requires target_id")))?;
        let clip =
            self.repositories.clips.get(clip_id).await?.ok_or_else(|| {
                JobRunnerError::Validation("target clip does not exist".to_string())
            })?;

        if clip.deleted_at.is_some() || clip.status == "deleted" {
            return Ok(None);
        }
        if clip.status != "ready" {
            return Err(JobRunnerError::Validation(format!(
                "clip {} is in status {:?}, expected ready",
                clip.id, clip.status
            )));
        }
        Ok(Some(clip))
    }

    async fn cleanup_sessions(&self, job: &Job) -> Result<(), JobRunnerError> {
        if job.target_type.is_some() || job.target_id.is_some() {
            return Err(JobRunnerError::InvalidJob(
                "cleanup_session requires a global job target".to_string(),
            ));
        }

        let now = now_utc();
        let expired_sessions = self
            .repositories
            .upload_sessions
            .list_expired_active(now, CLEANUP_SESSION_BATCH_SIZE)
            .await?;
        for session in expired_sessions {
            self.cleanup_expired_upload_session(&session, now).await?;
        }

        self.enqueue_next_cleanup_sweep_for_kind(CLEANUP_SESSION_KIND, now)
            .await?;
        Ok(())
    }

    async fn cleanup_expired_upload_session(
        &self,
        session: &UploadSession,
        now: chrono::DateTime<chrono::Utc>,
    ) -> Result<(), JobRunnerError> {
        if self.repositories.expire_upload(session, now).await? {
            if let Some(storage_upload_id) = session.storage_upload_id.as_deref() {
                let key = ObjectKey::parse(&session.storage_key)?;
                if let Err(error) = self
                    .storage
                    .abort_multipart_upload(storage_upload_id, &key)
                    .await
                {
                    if !matches!(error, StorageError::NotFound(_)) {
                        warn!(
                            event = "jobs.cleanup_session_abort_storage_failed",
                            session_id = %session.id,
                            storage_upload_id = %storage_upload_id,
                            error = %error,
                        );
                    }
                }
            }
        }
        Ok(())
    }

    async fn cleanup_clips(&self, job: &Job) -> Result<(), JobRunnerError> {
        if job.target_type.is_some() || job.target_id.is_some() {
            return Err(JobRunnerError::InvalidJob(
                "cleanup_clip requires a global job target".to_string(),
            ));
        }

        let now = now_utc();
        let more_purged = self.cleanup_purged_storage(now).await?;
        let more_deleted = self.cleanup_deleted_clips().await?;
        if self
            .repositories
            .jobs
            .sweep_cursor("media_objects_done")
            .await?
            .is_none()
        {
            let cursor = self.repositories.jobs.sweep_cursor("media_objects").await?;
            let page = self
                .storage
                .list_objects_page(MEDIA_OBJECT_PREFIX, cursor.as_deref(), 1000)
                .await?;
            self.delete_orphan_media_objects(now, &page.objects).await?;
            self.repositories
                .jobs
                .set_sweep_cursor("media_objects", page.next_cursor.as_deref())
                .await?;
            if page.next_cursor.is_none() {
                self.repositories
                    .jobs
                    .set_sweep_cursor("media_objects_done", Some("complete"))
                    .await?;
            }
        }
        let object_sizes = HashMap::new();
        for (cursor_name, done_name) in [
            ("failed_sources", "failed_sources_done"),
            ("ready_sources", "ready_sources_done"),
        ] {
            if self
                .repositories
                .jobs
                .sweep_cursor(done_name)
                .await?
                .is_none()
            {
                if cursor_name == "failed_sources" {
                    self.restore_clips_with_reappeared_source(&object_sizes)
                        .await?;
                } else {
                    self.mark_ready_clips_with_missing_source(&object_sizes)
                        .await?;
                }
                if self
                    .repositories
                    .jobs
                    .sweep_cursor(cursor_name)
                    .await?
                    .is_none()
                {
                    self.repositories
                        .jobs
                        .set_sweep_cursor(done_name, Some("complete"))
                        .await?;
                }
            }
        }
        let more_history = self
            .repositories
            .jobs
            .prune_succeeded_before(now - ChronoDuration::days(30), 1000)
            .await?
            >= 1000;
        if self
            .repositories
            .jobs
            .sweep_cursor("multipart_uploads_done")
            .await?
            .is_none()
        {
            self.abort_orphan_multipart_uploads(now).await?;
        }
        if self
            .repositories
            .jobs
            .sweep_cursor("failed_quota_done")
            .await?
            .is_none()
            && !self.release_cleaned_failed_upload_reservations().await?
        {
            self.repositories
                .jobs
                .set_sweep_cursor("failed_quota_done", Some("complete"))
                .await?;
        }
        let mut more = more_purged || more_deleted || more_history;
        for name in [
            "media_objects_done",
            "failed_sources_done",
            "ready_sources_done",
            "multipart_uploads_done",
            "failed_quota_done",
        ] {
            more |= self.repositories.jobs.sweep_cursor(name).await?.is_none();
        }
        if !more {
            for name in [
                "media_objects_done",
                "failed_sources_done",
                "ready_sources_done",
                "multipart_uploads_done",
                "failed_quota_done",
            ] {
                self.repositories.jobs.set_sweep_cursor(name, None).await?;
            }
        }
        let delay = if more {
            Duration::from_secs(1)
        } else {
            CLEANUP_CLIP_INTERVAL
        };
        enqueue_cleanup_clip_sweep(&self.repositories, now + chrono_duration(delay)).await?;
        Ok(())
    }

    async fn cleanup_purged_storage(
        &self,
        now: chrono::DateTime<chrono::Utc>,
    ) -> Result<bool, JobRunnerError> {
        let jobs = &self.repositories.jobs;
        let items = jobs.due_purge_cleanup(now, CLEANUP_CLIP_BATCH_SIZE).await?;
        let mut more = items.len() == CLEANUP_CLIP_BATCH_SIZE as usize;
        for item in &items {
            // A crash between storage and acknowledgement replays an idempotent operation.
            let result = match ObjectKey::parse(&item.storage_key) {
                Ok(key) => match &item.upload_id {
                    Some(id) => self.storage.abort_multipart_upload(id, &key).await,
                    None => self.storage.delete_object(&key).await,
                },
                Err(error) => Err(error),
            };
            let retry_at = match result {
                Ok(()) | Err(StorageError::NotFound(_)) => None,
                Err(error) => {
                    warn!(event = "jobs.purge_cleanup_failed", key = %item.storage_key, error = %error);
                    Some(now + chrono_duration(CLEANUP_CLIP_INTERVAL))
                }
            };
            jobs.finish_purge_cleanup(item, retry_at).await?;
            // Acknowledging an abort can make the final object delete runnable.
            more |= item.upload_id.is_some() && retry_at.is_none();
        }
        Ok(more)
    }

    async fn cleanup_deleted_clips(&self) -> Result<bool, JobRunnerError> {
        let cursor = self
            .repositories
            .jobs
            .sweep_cursor("deleted_clips")
            .await?
            .unwrap_or_default();
        let clips = self
            .repositories
            .clips
            .list_deleted_after(&cursor, CLEANUP_CLIP_BATCH_SIZE)
            .await?;
        let next_cursor = if clips.len() == CLEANUP_CLIP_BATCH_SIZE as usize {
            clips.last().map(|clip| clip.id.clone())
        } else {
            None
        };
        for clip in clips {
            if let Err(error) = self.delete_clip_objects(&clip).await {
                warn!(event = "jobs.deleted_clip_cleanup_failed", clip_id = %clip.id, error = %error);
                continue;
            }
            self.repositories
                .upload_sessions
                .delete_for_clip(&clip.id)
                .await?;
            self.repositories.clips.delete(&clip.id).await?;
        }
        self.repositories
            .jobs
            .set_sweep_cursor("deleted_clips", next_cursor.as_deref())
            .await?;
        Ok(next_cursor.is_some())
    }

    async fn release_cleaned_failed_upload_reservations(&self) -> Result<bool, JobRunnerError> {
        let after_id = self
            .repositories
            .jobs
            .sweep_cursor("failed_quota")
            .await?
            .unwrap_or_default();
        let clips = self
            .repositories
            .clips
            .list_failed_with_reserved_storage_after(&after_id, CLEANUP_CLIP_BATCH_SIZE)
            .await?;
        let next_cursor = if clips.len() == CLEANUP_CLIP_BATCH_SIZE as usize {
            clips.last().map(|clip| clip.id.clone())
        } else {
            None
        };
        for clip in clips {
            let result = async {
                if let Some(session) = self
                    .repositories
                    .upload_sessions
                    .get_by_clip_id(&clip.id)
                    .await?
                {
                    if let Some(upload_id) = session.storage_upload_id.as_deref() {
                        let key = ObjectKey::parse(&session.storage_key)?;
                        self.storage.abort_multipart_upload(upload_id, &key).await?;
                    }
                }
                // Missing-source failures can be restored if files reappear.
                // Preserve those files and release only a confirmed empty reservation.
                for key in clip_storage_keys(&clip)? {
                    if self.storage.object_exists(&key).await? {
                        return Ok::<(), JobRunnerError>(());
                    }
                }
                self.repositories
                    .clips
                    .release_failed_storage_reservation(&clip.id)
                    .await?;
                Ok(())
            }
            .await;
            if let Err(error) = result {
                warn!(event = "jobs.failed_upload_quota_cleanup_failed", clip_id = %clip.id, error = %error);
            }
        }
        self.repositories
            .jobs
            .set_sweep_cursor("failed_quota", next_cursor.as_deref())
            .await?;
        Ok(next_cursor.is_some())
    }

    async fn delete_clip_objects(&self, clip: &Clip) -> Result<(), JobRunnerError> {
        // Keep the clip's quota reservation until its multipart bytes are gone.
        if let Some(session) = self
            .repositories
            .upload_sessions
            .get_by_clip_id(&clip.id)
            .await?
        {
            if let Some(upload_id) = session.storage_upload_id.as_deref() {
                let key = ObjectKey::parse(&session.storage_key)?;
                self.storage.abort_multipart_upload(upload_id, &key).await?;
            }
        }
        let keys = clip_storage_keys(clip)?;

        for key in keys {
            if let Err(error) = self.storage.delete_object(&key).await {
                if !matches!(error, StorageError::NotFound(_)) {
                    return Err(error.into());
                }
            }
        }
        self.repositories
            .clips
            .release_failed_storage_reservation(&clip.id)
            .await?;
        Ok(())
    }

    async fn restore_clips_with_reappeared_source(
        &self,
        object_sizes: &HashMap<String, u64>,
    ) -> Result<(), JobRunnerError> {
        let cursor = self
            .repositories
            .jobs
            .sweep_cursor("failed_sources")
            .await?
            .unwrap_or_default();
        let failed_uploads = self
            .repositories
            .upload_sessions
            .list_failed_with_reason_after(
                MISSING_SOURCE_FAILURE_REASON,
                &cursor,
                CLEANUP_CLIP_BATCH_SIZE,
            )
            .await?;
        let next_cursor = if failed_uploads.len() == CLEANUP_CLIP_BATCH_SIZE as usize {
            failed_uploads.last().map(|session| session.id.clone())
        } else {
            None
        };
        for session in failed_uploads {
            let Some(clip) = self.repositories.clips.get(&session.clip_id).await? else {
                continue;
            };
            if clip.status != "failed"
                || clip.storage_key.as_deref() != Some(session.storage_key.as_str())
            {
                continue;
            }
            let Some(expected_size) = clip
                .file_size_bytes
                .and_then(|size| u64::try_from(size).ok())
            else {
                continue;
            };
            if object_sizes
                .get(&session.storage_key)
                .is_some_and(|size| *size != expected_size)
            {
                warn!(
                    event = "jobs.cleanup_clip.restore_size_mismatch",
                    clip_id = %clip.id,
                    storage_key = %session.storage_key,
                    expected_size_bytes = expected_size,
                    inventory_size_bytes = object_sizes.get(&session.storage_key).copied(),
                );
                continue;
            }

            let source_key = ObjectKey::parse(&session.storage_key)?;
            let metadata = match self.storage.head_object(&source_key).await {
                Ok(metadata) => metadata,
                Err(StorageError::NotFound(_)) => continue,
                Err(error) => return Err(error.into()),
            };
            if metadata.size_bytes != expected_size {
                warn!(
                    event = "jobs.cleanup_clip.restore_head_size_mismatch",
                    clip_id = %clip.id,
                    storage_key = %session.storage_key,
                    expected_size_bytes = expected_size,
                    head_size_bytes = metadata.size_bytes,
                );
                continue;
            }

            if self
                .repositories
                .restore_failed_upload_bundle(&session.id, &clip.id, MISSING_SOURCE_FAILURE_REASON)
                .await?
            {
                info!(
                    event = "jobs.cleanup_clip.restored_reappeared_source",
                    clip_id = %clip.id,
                    upload_id = %session.id,
                    storage_key = %session.storage_key,
                );
            }
        }
        self.repositories
            .jobs
            .set_sweep_cursor("failed_sources", next_cursor.as_deref())
            .await?;
        Ok(())
    }

    async fn mark_ready_clips_with_missing_source(
        &self,
        object_sizes: &HashMap<String, u64>,
    ) -> Result<(), JobRunnerError> {
        let cursor = self
            .repositories
            .jobs
            .sweep_cursor("ready_sources")
            .await?
            .unwrap_or_default();
        let ready_clips = self
            .repositories
            .clips
            .list_ready_sources_after(&cursor, CLEANUP_CLIP_BATCH_SIZE)
            .await?;
        let next_cursor = if ready_clips.len() == CLEANUP_CLIP_BATCH_SIZE as usize {
            ready_clips.last().map(|clip| clip.id.clone())
        } else {
            None
        };
        for clip in ready_clips {
            let source_key = clip_source_key(&clip)?;
            // Recheck only missing sources before marking a clip failed: the source
            // may reappear after the first lookup. Healthy sources need one lookup.
            if source_is_confirmed_missing(&self.storage, &source_key, object_sizes).await?
                && !self.storage.object_exists(&source_key).await?
            {
                self.mark_clip_failed_with_upload_reason(&clip.id, MISSING_SOURCE_FAILURE_REASON)
                    .await?;
            }
        }
        self.repositories
            .jobs
            .set_sweep_cursor("ready_sources", next_cursor.as_deref())
            .await?;
        Ok(())
    }

    async fn mark_clip_failed_with_upload_reason(
        &self,
        clip_id: &str,
        reason: &str,
    ) -> Result<(), JobRunnerError> {
        if !self.repositories.clips.mark_failed(clip_id).await? {
            warn!(
                event = "jobs.clip_mark_failed_skipped",
                clip_id = %clip_id,
            );
        }
        if let Some(session) = self
            .repositories
            .upload_sessions
            .get_by_clip_id(clip_id)
            .await?
        {
            self.repositories
                .upload_sessions
                .fail(&session.id, reason)
                .await?;
        }
        Ok(())
    }

    async fn delete_orphan_media_objects(
        &self,
        now: chrono::DateTime<chrono::Utc>,
        objects: &[ObjectSummary],
    ) -> Result<(), JobRunnerError> {
        let mut deletes = tokio::task::JoinSet::new();
        for object in objects {
            if !is_older_than(object.last_modified, now, CLEANUP_ORPHAN_GRACE) {
                continue;
            }
            let storage = self.storage.clone();
            let repositories = self.repositories.clone();
            let key = object.key.clone();
            let keep_original = self.config.video_optimization.keep_original;
            if deletes.len() >= 4 {
                deletes
                    .join_next()
                    .await
                    .expect("delete task")
                    .map_err(|error| JobRunnerError::Validation(error.to_string()))??;
            }
            deletes.spawn(async move {
                // Check references immediately before deletion, including retained originals.
                if repositories
                    .clips
                    .storage_key_is_referenced(key.as_str())
                    .await?
                {
                    return Ok::<_, JobRunnerError>(());
                }
                if keep_original {
                    if let Some(prefix) = key.as_str().strip_suffix("/original-source.mp4") {
                        let source = format!("{prefix}/source.mp4");
                        if repositories
                            .clips
                            .storage_key_is_referenced(&source)
                            .await?
                        {
                            return Ok(());
                        }
                    }
                }
                if let Err(error) = delete_if_present(&storage, &key).await {
                    warn!(event = "jobs.orphan_object_cleanup_failed", key = %key, error = %error);
                }
                Ok(())
            });
        }
        while let Some(result) = deletes.join_next().await {
            result.map_err(|error| JobRunnerError::Validation(error.to_string()))??;
        }
        Ok(())
    }

    async fn abort_orphan_multipart_uploads(
        &self,
        now: chrono::DateTime<chrono::Utc>,
    ) -> Result<(), JobRunnerError> {
        let cursor = self
            .repositories
            .jobs
            .sweep_cursor("multipart_uploads")
            .await?;
        let page = self
            .storage
            .list_multipart_uploads_page(MEDIA_OBJECT_PREFIX, cursor.as_deref(), 1000)
            .await?;
        for upload in page.uploads {
            if !is_older_than(upload.initiated_at, now, CLEANUP_ORPHAN_GRACE) {
                continue;
            }
            if self
                .repositories
                .upload_sessions
                .storage_upload_is_active(&upload.upload_id)
                .await?
            {
                continue;
            }
            if let Err(error) = self
                .storage
                .abort_multipart_upload(&upload.upload_id, &upload.key)
                .await
            {
                warn!(event = "jobs.orphan_multipart_cleanup_failed", upload_id = %upload.upload_id, key = %upload.key, error = %error);
            }
        }
        self.repositories
            .jobs
            .set_sweep_cursor("multipart_uploads", page.next_cursor.as_deref())
            .await?;
        if page.next_cursor.is_none() {
            self.repositories
                .jobs
                .set_sweep_cursor("multipart_uploads_done", Some("complete"))
                .await?;
        }
        Ok(())
    }
}

fn clip_storage_keys(clip: &Clip) -> Result<Vec<ObjectKey>, JobRunnerError> {
    let mut keys = HashSet::new();
    for key in [
        clip.storage_key.as_deref(),
        clip.poster_key.as_deref(),
        clip.thumbnail_key.as_deref(),
    ]
    .into_iter()
    .flatten()
    {
        keys.insert(key.to_string());
    }
    if let Some(storage_key) = clip.storage_key.as_deref() {
        if let Ok(source_key) = ObjectKey::parse(storage_key) {
            if let Ok(key) = optimized_candidate_key(&source_key) {
                keys.insert(key.as_str().to_string());
            }
            if let Ok(key) = original_source_key(&source_key) {
                keys.insert(key.as_str().to_string());
            }
        }
    }

    keys.into_iter()
        .map(|key| ObjectKey::parse(key).map_err(Into::into))
        .collect()
}

fn clip_source_key(clip: &Clip) -> Result<ObjectKey, JobRunnerError> {
    let storage_key = clip
        .storage_key
        .as_deref()
        .ok_or_else(|| JobRunnerError::Validation("clip is missing storage_key".to_string()))?;
    ObjectKey::parse(storage_key).map_err(Into::into)
}

fn optimized_candidate_key(source_key: &ObjectKey) -> Result<ObjectKey, JobRunnerError> {
    media_token_derivative_key(source_key, "optimized-candidate.mp4")
}

fn original_source_key(source_key: &ObjectKey) -> Result<ObjectKey, JobRunnerError> {
    media_token_derivative_key(source_key, "original-source.mp4")
}

fn media_token_derivative_key(
    source_key: &ObjectKey,
    filename: &str,
) -> Result<ObjectKey, JobRunnerError> {
    let keys = media_keys_for_clip(source_key)?;
    ObjectKey::parse(format!("objects/media/{}/{filename}", keys.media_token)).map_err(Into::into)
}

fn is_meaningfully_smaller(
    candidate_size: u64,
    original_size: u64,
    min_savings_percent: u8,
) -> bool {
    if original_size == 0 || candidate_size >= original_size {
        return false;
    }
    let saved_bytes = original_size - candidate_size;
    saved_bytes.saturating_mul(100) >= original_size.saturating_mul(u64::from(min_savings_percent))
}

async fn delete_if_present(
    storage: &SharedStorageBackend,
    key: &ObjectKey,
) -> Result<(), JobRunnerError> {
    match storage.delete_object(key).await {
        Ok(()) | Err(StorageError::NotFound(_)) => Ok(()),
        Err(error) => Err(error.into()),
    }
}

async fn source_is_confirmed_missing(
    storage: &SharedStorageBackend,
    key: &ObjectKey,
    object_sizes: &HashMap<String, u64>,
) -> Result<bool, StorageError> {
    if object_sizes.contains_key(key.as_str()) {
        return Ok(false);
    }
    storage.object_exists(key).await.map(|exists| !exists)
}

async fn run_with_heartbeat<F, T>(
    jobs: clipline_cloud_db::JobRepository,
    job_id: String,
    runner_id: String,
    lock_timeout: Duration,
    future: F,
) -> Result<T, JobRunnerError>
where
    F: Future<Output = Result<T, JobRunnerError>>,
{
    let heartbeat = async {
        let period = job_heartbeat_interval(lock_timeout);
        let mut interval = tokio::time::interval_at(tokio::time::Instant::now() + period, period);
        interval.set_missed_tick_behavior(MissedTickBehavior::Delay);
        loop {
            interval.tick().await;
            if !jobs.touch_lock(&job_id, &runner_id).await? {
                return Err(JobRunnerError::Validation(
                    "job lock was lost during execution".into(),
                ));
            }
        }
    };
    // Keep polling work while a heartbeat waits for the SQLite writer lock.
    // Awaiting it inside a selected branch could deadlock our own transaction.
    tokio::select! {
        result = future => result,
        result = heartbeat => result,
    }
}

fn job_heartbeat_interval(lock_timeout: Duration) -> Duration {
    let seconds = (lock_timeout.as_secs() / 3).clamp(1, 60);
    Duration::from_secs(seconds)
}

fn chrono_duration(duration: Duration) -> ChronoDuration {
    ChronoDuration::seconds(duration.as_secs().min(86400) as i64)
        + ChronoDuration::nanoseconds(i64::from(duration.subsec_nanos()))
}

async fn sha256_object_hex(
    storage: &SharedStorageBackend,
    key: &ObjectKey,
) -> Result<String, StorageError> {
    let mut object = storage.get_object_stream(key, None).await?;
    let mut hasher = Sha256::new();
    let mut buffer = [0_u8; 64 * 1024];
    loop {
        let read = object.reader.as_mut().read(&mut buffer).await?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    let digest = hasher.finalize();
    Ok(hex_bytes(&digest))
}

fn hex_bytes(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        use std::fmt::Write as _;
        let _ = write!(out, "{byte:02x}");
    }
    out
}

fn is_older_than(
    timestamp: Option<chrono::DateTime<chrono::Utc>>,
    now: chrono::DateTime<chrono::Utc>,
    age: Duration,
) -> bool {
    timestamp.is_some_and(|timestamp| timestamp <= now - chrono_duration(age))
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use clipline_cloud_db::{
        Database, NewClip, NewUploadPart, NewUploadSession, NewUser, Repositories,
    };
    use clipline_cloud_storage::{
        LocalStorage, MediaObjectKeys, PutObjectMetadata, StorageBackend,
    };
    use tokio::fs;
    use tokio::sync::watch;

    use super::*;

    async fn sqlite_repositories() -> (tempfile::TempDir, Repositories) {
        let temp_dir = tempfile::tempdir().expect("temp dir");
        let database_url = format!("sqlite://{}", temp_dir.path().join("test.db").display());
        let database = Database::connect_and_migrate(&database_url)
            .await
            .expect("database");
        (temp_dir, Repositories::new(database))
    }

    #[tokio::test]
    async fn invalid_s3_objects_release_quota_after_storage_cleanup() {
        for wrong_size in [false, true] {
            let (temp_dir, repositories) = sqlite_repositories().await;
            let storage = Arc::new(LocalStorage::new(temp_dir.path().join("storage")));
            let keys = MediaObjectKeys::generate().unwrap();
            storage
                .put_object(
                    &keys.source,
                    bytes::Bytes::from_static(b"bad-object"),
                    PutObjectMetadata::new("video/mp4"),
                )
                .await
                .unwrap();
            let user = repositories
                .users
                .create(&NewUser::new("uploader", "hash", "user"))
                .await
                .unwrap();
            let mut new_clip = NewClip::new(&user.id, "invalid S3 object", "s3");
            new_clip.status = "processing".to_string();
            new_clip.file_size_bytes = Some(if wrong_size { 1 } else { 10 });
            new_clip.checksum_sha256 = Some("0".repeat(64));
            new_clip.storage_key = Some(keys.source.as_str().to_string());
            let clip = repositories.clips.create(&new_clip).await.unwrap();
            let mut session = NewUploadSession::new(
                &clip.id,
                &user.id,
                10,
                keys.source.as_str(),
                now_utc() + chrono::Duration::hours(1),
            );
            session.status = "completed".to_string();
            let session = repositories.upload_sessions.create(&session).await.unwrap();
            let job = enqueue_validate_object(&repositories, &clip.id)
                .await
                .unwrap();
            let runner = JobRunner::new(
                repositories.clone(),
                storage.clone(),
                JobRunnerConfig::default(),
            );
            assert!(runner.run_once().await.unwrap());
            let job = repositories.jobs.get(&job.id).await.unwrap().unwrap();
            assert_eq!(job.status, "dead");
            assert!(!storage.object_exists(&keys.source).await.unwrap());
            assert_eq!(
                repositories
                    .clips
                    .get(&clip.id)
                    .await
                    .unwrap()
                    .unwrap()
                    .status,
                "failed"
            );
            let session = repositories
                .upload_sessions
                .get(&session.id)
                .await
                .unwrap()
                .unwrap();
            assert_eq!(session.status, "failed");
            assert_eq!(
                session.failure_reason.as_deref(),
                Some(if wrong_size {
                    "uploaded object size mismatch: expected 1, got 10"
                } else {
                    "uploaded object SHA-256 mismatch"
                })
            );
            assert_eq!(
                repositories
                    .clips
                    .active_storage_bytes_for_owner(&user.id)
                    .await
                    .unwrap(),
                0
            );
        }
    }

    #[tokio::test]
    async fn source_sweep_rotates_past_the_first_hundred_healthy_clips() {
        let (temp_dir, repositories) = sqlite_repositories().await;
        let storage: SharedStorageBackend =
            Arc::new(LocalStorage::new(temp_dir.path().join("storage")));
        let user = repositories
            .users
            .create(&NewUser::new("rotation", "hash", "user"))
            .await
            .unwrap();
        let healthy_key = MediaObjectKeys::generate().unwrap().source;
        storage
            .put_object(
                &healthy_key,
                bytes::Bytes::from_static(b"source"),
                PutObjectMetadata::new("video/mp4"),
            )
            .await
            .unwrap();
        let mut last_id = String::new();
        for i in 0..101 {
            let mut clip = NewClip::new(&user.id, "sweep", "local");
            clip.id = format!("{i:026}");
            clip.status = "ready".into();
            clip.storage_key = Some(if i == 100 {
                MediaObjectKeys::generate().unwrap().source.to_string()
            } else {
                healthy_key.to_string()
            });
            last_id = clip.id.clone();
            repositories.clips.create(&clip).await.unwrap();
        }
        let runner = JobRunner::new(
            repositories.clone(),
            storage.clone(),
            JobRunnerConfig::default(),
        );
        ensure_cleanup_clip_sweep(&repositories).await.unwrap();
        assert!(runner.run_once().await.unwrap());
        assert_eq!(
            repositories
                .clips
                .get(&last_id)
                .await
                .unwrap()
                .unwrap()
                .status,
            "ready"
        );
        let continuation = repositories
            .jobs
            .get_active_by_kind_and_target(CLEANUP_CLIP_KIND, None, None)
            .await
            .unwrap()
            .unwrap();
        assert!(
            continuation.next_run_at <= now_utc() + ChronoDuration::seconds(2),
            "unfinished sweeps should continue promptly"
        );
        assert_eq!(
            repositories
                .jobs
                .sweep_cursor("media_objects_done")
                .await
                .unwrap()
                .as_deref(),
            Some("complete")
        );
        // Reconstruct the runner to prove the cursor survives process restarts.
        let runner = JobRunner::new(repositories.clone(), storage, JobRunnerConfig::default());
        let continuation = repositories
            .jobs
            .claim_next(
                &runner.config.runner_id,
                continuation.next_run_at,
                now_utc() - ChronoDuration::minutes(5),
            )
            .await
            .unwrap()
            .unwrap();
        runner.run_claimed_job(continuation).await.unwrap();
        assert_eq!(
            repositories
                .clips
                .get(&last_id)
                .await
                .unwrap()
                .unwrap()
                .status,
            "failed"
        );
        assert!(repositories
            .jobs
            .sweep_cursor("ready_sources")
            .await
            .unwrap()
            .is_none());
        assert!(repositories
            .jobs
            .sweep_cursor("media_objects_done")
            .await
            .unwrap()
            .is_none());
        let next_cycle = repositories
            .jobs
            .get_active_by_kind_and_target(CLEANUP_CLIP_KIND, None, None)
            .await
            .unwrap()
            .unwrap();
        assert!(next_cycle.next_run_at >= now_utc() + ChronoDuration::minutes(29));
    }

    async fn queue_upload(
        repositories: &Repositories,
        storage: &LocalStorage,
        source: &std::path::Path,
    ) -> (Clip, Job, MediaObjectKeys) {
        let keys = MediaObjectKeys::generate().unwrap();
        storage
            .put_file(&keys.source, source, PutObjectMetadata::new("video/mp4"))
            .await
            .unwrap();
        let user = repositories
            .users
            .create(&NewUser::new("uploader", "hash", "user"))
            .await
            .unwrap();
        let mut clip = NewClip::new(&user.id, "upload", "local");
        clip.status = "processing".into();
        clip.file_size_bytes = Some(fs::metadata(source).await.unwrap().len() as i64);
        clip.storage_key = Some(keys.source.as_str().into());
        clip.duration_ms = Some(1);
        clip.audio_codec = Some("aac".into());
        let clip = repositories.clips.create(&clip).await.unwrap();
        let mut session = NewUploadSession::new(
            &clip.id,
            &user.id,
            clip.file_size_bytes.unwrap(),
            keys.source.as_str(),
            now_utc() + ChronoDuration::hours(1),
        );
        session.status = "completed".into();
        session.completed_at = Some(now_utc());
        repositories.upload_sessions.create(&session).await.unwrap();
        let job = enqueue_validate_object(repositories, &clip.id)
            .await
            .unwrap();
        (clip, job, keys)
    }

    #[tokio::test]
    async fn invalid_bytes_wrong_container_and_audio_only_fail_before_publication() {
        let fixtures = tempfile::tempdir().unwrap();
        let invalid = fixtures.path().join("invalid.mp4");
        fs::write(&invalid, b"not a movie").await.unwrap();
        let matroska = fixtures.path().join("video.mkv");
        write_test_video(&matroska, false).await;
        let audio = fixtures.path().join("audio.mp4");
        assert!(tokio::process::Command::new("ffmpeg")
            .args(["-v", "error", "-f", "lavfi", "-i", "anullsrc", "-t", "0.1", "-c:a", "aac"])
            .arg(&audio)
            .status()
            .await
            .unwrap()
            .success());

        for source in [&invalid, &matroska, &audio] {
            for enabled in [false, true] {
                let (dir, repositories) = sqlite_repositories().await;
                let storage = Arc::new(LocalStorage::new(dir.path().join("storage")));
                let (clip, job, keys) = queue_upload(&repositories, &storage, source).await;
                let runner = optimization_runner(
                    &repositories,
                    storage.clone(),
                    VideoOptimizationConfig {
                        enabled,
                        ..Default::default()
                    },
                );
                assert!(runner.run_once().await.unwrap());
                let job = repositories.jobs.get(&job.id).await.unwrap().unwrap();
                assert_eq!(job.status, "dead", "{source:?}: {:?}", job.last_error);
                assert_eq!(
                    repositories
                        .clips
                        .get(&clip.id)
                        .await
                        .unwrap()
                        .unwrap()
                        .status,
                    "failed"
                );
                assert!(!storage.object_exists(&keys.source).await.unwrap());
                assert!(repositories
                    .jobs
                    .list_due(now_utc(), 10)
                    .await
                    .unwrap()
                    .is_empty());
                assert_eq!(
                    repositories
                        .clips
                        .active_storage_bytes_for_owner(&clip.owner_user_id)
                        .await
                        .unwrap(),
                    0
                );
            }
        }
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn worker_uses_current_vod_policy_and_probed_duration_instead_of_client_claims() {
        use std::os::unix::fs::PermissionsExt;

        let fixtures = tempfile::tempdir().unwrap();
        let source = fixtures.path().join("video.mp4");
        write_test_video(&source, true).await;
        for (enabled, allow, duration, expected_ms, ready) in [
            (false, false, "59.999", Some(59_999), true),
            (true, false, "60.000", None, false),
            (false, false, "60.001", None, false),
            (true, false, "N/A", None, false),
            (false, true, "N/A", None, true),
            (true, true, "90", Some(90_000), true),
        ] {
            let (dir, repositories) = sqlite_repositories().await;
            let storage = Arc::new(LocalStorage::new(dir.path().join("storage")));
            let (clip, job, keys) = queue_upload(&repositories, &storage, &source).await;
            repositories
                .settings
                .update(&clipline_cloud_db::UpdateAppSettings {
                    allow_vod_uploads: Some(allow),
                    vod_threshold_minutes: Some(1),
                    ..Default::default()
                })
                .await
                .unwrap();

            // Make duration edge cases deterministic without depending on muxer rounding.
            let probe = dir.path().join("ffprobe");
            let output = serde_json::json!({
                "format": {"format_name": "mov,mp4,m4a,3gp,3g2,mj2", "duration": duration},
                "streams": [{"codec_type": "video", "codec_name": "h264", "width": 320, "height": 180}]
            });
            fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(0o711))
                .await
                .unwrap();
            fs::write(&probe, format!("#!/bin/sh\nprintf '%s' '{output}'\n"))
                .await
                .unwrap();
            fs::set_permissions(&probe, std::fs::Permissions::from_mode(0o755))
                .await
                .unwrap();
            let mut config = JobRunnerConfig::default();
            config.video_optimization.enabled = enabled;
            config.media_processing.ffprobe_bin = probe.to_str().unwrap().into();
            let runner = JobRunner::new(repositories.clone(), storage.clone(), config);
            assert!(runner.run_once().await.unwrap());
            let job = repositories.jobs.get(&job.id).await.unwrap().unwrap();
            let clip = repositories.clips.get(&clip.id).await.unwrap().unwrap();
            assert_eq!(storage.object_exists(&keys.source).await.unwrap(), ready);
            if ready {
                assert_eq!(job.status, "succeeded");
                assert_eq!(clip.status, "ready");
                assert_eq!(clip.duration_ms, expected_ms);
                assert_eq!(clip.audio_codec, None);
            } else {
                assert_eq!(job.status, "dead");
                let session = repositories
                    .upload_sessions
                    .get_by_clip_id(&clip.id)
                    .await
                    .unwrap()
                    .unwrap();
                assert_eq!(session.status, "failed");
                assert_eq!(session.failure_reason, job.last_error);
                assert!(job.last_error.unwrap().contains("VOD"));
                assert_eq!(clip.status, "failed");
                assert!(repositories
                    .jobs
                    .list_due(now_utc(), 10)
                    .await
                    .unwrap()
                    .is_empty());
            }
        }
    }

    #[tokio::test]
    async fn ready_validation_replay_recovers_followups_without_readmitting_the_upload() {
        for (enabled, exhausted, expected) in [
            (true, false, OPTIMIZE_VIDEO_KIND),
            (false, false, REFRESH_ARTIFACTS_KIND),
            (true, true, REFRESH_ARTIFACTS_KIND),
        ] {
            let (dir, repositories) = sqlite_repositories().await;
            let storage = Arc::new(LocalStorage::new(dir.path().join("storage")));
            let source = dir.path().join("video.mp4");
            fs::write(&source, b"previously accepted source")
                .await
                .unwrap();
            let (clip, job, keys) = queue_upload(&repositories, &storage, &source).await;
            repositories
                .clips
                .update_probe_metadata(&clip.id, Some(90_000), None, None, None, None, None)
                .await
                .unwrap();
            repositories
                .clips
                .set_media_artifact_keys(
                    &clip.id,
                    Some(keys.poster.as_str()),
                    Some(keys.thumbnail.as_str()),
                )
                .await
                .unwrap();
            assert!(repositories.clips.mark_ready(&clip.id).await.unwrap());
            repositories
                .settings
                .update(&clipline_cloud_db::UpdateAppSettings {
                    allow_vod_uploads: Some(false),
                    vod_threshold_minutes: Some(1),
                    ..Default::default()
                })
                .await
                .unwrap();
            if exhausted {
                repositories
                    .clips
                    .record_video_optimization(&clip.id, "reencoded")
                    .await
                    .unwrap();
                repositories
                    .jobs
                    .mark_retry(&job.id, job.max_attempts, now_utc(), "interrupted")
                    .await
                    .unwrap();
            }
            let runner = optimization_runner(
                &repositories,
                storage.clone(),
                VideoOptimizationConfig {
                    enabled,
                    ..Default::default()
                },
            );
            assert!(runner.run_once().await.unwrap());
            let clip = repositories.clips.get(&clip.id).await.unwrap().unwrap();
            assert_eq!(clip.status, "ready");
            assert_eq!(clip.duration_ms, Some(90_000));
            assert!(storage.object_exists(&keys.source).await.unwrap());
            let session = repositories
                .upload_sessions
                .get_by_clip_id(&clip.id)
                .await
                .unwrap()
                .unwrap();
            assert_eq!(session.status, "completed");
            let pending = repositories.jobs.list_due(now_utc(), 10).await.unwrap();
            assert_eq!(pending.len(), 1);
            assert_eq!(pending[0].kind, expected);
            assert_eq!(pending[0].target_id.as_deref(), Some(clip.id.as_str()));
        }
    }

    #[tokio::test]
    async fn unavailable_probe_retries_without_deleting_or_publishing_the_upload() {
        let (dir, repositories) = sqlite_repositories().await;
        let storage = Arc::new(LocalStorage::new(dir.path().join("storage")));
        let source = dir.path().join("video.mp4");
        write_test_video(&source, true).await;
        let (clip, job, keys) = queue_upload(&repositories, &storage, &source).await;
        let mut config = JobRunnerConfig {
            retry_base_delay: Duration::ZERO,
            retry_max_delay: Duration::ZERO,
            ..Default::default()
        };
        for (attempt, program) in [
            dir.path().join("missing-ffprobe").display().to_string(),
            // ffmpeg exits unsuccessfully on ffprobe-only flags, without a media verdict.
            "ffmpeg".to_string(),
        ]
        .into_iter()
        .enumerate()
        {
            config.media_processing.ffprobe_bin = program;
            let runner = JobRunner::new(repositories.clone(), storage.clone(), config.clone());
            assert!(runner.run_once().await.unwrap());
            let job = repositories.jobs.get(&job.id).await.unwrap().unwrap();
            assert_eq!(job.status, "pending");
            assert_eq!(job.attempts, attempt as i64 + 1);
            let pending = repositories.clips.get(&clip.id).await.unwrap().unwrap();
            assert_eq!(pending.status, "processing");
            assert_eq!(pending.duration_ms, clip.duration_ms);
            assert!(storage.object_exists(&keys.source).await.unwrap());
        }
    }

    #[tokio::test]
    async fn failed_preview_keeps_validated_source_ready_and_schedules_refresh() {
        let (temp_dir, repositories) = sqlite_repositories().await;
        let storage = Arc::new(LocalStorage::new(temp_dir.path().join("storage")));
        let source = temp_dir.path().join("video.mp4");
        write_test_video(&source, true).await;
        let (clip, job, _) = queue_upload(&repositories, &storage, &source).await;
        let mut config = JobRunnerConfig::default();
        config.media_processing.ffmpeg_bin =
            temp_dir.path().join("missing-ffmpeg").display().to_string();
        let runner = JobRunner::new(repositories.clone(), storage, config);
        assert!(runner.run_once().await.expect("run once"));

        let clip = repositories
            .clips
            .get(&clip.id)
            .await
            .expect("get clip")
            .expect("clip exists");
        assert_eq!(clip.status, "ready");
        assert_eq!(clip.width, Some(320));
        assert!(clip.duration_ms.unwrap() > 1);
        let job = repositories
            .jobs
            .get(&job.id)
            .await
            .expect("get job")
            .expect("job exists");
        assert_eq!(job.status, "succeeded");

        let mut queued_kinds = repositories
            .jobs
            .list_due(now_utc() + chrono::Duration::seconds(1), 10)
            .await
            .expect("due jobs")
            .into_iter()
            .map(|job| job.kind)
            .collect::<Vec<_>>();
        queued_kinds.sort();
        assert_eq!(queued_kinds, vec![REFRESH_ARTIFACTS_KIND.to_string()]);
    }

    #[tokio::test]
    async fn first_share_has_a_jpeg_before_any_background_optimization() {
        let (temp_dir, repositories) = sqlite_repositories().await;
        let storage = Arc::new(LocalStorage::new(temp_dir.path().join("storage")));
        let user = repositories
            .users
            .create(&NewUser::new("uploader", "hash", "user"))
            .await
            .unwrap();
        let source = temp_dir.path().join("source.mp4");
        write_test_video(&source, true).await;
        for (visibility, enabled) in [("unlisted", false), ("public", true)] {
            let keys = MediaObjectKeys::generate().unwrap();
            storage
                .put_file(&keys.source, &source, PutObjectMetadata::new("video/mp4"))
                .await
                .unwrap();
            let mut clip = NewClip::new(&user.id, "first share", "local");
            clip.status = "processing".into();
            clip.visibility = visibility.into();
            clip.public_share_id = Some(visibility.into());
            clip.file_size_bytes = Some(fs::metadata(&source).await.unwrap().len() as i64);
            clip.storage_key = Some(keys.source.as_str().into());
            clip.poster_key = Some(keys.poster.as_str().into());
            let clip = repositories.clips.create(&clip).await.unwrap();
            enqueue_validate_object(&repositories, &clip.id)
                .await
                .unwrap();
            let runner = optimization_runner(
                &repositories,
                storage.clone(),
                VideoOptimizationConfig {
                    enabled,
                    ..Default::default()
                },
            );
            assert!(runner.run_once().await.unwrap());
            let shared = repositories
                .clips
                .get_by_public_share_id(visibility)
                .await
                .unwrap()
                .expect("shareable after validation");
            let poster = ObjectKey::parse(shared.poster_key.unwrap()).unwrap();
            let jpeg = storage.get_object(&poster, None).await.unwrap();
            assert!(jpeg.bytes.starts_with(b"\xff\xd8\xff"));
            assert_eq!(jpeg.metadata.content_type, "image/jpeg");
            let pending = repositories.jobs.list_due(now_utc(), 10).await.unwrap();
            if enabled {
                assert_eq!(pending.len(), 1);
                assert_eq!(pending[0].kind, OPTIMIZE_VIDEO_KIND);
            } else {
                assert!(pending.is_empty());
                assert!(storage.object_exists(&keys.thumbnail).await.unwrap());
            }
        }
    }

    #[tokio::test]
    async fn disabled_optimize_video_job_enqueues_refresh_jobs() {
        let (temp_dir, repositories) = sqlite_repositories().await;
        let storage = Arc::new(LocalStorage::new(temp_dir.path().join("storage")));
        let user = repositories
            .users
            .create(&NewUser::new("admin", "hash", "admin"))
            .await
            .expect("user");
        let mut clip = NewClip::new(&user.id, "ready clip", "local");
        clip.status = "ready".to_string();
        let clip = repositories.clips.create(&clip).await.expect("clip");
        let job = enqueue_optimize_video(&repositories, &clip.id)
            .await
            .expect("enqueue optimize");

        let runner = JobRunner::new(
            repositories.clone(),
            storage,
            JobRunnerConfig {
                runner_id: "test-runner".to_string(),
                poll_interval: Duration::from_millis(10),
                concurrency: 4,
                lock_timeout: Duration::from_secs(60),
                retry_base_delay: Duration::from_millis(1),
                retry_max_delay: Duration::from_millis(10),
                video_optimization: VideoOptimizationConfig::default(),
                media_processing: crate::media_processing::MediaProcessingConfig::default(),
            },
        );
        assert!(runner.run_once().await.expect("run once"));

        let job = repositories
            .jobs
            .get(&job.id)
            .await
            .expect("get job")
            .expect("job exists");
        assert_eq!(job.status, "succeeded");
        let mut queued_kinds = repositories
            .jobs
            .list_due(now_utc() + chrono::Duration::seconds(1), 10)
            .await
            .expect("due jobs")
            .into_iter()
            .map(|job| job.kind)
            .collect::<Vec<_>>();
        queued_kinds.sort();
        assert_eq!(queued_kinds, vec![REFRESH_ARTIFACTS_KIND.to_string()]);
    }

    #[tokio::test]
    async fn dead_optimize_video_job_enqueues_refresh_jobs() {
        let (temp_dir, repositories) = sqlite_repositories().await;
        let storage = Arc::new(LocalStorage::new(temp_dir.path().join("storage")));
        let user = repositories
            .users
            .create(&NewUser::new("admin", "hash", "admin"))
            .await
            .expect("user");
        let mut clip = NewClip::new(&user.id, "ready clip", "local");
        clip.status = "ready".to_string();
        let clip = repositories.clips.create(&clip).await.expect("clip");
        let mut job = NewJob::new(OPTIMIZE_VIDEO_KIND, now_utc());
        job.target_id = Some(clip.id.clone());
        job.max_attempts = 1;
        let job = repositories.jobs.create(&job).await.expect("job");

        let runner = JobRunner::new(
            repositories.clone(),
            storage,
            JobRunnerConfig {
                runner_id: "test-runner".to_string(),
                poll_interval: Duration::from_millis(10),
                concurrency: 4,
                lock_timeout: Duration::from_secs(60),
                retry_base_delay: Duration::from_millis(1),
                retry_max_delay: Duration::from_millis(10),
                media_processing: crate::media_processing::MediaProcessingConfig::default(),
                video_optimization: VideoOptimizationConfig {
                    enabled: true,
                    ..VideoOptimizationConfig::default()
                },
            },
        );
        assert!(runner.run_once().await.expect("run once"));

        let job = repositories
            .jobs
            .get(&job.id)
            .await
            .expect("get job")
            .expect("job exists");
        assert_eq!(job.status, "dead");
        assert_eq!(
            repositories
                .clips
                .video_optimization_outcome(&clip.id)
                .await
                .unwrap()
                .as_deref(),
            Some("failed")
        );
        let mut queued_kinds = repositories
            .jobs
            .list_due(now_utc() + chrono::Duration::seconds(1), 10)
            .await
            .expect("due jobs")
            .into_iter()
            .map(|job| job.kind)
            .collect::<Vec<_>>();
        queued_kinds.sort();
        assert_eq!(queued_kinds, vec![REFRESH_ARTIFACTS_KIND.to_string()]);
    }

    fn optimization_runner(
        repositories: &Repositories,
        storage: Arc<LocalStorage>,
        video_optimization: VideoOptimizationConfig,
    ) -> JobRunner {
        JobRunner::new(
            repositories.clone(),
            storage,
            JobRunnerConfig {
                runner_id: "test-runner".to_string(),
                poll_interval: Duration::from_millis(10),
                concurrency: 4,
                lock_timeout: Duration::from_secs(60),
                retry_base_delay: Duration::from_millis(1),
                retry_max_delay: Duration::from_millis(10),
                video_optimization,
                media_processing: crate::media_processing::MediaProcessingConfig::default(),
            },
        )
    }

    async fn write_test_video(path: &std::path::Path, faststart: bool) {
        let mut command = tokio::process::Command::new("ffmpeg");
        command.args([
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "testsrc2=size=320x180:rate=15",
            "-t",
            "0.5",
            "-c:v",
            "libx264",
            "-threads",
            "1",
            "-pix_fmt",
            "yuv420p",
        ]);
        if faststart {
            command.args(["-movflags", "+faststart"]);
        }
        assert!(command.arg(path).status().await.unwrap().success());
    }

    #[tokio::test]
    async fn reconciled_optimize_video_records_an_outcome_for_backfill() {
        let (temp_dir, repositories) = sqlite_repositories().await;
        let storage = Arc::new(LocalStorage::new(temp_dir.path().join("storage")));
        storage.probe().await.expect("probe");
        let user = repositories
            .users
            .create(&NewUser::new("admin", "hash", "admin"))
            .await
            .expect("user");
        let source = temp_dir.path().join("source.mp4");
        write_test_video(&source, false).await;
        let source_size = fs::metadata(&source).await.unwrap().len() as i64;
        let keys = MediaObjectKeys::generate().expect("keys");
        storage
            .put_file(&keys.source, &source, PutObjectMetadata::new("video/mp4"))
            .await
            .expect("put source");
        // A source replaced before its new size was recorded.
        let mut clip = NewClip::new(&user.id, "replaced source", "local");
        clip.status = "ready".to_string();
        clip.file_size_bytes = Some(source_size + 1);
        clip.storage_key = Some(keys.source.as_str().to_string());
        let clip = repositories.clips.create(&clip).await.expect("clip");
        let job = enqueue_optimize_video(&repositories, &clip.id)
            .await
            .expect("enqueue optimize");

        let runner = optimization_runner(
            &repositories,
            storage,
            VideoOptimizationConfig {
                enabled: true,
                ..VideoOptimizationConfig::default()
            },
        );
        assert!(runner.run_once().await.expect("run once"));

        let job = repositories.jobs.get(&job.id).await.unwrap().unwrap();
        assert_eq!(job.status, "succeeded", "{:?}", job.last_error);
        let clip = repositories.clips.get(&clip.id).await.unwrap().unwrap();
        assert_eq!(clip.file_size_bytes, Some(source_size));
        assert_eq!(
            repositories
                .clips
                .video_optimization_outcome(&clip.id)
                .await
                .unwrap()
                .as_deref(),
            Some("reconciled")
        );
    }

    fn second_box_type(bytes: &[u8]) -> &[u8] {
        let first = u32::from_be_bytes(bytes[0..4].try_into().unwrap()) as usize;
        &bytes[first + 4..first + 8]
    }

    #[tokio::test]
    async fn optimize_video_moves_tail_index_forward_when_reencode_does_not_pay_off() {
        for (faststart, min_savings_percent, expected_outcome) in [
            (false, 100, "faststart_remux"),
            (true, 100, "skipped"),
            (false, 0, "reencoded"),
        ] {
            let (temp_dir, repositories) = sqlite_repositories().await;
            let storage = Arc::new(LocalStorage::new(temp_dir.path().join("storage")));
            storage.probe().await.expect("probe");
            let user = repositories
                .users
                .create(&NewUser::new("admin", "hash", "admin"))
                .await
                .expect("user");
            let source = temp_dir.path().join("source.mp4");
            write_test_video(&source, faststart).await;
            let source_size = fs::metadata(&source).await.unwrap().len();
            let keys = MediaObjectKeys::generate().expect("keys");
            storage
                .put_file(&keys.source, &source, PutObjectMetadata::new("video/mp4"))
                .await
                .expect("put source");
            let mut clip = NewClip::new(&user.id, "tail indexed", "local");
            clip.status = "ready".to_string();
            clip.file_size_bytes = Some(source_size as i64);
            clip.storage_key = Some(keys.source.as_str().to_string());
            let clip = repositories.clips.create(&clip).await.expect("clip");
            let job = enqueue_optimize_video(&repositories, &clip.id)
                .await
                .expect("enqueue optimize");

            // Requiring 100% savings makes every re-encode "not worth it".
            let runner = optimization_runner(
                &repositories,
                storage.clone(),
                VideoOptimizationConfig {
                    enabled: true,
                    min_savings_percent,
                    ..VideoOptimizationConfig::default()
                },
            );
            assert!(runner.run_once().await.expect("run once"));

            let job = repositories.jobs.get(&job.id).await.unwrap().unwrap();
            assert_eq!(job.status, "succeeded", "{:?}", job.last_error);
            assert_eq!(
                repositories
                    .clips
                    .video_optimization_outcome(&clip.id)
                    .await
                    .unwrap()
                    .as_deref(),
                Some(expected_outcome)
            );
            let stored = storage.get_object(&keys.source, None).await.unwrap();
            assert_eq!(second_box_type(&stored.bytes), b"moov");
            let clip = repositories.clips.get(&clip.id).await.unwrap().unwrap();
            assert_eq!(clip.file_size_bytes, Some(stored.bytes.len() as i64));
            assert_eq!(clip.audio_codec, None);
            assert!(!storage
                .object_exists(&optimized_candidate_key(&keys.source).unwrap())
                .await
                .unwrap());
        }
    }

    #[tokio::test]
    async fn backfill_feeds_unoptimized_ready_clips_one_at_a_time() {
        let (temp_dir, repositories) = sqlite_repositories().await;
        let storage = Arc::new(LocalStorage::new(temp_dir.path().join("storage")));
        let user = repositories
            .users
            .create(&NewUser::new("admin", "hash", "admin"))
            .await
            .expect("user");
        let mut clips = Vec::new();
        for title in ["optimized", "first", "second"] {
            let mut clip = NewClip::new(&user.id, title, "local");
            clip.status = "ready".to_string();
            clip.storage_key = Some(
                MediaObjectKeys::generate()
                    .unwrap()
                    .source
                    .as_str()
                    .to_string(),
            );
            clips.push(repositories.clips.create(&clip).await.expect("clip"));
        }
        // The backfill walks clips in id order, and ULIDs minted in the same
        // millisecond sort randomly, so order the two candidates by id.
        clips[1..].sort_by(|a, b| a.id.cmp(&b.id));
        let (first, second) = (clips[1].title.clone(), clips[2].title.clone());
        repositories
            .clips
            .record_video_optimization(&clips[0].id, "reencoded")
            .await
            .unwrap();
        repositories
            .clips
            .record_video_optimization("missing-clip", "failed")
            .await
            .expect("missing clips record nothing");
        let backfill = ensure_optimize_video_backfill(&repositories)
            .await
            .unwrap()
            .expect("backfill job");
        let runner = optimization_runner(
            &repositories,
            storage,
            VideoOptimizationConfig {
                enabled: true,
                backfill: true,
                ..VideoOptimizationConfig::default()
            },
        );
        let active_optimize_targets = || async {
            let mut targets = Vec::new();
            for clip in &clips {
                if repositories
                    .jobs
                    .get_active_by_kind_and_target(
                        OPTIMIZE_VIDEO_KIND,
                        Some("clip"),
                        Some(&clip.id),
                    )
                    .await
                    .unwrap()
                    .is_some()
                {
                    targets.push(clip.title.clone());
                }
            }
            targets
        };

        runner.backfill_optimize_video(&backfill).await.unwrap();
        assert_eq!(active_optimize_targets().await, vec![first.as_str()]);
        // An optimization in flight holds the backfill back.
        runner.backfill_optimize_video(&backfill).await.unwrap();
        assert_eq!(active_optimize_targets().await, vec![first.as_str()]);
        // A job that ends without an outcome leaves its clip eligible again.
        let unfinished = repositories
            .jobs
            .get_active_by_kind_and_target(OPTIMIZE_VIDEO_KIND, Some("clip"), Some(&clips[1].id))
            .await
            .unwrap()
            .unwrap();
        repositories.jobs.delete(&unfinished.id).await.unwrap();
        runner.backfill_optimize_video(&backfill).await.unwrap();
        assert_eq!(active_optimize_targets().await, vec![first.as_str()]);

        for (finished, next) in [(1, vec![second.as_str()]), (2, Vec::<&str>::new())] {
            let job = repositories
                .jobs
                .get_active_by_kind_and_target(
                    OPTIMIZE_VIDEO_KIND,
                    Some("clip"),
                    Some(&clips[finished].id),
                )
                .await
                .unwrap()
                .unwrap();
            repositories.jobs.delete(&job.id).await.unwrap();
            repositories
                .clips
                .record_video_optimization(&clips[finished].id, "skipped")
                .await
                .unwrap();
            runner.backfill_optimize_video(&backfill).await.unwrap();
            assert_eq!(active_optimize_targets().await, next);
        }
    }

    #[tokio::test]
    async fn failing_job_retries_then_goes_dead_and_marks_clip_failed() {
        let (temp_dir, repositories) = sqlite_repositories().await;
        let storage = Arc::new(LocalStorage::new(temp_dir.path().join("storage")));
        storage.probe().await.expect("probe");
        let user = repositories
            .users
            .create(&NewUser::new("admin", "hash", "admin"))
            .await
            .expect("user");
        let mut clip = NewClip::new(&user.id, "missing object", "local");
        clip.status = "processing".to_string();
        clip.file_size_bytes = Some(10);
        clip.storage_key = Some(
            "objects/media/missing000000000000000000000000000000000000/source.mp4".to_string(),
        );
        let clip = repositories.clips.create(&clip).await.expect("clip");
        let mut session = NewUploadSession::new(
            &clip.id,
            &user.id,
            10,
            clip.storage_key.as_deref().expect("storage key"),
            now_utc() + chrono::Duration::hours(1),
        );
        session.status = "completed".to_string();
        let session = repositories
            .upload_sessions
            .create(&session)
            .await
            .expect("upload session");
        let mut job = NewJob::new(VALIDATE_OBJECT_KIND, now_utc());
        job.target_type = Some("clip".to_string());
        job.target_id = Some(clip.id.clone());
        job.max_attempts = 1;
        let job = repositories.jobs.create(&job).await.expect("job");

        let runner = JobRunner::new(
            repositories.clone(),
            storage,
            JobRunnerConfig {
                runner_id: "test-runner".to_string(),
                poll_interval: Duration::from_millis(10),
                concurrency: 4,
                lock_timeout: Duration::from_secs(60),
                retry_base_delay: Duration::from_millis(1),
                retry_max_delay: Duration::from_millis(10),
                video_optimization: VideoOptimizationConfig::default(),
                media_processing: crate::media_processing::MediaProcessingConfig::default(),
            },
        );
        assert!(runner.run_once().await.expect("run once"));

        let job = repositories
            .jobs
            .get(&job.id)
            .await
            .expect("get job")
            .expect("job exists");
        assert_eq!(job.status, "dead");
        assert_eq!(job.attempts, 1);
        assert!(job.last_error.is_some());
        let clip = repositories
            .clips
            .get(&clip.id)
            .await
            .expect("get clip")
            .expect("clip exists");
        assert_eq!(clip.status, "failed");
        let session = repositories
            .upload_sessions
            .get(&session.id)
            .await
            .expect("get upload session")
            .expect("upload session exists");
        assert_eq!(session.status, "failed");
        assert_eq!(
            session.failure_reason.as_deref(),
            Some("uploaded object could not be validated after maximum attempts")
        );
        assert!(session.failed_at.is_some());
    }

    #[tokio::test]
    async fn cleanup_session_aborts_expired_uploads_and_schedules_next_sweep() {
        let (temp_dir, repositories) = sqlite_repositories().await;
        let storage = Arc::new(LocalStorage::new(temp_dir.path().join("storage")));
        storage.probe().await.expect("probe");
        let user = repositories
            .users
            .create(&NewUser::new("admin", "hash", "admin"))
            .await
            .expect("user");
        let keys = MediaObjectKeys::generate().expect("keys");
        let upload_id = storage
            .create_multipart_upload(&keys.source)
            .await
            .expect("create multipart");
        let uploaded_part = storage
            .upload_part(
                &upload_id,
                &keys.source,
                1,
                bytes::Bytes::from_static(b"partial"),
            )
            .await
            .expect("upload part");

        let mut clip = NewClip::new(&user.id, "expired upload", "local");
        clip.storage_key = Some(keys.source.as_str().to_string());
        let clip = repositories.clips.create(&clip).await.expect("clip");
        let mut session = NewUploadSession::new(
            &clip.id,
            &user.id,
            1024,
            keys.source.as_str(),
            now_utc() - chrono::Duration::minutes(1),
        );
        session.status = "uploading".to_string();
        session.storage_upload_id = Some(upload_id.clone());
        let session = repositories
            .upload_sessions
            .create(&session)
            .await
            .expect("session");
        let mut part = NewUploadPart::new(
            &session.id,
            i64::from(uploaded_part.part_number),
            uploaded_part.size_bytes as i64,
        );
        part.etag = Some(uploaded_part.etag);
        repositories
            .upload_parts
            .upsert(&part)
            .await
            .expect("part row");
        let job = enqueue_cleanup_session_sweep(&repositories, now_utc())
            .await
            .expect("enqueue cleanup");

        let runner = JobRunner::new(
            repositories.clone(),
            storage.clone(),
            JobRunnerConfig {
                runner_id: "test-runner".to_string(),
                poll_interval: Duration::from_millis(10),
                concurrency: 4,
                lock_timeout: Duration::from_secs(60),
                retry_base_delay: Duration::from_millis(1),
                retry_max_delay: Duration::from_millis(10),
                video_optimization: VideoOptimizationConfig::default(),
                media_processing: crate::media_processing::MediaProcessingConfig::default(),
            },
        );
        assert!(runner.run_once().await.expect("run once"));
        let completed_job = repositories.jobs.get(&job.id).await.unwrap().unwrap();
        assert!(
            completed_job.last_error.is_none(),
            "cleanup failed: {:?}",
            completed_job.last_error
        );

        let session = repositories
            .upload_sessions
            .get(&session.id)
            .await
            .expect("get session")
            .expect("session exists");
        assert_eq!(session.status, "aborted");
        let clip = repositories
            .clips
            .get(&clip.id)
            .await
            .expect("get clip")
            .expect("clip exists");
        assert_eq!(clip.status, "deleted");
        assert!(repositories
            .upload_parts
            .list_for_session(&session.id)
            .await
            .expect("parts")
            .is_empty());
        let job = repositories
            .jobs
            .get(&job.id)
            .await
            .expect("get job")
            .expect("job exists");
        assert_eq!(job.status, "succeeded");

        let next_sweep = repositories
            .jobs
            .list_due(now_utc() + chrono::Duration::minutes(16), 10)
            .await
            .expect("due jobs")
            .into_iter()
            .find(|job| job.kind == CLEANUP_SESSION_KIND)
            .expect("next cleanup sweep");
        assert_eq!(next_sweep.target_type, None);
        assert_eq!(next_sweep.target_id, None);
    }

    #[tokio::test]
    async fn cleanup_session_keeps_single_put_object_after_guarded_abort() {
        let (temp_dir, repositories) = sqlite_repositories().await;
        let storage = Arc::new(LocalStorage::new(temp_dir.path().join("storage")));
        storage.probe().await.expect("probe");
        let user = repositories
            .users
            .create(&NewUser::new("admin", "hash", "admin"))
            .await
            .expect("user");
        let keys = MediaObjectKeys::generate().expect("keys");
        storage
            .put_object(
                &keys.source,
                bytes::Bytes::from_static(b"finished body"),
                PutObjectMetadata::new("video/mp4"),
            )
            .await
            .expect("put object");

        let mut clip = NewClip::new(&user.id, "expired single put", "local");
        clip.storage_key = Some(keys.source.as_str().to_string());
        let clip = repositories.clips.create(&clip).await.expect("clip");
        let mut session = NewUploadSession::new(
            &clip.id,
            &user.id,
            1024,
            keys.source.as_str(),
            now_utc() - chrono::Duration::minutes(1),
        );
        session.status = "uploading".to_string();
        let session = repositories
            .upload_sessions
            .create(&session)
            .await
            .expect("session");
        enqueue_cleanup_session_sweep(&repositories, now_utc())
            .await
            .expect("enqueue cleanup");

        let runner = JobRunner::new(
            repositories.clone(),
            storage.clone(),
            JobRunnerConfig {
                runner_id: "test-runner".to_string(),
                poll_interval: Duration::from_millis(10),
                concurrency: 4,
                lock_timeout: Duration::from_secs(60),
                retry_base_delay: Duration::from_millis(1),
                retry_max_delay: Duration::from_millis(10),
                video_optimization: VideoOptimizationConfig::default(),
                media_processing: crate::media_processing::MediaProcessingConfig::default(),
            },
        );
        assert!(runner.run_once().await.expect("run once"));

        let session = repositories
            .upload_sessions
            .get(&session.id)
            .await
            .expect("get session")
            .expect("session exists");
        assert_eq!(session.status, "aborted");
        let clip = repositories
            .clips
            .get(&clip.id)
            .await
            .expect("get clip")
            .expect("clip exists");
        assert_eq!(clip.status, "deleted");
        assert!(storage
            .object_exists(&keys.source)
            .await
            .expect("object is retained for orphan cleanup"));
    }

    #[tokio::test]
    async fn dead_cleanup_sweep_rearms_next_global_sweep() {
        assert_dead_cleanup_rearms(CLEANUP_SESSION_KIND, chrono::Duration::minutes(16)).await;
        assert_dead_cleanup_rearms(CLEANUP_CLIP_KIND, chrono::Duration::minutes(31)).await;
    }

    #[tokio::test]
    async fn stale_dead_cleanup_sweep_rearms_before_execution() {
        assert_stale_dead_cleanup_rearms(CLEANUP_SESSION_KIND, chrono::Duration::minutes(16)).await;
        assert_stale_dead_cleanup_rearms(CLEANUP_CLIP_KIND, chrono::Duration::minutes(31)).await;
    }

    async fn assert_dead_cleanup_rearms(kind: &'static str, due_after: chrono::Duration) {
        let (temp_dir, repositories) = sqlite_repositories().await;
        let storage = Arc::new(LocalStorage::new(temp_dir.path().join("storage")));
        storage.probe().await.expect("probe");
        let mut job = NewJob::new(kind, now_utc());
        job.target_type = Some("clip".to_string());
        job.max_attempts = 1;
        let job = repositories.jobs.create(&job).await.expect("job");
        let runner = JobRunner::new(
            repositories.clone(),
            storage,
            JobRunnerConfig {
                runner_id: "test-runner".to_string(),
                poll_interval: Duration::from_millis(10),
                concurrency: 4,
                lock_timeout: Duration::from_secs(60),
                retry_base_delay: Duration::from_millis(1),
                retry_max_delay: Duration::from_millis(10),
                video_optimization: VideoOptimizationConfig::default(),
                media_processing: crate::media_processing::MediaProcessingConfig::default(),
            },
        );

        assert!(runner.run_once().await.expect("run once"));

        let dead_job = repositories
            .jobs
            .get(&job.id)
            .await
            .expect("get job")
            .expect("job exists");
        assert_eq!(dead_job.status, "dead");
        let next_sweep = repositories
            .jobs
            .list_due(now_utc() + due_after, 10)
            .await
            .expect("due jobs")
            .into_iter()
            .find(|job| job.kind == kind)
            .expect("next cleanup sweep");
        assert_eq!(next_sweep.status, "pending");
        assert_eq!(next_sweep.target_type, None);
        assert_eq!(next_sweep.target_id, None);
    }

    async fn assert_stale_dead_cleanup_rearms(kind: &'static str, due_after: chrono::Duration) {
        let (temp_dir, repositories) = sqlite_repositories().await;
        let storage = Arc::new(LocalStorage::new(temp_dir.path().join("storage")));
        storage.probe().await.expect("probe");
        let mut job = NewJob::new(kind, now_utc());
        job.attempts = 1;
        job.max_attempts = 1;
        let job = repositories.jobs.create(&job).await.expect("job");
        let runner = JobRunner::new(
            repositories.clone(),
            storage,
            JobRunnerConfig {
                runner_id: "test-runner".to_string(),
                poll_interval: Duration::from_millis(10),
                concurrency: 4,
                lock_timeout: Duration::from_secs(60),
                retry_base_delay: Duration::from_millis(1),
                retry_max_delay: Duration::from_millis(10),
                video_optimization: VideoOptimizationConfig::default(),
                media_processing: crate::media_processing::MediaProcessingConfig::default(),
            },
        );

        assert!(runner.run_once().await.expect("run once"));

        let dead_job = repositories
            .jobs
            .get(&job.id)
            .await
            .expect("get job")
            .expect("job exists");
        assert_eq!(dead_job.status, "dead");
        assert_eq!(dead_job.attempts, 2);
        let next_sweep = repositories
            .jobs
            .list_due(now_utc() + due_after, 10)
            .await
            .expect("due jobs")
            .into_iter()
            .find(|job| job.kind == kind)
            .expect("next cleanup sweep");
        assert_eq!(next_sweep.status, "pending");
        assert_eq!(next_sweep.target_type, None);
        assert_eq!(next_sweep.target_id, None);
    }

    #[tokio::test]
    async fn purge_waits_for_failed_abort_and_deletes_a_racing_completion() {
        let (dir, repos) = sqlite_repositories().await;
        let root = dir.path().join("storage");
        let storage = Arc::new(LocalStorage::new(&root));
        storage.probe().await.unwrap();
        let admin = repos
            .users
            .create(&NewUser::new("admin", "hash", "admin"))
            .await
            .unwrap();
        let user = repos
            .users
            .create(&NewUser::new("user", "hash", "user"))
            .await
            .unwrap();
        let key = MediaObjectKeys::generate().unwrap().source;
        let mut clip = NewClip::new(&user.id, "purged", "local");
        clip.storage_key = Some(key.as_str().into());
        let clip = repos.clips.create(&clip).await.unwrap();
        let id = storage.create_multipart_upload(&key).await.unwrap();
        let part = storage
            .upload_part(&id, &key, 1, bytes::Bytes::from_static(b"video"))
            .await
            .unwrap();
        let mut session = NewUploadSession::new(
            &clip.id,
            &user.id,
            5,
            key.as_str(),
            now_utc() + ChronoDuration::hours(1),
        );
        session.storage_upload_id = Some(id.clone());
        repos.upload_sessions.create(&session).await.unwrap();
        let action = clipline_cloud_db::AdminAction {
            actor: &admin,
            target: &user,
            owner_user_id: None,
        };
        assert!(repos
            .purge_user_if_current(action, "192.0.2.1")
            .await
            .unwrap());

        // A regular file in place of the upload directory makes abort fail even as root.
        let path = root.join("tmp/uploads").join(&id);
        let saved = root.join("saved-upload");
        fs::rename(&path, &saved).await.unwrap();
        fs::write(&path, b"blocked").await.unwrap();
        let runner = JobRunner::new(repos.clone(), storage.clone(), JobRunnerConfig::default());
        let now = now_utc();
        assert!(!runner.cleanup_purged_storage(now).await.unwrap());
        assert!(repos
            .jobs
            .due_purge_cleanup(now, 10)
            .await
            .unwrap()
            .is_empty());

        fs::remove_file(&path).await.unwrap();
        fs::rename(saved, path).await.unwrap();
        storage
            .complete_multipart_upload(&id, &key, &[part.into()])
            .await
            .unwrap();
        assert!(storage.object_exists(&key).await.unwrap());
        let later = now + ChronoDuration::hours(1);
        assert!(runner.cleanup_purged_storage(later).await.unwrap());
        assert!(!runner.cleanup_purged_storage(later).await.unwrap());
        assert!(!storage.object_exists(&key).await.unwrap());
        assert!(repos
            .jobs
            .due_purge_cleanup(later, 10)
            .await
            .unwrap()
            .is_empty());
    }

    #[tokio::test]
    async fn purge_cleanup_survives_restart_and_retries_only_failed_objects() {
        let (dir, repos) = sqlite_repositories().await;
        let root = dir.path().join("storage");
        let storage = Arc::new(LocalStorage::new(&root));
        storage.probe().await.unwrap();
        let admin = repos
            .users
            .create(&NewUser::new("admin", "hash", "admin"))
            .await
            .unwrap();
        let avatar = ObjectKey::parse("objects/avatars/test.png").unwrap();
        let mut user = NewUser::new("user", "hash", "user");
        user.avatar_key = Some(avatar.as_str().into());
        let user = repos.users.create(&user).await.unwrap();
        let keys = MediaObjectKeys::generate().unwrap();
        let mut clip = NewClip::new(&user.id, "purged", "local");
        clip.storage_key = Some(keys.source.as_str().into());
        clip.poster_key = Some(keys.poster.as_str().into());
        clip.thumbnail_key = Some(keys.thumbnail.as_str().into());
        let clip = repos.clips.create(&clip).await.unwrap();
        for key in [&keys.source, &keys.poster, &keys.thumbnail, &avatar] {
            storage
                .put_object(
                    key,
                    bytes::Bytes::from_static(b"bytes"),
                    PutObjectMetadata::new("application/octet-stream"),
                )
                .await
                .unwrap();
        }
        let id = storage.create_multipart_upload(&keys.source).await.unwrap();
        let mut session = NewUploadSession::new(
            &clip.id,
            &user.id,
            10,
            keys.source.as_str(),
            now_utc() + ChronoDuration::hours(1),
        );
        session.storage_upload_id = Some(id);
        repos.upload_sessions.create(&session).await.unwrap();
        enqueue_cleanup_clip_sweep(&repos, now_utc() + ChronoDuration::minutes(30))
            .await
            .unwrap();
        let action = clipline_cloud_db::AdminAction {
            actor: &admin,
            target: &user,
            owner_user_id: None,
        };
        assert!(repos
            .purge_user_if_current(action, "192.0.2.1")
            .await
            .unwrap());
        drop(repos);

        // Reopen from disk with no handler state. Simulate one delete before a crash
        // and a temporary filesystem failure on the avatar, even when running as root.
        storage.delete_object(&keys.poster).await.unwrap();
        let path = root.join(avatar.as_str());
        let saved = root.join("saved-avatar");
        fs::rename(&path, &saved).await.unwrap();
        fs::create_dir(&path).await.unwrap();
        let url = format!("sqlite://{}", dir.path().join("test.db").display());
        let repos = Repositories::new(Database::connect_and_migrate(&url).await.unwrap());
        let runner = JobRunner::new(repos.clone(), storage.clone(), JobRunnerConfig::default());
        assert!(runner.run_once().await.unwrap());
        assert!(storage
            .list_multipart_uploads(MEDIA_OBJECT_PREFIX)
            .await
            .unwrap()
            .is_empty());
        // The abort has committed; only now may the source deletion run.
        assert!(storage.object_exists(&keys.source).await.unwrap());
        assert!(!runner.cleanup_purged_storage(now_utc()).await.unwrap());
        for key in [&keys.source, &keys.poster, &keys.thumbnail] {
            assert!(!storage.object_exists(key).await.unwrap());
        }
        let later = now_utc() + ChronoDuration::hours(1);
        let pending = repos.jobs.due_purge_cleanup(later, 10).await.unwrap();
        assert_eq!(pending.len(), 1);
        assert_eq!(pending[0].storage_key, avatar.as_str());
        assert!(repos
            .jobs
            .due_purge_cleanup(now_utc(), 10)
            .await
            .unwrap()
            .is_empty());
        fs::remove_dir(&path).await.unwrap();
        fs::rename(saved, path).await.unwrap();
        runner.cleanup_purged_storage(later).await.unwrap();
        assert!(!storage.object_exists(&avatar).await.unwrap());
        assert!(repos
            .jobs
            .due_purge_cleanup(later, 10)
            .await
            .unwrap()
            .is_empty());
    }

    #[tokio::test]
    async fn cleanup_clip_removes_deleted_rows_and_orphan_uploads() {
        let (temp_dir, repositories) = sqlite_repositories().await;
        let storage = Arc::new(LocalStorage::new(temp_dir.path().join("storage")));
        storage.probe().await.expect("probe");
        let user = repositories
            .users
            .create(&NewUser::new("admin", "hash", "admin"))
            .await
            .expect("user");

        let deleted_keys = MediaObjectKeys::generate().expect("deleted keys");
        for key in [
            &deleted_keys.source,
            &deleted_keys.poster,
            &deleted_keys.thumbnail,
        ] {
            storage
                .put_object(
                    key,
                    bytes::Bytes::from_static(b"deleted"),
                    PutObjectMetadata::new("application/octet-stream"),
                )
                .await
                .expect("put deleted object");
        }
        let mut deleted_clip = NewClip::new(&user.id, "deleted clip", "local");
        deleted_clip.status = "deleted".to_string();
        deleted_clip.deleted_at = Some(now_utc());
        deleted_clip.storage_key = Some(deleted_keys.source.as_str().to_string());
        deleted_clip.poster_key = Some(deleted_keys.poster.as_str().to_string());
        deleted_clip.thumbnail_key = Some(deleted_keys.thumbnail.as_str().to_string());
        let deleted_clip = repositories
            .clips
            .create(&deleted_clip)
            .await
            .expect("deleted clip");
        let deleted_session = repositories
            .upload_sessions
            .create(&NewUploadSession::new(
                &deleted_clip.id,
                &user.id,
                1024,
                deleted_keys.source.as_str(),
                now_utc() + chrono::Duration::hours(1),
            ))
            .await
            .expect("deleted upload session");

        let missing_keys = MediaObjectKeys::generate().expect("missing keys");
        let mut missing_clip = NewClip::new(&user.id, "missing source", "local");
        missing_clip.status = "ready".to_string();
        missing_clip.storage_key = Some(missing_keys.source.as_str().to_string());
        let missing_clip = repositories
            .clips
            .create(&missing_clip)
            .await
            .expect("missing clip");
        let mut missing_session = NewUploadSession::new(
            &missing_clip.id,
            &user.id,
            1024,
            missing_keys.source.as_str(),
            now_utc() + chrono::Duration::hours(1),
        );
        missing_session.status = "completed".to_string();
        let missing_session = repositories
            .upload_sessions
            .create(&missing_session)
            .await
            .expect("missing upload session");

        let recovered_bytes = bytes::Bytes::from_static(b"reappeared source");
        let recovered_keys = MediaObjectKeys::generate().expect("recovered keys");
        storage
            .put_object(
                &recovered_keys.source,
                recovered_bytes.clone(),
                PutObjectMetadata::new("video/mp4"),
            )
            .await
            .expect("put recovered object");
        let mut recovered_clip = NewClip::new(&user.id, "reappeared source", "local");
        recovered_clip.status = "failed".to_string();
        recovered_clip.file_size_bytes = Some(recovered_bytes.len() as i64);
        recovered_clip.storage_key = Some(recovered_keys.source.as_str().to_string());
        let recovered_clip = repositories
            .clips
            .create(&recovered_clip)
            .await
            .expect("recovered clip");
        let mut recovered_session = NewUploadSession::new(
            &recovered_clip.id,
            &user.id,
            recovered_bytes.len() as i64,
            recovered_keys.source.as_str(),
            now_utc() + chrono::Duration::hours(1),
        );
        recovered_session.status = "failed".to_string();
        recovered_session.received_size_bytes = recovered_bytes.len() as i64;
        recovered_session.completed_at = Some(now_utc() - chrono::Duration::minutes(5));
        recovered_session.failed_at = Some(now_utc());
        recovered_session.failure_reason = Some(MISSING_SOURCE_FAILURE_REASON.to_string());
        let recovered_session = repositories
            .upload_sessions
            .create(&recovered_session)
            .await
            .expect("recovered upload session");

        let orphan_keys = MediaObjectKeys::generate().expect("orphan keys");
        let orphan_upload_id = storage
            .create_multipart_upload(&orphan_keys.source)
            .await
            .expect("create orphan multipart");
        let old_created_at = (now_utc() - chrono::Duration::hours(2)).to_rfc3339();
        let upload_metadata = format!(
            r#"{{"key":"{}","created_at":"{}"}}"#,
            orphan_keys.source.as_str(),
            old_created_at
        );
        fs::write(
            temp_dir
                .path()
                .join("storage/tmp/uploads")
                .join(&orphan_upload_id)
                .join("upload.json"),
            upload_metadata,
        )
        .await
        .expect("age orphan upload");

        let retained_failed_key = MediaObjectKeys::generate().unwrap().source;
        storage
            .put_object(
                &retained_failed_key,
                bytes::Bytes::from_static(b"rejected"),
                PutObjectMetadata::new("video/mp4"),
            )
            .await
            .unwrap();
        let mut failed_clip = NewClip::new(&user.id, "rejected upload awaiting cleanup", "local");
        failed_clip.status = "failed".to_string();
        failed_clip.file_size_bytes = Some(8);
        failed_clip.storage_key = Some(retained_failed_key.as_str().to_string());
        let failed_clip = repositories.clips.create(&failed_clip).await.unwrap();
        let retained_failed_path = temp_dir
            .path()
            .join("storage")
            .join(retained_failed_key.as_str());
        let abandoned_tmp_path = retained_failed_path.with_extension("mp4.abandoned.tmp");
        fs::write(&abandoned_tmp_path, b"partial assembly")
            .await
            .unwrap();
        for path in [&retained_failed_path, &abandoned_tmp_path] {
            std::fs::OpenOptions::new()
                .write(true)
                .open(path)
                .unwrap()
                .set_modified(std::time::SystemTime::now() - Duration::from_secs(2 * 60 * 60))
                .unwrap();
        }

        let job = enqueue_cleanup_clip_sweep(&repositories, now_utc())
            .await
            .expect("enqueue cleanup");
        let runner = JobRunner::new(
            repositories.clone(),
            storage.clone(),
            JobRunnerConfig {
                runner_id: "test-runner".to_string(),
                poll_interval: Duration::from_millis(10),
                concurrency: 4,
                lock_timeout: Duration::from_secs(60),
                retry_base_delay: Duration::from_millis(1),
                retry_max_delay: Duration::from_millis(10),
                video_optimization: VideoOptimizationConfig::default(),
                media_processing: crate::media_processing::MediaProcessingConfig::default(),
            },
        );
        assert!(runner.run_once().await.expect("run once"));

        assert!(!storage.object_exists(&retained_failed_key).await.unwrap());
        assert!(!abandoned_tmp_path.exists());
        assert_eq!(
            repositories
                .clips
                .get(&failed_clip.id)
                .await
                .unwrap()
                .unwrap()
                .file_size_bytes,
            Some(8)
        );
        assert_eq!(
            repositories
                .clips
                .active_storage_bytes_for_owner(&user.id)
                .await
                .unwrap(),
            recovered_bytes.len() as i64
        );

        assert!(repositories
            .clips
            .get(&deleted_clip.id)
            .await
            .expect("get deleted clip")
            .is_none());
        assert!(repositories
            .upload_sessions
            .get(&deleted_session.id)
            .await
            .expect("get deleted session")
            .is_none());
        for key in [
            &deleted_keys.source,
            &deleted_keys.poster,
            &deleted_keys.thumbnail,
        ] {
            assert!(!storage.object_exists(key).await.expect("object gone"));
        }

        let missing_clip = repositories
            .clips
            .get(&missing_clip.id)
            .await
            .expect("get missing clip")
            .expect("missing clip still exists");
        assert_eq!(missing_clip.status, "failed");
        let missing_session = repositories
            .upload_sessions
            .get(&missing_session.id)
            .await
            .expect("get missing upload session")
            .expect("missing upload session");
        assert_eq!(missing_session.status, "failed");
        assert_eq!(
            missing_session.failure_reason.as_deref(),
            Some(MISSING_SOURCE_FAILURE_REASON)
        );

        let recovered_clip = repositories
            .clips
            .get(&recovered_clip.id)
            .await
            .expect("get recovered clip")
            .expect("recovered clip still exists");
        assert_eq!(recovered_clip.status, "ready");
        let recovered_session = repositories
            .upload_sessions
            .get(&recovered_session.id)
            .await
            .expect("get recovered upload session")
            .expect("recovered upload session");
        assert_eq!(recovered_session.status, "completed");
        assert_eq!(recovered_session.failure_reason, None);
        assert_eq!(recovered_session.failed_at, None);

        let uploads = storage
            .list_multipart_uploads(MEDIA_OBJECT_PREFIX)
            .await
            .expect("uploads");
        assert!(!uploads
            .iter()
            .any(|upload| upload.upload_id == orphan_upload_id));

        let job = repositories
            .jobs
            .get(&job.id)
            .await
            .expect("get job")
            .expect("job exists");
        assert_eq!(job.status, "succeeded");
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn failed_quota_cleanup_keeps_billable_bytes_and_continues_after_abort_errors() {
        use std::os::unix::fs::PermissionsExt;
        if unsafe { libc::geteuid() } == 0 {
            return;
        }
        let (temp_dir, repositories) = sqlite_repositories().await;
        let root = temp_dir.path().join("storage");
        let storage = Arc::new(LocalStorage::new(&root));
        storage.probe().await.unwrap();
        let user = repositories
            .users
            .create(&NewUser::new("uploader", "hash", "user"))
            .await
            .unwrap();
        let mut clips = Vec::new();
        for (title, size) in [
            ("abort fails", 8),
            ("already clean", 8),
            ("object still present", 5),
        ] {
            let key = MediaObjectKeys::generate().unwrap().source;
            let mut clip = NewClip::new(&user.id, title, "local");
            clip.status = "failed".into();
            clip.file_size_bytes = Some(size);
            clip.storage_key = Some(key.as_str().into());
            clips.push(repositories.clips.create(&clip).await.unwrap());
        }
        let key = ObjectKey::parse(clips[0].storage_key.as_ref().unwrap()).unwrap();
        let upload_id = storage.create_multipart_upload(&key).await.unwrap();
        storage
            .upload_part(&upload_id, &key, 1, bytes::Bytes::from_static(b"billable"))
            .await
            .unwrap();
        let mut session = NewUploadSession::new(
            &clips[0].id,
            &user.id,
            8,
            key.as_str(),
            now_utc() + chrono::Duration::hours(1),
        );
        session.status = "failed".into();
        session.storage_upload_id = Some(upload_id.clone());
        repositories.upload_sessions.create(&session).await.unwrap();
        let upload_dir = root.join("tmp/uploads").join(upload_id);
        fs::set_permissions(&upload_dir, std::fs::Permissions::from_mode(0o500))
            .await
            .unwrap();
        let present = ObjectKey::parse(clips[2].storage_key.as_ref().unwrap()).unwrap();
        storage
            .put_object(
                &present,
                bytes::Bytes::from_static(b"bytes"),
                PutObjectMetadata::new("video/mp4"),
            )
            .await
            .unwrap();
        let runner = JobRunner::new(
            repositories.clone(),
            storage.clone(),
            JobRunnerConfig::default(),
        );
        runner
            .release_cleaned_failed_upload_reservations()
            .await
            .unwrap();
        assert_eq!(
            repositories
                .clips
                .active_storage_bytes_for_owner(&user.id)
                .await
                .unwrap(),
            13
        );
        fs::set_permissions(&upload_dir, std::fs::Permissions::from_mode(0o700))
            .await
            .unwrap();
        runner
            .release_cleaned_failed_upload_reservations()
            .await
            .unwrap();
        assert_eq!(
            repositories
                .clips
                .active_storage_bytes_for_owner(&user.id)
                .await
                .unwrap(),
            5
        );
        storage.delete_object(&present).await.unwrap();
        runner
            .release_cleaned_failed_upload_reservations()
            .await
            .unwrap();
        assert_eq!(
            repositories
                .clips
                .active_storage_bytes_for_owner(&user.id)
                .await
                .unwrap(),
            0
        );
        for clip in clips {
            let failed = repositories.clips.get(&clip.id).await.unwrap().unwrap();
            assert_eq!(failed.file_size_bytes, clip.file_size_bytes);
            assert_eq!(failed.status, "failed");
        }
    }

    #[tokio::test]
    async fn listed_source_is_not_missing_when_head_lookup_would_miss() {
        let temp_dir = tempfile::tempdir().expect("temp dir");
        let storage: SharedStorageBackend =
            Arc::new(LocalStorage::new(temp_dir.path().join("storage")));
        let key = MediaObjectKeys::generate().expect("keys").source;
        let object_sizes = HashMap::from([(key.as_str().to_string(), 42)]);

        assert!(!storage.object_exists(&key).await.expect("head is missing"));
        assert!(!source_is_confirmed_missing(&storage, &key, &object_sizes)
            .await
            .expect("inventory confirms object"));
    }

    #[test]
    fn meaningful_savings_requires_configured_threshold() {
        assert!(is_meaningfully_smaller(95, 100, 5));
        assert!(is_meaningfully_smaller(50, 100, 50));
        assert!(is_meaningfully_smaller(99, 100, 0));
        assert!(!is_meaningfully_smaller(96, 100, 5));
        assert!(!is_meaningfully_smaller(100, 100, 0));
        assert!(!is_meaningfully_smaller(101, 100, 0));
        assert!(!is_meaningfully_smaller(1, 0, 5));
    }

    #[tokio::test]
    async fn run_until_shutdown_exits_when_requested() {
        let (temp_dir, repositories) = sqlite_repositories().await;
        let storage = Arc::new(LocalStorage::new(temp_dir.path().join("storage")));
        let (sender, receiver) = watch::channel(false);
        let runner = JobRunner::new(
            repositories,
            storage,
            JobRunnerConfig {
                runner_id: "test-runner".to_string(),
                poll_interval: Duration::from_millis(1),
                concurrency: 4,
                lock_timeout: Duration::from_secs(60),
                retry_base_delay: Duration::from_millis(1),
                retry_max_delay: Duration::from_millis(10),
                video_optimization: VideoOptimizationConfig::default(),
                media_processing: crate::media_processing::MediaProcessingConfig::default(),
            },
        );
        let handle = tokio::spawn(runner.run_until_shutdown(receiver));
        sender.send(true).expect("send shutdown");
        handle.await.expect("runner task");
    }
}
