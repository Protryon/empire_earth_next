import {id, json, operate, problem, requestBody, seal, token, verify} from "./contract.js";
import {release} from "./files.js";
import {summary} from "./social.js";

// Prepare the single-use secrets before reading the transaction's room state.
export async function launchSecrets() {
    return Promise.all(Array.from({length:16}, token));
}

function apply(db, user, {method, path, body, query, origin, secrets}) {
    const now = Math.floor(Date.now() / 1000);
    const list = method === "GET" && path === "games";
    const hosting = method === "POST" && path === "games";
    const key = path.split("/")[1] ?? "";
    const rows = list ? db.all("SELECT snapshot FROM games") :
        db.all("SELECT * FROM games WHERE id=? OR id=?", key, user.game);
    const games = rows.map(row => JSON.parse(row.snapshot));
    const current = rows.find(row => row.id === key);
    const call = {member:{id:user.id, name:user.name}, games, now, method, path, body, query};
    let verifier = null;
    if (hosting) {
        const create = requestBody("CreateGame", body);
        if (games.length === 0 && db.one("SELECT COUNT(*) count FROM games").count >= 128) throw problem("rate_limited");
        call.id = id();
        verifier = create.password ? seal(create.password) : null;
    }
    if (method === "POST" && path.endsWith("/players") && current?.verifier) {
        call.passwordOk = verify(body.password ?? "", current.verifier);
    }
    if (secrets) {
        call.relay = origin.replace(/^http/, "ws") + "/v1/games/" + key + "/relay";
        call.tickets = secrets.map(t => t.value);
        call.fileStored = !!current?.file && !!db.one("SELECT 1 FROM uploads WHERE hash=?", current.file);
    }
    const result = operate(call);
    for (const key of result.deleted ?? []) {
        db.exec("DELETE FROM games WHERE id=?", key);
        db.exec("DELETE FROM tickets WHERE game=?", key);
        release(db, key);
    }
    for (const game of result.changed ?? []) {
        const snapshot = JSON.stringify(game);
        if (snapshot.length > 96 * 1024) throw problem("too_large");
        db.exec("INSERT INTO games VALUES(?,?,?,?,?) ON CONFLICT(id) DO UPDATE SET " +
            "snapshot=excluded.snapshot,file=excluded.file", game.id, game.host.id, verifier, snapshot, game.settings.file ?? null);
    }
    for (const [person, state, game] of result.places ?? []) {
        db.exec("UPDATE people SET game=?,presence=CASE WHEN ? IS NULL AND room IS NOT NULL THEN 'in_room' ELSE ? END " +
            "WHERE id=?", game, game, state, person);
        if (!game) db.exec("DELETE FROM tickets WHERE person=?", person);
    }
    for (const [to, event] of result.events ?? []) {
        if (event.type !== "launch") continue;
        const {gameId, peer} = event.launch;
        db.exec("INSERT INTO tickets VALUES(?,?,?,?,?)", secrets[peer].hash, gameId, to[0], peer, Date.now() + 120_000);
    }
    const status = hosting ? 201 : secrets ? 202 : undefined;
    return {result, response:json(result.body, status)};
}

export function change(db, events, user, call, finish) {
    const {result, response} = db.transaction(() => apply(db, user, call));
    // Publish only committed changes, in the exact order of the Rust outbox.
    for (const [to, event] of result.events ?? []) events.emit(to, event);
    for (const [key] of result.places ?? []) {
        const current = db.person(key);
        if (current) events.emit(null, {type:"presence", user:summary(current)});
    }
    for (const key of result.deleted ?? []) finish(key);
    return response;
}
