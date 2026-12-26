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
        await page.addScriptTag({path: path.join(__dirname, "test-worker.js")});
        const {revision} = await (await page.request.get(url + "match.json")).json();
        const rules = await page.evaluate(() => fixture({duel:true}));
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
            // Give the guest a different language without touching the shared launch.
            const {catalog, unpack} = await import("./network.js");
            const {assets, languages} = await catalog("match.json");
            const {strings,lobby} = await (await unpack(new URL(assets,location.href),languages.translations.fr)).json();
            await Promise.all(self.peers.map(({ask, seat}) => ask({
                ...args, seat, translation:seat ? {tag:"fr", strings, lobby} : undefined,
            })));
        }, {start:rules, revision});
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
        // Only the guest reads the HUD. Local selections must not enter the
        // player's command group, change a checkpoint or reveal the host.
        const ui = (selected, toggle_hidden = false, chat = []) => page.evaluate(async ({selected,toggle_hidden,chat}) => {
            const {reply} = await self.peers[1].ask(JSON.stringify({interface:{selected,toggle_hidden,chat,size:[1216,768]}}));
            const {interface: form, error} = JSON.parse(reply);
            if (error) throw Error(error);
            return {units:form.units, commands:Object.values(form.targets), text:form.snapshot.controls.map(c=>c.text),
                hidden:form.hidden_mode, alpha:Object.values(form.opacity), map:form.map,
                lines:form.snapshot.chat.filter(Boolean).map(({name,text})=>[name,text])};
        }, {selected,toggle_hidden,chat});
        // Exercise the actual displayed rows, including wrapping in a worker
        // that has no native window. The message log stores unsplit text.
        const lines = [["Host","Hello from the map"],["","Hidden units mode"]];
        const concealed = await ui([start[0].mine[0].id],false,lines);
        assert.deepEqual(concealed.lines, lines);
        // Look up the citizens in the actual desktop minimap, using its
        // projection. The guest must see their own color and fog at the host.
        const {runs,map_to_pixel,pixel_to_map} = concealed.map;
        const pixels = runs.flatMap(n=>Array(1+(n>>>24)).fill(n&0xffffff));
        assert.equal(pixels.length,128*128);
        const apply = ([a,b,c,d,e,f],[x,y])=>[x*a+y*b+c,x*d+y*e+f];
        const region = player => {
            const at = player.mine[0].pos;
            const pixel = apply(map_to_pixel,at);
            const world = apply(pixel_to_map,pixel);
            assert.ok(Math.hypot(world[0]-at[0],world[1]-at[1]) < 0.001);
            const [x,y] = pixel.map(Math.floor);
            return [-1,0,1].flatMap(d=>pixels.slice((y+d)*128+x-1,(y+d)*128+x+2));
        };
        assert.ok(region(start[0]).every(c=>c===0));
        assert.ok(region(start[1]).some(c=>c!==0));
        assert.deepEqual(concealed.units, []);
        assert.deepEqual(concealed.commands, []);
        assert.ok(!concealed.text.some(t => /Citizen|Citoyen/.test(t)));
        assert.ok(concealed.text.some(t => /Préhistoire/.test(t)), "Guest HUD must use its local language");
        const selected = start[1].mine.slice(0,2).map(a=>a.id);
        const citizens = await ui(selected);
        assert.equal(citizens.map,null,"Unchanged minimap sent twice");
        assert.deepEqual(citizens.units, selected);
        assert.ok(citizens.commands.some(c => c.Research === 1028));
        const seeThrough = await ui(selected,true);
        assert.equal(seeThrough.hidden,2);
        assert.ok(seeThrough.alpha.length && seeThrough.alpha.every(a=>a>0 && a<1));
        assert.deepEqual((await ui(selected,true)).alpha,[]);
        const probe = await turn(0);
        assert.deepEqual(probe, start, "HUD affected the game state");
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
        fs.writeFileSync(path.join(out, "duel.turns.json"), JSON.stringify({start:rules, journal:tape}));
        console.log("PASS two WASM players in English and French, fog, ownership, simultaneous orders, checksums and resignation");
    } finally {
        await browser.close();
    }
}
main(...process.argv.slice(2)).catch(e => {console.error(e); process.exitCode = 1;});
