-- No foreign keys: cleanup must outlive the deleted account and its clips.
CREATE TABLE purge_cleanup (
  storage_key TEXT NOT NULL,
  upload_id TEXT NOT NULL, -- empty for an object deletion, otherwise a multipart abort
  next_run_at TIMESTAMPTZ NOT NULL,
  PRIMARY KEY (storage_key, upload_id)
);
CREATE INDEX purge_cleanup_due_idx ON purge_cleanup(next_run_at, storage_key, upload_id);
