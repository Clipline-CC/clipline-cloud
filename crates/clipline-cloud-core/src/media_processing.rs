use std::{
    collections::VecDeque,
    ffi::{CString, OsString},
    path::{Path, PathBuf},
    process::{Output, Stdio},
    sync::Arc,
    time::Duration,
};

use bytes::Bytes;
use clipline_cloud_storage::{
    MediaObjectKeys, ObjectKey, ObjectMetadata, PutObjectMetadata, SharedStorageBackend,
};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use thiserror::Error;
use tokio::{
    fs,
    io::{AsyncRead, AsyncReadExt, AsyncWriteExt},
    process::Command,
    time,
};

/// Worker startup must verify that its host can enforce the media sandbox.
pub fn check_sandbox_support() -> std::io::Result<()> {
    #[cfg(target_os = "linux")]
    crate::filesystem_sandbox::check_support()?;
    Ok(())
}

const DEFAULT_TIMEOUT: Duration = Duration::from_secs(30);
const MAX_DURATION_MS: i64 = 24 * 60 * 60 * 1000;
const MAX_DIMENSION: i64 = 16_384;
const MAX_FPS: f64 = 1_000.0;
const DEFAULT_MEMORY_LIMIT_BYTES: u64 = 512 * 1024 * 1024;
const DEFAULT_PROCESS_LIMIT: u64 = 32;
/// The sandbox's fixed RLIMIT_STACK. glibc sizes each thread stack from it and
/// the stacks count against RLIMIT_AS, so inheriting the host's value would make
/// the address-space budget depend on the host. 8 MiB is the usual Linux default.
#[cfg(unix)]
const SANDBOX_STACK_LIMIT_BYTES: u64 = 8 * 1024 * 1024;
const MAX_MEDIA_STDOUT_BYTES: usize = 4 * 1024 * 1024;
const MAX_MEDIA_STDERR_BYTES: usize = 64 * 1024;

#[derive(Debug, Clone)]
pub struct MediaProcessingConfig {
    pub ffmpeg_bin: String,
    pub ffprobe_bin: String,
    pub timeout: Duration,
    pub optimization_timeout: Duration,
    pub optimization_memory_limit_bytes: u64,
    pub sandbox_uid: u32,
    pub sandbox_gid: u32,
    pub memory_limit_bytes: u64,
    pub process_limit: u64,
}

impl Default for MediaProcessingConfig {
    fn default() -> Self {
        Self {
            ffmpeg_bin: "ffmpeg".to_string(),
            ffprobe_bin: "ffprobe".to_string(),
            timeout: DEFAULT_TIMEOUT,
            optimization_timeout: Duration::from_secs(30 * 60),
            optimization_memory_limit_bytes: 2 * 1024 * 1024 * 1024,
            sandbox_uid: 65_534,
            sandbox_gid: 65_534,
            memory_limit_bytes: DEFAULT_MEMORY_LIMIT_BYTES,
            process_limit: DEFAULT_PROCESS_LIMIT,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ValidatedMediaMetadata {
    pub duration_ms: Option<i64>,
    pub width: Option<i64>,
    pub height: Option<i64>,
    pub fps: Option<f64>,
    pub video_codec: Option<String>,
    pub audio_codec: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoOptimizationSettings {
    pub crf: u8,
    pub preset: String,
    pub max_width: Option<u32>,
}

impl Default for VideoOptimizationSettings {
    fn default() -> Self {
        Self {
            crf: 26,
            preset: "veryfast".to_string(),
            max_width: None,
        }
    }
}

#[derive(Debug)]
pub struct OptimizedVideoCandidate {
    output_path: PathBuf,
    _scratch: ScratchDir,
    pub size_bytes: u64,
    pub checksum_sha256: String,
    pub metadata: ValidatedMediaMetadata,
}

impl OptimizedVideoCandidate {
    pub fn path(&self) -> &Path {
        &self.output_path
    }
}

#[derive(Debug, Error)]
pub enum MediaProcessingError {
    #[error(transparent)]
    Storage(#[from] clipline_cloud_storage::StorageError),
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error("media processor timed out running {program}")]
    Timeout { program: String },
    #[error("media processor failed running {program}: {stderr}")]
    ProcessFailed { program: String, stderr: String },
    #[error("{0}")]
    Validation(String),
}

type SourceCache = Arc<tokio::sync::Mutex<VecDeque<Arc<CachedSource>>>>;

#[derive(Debug)]
struct CachedSource {
    key: String,
    version: String,
    checksum_sha256: String,
    directory: ScratchDir,
    mp4_probe: tokio::sync::OnceCell<ValidatedMediaMetadata>,
}

fn source_version(metadata: &ObjectMetadata) -> String {
    format!(
        "{}:{}:{:?}:{:?}",
        metadata.size_bytes,
        metadata.etag.as_deref().unwrap_or(""),
        metadata.last_modified,
        metadata.checksum_sha256
    )
}

#[derive(Debug, Clone)]
pub struct MediaProcessor {
    config: MediaProcessingConfig,
    source_cache: SourceCache,
    // A 1080p x264 encode peaks near 400 MiB; running them one at a time keeps
    // concurrent uploads and backfill from exhausting small containers.
    encode_permits: Arc<tokio::sync::Semaphore>,
}

impl Default for MediaProcessor {
    fn default() -> Self {
        Self::new(MediaProcessingConfig::default())
    }
}

impl MediaProcessor {
    pub fn new(config: MediaProcessingConfig) -> Self {
        Self {
            config,
            source_cache: Default::default(),
            encode_permits: Arc::new(tokio::sync::Semaphore::new(1)),
        }
    }

    async fn materialize_source(
        &self,
        storage: &SharedStorageBackend,
        key: &ObjectKey,
        input: &Path,
    ) -> Result<Arc<CachedSource>, MediaProcessingError> {
        let source = self.staged_source(storage, key).await?;
        fs::hard_link(source.directory.path().join("source.mp4"), input).await?;
        Ok(source)
    }

    /// Hashes the stored source while staging it, so later stages of the same clip
    /// reuse the download.
    pub async fn source_checksum(
        &self,
        storage: &SharedStorageBackend,
        key: &ObjectKey,
    ) -> Result<String, MediaProcessingError> {
        let source = self.staged_source(storage, key).await?;
        Ok(source.checksum_sha256.clone())
    }

    /// Releases the scratch space held for a source no later stage will read.
    pub async fn evict_source(&self, key: &ObjectKey) {
        self.source_cache
            .lock()
            .await
            .retain(|entry| entry.key != key.as_str());
    }

    /// Keeps a candidate that was just activated as `key` staged, so refreshing its
    /// artifacts does not download the bytes this worker uploaded.
    pub async fn adopt_activated_source(
        &self,
        key: &ObjectKey,
        stored: &ObjectMetadata,
        candidate: OptimizedVideoCandidate,
    ) -> Result<(), MediaProcessingError> {
        let staged = candidate._scratch.path().join("source.mp4");
        fs::rename(&candidate.output_path, staged).await?;
        self.cache_source(Arc::new(CachedSource {
            key: key.as_str().into(),
            version: source_version(stored),
            checksum_sha256: candidate.checksum_sha256,
            directory: candidate._scratch,
            mp4_probe: tokio::sync::OnceCell::new_with(Some(candidate.metadata)),
        }))
        .await;
        Ok(())
    }

    async fn cache_source(&self, source: Arc<CachedSource>) {
        let mut cache = self.source_cache.lock().await;
        cache.retain(|entry| entry.key != source.key);
        // Keep at most two immutable source downloads. Each attempt and each
        // derivative gets a hard link, so retries do not recopy multi-GiB media.
        while cache.len() >= 2 {
            cache.pop_front();
        }
        cache.push_back(source);
    }

    async fn staged_source(
        &self,
        storage: &SharedStorageBackend,
        key: &ObjectKey,
    ) -> Result<Arc<CachedSource>, MediaProcessingError> {
        let source = self
            .take_or_stage_source(storage, key, storage.head_object(key).await?)
            .await?;
        self.cache_source(source.clone()).await;
        Ok(source)
    }

    // Check out even cache hits so dropping a pending upload probe releases its scratch lease.
    async fn take_or_stage_source(
        &self,
        storage: &SharedStorageBackend,
        key: &ObjectKey,
        metadata: ObjectMetadata,
    ) -> Result<Arc<CachedSource>, MediaProcessingError> {
        let version = source_version(&metadata);
        {
            let mut cache = self.source_cache.lock().await;
            if let Some(index) = cache.iter().position(|entry| entry.key == key.as_str()) {
                let entry = cache.remove(index).expect("cache index");
                if entry.version == version {
                    return Ok(entry);
                }
            }
        }
        // Network downloads run outside the cache lock so another owner's
        // short clip can progress while a large source is being downloaded.
        let directory = ScratchDir::create().await?;
        let cached = directory.path().join("source.mp4");
        let checksum_sha256 = stage_source_object(storage, key, metadata, &cached).await?;
        Ok(Arc::new(CachedSource {
            key: key.as_str().into(),
            version,
            checksum_sha256,
            directory,
            mp4_probe: Default::default(),
        }))
    }

    pub(crate) async fn probe_upload(
        &self,
        storage: &SharedStorageBackend,
        key: &ObjectKey,
        metadata: ObjectMetadata,
        expected_checksum: Option<&str>,
    ) -> Result<ValidatedMediaMetadata, MediaProcessingError> {
        let source = self.take_or_stage_source(storage, key, metadata).await?;
        if expected_checksum.is_some_and(|expected| expected != source.checksum_sha256) {
            return Err(MediaProcessingError::Validation(
                "uploaded object SHA-256 mismatch".into(),
            ));
        }
        let scratch = ScratchDir::create().await?;
        let input = scratch.path().join("source.mp4");
        fs::hard_link(source.directory.path().join("source.mp4"), &input).await?;
        scratch.prepare_for_sandbox(&self.config).await?;
        let probe = self.probe_staged_mp4(&source, &input).await?;
        self.cache_source(source).await;
        Ok(probe)
    }

    // A probe belongs to these staged bytes, never to a clip ID or storage key alone.
    async fn probe_staged_mp4(
        &self,
        source: &CachedSource,
        input: &Path,
    ) -> Result<ValidatedMediaMetadata, MediaProcessingError> {
        source
            .mp4_probe
            .get_or_try_init(|| self.probe_file(input))
            .await
            .cloned()
    }

    pub async fn probe_metadata(
        &self,
        storage: &SharedStorageBackend,
        source_key: &ObjectKey,
    ) -> Result<ValidatedMediaMetadata, MediaProcessingError> {
        let scratch = ScratchDir::create().await?;
        let input_path = scratch.path().join("source.mp4");
        self.materialize_source(storage, source_key, &input_path)
            .await?;
        scratch.prepare_for_sandbox(&self.config).await?;

        validate_probe_output(self.inspect_file(&input_path).await?)
    }

    /// Artifacts are the last stage to read a source, so its staged copy is released
    /// whatever the outcome; retries stage current bytes again.
    pub async fn refresh_artifacts(
        &self,
        storage: &SharedStorageBackend,
        source_key: &ObjectKey,
        thumbnail_key: &ObjectKey,
        poster_key: &ObjectKey,
        expected_checksum: Option<&str>,
    ) -> Result<ValidatedMediaMetadata, MediaProcessingError> {
        let result = self
            .generate_artifacts(
                storage,
                source_key,
                thumbnail_key,
                poster_key,
                expected_checksum,
            )
            .await;
        self.evict_source(source_key).await;
        result
    }

    async fn generate_artifacts(
        &self,
        storage: &SharedStorageBackend,
        source_key: &ObjectKey,
        thumbnail_key: &ObjectKey,
        poster_key: &ObjectKey,
        expected_checksum: Option<&str>,
    ) -> Result<ValidatedMediaMetadata, MediaProcessingError> {
        let scratch = ScratchDir::create().await?;
        let input_path = scratch.path().join("source.mp4");
        let source = self
            .materialize_source(storage, source_key, &input_path)
            .await?;
        if expected_checksum.is_some_and(|expected| expected != source.checksum_sha256) {
            return Err(MediaProcessingError::Validation(
                "staged source SHA-256 mismatch".to_string(),
            ));
        }
        scratch.prepare_for_sandbox(&self.config).await?;
        let metadata = self.probe_staged_mp4(&source, &input_path).await?;
        let mut args = vec![
            os("-v"), os("error"), os("-nostdin"),
            os("-protocol_whitelist"), os("file,pipe"),
            os("-threads"), os("1"), os("-i"), input_path.as_os_str().to_os_string(),
            os("-filter_complex_threads"), os("1"), os("-filter_complex"),
            os("[0:V:0]split=2[a][b];[a]scale=320:-2:force_original_aspect_ratio=decrease[thumb];[b]scale=1280:-2:force_original_aspect_ratio=decrease[poster]"),
        ];
        for (label, filename) in [("[thumb]", "thumbnail.jpg"), ("[poster]", "poster.jpg")] {
            args.extend([
                os("-map"),
                os(label),
                os("-an"),
                os("-frames:v"),
                os("1"),
                os("-c:v"),
                os("mjpeg"),
                os("-threads:v"),
                os("1"),
                os("-q:v"),
                os("4"),
                scratch.path().join(filename).as_os_str().to_os_string(),
            ]);
        }
        self.run_media_command(&self.config.ffmpeg_bin, args)
            .await?;
        for (filename, key) in [("thumbnail.jpg", thumbnail_key), ("poster.jpg", poster_key)] {
            let path = scratch.path().join(filename);
            if fs::metadata(&path).await?.len() == 0 {
                return Err(MediaProcessingError::Validation(
                    "image generation produced an empty image".to_string(),
                ));
            }
            storage
                .put_file(key, &path, PutObjectMetadata::new("image/jpeg"))
                .await?;
        }
        Ok(metadata)
    }

    pub async fn optimize_video(
        &self,
        storage: &SharedStorageBackend,
        source_key: &ObjectKey,
        settings: &VideoOptimizationSettings,
    ) -> Result<OptimizedVideoCandidate, MediaProcessingError> {
        let scratch = ScratchDir::create().await?;
        let input_path = scratch.path().join("source.mp4");
        let output_path = scratch.path().join("optimized.mp4");
        self.materialize_source(storage, source_key, &input_path)
            .await?;
        scratch.prepare_for_sandbox(&self.config).await?;

        let mut args = vec![
            os("-v"),
            os("error"),
            os("-nostdin"),
            os("-protocol_whitelist"),
            os("file,pipe"),
            os("-threads"),
            os("1"),
            os("-i"),
            input_path.as_os_str().to_os_string(),
            os("-map"),
            os("0:V:0"),
            os("-map"),
            os("0:a?"),
            os("-c:v"),
            os("libx264"),
            os("-preset"),
            os(&settings.preset),
            os("-crf"),
            os(&settings.crf.to_string()),
            os("-pix_fmt"),
            os("yuv420p"),
        ];
        if let Some(max_width) = settings.max_width {
            args.extend([
                os("-vf"),
                os(&format!(
                    "scale=min({max_width}\\,iw):-2:force_original_aspect_ratio=decrease"
                )),
            ]);
        }
        args.extend([
            os("-c:a"),
            os("aac"),
            os("-b:a"),
            os("128k"),
            os("-movflags"),
            os("+faststart"),
            os("-threads"),
            os("1"),
            output_path.as_os_str().to_os_string(),
        ]);

        let mut encoding_config = self.config.clone();
        encoding_config.timeout = self.config.optimization_timeout;
        encoding_config.memory_limit_bytes = self.config.optimization_memory_limit_bytes;
        let _permit = self
            .encode_permits
            .acquire()
            .await
            .expect("encode semaphore is never closed");
        run_media_command(&encoding_config, &self.config.ffmpeg_bin, args).await?;

        let size_bytes = fs::metadata(&output_path).await?.len();
        if size_bytes == 0 {
            return Err(MediaProcessingError::Validation(
                "video optimization produced an empty file".to_string(),
            ));
        }
        let checksum_sha256 = sha256_file_hex(&output_path).await?;
        let metadata = self.probe_file(&output_path).await?;
        validate_optimized_candidate(&metadata)?;

        Ok(OptimizedVideoCandidate {
            output_path,
            _scratch: scratch,
            size_bytes,
            checksum_sha256,
            metadata,
        })
    }

    /// Losslessly moves the MP4 index ahead of the media data so playback can start
    /// without first fetching the file's tail. Returns `None` when it already is.
    pub async fn remux_faststart(
        &self,
        storage: &SharedStorageBackend,
        source_key: &ObjectKey,
    ) -> Result<Option<OptimizedVideoCandidate>, MediaProcessingError> {
        let scratch = ScratchDir::create().await?;
        let input_path = scratch.path().join("source.mp4");
        let output_path = scratch.path().join("faststart.mp4");
        let source = self
            .materialize_source(storage, source_key, &input_path)
            .await?;
        if moov_precedes_mdat(&input_path).await? {
            return Ok(None);
        }
        scratch.prepare_for_sandbox(&self.config).await?;
        let source_metadata = self.probe_staged_mp4(&source, &input_path).await?;

        let mut remux_config = self.config.clone();
        remux_config.timeout = self.config.optimization_timeout;
        run_media_command(
            &remux_config,
            &self.config.ffmpeg_bin,
            vec![
                os("-v"),
                os("error"),
                os("-nostdin"),
                os("-protocol_whitelist"),
                os("file,pipe"),
                os("-threads"),
                os("1"),
                os("-i"),
                input_path.as_os_str().to_os_string(),
                // Keep every stream; ffmpeg fails rather than dropping one the
                // MP4 muxer cannot store, which leaves the source untouched.
                os("-map"),
                os("0"),
                os("-c"),
                os("copy"),
                os("-movflags"),
                os("+faststart"),
                output_path.as_os_str().to_os_string(),
            ],
        )
        .await?;

        let size_bytes = fs::metadata(&output_path).await?.len();
        if size_bytes == 0 {
            return Err(MediaProcessingError::Validation(
                "faststart remux produced an empty file".to_string(),
            ));
        }
        let checksum_sha256 = sha256_file_hex(&output_path).await?;
        let metadata = self.probe_file(&output_path).await?;
        validate_remuxed_candidate(&source_metadata, &metadata)?;

        Ok(Some(OptimizedVideoCandidate {
            output_path,
            _scratch: scratch,
            size_bytes,
            checksum_sha256,
            metadata,
        }))
    }

    pub async fn generate_thumbnail(
        &self,
        storage: &SharedStorageBackend,
        source_key: &ObjectKey,
        target_key: &ObjectKey,
    ) -> Result<(), MediaProcessingError> {
        self.generate_jpeg(storage, source_key, target_key, "320:-2", "thumbnail")
            .await
    }

    pub async fn generate_poster(
        &self,
        storage: &SharedStorageBackend,
        source_key: &ObjectKey,
        target_key: &ObjectKey,
    ) -> Result<(), MediaProcessingError> {
        self.generate_jpeg(storage, source_key, target_key, "1280:-2", "poster")
            .await
    }

    async fn generate_jpeg(
        &self,
        storage: &SharedStorageBackend,
        source_key: &ObjectKey,
        target_key: &ObjectKey,
        scale: &str,
        label: &str,
    ) -> Result<(), MediaProcessingError> {
        let scratch = ScratchDir::create().await?;
        let input_path = scratch.path().join("source.mp4");
        let output_path = scratch.path().join(format!("{label}.jpg"));
        let vf = format!("scale={scale}:force_original_aspect_ratio=decrease");
        self.materialize_source(storage, source_key, &input_path)
            .await?;
        scratch.prepare_for_sandbox(&self.config).await?;

        self.run_media_command(
            &self.config.ffmpeg_bin,
            vec![
                os("-v"),
                os("error"),
                os("-nostdin"),
                os("-protocol_whitelist"),
                os("file,pipe"),
                os("-threads"),
                os("1"),
                os("-i"),
                input_path.as_os_str().to_os_string(),
                os("-map"),
                os("0:V:0"),
                os("-an"),
                os("-vf"),
                os(&vf),
                os("-frames:v"),
                os("1"),
                os("-c:v"),
                os("mjpeg"),
                os("-threads:v"),
                os("1"),
                os("-q:v"),
                os("4"),
                output_path.as_os_str().to_os_string(),
            ],
        )
        .await?;

        let bytes = fs::read(output_path).await?;
        if bytes.is_empty() {
            return Err(MediaProcessingError::Validation(format!(
                "{label} generation produced an empty image"
            )));
        }
        storage
            .put_object(
                target_key,
                Bytes::from(bytes),
                PutObjectMetadata::new("image/jpeg"),
            )
            .await?;
        Ok(())
    }

    async fn run_media_command(
        &self,
        program: &str,
        args: Vec<OsString>,
    ) -> Result<std::process::Output, MediaProcessingError> {
        run_media_command(&self.config, program, args).await
    }

    async fn probe_file(
        &self,
        path: &Path,
    ) -> Result<ValidatedMediaMetadata, MediaProcessingError> {
        validate_mp4_probe(self.inspect_file(path).await?)
    }

    async fn inspect_file(&self, path: &Path) -> Result<FfprobeOutput, MediaProcessingError> {
        let output = self
            .run_media_command(
                &self.config.ffprobe_bin,
                vec![
                    os("-v"),
                    os("error"),
                    os("-protocol_whitelist"),
                    os("file,pipe"),
                    os("-threads"),
                    os("1"),
                    os("-print_format"),
                    os("json"),
                    os("-show_error"),
                    os("-show_format"),
                    os("-show_streams"),
                    path.as_os_str().to_os_string(),
                ],
            )
            .await?;
        Ok(serde_json::from_slice(&output.stdout)?)
    }
}

async fn sha256_file_hex(path: &Path) -> Result<String, std::io::Error> {
    let mut file = fs::File::open(path).await?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0_u8; 1024 * 1024];
    loop {
        let read = file.read(&mut buffer).await?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(format!("{:x}", hasher.finalize()))
}

async fn run_media_command(
    config: &MediaProcessingConfig,
    program: &str,
    args: Vec<OsString>,
) -> Result<Output, MediaProcessingError> {
    let mut command = Command::new(program);
    command
        .env_clear()
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    let scratch = args
        .iter()
        .map(Path::new)
        .filter_map(|path| path.parent())
        .find(|path| {
            path.file_name()
                .is_some_and(|name| name.to_string_lossy().starts_with("clipline-media-"))
        })
        .map(Path::to_path_buf);
    if let Some(path) = &scratch {
        command.current_dir(path);
    }
    for arg in args {
        command.arg(arg);
    }

    harden_command(&mut command, config, program, scratch.as_deref())?;

    let mut child = command.spawn()?;
    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| std::io::Error::other("media command stdout was not captured"))?;
    let stderr = child
        .stderr
        .take()
        .ok_or_else(|| std::io::Error::other("media command stderr was not captured"))?;
    let stdout_task = tokio::spawn(read_limited(stdout, MAX_MEDIA_STDOUT_BYTES));
    let stderr_task = tokio::spawn(read_limited(stderr, MAX_MEDIA_STDERR_BYTES));

    let status = match time::timeout(config.timeout, child.wait()).await {
        Ok(result) => result?,
        Err(_) => {
            let _ = child.kill().await;
            let _ = child.wait().await;
            stdout_task.abort();
            stderr_task.abort();
            return Err(MediaProcessingError::Timeout {
                program: program.to_string(),
            });
        }
    };
    let stdout = stdout_task
        .await
        .map_err(|error| std::io::Error::other(error.to_string()))??;
    let mut stderr = stderr_task
        .await
        .map_err(|error| std::io::Error::other(error.to_string()))??;
    if stderr.truncated {
        stderr.bytes.extend_from_slice(b"\n[stderr truncated]");
    }
    let stdout_truncated = stdout.truncated;
    let output = Output {
        status,
        stdout: stdout.bytes,
        stderr: stderr.bytes,
    };
    if output.status.success() && stdout_truncated {
        return Err(MediaProcessingError::Validation(format!(
            "{program} stdout exceeded {MAX_MEDIA_STDOUT_BYTES} bytes"
        )));
    }
    if !output.status.success() {
        // Only a structured invalid-input error proves corrupt media. A crashed
        // probe, missing library or temporary I/O failure must remain retryable.
        const AVERROR_INVALIDDATA: i64 = -1_094_995_529;
        if program == config.ffprobe_bin
            && serde_json::from_slice::<serde_json::Value>(&output.stdout)
                .is_ok_and(|json| json["error"]["code"].as_i64() == Some(AVERROR_INVALIDDATA))
        {
            return Err(MediaProcessingError::Validation(
                "ffprobe rejected invalid media".into(),
            ));
        }
        return Err(MediaProcessingError::ProcessFailed {
            program: program.to_string(),
            stderr: stderr_string(&output.stderr),
        });
    }
    Ok(output)
}

struct CapturedStream {
    bytes: Vec<u8>,
    truncated: bool,
}

async fn read_limited<R>(reader: R, limit: usize) -> std::io::Result<CapturedStream>
where
    R: AsyncRead + Unpin,
{
    let mut reader = reader.take(limit.saturating_add(1) as u64);
    let mut bytes = Vec::with_capacity(limit.min(8 * 1024));
    reader.read_to_end(&mut bytes).await?;
    let truncated = bytes.len() > limit;
    if truncated {
        bytes.truncate(limit);
    }
    Ok(CapturedStream { bytes, truncated })
}

fn os(value: &str) -> OsString {
    OsString::from(value)
}

#[cfg(unix)]
fn harden_command(
    command: &mut Command,
    config: &MediaProcessingConfig,
    _program: &str,
    _scratch: Option<&Path>,
) -> std::io::Result<()> {
    #[cfg(target_os = "linux")]
    let ruleset = crate::filesystem_sandbox::prepare(_program, _scratch)?;
    let drops_uid = unsafe { libc::geteuid() } == 0;
    if drops_uid {
        command.uid(config.sandbox_uid);
        command.gid(config.sandbox_gid);
    }

    let memory_limit_bytes = config.memory_limit_bytes;
    let process_limit = config.process_limit;
    #[cfg(target_os = "linux")]
    let parent_pid = unsafe { libc::getpid() };
    unsafe {
        command.pre_exec(move || {
            #[cfg(target_os = "linux")]
            {
                if libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL, 0, 0, 0) != 0 {
                    return Err(std::io::Error::last_os_error());
                }
                // Close the race where the parent exited before prctl.
                if libc::getppid() != parent_pid {
                    return Err(std::io::Error::other(
                        "media worker exited before child setup",
                    ));
                }
            }
            // Pin the stack limit first: glibc sizes thread stacks from it, and
            // they count against RLIMIT_AS. Both only ever lower an inherited
            // hard limit, which an unprivileged worker could not raise.
            lower_rlimit(libc::RLIMIT_STACK, SANDBOX_STACK_LIMIT_BYTES)?;
            lower_rlimit(libc::RLIMIT_AS, memory_limit_bytes)?;
            // NPROC counts every process/thread of a uid, including the server.
            // Enforce it only when the child uses a separate uid.
            if drops_uid {
                set_rlimit(libc::RLIMIT_NPROC, process_limit)?;
            }
            #[cfg(target_os = "linux")]
            crate::filesystem_sandbox::restrict(&ruleset)?;
            install_no_network_seccomp()?;
            Ok(())
        });
    }
    Ok(())
}

#[cfg(not(unix))]
fn harden_command(
    _command: &mut Command,
    _config: &MediaProcessingConfig,
    _program: &str,
    _scratch: Option<&Path>,
) -> std::io::Result<()> {
    Ok(())
}

/// The limit actually applied for `target`: never above the inherited hard
/// limit, because an unprivileged process cannot raise its hard limit and the
/// launch would fail. A lower inherited limit is only more restrictive.
#[cfg(unix)]
fn capped_rlimit(target: u64, inherited_hard: u64) -> u64 {
    target.min(inherited_hard)
}

/// Sets `resource`'s soft and hard limits to `target`, capped at the inherited
/// hard limit.
#[cfg(unix)]
fn lower_rlimit(resource: libc::__rlimit_resource_t, target: u64) -> std::io::Result<()> {
    let mut current = libc::rlimit {
        rlim_cur: 0,
        rlim_max: 0,
    };
    if unsafe { libc::getrlimit(resource, &mut current) } != 0 {
        return Err(std::io::Error::last_os_error());
    }
    set_rlimit(resource, capped_rlimit(target, current.rlim_max))
}

#[cfg(unix)]
fn set_rlimit(resource: libc::__rlimit_resource_t, value: u64) -> std::io::Result<()> {
    let limit = libc::rlimit {
        rlim_cur: value as libc::rlim_t,
        rlim_max: value as libc::rlim_t,
    };
    if unsafe { libc::setrlimit(resource, &limit) } == 0 {
        Ok(())
    } else {
        Err(std::io::Error::last_os_error())
    }
}

#[cfg(target_os = "linux")]
fn install_no_network_seccomp() -> std::io::Result<()> {
    use libc::{sock_filter, sock_fprog};

    const SYSCALL_NR_OFFSET: u32 = 0;
    const ARCH_OFFSET: u32 = 4;
    const SECCOMP_RET_KILL_PROCESS: u32 = 0x8000_0000;
    let audit_arch = seccomp_audit_arch().ok_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::Unsupported,
            "unsupported architecture for seccomp audit check",
        )
    })?;

    fn stmt(code: u16, k: u32) -> sock_filter {
        sock_filter {
            code,
            jt: 0,
            jf: 0,
            k,
        }
    }

    fn jump_eq(syscall: libc::c_long) -> [sock_filter; 2] {
        [
            sock_filter {
                code: (libc::BPF_JMP | libc::BPF_JEQ | libc::BPF_K) as u16,
                jt: 0,
                jf: 1,
                k: syscall as u32,
            },
            stmt(
                (libc::BPF_RET | libc::BPF_K) as u16,
                libc::SECCOMP_RET_ERRNO | libc::EPERM as u32,
            ),
        ]
    }

    let mut filter = vec![
        stmt(
            (libc::BPF_LD | libc::BPF_W | libc::BPF_ABS) as u16,
            ARCH_OFFSET,
        ),
        sock_filter {
            code: (libc::BPF_JMP | libc::BPF_JEQ | libc::BPF_K) as u16,
            jt: 1,
            jf: 0,
            k: audit_arch,
        },
        stmt(
            (libc::BPF_RET | libc::BPF_K) as u16,
            SECCOMP_RET_KILL_PROCESS,
        ),
        stmt(
            (libc::BPF_LD | libc::BPF_W | libc::BPF_ABS) as u16,
            SYSCALL_NR_OFFSET,
        ),
    ];
    #[cfg(target_arch = "x86_64")]
    filter.extend([
        sock_filter {
            code: (libc::BPF_JMP | libc::BPF_JSET | libc::BPF_K) as u16,
            jt: 0,
            jf: 1,
            k: 0x4000_0000,
        },
        stmt(
            (libc::BPF_RET | libc::BPF_K) as u16,
            SECCOMP_RET_KILL_PROCESS,
        ),
    ]);
    for pair in [
        jump_eq(libc::SYS_socket),
        jump_eq(libc::SYS_socketpair),
        jump_eq(libc::SYS_connect),
        jump_eq(libc::SYS_accept),
        jump_eq(libc::SYS_accept4),
        jump_eq(libc::SYS_bind),
        jump_eq(libc::SYS_listen),
        jump_eq(libc::SYS_ptrace),
        jump_eq(libc::SYS_kcmp),
        jump_eq(libc::SYS_unshare),
        jump_eq(libc::SYS_setns),
        jump_eq(libc::SYS_process_vm_readv),
        jump_eq(libc::SYS_process_vm_writev),
        jump_eq(libc::SYS_pidfd_getfd),
        jump_eq(libc::SYS_mount),
        jump_eq(libc::SYS_bpf),
        jump_eq(libc::SYS_io_uring_setup),
    ] {
        filter.extend(pair);
    }
    #[cfg(any(target_arch = "x86_64", target_arch = "x86", target_arch = "arm"))]
    for syscall in [libc::SYS_fork, libc::SYS_vfork] {
        filter.extend(jump_eq(syscall));
    }
    // Force libc's clone3 fallback, then allow clone only for threads. The
    // child cannot fork a process tree under the server's uid.
    filter.extend([
        sock_filter {
            code: (libc::BPF_JMP | libc::BPF_JEQ | libc::BPF_K) as u16,
            jt: 0,
            jf: 1,
            k: libc::SYS_clone3 as u32,
        },
        stmt(
            (libc::BPF_RET | libc::BPF_K) as u16,
            libc::SECCOMP_RET_ERRNO | libc::ENOSYS as u32,
        ),
        sock_filter {
            code: (libc::BPF_JMP | libc::BPF_JEQ | libc::BPF_K) as u16,
            jt: 0,
            jf: 4,
            k: libc::SYS_clone as u32,
        },
        stmt((libc::BPF_LD | libc::BPF_W | libc::BPF_ABS) as u16, 16),
        sock_filter {
            code: (libc::BPF_JMP | libc::BPF_JSET | libc::BPF_K) as u16,
            jt: 1,
            jf: 0,
            k: libc::CLONE_THREAD as u32,
        },
        stmt(
            (libc::BPF_RET | libc::BPF_K) as u16,
            libc::SECCOMP_RET_ERRNO | libc::EPERM as u32,
        ),
        stmt(
            (libc::BPF_RET | libc::BPF_K) as u16,
            libc::SECCOMP_RET_ALLOW,
        ),
    ]);
    filter.push(stmt(
        (libc::BPF_RET | libc::BPF_K) as u16,
        libc::SECCOMP_RET_ALLOW,
    ));

    let mut program = sock_fprog {
        len: filter.len() as libc::c_ushort,
        filter: filter.as_mut_ptr(),
    };

    if unsafe { libc::prctl(libc::PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0) } != 0 {
        return Err(std::io::Error::last_os_error());
    }
    if unsafe {
        libc::prctl(
            libc::PR_SET_SECCOMP,
            libc::SECCOMP_MODE_FILTER,
            &mut program as *mut sock_fprog,
        )
    } != 0
    {
        return Err(std::io::Error::last_os_error());
    }

    Ok(())
}

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
fn seccomp_audit_arch() -> Option<u32> {
    Some(0xC000_003E)
}

#[cfg(all(target_os = "linux", target_arch = "aarch64"))]
fn seccomp_audit_arch() -> Option<u32> {
    Some(0xC000_00B7)
}

#[cfg(all(target_os = "linux", target_arch = "x86"))]
fn seccomp_audit_arch() -> Option<u32> {
    Some(0x4000_0003)
}

#[cfg(all(target_os = "linux", target_arch = "arm"))]
fn seccomp_audit_arch() -> Option<u32> {
    Some(0x4000_0028)
}

#[cfg(all(
    target_os = "linux",
    not(any(
        target_arch = "x86_64",
        target_arch = "aarch64",
        target_arch = "x86",
        target_arch = "arm"
    ))
))]
fn seccomp_audit_arch() -> Option<u32> {
    None
}

#[cfg(not(target_os = "linux"))]
fn install_no_network_seccomp() -> std::io::Result<()> {
    Ok(())
}

async fn stage_source_object(
    storage: &SharedStorageBackend,
    source_key: &ObjectKey,
    metadata: ObjectMetadata,
    target_path: &Path,
) -> Result<String, MediaProcessingError> {
    let mut object = storage
        .get_object_stream_with_metadata(source_key, None, metadata)
        .await?;
    let mut file = fs::File::create(target_path).await?;
    let mut digest = Sha256::new();
    let mut buffer = vec![0; 64 * 1024];
    let mut copied = 0_u64;
    loop {
        let count = object.reader.read(&mut buffer).await?;
        if count == 0 {
            break;
        }
        digest.update(&buffer[..count]);
        file.write_all(&buffer[..count]).await?;
        copied += count as u64;
    }
    if copied != object.content_length {
        return Err(std::io::Error::new(
            std::io::ErrorKind::UnexpectedEof,
            "source stream ended early",
        )
        .into());
    }
    file.flush().await?;
    tracing::debug!(event = "media.source_staged", scratch_bytes = copied, source_key = %source_key);
    Ok(digest
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect())
}

fn stderr_string(stderr: &[u8]) -> String {
    String::from_utf8_lossy(stderr).trim().to_string()
}

#[derive(Debug)]
struct ScratchDir {
    path: PathBuf,
    #[cfg(unix)]
    _lease: std::fs::File,
    created_at: std::time::Instant,
}

impl ScratchDir {
    async fn create() -> Result<Self, std::io::Error> {
        let path =
            std::env::temp_dir().join(format!("clipline-media-{}", clipline_cloud_db::new_ulid()));
        fs::create_dir_all(&path).await?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&path, std::fs::Permissions::from_mode(0o700)).await?;
        }
        #[cfg(unix)]
        let lease = {
            use std::os::{fd::AsRawFd, unix::fs::OpenOptionsExt};
            let file = std::fs::OpenOptions::new()
                .read(true)
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(path.join(".lease"))?;
            if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
                return Err(std::io::Error::last_os_error());
            }
            file
        };
        Ok(Self {
            path,
            #[cfg(unix)]
            _lease: lease,
            created_at: std::time::Instant::now(),
        })
    }

    fn path(&self) -> &Path {
        &self.path
    }

    #[cfg(unix)]
    async fn prepare_for_sandbox(
        &self,
        config: &MediaProcessingConfig,
    ) -> Result<(), std::io::Error> {
        use std::{os::unix::ffi::OsStrExt, os::unix::fs::PermissionsExt};

        fs::set_permissions(&self.path, std::fs::Permissions::from_mode(0o700)).await?;
        if unsafe { libc::geteuid() } != 0 {
            return Ok(());
        }

        chown_path(&self.path, config.sandbox_uid, config.sandbox_gid)?;
        let mut entries = fs::read_dir(&self.path).await?;
        while let Some(entry) = entries.next_entry().await? {
            chown_path(&entry.path(), config.sandbox_uid, config.sandbox_gid)?;
        }

        fn chown_path(path: &Path, uid: u32, gid: u32) -> Result<(), std::io::Error> {
            let c_path = CString::new(path.as_os_str().as_bytes()).map_err(|_| {
                std::io::Error::new(
                    std::io::ErrorKind::InvalidInput,
                    "scratch path contains an interior NUL byte",
                )
            })?;
            if unsafe { libc::chown(c_path.as_ptr(), uid, gid) } == 0 {
                Ok(())
            } else {
                Err(std::io::Error::last_os_error())
            }
        }

        Ok(())
    }

    #[cfg(not(unix))]
    async fn prepare_for_sandbox(
        &self,
        _config: &MediaProcessingConfig,
    ) -> Result<(), std::io::Error> {
        Ok(())
    }
}

impl Drop for ScratchDir {
    fn drop(&mut self) {
        let bytes: u64 = std::fs::read_dir(&self.path)
            .into_iter()
            .flatten()
            .filter_map(Result::ok)
            .filter_map(|entry| entry.metadata().ok())
            .filter(|metadata| metadata.is_file())
            .map(|metadata| metadata.len())
            .sum();
        tracing::debug!(
            event = "media.scratch_released",
            scratch_bytes = bytes,
            lifetime_ms = self.created_at.elapsed().as_millis() as u64
        );
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

#[derive(Debug, Deserialize)]
struct FfprobeOutput {
    #[serde(default)]
    streams: Vec<FfprobeStream>,
    format: Option<FfprobeFormat>,
}

#[derive(Debug, Deserialize)]
struct FfprobeFormat {
    format_name: Option<String>,
    duration: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct FfprobeDisposition {
    attached_pic: i32,
    timed_thumbnails: i32,
    still_image: i32,
}

#[derive(Debug, Deserialize)]
struct FfprobeStream {
    #[serde(default)]
    disposition: FfprobeDisposition,
    codec_type: Option<String>,
    codec_name: Option<String>,
    width: Option<i64>,
    height: Option<i64>,
    avg_frame_rate: Option<String>,
    r_frame_rate: Option<String>,
    duration: Option<String>,
}

fn validate_mp4_probe(
    output: FfprobeOutput,
) -> Result<ValidatedMediaMetadata, MediaProcessingError> {
    let format = output
        .format
        .as_ref()
        .and_then(|format| format.format_name.as_deref());
    if !format.is_some_and(|names| names.split(',').any(|name| name == "mp4")) {
        return Err(MediaProcessingError::Validation(
            "uploaded object is not an MP4 container".into(),
        ));
    }
    let metadata = validate_probe_output(output)?;
    if metadata.width.is_none()
        || metadata.height.is_none()
        || matches!(metadata.video_codec.as_deref(), None | Some("unknown"))
    {
        return Err(MediaProcessingError::Validation(
            "MP4 is missing a valid video stream".into(),
        ));
    }
    Ok(metadata)
}

fn validate_probe_output(
    output: FfprobeOutput,
) -> Result<ValidatedMediaMetadata, MediaProcessingError> {
    let videos = output.streams.iter().filter(|stream| {
        stream.codec_type.as_deref() == Some("video")
            && stream.disposition.attached_pic == 0
            && stream.disposition.timed_thumbnails == 0
            && stream.disposition.still_image == 0
    });
    let video = videos.clone().next();
    let audio = output
        .streams
        .iter()
        .find(|stream| stream.codec_type.as_deref() == Some("audio"));

    let duration_ms = output
        .format
        .as_ref()
        .and_then(|format| parse_duration_ms(format.duration.as_deref()))
        .into_iter()
        .chain(videos.filter_map(|stream| parse_duration_ms(stream.duration.as_deref())))
        .max()
        .map(validate_duration_ms)
        .transpose()?;
    let width = video
        .and_then(|stream| stream.width)
        .map(|value| validate_dimension("width", value))
        .transpose()?;
    let height = video
        .and_then(|stream| stream.height)
        .map(|value| validate_dimension("height", value))
        .transpose()?;
    let fps = video
        .and_then(|stream| {
            parse_frame_rate(stream.avg_frame_rate.as_deref())
                .or_else(|| parse_frame_rate(stream.r_frame_rate.as_deref()))
        })
        .map(validate_fps)
        .transpose()?;

    Ok(ValidatedMediaMetadata {
        duration_ms,
        width,
        height,
        fps,
        video_codec: video
            .and_then(|stream| stream.codec_name.as_deref())
            .map(validate_codec)
            .transpose()?,
        audio_codec: audio
            .and_then(|stream| stream.codec_name.as_deref())
            .map(validate_codec)
            .transpose()?,
    })
}

fn validate_optimized_candidate(
    metadata: &ValidatedMediaMetadata,
) -> Result<(), MediaProcessingError> {
    if metadata.duration_ms.is_none() || metadata.width.is_none() || metadata.height.is_none() {
        return Err(MediaProcessingError::Validation(
            "optimized video is missing required probe metadata".to_string(),
        ));
    }
    if metadata.video_codec.as_deref() != Some("h264") {
        return Err(MediaProcessingError::Validation(format!(
            "optimized video codec is {:?}, expected h264",
            metadata.video_codec
        )));
    }
    if let Some(audio_codec) = metadata.audio_codec.as_deref() {
        if audio_codec != "aac" {
            return Err(MediaProcessingError::Validation(format!(
                "optimized audio codec is {audio_codec:?}, expected aac"
            )));
        }
    }

    Ok(())
}

fn validate_remuxed_candidate(
    source: &ValidatedMediaMetadata,
    remuxed: &ValidatedMediaMetadata,
) -> Result<(), MediaProcessingError> {
    if remuxed.duration_ms.is_none() || remuxed.width.is_none() || remuxed.height.is_none() {
        return Err(MediaProcessingError::Validation(
            "remuxed video is missing required probe metadata".to_string(),
        ));
    }
    if remuxed.video_codec != source.video_codec || remuxed.audio_codec != source.audio_codec {
        return Err(MediaProcessingError::Validation(format!(
            "remuxed streams {:?}/{:?} do not match source {:?}/{:?}",
            remuxed.video_codec, remuxed.audio_codec, source.video_codec, source.audio_codec
        )));
    }
    Ok(())
}

/// Walks top-level MP4 boxes; `true` when `moov` appears before `mdat`.
async fn moov_precedes_mdat(path: &Path) -> Result<bool, std::io::Error> {
    use tokio::io::AsyncSeekExt;

    let mut file = fs::File::open(path).await?;
    let len = file.metadata().await?.len();
    let mut offset = 0_u64;
    while offset + 8 <= len {
        file.seek(std::io::SeekFrom::Start(offset)).await?;
        let mut header = [0_u8; 16];
        let available = usize::try_from((len - offset).min(16)).unwrap_or(16);
        file.read_exact(&mut header[..available]).await?;
        let size32 = u32::from_be_bytes(header[0..4].try_into().expect("4 bytes"));
        match &header[4..8] {
            b"moov" => return Ok(true),
            b"mdat" => return Ok(false),
            _ => {}
        }
        let size = match size32 {
            0 => return Ok(false),
            1 if available == 16 => u64::from_be_bytes(header[8..16].try_into().expect("8 bytes")),
            1 => return Ok(false),
            size => u64::from(size),
        };
        if size < 8 {
            return Ok(false);
        }
        offset = offset.saturating_add(size);
    }
    Ok(false)
}

fn parse_duration_ms(value: Option<&str>) -> Option<i64> {
    let seconds = value?.parse::<f64>().ok()?;
    seconds
        .is_finite()
        .then(|| (seconds * 1000.0).round() as i64)
}

fn validate_duration_ms(value: i64) -> Result<i64, MediaProcessingError> {
    if (1..=MAX_DURATION_MS).contains(&value) {
        Ok(value)
    } else {
        Err(MediaProcessingError::Validation(format!(
            "ffprobe duration_ms {value} is outside sane bounds"
        )))
    }
}

fn validate_dimension(name: &str, value: i64) -> Result<i64, MediaProcessingError> {
    if (1..=MAX_DIMENSION).contains(&value) {
        Ok(value)
    } else {
        Err(MediaProcessingError::Validation(format!(
            "ffprobe {name} {value} is outside sane bounds"
        )))
    }
}

fn validate_fps(value: f64) -> Result<f64, MediaProcessingError> {
    if value.is_finite() && value > 0.0 && value <= MAX_FPS {
        Ok(value)
    } else {
        Err(MediaProcessingError::Validation(format!(
            "ffprobe fps {value} is outside sane bounds"
        )))
    }
}

fn validate_codec(value: &str) -> Result<String, MediaProcessingError> {
    let value = value.trim();
    if !value.is_empty()
        && value.len() <= 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b'.'))
    {
        Ok(value.to_string())
    } else {
        Err(MediaProcessingError::Validation(
            "ffprobe codec name is outside sane bounds".to_string(),
        ))
    }
}

fn parse_frame_rate(value: Option<&str>) -> Option<f64> {
    let value = value?;
    let (numerator, denominator) = value.split_once('/')?;
    let numerator = numerator.parse::<f64>().ok()?;
    let denominator = denominator.parse::<f64>().ok()?;
    (denominator != 0.0).then_some(numerator / denominator)
}

pub fn media_keys_for_clip(
    source_key: &ObjectKey,
) -> Result<MediaObjectKeys, MediaProcessingError> {
    MediaObjectKeys::from_source_key(source_key).map_err(Into::into)
}

/// Delete scratch from dead workers without touching active workers' files.
/// The kernel releases the lease on process exit, including SIGKILL.
pub async fn cleanup_abandoned_scratch() -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::{
            fd::AsRawFd,
            unix::fs::{MetadataExt, OpenOptionsExt},
        };
        let mut entries = fs::read_dir(std::env::temp_dir()).await?;
        while let Some(entry) = entries.next_entry().await? {
            if !entry
                .file_name()
                .to_string_lossy()
                .starts_with("clipline-media-")
                || !entry.file_type().await?.is_dir()
            {
                continue;
            }
            let path = entry.path();
            let lease_path = path.join(".lease");
            let Ok(metadata) = std::fs::symlink_metadata(&lease_path) else {
                continue;
            };
            if !metadata.is_file() {
                continue;
            }
            let uid = unsafe { libc::geteuid() };
            if uid != 0 && metadata.uid() != uid {
                continue;
            }
            let Ok(file) = std::fs::OpenOptions::new()
                .read(true)
                .write(true)
                .custom_flags(libc::O_NOFOLLOW)
                .open(&lease_path)
            else {
                continue;
            };
            if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } == 0 {
                if let Err(error) = fs::remove_dir_all(path).await {
                    if error.kind() != std::io::ErrorKind::NotFound {
                        return Err(error);
                    }
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn sandbox_limits_never_exceed_the_inherited_hard_limit() {
        let eight_mib = 8 * 1024 * 1024;
        assert_eq!(capped_rlimit(eight_mib, libc::RLIM_INFINITY), eight_mib);
        assert_eq!(capped_rlimit(eight_mib, 16 * 1024 * 1024), eight_mib);
        assert_eq!(capped_rlimit(eight_mib, 4 * 1024 * 1024), 4 * 1024 * 1024);
        assert_eq!(capped_rlimit(eight_mib, eight_mib), eight_mib);
    }

    #[tokio::test]
    async fn detects_whether_the_mp4_index_precedes_media_data() {
        fn mp4_box(kind: &[u8; 4], payload_len: usize) -> Vec<u8> {
            let mut bytes = ((payload_len + 8) as u32).to_be_bytes().to_vec();
            bytes.extend_from_slice(kind);
            bytes.resize(payload_len + 8, 0);
            bytes
        }
        // A 64-bit-sized box the walker has to skip using its extended size.
        let mut large_free = 1_u32.to_be_bytes().to_vec();
        large_free.extend_from_slice(b"free");
        large_free.extend_from_slice(&40_u64.to_be_bytes());
        large_free.resize(40, 0);
        let cases = [
            (
                [
                    mp4_box(b"ftyp", 16),
                    large_free.clone(),
                    mp4_box(b"moov", 32),
                ]
                .concat(),
                true,
            ),
            (
                [
                    mp4_box(b"ftyp", 16),
                    large_free.clone(),
                    mp4_box(b"mdat", 64),
                ]
                .concat(),
                false,
            ),
            (
                [
                    mp4_box(b"ftyp", 16),
                    mp4_box(b"moov", 32),
                    mp4_box(b"mdat", 64),
                ]
                .concat(),
                true,
            ),
            (
                [
                    mp4_box(b"ftyp", 16),
                    mp4_box(b"free", 8),
                    mp4_box(b"mdat", 64),
                    mp4_box(b"moov", 32),
                ]
                .concat(),
                false,
            ),
            (mp4_box(b"ftyp", 16), false),
            (b"junk".to_vec(), false),
        ];
        let dir = tempfile::tempdir().unwrap();
        for (index, (bytes, expected)) in cases.into_iter().enumerate() {
            let path = dir.path().join(format!("{index}.mp4"));
            fs::write(&path, bytes).await.unwrap();
            assert_eq!(
                moov_precedes_mdat(&path).await.unwrap(),
                expected,
                "case {index}"
            );
        }
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn scratch_cleanup_preserves_live_leases_and_removes_abandoned_files() {
        use std::os::fd::AsRawFd;

        let scratch = ScratchDir::create().await.unwrap();
        fs::write(scratch.path().join("source.mp4"), b"cached source")
            .await
            .unwrap();
        cleanup_abandoned_scratch().await.unwrap();
        assert!(scratch.path().join("source.mp4").exists());
        // Releasing the lease simulates the kernel closing it on worker death.
        assert_eq!(
            unsafe { libc::flock(scratch._lease.as_raw_fd(), libc::LOCK_UN) },
            0
        );
        cleanup_abandoned_scratch().await.unwrap();
        assert!(!scratch.path().exists());
    }

    #[tokio::test]
    async fn failed_upload_probe_releases_new_and_reused_scratch() {
        use clipline_cloud_storage::LocalStorage;

        let temp = tempfile::tempdir().unwrap();
        let storage: SharedStorageBackend =
            Arc::new(LocalStorage::new(temp.path().join("objects")));
        let key = MediaObjectKeys::generate().unwrap().source;
        let source = temp.path().join("fixture.mp4");
        fs::write(&source, b"upload").await.unwrap();
        storage
            .put_file(&key, &source, PutObjectMetadata::new("video/mp4"))
            .await
            .unwrap();
        let processor = MediaProcessor::new(MediaProcessingConfig {
            ffprobe_bin: temp.path().join("missing-ffprobe").display().to_string(),
            ..Default::default()
        });

        for reuse in [false, true] {
            let metadata = storage.head_object(&key).await.unwrap();
            let staged = if reuse {
                processor.source_checksum(&storage, &key).await.unwrap();
                Some(
                    processor.source_cache.lock().await[0]
                        .directory
                        .path
                        .clone(),
                )
            } else {
                None
            };
            assert!(matches!(
                processor.probe_upload(&storage, &key, metadata, None).await,
                Err(MediaProcessingError::Io(_))
            ));
            assert!(processor.source_cache.lock().await.is_empty());
            if let Some(path) = staged {
                assert!(!path.exists());
            }
        }
    }

    #[tokio::test]
    #[ignore = "requires ffmpeg and ffprobe"]
    async fn shared_artifact_processing_probes_and_generates_both_images() {
        use clipline_cloud_storage::LocalStorage;
        let temp = tempfile::tempdir().unwrap();
        let source = temp.path().join("fixture.mp4");
        let result = Command::new("ffmpeg")
            .args([
                "-v",
                "error",
                "-f",
                "lavfi",
                "-i",
                "color=c=blue:size=640x360:rate=10",
                "-t",
                "0.2",
                "-c:v",
                "mpeg4",
                "-threads",
                "1",
            ])
            .arg(&source)
            .output()
            .await
            .unwrap();
        assert!(result.status.success(), "{}", stderr_string(&result.stderr));
        let storage: SharedStorageBackend =
            std::sync::Arc::new(LocalStorage::new(temp.path().join("storage")));
        let keys = MediaObjectKeys::generate().unwrap();
        storage
            .put_file(&keys.source, &source, PutObjectMetadata::new("video/mp4"))
            .await
            .unwrap();
        let checksum = sha256_file_hex(&source).await.unwrap();
        let processor = MediaProcessor::default();
        assert!(processor
            .refresh_artifacts(
                &storage,
                &keys.source,
                &keys.thumbnail,
                &keys.poster,
                Some("wrong")
            )
            .await
            .is_err());
        assert!(!storage.object_exists(&keys.thumbnail).await.unwrap());
        for _ in 0..2 {
            let metadata = processor
                .refresh_artifacts(
                    &storage,
                    &keys.source,
                    &keys.thumbnail,
                    &keys.poster,
                    Some(&checksum),
                )
                .await
                .unwrap();
            assert_eq!(metadata.width, Some(640));
            for (key, width) in [(&keys.thumbnail, 320), (&keys.poster, 1280)] {
                let image = processor.probe_metadata(&storage, key).await.unwrap();
                assert_eq!(image.width, Some(width));
            }
        }
    }

    #[test]
    fn mp4_validation_requires_an_exact_format_token_and_a_video_track_not_cover_art() {
        for (format, attached, codec, width) in [
            (None, 0, "h264", 320),
            (Some("notmp4"), 0, "h264", 320),
            (Some("mov,mp4,m4a,3gp,3g2,mj2"), 1, "mjpeg", 320),
            (Some("mp4"), 0, "unknown", 320),
            (Some("mp4"), 0, "h264", 0),
        ] {
            let output = serde_json::from_value(serde_json::json!({
                "format": {"format_name": format, "duration": "1"},
                "streams": [{
                    "codec_type": "video", "codec_name": codec, "width": width, "height": 180,
                    "disposition": {"attached_pic": attached}
                }]
            }))
            .unwrap();
            assert!(validate_mp4_probe(output).is_err(), "{format:?} / {codec}");
        }
    }

    #[test]
    fn short_container_duration_does_not_hide_a_longer_video_track() {
        let output = serde_json::from_value(serde_json::json!({
            "format": {"format_name": "mp4", "duration": "1"},
            "streams": [
                {"codec_type": "video", "codec_name": "h264", "width": 320, "height": 180, "duration": "1"},
                {"codec_type": "video", "codec_name": "h264", "width": 320, "height": 180, "duration": "60"}
            ]
        })).unwrap();
        assert_eq!(
            validate_mp4_probe(output).unwrap().duration_ms,
            Some(60_000)
        );
    }

    #[test]
    fn validates_sane_ffprobe_metadata() {
        let output = FfprobeOutput {
            streams: vec![
                FfprobeStream {
                    codec_type: Some("video".to_string()),
                    disposition: Default::default(),
                    codec_name: Some("h264".to_string()),
                    width: Some(1920),
                    height: Some(1080),
                    avg_frame_rate: Some("30000/1001".to_string()),
                    r_frame_rate: None,
                    duration: None,
                },
                FfprobeStream {
                    codec_type: Some("audio".to_string()),
                    disposition: Default::default(),
                    codec_name: Some("aac".to_string()),
                    width: None,
                    height: None,
                    avg_frame_rate: None,
                    r_frame_rate: None,
                    duration: None,
                },
            ],
            format: Some(FfprobeFormat {
                format_name: Some("mov,mp4,m4a,3gp,3g2,mj2".to_string()),
                duration: Some("12.345".to_string()),
            }),
        };

        let metadata = validate_mp4_probe(output).expect("metadata");

        assert_eq!(metadata.duration_ms, Some(12_345));
        assert_eq!(metadata.width, Some(1920));
        assert_eq!(metadata.height, Some(1080));
        assert_eq!(metadata.video_codec.as_deref(), Some("h264"));
        assert_eq!(metadata.audio_codec.as_deref(), Some("aac"));
        assert!(metadata.fps.unwrap() > 29.9);
    }

    #[test]
    fn rejects_unsane_ffprobe_values() {
        let output = FfprobeOutput {
            streams: vec![FfprobeStream {
                codec_type: Some("video".to_string()),
                disposition: Default::default(),
                codec_name: Some("h264".to_string()),
                width: Some(99_999),
                height: Some(1080),
                avg_frame_rate: Some("30/1".to_string()),
                r_frame_rate: None,
                duration: None,
            }],
            format: Some(FfprobeFormat {
                format_name: Some("mp4".to_string()),
                duration: Some("12".to_string()),
            }),
        };

        assert!(validate_probe_output(output).is_err());
    }

    #[test]
    fn validates_optimized_candidate_metadata() {
        let valid = ValidatedMediaMetadata {
            duration_ms: Some(10_000),
            width: Some(1280),
            height: Some(720),
            fps: Some(60.0),
            video_codec: Some("h264".to_string()),
            audio_codec: Some("aac".to_string()),
        };
        validate_optimized_candidate(&valid).expect("valid optimized metadata");

        let without_audio = ValidatedMediaMetadata {
            audio_codec: None,
            ..valid.clone()
        };
        validate_optimized_candidate(&without_audio).expect("video-only clips are valid");

        let missing_required = ValidatedMediaMetadata {
            width: None,
            ..valid.clone()
        };
        assert!(validate_optimized_candidate(&missing_required).is_err());

        let wrong_video_codec = ValidatedMediaMetadata {
            video_codec: Some("hevc".to_string()),
            ..valid.clone()
        };
        assert!(validate_optimized_candidate(&wrong_video_codec).is_err());

        let wrong_audio_codec = ValidatedMediaMetadata {
            audio_codec: Some("opus".to_string()),
            ..valid
        };
        assert!(validate_optimized_candidate(&wrong_audio_codec).is_err());
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn media_command_sandbox_allows_simple_process() {
        let config = MediaProcessingConfig {
            timeout: Duration::from_secs(2),
            ..MediaProcessingConfig::default()
        };

        run_media_command(&config, "true", Vec::new())
            .await
            .expect("sandboxed true");
    }

    #[tokio::test]
    async fn read_limited_reports_truncated_stream() {
        use tokio::io::AsyncWriteExt;

        let (mut writer, reader) = tokio::io::duplex(16);
        let writer_task = tokio::spawn(async move {
            writer.write_all(b"abcdef").await.expect("write");
            writer.shutdown().await.expect("shutdown");
        });

        let captured = read_limited(reader, 3).await.expect("capture");
        writer_task.await.expect("writer task");

        assert_eq!(captured.bytes, b"abc");
        assert!(captured.truncated);
    }
}

#[cfg(all(test, target_os = "linux"))]
mod sandbox_regressions {
    use super::*;
    use clipline_cloud_storage::LocalStorage;

    #[tokio::test]
    async fn same_uid_sandbox_denies_secrets_network_ptrace_and_fork() {
        let dir = tempfile::tempdir().unwrap();
        let secret = dir.path().join("session-secret");
        fs::write(&secret, "private credential").await.unwrap();
        let script = format!(
            r#"
import os, socket, ctypes, errno
try:
    open({:?}).read()
    raise AssertionError('sandbox read the server secret')
except PermissionError:
    pass
try:
    socket.socket()
    raise AssertionError('sandbox opened a network socket')
except PermissionError:
    pass
try:
    os.fork()
    raise AssertionError('sandbox forked')
except PermissionError:
    pass
libc = ctypes.CDLL(None, use_errno=True)
assert libc.ptrace(0, 0, 0, 0) == -1 and ctypes.get_errno() == errno.EPERM
"#,
            secret.to_str().unwrap()
        );
        let config = MediaProcessingConfig {
            sandbox_uid: unsafe { libc::geteuid() },
            sandbox_gid: unsafe { libc::getegid() },
            ..Default::default()
        };
        run_media_command(&config, "/usr/bin/python3", vec![os("-c"), os(&script)])
            .await
            .unwrap();
    }

    /// glibc sizes every thread stack from RLIMIT_STACK, and those stacks count
    /// against RLIMIT_AS. A host with a larger limit (GitHub's Ubuntu 26.04
    /// runners use 16 MiB) made FFmpeg 8's threads exhaust the address-space
    /// budget, so the sandbox pins the stack limit instead of inheriting it.
    #[tokio::test]
    async fn sandbox_pins_the_stack_limit_that_sizes_thread_stacks() {
        // A worker whose inherited hard limit is already lower keeps that limit.
        let mut inherited = libc::rlimit {
            rlim_cur: 0,
            rlim_max: 0,
        };
        assert_eq!(
            unsafe { libc::getrlimit(libc::RLIMIT_STACK, &mut inherited) },
            0
        );
        let expected = capped_rlimit(SANDBOX_STACK_LIMIT_BYTES, inherited.rlim_max);
        let script = format!(
            "import resource
assert resource.getrlimit(resource.RLIMIT_STACK) == ({0}, {0}), resource.getrlimit(resource.RLIMIT_STACK)",
            expected
        );
        let config = MediaProcessingConfig {
            sandbox_uid: unsafe { libc::geteuid() },
            sandbox_gid: unsafe { libc::getegid() },
            ..Default::default()
        };
        run_media_command(&config, "/usr/bin/python3", vec![os("-c"), os(&script)])
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn sandbox_processes_real_video_and_reuses_the_source_download() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("sample.mp4");
        let status = Command::new("ffmpeg")
            .args([
                "-v",
                "error",
                "-f",
                "lavfi",
                "-i",
                "testsrc2=size=320x180:rate=15",
                "-t",
                "0.3",
                "-c:v",
                "libx264",
                "-threads",
                "1",
                "-pix_fmt",
                "yuv420p",
            ])
            .arg(&source)
            .status()
            .await
            .unwrap();
        assert!(status.success());
        let storage: SharedStorageBackend = Arc::new(LocalStorage::new(dir.path().join("objects")));
        let keys = clipline_cloud_storage::MediaObjectKeys::generate().unwrap();
        storage
            .put_file(&keys.source, &source, PutObjectMetadata::new("video/mp4"))
            .await
            .unwrap();
        let processor = MediaProcessor::default();
        let metadata = processor
            .probe_metadata(&storage, &keys.source)
            .await
            .unwrap();
        assert_eq!(metadata.width, Some(320));
        processor
            .generate_thumbnail(&storage, &keys.source, &keys.thumbnail)
            .await
            .unwrap();
        processor
            .generate_poster(&storage, &keys.source, &keys.poster)
            .await
            .unwrap();
        let candidate = processor
            .optimize_video(
                &storage,
                &keys.source,
                &VideoOptimizationSettings::default(),
            )
            .await
            .unwrap();
        assert!(candidate.size_bytes > 0);
        assert_eq!(processor.source_cache.lock().await.len(), 1);
        assert!(storage.object_exists(&keys.thumbnail).await.unwrap());
    }

    #[tokio::test]
    async fn faststart_remux_keeps_every_stream_and_skips_front_indexed_sources() {
        let dir = tempfile::tempdir().unwrap();
        let subtitles = dir.path().join("subs.srt");
        fs::write(&subtitles, "1\n00:00:00,000 --> 00:00:00,400\nhi\n")
            .await
            .unwrap();
        let source = dir.path().join("tail-indexed.mp4");
        let status = Command::new("ffmpeg")
            .args([
                "-v",
                "error",
                "-f",
                "lavfi",
                "-i",
                "testsrc2=size=320x180:rate=15",
                "-f",
                "lavfi",
                "-i",
                "sine=frequency=440",
                "-f",
                "lavfi",
                "-i",
                "sine=frequency=880",
            ])
            .arg("-i")
            .arg(&subtitles)
            .args([
                "-map", "0", "-map", "1", "-map", "2", "-map", "3", "-t", "0.5", "-c:v", "libx264",
                "-pix_fmt", "yuv420p", "-c:a", "aac", "-c:s", "mov_text", "-threads", "1",
            ])
            .arg(&source)
            .status()
            .await
            .unwrap();
        assert!(status.success());
        assert!(!moov_precedes_mdat(&source).await.unwrap());
        let stream_count = |path: PathBuf| async move {
            let output = Command::new("ffprobe")
                .args([
                    "-v",
                    "error",
                    "-show_entries",
                    "stream=index",
                    "-of",
                    "csv=p=0",
                ])
                .arg(path)
                .output()
                .await
                .unwrap();
            String::from_utf8(output.stdout).unwrap().lines().count()
        };
        assert_eq!(stream_count(source.clone()).await, 4);

        let storage: SharedStorageBackend = Arc::new(LocalStorage::new(dir.path().join("objects")));
        let keys = clipline_cloud_storage::MediaObjectKeys::generate().unwrap();
        storage
            .put_file(&keys.source, &source, PutObjectMetadata::new("video/mp4"))
            .await
            .unwrap();
        let processor = MediaProcessor::default();
        let remuxed = processor
            .remux_faststart(&storage, &keys.source)
            .await
            .unwrap()
            .expect("tail-indexed source is remuxed");
        assert!(moov_precedes_mdat(remuxed.path()).await.unwrap());
        assert_eq!(stream_count(remuxed.path().to_path_buf()).await, 4);

        storage
            .put_file(
                &keys.source,
                remuxed.path(),
                PutObjectMetadata::new("video/mp4"),
            )
            .await
            .unwrap();
        assert!(processor
            .remux_faststart(&storage, &keys.source)
            .await
            .unwrap()
            .is_none());
    }
}
