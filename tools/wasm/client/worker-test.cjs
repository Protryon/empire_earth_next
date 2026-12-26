// Load the same native start as EE-SIM. Drive only a real, isolated browser worker.
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const { chromium } = require("playwright-core");

async function main(url, out) {
    const browser = await chromium.launch({ headless: true });
    try {
        const page = await browser.newPage();
        page.on("console", msg => console.log(msg.text()));
        page.on("pageerror", err => console.log(err));
        await page.goto(url);
        const frames = await page.evaluate(() => new Promise((resolve, reject) => {
            const worker = new Worker("worker.js");
            const started = performance.now();
            const timer = setTimeout(() => reject(Error("Simulation timeout")), 120000);
            const frames = [];
            const send = request => worker.postMessage(JSON.stringify(request));
            worker.onerror = e => reject(Error(e.message + " at " + e.filename + ":" + e.lineno));
            worker.onmessage = ({ data }) => {
                if (data.error) return reject(Error(data.error));
                if (data.initializing) console.log("loading took", Math.round(performance.now() - started), "ms");
                if (data.ready) {
                    console.log("ready after", Math.round(performance.now() - started), "ms");
                    send({ map: true });
                }
                if (!data.reply) return;
                const { frame, terrain, error } = JSON.parse(data.reply);
                if (error) return reject(Error(error));
                frames.push(frame);
                if (frames.length === 1) {
                    if (!terrain || terrain.side ** 2 !== frame.visibility.length) return reject(Error("Bad terrain"));
                    send({ ticks: 14 });
                } else if (frames.length === 2) {
                    const units = frame.actors.filter(a => a.owner === frame.local && a.class === 32).map(a => a.id);
                    send({ ticks: 14, orders: [{ kind: "move", units: units.slice(0, 2), at: [40, 44] }] });
                } else if (frames.length < 8) {
                    send({ ticks: 56 });
                } else if (frames.length === 8) {
                    const byClass = id => frame.actors.filter(a => a.owner === frame.local && a.class === id);
                    const tree = frame.actors.find(a => a.resource === 1);
                    if (!tree) return reject(Error("No wood scouted"));
                    send({ ticks: 14, orders: [
                        { kind: "context", units: byClass(32).slice(0, 2).map(a => a.id), target: tree.id, at: tree.pos.slice(0, 2) },
                        { kind: "research", tech: 1074, units: [byClass(41)[0].id] },
                        { kind: "build", tech: 1069, units: byClass(480).map(a => a.id), at: [45, 51] },
                    ] });
                } else if (frames.length < 14) {
                    send({ ticks: 192 });
                } else if (frames.length === 14) {
                    send({ orders: [{ kind: "move", units: [frame.actors.find(a => !a.owner).id], at: [47, 52] }] });
                } else if (frames.length === 15) {
                    send({ ticks: 4, orders: [{ kind: "resign" }] });
                } else if (frames.length === 16) {
                    send({ ticks: 14 });
                } else {
                    worker.terminate();
                    clearTimeout(timer);
                    resolve(frames);
                }
            };
            worker.postMessage({ scenario: "valley" });
        }));
        const desktop = fs.readFileSync(path.join(out, "maps", "valley", "full.txt"), "utf8");
        for (const { pt, checksum } of frames.slice(0, 2)) {
            const hex = checksum.toString(16).padStart(8, "0");
            assert.ok(desktop.split(/\r?\n/).some(l => l.includes(" pt=" + pt + " ") && l.includes(" oos=" + hex)));
        }
        const scout = frames[7], paid = frames[8], built = frames[13], last = frames.at(-1);
        assert.equal(scout.inputs, 2);
        assert.ok(scout.actors.some(a => a.class === 32 && a.pos[0] < 43), "move did not execute");
        assert.ok(scout.visibility.includes("1"), "no previously explored land");
        assert.ok(scout.choices.some(c => c.tech === 1069 && c.place && c.available));
        assert.equal(paid.inputs, 8);
        assert.deepEqual(paid.notices, []);
        assert.deepEqual(paid.players[0].resources, [750, 700, 760, 100, 100]);
        assert.equal(built.players[0].population[0], 6);
        assert.ok(built.actors.some(a => a.class === 37 && a.built), "house unfinished");
        assert.ok(built.actors.some(a => a.owner === 1 && a.resource === 1 && a.amount > 0), "no wood gathered");
        assert.ok(built.players[1].population[0] > 5, "computer did not expand");
        assert.equal(frames[14].inputs, built.inputs);
        assert.equal(frames[14].notices.length, 1, "cannot command a neutral actor");
        assert.equal(last.result, "Defeat");
        assert.equal(last.players[1].result, 1);
        assert.equal(last.pt, frames[15].pt, "terminal match advanced");
        console.log("PASS", browser.version(), frames.length, "responses, pt", last.pt, "checksum", last.checksum);
    } finally {
        await browser.close();
    }
}

main(...process.argv.slice(2)).catch(e => { console.error(e); process.exitCode = 1; });
