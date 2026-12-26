// A named save and the quick slot must survive independently on one origin.
// Export to a fresh browser context and restore using only the public file picker.
const iced = require("./iced.cjs");
const assert = require("node:assert/strict");
const fs = require("node:fs/promises");
const { chromium } = require("playwright-core");

async function main(url) {
    const browser = await chromium.launch({headless: true,
        args: ["--enable-unsafe-swiftshader", "--use-angle=swiftshader"]});
    const errors = [];
    const visit = async () => {
        const page = await browser.newPage({viewport: {width: 1280, height: 800}});
        page.setDefaultTimeout(45000);
        page.on("pageerror", e => errors.push(e.message));
        await page.goto(url + "?renderer=gl");
        await iced.widget(page, "single_player");
        return page;
    };
    try {
        const p = await visit();
        await iced.start(p);
        await p.waitForFunction(() => document.querySelector("#epoch").textContent.includes("Prehistoric"));
        await p.keyboard.press("F3");
        await p.waitForSelector("#paused");
        await p.keyboard.press("Tab");
        await p.keyboard.press("Control+3");
        await p.keyboard.press("Period");
        await p.click("#menu");
        await p.click("#manage");
        await p.fill("#save-name", "Northern outpost");
        await p.click("#write");
        const named = p.locator("#slots article").filter({hasText: "Northern outpost"});
        await named.waitFor();
        const clock = await p.textContent("#clock");
        await p.click("#archive-close");
        await p.click("#resume");
        await p.keyboard.press("KeyH");
        await p.keyboard.press("F4");
        await p.waitForFunction(() => document.querySelector("#notice").textContent.startsWith("Saved"));
        await p.click("#menu");
        await p.click("#manage");
        await named.waitFor();
        assert.equal(await p.locator("#slots article").count(), 2);
        const [download] = await Promise.all([
            p.waitForEvent("download"), named.getByText("Export").click()
        ]);
        assert.match(download.suggestedFilename(), /Northern outpost\.eeweb$/);
        const buffer = await fs.readFile(await download.path());
        assert.ok(buffer.length > 1000);
        await named.getByText("Delete").click();
        await named.getByText("Confirm").click();
        await named.waitFor({state:"detached"});
        assert.equal(await p.locator("#slots article").count(), 1);
        await p.click("#archive-close");
        await p.click("#resume");
        await p.keyboard.press("Tab");
        await p.keyboard.press("Shift+F4");
        await p.click("#accept");
        await p.waitForSelector("#paused");
        await p.waitForFunction(() => document.querySelector("#selection").textContent.includes("Capitol"));
        await p.context().close();

        const other = await visit();
        await iced.saved(other);
        await other.waitForSelector("#slots p");
        const file = {name: "test.eeweb", mimeType: "application/octet-stream"};
        await other.setInputFiles("#file", {...file, buffer: buffer.subarray(0, 12)});
        await other.waitForFunction(() => document.querySelector("#archive-status").textContent.includes("Incomplete"));
        const wrong = Buffer.from(buffer);
        const version = wrong.indexOf('"version":"') + '"version":"'.length;
        assert.ok(version > 12);
        wrong[version] = 88;
        await other.setInputFiles("#file", {...file, buffer: wrong});
        await other.waitForFunction(() => document.querySelector("#archive-status").textContent.includes("different game build"));
        await other.setInputFiles("#file", {...file, buffer});
        await other.waitForSelector("#paused");
        assert.equal(await other.textContent("#clock"), clock);
        assert.match(await other.textContent("#selection h3"), /Citizen/);
        await other.waitForSelector('#groups [data-value="3"]');
        await other.keyboard.press("KeyH");
        assert.match(await other.textContent("#selection h3"), /Capitol/);
        await other.keyboard.press("Digit3");
        assert.match(await other.textContent("#selection h3"), /Citizen/);
        // A failed write must leave the running match intact.
        await other.evaluate(() => {
            const transaction = IDBDatabase.prototype.transaction;
            IDBDatabase.prototype.transaction = function(names, mode, ...args) {
                if (mode === "readwrite") throw new DOMException("Out of space", "QuotaExceededError");
                return transaction.call(this, names, mode, ...args);
            };
        });
        await other.keyboard.press("F4");
        await other.waitForFunction(() => document.querySelector("#notice").textContent.includes("Save failed"));
        assert.match(await other.textContent("#selection h3"), /Citizen/);
        await other.click("#menu");
        await other.click("#exit");
        await other.click("#accept");
        await iced.saved(other);
        await other.waitForSelector("#slots p");
        assert.equal(await other.locator("#slots article").count(), 0);
        assert.deepEqual(errors, []);
        console.log("PASS named and quick saves, removal, quick load, invalid file, version mismatch, fresh-profile import, groups and failed write");
    } finally {
        await browser.close();
    }
}
main(...process.argv.slice(2)).catch(e => { console.error(e); process.exitCode = 1; });
