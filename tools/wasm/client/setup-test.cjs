// Launch a custom random map from the desktop Iced screens. All pointer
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
        const config = await (await page.request.get(url + "match.json")).json();
        assert.ok(!config.maps && !config.duels);
        assert.equal(config.setup.snapshot.slots.length, 16);
        assert.ok(config.setup.snapshot.combos[1].options.length > 4);
        const limit = config.setup.snapshot.combos[5];
        assert.equal(limit.options[limit.selected], "2000");
        assert.equal(limit.options.at(-1), "10000");
        assert.equal(limit.options[99], "5000");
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
        await iced.widget(page, "unit_limit", "2000");
        await iced.widget(page, "engine_1", "Classic");
        await iced.widget(page, "player_type_7", "Closed");
        await iced.widget(page, "player_type_8", "Closed");
        await iced.widget(page, "player_type_15", "Closed");
        await click("player_type_15");
        const [, , px, py, pw, ph] = await iced.widget(page, "combo_popup");
        await page.mouse.click(px + pw / 2, py + ph / 2);
        await iced.widget(page, "player_type_15", "Computer");
        await iced.widget(page, "engine_15", "Classic");
        await lastOption("citizens_15", "20", true);
        await iced.widget(page, "player_type_7", "Closed");
        await shot("setup-sixteen-slots");
        await lastOption("player_type_15", "Closed", false);
        await iced.widget(page, "engine_1", "Classic");
        await lastOption("engine_1", "Age of AI", false);
        await click("engine_1");
        const [, , x, y, w] = await iced.widget(page, "combo_popup");
        await page.mouse.click(x + w / 2, y + 11);
        await iced.widget(page, "engine_1", "Classic");
        // The desktop menu includes Random Epoch after Space Age.
        await click("epoch_start");
        const [, , left, top, width, height] = await iced.widget(page, "combo_popup");
        await page.mouse.move(left + width / 2, top + height / 2);
        for (let i = 0; i < 5; i++) await page.mouse.wheel(0, 180);
        await page.mouse.click(left + width / 2, top + height - 31);
        await iced.widget(page, "epoch_start", "Space Age");
        await iced.widget(page, "epoch_end", "Space Age");
        await shot("setup");
        await click("start_game");
        await iced.match(page, "epoch", "^Space Age$");
        await page.keyboard.press("F3");
        assert.match(await page.getAttribute("#world", "aria-label"), /Classic . Medium/);
        assert.deepEqual(starts, []);
        assert.equal(await page.evaluate(() => localStorage.getItem("ee.name")), "Scout");
        assert.deepEqual(errors, []);
        console.log("PASS desktop Iced forms 12, 6, 26, name, back, all 16 slots, Classic default, Age of AI selection, Space Age Classic start");
    } catch (e) {
        console.log(errors, (await page.getAttribute("#front","data-controls"))?.slice(-780));
        await shot("failure");
        throw e;
    } finally { await browser.close(); }
}
main(...process.argv.slice(2)).catch(e => {console.error(e); process.exitCode=1;});
