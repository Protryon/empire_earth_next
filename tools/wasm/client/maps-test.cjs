// One fresh simulation per combination. No reference data is passed to the game.
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const { chromium } = require("playwright-core");

async function main(url, out) {
    const browser = await chromium.launch({headless:true});
    const failures = [];
    try {
        const page = await browser.newPage();
        await page.goto(url);
        const maps = await page.evaluate(async () => (await (await fetch("match.json")).json()).maps);
        assert.equal(maps.length, 4 * 15 * 3 * 2);
        assert.equal(new Set(maps.map(m => m.key)).size, maps.length);
        assert.equal(new Set(maps.map(({kind, age, difficulty, engine}) =>
            JSON.stringify([kind, age, difficulty, engine]))).size, maps.length);
        for (const map of maps) {
            try {
                const opening = await page.evaluate(scenario => new Promise((resolve, reject) => {
                    const w = new Worker("worker.js");
                    const frames = [];
                    function stop(error) {
                        clearTimeout(timer);
                        w.terminate();
                        if (error) reject(Error(error));
                        else resolve(frames);
                    }
                    const timer = setTimeout(() => stop("Timeout"), 60000);
                    w.onerror = e => stop(e.message);
                    w.onmessage = ({data}) => {
                        if (data.error) return stop(data.error);
                        if (data.ready) w.postMessage('{"map":true,"draw":true}');
                        if (!data.reply) return;
                        const { frame, error, models } = JSON.parse(data.reply);
                        if (error) return stop(error);
                        if (!frames.length && (!models?.length || !data.models?.length)) return stop("Missing models");
                        const me = frame.players.find(p => p.id === frame.local);
                        if (!me?.human || !frame.actors.some(a => a.owner === me.id && a.commandable)) {
                            return stop("No playable human");
                        }
                        frames.push([frame.pt, frame.checksum, me.epoch]);
                        if (frames.length < 4) w.postMessage('{"ticks":14,"draw":true}');
                        else stop();
                    };
                    w.postMessage({scenario});
                }), map.key);
                const trace = fs.readFileSync(path.join(out, "maps", map.key, "full.txt"), "utf8");
                for (const [tick, checksum, age] of opening) {
                    assert.equal(age, map.age);
                    const line = trace.split(/\r?\n/).find(l => l.includes(" pt=" + tick + " "));
                    assert.ok(line?.includes(" oos=" + checksum.toString(16).padStart(8, "0")), "desktop mismatch at " + tick);
                }
                console.log("PASS", map.key, "through", opening.at(-1)[0]);
            } catch (e) {
                console.error("FAIL", map.key, e.message.slice(0, 280));
                failures.push(map.key);
            }
        }
        assert.deepEqual(failures, []);
        console.log("PASS", maps.length, "desktop and browser openings");
    } finally {
        await browser.close();
    }
}
main(...process.argv.slice(2)).catch(e => { console.error(e); process.exitCode = 1; });
