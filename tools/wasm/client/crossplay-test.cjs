// The browser half of tools/wasm/crossplay_test.py. The harness starts both
// real clients and hands them the same one-use private game over stdin.
const assert = require("node:assert/strict");
const path = require("node:path");
const fs = require("node:fs");
const {chromium} = require("playwright-core");
const iced = require("./iced.cjs");

async function main(url, out) {
    const {name, password, host, nickname, computers} = JSON.parse(fs.readFileSync(0, "utf8"));
    const browser = await chromium.launch({args:["--enable-unsafe-swiftshader", "--use-angle=swiftshader"]});
    const {player, errors, cleanup} = require("./online.cjs")(browser, url, out);
    function signal(key, data=true) {
        const target = path.join(out, key + ".json");
        fs.writeFileSync(target + ".tmp", JSON.stringify(data));
        fs.renameSync(target + ".tmp", target);
    }
    async function wait(key) {
        for (let i=0;i<750;i++) {
            const file = path.join(out, key + ".json");
            if (fs.existsSync(file)) return JSON.parse(fs.readFileSync(file));
            await new Promise(resolve=>setTimeout(resolve,200));
        }
        throw Error("Desktop timeout " + key);
    }
    let c;
    try {
        c = await player("Web");
        if (host) {
            await c.click("lobby_game_host");
            await c.input("lobby_create_name", name);
            await c.click("lobby_create_password_mode");
            await c.input("lobby_create_password", password);
            await c.click("lobby_create_ok");
            await c.wait("ws_launch");
            signal("hosted");
            await wait("ready");
            await c.wait("ws_user_1", "~" + nickname);
            await c.shot("staging");
            await c.click("ws_launch");
        } else {
            await wait("hosted");
            await c.click("lobby_game_refresh");
            await c.click(null, name);
            await c.click("lobby_game_join");
            await c.input("lobby_password_input", password);
            await c.click("lobby_password_ok");
            await c.wait("ws_ready", "Ready");
            await c.click("ws_ready");
            await c.wait("ws_ready", "Not Ready");
            signal("ready");
        }
        await c.at(40);
        assert.equal((await c.state()).local, host ? 1 : 2);
        await c.p.keyboard.press("KeyH");
        await iced.match(c.p, "selected.name", "Capitol");
        const food = (await iced.state(c.p)).player.resources[0];
        await c.p.keyboard.press("KeyC");
        await iced.match(c.p, "player.resources.0", "^" + (food - 50) + "$");
        await c.p.keyboard.press("Tab");
        const b = await c.p.locator("#world").boundingBox();
        await c.p.mouse.click(b.x + b.width/2 + 70, b.y+b.height/2, {button:"right"});
        await wait("trained");
        await c.at((await c.state()).pt + 12);
        await c.p.keyboard.press("F3");
        await iced.paused(c.p);
        await c.p.waitForTimeout(600);
        const paused = await c.state();
        signal("paused", paused);
        await c.shot("paused");
        await wait("resume");
        await c.p.keyboard.press("F3");
        await c.at(paused.pt + 12);
        await c.p.keyboard.press("Escape");
        await c.click("resign");
        await c.click("ok");
        if (computers) {
            await c.at((await c.state()).pt + 12);
            signal("resigned", await c.state());
        }
        await iced.message(c.p,"Defeat");
        await c.wait("tab_summary");
        signal("result", await c.state());
        await c.click("exit");
        await c.wait("single_player");
        assert.deepEqual(errors, []);
    } catch (e) {
        if (c) await c.shot("error");
        throw e;
    } finally {
        await cleanup();
    }
}
main(...process.argv.slice(2)).catch(e=>{console.error(e);process.exitCode=1;});
