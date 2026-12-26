// Test the published JS and WASM through a browser with controlled network failures.
const iced = require("./iced.cjs");
const assert = require("node:assert/strict");
const {chromium} = require("playwright-core");

async function main(url) {
    const browser = await chromium.launch({headless: true});
    try {
        const page = await browser.newPage();
        page.setDefaultTimeout(60000);
        const failures = [];
        page.on("pageerror", e => failures.push(e.message));
        const config = await (await page.request.get(url + "match.json")).json();
        assert.match(config.revision, /^[a-f0-9]{64}$/);
        let mode = "menu", catalogs = 0, parts = 0, maps = 0, programs = 0;
        await page.route("**/match.json", async route => {
            if (!catalogs++) return route.fulfill({status: 503});
            if (mode === "updated") return route.fulfill({json: {...config, revision: "new-release"}});
            return route.continue();
        });
        // The WASM MIME type can be missing on a development server.
        await page.route("**/ee_web_sim.wasm", async route => {
            if (mode !== "recover") return route.continue();
            if (!programs++) return route.fulfill({status: 503});
            const response = await route.fetch();
            await route.fulfill({response, contentType: "application/octet-stream"});
        });
        await page.route("**/*.ees", async route => {
            if (mode === "recover" && !maps++) return route.abort("connectionreset");
            return route.continue();
        });
        const name = config.parts[0].name;
        await page.route("**/" + name, async route => {
            parts++;
            if (mode === "missing") return route.fulfill({status: 404});
            if (mode === "damaged" || (mode === "recover" && parts === 1)) {
                const response = await route.fetch();
                const changed = Buffer.from(await response.body());
                changed[changed.length - 1] ^= 1;
                return route.fulfill({response, body: changed});
            }
            return route.continue();
        });
        await page.goto(url + "?renderer=gl");
        await iced.widget(page, "single_player");
        assert.equal(catalogs, 2);
        async function reject(state, reason, attempts) {
            mode = state;
            parts = 0;
            await iced.start(page);
            await page.waitForFunction(text => document.querySelector("#setup-message").textContent.includes(text), reason);
            await iced.widget(page, "single_player");
            assert.equal(parts, attempts);
        }
        await reject("updated", "Refresh the page", 0);
        await reject("missing", "HTTP 404", 1);
        await reject("damaged", "checksum mismatch", 3);
        mode = "recover";
        parts = 0;
        await iced.start(page);
        await page.waitForFunction(() => document.querySelector("#epoch").textContent.includes("Prehistoric"));
        assert.deepEqual([parts, maps, programs], [2, 2, 2]);
        assert.deepEqual(failures, []);
        console.log("PASS build change, missing file, corrupt data, bounded retries, offline reset, WASM MIME fallback");
    } finally {
        await browser.close();
    }
}
main(process.argv[2]).catch(e => {console.error(e); process.exitCode = 1;});
