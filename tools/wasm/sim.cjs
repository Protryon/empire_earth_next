// Trace comparison stays outside the browser. All byte streams are from the
// same fixture revision and contain no game media, wall-clock or host data.
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const { chromium } = require("playwright-core");

function verifyTrace(output, dir) {
    const reference = fs.readFileSync(path.join(dir, "native.txt"), "utf8");
    const trace = reference.match(/\d+ ordered events.*?lockstep [0-9a-f]+ \| trace [0-9a-f]+/);
    assert.ok(trace, "missing native trace");
    const native = trace[0].replace(/ \| presentation .*? \| /, " | ");
    assert.deepEqual(output, [
        "handles PASS | kind, catalog, stale unit and tile",
        "physics PASS | " + native,
        "server PASS | 4096 ticks",
    ]);
}

module.exports = { verifyTrace };

async function replay(page, name) {
    const result = await page.evaluate(async name => {
        const data = name ? await (await fetch("/" + name + ".request")).arrayBuffer() : null;
        const worker = new Worker("/sim-worker.js");
        return new Promise((resolve, reject) => {
            const timeout = setTimeout(() => {
                worker.terminate();
                reject(new Error("worker timed out"));
            }, 90000);
            worker.onerror = e => { clearTimeout(timeout); reject(new Error(e.message)); };
            worker.onmessage = ({ data }) => {
                clearTimeout(timeout);
                resolve({ ...data, bytes: data.bytes?.toBase64() });
            };
            worker.postMessage(data, data ? [data] : []);
        });
    }, name);
    if (result.error || result.diagnostic.length) {
        throw new Error([result.error, ...result.output, ...result.diagnostic].filter(Boolean).join("\n"));
    }
    return result;
}

async function main(url, dir, ...cases) {
    const browser = await chromium.launch({ headless: true });
    let failures = 0;
    try {
        const page = await browser.newPage();
        page.on("pageerror", error => console.error(error));
        await page.goto(url);
        console.log("Chromium", browser.version());
        for (const name of [null, ...cases]) {
            try {
                const result = await replay(page, name);
                if (!name) {
                    verifyTrace(result.output, dir);
                    console.log("PASS", result.output.join("\nPASS "));
                    continue;
                }
                const actual = Buffer.from(result.bytes, "base64");
                const expected = fs.readFileSync(path.join(dir, name + ".expected"));
                if (!actual.equals(expected)) {
                    let i = 0;
                    while (i < actual.length && actual[i] === expected[i]) i++;
                    throw new Error("first difference at byte " + i + ", WASM " + actual[i] +
                                    " vs native " + expected[i] + ", lengths " + actual.length + "/" + expected.length);
                }
                console.log("PASS", name, actual.length, "matching bytes");
            } catch (error) {
                console.error("FAIL", name ?? "in-memory run", error.message);
                failures++;
            }
        }
        assert.equal(failures, 0, "native and WASM must agree on every fixture");
    } finally {
        await browser.close();
    }
}

if (require.main === module) {
    main(...process.argv.slice(2)).catch(error => { console.error(error); process.exitCode = 1; });
}
