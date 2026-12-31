// Two isolated browser profiles, the real Cloudflare relay and the original Iced forms.
const assert = require("node:assert/strict");
const {randomUUID} = require("node:crypto");
const {chromium} = require("playwright-core");
const iced = require("./iced.cjs");

async function main(url, out, expectedBuild) {
    const browser = await chromium.launch({args:["--enable-unsafe-webgpu", "--use-webgpu-adapter=swiftshader",
        "--enable-unsafe-swiftshader", "--use-angle=swiftshader"]});
    const name = "Duel " + randomUUID().slice(0, 8);
    const password = randomUUID().slice(0, 10);
    const {player, errors, cleanup} = require("./online.cjs")(browser, url, out);
    const clients = [];
    try {
        const host = await player("Blue");
        clients.push(host);
        await host.click("lobby_game_host");
        await host.input("lobby_create_name", name);
        await host.click("lobby_create_password_mode");
        await host.input("lobby_create_password", password);
        // Two stale clients can still play each other. Check the identity sent
        // to the lobby against the desktop build for this push.
        const [create] = await Promise.all([
            host.p.waitForRequest(r => r.method() === "POST" && new URL(r.url()).pathname === "/v1/games"),
            host.click("lobby_create_ok"),
        ]);
        const {build} = create.postDataJSON().identity;
        assert.equal(create.postDataJSON().maxPlayers, 16);
        if (expectedBuild) assert.equal(build, expectedBuild, "Browser and desktop lobby builds differ");
        await host.wait("ws_launch");
        await host.click("ws_players_9_16");
        await host.wait("ws_slot_kind_15");
        await host.click("ws_players_1_8");
        await host.wait("ws_slot_kind_1");
        console.log("Hosted a private game with", build);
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
            const food = (await iced.state(c.p)).player.resources[0];
            await c.p.keyboard.press("KeyC");
            await iced.match(c.p, "player.resources.0", "^" + (food - 50) + "$");
        }
        console.log("Both seats trained a citizen");
        // In-game messages use the same lobby service as the desktop HUD.
        // Open the editor both ways, change channels, cancel and send again.
        await iced.hud(guest.p, "chat");
        await guest.wait("chat_input");
        await guest.p.keyboard.press("Tab");
        await guest.p.keyboard.press("Shift+Tab");
        await guest.p.keyboard.press("Escape");
        await guest.p.waitForSelector("#front", {state:"hidden"});
        await guest.p.keyboard.press("Enter");
        await guest.wait("chat_input");
        await guest.p.waitForFunction(() => JSON.parse(document.querySelector("#front").dataset.controls).focused);
        await guest.p.keyboard.type("Hello from the map");
        await guest.p.keyboard.press("Enter");
        for (const c of clients) {
            await c.p.waitForFunction(() => document.getElementById("notice").textContent === "Hello from the map");
            if (c === host) await c.p.keyboard.press("PageUp");
            else await iced.hud(c.p, "messages");
            await c.wait("close");
            await c.shot("messages");
            await c.click("close");
            await c.p.waitForSelector("#front", {state:"hidden"});
        }
        console.log("PASS in-game chat and previous messages in both HUDs");

        // The next public line is the delivery barrier for the private
        // one. Look for any exposure during that interval, even transient.
        await host.p.evaluate(() => {
            const notice = document.getElementById("notice");
            window.seenLines = [];
            new MutationObserver(() => window.seenLines.push(notice.textContent))
                .observe(notice, {childList:true, subtree:true, characterData:true});
        });
        async function sendLine(keys, text) {
            await guest.p.keyboard.press("Enter");
            await guest.wait("chat_input");
            await guest.p.waitForFunction(() => JSON.parse(document.querySelector("#front").dataset.controls).focused);
            for (const key of keys) await guest.p.keyboard.press(key);
            await guest.p.keyboard.type(text);
            await guest.p.keyboard.press("Enter");
            await guest.p.waitForFunction(line => document.getElementById("notice").textContent === line, text);
        }
        await sendLine(["Shift+Tab"], "Private to allies");
        await sendLine(["Tab","Tab"], "Enemy received");
        await host.p.waitForFunction(() => window.seenLines.includes("Enemy received"));
        assert.equal(await host.p.evaluate(() => window.seenLines.includes("Private to allies")), false);
        await iced.hud(guest.p, "flare");
        await iced.match(guest.p, "intent", "^flare$");
        await iced.hud(guest.p, "map");
        await iced.control(guest.p,"map",1);
        assert.equal((await iced.state(host.p)).flare, null);
        console.log("PASS private allies chat and minimap flare stayed local, enemy chat delivered");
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
        for (const c of clients) {
            await c.wait("tab_summary");
            await c.shot("summary");
        }
        await Promise.all(clients.map(c=>c.click("exit")));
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
        await cleanup();
    }
}
main(...process.argv.slice(2)).catch(e => {console.error(e);process.exitCode=1;});
