// Exercise CSS pointer coordinates, high-DPI drawing and rotation on actual Iced forms.
const assert = require("node:assert/strict");
const path = require("node:path");
const {chromium} = require("playwright-core");
const iced = require("./iced.cjs");

async function main(url, out) {
    const browser = await chromium.launch({args:["--enable-unsafe-swiftshader", "--use-angle=swiftshader"]});
    const phone = {width:390, height:844};
    const wide = {width:844, height:390};
    const page = await browser.newPage({viewport:phone, isMobile:true, hasTouch:true, deviceScaleFactor:3});
    const errors = [];
    page.on("pageerror", err => errors.push(err.message));
    page.setDefaultTimeout(30000);
    async function tap(key) {
        const [, , x, y, w, h] = await iced.widget(page, key);
        const {width, height} = page.viewportSize();
        assert(x >= 0 && x + w <= width + 1 && y >= 0 && y + h <= height + 1, key);
        await page.touchscreen.tap(x + w / 2, y + h / 2);
    }
    async function rotate(viewport, screen) {
        await page.setViewportSize(viewport);
        await page.waitForFunction(({width, height}) => {
            const el = document.querySelector("#front");
            if (!el.dataset.controls || Math.abs(el.width / el.height - width / height) > 0.01) return false;
            const start = JSON.parse(el.dataset.controls).widgets.find(([key]) => key === "start_game");
            return start && start[3] > height * 0.88 && start[3] < height;
        }, viewport);
        await page.screenshot({path:path.join(out, "iced-mobile-" + screen + ".png")});
    }
    try {
        await page.goto(url + "?renderer=gl");
        const [, , x, y, w, h] = await iced.widget(page, "single_player");
        assert(Math.abs(x + w / 2 - phone.width / 2) < 1);
        assert(Math.abs(y + h / 2 - phone.height * 267 / 768) < 1);
        await page.screenshot({path:path.join(out, "iced-mobile-title.png")});
        await tap("single_player");
        await iced.widget(page, "random_map");
        // The desktop player name box has no probe. Use its design coordinates.
        await page.touchscreen.tap(390 * phone.width / 1024, 158 * phone.height / 768);
        await page.waitForFunction(() => document.activeElement.id === "keyboard");
        await page.keyboard.insertText("Nova");
        await page.waitForFunction(() => localStorage.getItem("ee.name")?.includes("Nova"));
        await page.evaluate(() => document.activeElement.dispatchEvent(new InputEvent("beforeinput",
            {bubbles:true, cancelable:true, inputType:"deleteContentBackward"})));
        await page.waitForFunction(() => localStorage.getItem("ee.name")?.endsWith("Nov"));
        await tap("random_map");
        assert.notEqual(await page.evaluate(() => document.activeElement.id), "keyboard");
        await iced.widget(page, "start_game");
        await rotate(wide, "wide");
        await tap("engine_1");
        await iced.widget(page, "combo_popup");
        await tap("engine_1");
        await rotate(phone, "portrait");
        await tap("cancel");
        await tap("back");
        await iced.widget(page, "single_player");
        await tap("single_player");
        await tap("random_map");
        await tap("start_game");
        await iced.match(page, "epoch", "Prehistoric");
        async function hudTap(key, value) {
            const {bounds:[x,y,w,h]} = await iced.control(page,key,value);
            await page.touchscreen.tap(x + w / 2, y + h / 2);
        }
        // Pick the city without any desktop shortcuts. The top panel and
        // lower panels move independently as a phone rotates.
        await page.touchscreen.tap(phone.width / 2, phone.height / 2 - 10);
        await iced.match(page, "selected.name", "Capitol");
        const food = (await iced.state(page)).player.resources[0];
        await hudTap("tech", 1074);
        await iced.match(page, "player.resources.0", "^" + (food - 50) + "$");
        await hudTap("idle");
        await iced.match(page, "selected.name", "Citizen");
        await page.screenshot({path:path.join(out,"iced-mobile-hud.png")});
        await page.setViewportSize(wide);
        await page.waitForFunction(() => JSON.parse(document.querySelector("#hud").dataset.controls)
            .controls.find(c => c.action === "map").bounds[0] > 600);
        await hudTap("menu");
        await tap("pause_unpause");
        await iced.paused(page);
        await page.waitForSelector("#lobby", {state:"hidden"});
        const session = await page.context().newCDPSession(page);
        const touch = (type,...points) => session.send("Input.dispatchTouchEvent", {
            type, touchPoints:points.map(([x,y],id) => ({id,x,y}))
        });
        const initial = await iced.state(page);
        await touch("touchStart",[350,150]);
        await page.waitForTimeout(520);
        await touch("touchEnd");
        await page.waitForFunction(n => JSON.parse(document.querySelector("#world").dataset.state).inputs > n,initial.inputs);
        const after = await iced.state(page);
        assert.equal(after.selected.id, initial.selected.id);
        await touch("touchStart",[340,180],[460,180]);
        await touch("touchMove",[300,175],[520,155]);
        await touch("touchEnd");
        await page.waitForTimeout(300);
        const zoomed = await iced.state(page);
        assert.equal(zoomed.inputs,after.inputs);
        assert.equal(zoomed.selected.id,after.selected.id);
        await page.screenshot({path:path.join(out,"iced-mobile-zoom.png")});
        await hudTap("tech", 1069);
        await iced.match(page, "intent", "^place$");
        await hudTap("cancel");
        await iced.match(page, "intent", "^$");
        assert.deepEqual(errors, []);
        console.log("PASS mobile keyboard, Iced rotation, selecting, training, long press, pinch and command cancellation");
    } finally {
        await browser.close();
    }
}
main(...process.argv.slice(2)).catch(e => {console.error(e); process.exitCode = 1;});
