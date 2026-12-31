const { chromium } = require("playwright-core");
const assert = require("node:assert/strict");

async function main(url, ...args) {
    const browser = await chromium.launch({ headless: true });
    try {
        const page = await browser.newPage();
        await page.goto(url);
        await page.addScriptTag({ path: require("node:path").join(__dirname, "test-worker.js") });
        const result = await page.evaluate(async () => {
            const first = window.connectSimulation();
            const settings = await fixture();
            await first.send({start:settings});
            const start = await first.step({ map:true, ticks: 128, orders: [
                { kind: "move", units: [16777217], at: [40, 44] },
                { kind: "research", units: [16777216], tech: 1074 },
                { kind: "build", units: [16777220], tech: 1069, at: [45, 51] },
            ], save: true });
            if (!start.checkpoint) throw Error("No checkpoint. " + start.frame.notices.join(", "));
            const commands = [{ticks: 14}, { ticks: 32, orders: [{kind: "explore", units: [16777219]}] },
                {ticks: 130}, {ticks: 210}, {ticks: 200}];
            const sample = ({ pt, checksum, inputs, players, actors }) =>
                [pt, checksum, inputs, players.map(p => p.population), actors.map(a => [a.id, a.class, a.pos, a.hp])];
            // The simulation checksum cannot detect lost portrait or action
            // links. Compare the actual form on both sides of the checkpoint.
            async function hud(game) {
                const faces = [];
                for (const selected of [[16777216], [16777217], [16777217,16777218]]) {
                    const {interface:{snapshot}} = await game.step({interface:{size:[1216,768],selected}});
                    const portrait = snapshot.controls.find(c => c.control === 42)?.button_icon_id;
                    const buttons = snapshot.controls.filter(c => c.button_icon_id != null)
                        .map(c => [c.control,c.button_icon_id,c.disabled]);
                    const units = snapshot.unit_icon_bar.slots.map(c => c.button_id);
                    if (!Number.isInteger(portrait) || portrait < 0 || !units.length || buttons.length < 2) {
                        throw Error("Missing selection pictures for " + selected);
                    }
                    faces.push({portrait, buttons, units});
                }
                return faces;
            }
            const originalHud = await hud(first);
            const before = [sample(start.frame)], after = [];
            for (const command of commands) before.push(sample((await first.step(command)).frame));
            first.stop();
            const second = window.connectSimulation();
            if (start.frame.save_fallback) throw Error(start.frame.save_fallback);
            await second.send({start:settings, resume:checkpointOnly(start.checkpoint).save});
            const loaded = await second.step({map:true});
            // A checkpoint must keep the real texture sets and point colors,
            // including the terrain in the fog outside the camera's view.
            if (JSON.stringify(start.terrain) !== JSON.stringify(loaded.terrain)) {
                throw Error("Terrain materials changed on restore");
            }
            const restoredHud = await hud(second);
            after.push(sample(loaded.frame));
            for (const command of commands) after.push(sample((await second.step(command)).frame));
            second.stop();
            return { before, after, originalHud, restoredHud, size: start.checkpoint.byteLength };
        });
        assert.deepEqual(result.restoredHud, result.originalHud, "selection or command pictures changed after load");
        assert.deepEqual(result.after, result.before);
        console.log("PASS", result.size, "bytes, identical in a fresh worker through tick", result.before.at(-1)[0]);

        // Make a command-only v2 save before the first computer turn, so
        // the test uses the installed game data and no archived world.
        const migration = await page.evaluate(async () => {
            const start = await fixture({classic:true});
            start.selection.players.length = 8; // The original browser setup stored just the first eight seats.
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
        if (!args.includes("--timers")) return;

        const timers = await page.evaluate(async () => {
            const live = window.connectSimulation(), seen = [];
            const start = await fixture({classic:true});
            const sample = ({pt,ms,checksum,inputs,speed,result}) => [pt,ms,checksum,inputs,speed,result];
            try {
                await live.send({start});
                for (let i=0; i<38 && seen.length<3; i++) {
                    const {frame,checkpoint} = await live.step({ticks:200,save:true});
                    if (frame.save_fallback) throw Error(frame.save_fallback);
                    const {save,pending} = checkpointOnly(checkpoint);
                    if (!pending.length) continue;
                    const restored = window.connectSimulation();
                    try {
                        await restored.send({start,resume:save});
                        const loaded = (await restored.step({ticks:0})).frame;
                        const a = await live.step({ticks:16}), b = await restored.step({ticks:16});
                        const read = async peer => {
                            const {interface:{notice,dialog}} = await peer.step({interface:{size:[1216,768]}});
                            if (!notice || (!pending[0] && !dialog?.Builder?.main.show_accept)) {
                                throw Error("Missing civilization warning or expiry dialog");
                            }
                            const {interface:next} = await peer.step({interface:{size:[1216,768]}});
                            if (next.notice || next.dialog) throw Error("Repeated civilization prompt");
                            return [notice,dialog?.Builder?.main.points_left];
                        };
                        seen.push({pending,expected:[sample(frame),sample(a.frame),await read(live)],
                            got:[sample(loaded),sample(b.frame),await read(restored)]});
                    } finally { restored.stop(); }
                }
                return seen;
            } finally { live.stop(); }
        });
        assert.deepEqual(timers.flatMap(t => t.pending),[true,true,false]);
        for (const {expected,got} of timers) assert.deepEqual(got,expected);
        console.log("PASS full checkpoints across both civilization warnings and expiry with replay removed");
    } finally {
        await browser.close();
    }
}
main(...process.argv.slice(2)).catch(error => { console.error(error); process.exitCode = 1; });
