// The same settings screen before and during a game. Read the stored records
// to check rotation without bypassing the game's save/load or menu paths.
const assert = require("node:assert/strict");
const path = require("node:path");
const {chromium} = require("playwright-core");
const iced = require("./iced.cjs");

async function main(url, out, ...args) {
    const browser = await chromium.launch({args:["--enable-unsafe-swiftshader","--use-angle=swiftshader"]});
    const p = await browser.newPage({viewport:{width:1024, height:768}});
    p.setDefaultTimeout(45000);
    const errors = [];
    p.on("pageerror", err => errors.push(err.message));
    const click = key => iced.click(p,key);
    const prefs = () => p.evaluate(() => JSON.parse(localStorage.getItem("ee.settings")));
    try {
        await p.goto(url + "?renderer=gl");
        await click("game_settings");
        await iced.choose(p,"texture_resolution",1,"Textures: 4x Upscale");
        await click("cancel");
        await iced.widget(p,"single_player");
        assert.equal(await prefs(),null);
        await click("game_settings");
        await iced.widget(p,"texture_resolution","Textures: Original");
        await click("audio_tab");
        await iced.widget(p,"master_volume");
        await p.screenshot({path:path.join(out,"iced-audio.png")});
        await click("interface_tab");
        await iced.choose(p,"camera_keys",1,"Arrow keys + WASD, Q/E");
        await p.screenshot({path:path.join(out,"iced-interface.png")});
        await click("ok");
        await iced.widget(p,"single_player");
        assert.equal((await prefs()).wasd,true);
        await p.reload();
        await click("game_settings");
        await click("interface_tab");
        await iced.widget(p,"camera_keys","Arrow keys + WASD, Q/E");
        await click("restore_defaults");
        await iced.message(p,"Restore");
        await click("ok");
        await iced.widget(p,"camera_keys","Arrow keys");
        const setSlider = async (key, ratio) => {
            const [,,x,y,w,h] = await iced.widget(p,key);
            await p.mouse.click(x + 0.5*h + (w-h)*ratio,y+h/2);
        };
        await setSlider("autosave_freq",1/20);
        await setSlider("autosaves_to_keep",0);
        await click("ok");
        await iced.widget(p,"single_player");
        const config = await prefs();
        assert.equal(config.wasd,false);
        assert.equal(config.autosave_minutes,1);
        assert.equal(config.autosave_count,1);
        assert.deepEqual(errors,[]);
        console.log("PASS shared Iced settings, cancel, audio, keyboard, persisted options and reset");
        if (!args.includes("--autosave")) return;

        await iced.start(p);
        await p.waitForFunction(() => document.querySelector("#epoch").textContent.includes("Prehistoric"));
        await p.keyboard.press("F4");
        await p.waitForFunction(()=>document.querySelector("#notice")?.textContent.startsWith("Saved"));
        await p.keyboard.press("Escape");
        await click("save_game");
        await click("save_name");
        await p.keyboard.press("Control+a");
        await p.keyboard.type("Keep this");
        await iced.widget(p,"save_name","Keep this");
        await click("save");
        await p.waitForSelector("#lobby", {state:"hidden"});
        await p.click("#speed");
        await p.click("#speed");
        const first = await p.waitForFunction(async () => {
            const {list} = await import("./saves.js");
            return (await list()).find(s => s.slot.startsWith("auto:"))?.slot;
        }, null, {timeout:180000,polling:400});
        await p.waitForFunction(async previous => {
            const {list} = await import("./saves.js");
            const items = await list();
            return items.length === 3 && items.some(s => s.slot.startsWith("auto:") && s.slot !== previous)
                && items.some(s => s.slot === "local") && items.some(s => s.name === "Keep this");
        }, await first.jsonValue(), {timeout:180000,polling:400});
        assert.deepEqual(errors,[]);
        console.log("PASS two automatic saves rotated with the named and quick saves intact");
    } finally { await browser.close(); }
}
main(...process.argv.slice(2)).catch(e => {console.error(e);process.exitCode=1;});
