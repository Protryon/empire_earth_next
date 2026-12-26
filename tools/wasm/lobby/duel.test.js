import {env, exports} from "cloudflare:workers";
import {runDurableObjectAlarm, runInDurableObject} from "cloudflare:test";
import {describe, it, expect} from "vitest";
import {validTurn} from "./protocol.js";

const origin = "https://lobby.example";
const url = origin + "/api/rooms";
const list = async () => (await exports.default.fetch(url)).json();
const post = (game, site = origin) => exports.default.fetch(url, {
    method:"POST", headers:{Origin:site, "Content-Type":"application/json"}, body:JSON.stringify(game),
});
async function create(password = "") {
    const {revision} = await list();
    const res = await post({revision, name:"Challenge", player:"Ada", password});
    expect(res.status).toBe(201);
    const {id, ticket} = await res.json();
    return {id, ticket, revision};
}

async function open(id, msg) {
    const reply = await exports.default.fetch(url + "/" + id, {headers:{Upgrade:"websocket", Origin:origin}});
    expect(reply.status).toBe(101);
    const ws = reply.webSocket;
    const queue = [], waiting = [];
    ws.addEventListener("message", event => {
        const data = JSON.parse(event.data);
        if (waiting.length) waiting.shift()(data);
        else queue.push(data);
    });
    ws.accept();
    const send = data => ws.send(JSON.stringify(data));
    const take = async op => {
        const message = queue.length ? queue.shift() : await new Promise(resolve => waiting.push(resolve));
        expect(message.op).toBe(op);
        return message;
    };
    send({op:"enter", ...msg});
    return {ws, send, take};
}

async function pair(password = "") {
    const {id, ticket, revision} = await create(password);
    const host = await open(id, {ticket, revision});
    expect(await host.take("joined")).toMatchObject({seat:0});
    expect((await host.take("room")).players[1]).toBeNull();
    await expect.poll(async () => (await list()).games.some(g => g.id === id)).toBe(true);
    const summary = (await list()).games.find(g => g.id === id);
    expect(summary).toEqual({id, name:"Challenge", host:"Ada", locked:Boolean(password), scenario:"duel-valley-0"});
    if (password) {
        const blocked = await open(id, {revision, player:"Guest", password:"wrong"});
        expect((await blocked.take("error")).message).toMatch(/password/);
    }
    const guest = await open(id, {revision, player:"Grace", password});
    expect((await guest.take("joined")).seat).toBe(1);
    const both = async op => {
        const [a, b] = await Promise.all([host.take(op), guest.take(op)]);
        expect(a).toEqual(b);
        return a;
    };
    const room = await both("room");
    expect(room.players[1]).toEqual({name:"Grace", ready:false});
    await expect.poll(async () => (await list()).games.some(g => g.id === id)).toBe(false);
    const ready = async () => {
        guest.send({op:"ready", ready:true});
        expect((await both("room")).players[1].ready).toBe(true);
    };
    const launch = async () => {
        await ready();
        host.send({op:"start"});
        expect((await both("start")).ticks).toBe(6);
    };
    return {id, host, guest, both, ready, launch};
}

const turn = {op:"turn", seq:0, pt:28, inputs:0, checksum:123, orders:[], result:""};

describe("Cloudflare game rooms", () => {
    it("refuses foreign origins, stale builds, invalid names and unknown order fields", async () => {
        expect((await post({}, "https://outside.invalid")).status).toBe(403);
        expect((await post({revision:"old", name:"Game", player:"Ada", password:""})).status).toBe(409);
        expect((await post({name:"\n", player:"Ada", password:""})).status).toBe(400);
        expect(validTurn({...turn, orders:[{kind:"move", units:[1], at:[2,3]}]})).toBe(true);
        for (const bad of [{kind:"move", slot:0}, {kind:"resign", units:[-1]}, {kind:"move", at:["3",4]}]) {
            expect(validTurn({...turn, orders:[bad]})).toBe(false);
        }
    });

    it("keeps seats private, clears ready on a map change and releases matching turns in lockstep", async () => {
        const {host, guest, both, ready, launch} = await pair("my game");
        guest.send({op:"chat", text:"hello", name:"Ada"});
        expect(await both("chat")).toMatchObject({name:"Grace", seat:1, text:"hello"});
        await ready();
        host.send({op:"options", scenario:"duel-isles-6"});
        const room = await both("room");
        expect(room.scenario).toBe("duel-isles-6");
        expect(room.players[1].ready).toBe(false);
        await launch();
        guest.send({op:"pause", paused:true});
        expect((await both("pause")).paused).toBe(true);
        guest.send({...turn, seat:0, orders:[{kind:"move", units:[2], at:[7,8]}]});
        expect((await both("commands")).seat).toBe(1);
        host.send(turn);
        expect((await both("commands")).seat).toBe(0);
        host.send({op:"pause", paused:false});
        expect((await both("pause")).paused).toBe(false);
        expect(await both("advance")).toEqual({op:"advance", seq:0});
        host.send({...turn, seq:1, pt:34, result:"Victory"});
        await both("commands");
        guest.send({...turn, seq:1, pt:34, result:"Defeat"});
        await both("commands");
        await both("finished");
    });

    it("stops at a divergent checksum", async () => {
        const {host, guest, both, launch} = await pair();
        await launch();
        host.send(turn);
        guest.send({...turn, checksum:321});
        await both("commands");
        await both("commands");
        expect((await both("closed")).message).toMatch(/sync/);
    });

    it("protects the host seat, reopens after a guest leaves and removes dissolved rooms", async () => {
        const {id, host, guest} = await pair();
        guest.send({op:"start"});
        expect((await guest.take("error")).message).toMatch(/unavailable/);
        guest.ws.close();
        expect((await host.take("room")).players[1]).toBeNull();
        await expect.poll(async () => (await list()).games.some(g => g.id === id)).toBe(true);
        host.ws.close();
        await expect.poll(async () => (await list()).games.some(g => g.id === id)).toBe(false);
    });

    it("expires abandoned reservations without touching another room", async () => {
        const a = await create(), b = await create();
        const stub = env.DUELS.getByName(a.id);
        await runInDurableObject(stub, instance => { instance.game.expires = Date.now() - 1; });
        expect(await runDurableObjectAlarm(stub)).toBe(true);
        const exists = id => runInDurableObject(env.DUELS.getByName(id), (_, state) => !!state.storage.kv.get("game"));
        expect(await exists(a.id)).toBe(false);
        expect(await exists(b.id)).toBe(true);
    });
});
