// One scenario or save per host. The desktop uploader addresses it by SHA-256.
// Split blobs so a maximum-size game never needs one large SQLite record.
import {digest, json, problem} from "./contract.js";
const chunkSize = 512 * 1024;
export const maxFile = 16 * 1024 * 1024;

export function release(db, game) {
    const row = db.one("SELECT hash FROM uploads WHERE game=?", game);
    if (!row) return;
    db.exec("DELETE FROM uploads WHERE game=?", game);
    if (!db.one("SELECT 1 FROM uploads WHERE hash=?", row.hash)) db.exec("DELETE FROM chunks WHERE hash=?", row.hash);
}

export async function upload(db, user, hash, game, bytes) {
    if (!game || !db.one("SELECT 1 FROM games WHERE id=? AND host=?", game, user.id)) throw problem("forbidden");
    if (await digest(bytes) !== hash) throw problem("invalid");
    return db.transaction(() => {
        if (!db.one("SELECT 1 FROM games WHERE id=? AND host=?", game, user.id)) throw problem("forbidden");
        if (db.one("SELECT COALESCE(SUM(size),0) used FROM uploads WHERE game<>?", game).used + bytes.length >
            384 * 1024 * 1024) throw problem("too_large");
        release(db, game);
        if (!db.one("SELECT 1 FROM uploads WHERE hash=?", hash)) {
            for (let at = 0; at < bytes.length; at += chunkSize) {
                db.exec("INSERT INTO chunks VALUES(?,?,?)", hash, at / chunkSize, bytes.slice(at, at + chunkSize).buffer);
            }
        }
        db.exec("INSERT INTO uploads VALUES(?,?,?)", game, hash, bytes.length);
        return json(null, 201);
    });
}

function rangeFor(range, size) {
    if (!range) return [0, size];
    const match = /^bytes=(\d*)-(\d*)$/.exec(range);
    if (match && (match[1] || match[2])) {
        const start = match[1] ? Number(match[1]) : Math.max(0, size - Number(match[2]));
        const stop = match[1] && match[2] ? Math.min(size, Number(match[2]) + 1) : size;
        if (start < stop) return [start, stop];
    }
    throw new Response(null, {status:416, headers:{"Content-Range":"bytes */" + size}});
}

export function download(db, request, user, hash, mark) {
    const file = db.one("SELECT size FROM uploads WHERE hash=?", hash);
    if (!file) throw problem("not_found");
    const {size} = file;
    const headers = {"Content-Type":"application/octet-stream", "Cache-Control":"no-store",
        "X-Content-Type-Options":"nosniff", "Content-Length":String(size), "Accept-Ranges":"bytes"};
    if (request.method === "HEAD") return new Response(null, {headers});
    if (request.method !== "GET") throw problem("not_found");
    if (!user.game || !db.one("SELECT 1 FROM games WHERE id=? AND (host=? OR file=?)", user.game, user.id, hash)) {
        throw problem("forbidden");
    }
    const range = request.headers.get("Range");
    const [start, stop] = rangeFor(range, size);
    if (range) {
        headers["Content-Range"] = "bytes " + start + "-" + (stop - 1) + "/" + size;
        headers["Content-Length"] = String(stop - start);
    }
    const data = new Uint8Array(stop - start);
    for (let at = Math.floor(start / chunkSize) * chunkSize; at < stop; at += chunkSize) {
        const part = db.one("SELECT data FROM chunks WHERE hash=? AND seq=?", hash, at / chunkSize);
        data.set(new Uint8Array(part.data).subarray(Math.max(0, start - at), stop - at), Math.max(0, at - start));
    }
    if (stop === size) mark();
    return new Response(data, {status:range ? 206 : 200, headers});
}
