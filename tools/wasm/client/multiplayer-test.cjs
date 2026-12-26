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
    async function player(n) {
        const p = await browser.newPage({viewport:{width:1024,height:768}});
        p.setDefaultTimeout(50000);
        p.on("pageerror", e => errors.push(e.message));
        p.on("console", e => {if (e.type()==="error") console.error(n,e.text().slice(-260));});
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
        await click("multiplayer");
        await wait("lan_host");
        return {p,click,wait,input,shot,state,at};
    }
    const clients = [];
    try {
        const host = await player("Blue");
        clients.push(host);
        await host.click("lan_host");
        await host.input("lan_create_name", name);
        await host.input("lan_create_password", password);
        await host.click("lan_create_confirm");
        await host.wait("ws_launch");
        console.log("Hosted a private game");
        const guest = await player("Red");
        clients.push(guest);
        await guest.click(null,name);
        await guest.click("lan_join");
        await guest.input("lan_join_password",password);
        await guest.click("lan_join_confirm");
        await guest.wait("ws_ready", "Ready");
        await host.wait("ws_user_1","Red");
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
            await c.p.waitForFunction(()=>document.querySelector("#selection").textContent.includes("Capitol"));
            await c.p.keyboard.press("KeyC");
            await c.p.waitForFunction(()=>document.querySelector("#stock b").textContent==="750");
        }
        console.log("Both seats trained a citizen");
        for (const c of clients) {
            await c.p.keyboard.press("Tab");
            const b = await c.p.locator("#world").boundingBox();
            await c.p.mouse.click(b.x + b.width/2 + 70, b.y+b.height/2, {button:"right"});
        }
        await host.at((await host.state()).pt+18);
        await host.p.keyboard.press("F3");
        await Promise.all(clients.map(c=>c.p.waitForSelector("#paused")));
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
        await browser.close();
    }
}
main(...process.argv.slice(2)).catch(e => {console.error(e);process.exitCode=1;});
