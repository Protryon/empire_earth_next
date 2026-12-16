-- Email is required on every account and unique without regard to case; with mail (SMTP), the server verifies it
-- and sends password resets by one-use tokens. (The lobby has no deployment yet: a database with accounts lacking
-- an email must give them one before this runs.)

ALTER TABLE accounts ALTER COLUMN email SET NOT NULL;
ALTER TABLE accounts ADD COLUMN email_verified BOOLEAN NOT NULL DEFAULT false;

CREATE UNIQUE INDEX accounts_email_key ON accounts (lower(email));

-- A mailed token is an opaque secret; only its SHA-256 is kept. `email` is the address it was sent to: a
-- verification counts only while the account still has that address. Spending a token deletes it.
CREATE TABLE mail_tokens (
    token_hash BYTEA PRIMARY KEY,
    account_id TEXT NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
    purpose    TEXT NOT NULL CHECK (purpose IN ('verify_email', 'reset_password')),
    email      TEXT NOT NULL,
    expires_at TIMESTAMPTZ NOT NULL
);

CREATE INDEX mail_tokens_account ON mail_tokens (account_id, purpose);
