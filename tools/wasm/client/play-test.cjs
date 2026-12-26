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
    // The map alone doesn't tell us which renderer drew the Iced layers.
    // Observe the browser's canvas transfers without a test API in the game.
    await page.addInitScript(() => {
        const frames = window.icedFrames = {};
        const ctx = CanvasRenderingContext2D.prototype;
        const draw = ctx.drawImage, put = ctx.putImageData;
        ctx.drawImage = function(image, ...rest) {
            if (image instanceof HTMLCanvasElement) frames[this.canvas.id] = "surface";
            return draw.call(this, image, ...rest);
        };
        ctx.putImageData = function(...args) {
            frames[this.canvas.id] = "software";
            return put.apply(this, args);
        };
    });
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
    const menu = () => iced.hud(page, "menu");
    const citizen = () => iced.hud(page, "tech", 1074);
    // Choose only the map seed. Restore the browser RNG on the first draw.
    const nextSeed = seed => page.evaluate(id => {
        const random = crypto.getRandomValues.bind(crypto);
        crypto.getRandomValues = values => {
            if (values instanceof Uint32Array && values.length === 1) {
                delete crypto.getRandomValues;
                values[0] = id;
                return values;
            }
            return random(values);
        };
    }, seed);
    const selected = async (name, count = 1) => {
        await iced.match(page, "selected.name", "^" + name + "$");
        await iced.match(page, "count", "^" + count + "$");
    };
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
        // Fixed placement coordinates need clear ground next to the Capitol.
        await nextSeed(2);
        await iced.start(page);
        await iced.match(page, "epoch", "Prehistoric");
        await press("F3");
        await iced.paused(page);
        await menu();
        await iced.click(page, "game_settings");
        await graphics("[1-9][0-9]* originals .* 0 enhanced$");
        const status = await page.getAttribute("#world","data-graphics");
        if (gl) assert.match(status, /WebGL 2/);
        const frames = await page.evaluate(() => window.icedFrames);
        const hardware = status.includes("WebGPU") && await page.evaluate(async () => {
            const adapter = await navigator.gpu.requestAdapter();
            return !(adapter.info?.isFallbackAdapter ?? adapter.isFallbackAdapter);
        });
        const renderer = hardware ? "surface" : "software";
        assert.equal(frames.front, renderer, "Iced menus");
        assert.equal(frames.hud, renderer, "Iced in-game HUD");
        assert.equal(upgrades.size, 0, "4x request without consent");
        await iced.widget(page,"texture_resolution","Textures: Original");
        await capture("settings");
        await iced.choose(page,"window_mode",0,"Display: Full Screen");
        await iced.choose(page,"texture_resolution",2,"Textures: 4x Upscale");
        await iced.click(page,"ok");
        await inFullscreen(true);
        await graphics("[1-9][0-9]* enhanced$");
        const fullBytes = Number(await page.getAttribute("#world", "data-texture-bytes"));
        assert.ok(upgrades.size > 0);
        await iced.click(page,"game_settings");
        await iced.widget(page,"texture_resolution","Textures: 4x Upscale");
        await iced.choose(page,"texture_resolution",1,"Textures: 2x Upscale");
        await iced.choose(page,"texture_filtering",0,"Filtering: Bilinear");
        await iced.click(page,"shadows");
        await iced.click(page,"ok");
        await page.waitForFunction(full => {
            const {graphics,textureBytes} = document.querySelector("#world").dataset;
            return /[1-9][0-9]* enhanced$/.test(graphics) && +textureBytes > 0 && +textureBytes < full;
        }, fullBytes);
        assert.equal(await page.getAttribute("#front","data-textures"), "2x");
        await iced.click(page,"game_settings");
        await iced.widget(page,"texture_resolution","Textures: 2x Upscale");
        await iced.widget(page,"texture_filtering","Filtering: Bilinear");
        await iced.choose(page,"texture_filtering",2,"Filtering: Anisotropic 8x");
        await iced.click(page,"shadows");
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
        // The active game receives the native display shortcuts. No local
        // visibility or clock operation should advance a paused simulation.
        const unchanged = await iced.state(page);
        for (const mode of [1,2,0]) {
            await press("F2");
            await iced.match(page,"zoom_style","^"+mode+"$");
        }
        await press("F5");
        await iced.control(page,"hidden",2);
        await iced.hud(page,"hidden");
        await iced.control(page,"hidden",0);
        await press("F5");
        await iced.control(page,"hidden",1);
        await press("F11");
        await inFullscreen(false);
        assert.match((await iced.control(page,"clock")).text,/\d+:\d+:\d+$/);
        await press("F11");
        await page.waitForFunction(() => JSON.parse(document.querySelector("#hud").dataset.controls)
            .controls.some(c=>c.action==="clock" && /FPS.*[1-9]/i.test(c.text)));
        await press("F11");
        await page.waitForFunction(() => !JSON.parse(document.querySelector("#hud").dataset.controls)
            .controls.some(c=>c.action==="clock"));
        const now = await iced.state(page);
        for (const key of ["pt","checksum","inputs","health"]) assert.equal(now[key],unchanged[key]);
        await page.keyboard.down("F10");
        assert.equal(await page.isVisible("#front"),false);
        await page.keyboard.up("F10");
        await iced.click(page, "return_to_game");
        await page.waitForSelector("#front", {state:"hidden"});
        await press("PageUp");
        await iced.click(page, "close");
        await page.waitForSelector("#front", {state:"hidden"});
        await iced.paused(page);
        // The shared flare mode also works without a unit selection. It
        // must show the actual Iced minimap overlay, not just the order.
        await press("Alt+f");
        await iced.match(page,"intent","^flare$");
        await iced.hud(page, "cancel");
        await iced.match(page,"intent","^$");
        await press("Alt+f");
        await target(12,3);
        await iced.match(page,"intent","^$");
        await iced.control(page,"map",1);
        await capture("start");
        // The game centers the camera over this player's generated start.
        const [food, wood] = (await iced.state(page)).player.resources;
        const balance = spent => "^" + (food - spent) + "$";
        await target(0, -15);
        await selected("Capitol");
        const train = await iced.control(page, "tech", 1074);
        assert.equal(train.key, "C");
        assert.match(train.label, /Citizen: Food: 50/);
        // Form 11 reveals the next epoch after the requirements are met.
        const capitol = JSON.parse(await page.getAttribute("#hud", "data-controls")).controls;
        assert.ok(!capitol.some(c => c.action === "tech" && c.value === 1));
        await press("KeyC");
        await iced.match(page, "player.resources.0", balance(50));
        await citizen();
        await iced.match(page, "player.resources.0", balance(100));
        await iced.hud(page, "tech", 1074, "right");
        await iced.match(page, "player.resources.0", balance(50));
        // The engine promotes the remaining queue entry on its next physics tick.
        await press("F3");
        await iced.match(page, "selected.current", "Citizen$");
        await press("F3");
        await iced.paused(page);
        // The worker can publish the new production queue before Iced
        // presents the progress bar and mounts the portrait click targets.
        await iced.hud(page, "portrait", 1);
        await iced.match(page, "player.resources.0", balance(0));
        await iced.control(page, "portrait", 0);
        await citizen();
        await iced.match(page, "player.resources.0", balance(50));
        await press("Tab");
        await selected("Citizen");
        await press("Shift+Tab");
        await selected("Citizen", 2);
        await press("Control+2");
        await press("KeyH");
        await selected("Capitol");
        await press("Tab");
        await selected("Citizen");
        assert.equal((await iced.control(page, "stop")).key, "P");
        assert.equal((await iced.control(page, "garrison")).key, "G");
        await press("KeyG");
        await iced.match(page, "intent", "^garrison$");
        await press("Escape");
        await press("Control+1");
        await iced.match(page, "groups.1", "^1$");
        await press("Alt+2");
        await selected("Citizen", 2);
        await press("Digit1");
        await selected("Citizen");
        assert.equal((await iced.control(page, "tech", 1069)).key, "E");
        const controls = JSON.parse(await page.getAttribute("#hud", "data-controls")).controls;
        assert.ok(!controls.some(b => b.action === "tech" && [1025,1053].includes(b.value)));
        assert.equal((await iced.control(page, "tech", 1028)).counts, true);
        await press("KeyE");
        await iced.match(page, "intent", "^place$");
        // Place next to the initial citizen.
        await target(-61, -70);
        await iced.match(page, "player.resources.1", "^" + (wood - 50) + "$");
        await press("Home");
        await press("Digit1");
        await target(-150, 40, "right");
        await press("F3");
        await iced.paused(page, false);
        await page.waitForFunction(() => JSON.parse(document.querySelector("#world").dataset.state).ms >= 5000);
        await press("F3");
        await press("F4");
        await until("#notice", "Saved|Save failed");
        assert.match(await page.textContent("#notice"), /^Saved/);
        const saved = await iced.state(page);
        const clock = saved.ms;
        const population = saved.player.population.join("/");
        assert.equal((await iced.control(page, "population")).text, population);
        await page.reload();
        await iced.load(page);
        await iced.paused(page);
        assert.equal((await iced.state(page)).ms, clock);
        assert.equal((await iced.state(page)).player.resources[1], wood - 50);
        // A restored form reads a different world header than a new match.
        // Check the label the player sees as well as the simulation record.
        assert.equal((await iced.control(page, "population")).text, population);
        assert.deepEqual((await iced.state(page)).player.population, saved.player.population);
        await press("Home");
        const box = await page.locator("#world").boundingBox();
        await page.mouse.move(box.x + 220, box.y + 30);
        await page.mouse.down();
        await page.mouse.move(box.x + box.width - 220, box.y + box.height - 20, { steps: 6 });
        await page.mouse.up();
        await iced.match(page, "selected.name", "Citizen");
        assert.ok((await iced.state(page)).count > 1);
        await page.mouse.move(640, 330);
        await page.mouse.wheel(0, -120);
        // Even the first selection after a fresh load must have a rendered
        // face. Account for the time it takes to fetch a missing atlas.
        const portrait = await iced.control(page, "portrait");
        await page.waitForFunction(([x,y,w,h]) => {
            const layer = document.querySelector("#hud");
            const sx = layer.width / layer.clientWidth, sy = layer.height / layer.clientHeight;
            const data = layer.getContext("2d").getImageData((x+5)*sx,(y+5)*sy,(w-10)*sx,(h-10)*sy).data;
            return new Set(new Uint32Array(data.buffer)).size > 64;
        }, portrait.bounds);
        await capture("selection");
        await menu();
        await iced.click(page, "resign");
        await iced.click(page, "ok");
        await iced.message(page, "Defeat");
        await iced.widget(page,"tab_summary");
        const report = () => page.evaluate(() => JSON.parse(document.querySelector("#front").dataset.controls));
        assert.ok((await report()).players >= 2);
        for (const [i,tab] of ["summary","timeline","military","economy","epoch","society","misc"].entries()) {
            await iced.click(page,"tab_"+tab);
            await page.waitForFunction(n => JSON.parse(document.querySelector("#front").dataset.controls).page === n,i+1);
            if (tab === "timeline") {
                await iced.click(page,"next_graph");
                await page.waitForFunction(() => JSON.parse(document.querySelector("#front").dataset.controls).graph === 1);
                await iced.click(page,"player_1");
                await capture("timeline");
            } else if (tab === "summary") await capture("summary");
        }
        await iced.click(page, "exit");
        await iced.widget(page, "single_player");
        // This start has fully explored rocky sand around the Capitol. Three
        // original PNGs have zero alpha. Cutting them out like a unit exposes
        // thousands of clear-colour pixels in the middle of the terrain.
        await page.reload();
        await iced.widget(page, "single_player");
        await nextSeed(3668339987);
        await iced.start(page);
        await iced.match(page, "epoch", "Prehistoric");
        await press("F3");
        await iced.paused(page);
        await graphics("[1-9][0-9]* originals .* 0 enhanced$");
        const sand = await page.screenshot({clip:{x:440,y:316,width:400,height:168}});
        const holes = await page.evaluate(async png => {
            const image = await createImageBitmap(new Blob([png], {type:"image/png"}));
            const ctx = new OffscreenCanvas(image.width, image.height).getContext("2d");
            ctx.drawImage(image, 0, 0);
            const {data} = ctx.getImageData(0, 0, image.width, image.height);
            image.close();
            let count = 0;
            for (let i = 0; i < data.length; i += 4) {
                if (data[i] === 8 && data[i+1] === 14 && data[i+2] === 20) count++;
            }
            return count;
        }, new Uint8Array(sand));
        assert.ok(holes < 100, `Rocky sand missing at ${holes} pixels`);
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
