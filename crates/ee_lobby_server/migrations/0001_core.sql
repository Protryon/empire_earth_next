-- The core: accounts and access tokens. Each area adds its own numbered migration (0002 accounts, 0003 social,
-- 0004 games, 0005 relay).

CREATE TABLE accounts (
    id            TEXT PRIMARY KEY,
    name          TEXT NOT NULL,
    email         TEXT,
    password_hash TEXT NOT NULL,
    terms_version INTEGER,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- Names are unique without regard to case.
CREATE UNIQUE INDEX accounts_name_key ON accounts (lower(name));

CREATE TABLE access_tokens (
    token_hash BYTEA PRIMARY KEY,
    account_id TEXT NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
    expires_at TIMESTAMPTZ NOT NULL
);

CREATE INDEX access_tokens_account ON access_tokens (account_id);
