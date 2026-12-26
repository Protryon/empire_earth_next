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
        await iced.choose(p,"texture_resolution",2,"Textures: 4x Upscale");
        await click("cancel");
        await iced.widget(p,"single_player");
        assert.equal(await prefs(),null);
        await click("game_settings");
        await iced.widget(p,"texture_resolution","Textures: Original");
        await click("audio_tab");
        await iced.widget(p,"master_volume");
        await p.screenshot({path:path.join(out,"iced-audio.png")});
        await click("interface_tab");
        await iced.widget(p,"language","English");
        await p.screenshot({path:path.join(out,"iced-interface.png")});
        await click("ok");
        await iced.widget(p,"single_player");
        assert.equal("wasd" in await prefs(),false);
        // Upgrade a preference written before the middle line was restored.
        await p.evaluate(() => {
            const old = JSON.parse(localStorage.getItem("ee.settings"));
            localStorage.setItem("ee.settings",JSON.stringify({...old, texture_resolution:1}));
        });
        await p.reload();
        await click("game_settings");
        await iced.widget(p,"texture_resolution","Textures: 4x Upscale");
        await iced.choose(p,"texture_resolution",1,"Textures: 2x Upscale");
        await click("ok");
        await iced.widget(p,"single_player");
        assert.equal((await prefs()).texture_resolution,2);
        await p.reload();
        await click("game_settings");
        await iced.widget(p,"texture_resolution","Textures: 2x Upscale");
        await click("interface_tab");
        await iced.widget(p,"language","English");
        await click("restore_defaults");
        await iced.message(p,"Restore");
        await click("ok");
        await iced.widget(p,"language","English");
        const setSlider = async (key, ratio) => {
            const [,,x,y,w,h] = await iced.widget(p,key);
            await p.mouse.click(x + 0.5*h + (w-h)*ratio,y+h/2);
        };
        await setSlider("autosave_freq",1/20);
        await setSlider("autosaves_to_keep",0);
        await click("ok");
        await iced.widget(p,"single_player");
        const config = await prefs();
        assert.equal(config.texture_resolution,0);
        assert.equal(config.autosave_minutes,1);
        assert.equal(config.autosave_count,1);
        assert.deepEqual(errors,[]);
        console.log("PASS shared Iced settings, cancel, audio, language, persisted options and reset");
        if (!args.includes("--autosave")) return;

        await iced.start(p);
        await iced.match(p, "epoch", "Prehistoric");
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
        await p.keyboard.press("NumpadAdd");
        await p.keyboard.press("NumpadAdd");
        // Poll the resolved IndexedDB values. A pending Promise by itself
        // says nothing about whether a new record is visible yet.
        async function nextAuto(previous) {
            const until = Date.now() + 180000;
            while (Date.now() < until) {
                const items = await p.evaluate(async () => (await import("./saves.js")).list());
                const auto = items.find(s => s.slot.startsWith("auto:"));
                if (auto && auto.slot !== previous && items.length === 3) {
                    assert.ok(items.some(s => s.slot === "local"));
                    assert.ok(items.some(s => s.name === "Keep this"));
                    return auto;
                }
                await p.waitForTimeout(400);
            }
            throw Error("Autosave did not rotate");
        }
        const first = await nextAuto();
        const saved = await nextAuto(first.slot);
        assert.ok(saved.ms >= first.ms + 60000, `Autosaves at ${first.ms} and ${saved.ms} ms are less than a minute apart`);
        for (const record of [first, saved]) {
            const minutes = Math.floor(record.ms / 60000).toString().padStart(2, "0");
            const seconds = (Math.floor(record.ms / 1000) % 60).toString().padStart(2, "0");
            assert.ok(record.name.endsWith(` ${minutes}:${seconds}`), `Wrong timestamp on ${record.name}`);
        }
        await p.keyboard.press("Control+F4");
        await click("ok");
        await iced.paused(p);
        await iced.match(p,"ms","^"+saved.ms+"$");
        assert.equal((await iced.state(p)).checksum,saved.checksum);
        assert.deepEqual(errors,[]);
        console.log("PASS Ctrl+F4 restored the latest autosave with the named and quick saves intact");
    } finally { await browser.close(); }
}
main(...process.argv.slice(2)).catch(e => {console.error(e);process.exitCode=1;});
