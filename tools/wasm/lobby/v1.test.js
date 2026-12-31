import {env, exports} from "cloudflare:workers";
import {runDurableObjectAlarm, runInDurableObject} from "cloudflare:test";
import {describe, it, expect} from "vitest";

const root = "https://play.example/v1/";
const identity = {build:"test", data:"same"};
const create = {name:"Duel", maxPlayers:2, identity, settings:{startEpoch:0}};
const call = (user, method, path, data, headers = {}) => exports.default.fetch(root + path, {
    method, headers:{"Content-Type":"application/json", ...user ? {Authorization:"Bearer " + user.accessToken} : {}, ...headers},
    body:data ? JSON.stringify(data) : undefined,
});

async function player(name) {
    const r = await call(null, "POST", "accounts", {
        name, email:name + "@example.invalid", password:"test-password-02", acceptTermsVersion:0,
    });
    expect(r.status).toBe(201);
    const {accessToken,account} = await r.json();
    return {...account, accessToken};
}

async function expectCode(response, status, code) {
    const r = await response;
    expect(r.status).toBe(status);
    expect(r.headers.get("content-type")).toContain("application/problem+json");
    expect(await r.json()).toMatchObject({status, code});
}

async function stream(person, last) {
    const res = await call(person, "GET", "events", null, last ? {"Last-Event-ID":last} : {});
    expect(res.headers.get("content-type")).toContain("text/event-stream");
    const reader = res.body.getReader();
    const decoder = new TextDecoder();
    let text = "";
    const next = async (type, forbidden = []) => {
        for (;;) {
            const end = text.indexOf("\n\n");
            if (end < 0) {
                const {value, done} = await reader.read();
                if (done) throw Error("Event stream closed");
                text += decoder.decode(value, {stream:true});
                continue;
            }
            const record = Object.fromEntries(text.slice(0, end).split("\n").map(line => {
                const split = line.indexOf(": ");
                return [line.slice(0, split), line.slice(split + 2)];
            }));
            text = text.slice(end + 2);
            if (record.event) expect(forbidden).not.toContain(record.event);
            if (record.event === type) return {...JSON.parse(record.data), seq:record.id};
        }
    };
    return {next, close:() => reader.cancel()};
}

describe("Desktop v1 contract", () => {
    it("accepts a full sixteen-seat room and keeps the seventeenth seat out of range", async () => {
        const host = await (await call(null,"POST","guests",{name:"FullHost"})).json();
        const first = await (await call(host,"POST","games",{...create,maxPlayers:16})).json();
        expect(first.game.maxPlayers).toBe(16);
        const path = "games/" + first.game.id;
        const computer = {kind:"computer",team:8,computerDifficulty:2};
        for (let i = 1; i < 16; ++i) {
            const patch = await call(host,"PATCH",path + "/slots/" + i,computer);
            expect(patch.ok).toBe(true);
        }
        const room = await (await call(host,"GET",path)).json();
        expect(room.game).toMatchObject({players:1,maxPlayers:16,status:"full"});
        expect(room.slots.filter(s => s.kind === "computer")).toHaveLength(15);
        expect(room.slots[15]).toMatchObject({...computer,index:15});
        await expectCode(call(host,"PATCH",path + "/slots/16",computer),422,"invalid");
        expect((await call(host,"DELETE",path)).status).toBe(204);
        await expectCode(call(host,"POST","games",{...create,maxPlayers:17}),422,"invalid");
    });

    it("advertises guest play, marks names and never issues a renewable guest session", async () => {
        expect(await (await call(null,"GET","info")).json()).toMatchObject({guestLogin:true});
        const guest = await (await call(null,"POST","guests",{name:"GuestOne"})).json();
        expect(guest.account.name).toEqual("~GuestOne");
        expect(guest.refreshToken).toBeUndefined();
        expect((await call(guest,"GET","games")).status).toBe(200);
        await expectCode(call(guest,"GET","accounts/me"),403,"forbidden");
        expect((await call(guest,"DELETE","session")).status).toBe(204);
        await expectCode(call(guest,"GET","games"),401,"unauthorized");
        const unnamed = await (await call(null,"POST","guests",{name:""})).json();
        expect(unnamed.account.name).toMatch(/^~Guest.+/);
        await runInDurableObject(env.LOBBY.getByName("v1"), async instance => {
            instance.db.exec("UPDATE people SET seen=0 WHERE id=?", unnamed.account.id);
        });
        await runDurableObjectAlarm(env.LOBBY.getByName("v1"));
        await expectCode(call(unnamed,"GET","games"),401,"unauthorized");
    });

    it("scopes access tokens, refreshes once, and rejects a stale credential", async () => {
        const input = {name:"Blue", password:"room-test-01", email:"blue@example.org", acceptTermsVersion:0};
        await expectCode(call(null,"GET","games"),401,"unauthorized");
        await expectCode(call(null,"POST","accounts",input,{Origin:"https://other.example"}),403,"forbidden");
        const created = await (await call(null,"POST","accounts",input)).json();
        const grant = {grant:"refresh", clientVersion:"0.1.0", refreshToken:created.refreshToken};
        const session = await (await call(null,"POST","session",grant)).json();
        expect(session.account.name).toBe(input.name);
        await expectCode(call(null,"POST","session",grant),401,"bad_credentials");
        await expectCode(call(created,"GET","accounts/me"),401,"unauthorized");
        await expectCode(call(session,"DELETE","accounts/me",{password:"wrong"}),403,"wrong_password");
        expect((await call(session,"DELETE","accounts/me",{password:input.password})).status).toBe(204);
        await expectCode(call(session,"GET","games"),401,"unauthorized");
    });

    it("keeps private staging and tickets scoped to their recipients, including event replay", async () => {
        const a = await player("Host"), b = await player("Guest"), c = await player("Viewer");
        const watch = await stream(c);
        const first = await (await call(a,"POST","games",create)).json();
        const path = "games/" + first.game.id;
        const listed = await watch.next("game_listed");
        expect(listed.game.id).toBe(first.game.id);
        await watch.close();
        await expectCode(call(c,"GET",path),403,"forbidden");
        await expectCode(call(c,"PATCH",path + "/slots/1",{team:3}),403,"forbidden");
        await expectCode(call(b,"POST",path + "/players",{identity:{build:"other",data:"same"}}),403,"identity_mismatch");
        await expectCode(call(b,"POST",path + "/players",{identity:{...identity,mods:"other"}}),403,"mods_mismatch");
        const events = await stream(b);
        expect((await call(b,"POST",path + "/players",{identity})).ok).toBe(true);
        await expectCode(call(b,"POST",path + "/launch"),403,"forbidden");
        expect((await call(b,"PUT",path + "/ready",{ready:true})).status).toBe(204);
        expect((await call(a,"POST",path + "/launch")).status).toBe(202);
        const {launch} = await events.next("launch");
        expect(launch).toMatchObject({peer:1,gameId:first.game.id,relay:"wss://play.example/v1/" + path + "/relay"});
        await events.close();
        const replay = await stream(c, listed.seq);
        const lobby = env.LOBBY.getByName("v1");
        await runInDurableObject(lobby, async instance => {
            const ticket = instance.db.one("SELECT * FROM tickets WHERE peer=1");
            expect(ticket.person).toBe(b.id);
            expect(ticket.hash === launch.ticket).toBe(false);
        });
        expect((await call(a,"DELETE",path)).status).toBe(204);
        // A second player can finish leaving after the host has already closed the game.
        expect((await call(b,"DELETE",path + "/players/me")).status).toBe(204);
        await expectCode(call(a,"GET",path),404,"not_found");
        expect((await replay.next("game_unlisted", ["staging", "launch", "chat"])).gameId).toBe(first.game.id);
        await replay.close();
        await expectCode(call(null,"GET",path + "/relay?ticket=" + launch.ticket,null,{Upgrade:"websocket"}),401,"unauthorized");
    });

    it("evicts abandoned seats, preserves an active stream and keeps real accounts", async () => {
        const a = await player("Alive"), b = await player("Gone");
        const streamA = await stream(a);
        const first = await (await call(a,"POST","games",create)).json();
        const path = "games/" + first.game.id;
        await call(b,"POST",path + "/players",{identity});
        const lobby = env.LOBBY.getByName("v1");
        await runInDurableObject(lobby, async instance => { instance.db.exec("UPDATE people SET seen=0"); });
        await runDurableObjectAlarm(lobby);
        expect((await (await call(a,"GET",path)).json()).game.players).toBe(1);
        expect((await call(b,"GET","accounts/me")).status).toBe(200);
        await expectCode(call(b,"GET",path),403,"forbidden");
        await streamA.close();
    });

    it("rejects another player's upload, mismatched hashes and malformed JSON", async () => {
        const a = await player("Alpha"), b = await player("Bravo");
        const game = await (await call(a,"POST","games",create)).json();
        const path = "files/" + "0".repeat(64) + "?gameId=" + game.game.id;
        await expectCode(call(b,"PUT",path,{}),403,"forbidden");
        await expectCode(call(a,"PUT",path,{}),422,"invalid");
        await expectCode(call(a,"POST","games",{...create,name:"x".repeat(18_000)}),413,"too_large");
        await expectCode(call(a,"PUT","games/" + game.game.id + "/ready",{ready:1}),422,"invalid");
    });
});
