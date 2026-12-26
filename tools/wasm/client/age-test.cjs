// Start with five idle citizens, meet the age requirements and earn the food.
// The counter is simulation data. Form 11 offers the next epoch when it becomes available.
const assert = require("node:assert/strict");
const path = require("node:path");
const { chromium } = require("playwright-core");

async function main(url) {
    const browser = await chromium.launch({headless: true});
    try {
        const page = await browser.newPage();
        await page.goto(url);
        await page.addScriptTag({path: path.join(__dirname, "test-worker.js")});
        const stats = await page.evaluate(async () => {
            const game = window.connectSimulation();
            try {
                await game.send({start:await fixture({difficulty:0})});
                let frame;
                const step = async (ticks, ...orders) => {
                    ({frame} = await game.step({ticks, orders}));
                    if (frame.notices.length) throw Error(frame.notices.join(", "));
                };
                const age = id => {
                    const choices = frame.choices.filter(c => c.tech === id && c.producer === 41);
                    if (choices.length !== 1) throw Error("Expected one age button, found " + choices.length);
                    return choices[0];
                };
                const turn = (...orders) => step(224, ...orders);
                await step(0);
                const workers = frame.shortcuts.idle_workers;
                const capitol = frame.shortcuts.town_centers;
                async function panel(selected) {
                    const {interface: {targets, snapshot}} = await game.step({interface: {size:[1216,768], selected}});
                    const controls = snapshot.controls.filter(c => targets[c.control]?.Research != null);
                    return controls.map(c => targets[c.control].Research);
                }
                const start = age(1);
                const initial = await panel(capitol);
                const worker = await panel(workers.slice(0,1));
                await turn(
                    {kind: "place", tech: 1071, units: workers.slice(0, 3), at: [46, 52]},
                    {kind: "place", tech: 1028, units: workers.slice(3), at: [51, 54]}
                );
                for (let i = 0; i < 5; i++) await turn();
                const ready = age(1);
                const unlocked = await panel(capitol);
                const patch = frame.actors.find(a => a.owner === 0 && a.resource === 0 && a.amount > 0);
                if (!patch) throw Error("Settlement did not reveal forage");
                await turn({kind: "context", units: workers, at: patch.pos.slice(0, 2), target: patch.id});
                const food = () => frame.players.find(p => p.human).resources[0];
                for (let i = 0; i < 70 && food() < ready.price[0]; i++) await turn();
                // Charge the order before any of the foragers can deposit more food.
                const stock = food();
                const orderedAt = frame.pt;
                await step(0, {kind: "research", tech: 1, units: capitol});
                if (frame.pt !== orderedAt) throw Error("Unexpected research step duration");
                const spent = stock - food();
                const epoch = () => frame.players.find(p => p.human).epoch;
                for (let i = 0; i < 18 && epoch() === 0; i++) await turn();
                return {pt: frame.pt, epoch: epoch(), citizens: workers.length, start, ready, spent, next: age(2), initial, worker, unlocked, after:await panel(capitol)};
            } finally {
                game.stop();
            }
        });
        assert.equal(stats.citizens, 5);
        assert.equal(stats.start.available, false);
        assert.deepEqual(stats.start.progress, [0, 2]);
        assert.ok(stats.initial.includes(1074) && !stats.initial.includes(1), "unexpected starting Capitol commands");
        assert.ok([1071,1028].every(id => stats.worker.includes(id)), "building controls missing");
        assert.ok(stats.unlocked.includes(1), "Stone Age control did not appear");
        assert.ok(!stats.after.includes(1) && !stats.after.includes(2), "stale age control");
        assert.equal(stats.ready.available, true);
        assert.deepEqual(stats.ready.progress, [2, 2]);
        assert.equal(stats.spent, stats.ready.price[0]);
        assert.equal(stats.epoch, 1);
        assert.equal(stats.next.available, false);
        assert.deepEqual(stats.next.progress, [0, 2]);
        console.log("PASS Stone Age at PT", stats.pt, "after gathering and spending", stats.spent, "food");
    } finally {
        await browser.close();
    }
}

main(...process.argv.slice(2)).catch(error => { console.error(error); process.exitCode = 1; });
