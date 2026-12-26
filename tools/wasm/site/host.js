// Browser glue only. All drawing, hit testing, texture requests and VM work run in WASM.
import init, { start, key_probe, key_roundtrip } from "./client.js";

const canvas = document.querySelector("canvas");
const byId = id => document.getElementById(id);
const pref = "ee.web-probe.resolution";
const checks = window.checks = { frames: 0 };

function fail(error) {
    checks.error = String(error);
    byId("error").hidden = false;
    byId("error").textContent = checks.error;
    console.error(error);
}

const worker = new Worker("lua-worker.js");
worker.onerror = event => fail(event.message);
worker.onmessage = ({ data }) => {
    checks.lua = data.output;
    if (!checks.lua?.startsWith("LUA PASS ")) {
        fail(data.error || "Lua worker failed");
        return;
    }
    byId("lua").textContent = "Protected calls, limits and restart passed";
};

async function response(url) {
    const r = await fetch(url);
    if (!r.ok) throw new Error(url + " HTTP " + r.status);
    return r;
}

function decoder(module) {
    const thread = new Worker("decode-worker.js", { type: "module" });
    const pending = new Map();
    let sequence = 0;
    let failed;
    thread.onerror = event => {
        failed = new Error(event.message);
        for (const job of pending.values()) job.reject(failed);
        pending.clear();
        fail(failed);
    };
    thread.onmessage = ({ data }) => {
        const job = pending.get(data.id);
        pending.delete(data.id);
        if (data.error) job.reject(data.error);
        else job.resolve(data.rgba);
    };
    thread.postMessage({ module });
    return (buffer, metadata) => new Promise((resolve, reject) => {
        if (failed) return reject(failed);
        const id = ++sequence;
        pending.set(id, { resolve, reject });
        thread.postMessage({ id, buffer, metadata }, [buffer]);
    });
}

async function boot() {
    const [module, config, font] = await Promise.all([
        WebAssembly.compileStreaming(response("/client_bg.wasm")),
        response("/config.json").then(r => r.json()),
        response("/font.ttf").then(r => r.arrayBuffer())
    ]);
    await init({ module_or_path: module });
    const keys = key_probe();
    checks.keys = Array.from(keys, k => k.toString(16));
    const distinct = new Set(keys).size === 4;
    checks.roundtrip = distinct && key_roundtrip(keys);
    byId("keys").textContent = checks.roundtrip ? "4 distinct values returned to Rust" : "Round trip failed";
    byId("issuer").textContent = distinct ? "Unit and player keys stay distinct across catalogs" : "Keys collided";
    if (!checks.roundtrip) throw new Error("64-bit object identity check failed");
    if (!navigator.gpu) throw new Error("WebGPU is unavailable in this browser.");
    const manifest = await (await response(config.assets + "/manifest.json")).json();
    byId("name").textContent = manifest.name + ".png";
    const kib = asset => (asset.bytes / 1024).toFixed(1) + " KiB";
    byId("bytes").textContent = kib(manifest.original) + (manifest.upscale ? " original  /  " + kib(manifest.upscale) + " at 4×" : " original");
    let high = false;
    try { high = localStorage.getItem(pref) === "4"; } catch { /* no persistent storage */ }
    const probe = await start(canvas, new Uint8Array(font), config.assets, JSON.stringify(manifest), high, decoder(module));
    const resize = () => {
        const scale = Math.max(1, Math.round(canvas.clientWidth * devicePixelRatio / 5));
        if (canvas.width !== 5 * scale) canvas.width = 5 * scale;
        if (canvas.height !== 2 * scale) canvas.height = 2 * scale;
    };
    resize();
    new ResizeObserver(resize).observe(canvas);
    for (const [kind, type] of ["pointermove", "pointerdown", "pointerup"].entries()) {
        canvas.addEventListener(type, event => {
            if (kind && event.button !== 0) return;
            if (kind === 1) canvas.setPointerCapture(event.pointerId);
            const r = canvas.getBoundingClientRect();
            probe.pointer((event.clientX - r.left) * 720 / r.width, (event.clientY - r.top) * 288 / r.height, kind);
        });
    }
    function frame() {
        try {
            const start = performance.now();
            if (probe.draw(canvas.width, canvas.height)) {
                const submitted = performance.now();
                const status = probe.status();
                if (status === "4x" && checks.status !== status) {
                    const url = config.assets + "/4x/" + manifest.upscale.sha256 + ".png";
                    const responseEnd = performance.getEntriesByName(url).at(-1)?.responseEnd;
                    checks.upgrade = {
                        writes: probe.writes(),
                        drawMs: Math.round(submitted - start),
                        responseToSubmitMs: responseEnd ? Math.round(submitted - responseEnd) : null,
                    };
                }
                checks.frames++;
                checks.status = status;
                checks.pixels = Array.from(probe.pixels());
                checks.buttons = [false, true].map(v => Array.from(probe.button_center(v)));
                checks.enabled = probe.enabled();
                if (checks.enabled !== high) {
                    high = checks.enabled;
                    try { localStorage.setItem(pref, high ? "4" : "0"); } catch { /* session only */ }
                }
                byId("gpu").textContent = "Game pass and overlay drawn at " + canvas.width + " × " + canvas.height;
            }
            requestAnimationFrame(frame);
        } catch (e) { fail(e); }
    }
    frame();
}

boot().catch(fail);
