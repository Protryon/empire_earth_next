import {DurableObject} from "cloudflare:workers";
import {control, destination, problem} from "./contract.js";

const get = socket => socket.deserializeAttachment();
const active = socket => socket.readyState === WebSocket.OPEN;
const interval = 15_000;

// One object per launch. A redeemed ticket determines the peer. The relay
// sees the channel and addressed peer, never interprets game or file bytes.
export class RelayV1 extends DurableObject {
    #find(peer) {
        return this.ctx.getWebSockets(String(peer)).find(active);
    }

    #opposite(peer, action) {
        for (const socket of this.ctx.getWebSockets()) {
            if (!active(socket)) continue;
            const other = get(socket).peer;
            if ((peer === 0) !== (other === 0)) action(socket, other);
        }
    }

    async fetch(request) {
        // The front Worker constructs this request after spending the ticket.
        const peer = Number(request.headers.get("X-Relay-Peer"));
        if (!request.headers.has("X-Relay-Peer") || !Number.isInteger(peer) || peer < 0 || peer >= 16 ||
            this.#find(peer) || this.ctx.storage.kv.get("ended")) return problem("forbidden");
        const [client, socket] = Object.values(new WebSocketPair());
        this.ctx.acceptWebSocket(socket, [String(peer)]);
        socket.serializeAttachment({peer, last:Date.now()});
        this.#opposite(peer, (other, number) => {
            other.send(control(peer, "join"));
            socket.send(control(number, "join"));
        });
        if (!await this.ctx.storage.getAlarm()) await this.ctx.storage.setAlarm(Date.now() + interval);
        return new Response(null, {status:101, webSocket:client});
    }

    webSocketMessage(socket, data) {
        if (!active(socket)) return;
        if (typeof data === "string" || data.byteLength > 65539) {
            return this.#remove(socket, 1008, "Expected a v1 binary frame");
        }
        const {peer, last} = get(socket);
        const bytes = new Uint8Array(data);
        const to = destination(peer, bytes);
        if (to === -2) return this.#remove(socket, 1008, "Invalid relay frame");
        if (Date.now() - last >= 1000) socket.serializeAttachment({peer, last:Date.now()});
        if (to === -1) return;
        if (to >= 65536) {
            const other = this.#find(to - 65536);
            if (other) this.#remove(other, 1000, "Host disconnected peer");
            return;
        }
        if (peer !== 0) {
            // Exactly as in RelayLink::deliver, clients address only the host.
            new DataView(data).setUint16(1, peer);
        }
        const target = this.#find(to);
        if (target) target.send(data);
    }

    #remove(socket, code, reason) {
        const state = get(socket);
        if (!state || state.removed) return;
        socket.serializeAttachment({...state, removed:true});
        this.#opposite(state.peer, other => other.send(control(state.peer, "leave")));
        socket.close(code, reason);
    }

    webSocketClose(socket) {
        this.#remove(socket, 1000, "Disconnected");
    }

    webSocketError(socket) {
        this.#remove(socket, 1011, "Connection lost");
    }

    async finish() {
        this.ctx.storage.kv.put("ended", true);
        for (const socket of this.ctx.getWebSockets().filter(active)) this.#remove(socket, 1000, "Game ended");
        await this.ctx.storage.setAlarm(Date.now() + 120_000);
    }

    async alarm() {
        if (this.ctx.storage.kv.get("ended")) return this.ctx.storage.deleteAll();
        let again = false;
        for (const socket of this.ctx.getWebSockets().filter(active)) {
            const {last, peer} = get(socket);
            if (Date.now() - last >= 45_000) this.#remove(socket, 1000, "Timed out");
            else {
                socket.send(control(peer, "keep"));
                again = true;
            }
        }
        if (again) await this.ctx.storage.setAlarm(Date.now() + interval);
    }
}
