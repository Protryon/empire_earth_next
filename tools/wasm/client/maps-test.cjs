// Exercise the actual installed random-map catalog. No precomputed map
// or preselected subset should be necessary for a solo game.
const assert = require("node:assert/strict");
const path = require("node:path");
const {chromium} = require("playwright-core");

async function main(url) {
    const browser = await chromium.launch();
    try {
        const page = await browser.newPage();
        await page.goto(url);
        await page.addScriptTag({path:path.join(__dirname, "test-worker.js")});
        const {setup} = await (await page.request.get(url + "match.json")).json();
        const maps = setup.snapshot.combos[1].options;
        const failures = [];
        async function generate(map, seed) {
            return page.evaluate(async ({map, seed}) => {
                const game = window.connectSimulation();
                try {
                    const start = await window.fixture({map, seed, classic:true});
                    start.selection.choices[0] = 1;
                    await game.send({start});
                    const {frame:first} = await game.step({});
                    const {frame} = await game.step({ticks:56});
                    if (first.pt !== 0 || first.ms !== 0 || first.inputs !== 0 ||
                        frame.pt !== 56 || frame.players.length !== 2 ||
                        !frame.actors.some(a => a.owner === frame.local && a.class === 41)) {
                        throw Error("Missing initial city or incorrect starting state");
                    }
                    return [first.checksum, frame.checksum];
                } finally {
                    game.stop();
                }
            }, {map, seed});
        }
        for (const [map, name] of maps.entries()) {
            try {
                const sample = await generate(map, 2);
                if (map === 0) {
                    assert.deepEqual(await generate(map, 2), sample);
                    assert.notDeepEqual(await generate(map, 77), sample);
                }
                console.log("PASS", name, sample);
            } catch (e) {
                console.error("FAIL", name, e.message.slice(0, 380));
                failures.push(name);
            }
        }
        assert.ok(maps.length > 4);
        assert.deepEqual(failures, []);
        console.log("PASS", maps.length, "local generators, same seed and fresh seed");
    } finally {
        await browser.close();
    }
}
main(process.argv[2]).catch(e => {console.error(e); process.exitCode = 1;});
