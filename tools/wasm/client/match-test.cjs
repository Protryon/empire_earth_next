// Exercise full games without a debug win command, resignation, or AI intervention.
// The native runner replays every batch and checks the resulting lockstep samples.
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const { chromium } = require("playwright-core");

async function play({start, active}) {
    const match = window.connectSimulation();
    const journal = [];
    let frame;
    const turn = async (ticks, ...orders) => {
        const request = { ticks, orders };
        ({frame} = await match.step(request));
        if (frame.notices.length) throw Error(frame.notices.join(", "));
        const {pt, ms, inputs, checksum, result} = frame;
        journal.push({request, pt, ms, inputs, checksum, result});
    };
    const owned = (...classes) => frame.actors.filter(a =>
        a.owner === frame.local && a.commandable && classes.includes(a.class));
    const ids = units => units.map(a => a.id);
    const move = units => ({kind: "move", units, at: [31, 29]});
    const train = (producer, tech, queued = false) => ({kind: "research", tech, units: [producer.id], queued});
    const place = (units, tech, at) => ({kind: "place", units, tech, at});
    const attack = (units, target) => ({kind: "attack", units, target: target.id});
    try {
        await match.send({start});
        await turn(0);
        if (!active) {
            // An idle human should eventually lose to the live Lua opponent.
            for (let i = 0; i < 350 && !frame.result; i++) await turn(224);
        } else {
            // Green Valley, Prehistoric, Easy. Approach from the west, build four
            // towers, then train clubmen and rock throwers at the forward barracks.
            const capitol = owned(41)[0];
            const trainFive = train(capitol, 1074, true);
            await turn(112, move(ids(owned(32, 480))), trainFive, trainFive);
            const sites = [[32, 29], [33, 27], [32, 27], [33, 29]];
            const halls = [[31, 28], [32, 26], [31, 30], [33, 25], [30, 28]];
            const citizen = a => a.class === 32 || a.class === 480;
            const priority = a => a.class === 41 ? 0 : a.hp[1] > 500 ? 20 : 12;
            let trained = false, focused;
            for (let i = 0; i < 300 && !frame.result; i++) {
                const force = owned(32, 480, 20, 170);
                const base = force.filter(a => a.pos[1] > 40);
                const front = force.filter(a => a.pos[1] <= 40);
                const towers = owned(47);
                const complete = towers.filter(a => a.built);
                const enemy = frame.actors.filter(a => a.owner === 2 && a.hp[0] > 0 && a.class !== 223)
                    .sort((a, b) => priority(a) - priority(b));
                const target = enemy.find(a => a.class === 41);
                const orders = [];
                if (base.length && i % 5 === 0) orders.push(move(ids(base)));
                if (front[0]?.pos[1] < 33 && towers.length < sites.length && complete.length === towers.length) {
                    orders.push(place(ids(front), 1007, sites[towers.length]));
                }
                // Use only actors currently visible to the player. Focus the tower
                // fire on citizens trying to repair the Capitol.
                const repairer = enemy.filter(a => citizen(a) && Math.hypot(a.pos[0] - 35, a.pos[1] - 28) < 3.4)
                    .sort((a, b) => a.hp[0] - b.hp[0])[0];
                if (repairer && focused !== repairer.id && towers.length) {
                    orders.push(...complete.map(a => attack([a.id], repairer)));
                    focused = repairer.id;
                } else if (!repairer && focused && target) {
                    orders.push(...complete.map(a => attack([a.id], target)));
                    focused = undefined;
                }
                if (front.length && complete.length === sites.length) {
                    const barracks = owned(34)[0];
                    if (!trained && !barracks && i % 3 === 0) {
                        orders.push(place(ids(front.filter(citizen)), 1071, halls[(i / 3) % halls.length]));
                    } else if (!trained && barracks?.built) {
                        for (const tech of [1073, 1073, 1073, 1005, 1005, 1005]) orders.push(train(barracks, tech));
                        orders.push(target ? attack(ids(front), target) : {kind: "move", units: ids(front), at: [35, 28]});
                        trained = true;
                    } else if (trained && i % 4 === 0) {
                        const next = target || enemy.filter(a => a.pos[1] < 36).sort((a, b) => a.hp[0] - b.hp[0])[0];
                        orders.push(next ? attack(ids(front), next) : {kind: "explore", units: ids(front)});
                    }
                }
                await turn(140, ...orders);
            }
            if (!trained) throw Error("Did not complete the forward barracks");
        }
        const end = journal.at(-1);
        const {summary, notices, ...last} = frame;
        if (!summary) throw Error("Missing desktop score report");
        await turn(14);
        const {notices: later, ...current} = frame;
        if (later.length || JSON.stringify(last) !== JSON.stringify(current)) {
            throw Error("A second read changed the terminal frame or repeated the report");
        }
        if (end.pt !== frame.pt || end.checksum !== frame.checksum || end.result !== frame.result) {
            throw Error("Simulation ran past the match result");
        }
        return {journal, results: frame.players.map(p => p.result)};
    } finally {
        match.stop();
    }
}

async function main(url, out) {
    const browser = await chromium.launch({headless: true});
    try {
        const page = await browser.newPage();
        await page.goto(url);
        await page.addScriptTag({path: path.join(__dirname, "test-worker.js")});
        for (const active of [true, false]) {
            const start = await page.evaluate(active => fixture({difficulty: active ? 0 : 1}), active);
            const {journal, results} = await page.evaluate(play, {start, active});
            const end = journal.at(-1);
            assert.equal(end.result, active ? "Victory" : "Defeat");
            assert.deepEqual(results, active ? [1, 2] : [2, 1]);
            assert.equal(journal.some(turn => turn.request.orders.length > 0), active);
            // Even an idle player receives two warnings and the civilization lock.
            if (active) assert.ok(end.inputs > 3);
            else assert.equal(end.inputs, 3);
            fs.writeFileSync(path.join(out, end.result + ".turns.json"), JSON.stringify({start, journal}));
            console.log("PASS", end.result, "at PT", end.pt, "with", end.inputs, "inputs");
        }
    } finally {
        await browser.close();
    }
}

main(...process.argv.slice(2)).catch(error => { console.error(error); process.exitCode = 1; });
