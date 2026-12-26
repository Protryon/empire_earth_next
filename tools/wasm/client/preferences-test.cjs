// Exercise settings against the running game, including a restored camera.
const assert = require("node:assert/strict");
const {chromium} = require("playwright-core");
const iced = require("./iced.cjs");

async function main(url) {
    const browser = await chromium.launch({args:["--enable-unsafe-swiftshader","--use-angle=swiftshader"]});
    const p = await browser.newPage({viewport:{width:1024,height:768}});
    const errors = [];
    p.on("pageerror", e => errors.push(e.message));
    const click = key => iced.click(p,key);
    const ready = () => iced.match(p,"epoch","Prehistoric");
    const settled = async () => {
        const {pt} = await iced.state(p);
        await p.waitForFunction(pt => JSON.parse(document.querySelector("#world").dataset.state).pt > pt + 12,pt);
        return iced.state(p);
    };
    const settings = async index => {
        await click("game_settings");
        await click("interface_tab");
        await iced.choose(p,"zoom_out",index,"Maximum Zoom Out: " + (100+25*index) + "%");
        await click("ok");
        await iced.widget(p,"single_player");
    };
    const save = async () => {
        const before = (await iced.state(p)).pt;
        await p.keyboard.press("F4");
        await p.waitForFunction(() => document.querySelector("#notice")?.textContent.startsWith("Saved"));
        const zoom = await p.evaluate(async () => JSON.parse((await (await import("./saves.js")).read("local")).view).zoom);
        console.log("Quick save at",before,"zoom",zoom);
        return zoom;
    };
    try {
        await p.goto(url + "?renderer=gl");
        await settings(0);
        await click("single_player");
        await click("random_map");
        const [,,x,y,,h] = await iced.widget(p,"lock_speed");
        await p.mouse.click(x+h/2,y+h/2);
        await click("start_game");
        await ready();
        const locked = await iced.state(p);
        assert.equal(locked.speed_locked,true);
        for (const key of ["NumpadSubtract","NumpadAdd"]) {
            await p.keyboard.press(key);
            const now = await settled();
            assert.equal(now.speed,locked.speed);
            assert.ok(Math.abs((now.ms-locked.ms)-(now.pt-locked.pt)*locked.speed*25) < 2);
        }
        await p.mouse.move(610,341);
        for (let j=0; j<16; j++) await p.mouse.wheel(0,100);
        assert.equal(await save(),44);
        await p.reload();
        await iced.load(p);
        await iced.paused(p);
        assert.equal((await iced.state(p)).speed_locked,true);

        await p.reload();
        await settings(8);
        await iced.start(p);
        await ready();
        const initial = await iced.state(p);
        assert.equal(initial.speed_locked,false);
        await p.keyboard.press("NumpadSubtract");
        const slower = await settled();
        console.log("Speed",initial.speed,"to",slower.speed);
        assert.ok(slower.speed < initial.speed);
        await p.waitForFunction(() => document.querySelector("#notice")?.textContent.includes("Game speed"));
        const later = await settled();
        assert.ok(Math.abs((later.ms-slower.ms)-(later.pt-slower.pt)*slower.speed*25) < 2);
        await p.keyboard.press("NumpadAdd");
        assert.equal((await settled()).speed,initial.speed);
        await p.keyboard.press("NumpadSubtract");
        await p.keyboard.down("BracketLeft");
        await p.waitForFunction(() => JSON.parse(document.querySelector("#world").dataset.state).zoom < 14.67);
        await p.keyboard.up("BracketLeft");
        assert.ok(Math.abs(await save()-44/3)<0.001);
        await p.reload();
        await settings(0);
        await iced.load(p);
        await ready();
        await iced.paused(p);
        const restored = await iced.state(p);
        assert.equal(restored.speed,slower.speed);
        assert.equal(restored.zoom,44);
        assert.deepEqual(errors,[]);
        console.log("PASS locked and unlocked game speed, camera limits and restore");
    } finally { await browser.close(); }
}
main(...process.argv.slice(2)).catch(e => {console.error(e);process.exitCode=1;});
