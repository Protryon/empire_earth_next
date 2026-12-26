// Hold samples open on a device that never finishes them on its own. The
// inputs, the current game, the sound table and the Iced controls are real.
const {chromium} = require("playwright-core");
const assert = require("node:assert/strict");
const iced = require("./iced.cjs");

async function main(url) {
    const browser = await chromium.launch({args:["--enable-unsafe-swiftshader","--use-angle=swiftshader"]});
    try {
        const page = await browser.newPage({viewport:{width:1280,height:800}});
        const errors = [];
        page.on("pageerror", err => errors.push(err.message));
        await page.addInitScript(() => {
            window.voices = [];
            window.Audio = class {
                constructor(url) { this.id = url.split("/").pop().slice(0,-4); }
                async play() { window.voices.push(this); }
                pause() { this.stopped = true; }
            };
        });
        await page.goto(url + "?renderer=gl");
        await iced.click(page, "game_settings");
        await iced.click(page, "audio_tab");
        const voices = () => page.evaluate(() => window.voices.filter(v => !v.stopped).length);
        await iced.click(page, "test_sound");
        await iced.click(page, "test_sound");
        await page.waitForFunction(() => window.voices.length >= 2);
        assert.equal(await voices(), 1, "the test button restarts the same sample");
        await iced.click(page, "ok");
        await iced.widget(page, "single_player");
        // The lowest setting still has the desktop mixer's minimum channels.
        await page.evaluate(() => {
            const settings = JSON.parse(localStorage.getItem("ee.settings"));
            localStorage.setItem("ee.settings",JSON.stringify({...settings, max_sounds:0,
                sound_volume:50, master_volume:50, mute_in_background:true}));
        });
        await page.reload();
        await iced.start(page);
        await iced.match(page, "epoch", "Prehistoric");
        await page.keyboard.press("F3");
        await iced.paused(page);
        for (let i=0; i<4; i++) {
            await page.keyboard.press("KeyH");
            await iced.match(page, "selected.name", "^Capitol$");
            await page.keyboard.press("Tab");
            await iced.match(page, "selected.name", "^Citizen$");
        }
        const result = await page.evaluate(async () => {
            const {sounds,objects,ui} = await (await fetch("media.json")).json();
            const active = () => window.voices.filter(v => !v.stopped);
            const rows = [1171,295].map(icon => {
                const id = Object.values(objects).find(o => o.icon === icon).select;
                const {limit,volume} = sounds[id];
                const held = active().filter(v => v.id === id);
                return { limit,volume,count:held.length,gain:held[0]?.volume,
                    plays:window.voices.filter(v => v.id === id).length };
            });
            const setHidden = value => {
                Object.defineProperty(document,"hidden",{configurable:true,value});
                document.dispatchEvent(new Event("visibilitychange"));
            };
            setHidden(true);
            const muted = active().every(v => v.muted);
            setHidden(false);
            const resumed = active().every(v => !v.muted);
            return {rows,muted,resumed,clicks:active().filter(v => v.id === ui.click).length};
        });
        for (const row of result.rows) {
            assert.ok(row.plays > row.limit, JSON.stringify(row));
            assert.equal(row.count,row.limit);
            assert.equal(row.gain,row.volume / 100 * .25);
        }
        assert.equal(result.clicks,0,"menu sounds stop when a game starts");
        assert.ok(result.muted && result.resumed);
        assert.deepEqual(errors,[]);
        console.log("PASS desktop sample limits, volume, background mute and resume");
    } finally { await browser.close(); }
}
main(process.argv[2]).catch(e => {console.error(e);process.exitCode=1;});
