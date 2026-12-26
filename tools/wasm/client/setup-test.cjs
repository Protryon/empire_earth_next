// Launch a non-default opening from the desktop Iced screens. All pointer
// coordinates come from the live widget report, in game pixels.
const assert = require("node:assert/strict");
const path = require("node:path");
const { chromium } = require("playwright-core");
const iced = require("./iced.cjs");

async function main(url, out) {
    const browser = await chromium.launch({headless:true, args:["--enable-unsafe-swiftshader", "--use-angle=swiftshader"]});
    const page = await browser.newPage({viewport:{width:1024, height:768}});
    page.setDefaultTimeout(30000);
    const shot = name => page.screenshot({path: path.join(out, "iced-" + name + ".png")});
    const errors = [], starts = [];
    page.on("pageerror", error => errors.push(error.message));
    page.on("request", req => {
        if (req.url().endsWith(".ees")) starts.push(req.url().split("/").at(-1));
    });
    const click = key => iced.click(page, key);
    const lastOption = async (key, expected, scroll) => {
        await click(key);
        const [, , x, y, w, h] = await iced.widget(page, "combo_popup");
        await page.mouse.move(x + w / 2, y + h / 2);
        if (scroll) for (let i = 0; i < 4; i++) await page.mouse.wheel(0, 160);
        await page.mouse.click(x + w / 2, y + h - 11);
        await iced.widget(page, key, expected);
    };
    try {
        const {maps} = await (await page.request.get(url + "match.json")).json();
        const expected = maps.find(m => m.key === "valley-14-medium-classic");
        await page.goto(url + "?renderer=gl");
        assert.deepEqual(await iced.widget(page, "single_player"), ["single_player", "Single Player", 312, 225, 400, 84]);
        await shot("title");
        await click("single_player");
        await click("back");
        await click("single_player");
        assert.deepEqual(await iced.widget(page, "random_map"), ["random_map", "Play Random Map", 550, 102, 400, 84]);
        await page.mouse.click(342, 159);
        await page.keyboard.press("Control+a");
        await page.keyboard.type("Scout");
        await shot("single");
        await click("random_map");
        await click("cancel");
        await click("random_map");
        await iced.widget(page, "map_type", "Continental");
        await iced.widget(page, "engine_1", "Classic");
        await lastOption("engine_1", "Age of AI", false);
        await click("engine_1");
        const [, , x, y, w] = await iced.widget(page, "combo_popup");
        await page.mouse.click(x + w / 2, y + 11);
        await iced.widget(page, "engine_1", "Classic");
        await lastOption("epoch_start", "Space Age", true);
        await shot("setup");
        await click("start_game");
        await iced.match(page, "epoch", "^Space Age$");
        await page.keyboard.press("F3");
        assert.match(await page.getAttribute("#world", "aria-label"), /Classic . Medium/);
        assert.deepEqual(starts, [expected.name]);
        assert.equal(await page.evaluate(() => localStorage.getItem("ee.name")), "Scout");
        assert.deepEqual(errors, []);
        console.log("PASS desktop Iced forms 12, 6, 26, name, back, Classic default, Age of AI selection, Space Age Classic start");
    } catch (e) {
        console.log(errors, (await page.getAttribute("#front","data-controls"))?.slice(-780));
        await shot("failure");
        throw e;
    } finally { await browser.close(); }
}
main(...process.argv.slice(2)).catch(e => {console.error(e); process.exitCode=1;});
