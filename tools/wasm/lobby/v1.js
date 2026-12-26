import {DurableObject} from "cloudflare:workers";
import * as accounts from "./accounts.js";
import {fingerprint, input, json, problem, read} from "./contract.js";
import {database} from "./store.js";
import {Events} from "./events.js";
import {download, maxFile, upload} from "./files.js";
import {change, launchSecrets} from "./games.js";
import {setRoom, social, summary} from "./social.js";

const minute = 60_000;
const info = {name:"Empire Earth Next", apiVersion:"1", minClientVersion:"0.1.0", passwordResetByEmail:false, guestLogin:true};
const short = new Set(["accounts", "guests", "games", "rooms", "session"]);
const mail = new Set(["email-verifications", "password-resets", "password-resets/confirmations",
    "accounts/me/verification-mail"]);

export async function v1(request, env, url) {
    const path = url.pathname.slice(4);
    if (request.headers.has("Origin") && request.headers.get("Origin") !== url.origin) return problem("forbidden");
    if (request.method === "GET" && path === "info") return json(info);
    if (!["GET", "PUT", "POST", "PATCH", "DELETE", "HEAD"].includes(request.method)) return problem("not_found");
    const ip = request.headers.get("CF-Connecting-IP") ?? "local";
    const costly = (request.method === "POST" && short.has(path)) ||
        (path === "accounts/me" && request.method !== "GET");
    const limiter = costly ? env.HOSTING : env.REQUESTS;
    if (!(await limiter.limit({key:"v1:" + (costly ? path + ":" : "") + ip})).success) return problem("rate_limited");
    const lobby = env.LOBBY.getByName("v1");
    const match = /^games\/([a-zA-Z0-9_-]{8,32})\/relay$/.exec(path);
    if (!match) return lobby.fetch(request);
    if (request.method !== "GET" || request.headers.get("Upgrade")?.toLowerCase() !== "websocket") {
        return new Response(null, {status:426});
    }
    const ticket = url.searchParams.get("ticket");
    if (!ticket || !/^[a-f0-9]{64}$/.test(ticket)) return problem("unauthorized");
    const peer = await lobby.redeem(match[1], await fingerprint(ticket));
    if (peer === -1) return problem("unauthorized");
    if (peer === -2) return new Response(null, {status:410});
    // Do not forward any client-supplied identity header, bearer or URL.
    return env.RELAYS.getByName(match[1]).fetch("https://relay.internal/", {
        headers:{Upgrade:"websocket", "X-Relay-Peer":String(peer)},
    });
}

// A common directory serializes game changes, just as the lobby server holds
// one lock while publishing its outbox. Game traffic never passes through it.
export class LobbyV1 extends DurableObject {
    constructor(ctx, env) {
        super(ctx, env);
        this.db = database(ctx.storage);
        this.events = new Events(this.db);
    }

    redeem(game, hash) {
        const grant = this.db.one("SELECT * FROM tickets WHERE game=? AND hash=?", game, hash);
        if (!grant) return -1;
        this.db.exec("DELETE FROM tickets WHERE hash=?", hash);
        if (grant.expires <= Date.now() || this.db.person(grant.person)?.game !== game) return -2;
        return grant.peer;
    }

    #game(user, call) {
        return change(this.db, this.events, user, call, game => {
            this.ctx.waitUntil(this.env.RELAYS.getByName(game).finish());
        });
    }

    #end(user, remove = false, signOut = true) {
        const {db, events} = this;
        if (user.game) this.#game(user, {method:"DISCONNECT", path:"games"});
        if (user.room) setRoom(db, events, db.person(user.id), null);
        if (signOut || !user.email) {
            db.exec("DELETE FROM sessions WHERE person=?", user.id);
            events.end(user.id);
        }
        if (remove || !user.email) {
            db.exec("DELETE FROM relations WHERE owner=? OR target=?", user.id, user.id);
            db.exec("DELETE FROM people WHERE id=?", user.id);
        } else db.exec("UPDATE people SET presence='away' WHERE id=?", user.id);
        events.emit(null, {type:"presence", user:{id:user.id, name:user.name, presence:"away"}});
    }

    async alarm() {
        const {db, events} = this;
        const now = Date.now();
        db.exec("DELETE FROM tickets WHERE expires<=?", now);
        db.exec("DELETE FROM sessions WHERE renew<=?", now);
        const online = db.all("SELECT * FROM people WHERE presence<>'away' OR email IS NULL");
        for (const user of online) {
            if (!events.active(user.id) && user.seen < now - (user.presence === "in_game" ? 3 * minute : minute)) {
                this.#end(user, false, false);
            }
        }
        const next = db.one("SELECT MIN(renew) due FROM sessions").due;
        if (online.length) await this.ctx.storage.setAlarm(now + minute);
        else if (next) await this.ctx.storage.setAlarm(next);
    }

    async #route(request) {
        const {db, events} = this;
        const url = new URL(request.url);
        const path = url.pathname.slice(4);
        const method = request.method;
        const query = Object.fromEntries(url.searchParams);
        const file = /^files\/([a-f0-9]{64})$/.exec(path);
        const launch = method === "POST" && /^games\/[a-zA-Z0-9_-]{8,32}\/launch$/.test(path);
        const alarm = await this.ctx.storage.getAlarm();
        if (!alarm || alarm > Date.now() + minute) await this.ctx.storage.setAlarm(Date.now() + minute);
        if (mail.has(path) && method === "POST") throw problem("mail_unavailable");
        const body = file ? null : await input(request);
        if (method === "POST") {
            if (path === "accounts") return accounts.create(db, body);
            if (path === "session") return accounts.signIn(db, body);
            if (path === "guests") return accounts.guest(db, body);
        }
        if (file && method === "PUT") {
            // Reject unauthorized uploads before buffering. Recheck after reading.
            await accounts.authenticate(db, request);
            const data = await read(request, maxFile);
            return upload(db, await accounts.authenticate(db, request), file[1], query.gameId, data);
        }
        const secrets = launch ? await launchSecrets() : undefined;
        const user = await accounts.authenticate(db, request);
        const call = {path, method, query, body, origin:url.origin, secrets};
        if (path === "accounts/me") return accounts.me(db, method, user, body, this.#end.bind(this));
        if (path === "session" && method === "DELETE") {
            this.#end(user);
            return json(null);
        }
        if (user.presence === "away" || user.seen < Date.now() - 30_000) {
            const entering = user.presence === "away";
            if (entering) user.presence = "online";
            db.exec("UPDATE people SET seen=?,presence=? WHERE id=?", Date.now(), user.presence, user.id);
            if (entering) events.emit(null, {type:"presence", user:summary(user)});
        }
        if (path === "events" && method === "GET") return events.listen(user.id, request.headers.get("Last-Event-ID"));
        if (file) return download(db, request, user, file[1], () => this.#game(user, {method:"FETCHED", path}));
        if (path === "games" || path.startsWith("games/")) return this.#game(user, call);
        return social(db, events, user, call);
    }

    async fetch(request) {
        try { return await this.#route(request); }
        catch (error) {
            if (error instanceof Response) return error;
            // A URL, input, SQLite error or secret must never reach the log.
            console.error("Lobby request failed", error.name);
            return new Response(null, {status:500});
        }
    }
}
