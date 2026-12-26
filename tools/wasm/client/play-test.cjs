// Drive the same public DOM and canvas controls a player uses. No test hooks in the client.
const iced = require("./iced.cjs");
const assert = require("node:assert/strict");
const path = require("node:path");
const { chromium } = require("playwright-core");

const flags = ["--enable-unsafe-webgpu", "--use-webgpu-adapter=swiftshader",
    "--enable-unsafe-swiftshader", "--use-angle=swiftshader"];

async function main(url, out, ...args) {
    const gl = args.includes("--gl");
    const browser = await chromium.launch({ headless: true, args: args.includes("--hardware") ? [] : flags });
    const page = await browser.newPage({ viewport: { width: 1280, height: 800 } });
    page.setDefaultTimeout(25000);
    const capture = name => page.screenshot({ path: path.join(out, (gl ? "gl-" : "") + name + ".png") });
    const errors = [], original = new Set(), upgrades = new Set();
    page.on("pageerror", e => errors.push(e.message));
    page.on("console", msg => {
        if (msg.type() === "error") errors.push(msg.text().slice(0, 400) + " " + msg.location().url);
    });
    page.on("request", req => {
        const file = new URL(req.url()).pathname;
        if (file.includes("/original/")) original.add(file);
        if (file.includes("/4x/")) upgrades.add(file);
    });
    const until = (selector, pattern) => page.waitForFunction(([key, regex]) =>
        new RegExp(regex).test(document.querySelector(key)?.textContent || ""), [selector, pattern]);
    const press = key => page.keyboard.press(key);
    const click = selector => page.locator(selector).first().click();
    const menu = () => click("#menu");
    const target = async (x, y, button = "left") => {
        const box = await page.locator("#world").boundingBox();
        await page.mouse.click(box.x + box.width / 2 + x, box.y + box.height / 2 + y, { button });
    };
    try {
        await page.goto(url + (gl ? "?renderer=gl" : ""));
        await iced.widget(page, "single_player");
        assert.equal(await page.getAttribute("#front","data-textures"), "original");
        const graphics = pattern => page.waitForFunction(pattern =>
            new RegExp(pattern).test(document.querySelector("#world").dataset.graphics || ""), pattern);
        const inFullscreen = value => page.waitForFunction(flag => Boolean(document.fullscreenElement) === flag, value);
        await press("Alt+Enter");
        await inFullscreen(true);
        await press("F11");
        await inFullscreen(false);
        await capture("menu");
        await iced.start(page);
        await until("#epoch", "Prehistoric");
        await press("F3");
        await page.waitForSelector("#paused");
        await menu();
        await iced.click(page, "game_settings");
        await graphics("[1-9][0-9]* originals .* 0 enhanced$");
        const status = await page.getAttribute("#world","data-graphics");
        if (gl) assert.match(status, /WebGL 2/);
        assert.equal(upgrades.size, 0, "4x request without consent");
        await iced.widget(page,"texture_resolution","Textures: Original");
        await capture("settings");
        await iced.choose(page,"window_mode",0,"Display: Full Screen");
        await iced.choose(page,"texture_resolution",1,"Textures: 4x Upscale");
        await iced.click(page,"ok");
        await inFullscreen(true);
        await graphics("[1-9][0-9]* enhanced");
        assert.ok(upgrades.size > 0);
        await iced.click(page,"game_settings");
        await iced.widget(page,"texture_resolution","Textures: 4x Upscale");
        await iced.choose(page,"window_mode",1,"Display: Windowed");
        await iced.choose(page,"texture_resolution",0,"Textures: Original");
        await iced.click(page,"ok");
        await inFullscreen(false);
        await graphics("0 enhanced");
        await iced.click(page, "return_to_game");
        await page.waitForSelector("#lobby", {state:"hidden"});
        await press("Alt+Enter");
        await inFullscreen(true);
        await press("Escape");
        await inFullscreen(false);
        assert.equal(await page.isVisible("#lobby"), false);
        await capture("start");
        // At this viewport Green Valley starts centered over the Capitol.
        await target(0, -15);
        await until("#selection", "Capitol");
        assert.equal(await page.textContent('[data-action="tech"][data-value="1074"] kbd'), "C");
        await page.locator('[data-action="tech"][data-value="1074"] img').evaluate(img => img.decode());
        assert.equal(await page.locator('[data-action="tech"][data-value="1"]').count(), 1);
        assert.equal(await page.textContent('[data-value="1"] .progress'), "0/2");
        await press("KeyC");
        await until("#stock span:first-child b", "^750$");
        await click('[data-action="tech"][data-value="1074"]');
        await until("#stock span:first-child b", "^700$");
        await click('[data-action="cancel-queued"]');
        await until("#stock span:first-child b", "^750$");
        // The engine promotes the remaining queue entry on its next physics tick.
        await press("F3");
        await page.waitForSelector('[data-action="cancel-current"]');
        await press("F3");
        await page.waitForSelector("#paused");
        await click('[data-action="cancel-current"]');
        await until("#stock span:first-child b", "^800$");
        await click('[data-action="tech"][data-value="1074"]');
        await until("#stock span:first-child b", "^750$");
        await press("Tab");
        await until("#selection", "Citizen");
        await press("Shift+Tab");
        await until("#selection h3", "Citizen . 2");
        await press("Control+2");
        await press("KeyH");
        await until("#selection", "Capitol");
        await press("Tab");
        await until("#selection h3", "^Citizen$");
        assert.equal(await page.textContent('[data-action="stop"] kbd'), "P");
        assert.equal(await page.textContent('[data-action="garrison"] kbd'), "G");
        await page.locator('[data-action="stop"] img').evaluate(img => img.decode());
        await press("KeyG");
        await until("#intent", "Choose a building to add citizens");
        await press("Escape");
        await press("Control+1");
        await page.waitForSelector('#groups [data-value="1"]');
        await press("Alt+2");
        await until("#selection h3", "Citizen . 2");
        await press("Digit1");
        await until("#selection h3", "^Citizen$");
        assert.equal(await page.textContent('[data-action="tech"][data-value="1069"] kbd'), "E");
        assert.equal(await page.locator('[data-action="tech"][data-value="1025"]').count(), 0);
        assert.equal(await page.locator('[data-action="tech"][data-value="1053"]').count(), 0);
        assert.equal(await page.locator('[data-action="tech"][data-value="1028"] .advance').count(), 1);
        await press("KeyE");
        await until("#intent", "Place House");
        // First citizen stands at 47,52. Place on the open tile at 45,51.
        await target(-61, -70);
        await until("#stock span:nth-child(2) b", "^700$");
        await press("Home");
        await press("Digit1");
        await target(-150, 40, "right");
        await press("F3");
        await page.waitForSelector("#paused", { state: "hidden" });
        await until("#clock", "00:0[5-9]|00:[1-9]");
        await press("F3");
        await press("F4");
        await until("#notice", "Saved|Save failed");
        assert.match(await page.textContent("#notice"), /^Saved/);
        const clock = await page.textContent("#clock");
        await page.reload();
        await iced.load(page);
        await page.waitForSelector("#paused");
        assert.equal(await page.textContent("#clock"), clock);
        assert.equal(await page.textContent("#stock span:nth-child(2) b"), "700");
        await press("Home");
        const box = await page.locator("#world").boundingBox();
        await page.mouse.move(box.x + 220, box.y + 30);
        await page.mouse.down();
        await page.mouse.move(box.x + box.width - 220, box.y + box.height - 20, { steps: 6 });
        await page.mouse.up();
        await until("#selection", "Citizen ×");
        await page.mouse.move(640, 330);
        await page.mouse.wheel(0, -120);
        await capture("selection");
        await menu();
        await iced.click(page, "resign");
        await iced.click(page, "ok");
        await iced.message(page, "Defeat");
        await iced.click(page, "ok");
        await iced.widget(page, "single_player");
        assert.deepEqual(errors, []);
        console.log("PASS", browser.version(), status, original.size, "original PNGs,", upgrades.size,
            "4x, build, train, groups, move, IndexedDB restore at", clock, "and end of match");
    } catch (e) {
        await capture("failed");
        console.error(errors.slice(0, 4), (await page.innerText("body")).slice(-650));
        throw e;
    } finally {
        await browser.close();
    }
}
main(...process.argv.slice(2)).catch(error => { console.error(error); process.exitCode = 1; });
