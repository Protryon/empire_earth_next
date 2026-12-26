import {DurableObject} from "cloudflare:workers";

// One directory per build. Only the open room summary is published.
// Expiration is independent of the room's close notification.
export class Directory extends DurableObject {
    constructor(ctx, env) {
        super(ctx, env);
        this.sql = ctx.storage.sql;
        this.sql.exec("CREATE TABLE IF NOT EXISTS games(id TEXT PRIMARY KEY, expires INTEGER, info TEXT)");
    }

    games() {
        return this.sql.exec("SELECT info FROM games WHERE expires > ? ORDER BY expires DESC LIMIT 64",
            Date.now()).toArray().map(row => JSON.parse(row.info));
    }

    async show(info, expires) {
        this.sql.exec("INSERT OR REPLACE INTO games VALUES(?, ?, ?)", info.id, expires, JSON.stringify(info));
        const alarm = await this.ctx.storage.getAlarm();
        if (alarm === null || alarm > expires) await this.ctx.storage.setAlarm(expires);
    }

    hide(id) {
        this.sql.exec("DELETE FROM games WHERE id = ?", id);
    }

    async alarm() {
        this.sql.exec("DELETE FROM games WHERE expires <= ?", Date.now());
        const {next} = this.sql.exec("SELECT MIN(expires) AS next FROM games").one();
        if (next !== null) await this.ctx.storage.setAlarm(next);
    }
}
