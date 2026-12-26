// Headless Chromium integration tests. Click the actual iced controls and
// compare captured pixels, in addition to checking the WASM state.
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const { chromium } = require("playwright-core");
const { verifyTrace } = require("./sim.cjs");
const [url, assets, out, ...flags] = process.argv.slice(2);
const hardware = flags.includes("--hardware");
const withSim = flags.includes("--with-sim");
const native = fs.readFileSync(path.join(out, "native.txt"), "utf8").trim();
const size = { width: 1000, height: 870 };

// Read the existing wasm-bindgen instances in their own JS realms. This
// measures linear memory capacity, excluding browser and GPU allocations.
async function textureMemory(page) {
    const decoder = page.workers().find(w => new URL(w.url()).pathname === "/decode-worker.js");
    assert.ok(decoder, "missing decoder worker");
    async function capacity() {
        const { initSync } = await import("/client.js");
        return initSync().memory.buffer.byteLength / 2 ** 20;
    }
    const [pageMiB, decoderMiB] = await Promise.all([page.evaluate(capacity), decoder.evaluate(capacity)]);
    return { pageMiB, decoderMiB };
}

async function startReplay(page) {
    await page.evaluate(() => {
        const worker = new Worker("/sim-worker.js");
        const channel = new MessageChannel();
        channel.port1.onmessage = ({ data }) => {
            window.simStart = data;
            channel.port1.close();
        };
        worker.onmessage = ({ data }) => { window.simResult = data; };
        worker.onerror = e => { window.simResult = { error: e.message }; };
        worker.postMessage(null, [channel.port2]);
    });
    await page.waitForFunction(() => window.simStart || window.simResult, null, { timeout: 90000 });
}

async function checkReplay(page, highUrl) {
    await page.waitForFunction(() => !!window.simResult, null, { timeout: 90000 });
    const { result, start, request } = await page.evaluate(url => ({
        result: window.simResult,
        start: window.simStart,
        request: performance.timeOrigin + performance.getEntriesByName(url, "resource")[0].startTime,
    }), highUrl);
    assert.equal(result.error, undefined);
    assert.deepEqual(result.diagnostic, []);
    verifyTrace(result.output, path.join(out, "fixtures"));
    assert.ok(request >= start && request < result.physicsEnd, "4x fetch must begin during physics replay");
    console.log("PASS 4x fetch during physics replay, matching native trace", {
        fetchStartMs: Math.round(request - start), physicsMs: Math.round(result.physicsEnd - start)
    });
}

// Compare bands against Chromium's own PNG decoder, independent of the Rust
// decode and upload. The test image is fitted inside a 224px square.
async function checkBands(page, url, preview, writes) {
    const errors = await page.evaluate(async ({ url, bytes, writes }) => {
        async function read(blob) {
            const bitmap = await createImageBitmap(blob, { colorSpaceConversion: "none" });
            const { width, height } = bitmap;
            const ctx = new OffscreenCanvas(width, height).getContext("2d", { willReadFrequently: true });
            ctx.drawImage(bitmap, 0, 0);
            bitmap.close();
            return ctx.getImageData(0, 0, width, height);
        }
        const src = await read(await (await caches.match(url)).blob());
        const shot = await read(new Blob([Uint8Array.fromBase64(bytes)], { type: "image/png" }));
        const scale = Math.max(src.width, src.height) / 224;
        const background = [92, 204, 171];
        const sums = Array.from({ length: writes }, () => ({ error: 0, count: 0 }));
        // Bilinear samples at pixel centers, composited over the quad pass.
        for (let y = 1; y < 223; y++) {
            const ty = (y - 111.5) * scale + src.height / 2 - 0.5;
            if (ty < 0 || ty >= src.height - 1) continue;
            const band = sums[Math.floor(ty / Math.floor(1048576 / src.width))];
            for (let x = 3; x < 223; x += 7) {
                const tx = (x - 111.5) * scale + src.width / 2 - 0.5;
                if (tx < 0 || tx >= src.width - 1) continue;
                const base = (Math.floor(ty) * src.width + Math.floor(tx)) * 4;
                const dx = tx % 1, dy = ty % 1;
                const channel = c => {
                    const row = i => src.data[i + c] * (1 - dx) + src.data[i + c + 4] * dx;
                    return row(base) * (1 - dy) + row(base + src.width * 4) * dy;
                };
                const alpha = channel(3) / 255;
                for (let c = 0; c < 3; c++) {
                    const expected = alpha * channel(c) + (1 - alpha) * background[c];
                    band.error += Math.abs(shot.data[4 * (y * shot.width + x) + c] - expected);
                    band.count++;
                }
            }
        }
        return sums.map(band => band.count ? band.error / band.count : null);
    }, { url, bytes: preview.toString("base64"), writes });
    assert.ok(errors.every(e => e === null || e < 8), "mean RGB error by upload band " + JSON.stringify(errors));
}

async function run(browser) {
    assert.match(native, /^LUA PASS /);
    const manifestUrl = assets + "/manifest.json";
    const manifest = await (await fetch(manifestUrl)).json();
    const originalUrl = assets + "/original/" + manifest.original.sha256 + ".png";
    const highUrl = assets + "/4x/" + manifest.upscale.sha256 + ".png";
    const head = await fetch(originalUrl, { method: "HEAD", headers: { Origin: new URL(url).origin } });
    assert.equal(head.headers.get("access-control-allow-origin"), new URL(url).origin);
    assert.equal(head.headers.get("content-type"), "image/png");
    assert.equal(Number(head.headers.get("content-length")), manifest.original.bytes);
    assert.match(head.headers.get("cache-control"), /immutable/);
    const low = [manifest.width, manifest.height];
    const high = low.map(n => n * 4);
    const page = await browser.newPage({ viewport: size });
    page.setDefaultTimeout(15000);
    // Observe the real GPU queue, independently of the Rust upload counter.
    await page.addInitScript(() => {
        if (!window.GPUQueue) return;
        window.uploads = [];
        let frame = 0;
        requestAnimationFrame(function tick() {
            frame++;
            requestAnimationFrame(tick);
        });
        const write = GPUQueue.prototype.writeTexture;
        GPUQueue.prototype.writeTexture = function(target, data, layout, size) {
            if (target.texture.label === "streamed preview") {
                window.uploads.push({ frame, rows: size.height, stride: layout.bytesPerRow });
            }
            return write.call(this, target, data, layout, size);
        };
    });
    const errors = [];
    let requests = [];
    page.on("pageerror", error => errors.push(String(error)));
    page.on("console", msg => {
        if (msg.type() === "error" || /validation error|uncaptured error/i.test(msg.text())) {
            if (!msg.text().includes("404 (Not Found)")) errors.push(msg.text());
        }
    });
    page.on("request", req => {
        if (req.url().startsWith(assets) && req.url().endsWith(".png")) {
            requests.push(new URL(req.url()).pathname.split("/")[1]);
        }
    });

    async function state(status, pixels) {
        await page.waitForFunction(s => window.checks?.error ||
            (window.checks?.lua && window.checks.status === s), status);
        const checks = await page.evaluate(() => window.checks);
        assert.equal(checks.error, undefined);
        assert.equal(checks.lua, native);
        assert.equal(checks.status, status);
        assert.deepEqual(checks.pixels, pixels);
        assert.deepEqual(errors, []);
        return checks;
    }

    const canvas = page.locator("canvas");
    async function select(high) {
        const [x, y] = await page.evaluate(i => window.checks.buttons[i], Number(high));
        const rect = await canvas.boundingBox();
        await page.mouse.click(rect.x + x * rect.width / 720, rect.y + y * rect.height / 288);
    }

    // Only the image area, excluding button hover states and status text.
    async function sample() {
        const rect = await canvas.boundingBox();
        assert.equal(rect.width, 720);
        return page.screenshot({ clip: { x: rect.x + 32, y: rect.y + 32, width: 224, height: 224 } });
    }

    try {
        await page.goto(url);
        const gpu = await page.evaluate(async () => {
            const adapter = await navigator.gpu?.requestAdapter();
            if (!adapter) return null;
            const { vendor, architecture, isFallbackAdapter } = adapter.info;
            return { vendor, architecture, isFallbackAdapter, bc: adapter.features.has("texture-compression-bc") };
        });
        console.log("Chromium", browser.version(), "WebGPU", gpu);
        assert.ok(gpu, "WebGPU adapter unavailable");
        if (hardware) assert.equal(gpu.isFallbackAdapter, false);
        const initial = await state("original", low);
        assert.equal(initial.enabled, false);
        assert.deepEqual(requests, ["original"]);
        const wide = ["f000000000001", "f000100000001", "10000000000001", "10ffffffffffff"];
        assert.deepEqual(initial.keys, wide, "the game issuer must preserve kind, catalog and serial on wasm32");
        assert.equal(initial.roundtrip, true);
        console.log("PASS browser Lua matches native,", native);
        console.log("PASS production keys and high catalog round trip across the JS boundary");
        const original = await sample();
        await page.screenshot({ path: path.join(out, "original.png") });
        const before = await textureMemory(page);
        if (withSim) await startReplay(page);
        // Continue through two frames after the swap to include submission.
        await page.evaluate(() => {
            window.frameGaps = new Promise(resolve => {
                let last = performance.now(), worst = 0, after = 0;
                function measure() {
                    const now = performance.now();
                    worst = Math.max(worst, now - last);
                    last = now;
                    if (window.checks.status === "4x" && ++after >= 3) resolve(Math.round(worst));
                    else requestAnimationFrame(measure);
                }
                requestAnimationFrame(measure);
            });
        });
        await select(true);
        const upgraded = await state("4x", high);
        const maxGapMs = await page.evaluate(() => window.frameGaps);
        console.log("Upgrade sample", manifest.name, high, { ...upgraded.upgrade, maxGapMs });
        const rows = Math.floor((4 * 1024 * 1024) / (high[0] * 4));
        assert.equal(upgraded.upgrade.writes, Math.ceil(high[1] / rows));
        assert.equal(upgraded.enabled, true);
        assert.deepEqual(upgraded.buttons, initial.buttons);
        assert.deepEqual(requests, ["original", "4x"]);
        const preview = await sample();
        assert.ok(!original.equals(preview), "the 4x texture must change the rendered pixels");
        if (upgraded.upgrade.writes > 1) {
            await checkBands(page, highUrl, preview, upgraded.upgrade.writes);
            const uploads = await page.evaluate(() => window.uploads);
            assert.equal(uploads.length, upgraded.upgrade.writes);
            assert.equal(new Set(uploads.map(write => write.frame)).size, uploads.length);
            assert.ok(uploads.every(write => write.rows * write.stride <= 4 * 1024 * 1024));
            assert.equal(uploads.reduce((n, write) => n + write.rows, 0), high[1]);
            console.log("PASS rendered band colors, full row coverage and one bounded GPU write per frame");
        }
        await page.screenshot({ path: path.join(out, "4x.png") });
        console.log("PASS default original only, iced opt-in, visible upgrade without relayout");
        if (withSim) await checkReplay(page, highUrl);
        console.log("WASM linear memory", { original: before, upgraded: await textureMemory(page) });

        requests = [];
        await page.reload();
        await state("4x", high);
        assert.deepEqual(requests, [], "warm replay must use both verified PNGs from Cache Storage");
        if (upgraded.upgrade.writes >= 8) {
            await select(false);
            await state("original", low);
            await page.evaluate(() => { window.uploads.length = 0; });
            await select(true);
            await page.waitForFunction(() => window.uploads.length > 0);
            await state("upgrading", low);
            await select(false);
            await state("original", low);
            assert.ok(original.equals(await sample()));
            const count = await page.evaluate(() => window.uploads.length);
            assert.ok(count < upgraded.upgrade.writes, "opt-out must interrupt an incomplete GPU upload");
            await select(true);
            await state("4x", high);
            assert.ok(preview.equals(await sample()));
            console.log("PASS interrupted a partial GPU upload and restarted from the verified cache");
        }
        await page.evaluate(async url => {
            const storage = await caches.open("ee-probe-png-v1");
            await storage.put(url, new Response("bad local entry"));
        }, highUrl);
        await page.reload();
        await state("4x", high);
        assert.deepEqual(requests, ["4x"], "only the corrupted local object needs repair");
        await page.reload();
        await state("4x", high);
        assert.deepEqual(requests, ["4x"], "repair must persist");
        await page.setViewportSize({ width: 620, height: 820 });
        await page.waitForFunction(() => document.querySelector("canvas").width < 720);
        await select(false);
        await state("original", low);
        await page.setViewportSize(size);
        await page.evaluate(() => caches.delete("ee-probe-png-v1"));
        await page.addInitScript(() => {
            Cache.prototype.put = async () => { throw new DOMException("full", "QuotaExceededError"); };
        });
        await page.reload();
        await state("original", low);
        assert.ok(original.equals(await sample()));
        console.log("PASS saved setting, zero warm PNG requests, cache repair, quota error, resize and opt-out");

        // Routing turns off Chromium's HTTP cache. Delay the upgrade until we
        // have inspected an intermediate frame or clicked Original to cancel it.
        let mode = "hold";
        let release;
        let holds = 0;
        await page.route(assets + "/4x/**", async route => {
            if (mode === "hold") {
                const wait = new Promise(resolve => { release = resolve; });
                holds++;
                await wait;
                return route.continue();
            }
            if (mode === "missing") {
                return route.fulfill({ status: 404, headers: { "access-control-allow-origin": "*" } });
            }
            const response = await route.fetch();
            const body = await response.body();
            body[body.length - 1] ^= 1;
            return route.fulfill({ response, body });
        });
        for (const cancel of [false, true]) {
            const count = holds;
            const requested = page.waitForRequest(assets + "/4x/**");
            await select(true);
            await requested;
            await state("upgrading", low);
            assert.equal(holds, count + 1);
            assert.ok(original.equals(await sample()), "original must stay on screen during upgrade");
            if (cancel) {
                await select(false);
                await state("original", low);
            }
            release();
            if (!cancel) {
                await state("4x", high);
                await select(false);
            }
            await state("original", low);
            assert.ok(original.equals(await sample()));
        }
        console.log("PASS delayed download, cancellation and immediate original restoration");

        for (mode of ["missing", "corrupt"]) {
            requests = [];
            await select(true);
            await state("fallback", low);
            assert.ok(original.equals(await sample()));
            await select(false);
            await state("original", low);
            assert.deepEqual(requests, ["4x"]);
        }
        console.log("PASS 404 and same-length corrupted 4x retain original without a retry loop");

        requests = [];
        await page.route(manifestUrl, route => route.fulfill({
            json: { ...manifest, upscale: null }, headers: { "access-control-allow-origin": "*" }
        }));
        await page.reload();
        await state("original", low);
        await select(true);
        await state("original-only", low);
        assert.deepEqual(requests, ["original"]);
        await page.route(assets + "/original/**", route => route.fulfill({
            status: 404, headers: { "access-control-allow-origin": "*" }
        }));
        requests = [];
        await page.reload();
        await state("failed", []);
        assert.deepEqual(requests, ["original"]);
        assert.deepEqual(errors, []);
        console.log("PASS absent variant and explicit original download failure");
    } finally {
        if (errors.length) console.error("Browser errors", errors);
        await page.close();
    }
}

(async () => {
    // These flags apply only to a disposable test browser on loopback.
    const args = hardware ? [] : ["--enable-unsafe-webgpu", "--use-webgpu-adapter=swiftshader",
                                  "--enable-unsafe-swiftshader", "--use-angle=swiftshader"];
    const browser = await chromium.launch({ headless: true, args });
    try { await run(browser); } finally { await browser.close(); }
})().catch(error => { console.error(error); process.exitCode = 1; });
