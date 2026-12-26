// Canvas, browser events and network I/O for ee_game's Iced screens.
import {BrowserUi, decode_texture} from "./client.js";
import {read} from "./network.js";

export async function menus(canvas, assets, games, root, player, action, failed) {
    const ui = new BrowserUi(canvas.getContext("2d"), JSON.stringify(assets.ui), JSON.stringify(games), player);
    const names = ["eegenericbutton_gold", "eegenericback", "eegenericback_gold", "uicontrols"];
    for (const [prefix, w, h] of [["bkg_title", 4, 3], ["bkg_caesar_battle", 4, 3], ["eebackground", 3, 2]]) {
        for (let row = 1; row <= h; row++) {
            for (let col = 1; col <= w; col++) names.push(prefix + "_" + row + "_" + col);
        }
    }
    await Promise.all(names.map(async name => {
        const {width, height, original: file} = assets.images[name];
        const url = root + "/original/" + file.sha256 + ".png";
        const pixels = await read(url, "default", async response => decode_texture(
            new Uint8Array(await response.arrayBuffer()), file.sha256, file.bytes, width, height));
        ui.picture(name, width, height, 1, pixels);
    }));
    ui.ready();
    let running = false, token = 0;
    function frame(time) {
        if (!running) return;
        try {
            const update = ui.frame(time);
            if (update) {
                const report = ui.widgets();
                if (report !== canvas.dataset.controls) {
                    canvas.dataset.controls = report;
                    const {screen, message} = JSON.parse(report);
                    canvas.setAttribute("aria-label", message || screen);
                }
                for (const event of JSON.parse(update)) action(event);
            }
        } catch (e) {
            running = false;
            failed(e);
            return;
        }
        if (running) token = requestAnimationFrame(frame);
    }
    function resize() {
        if (!running) return;
        const w = canvas.clientWidth, h = canvas.clientHeight;
        if (!w || !h) return;
        // Keep the small type sharp on phones, including low-DPI landscape screens.
        const minScale = Math.min(w, h) < 600 ? 2 : 1;
        const scale = Math.min(Math.max(devicePixelRatio || 1, minScale),
            Math.sqrt(4_194_304 / (w * h)), 4096 / w, 4096 / h);
        canvas.width = Math.floor(w * scale);
        canvas.height = Math.floor(h * scale);
        ui.resize(canvas.width, canvas.height, w, h);
    }
    window.addEventListener("resize", resize);
    document.addEventListener("fullscreenchange", resize);
    const pointer = (e, button, down) => {
        const rect = canvas.getBoundingClientRect();
        ui.pointer(e.clientX - rect.left, e.clientY - rect.top, button, down);
    };
    canvas.onpointerdown = e => {
        canvas.focus({preventScroll: true});
        canvas.setPointerCapture(e.pointerId);
        pointer(e, e.button, true);
    };
    canvas.onpointerup = e => pointer(e, e.button, false);
    canvas.onpointermove = e => pointer(e, -1, false);
    canvas.onpointerleave = () => ui.pointer(-1, -1, -1, false);
    canvas.onpointercancel = () => ui.pointer(-1, -1, 0, false);
    canvas.oncontextmenu = e => e.preventDefault();
    canvas.addEventListener("wheel", e => {
        e.preventDefault();
        ui.wheel(-Math.sign(e.deltaY) * 3);
    }, {passive:false});
    function key(e) {
        if (e.isComposing || ((e.ctrlKey || e.metaKey) && e.code !== "KeyA" && !e.key.endsWith("Control"))) return;
        const flags = e.shiftKey + 2 * (e.ctrlKey || e.metaKey) + 4 * e.altKey;
        const text = !e.ctrlKey && !e.metaKey && !e.altKey && [...e.key].length === 1 ? e.key : "";
        ui.key(e.keyCode, text, flags, e.type === "keydown", e.repeat);
        if (!e.altKey && e.key !== "F5" && e.key !== "F11" && e.key !== "F12") e.preventDefault();
    }
    canvas.onkeydown = canvas.onkeyup = key;
    canvas.onpaste = e => {
        const text = e.clipboardData.getData("text/plain").replace(/[\r\n]/g, "");
        if (text) ui.key(0, text.slice(0, 256), 0, true, false);
        e.preventDefault();
    };
    return {
        ui,
        get running() { return running; },
        show(home) {
            if (home) ui.home();
            canvas.focus({preventScroll:true});
            if (running) return;
            running = true;
            resize();
            token = requestAnimationFrame(frame);
        },
        hide() {
            running = false;
            cancelAnimationFrame(token);
        },
    };
}
