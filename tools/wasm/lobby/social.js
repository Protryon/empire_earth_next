import {id, json, problem, requestBody, seal, verify} from "./contract.js";

export function summary(user) {
    const {id, name, presence, room, game} = user;
    return {id, name, presence, roomId:room || undefined, gameId:game || undefined};
}

function room(db, row) {
    const {id, name, verifier, official} = row;
    const {members} = db.one("SELECT COUNT(*) members FROM people WHERE room=?", id);
    return {id, name, passwordProtected:Boolean(verifier), official:Boolean(official), members};
}

export function setRoom(db, events, user, target) {
    if (user.room === target) return;
    const presence = user.game ? user.presence : target ? "in_room" : "online";
    db.exec("UPDATE people SET room=?,presence=? WHERE id=?", target, presence, user.id);
    for (const key of [user.room, target]) {
        if (!key) continue;
        const current = room(db, db.one("SELECT * FROM rooms WHERE id=?", key));
        if (current.official || current.members) events.emit(null, {type:"room_updated", room:current});
        else {
            db.exec("DELETE FROM rooms WHERE id=?", key);
            events.emit(null, {type:"room_removed", roomId:key});
        }
    }
    events.emit(null, {type:"presence", user:summary(db.person(user.id))});
}

export function social(db, events, user, {path, method, body, query}) {
    const [area, key, action, suffix, extra] = path.split("/");
    const emit = (to, scope, roomId) => {
        const {text} = requestBody("ChatText", body);
        const line = {text, from:summary(user), scope, at:new Date().toISOString()};
        events.emit(to, {type:"chat", roomId, line});
        return json(null);
    };
    if (path === "rooms") {
        if (method === "GET") return json(db.all("SELECT * FROM rooms ORDER BY official DESC,name").map(r => room(db, r)));
        if (method === "POST") {
            const {name, password} = requestBody("CreateRoom", body);
            if (db.one("SELECT 1 FROM rooms WHERE name=? COLLATE NOCASE", name)) throw problem("name_taken");
            const entry = {id:id(), name, verifier:password ? seal(password) : null, official:0};
            db.exec("INSERT INTO rooms VALUES(?,?,?,0)", entry.id, name, entry.verifier);
            setRoom(db, events, user, entry.id);
            return json(room(db, entry), 201);
        }
    }
    if (area === "rooms" && key && !extra) {
        const current = db.one("SELECT * FROM rooms WHERE id=?", key);
        if (!current) throw problem("not_found");
        if (action === "members" && method === "POST" && !suffix) {
            const {password} = requestBody("JoinRoom", body);
            if (current.verifier && !verify(password || "", current.verifier)) throw problem("wrong_password");
            setRoom(db, events, user, key);
            return json(null);
        }
        if (action === "members" && method === "DELETE" && suffix === "me") {
            if (user.room === key) setRoom(db, events, user, null);
            return json(null);
        }
        if (current.verifier && user.room !== key) throw problem("forbidden");
        if (action === "members" && method === "GET" && !suffix) {
            return json(db.all("SELECT * FROM people WHERE room=? ORDER BY name", key).map(summary));
        }
        if (action === "messages" && method === "POST" && !suffix) {
            if (user.room !== key) throw problem("forbidden");
            return emit(db.all("SELECT id FROM people WHERE room=?", key).map(p => p.id), "room", key);
        }
    }
    if (path === "users" && method === "GET") {
        const {name} = requestBody("UserQuery", query);
        return json(db.all("SELECT * FROM people WHERE instr(lower(name),lower(?))>0 ORDER BY name LIMIT 100", name)
            .map(summary));
    }
    if (area === "users" && action === "messages" && method === "POST" && !suffix) {
        const target = db.person(key);
        if (!target || target.presence === "away") throw problem("not_found");
        return emit([user.id, key], "whisper");
    }
    if (path === "friends" && method === "GET") {
        return json(db.all("SELECT p.* FROM people p JOIN relations r ON p.id=r.target " +
            "WHERE r.owner=? AND r.kind='friends' ORDER BY name", user.id).map(summary));
    }
    if ((area === "friends" || area === "ignored") && key && !action) {
        if (key === user.id) throw problem("invalid");
        if (method === "PUT") {
            if (!db.person(key)) throw problem("not_found");
            db.exec("INSERT OR IGNORE INTO relations VALUES(?,?,?)", user.id, key, area);
            return json(null);
        }
        if (method === "DELETE") {
            db.exec("DELETE FROM relations WHERE owner=? AND target=? AND kind=?", user.id, key, area);
            return json(null);
        }
    }
    if (path === "reports" && method === "POST") {
        const {userId, reason, detail} = requestBody("Report", body);
        if (!db.person(userId)) throw problem("not_found");
        db.exec("INSERT INTO reports VALUES(?,?,?,?,?)", user.id, userId, reason, detail || null, Date.now());
        return json(null);
    }
    throw problem("not_found");
}
