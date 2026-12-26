// Two isolated browser profiles, the real Cloudflare relay and the original Iced forms.
const assert = require("node:assert/strict");
const path = require("node:path");
const {randomUUID} = require("node:crypto");
const {chromium} = require("playwright-core");
const iced = require("./iced.cjs");

async function main(url, out) {
    const browser = await chromium.launch({args:["--enable-unsafe-webgpu", "--use-webgpu-adapter=swiftshader",
        "--enable-unsafe-swiftshader", "--use-angle=swiftshader"]});
    const name = "Duel " + randomUUID().slice(0, 8);
    const password = randomUUID().slice(0, 10);
    const errors = [];
    const accounts = [];
    // Test accounts are never reused. Keep the independent setup session
    // only to remove the account on success, error, or a browser crash.
    async function setup(p, prefix) {
        const name = prefix + randomUUID().slice(0, 7);
        const password = "t1" + randomUUID().slice(0, 12);
        const endpoint = new URL("/v1/accounts", url).href;
        const created = await p.request.post(endpoint, {data:{
            name, email:name + "@example.invalid", password, acceptTermsVersion:0,
        }});
        assert.equal(created.status(), 201);
        const {accessToken} = await created.json();
        accounts.push(async () => {
            const removed = await p.request.delete(endpoint + "/me", {
                headers:{Authorization:"Bearer " + accessToken}, data:{password},
            });
            assert.equal(removed.status(), 204);
        });
        return {name, password};
    }
    async function player(n) {
        const p = await browser.newPage({viewport:{width:1024,height:768}});
        p.setDefaultTimeout(50000);
        p.on("pageerror", e => errors.push(e.message));
        p.on("console", e => {if (e.type()==="error") console.error(n,e.text().replace(/ticket=\w+/g,"ticket=...").slice(-260));});
        await p.addInitScript(n => localStorage.setItem("ee.name", n), n);
        await p.goto(url + "?renderer=gl");
        const click = async (k,l) => {
            await iced.click(p,k,l);
            // Iced drains events and redraws the new enabled state on
            // consecutive frames. An immediate second click can hit a
            // still-disabled button (especially Select Game then Join).
            await p.evaluate(() => new Promise(resolve =>
                requestAnimationFrame(() => requestAnimationFrame(() => resolve()))));
        };
        const wait = (k,l) => iced.widget(p,k,l);
        const shot = suffix => p.screenshot({path:path.join(out, n + "-" + suffix + ".png")});
        const input = async (k,text) => {
            await click(k);
            await p.keyboard.press("Control+a");
            await p.keyboard.type(text);
        };
        const state = async () => p.locator("#world").evaluate(c => JSON.parse(c.dataset.match));
        const at = pt => p.waitForFunction(pt => {
            const s = document.querySelector("#world").dataset.match;
            return s && JSON.parse(s).pt >= pt;
        },pt);
        // The public smoke test only needs temporary identities. Locally
        // include a real password login opposite a guest.
        const registered = n === "Blue" && new URL(url).hostname === "127.0.0.1" && !process.env.EE_TEST_GUESTS;
        const account = registered ? await setup(p, n) : {name:n + randomUUID().slice(0, 7)};
        await click("multiplayer");
        await input("lobby_login_username", account.name);
        if (registered) {
            await input("lobby_login_password", account.password);
            await click("lobby_login_submit");
        } else await click("lobby_login_guest");
        const name = registered ? account.name : "~" + account.name;
        await wait("lobby_game_host");
        await wait(null, name);
        assert.equal(await p.evaluate(() => localStorage.getItem("ee.lobby.refresh") !== null), false);
        return {p,click,wait,input,shot,state,at,name};
    }
    const clients = [];
    try {
        const host = await player("Blue");
        clients.push(host);
        await host.click("lobby_game_host");
        await host.input("lobby_create_name", name);
        await host.click("lobby_create_password_mode");
        await host.input("lobby_create_password", password);
        await host.click("lobby_create_ok");
        await host.wait("ws_launch");
        console.log("Hosted a private game");
        const guest = await player("Red");
        clients.push(guest);
        await guest.click("lobby_game_refresh");
        await guest.click(null,name);
        await guest.click("lobby_game_join");
        await guest.input("lobby_password_input",password);
        await guest.click("lobby_password_ok");
        await guest.wait("ws_ready", "Ready");
        await host.wait("ws_user_1", guest.name);
        await guest.input("ws_chat_input", "Ready to play");
        await guest.click("ws_chat_send");
        await guest.click("ws_ready");
        await guest.wait("ws_ready","Not Ready");
        await host.shot("room");
        console.log("Guest joined, chatted and readied");
        await host.click("ws_launch");
        await Promise.all(clients.map(c=>c.at(40)));
        for (const [i, c] of clients.entries()) {
            assert.equal((await c.state()).local,i+1);
            await c.p.keyboard.press("KeyH");
            await iced.match(c.p, "selected.name", "Capitol");
            await c.p.keyboard.press("KeyC");
            await iced.match(c.p, "player.resources.0", "^750$");
        }
        console.log("Both seats trained a citizen");
        for (const c of clients) {
            await c.p.keyboard.press("Tab");
            const b = await c.p.locator("#world").boundingBox();
            await c.p.mouse.click(b.x + b.width/2 + 70, b.y+b.height/2, {button:"right"});
        }
        await host.at((await host.state()).pt+18);
        await host.p.keyboard.press("F3");
        await Promise.all(clients.map(c=>iced.paused(c.p)));
        await host.p.waitForTimeout(600);
        const [a,b] = await Promise.all(clients.map(c=>c.state()));
        assert.equal(a.pt,b.pt);
        assert.equal(a.checksum,b.checksum);
        assert.equal(a.inputs,b.inputs);
        assert.ok(a.inputs>=8);
        console.log("Paused in sync at PT",a.pt,"after",a.inputs,"inputs");
        await Promise.all(clients.map(c=>c.shot("game")));
        await guest.p.keyboard.press("F3");
        await Promise.all(clients.map(c=>c.at(a.pt+12)));
        await guest.p.keyboard.press("Escape");
        await guest.click("resign");
        await guest.click("ok");
        await Promise.all([iced.message(host.p,"Victory"),iced.message(guest.p,"Defeat")]);
        assert.equal((await host.state()).checksum,(await guest.state()).checksum);
        await Promise.all(clients.map(c=>c.click("ok")));
        await Promise.all(clients.map(c=>c.wait("single_player")));
        assert.deepEqual(errors,[]);
        console.log("PASS two-browser game from host and join through orders, pause, resignation and results");
    } catch (error) {
        console.log(errors);
        for (const c of clients) {
            console.log(await c.p.evaluate(() => {
                const r=JSON.parse(document.querySelector("#front").dataset.controls||"{}");
                return [r.screen, r.message, document.querySelector("#setup-message").textContent,
                    document.querySelector("#world").dataset.match,(r.widgets||[]).map(w=>w[0]).join(",").slice(-240)];
            }));
            await c.shot("failed");
        }
        throw error;
    } finally {
        const cleanup = await Promise.allSettled(accounts.map(remove => remove()));
        await browser.close();
        for (const result of cleanup) if (result.status === "rejected") throw result.reason;
    }
}
main(...process.argv.slice(2)).catch(e => {console.error(e);process.exitCode=1;});
