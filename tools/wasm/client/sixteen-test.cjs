// Run independent copies of a full room on the host and two remote seats.
// All 16 human players receive an order list, including idle peers.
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
        const {rounds, tape} = await page.evaluate(async () => {
            const {revision, setup} = await (await fetch("match.json")).json();
            const start = await fixture({classic:true});
            const {selection} = start;
            if (selection.players.length !== 16) throw Error("Expected 16 slots in the match catalog");
            selection.choices[0] = 4; // Huge
            const limits = setup.snapshot.combos[5].options;
            if (limits.at(-1) !== "10000") throw Error("Expected a shared population cap of 10,000");
            selection.choices[5] = limits.length - 1;
            start.guests = selection.players.slice(1).map((_, i) => ({name:"Player " + (i+2), color:i+1}));
            for (const row of selection.players.slice(1)) row.line = 1;
            const seats = [0, 8, 15];
            const peers = seats.map(() => connectSimulation());
            const players = Array.from({length:16}, () => []);
            const journal = [];
            const step = async ticks => {
                const request = structuredClone({ticks, players});
                const frames = await Promise.all(peers.map(async peer => {
                    const {frame} = await peer.step(request);
                    const {pt, ms, checksum, inputs, local, result} = frame;
                    const citizen = frame.actors.find(a => a.owner === local && a.class === 32);
                    return {pt, ms, checksum, inputs, local, result, humans:frame.players.filter(p=>p.human).length, citizen};
                }));
                const {pt, ms, checksum, inputs} = frames[0];
                const results = Array(16).fill("");
                for (const [i, frame] of frames.entries()) results[seats[i]] = frame.result;
                journal.push({request, pt, ms, checksum, inputs, results});
                return frames;
            };
            try {
                await Promise.all(peers.map((peer, i) => peer.send({start, revision, seat:seats[i]})));
                const initial = await step(0);
                for (const [i, {citizen}] of initial.entries()) {
                    if (!citizen) throw Error("Missing starting citizen for seat " + seats[i]);
                    const [x,y] = citizen.pos;
                    players[seats[i]].push({kind:"move", units:[citizen.id], at:[x+(x < 64 ? 4 : -4), y]});
                }
                const issued = await step(5);
                for (const commands of players) commands.length = 0;
                const later = await step(10);
                players[0].push({kind:"resign"});
                const partial = await step(8);
                players[0].length = 0;
                for (let i = 1; i < 15; i++) players[i].push({kind:"resign"});
                const final = await step(8);
                return {rounds:[initial, issued, later, partial, final], tape:{start, journal}};
            } finally {
                peers.forEach(peer => peer.stop());
            }
        });
        for (const round of rounds) {
            assert.deepEqual(round.map(frame => frame.local), [1, 9, 16]);
            for (const frame of round) {
                assert.equal(frame.humans, 16);
                for (const key of ["pt", "ms", "checksum", "inputs"]) assert.equal(frame[key], round[0][key], key);
            }
        }
        assert.equal(rounds[1][0].inputs, rounds[0][0].inputs + 6, "all three moves should be accepted");
        assert.ok(rounds[2][0].pt > rounds[1][0].pt);
        assert.deepEqual(rounds[3].map(frame => frame.result), ["", "", ""]);
        assert.deepEqual(rounds[4].map(frame => frame.result), ["Defeat", "Defeat", "Victory"]);
        fs.writeFileSync(path.join(out, "sixteen.turns.json"), JSON.stringify(tape));
        console.log("PASS 16-human WASM match with orders and resignations through a player 16 victory");

        const roster = await page.evaluate(async () => {
            const start = await fixture({classic:true, seed:7});
            const {setup} = await (await fetch("match.json")).json();
            start.selection.choices[0] = 4;
            start.selection.color = 15;
            for (const [i, row] of start.selection.players.entries()) {
                if (!i) continue;
                row.line = 1;
                row.engine = i % 2 ? setup.engines.indexOf("ageofai") : 0;
            }
            const sample = ({pt,checksum,inputs,players}) => [pt,checksum,inputs,players.map(p => [p.color,p.population])];
            const first = connectSimulation();
            await first.send({start});
            const {frame,checkpoint} = await first.step({ticks:120, save:true});
            if (frame.save_fallback || !checkpoint || frame.players.length !== 16) throw Error("Missing full roster save");
            const expected = [sample(frame),sample((await first.step({ticks:55})).frame)];
            first.stop();
            const second = connectSimulation();
            await second.send({start, resume:checkpointOnly(checkpoint).save});
            const actual = [sample((await second.step({})).frame),sample((await second.step({ticks:55})).frame)];
            second.stop();
            return {expected, actual};
        });
        assert.deepEqual(roster.actual, roster.expected);
        console.log("PASS one human and 15 mixed AI opponents restored with the same colors, populations and checksums");
    } finally {
        await browser.close();
    }
}
main(...process.argv.slice(2)).catch(error => {console.error(error); process.exitCode = 1;});
