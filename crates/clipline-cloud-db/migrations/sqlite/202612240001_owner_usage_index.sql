-- Usage totals and quota checks sum every clip an owner has; answer them from the index.
CREATE INDEX clips_owner_usage_idx
  ON clips(owner_user_id, deleted_at, status, file_size_bytes, quota_bytes);
