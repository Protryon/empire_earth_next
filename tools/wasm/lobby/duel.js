import {DurableObject} from "cloudflare:workers";
import {clean, json, validTurn, verifier} from "./protocol.js";

const TICKS = 6;
const minute = 60_000;
const send = (ws, value) => ws.send(JSON.stringify(value));
const info = ws => ws.deserializeAttachment();

function reject(ws, message) {
    send(ws, {op:"error", message});
    ws.close(1008, message);
}

// State needed after hibernation lives in SQLite and the small WebSocket
// attachments. A turn only sends messages. There are no per-turn SQL writes.
export class Duel extends DurableObject {
    constructor(ctx, env) {
        super(ctx, env);
        this.game = ctx.storage.kv.get("game");
    }

    async open({id, revision, name, player, password, scenarios}) {
        if (this.game || !scenarios.length) throw Error("Unable to host");
        const ticket = crypto.randomUUID();
        const lock = password ? await verifier(id, password) : null;
        this.game = {id, revision, name, player, lock, ticket, scenarios, scenario:scenarios[0],
            started:false, paused:false, expires:Date.now() + minute};
        this.#save();
        await this.ctx.storage.setAlarm(this.game.expires);
        return ticket;
    }

    #save() {
        this.ctx.storage.kv.put("game", this.game);
    }

    #sockets() {
        return this.ctx.getWebSockets().filter(ws => ws.readyState === WebSocket.OPEN);
    }

    #peers() {
        return this.#sockets().filter(ws => info(ws).seat >= 0);
    }

    #broadcast(value) {
        for (const peer of this.#peers()) send(peer, value);
    }

    #directory() {
        return this.env.DIRECTORY.getByName(this.game.revision);
    }

    #staging(listChanged = true) {
        const {id, name, scenario, player, lock, expires} = this.game;
        const players = [null, null];
        for (const peer of this.#peers()) {
            const data = info(peer);
            players[data.seat] = {name:data.name, ready:data.ready};
        }
        this.#broadcast({op:"room", id, name, scenario, players});
        if (!listChanged) return;
        if (players[0] && !players[1]) {
            this.ctx.waitUntil(this.#directory().show({id, name, host:player, scenario, locked:!!lock}, expires));
        } else {
            this.ctx.waitUntil(this.#directory().hide(id));
        }
    }

    async fetch(request) {
        if (request.headers.get("Upgrade")?.toLowerCase() !== "websocket") return json({error:"Upgrade required"}, 426);
        if (!this.game || this.game.started || Date.now() >= this.game.expires) return json({error:"Game closed"}, 404);
        if (this.#sockets().length >= 6) return json({error:"Busy"}, 429);
        const [client, server] = Object.values(new WebSocketPair());
        const now = Date.now();
        this.ctx.acceptWebSocket(server);
        server.serializeAttachment({seat:-1, since:now, messages:0, deadline:now + 20_000});
        const next = await this.ctx.storage.getAlarm();
        if (!next || next > now + 20_000) await this.ctx.storage.setAlarm(now + 20_000);
        return new Response(null, {status:101, webSocket:client});
    }

    async #enter(ws, msg, data) {
        const game = this.game;
        if (msg.op !== "enter" || msg.revision !== game.revision || data.checking) {
            return reject(ws, "Refresh the game before joining.");
        }
        data.checking = true;
        ws.serializeAttachment(data);
        const host = game.ticket && msg.ticket === game.ticket;
        if (!host) {
            if (msg.ticket || !clean(msg.player, 24) || !clean(msg.password, 24, true)) {
                return reject(ws, "Invalid join request.");
            }
            if (game.lock && (!msg.password || !crypto.subtle.timingSafeEqual(
                game.lock, await verifier(game.id, msg.password)))) {
                return reject(ws, "Incorrect game password.");
            }
        }
        // A password check can yield to a disconnect or a competing join.
        if (ws.readyState !== WebSocket.OPEN) return;
        const seats = this.#peers().map(peer => info(peer).seat);
        if (this.game !== game || game.started || Date.now() >= game.expires ||
            (host ? seats.length !== 0 : seats.length !== 1 || seats[0] !== 0)) {
            return reject(ws, "The game is no longer open.");
        }
        if (host) {
            game.ticket = null;
            game.expires = Date.now() + 30 * minute;
            this.#save();
        }
        const seat = host ? 0 : 1;
        let name = host ? game.player : msg.player.trim();
        if (!host && name === game.player) {
            name = name === "Player 1" ? "Player 2" : [...name].slice(0, 20).join("") + " (2)";
        }
        ws.serializeAttachment({seat, name, ready:!!host, seq:0, since:Date.now(), messages:0});
        send(ws, {op:"joined", seat});
        this.#staging();
    }

    #launch() {
        const peers = this.#peers();
        if (peers.length !== 2 || !peers.every(peer => info(peer).ready)) return;
        const game = this.game;
        game.started = true;
        game.lock = null;
        game.expires = Date.now() + 8 * 60 * minute;
        this.#save();
        this.ctx.waitUntil(this.#directory().hide(game.id));
        for (const peer of this.#sockets()) {
            if (info(peer).seat < 0) reject(peer, "Game started.");
        }
        this.#broadcast({op:"start", scenario:game.scenario, ticks:TICKS});
    }

    #turn(ws, msg, data) {
        if (!validTurn(msg) || msg.seq !== data.seq || data.pending ||
            (data.pt != null && (msg.pt > data.pt + TICKS || (!msg.result && msg.pt !== data.pt + TICKS)))) {
            return reject(ws, "Invalid turn.");
        }
        const {pt, checksum, inputs, result, seq, orders} = msg;
        data.pending = {pt, checksum, inputs, result};
        ws.serializeAttachment(data);
        // Commands may exceed the attachment limit. Both clients buffer them
        // until the relay confirms that the previous turn's state agrees.
        this.#broadcast({op:"commands", seq, seat:data.seat, orders});
        this.#release();
    }

    #release() {
        const peers = this.#peers();
        if (peers.length !== 2) return;
        const [a,b] = peers.map(info);
        if (!a.pending || !b.pending) return;
        const {pt, checksum, inputs, result} = a.pending;
        const other = b.pending;
        if (pt !== other.pt || checksum !== other.checksum || inputs !== other.inputs || a.seq !== b.seq ||
            ({"":"", Victory:"Defeat", Defeat:"Victory", Draw:"Draw"})[result] !== other.result) {
            return this.#close("The two games went out of sync.");
        }
        if (result) return this.#close("");
        if (this.game.paused) return;
        this.#broadcast({op:"advance", seq:a.seq});
        for (const [i, data] of [a,b].entries()) {
            data.pending = null;
            data.pt = pt;
            data.seq++;
            peers[i].serializeAttachment(data);
        }
    }

    async webSocketMessage(ws, text) {
        if (!this.game || typeof text !== "string" || text.length > 65_536) return reject(ws, "Invalid message.");
        const data = info(ws);
        const now = Date.now();
        if (now - data.since >= 1000) {
            data.since = now;
            data.messages = 0;
        }
        if (++data.messages > 30) return reject(ws, "Too many messages.");
        let msg;
        try { msg = JSON.parse(text); } catch { /* rejected below */ }
        if (!msg || typeof msg.op !== "string") return reject(ws, "Invalid command.");
        if (data.seat < 0) return this.#enter(ws, msg, data);
        ws.serializeAttachment(data);
        if (msg.op === "chat" && clean(msg.text, 200)) {
            if (now - (data.lastChat || 0) < 500) return;
            data.lastChat = now;
            ws.serializeAttachment(data);
            return this.#broadcast({op:"chat", seat:data.seat, name:data.name, text:msg.text.trim()});
        }
        if (this.game.started) {
            if (msg.op === "turn") return this.#turn(ws, msg, data);
            if (msg.op === "pause" && typeof msg.paused === "boolean") {
                if (msg.paused === this.game.paused || now - (data.lastPause || 0) < 300) return;
                data.lastPause = now;
                ws.serializeAttachment(data);
                this.game.paused = msg.paused;
                this.#save();
                this.#broadcast({op:"pause", paused:msg.paused, seat:data.seat});
                if (!msg.paused) this.#release();
                return;
            }
        } else {
            if (data.seat === 1 && msg.op === "ready" && typeof msg.ready === "boolean") {
                if (data.ready === msg.ready) return;
                data.ready = msg.ready;
                ws.serializeAttachment(data);
                return this.#staging(false);
            }
            if (data.seat === 0 && msg.op === "options" && this.game.scenarios.includes(msg.scenario)) {
                if (this.game.scenario === msg.scenario) return;
                this.game.scenario = msg.scenario;
                this.#save();
                for (const peer of this.#peers()) {
                    const guest = info(peer);
                    if (guest.seat === 1) peer.serializeAttachment({...guest, ready:false});
                }
                return this.#staging(this.#peers().length < 2);
            }
            if (data.seat === 0 && msg.op === "start") return this.#launch();
            if (data.seat === 0 && msg.op === "kick") {
                for (const peer of this.#peers()) {
                    if (info(peer).seat === 1) reject(peer, "The host removed you from the game.");
                }
                return;
            }
        }
        reject(ws, "Command unavailable.");
    }

    #close(message) {
        if (!this.game) return;
        const {id} = this.game;
        this.ctx.waitUntil(this.#directory().hide(id));
        this.game = null;
        this.ctx.storage.kv.delete("game");
        this.ctx.waitUntil(this.ctx.storage.deleteAlarm());
        for (const peer of this.#sockets()) {
            send(peer, message ? {op:"closed", message} : {op:"finished"});
            peer.close(1000, "Game closed");
        }
    }

    webSocketClose(ws, code, reason, clean) {
        const data = info(ws);
        if (!this.game || !data || data.seat < 0) return;
        if (!data.seat || this.game.started) return this.#close("The other player left the game.");
        this.#staging();
    }

    webSocketError(ws) {
        this.webSocketClose(ws);
    }

    async alarm() {
        if (!this.game) return;
        const now = Date.now();
        let next = this.game.expires;
        if (now >= next) return this.#close("This game has expired.");
        for (const peer of this.#sockets()) {
            const data = info(peer);
            if (data.seat >= 0) continue;
            if (now >= data.deadline) reject(peer, "Join timed out.");
            else next = Math.min(next, data.deadline);
        }
        await this.ctx.storage.setAlarm(next);
    }
}
