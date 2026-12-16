-- The social area: friends and ignore lists (one-way, each account's own) and reports to the moderators.

CREATE TABLE friends (
    account_id TEXT NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
    friend_id  TEXT NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (account_id, friend_id),
    CHECK (account_id <> friend_id)
);

CREATE TABLE ignored (
    account_id TEXT NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
    ignored_id TEXT NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (account_id, ignored_id),
    CHECK (account_id <> ignored_id)
);

-- Who ignores a given sender (the chat fan-out's lookup).
CREATE INDEX ignored_by_target ON ignored (ignored_id);

CREATE TABLE reports (
    id          BIGSERIAL PRIMARY KEY,
    reporter_id TEXT NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
    reported_id TEXT NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
    reason      TEXT NOT NULL,
    detail      TEXT,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX reports_reported ON reports (reported_id, created_at);
