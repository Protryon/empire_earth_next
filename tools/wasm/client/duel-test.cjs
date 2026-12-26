// Two independent WebAssembly sessions consume the same ordered turn list.
// Only presentation, visibility and the local order feedback may differ.
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const {chromium} = require("playwright-core");

async function main(url, out) {
    const browser = await chromium.launch();
    try {
        const page = await browser.newPage();
        await page.goto(url);
        const {duels, revision} = await (await page.request.get(url + "match.json")).json();
        assert.equal(new Set(duels.map(d => d.key)).size, 60);
        assert.equal(new Set(duels.map(d => [d.kind, d.age].join("-"))).size, 60);
        const scenario = "duel-valley-0";
        const turn = (ticks, first = [], second = []) => page.evaluate(async request => {
            const frames = await Promise.all(self.peers.map(peer => peer.ask(JSON.stringify(request))));
            return frames.map(({reply}) => {
                const {frame, error} = JSON.parse(reply);
                if (error) throw Error(error);
                const {pt, ms, checksum, inputs, local, players, result, visibility, notices, actors} = frame;
                return {pt, ms, checksum, inputs, local, players, result, visibility, notices,
                    mine:actors.filter(a => a.owner === local && a.class === 32)};
            });
        }, {ticks, players:[first, second]});
        await page.evaluate(async args => {
            self.peers = [0, 1].map(seat => {
                const worker = new Worker("worker.js");
                const ask = command => new Promise((resolve, reject) => {
                    const timer = setTimeout(() => reject(Error("Worker timed out")), 60000);
                    worker.onerror = e => reject(Error(e.message));
                    worker.onmessage = ({data}) => {
                        if (data.error) return reject(Error(data.error));
                        if (!data.ready && !data.reply) return;
                        clearTimeout(timer);
                        resolve(data);
                    };
                    worker.postMessage(command);
                });
                return {ask, seat};
            });
            await Promise.all(self.peers.map(({ask, seat}) => ask({...args, seat})));
        }, {scenario, revision});
        const tape = [];
        async function both(ticks, a = [], b = []) {
            const frames = await turn(ticks, a, b);
            assert.deepEqual(frames.map(f => f.local), [1, 2]);
            const [host, guest] = frames;
            for (const key of ["pt", "ms", "checksum", "inputs"]) assert.equal(host[key], guest[key], key);
            for (const [i, player] of host.players.entries()) {
                assert(player.human);
                for (const key of ["resources", "population", "result", "epoch", "slot"]) {
                    assert.deepEqual(player[key], guest.players[i][key], key);
                }
            }
            tape.push({request:{ticks, players:[a,b]}, pt:host.pt, ms:host.ms, checksum:host.checksum,
                inputs:host.inputs, results:frames.map(f => f.result)});
            return frames;
        }
        const start = await both(0);
        assert.notEqual(start[0].visibility, start[1].visibility);
        assert.deepEqual(start[0].players.map(p => p.slot), [254, 0]);
        const move = ({mine:[actor]}) => {
            const [x, y] = actor.pos;
            return {kind:"move", units:[actor.id], at:[x + (x < 60 ? 6 : -6), y]};
        };
        const invalid = await both(4, [move(start[1])]);
        assert.equal(invalid[0].inputs, start[0].inputs);
        assert(invalid[0].notices.length && !invalid[1].notices.length);
        const moved = await both(5, [move(start[0])], [move(start[1])]);
        assert.equal(moved[0].inputs, start[0].inputs + 4);
        let later;
        for (let i = 0; i < 3; i++) later = await both(14);
        for (const [i, view] of start.entries()) {
            const before = view.mine[0];
            const after = later[i].mine.find(a => a.id === before.id);
            assert.notDeepEqual(after.pos, before.pos);
        }
        const final = await both(8, [], [{kind:"resign"}]);
        assert.deepEqual(final.map(f => f.result), ["Victory", "Defeat"]);
        fs.writeFileSync(path.join(out, scenario + ".turns.json"), JSON.stringify(tape));
        console.log("PASS two WASM players, fog, ownership, simultaneous orders, checksums and resignation");
    } finally {
        await browser.close();
    }
}
main(...process.argv.slice(2)).catch(e => {console.error(e); process.exitCode = 1;});
