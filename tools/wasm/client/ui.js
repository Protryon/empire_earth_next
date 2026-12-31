// Canvas, browser events and network I/O for ee_game's Iced screens.
import {BrowserUi, decode_texture, display} from "./client.js";
import {read, unpack} from "./network.js";

// Match desktop startup. Only the chosen translation and its regional
// fallback faces are needed, and only when starting a new page.
async function locale(root, languages, tag) {
    if (!Object.hasOwn(languages.translations, tag)) return {};
    try {
        const [pack, fonts] = await Promise.all([
            unpack(root + "/", languages.translations[tag]).then(r => r.json()),
            Promise.all(BrowserUi.language_fonts(tag).map(async name => {
                const blob = await unpack(root + "/", languages.fonts[name]);
                return [name, new Uint8Array(await blob.arrayBuffer())];
            })),
        ]);
        const {snapshot, aiNames, strings, lobby} = pack;
        return {snapshot, aiNames, translation:{tag, strings, lobby}, fonts};
    } catch (error) {
        console.warn("Could not load the selected language. Using English.", error);
        return {};
    }
}

async function openDisplay() {
    if (new URLSearchParams(location.search).get("renderer") === "gl") return display(false, false);
    // wgpu cannot report browser adapter type. Check it during the existing
    // WebGPU probe. Software adapters can reject Iced's repeated staging
    // buffer mappings, while the world uses direct queue writes.
    const adapter = await navigator.gpu?.requestAdapter().catch(() => null);
    const fallback = adapter?.info?.isFallbackAdapter ?? adapter?.isFallbackAdapter ?? false;
    return display(Boolean(adapter), fallback);
}

export async function menus(canvas, assets, config, root, player, action, failed, tag) {
    const [graphics, {snapshot, aiNames, translation, fonts}] = await Promise.all([
        openDisplay(), locale(root, config.languages, tag),
    ]);
    if (snapshot) config.setup.snapshot = snapshot;
    aiNames?.forEach((name, index) => {config.setup.network_ais[index][1].name = name;});
    const catalog = {...assets.ui, metadata:config.languages.metadata, translation};
    const ui = new BrowserUi(canvas.getContext("2d"), graphics, JSON.stringify(catalog), JSON.stringify(config.setup), player);
    for (const [name, bytes] of fonts ?? []) ui.load_font(name, bytes);
    const names = ["eegenericbutton_gold", "eegenericback", "eegenericback_gold", "uicontrols"];
    for (const [prefix, w, h] of [["bkg_title", 4, 3], ["bkg_caesar_battle", 4, 3], ["bkg_collage", 4, 3], ["eebackground", 3, 2]]) {
        for (let row = 1; row <= h; row++) {
            for (let col = 1; col <= w; col++) names.push(prefix + "_" + row + "_" + col);
        }
    }
    async function picture(name, target) {
        const {width, height, original: file} = assets.images[name];
        const url = root + "/original/" + file.sha256 + ".png";
        const pixels = await read(url, "default", async response => decode_texture(
            new Uint8Array(await response.arrayBuffer()), file.sha256, file.bytes, Uint32Array.of(width, height)));
        if (target) target.icon(name, width, height, pixels);
        else ui.picture(name, width, height, 1, pixels);
    }
    await Promise.all(names.map(name => picture(name)));
    ui.ready();
    // Load the frame once on starting the first match. Unit and command
    // textures are requested only when their controls first become visible.
    const {hud, tables} = assets.ui;
    let panel, summary;
    async function loadHud(canvas) {
        const art = new Set([...hud,"eegenericbutton_gold","eegenericback_gold","eegenericback",
            "civ buttons_01","civ buttons_02","uicontrols","network","ingamebackground_01a"]);
        for (let row=1; row<=3; row++) {
            for (let col=1; col<=4; col++) {
                art.add("camped_"+row+"_"+col);
                art.add("civbuilder_back_"+row+"_"+col);
            }
        }
        await Promise.all(Array.from(art, name => picture(name)));
        return ui.game_hud(canvas.getContext("2d"), tables.dbuiback, tables.dbuicontrols, tables.dbbuttons);
    }
    let running = false, token = 0, uiScale = 0;
    const keyboard = document.getElementById("keyboard");
    function render(time) {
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
    }
    function frame(time) {
        render(time);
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
        ui.resize(canvas.width, canvas.height, w, h, uiScale);
    }
    window.addEventListener("resize", resize);
    document.addEventListener("fullscreenchange", resize);
    const pointer = (e, button, down) => {
        const rect = canvas.getBoundingClientRect();
        ui.pointer(e.clientX - rect.left, e.clientY - rect.top, button, down, e.shiftKey);
    };
    canvas.onpointerdown = e => {
        // A synthesized mouse click would take focus from the keyboard again.
        if (e.pointerType !== "mouse") e.preventDefault();
        canvas.focus({preventScroll: true});
        canvas.setPointerCapture(e.pointerId);
        pointer(e, e.button, true);
    };
    canvas.onpointerup = e => {
        pointer(e, e.button, false);
        if (e.pointerType === "mouse") {
            // Applying fullscreen needs the same user gesture as OK.
            if (canvas.dataset.controls && JSON.parse(canvas.dataset.controls).screen === "game settings screen") {
                render(performance.now());
            }
            return;
        }
        // Mobile browsers require focus during the original gesture.
        // Let Iced resolve the tap before asking for a virtual keyboard.
        render(performance.now());
        if (!running || !canvas.dataset.controls) return;
        const {focused, widgets} = JSON.parse(canvas.dataset.controls);
        if (!focused) return;
        const secret = widgets.some(([key, , x, y, w, h]) => key.endsWith("_password") &&
            e.offsetX >= x && e.offsetX < x + w && e.offsetY >= y && e.offsetY < y + h);
        keyboard.type = secret ? "password" : "text";
        keyboard.focus({preventScroll:true});
    };
    canvas.onpointermove = e => pointer(e, -1, false);
    canvas.onpointerleave = () => ui.pointer(-1, -1, -1, false, false);
    canvas.onpointercancel = () => ui.pointer(-1, -1, 0, false, false);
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
    // Iced owns the value, selection and caret. Keep only an invisible
    // sentinel here so phone keyboards can backspace into the game.
    const sentinel = "\u200b";
    function reset() {
        keyboard.value = sentinel;
        keyboard.setSelectionRange(1, 1);
    }
    function commit() {
        const text = keyboard.value.replace(sentinel, "").replace(/[\n\r]/g, "");
        if (text && running) ui.key(0, text.slice(0, 256), 0, true, false);
        reset();
    }
    function stroke(code) {
        ui.key(code, "", 0, true, false);
        ui.key(code, "", 0, false, false);
    }
    keyboard.onfocus = reset;
    keyboard.onblur = () => {keyboard.value = "";};
    keyboard.onkeydown = keyboard.onkeyup = e => {
        if (!e.isComposing && e.keyCode !== 229) key(e);
    };
    keyboard.onbeforeinput = e => {
        if (e.isComposing) return;
        const code = {deleteContentBackward:8, deleteContentForward:46, insertLineBreak:13}[e.inputType];
        if (code) {
            e.preventDefault();
            stroke(code);
        }
    };
    keyboard.oninput = e => {if (!e.isComposing) commit();};
    keyboard.oncompositionend = () => queueMicrotask(commit);
    canvas.onpaste = e => {
        const text = e.clipboardData.getData("text/plain").replace(/[\r\n]/g, "");
        if (text) ui.key(0, text.slice(0, 256), 0, true, false);
        e.preventDefault();
    };
    return {
        ui, graphics,
        hud(canvas) {
            return panel ??= loadHud(canvas).catch(error => { panel = undefined; throw error; });
        },
        picture,
        // Load the two desktop backgrounds on demand. The Iced form and
        // its decoded skins survive a second match in the same page.
        prepareSummary() {
            const art = ["eegenericback", "uicontrols", "gold star"];
            for (const result of ["defeat","victory"]) {
                for (let row=1; row<=3; row++) {
                    for (let col=1; col<=4; col++) art.push("post game "+result+"_"+row+"_"+col);
                }
            }
            return summary ??= Promise.all(art.map(name => picture(name))).catch(error => { summary = undefined; throw error; });
        },
        translation,
        get running() { return running; },
        scale(percent) {
            uiScale = percent;
            resize();
        },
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
            keyboard.blur();
            cancelAnimationFrame(token);
        },
    };
}
