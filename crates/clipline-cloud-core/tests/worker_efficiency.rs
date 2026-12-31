use std::{
    path::Path,
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc,
    },
    time::Duration,
};

use async_trait::async_trait;
use bytes::Bytes;
use clipline_cloud_core::jobs::{
    enqueue_probe_metadata, enqueue_validate_object, JobRunner, JobRunnerConfig,
    VideoOptimizationConfig,
};
use clipline_cloud_db::{Database, NewClip, NewUser, Repositories};
use clipline_cloud_storage::*;
use sha2::{Digest, Sha256};
use tokio::sync::watch;
use url::Url;

/// Counts the object bytes a worker downloads.
struct CountingStorage {
    inner: SharedStorageBackend,
    downloaded: AtomicU64,
}

impl CountingStorage {
    fn count(&self, bytes: u64) {
        self.downloaded.fetch_add(bytes, Ordering::Relaxed);
    }
}

#[allow(clippy::double_must_use)]
#[async_trait]
impl StorageBackend for CountingStorage {
    async fn get_object(
        &self,
        key: &ObjectKey,
        range: Option<ByteRange>,
    ) -> StorageResult<StoredObject> {
        let object = self.inner.get_object(key, range).await?;
        self.count(object.bytes.len() as u64);
        Ok(object)
    }
    async fn get_object_stream(
        &self,
        key: &ObjectKey,
        range: Option<ByteRange>,
    ) -> StorageResult<StoredObjectStream> {
        let object = self.inner.get_object_stream(key, range).await?;
        self.count(object.content_length);
        Ok(object)
    }
    async fn get_object_stream_with_metadata(
        &self,
        key: &ObjectKey,
        range: Option<ByteRange>,
        metadata: ObjectMetadata,
    ) -> StorageResult<StoredObjectStream> {
        let object = self
            .inner
            .get_object_stream_with_metadata(key, range, metadata)
            .await?;
        self.count(object.content_length);
        Ok(object)
    }

    async fn probe(&self) -> StorageResult<()> {
        self.inner.probe().await
    }
    async fn put_object(
        &self,
        key: &ObjectKey,
        bytes: Bytes,
        metadata: PutObjectMetadata,
    ) -> StorageResult<ObjectMetadata> {
        self.inner.put_object(key, bytes, metadata).await
    }
    async fn put_file(
        &self,
        key: &ObjectKey,
        path: &Path,
        metadata: PutObjectMetadata,
    ) -> StorageResult<ObjectMetadata> {
        self.inner.put_file(key, path, metadata).await
    }
    async fn copy_object(
        &self,
        source_key: &ObjectKey,
        target_key: &ObjectKey,
        metadata: PutObjectMetadata,
    ) -> StorageResult<ObjectMetadata> {
        self.inner
            .copy_object(source_key, target_key, metadata)
            .await
    }
    async fn head_object(&self, key: &ObjectKey) -> StorageResult<ObjectMetadata> {
        self.inner.head_object(key).await
    }
    async fn delete_object(&self, key: &ObjectKey) -> StorageResult<()> {
        self.inner.delete_object(key).await
    }
    async fn object_exists(&self, key: &ObjectKey) -> StorageResult<bool> {
        self.inner.object_exists(key).await
    }
    async fn list_objects(&self, prefix: &str) -> StorageResult<Vec<ObjectSummary>> {
        self.inner.list_objects(prefix).await
    }
    async fn create_multipart_upload(&self, key: &ObjectKey) -> StorageResult<String> {
        self.inner.create_multipart_upload(key).await
    }
    async fn list_multipart_uploads(
        &self,
        prefix: &str,
    ) -> StorageResult<Vec<MultipartUploadSummary>> {
        self.inner.list_multipart_uploads(prefix).await
    }
    async fn upload_part(
        &self,
        upload_id: &str,
        key: &ObjectKey,
        part_number: u16,
        bytes: Bytes,
    ) -> StorageResult<PartResult> {
        self.inner
            .upload_part(upload_id, key, part_number, bytes)
            .await
    }
    async fn create_upload_part_url(
        &self,
        upload_id: &str,
        key: &ObjectKey,
        part_number: u16,
        size_bytes: u64,
        ttl: Duration,
    ) -> StorageResult<Option<PresignedUploadPartUrl>> {
        self.inner
            .create_upload_part_url(upload_id, key, part_number, size_bytes, ttl)
            .await
    }
    async fn complete_multipart_upload(
        &self,
        upload_id: &str,
        key: &ObjectKey,
        parts: &[CompletedUploadPart],
    ) -> StorageResult<ObjectMetadata> {
        self.inner
            .complete_multipart_upload(upload_id, key, parts)
            .await
    }
    async fn abort_multipart_upload(&self, upload_id: &str, key: &ObjectKey) -> StorageResult<()> {
        self.inner.abort_multipart_upload(upload_id, key).await
    }
    async fn create_read_url(&self, key: &ObjectKey, ttl: Duration) -> StorageResult<Option<Url>> {
        self.inner.create_read_url(key, ttl).await
    }
}

async fn repositories(directory: &Path) -> Repositories {
    let url = format!("sqlite://{}", directory.join("test.db").display());
    let database = Database::connect(&url).await.unwrap();
    database.run_migrations().await.unwrap();
    Repositories::new(database)
}

/// Processes one uploaded S3 clip to completion and returns
/// (source bytes, downloaded bytes, optimization outcome changed the source).
async fn process_s3_clip(
    backend: SharedStorageBackend,
    optimize: bool,
    crf: &str,
) -> (u64, u64, bool) {
    let directory = tempfile::tempdir().unwrap();
    let repositories = repositories(directory.path()).await;
    let source = directory.path().join("source.mp4");
    let status = tokio::process::Command::new("ffmpeg")
        .args(["-v", "error", "-f", "lavfi", "-i"])
        .arg("testsrc2=size=320x180:rate=15")
        .args(["-t", "1", "-c:v", "libx264", "-threads", "1"])
        .args([
            "-crf",
            crf,
            "-pix_fmt",
            "yuv420p",
            "-movflags",
            "+faststart",
        ])
        .arg(&source)
        .status()
        .await
        .unwrap();
    assert!(status.success());
    let bytes = tokio::fs::read(&source).await.unwrap();

    let storage = Arc::new(CountingStorage {
        inner: backend,
        downloaded: AtomicU64::new(0),
    });
    let keys = MediaObjectKeys::generate().unwrap();
    storage
        .put_file(&keys.source, &source, PutObjectMetadata::new("video/mp4"))
        .await
        .unwrap();
    let user = repositories
        .users
        .create(&NewUser::new("uploader", "hash", "user"))
        .await
        .unwrap();
    let mut clip = NewClip::new(&user.id, "clip", "s3");
    clip.status = "processing".into();
    clip.duration_ms = Some(1);
    clip.width = Some(1);
    clip.file_size_bytes = Some(bytes.len() as i64);
    clip.checksum_sha256 = Some(format!("{:x}", Sha256::digest(&bytes)));
    clip.storage_key = Some(keys.source.as_str().into());
    let clip = repositories.clips.create(&clip).await.unwrap();
    enqueue_validate_object(&repositories, &clip.id)
        .await
        .unwrap();

    let runner = JobRunner::new(
        repositories.clone(),
        storage.clone(),
        JobRunnerConfig {
            video_optimization: VideoOptimizationConfig {
                enabled: optimize,
                ..Default::default()
            },
            ..Default::default()
        },
    );
    assert!(runner.run_once().await.unwrap());
    let validated = repositories.clips.get(&clip.id).await.unwrap().unwrap();
    assert_eq!(validated.status, "ready");
    assert_eq!(validated.width, Some(320));
    assert_eq!(validated.duration_ms, Some(1_000));
    while runner.run_once().await.unwrap() {}

    let processed = repositories.clips.get(&clip.id).await.unwrap().unwrap();
    assert_eq!(processed.status, "ready");
    assert_eq!(processed.width, Some(320));
    let stored = storage.inner.get_object(&keys.source, None).await.unwrap();
    assert_eq!(
        processed.checksum_sha256.as_deref(),
        Some(format!("{:x}", Sha256::digest(&stored.bytes)).as_str())
    );
    for key in [processed.thumbnail_key, processed.poster_key] {
        let key = ObjectKey::parse(key.unwrap()).unwrap();
        let image = storage.inner.get_object(&key, None).await.unwrap();
        assert!(image.bytes.starts_with(b"\xff\xd8\xff"));
    }
    (
        bytes.len() as u64,
        storage.downloaded.load(Ordering::Relaxed),
        stored.bytes != bytes,
    )
}

async fn assert_downloaded_once_without_optimization(backend: SharedStorageBackend) {
    let (source, downloaded, _) = process_s3_clip(backend, false, "23").await;
    assert_eq!(downloaded, source);
}

async fn assert_downloaded_once_when_reencoded(backend: SharedStorageBackend) {
    let (source, downloaded, replaced) = process_s3_clip(backend, true, "1").await;
    assert!(replaced);
    // Activation also reads one byte to check that the candidate is readable.
    assert_eq!(downloaded, source + 1);
}

async fn assert_downloaded_once_when_skipped(backend: SharedStorageBackend) {
    let (source, downloaded, replaced) = process_s3_clip(backend, true, "45").await;
    assert!(!replaced);
    assert_eq!(downloaded, source);
}

#[tokio::test]
async fn s3_clip_is_downloaded_once_without_optimization() {
    let directory = tempfile::tempdir().unwrap();
    assert_downloaded_once_without_optimization(Arc::new(LocalStorage::new(directory.path())))
        .await;
}

#[tokio::test]
async fn s3_clip_is_downloaded_once_when_reencoded() {
    let directory = tempfile::tempdir().unwrap();
    assert_downloaded_once_when_reencoded(Arc::new(LocalStorage::new(directory.path()))).await;
}

#[tokio::test]
async fn s3_clip_is_downloaded_once_when_optimization_is_skipped() {
    let directory = tempfile::tempdir().unwrap();
    assert_downloaded_once_when_skipped(Arc::new(LocalStorage::new(directory.path()))).await;
}

#[tokio::test]
#[ignore = "requires ffmpeg and CLIPLINE_TEST_S3_* env vars pointing at MinIO"]
async fn clips_are_downloaded_once_from_minio() {
    let variable = |name: &str| {
        let name = format!("CLIPLINE_TEST_S3_{name}");
        std::env::var(&name).expect(&name)
    };
    let storage: SharedStorageBackend = Arc::new(
        S3Storage::new(S3StorageConfig {
            endpoint: variable("ENDPOINT"),
            bucket: variable("BUCKET"),
            region: "us-east-1".to_string(),
            access_key_id: variable("ACCESS_KEY_ID"),
            secret_access_key: variable("SECRET_ACCESS_KEY"),
            force_path_style: true,
            prefix: Some("worker-efficiency".to_string()),
        })
        .await
        .unwrap(),
    );
    assert_downloaded_once_without_optimization(storage.clone()).await;
    assert_downloaded_once_when_reencoded(storage.clone()).await;
    assert_downloaded_once_when_skipped(storage).await;
}

#[tokio::test]
async fn queued_jobs_drain_without_waiting_for_the_poll_interval() {
    let directory = tempfile::tempdir().unwrap();
    let repositories = repositories(directory.path()).await;
    let mut jobs = Vec::new();
    for owner in 0..3 {
        let user = repositories
            .users
            .create(&NewUser::new(format!("user-{owner}"), "hash", "user"))
            .await
            .unwrap();
        for _ in 0..3 {
            let mut clip = NewClip::new(&user.id, "deleted clip", "local");
            clip.status = "deleted".into();
            let clip = repositories.clips.create(&clip).await.unwrap();
            jobs.push(
                enqueue_probe_metadata(&repositories, &clip.id)
                    .await
                    .unwrap()
                    .id,
            );
        }
    }
    let (stop, stopped) = watch::channel(false);
    let runner = JobRunner::new(
        repositories.clone(),
        Arc::new(LocalStorage::new(directory.path().join("storage"))),
        JobRunnerConfig {
            concurrency: 2,
            poll_interval: Duration::from_secs(3600),
            ..Default::default()
        },
    );
    let handle = tokio::spawn(runner.run_until_shutdown(stopped));
    tokio::time::timeout(Duration::from_secs(20), async {
        for id in jobs {
            while repositories.jobs.get(&id).await.unwrap().unwrap().status != "succeeded" {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        }
    })
    .await
    .expect("queue drained");
    stop.send(true).unwrap();
    tokio::time::timeout(Duration::from_secs(5), handle)
        .await
        .expect("idle runner stops promptly")
        .unwrap();
}
