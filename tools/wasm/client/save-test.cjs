const { chromium } = require("playwright-core");
const assert = require("node:assert/strict");

async function main(url) {
    const browser = await chromium.launch({ headless: true });
    try {
        const page = await browser.newPage();
        await page.goto(url);
        await page.addScriptTag({ path: require("node:path").join(__dirname, "test-worker.js") });
        const result = await page.evaluate(async () => {
            const first = window.connectSimulation();
            const settings = await fixture();
            await first.send({start:settings});
            const start = await first.step({ ticks: 128, orders: [
                { kind: "move", units: [16777217], at: [40, 44] },
                { kind: "research", units: [16777216], tech: 1074 },
                { kind: "build", units: [16777220], tech: 1069, at: [45, 51] },
            ], save: true });
            if (!start.checkpoint) throw Error("No checkpoint. " + start.frame.notices.join(", "));
            const commands = [{ticks: 14}, { ticks: 32, orders: [{kind: "explore", units: [16777219]}] },
                {ticks: 130}, {ticks: 210}, {ticks: 200}];
            const sample = ({ pt, checksum, inputs, players, actors }) =>
                [pt, checksum, inputs, players.map(p => p.population), actors.map(a => [a.id, a.class, a.pos, a.hp])];
            const before = [sample(start.frame)], after = [];
            for (const command of commands) before.push(sample((await first.step(command)).frame));
            first.stop();
            const second = window.connectSimulation();
            await second.send({start:settings, resume: start.checkpoint });
            after.push(sample((await second.step({ map: true })).frame));
            for (const command of commands) after.push(sample((await second.step(command)).frame));
            second.stop();
            return { before, after, size: start.checkpoint.byteLength };
        });
        assert.deepEqual(result.after, result.before);
        console.log("PASS", result.size, "bytes, identical in a fresh worker through tick", result.before.at(-1)[0]);

        // Make a command-only v2 save before the first computer turn, so
        // the test uses the installed game data and no archived world.
        const migration = await page.evaluate(async () => {
            const start = await fixture({classic:true});
            const save = async (resume, ticks, orders = []) => {
                const game = window.connectSimulation();
                try {
                    await game.send({start, resume});
                    const {checkpoint, frame} = await game.step({ticks, orders, save:true});
                    const size = new DataView(checkpoint.buffer).getUint32(checkpoint.length - 9, true);
                    const header = JSON.parse(new TextDecoder().decode(checkpoint.slice(-9 - size, -9)));
                    return {header, log:checkpoint.slice(-9 - size), checksum:frame.checksum};
                } finally {
                    game.stop();
                }
            };
            const first = await save(null, 0, [{kind:"explore", units:[16777219]}]);
            const payload = new TextEncoder().encode(JSON.stringify(first.header.slice(0, 4)));
            const old = new Uint8Array(payload.length + 9);
            old.set(payload);
            new DataView(old.buffer).setUint32(payload.length, payload.length, true);
            old.set(new TextEncoder().encode("EEWB2"), payload.length + 4);
            const next = await save(old, 150);
            const reopened = await save(next.log, 0);
            return [next.header[4], reopened.header[4], next.checksum === reopened.checksum];
        });
        assert.deepEqual(migration, [1, 1, true]);
        console.log("PASS old command history, continued play and second restore");
    } finally {
        await browser.close();
    }
}
main(process.argv[2]).catch(error => { console.error(error); process.exitCode = 1; });
