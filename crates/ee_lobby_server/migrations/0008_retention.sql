-- Retention (the owner's decision, 2026-12-16): files are kept 30 days after their last use, reports 90 days, and
-- expired tokens are swept. The indexes serve the maintenance task's deletes (`src/maintenance.rs`).

ALTER TABLE files ADD COLUMN last_used_at TIMESTAMPTZ NOT NULL DEFAULT now();

CREATE INDEX files_last_used ON files (last_used_at);
CREATE INDEX reports_created ON reports (created_at);
CREATE INDEX access_tokens_expires ON access_tokens (expires_at);
CREATE INDEX refresh_tokens_expires ON refresh_tokens (expires_at);
