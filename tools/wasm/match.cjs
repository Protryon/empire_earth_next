// Keep the desktop reference out of the worker. The second run transfers the
// match to a fresh world through a portable checkpoint after its first turn.
const assert = require("node:assert/strict");
const fs = require("node:fs");
const { chromium } = require("playwright-core");

async function replay(page, resume) {
    const result = await page.evaluate(resume => new Promise((resolve, reject) => {
        const worker = new Worker("/match-worker.js");
        const timeout = setTimeout(() => {
            worker.terminate();
            reject(new Error("timed out replaying recorded match"));
        }, 180000);
        worker.onerror = e => { clearTimeout(timeout); reject(new Error(e.message)); };
        worker.onmessage = ({ data }) => { clearTimeout(timeout); resolve(data); };
        worker.postMessage(resume);
    }), resume);
    if (result.error || result.diagnostic.length) {
        throw new Error([result.error, ...result.diagnostic.slice(-12)].filter(Boolean).join("\n"));
    }
    return result.output;
}

async function main(url, reference) {
    const expected = fs.readFileSync(reference, "utf8").trimEnd().split(/\r?\n/);
    assert.match(expected[0], /^LOADED pt=/);
    assert.ok(expected.length > 1, "desktop replay did not advance");
    const browser = await chromium.launch({ headless: true });
    try {
        const page = await browser.newPage();
        await page.goto(url);
        console.log("Chromium", browser.version());
        for (const resume of [false, true]) {
            const label = resume ? "portable restore" : "recorded match";
            const output = await replay(page, resume);
            for (let i = 0; i < Math.max(expected.length, output.length); i++) {
                assert.equal(output[i], expected[i], label + " first different trace row " + (i + 1));
            }
            console.log("PASS", label, expected.length - 1, "advancing batches", output.at(-1));
        }
    } finally {
        await browser.close();
    }
}

main(...process.argv.slice(2)).catch(error => { console.error(error); process.exitCode = 1; });
