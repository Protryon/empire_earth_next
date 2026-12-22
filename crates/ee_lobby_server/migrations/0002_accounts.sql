-- Accounts: when the terms of use were accepted, and the rotating refresh tokens.

ALTER TABLE accounts ADD COLUMN terms_accepted_at TIMESTAMPTZ;

-- A refresh token is an opaque secret; only its SHA-256 is kept. Each refresh revokes the token it used and issues
-- the next one in the same family. A revoked token is kept until it expires so that a replay is seen: it ends the
-- whole family (a stolen token and its rightful owner cannot both keep refreshing).
CREATE TABLE refresh_tokens (
    token_hash BYTEA PRIMARY KEY,
    account_id TEXT NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
    family_id  TEXT NOT NULL,
    expires_at TIMESTAMPTZ NOT NULL,
    revoked_at TIMESTAMPTZ
);

CREATE INDEX refresh_tokens_account ON refresh_tokens (account_id);
CREATE INDEX refresh_tokens_family ON refresh_tokens (family_id);
