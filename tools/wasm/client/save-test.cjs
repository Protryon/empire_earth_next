const { chromium } = require("playwright-core");
const assert = require("node:assert/strict");

async function main(url) {
    const browser = await chromium.launch({ headless: true });
    try {
        const page = await browser.newPage();
        await page.goto(url);
        const result = await page.evaluate(async () => {
            function connect() {
                const worker = new Worker("worker.js");
                const send = request => new Promise((resolve, reject) => {
                    const timer = setTimeout(() => reject(Error("Worker response timeout")), 90000);
                    worker.onerror = event => reject(Error(event.message));
                    worker.onmessage = ({data}) => {
                        if (data.ready || data.reply || data.error) {
                            clearTimeout(timer);
                            if (data.error) reject(Error(data.error));
                            else resolve(data);
                        }
                    };
                    worker.postMessage(request);
                });
                const step = async request => {
                    const { reply, checkpoint } = await send(JSON.stringify(request));
                    const { frame, error } = JSON.parse(reply);
                    if (error) throw Error(error);
                    return { frame, checkpoint };
                };
                return { send, step, stop: () => worker.terminate() };
            }
            const first = connect();
            const scenario = "valley";
            await first.send({ scenario });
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
            const second = connect();
            await second.send({ scenario, resume: start.checkpoint });
            after.push(sample((await second.step({ map: true })).frame));
            for (const command of commands) after.push(sample((await second.step(command)).frame));
            second.stop();
            return { before, after, size: start.checkpoint.byteLength };
        });
        assert.deepEqual(result.after, result.before);
        console.log("PASS", result.size, "bytes, identical in a fresh worker through tick", result.before.at(-1)[0]);
    } finally {
        await browser.close();
    }
}
main(process.argv[2]).catch(error => { console.error(error); process.exitCode = 1; });
