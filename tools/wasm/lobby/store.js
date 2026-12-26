// SQLite is the durability boundary for active rooms and credentials. Secrets
// have only Argon2 verifiers (passwords) or SHA-256 fingerprints (random tokens).
export function database(storage) {
    const exec = (query, ...args) => storage.sql.exec(query, ...args);
    exec(`
        CREATE TABLE IF NOT EXISTS people (
            id TEXT PRIMARY KEY, name TEXT UNIQUE COLLATE NOCASE NOT NULL, created TEXT NOT NULL,
            email TEXT UNIQUE COLLATE NOCASE, verifier TEXT,
            room TEXT, game TEXT, presence TEXT NOT NULL DEFAULT 'away', seen INTEGER NOT NULL
        );
        CREATE INDEX IF NOT EXISTS by_room ON people(room);
        CREATE INDEX IF NOT EXISTS by_game ON people(game);
        CREATE TABLE IF NOT EXISTS sessions (
            access TEXT PRIMARY KEY, refresh TEXT UNIQUE, person TEXT NOT NULL, expires INTEGER NOT NULL, renew INTEGER NOT NULL
        );
        CREATE INDEX IF NOT EXISTS by_person ON sessions(person);
        CREATE TABLE IF NOT EXISTS rooms (id TEXT PRIMARY KEY, name TEXT NOT NULL, verifier TEXT, official INTEGER NOT NULL);
        INSERT OR IGNORE INTO rooms VALUES ('mainroom', 'Empire Earth', NULL, 1);
        CREATE TABLE IF NOT EXISTS relations (
            owner TEXT NOT NULL, target TEXT NOT NULL, kind TEXT NOT NULL, PRIMARY KEY(owner,target,kind)
        );
        CREATE TABLE IF NOT EXISTS reports (
            owner TEXT NOT NULL, target TEXT NOT NULL, reason TEXT NOT NULL, detail TEXT, created INTEGER NOT NULL
        );
        CREATE TABLE IF NOT EXISTS games (
            id TEXT PRIMARY KEY, host TEXT NOT NULL, verifier TEXT, snapshot TEXT NOT NULL, file TEXT
        );
        CREATE TABLE IF NOT EXISTS tickets (
            hash TEXT PRIMARY KEY, game TEXT NOT NULL, person TEXT NOT NULL, peer INTEGER NOT NULL, expires INTEGER NOT NULL
        );
        CREATE INDEX IF NOT EXISTS by_launch ON tickets(game);
        CREATE TABLE IF NOT EXISTS uploads (
            game TEXT PRIMARY KEY, hash TEXT NOT NULL, size INTEGER NOT NULL
        );
        CREATE INDEX IF NOT EXISTS by_hash ON uploads(hash);
        CREATE TABLE IF NOT EXISTS chunks (
            hash TEXT NOT NULL, seq INTEGER NOT NULL, data BLOB NOT NULL, PRIMARY KEY(hash,seq)
        );
    `);
    const one = (...args) => exec(...args).toArray()[0];
    return {
        exec, one, all:(...args) => exec(...args).toArray(),
        person:key => one("SELECT * FROM people WHERE id=?", key),
        transaction:callback => storage.transactionSync(callback),
    };
}
