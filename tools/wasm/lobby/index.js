// The assets router serves the game. Only discovery, hosting and WebSocket
// upgrades need the Worker. Each game runs in its own Durable Object.
import {v1} from "./v1.js";
export {LobbyV1} from "./v1.js";
export {RelayV1} from "./relay.js";
import {clean, json} from "./protocol.js";
export {Duel} from "./duel.js";
export {Directory} from "./directory.js";

async function body(request) {
    let text = "";
    if (!request.body) return;
    const decoder = new TextDecoder("utf-8", {fatal:true});
    for await (const block of request.body) {
        if (block.length > 2048) return;
        text += decoder.decode(block, {stream:true});
        if (text.length > 2048) return;
    }
    return JSON.parse(text + decoder.decode());
}

export default {
    async fetch(request, env) {
        const url = new URL(request.url);
        if (url.pathname.startsWith("/v1/")) return v1(request, env, url);
        if (!url.pathname.startsWith("/api/")) return env.ASSETS.fetch(request);
        const room = url.pathname.match(/^\/api\/rooms\/([0-9a-f]{32})$/);
        if (!room && url.pathname !== "/api/rooms") return json({error:"Not found"}, 404);
        if (room || request.method !== "GET") {
            if (request.headers.get("Origin") !== url.origin) return json({error:"Wrong origin"}, 403);
        }
        const client = request.headers.get("CF-Connecting-IP") || "local";
        const key = (room ? "join:" : request.method + ":") + client;
        if (!(await env.REQUESTS.limit({key})).success) return json({error:"Please try again in a moment."}, 429);
        if (room) {
            if (request.method !== "GET" || request.headers.get("Upgrade")?.toLowerCase() !== "websocket") {
                return json({error:"WebSocket required"}, 426);
            }
            return env.DUELS.getByName(room[1]).fetch(request);
        }
        if (request.method !== "GET" && request.method !== "POST") return json({error:"Method not allowed"}, 405);
        // Use the catalog from this deployment. An old tab cannot mix game versions.
        const catalog = await env.ASSETS.fetch(new URL("/match.json", url));
        if (!catalog.ok) return json({error:"Game catalog unavailable"}, 503);
        const {revision, duels} = await catalog.json();
        if (request.method === "GET") {
            return json({revision, games:await env.DIRECTORY.getByName(revision).games()});
        }
        const input = await body(request).catch(() => null);
        if (!input || !clean(input.name, 32) || !clean(input.player, 24) || !clean(input.password, 24, true)) {
            return json({error:"Check your player name, game name and password."}, 400);
        }
        if (input.revision !== revision) return json({error:"The game was updated. Refresh this page."}, 409);
        if (!(await env.HOSTING.limit({key:client})).success) return json({error:"Please wait before hosting again."}, 429);
        const id = crypto.randomUUID().replaceAll("-", "");
        const ticket = await env.DUELS.getByName(id).open({
            id, revision, name:input.name.trim(), player:input.player.trim(), password:input.password,
            scenarios:duels.map(d => d.key),
        });
        return json({id, ticket}, 201);
    },
};
