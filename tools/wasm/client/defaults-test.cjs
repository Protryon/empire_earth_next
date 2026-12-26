// The normal desktop simulator has its own startup and turn loop. A comparison
// against only the desktop crossplay process would exercise the worker twice.
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const {chromium} = require("playwright-core");

async function main(url, trace, seed) {
    const lines = fs.readFileSync(trace, "utf8").trim().split(/\r?\n/);
    const turns = lines.map(line => {
        const fields = Object.fromEntries(line.split(" ").slice(2).map(field => field.split("=")));
        return [Number(fields.pt), Number(fields.ms), Number(fields.inputs), parseInt(fields.oos, 16)];
    });
    assert.ok(turns.at(-1)[1] >= 330000, "Desktop trace ended early");
    assert.equal(turns.at(-1)[2], 3, "Missing civilization timer messages");
    const browser = await chromium.launch();
    try {
        const page = await browser.newPage();
        await page.goto(url);
        await page.addScriptTag({path:path.join(__dirname, "test-worker.js")});
        const actual = await page.evaluate(async ({seed, ticks}) => {
            const {setup} = await (await fetch("match.json")).json();
            const {slots, combos, checks} = setup.snapshot;
            const selection = {
                name:slots[0].name,
                color:setup.colors.findIndex(rgb => rgb.every((v, i) => slots[0].color_rgb[i] === v)),
                players:slots.map(p => ({
                    line:p.type_selected, team:p.team, engine:p.engine, citizens:p.citizens + 1,
                })),
                choices:combos.map(c => c.selected),
                checks:checks.map(c => c.checked),
            };
            let game = window.connectSimulation();
            let restored = false;
            const results = [];
            try {
                await game.send({start:{selection, seed}});
                let last = 0;
                for (const pt of ticks) {
                    const {frame} = await game.step({ticks:pt - last});
                    results.push([frame.pt, frame.ms, frame.inputs, frame.checksum]);
                    // Save between the first warning and the next input batch.
                    // A fresh worker must deliver the queued warning exactly once.
                    if (!restored && frame.ms > 240000) {
                        const {checkpoint} = await game.step({save:true});
                        if (!checkpoint) throw Error("Missing timer checkpoint");
                        game.stop();
                        game = window.connectSimulation();
                        await game.send({start:{selection, seed}, resume:checkpoint});
                        restored = true;
                    }
                    last = pt;
                }
                return results;
            } finally {
                game.stop();
            }
        }, {seed:Number(seed), ticks:turns.map(turn => turn[0])});
        for (const [i, expected] of turns.entries()) {
            assert.deepEqual(actual[i], expected, "Desktop/browser mismatch at tick " + expected[0]);
        }
        console.log("PASS desktop setup and", turns.length, "Classic turns through tick", turns.at(-1)[0]);
    } finally {
        await browser.close();
    }
}
main(...process.argv.slice(2)).catch(e => {console.error(e);process.exitCode = 1;});
