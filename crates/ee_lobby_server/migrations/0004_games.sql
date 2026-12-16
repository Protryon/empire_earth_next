-- Games: the files games use (scenarios, saved games). Games and staging live in memory; the files themselves are on
-- disk under the configured directory, named by their SHA-256.

CREATE TABLE files (
    sha256      TEXT PRIMARY KEY,
    size        BIGINT NOT NULL,
    uploaded_by TEXT REFERENCES accounts (id) ON DELETE SET NULL,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- The games a file was uploaded for: a file lives as long as a game uses it.
CREATE TABLE file_games (
    sha256  TEXT NOT NULL REFERENCES files (sha256) ON DELETE CASCADE,
    game_id TEXT NOT NULL,
    PRIMARY KEY (sha256, game_id)
);

CREATE INDEX file_games_game ON file_games (game_id);
