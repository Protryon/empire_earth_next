// The same Rust types, staging rules and binary frame codec as the lobby
// server. The generated code and the compiled WebAssembly stay on the Worker.
import rules from "./generated/edge_bg.wasm";
import {initSync, decode, derive_key, games} from "./generated/edge.js";
export {control, destination} from "./generated/edge.js";
initSync({module:rules});

export function json(body, status = body == null ? 204 : 200) {
    const headers = {"Cache-Control":"no-store", "X-Content-Type-Options":"nosniff"};
    return body == null ? new Response(null, {status, headers}) : Response.json(body, {status, headers});
}

function result(raw) {
    const value = JSON.parse(raw);
    if (value.fault) throw Error("Lobby state unavailable");
    if (value.error) throw refusal(value.error);
    return value;
}

export const requestBody = (type, input) => result(decode(type, JSON.stringify(input))).body;
export const operate = input => result(games(JSON.stringify(input)));

function refusal(problem) {
    return Response.json(problem, {
        status:problem.status,
        headers:{"Content-Type":"application/problem+json", "Cache-Control":"no-store"},
    });
}

export function problem(code) {
    return refusal(requestBody("Problem", code));
}

export const id = () => crypto.randomUUID().replaceAll("-", "");
const hex = bytes => Array.from(bytes, b => b.toString(16).padStart(2, "0")).join("");
const unhex = text => Uint8Array.from(text.match(/../g), pair => Number.parseInt(pair, 16));
const random = count => crypto.getRandomValues(new Uint8Array(count));

export async function digest(input) {
    return hex(new Uint8Array(await crypto.subtle.digest("SHA-256", input)));
}

export const fingerprint = text => digest(new TextEncoder().encode(text));

export async function token() {
    const value = hex(random(32));
    return {value, hash:await fingerprint(value)};
}

// Only these versioned verifiers, never passwords, go to SQLite.
function derive(password, salt) {
    if (typeof password !== "string" || password.length > 512) throw problem("invalid");
    const key = derive_key(password, salt);
    if (key.length !== 32) throw Error("Failed to derive key");
    return key;
}

export function seal(password) {
    const salt = random(16);
    return "a2id1:" + hex(salt) + ":" + hex(derive(password, salt));
}

export function verify(password, stored) {
    // An unknown name incurs the same cost as a wrong password.
    const [version, salt, key] = stored ? stored.split(":") : ["", "00".repeat(16), "00".repeat(32)];
    const valid = crypto.subtle.timingSafeEqual(derive(password, unhex(salt)), unhex(key));
    return version === "a2id1" && valid;
}

export async function read(request, limit) {
    if (+request.headers.get("Content-Length") > limit) throw problem("too_large");
    const chunks = [];
    let size = 0;
    for await (const chunk of request.body || []) {
        size += chunk.byteLength;
        if (size > limit) throw problem("too_large");
        chunks.push(chunk);
    }
    if (chunks.length === 1) return chunks[0];
    const data = new Uint8Array(size);
    let offset = 0;
    for (const chunk of chunks) {
        data.set(chunk, offset);
        offset += chunk.length;
    }
    return data;
}

export async function input(request) {
    const bytes = await read(request, 16 * 1024);
    if (!bytes.length) return {};
    try {
        const value = JSON.parse(new TextDecoder("utf-8", {fatal:true}).decode(bytes));
        if (value && typeof value === "object" && !Array.isArray(value)) return value;
    } catch { /* respond with a v1 problem without echoing the request */ }
    throw problem("invalid");
}
