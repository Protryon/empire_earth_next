// Human input through the browser worker, including the distinction between
// an ordinary click on the Capitol and the explicit Garrison command.
const assert = require("node:assert/strict");
const path = require("node:path");
const { chromium } = require("playwright-core");

async function main(url) {
    const browser = await chromium.launch({ headless: true });
    try {
        const page = await browser.newPage();
        await page.goto(url);
        await page.addScriptTag({ path: path.join(__dirname, "test-worker.js") });
        const stats = await page.evaluate(async () => {
            const match = window.connectSimulation();
            await match.send({ start: await fixture() });
            let f;
            const step = async (ticks, ...orders) => {
                ({ frame: f } = await match.step({ ticks, orders }));
                if (f.notices.length) throw Error(f.notices.join(", "));
            };
            const owned = (...classes) => f.actors.filter(a => a.owner === f.local && a.commandable && classes.includes(a.class));
            const ids = (...classes) => owned(...classes).map(a => a.id);
            const head = () => owned(41)[0];
            const food = () => f.players[0].resources[0];
            await step(0);
            const workers = ids(32, 480);
            const capitol = ids(41);
            const first = workers.slice(0, 1);
            const garrison = head().garrisoned;
            const refund = [food()];
            await step(14, { kind: "research", units: capitol, tech: 1074, queued: true });
            refund.push(food());
            await step(14, { kind: "cancel-queued", units: capitol, tech: 1074 });
            refund.push(food());
            await step(14, { kind: "cancel-current", units: capitol, tech: head().current });
            refund.push(food());
            await step(14, { kind: "cancel-queued", units: capitol, tech: 1074, queued: true },
                { kind: "place", tech: 1071, units: workers, at: [46, 52] });
            refund.push(food());
            for (let i = 0; i < 5; i++) await step(140);
            const hall = owned(34).find(a => a.built);
            if (!hall) throw Error("Barracks incomplete");
            const train = { kind: "research", units: [hall.id], tech: 1073 };
            await step(14, train, train);
            for (let i = 0; i < 6; i++) await step(210);
            const units = ids(20);
            await step(14, { kind: "behavior", value: 1, units }, { kind: "formation", value: 3, units });
            const stance = owned(20).map(a => a.behavior);
            await step(180, { kind: "patrol", units, at: [42, 50] }, { kind: "patrol", units, at: [43, 46] });
            const moved = owned(20).every(a => a.pos[1] < 50);
            const target = { units: first, target: head().id, at: head().pos.slice(0, 2) };
            await step(180, { kind: "context", ...target });
            const clicked = head().garrisoned - garrison;
            await step(180, { kind: "garrison", ...target });
            const entered = head().garrisoned - garrison;
            await step(112, { kind: "delete", units });
            match.stop();
            return { refund, site: hall.pos.slice(0, 2), stance, moved, clicked, entered, remaining: ids(20).length };
        });
        assert.deepEqual(stats, {
            refund: [800, 550, 600, 650, 800], site: [46, 52], stance: [1, 1], moved: true,
            clicked: 0, entered: 1, remaining: 0,
        });
        console.log("PASS current and queued refunds, centered building, stance, patrol, context click and garrison");
    } finally {
        await browser.close();
    }
}
main(process.argv[2]).catch(e => { console.error(e); process.exitCode = 1; });
