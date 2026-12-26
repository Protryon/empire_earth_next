// The relay bounds the wire format. Rust validates ownership, fog and the
// game rules independently for both senders before encoding any commands.
export function json(value, status = 200) {
    return Response.json(value, {status, headers:{"Cache-Control":"no-store"}});
}

export function clean(value, max, empty = false) {
    return typeof value === "string" && (empty || value.trim().length > 0) && [...value].length <= max &&
        !/[\x00-\x1f\x7f-\x9f\u202a-\u202e\u2066-\u2069]/.test(value);
}

const fields = new Set(["kind","units","target","at","end","value","tech","queued","control"]);
const u32 = n => Number.isInteger(n) && n >= 0 && n <= 0xffffffff;
const pair = p => Array.isArray(p) && p.length === 2 && p.every(n => Number.isFinite(n) && Math.abs(n) < 65536);

function order(o) {
    return o && typeof o.kind === "string" && /^[a-z0-9-]{1,32}$/.test(o.kind) &&
        Object.keys(o).every(k => fields.has(k)) &&
        (o.units === undefined || (Array.isArray(o.units) && o.units.length <= 200 && o.units.every(u32))) &&
        (o.target == null || u32(o.target)) && (o.at === undefined || pair(o.at)) && (o.end == null || pair(o.end)) &&
        (o.value === undefined || u32(o.value)) && (o.tech === undefined || u32(o.tech)) &&
        (o.queued === undefined || typeof o.queued === "boolean") &&
        (o.control === undefined || typeof o.control === "boolean");
}

export function validTurn(msg) {
    return u32(msg.seq) && u32(msg.pt) && u32(msg.checksum) && u32(msg.inputs) &&
        ["", "Victory", "Defeat", "Draw"].includes(msg.result) &&
        Array.isArray(msg.orders) && msg.orders.length <= 64 && msg.orders.every(order);
}

export async function verifier(id, password) {
    const encode = new TextEncoder();
    const key = await crypto.subtle.importKey("raw", encode.encode(password), "PBKDF2", false, ["deriveBits"]);
    return crypto.subtle.deriveBits({name:"PBKDF2", salt:encode.encode(id), iterations:100000, hash:"SHA-256"}, key, 256);
}
