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
        await iced.click(p, "save_game");
        await iced.click(p, "save_name");
        await p.keyboard.press("Control+a");
        await p.keyboard.type("Northern outpost");
        await iced.widget(p, "save_name", "Northern outpost");
        await iced.click(p, "save");
        await p.waitForSelector("#lobby", {state:"hidden"});
        const clock = await p.textContent("#clock");
        await p.keyboard.press("KeyH");
        await p.waitForSelector("#notice", {state:"hidden"});
        await p.keyboard.press("F4");
        await p.waitForSelector("#notice");
        assert.match(await p.textContent("#notice"), /^Saved/);
        await p.click("#menu");
        await iced.click(p, "play_saved_game");
        const [, selected, x, y] = await iced.list(p, 2);
        assert.equal(selected, "Quick save");
        await p.mouse.click(x + 60, y + 25);
        await iced.widget(p, "file_list", "Northern outpost");
        const [download] = await Promise.all([
            p.waitForEvent("download"), p.keyboard.press("Control+s")
        ]);
        assert.match(download.suggestedFilename(), /Northern outpost\.eeweb$/);
        const buffer = await fs.readFile(await download.path());
        assert.ok(buffer.length > 1000);
        await iced.click(p, "delete");
        await iced.click(p, "no");
        await iced.list(p, 2);
        await iced.click(p, "delete");
        await iced.click(p, "ok");
        await iced.list(p, 1);
        await iced.click(p, "cancel");
        await iced.click(p, "return_to_game");
        await p.waitForSelector("#lobby", {state:"hidden"});
        await p.keyboard.press("Tab");
        await p.keyboard.press("Shift+F4");
        await iced.click(p, "ok");
        await p.waitForSelector("#paused");
        await p.waitForFunction(() => document.querySelector("#selection").textContent.includes("Capitol"));
        await p.context().close();

        const other = await visit();
        await iced.saved(other);
        await iced.list(other, 0);
        const file = {name: "test.eeweb", mimeType: "application/octet-stream"};
        const open = async buffer => {
            const [chooser] = await Promise.all([other.waitForEvent("filechooser"), other.keyboard.press("Control+o")]);
            await chooser.setFiles({...file, buffer});
        };
        await open(buffer.subarray(0, 12));
        await iced.message(other, "Incomplete");
        await iced.click(other, "ok");
        await iced.list(other, 0);
        const wrong = Buffer.from(buffer);
        const version = wrong.indexOf('"version":"') + '"version":"'.length;
        assert.ok(version > 12);
        wrong[version] = 88;
        await open(wrong);
        await iced.message(other, "different game build");
        await iced.click(other, "ok");
        await iced.list(other, 0);
        // Simulate the same opening after an AI script update. A changed
        // pack hash is allowed when the engine reproduces the saved state.
        const older = Buffer.from(buffer);
        older[version] = older[version] === 97 ? 98 : 97;
        await open(older);
        await other.waitForSelector("#paused");
        assert.match(await other.textContent("#notice"), /Save verified/);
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
        await iced.click(other, "exit_game");
        await iced.click(other, "ok");
        await iced.saved(other);
        await iced.list(other, 0);
        assert.deepEqual(errors, []);
        console.log("PASS named and quick saves, removal, quick load, invalid file, version mismatch, fresh-profile import, groups and failed write");
    } finally {
        await browser.close();
    }
}
main(...process.argv.slice(2)).catch(e => { console.error(e); process.exitCode = 1; });
