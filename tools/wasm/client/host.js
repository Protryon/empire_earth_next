// DOM, browser storage and event-loop integration. Rust handles the simulation,
// projection, selection, orders, presentation, texture policy and all 3D drawing.
import {menus} from "./ui.js";
import {multiplayer} from "./multiplayer.js";
import init, { start } from "./client.js";
import * as saves from "./saves.js";
import { catalog, compile } from "./network.js";

const $ = id => document.getElementById(id);
const canvas = $("world"), mini = $("overview");
const chart = mini.getContext("2d");
const front = $("front");
const empty = new Uint8Array();
const stock = [...document.querySelectorAll("#stock b")];
const resources = ["Food", "Wood", "Stone", "Gold", "Iron"];
const controls = new Set();
let config, root, scenario, driver, worker, disposeDecoder, state, module, opening, run = 0;
let busy = false, paused = false, speed = 1, saving = false, settled = false, needsHud = false;
let lastTime = 0, debt = 0, hudTime = 0, lastUi = "", lastCommands = "", previousGroups = "", shown = 0;
let dragFrom, pressed, confirmAction, toastTimer, frontEnd, messageTimeout;
let prefs, volume, lastDraw = 0, nextAuto = 0;
let media, saveKey, lobby;
const progress = $("progress");
const deviceScale = () => Math.min(2, devicePixelRatio || 1);

function preference(key, fallback) {
    try { return localStorage.getItem("ee." + key) ?? fallback; } catch { return fallback; }
}

function remember(key, value) {
    try { localStorage.setItem("ee." + key, value); } catch { /* Session only. */ }
}

let quickSave, destination, fileMode;
let slots = [];
function compatibleMap(record) {
    // AI scripts and even gzip headers can change between deployments.
    // Require the same opening. Rust checks the restored state, random
    // streams, tick and processed inputs before it accepts a checkpoint.
    if (!record || typeof record.version !== "string") return;
    if (record.version !== saveKey && !/^[0-9a-f]{64}\.pack(?:\.[0-9a-f]{64}\.pack)*$/.test(record.version)) return;
    return config.maps.find(map => map.name === record.start);
}
async function listSaves() {
    const items = await saves.list();
    quickSave = items.find(record => record.slot === "local" && compatibleMap(record));
    return items;
}

function saveError(error) {
    const message = error.message || String(error);
    if (frontEnd?.running) tell(message);
    else if (driver) notify(message);
    else frontNotice(message);
}

async function loadSlot(info) {
    if (!info) return tell("Choose a saved game.");
    try {
        const record = await saves.read(info.slot);
        const map = compatibleMap(record);
        if (!map) throw Error("This save is unavailable or belongs to a different game build.");
        if (driver) ask("Load this save and discard unsaved progress?", () => begin(map, record));
        else await begin(map, record);
    } catch (error) { saveError(error); }
}

async function openArchive(mode) {
    const token = run;
    let error;
    try { slots = await listSaves(); }
    catch { slots = []; error = "Browser storage unavailable. You can still open an exported save."; }
    if (token !== run || !frontEnd.running) return;
    fileMode = mode;
    const labels = slots.map(info => {
        if (!compatibleMap(info)) return info.name + " (different build)";
        return info.name + (info.version === saveKey ? "" : " (older data)");
    });
    const suggested = state ? scenario.title + " " + formatTime(state.ms) : "";
    frontEnd.ui.files(labels, mode, suggested);
    if (error) tell(error);
}

async function exportSlot() {
    const info = slots[frontEnd.ui.selected_file()];
    if (!info) return tell("Choose a saved game to export.");
    try {
        const record = await saves.read(info.slot);
        if (!record) throw Error("This save was removed");
        saves.download(record);
    } catch (error) { saveError(error); }
}

function requestSave(target) {
    if (saving || !state || settled) return;
    destination = target;
    saving = "requested";
    if (fileMode) frontNotice("Saving…");
}

function namedSave(value) {
    const name = value.trim();
    if (!name || name.length > 100) return tell("Enter a name from 1 to 100 characters.");
    const existing = slots.find(s => s.name.toLowerCase() === name.toLowerCase());
    if (existing) {
        ask("Replace the saved game " + existing.name + "?", () => requestSave({slot: existing.slot, name}));
    } else requestSave({slot: "named:" + crypto.randomUUID(), name});
}

function saveResult(message, success) {
    if (fileMode === "save" && success) resume();
    if (frontEnd.running) tell(message);
    else notify(message);
}

async function openFile(file) {
    if (!file || driver) return;
    try {
        const record = await saves.fromFile(file);
        const map = compatibleMap(record);
        if (!map) throw Error("This file requires a different game build.");
        await begin(map, record);
    } catch (error) { saveError(error); }
}

function fileAction(event) {
    if (saving) return;
    if (event.open === "back") {
        fileMode = null;
        if (driver) frontEnd.ui.pause(paused, lobby.playing);
        else frontEnd.ui.single();
    } else if (event.open) openArchive(event.open);
    else if (event.write !== undefined) namedSave(event.write);
    else if (event.load !== undefined) loadSlot(slots[event.load]);
    else if (event.delete !== undefined) {
        const item = slots[event.delete];
        if (!item) return tell("Choose a saved game to delete.");
        ask("Delete " + item.name + "?", async () => {
            try { await saves.remove(item.slot); await openArchive(fileMode); }
            catch (e) { saveError(e); }
        });
    }
}


async function savedData(checkpoint) {
    if (!checkpoint) throw Error(state.notices?.[0] || "The engine could not write this save.");
    const record = {...destination, date: Date.now(), key: scenario.key, start: scenario.name,
        ms: state.ms, checksum: state.checksum, version: saveKey};
    await saves.write(record, driver.save_view(), checkpoint);
    if (record.slot.startsWith("auto:")) {
        const auto = (await saves.list()).filter(s => s.slot.startsWith("auto:"));
        for (const old of auto.slice(prefs.state.autosave_count)) await saves.remove(old.slot);
    }
    await listSaves();
    return record;
}

function formatTime(ms) {
    const seconds = Math.max(0, Math.floor(ms / 1000));
    return Math.floor(seconds / 60).toString().padStart(2, "0") + ":" + String(seconds % 60).padStart(2, "0");
}

function notify(text) {
    clearTimeout(toastTimer);
    $("notice").textContent = text;
    $("notice").hidden = !text;
    toastTimer = setTimeout(() => { $("notice").hidden = true; }, 3000);
}

function applyPreferences(settings, persist = false) {
    prefs = settings;
    const values = settings.state;
    front.dataset.textures = values.texture_resolution ? "4x" : "original";
    volume = values.sound_volume * values.master_volume / 10000;
    canvas.style.filter = settings.brightness === 100 ? "" : "brightness(" + settings.brightness + "%)";
    frontEnd.scale(settings.scale);
    if (persist) {
        remember("settings", JSON.stringify(values));
        if ((values.window_mode === 0) !== Boolean(document.fullscreenElement)) fullscreen();
        driver?.high(Boolean(values.texture_resolution));
        if (state) {
            resize();
            commandButtons();
            scheduleAuto();
        }
    }
}

function scheduleAuto() {
    nextAuto = !lobby.playing && prefs.state.autosave_minutes ?
        state.ms + prefs.state.autosave_minutes * 60000 : 0;
}

function autosave() {
    if (saving || !nextAuto || state.ms < nextAuto || settled || lobby.playing) return;
    scheduleAuto();
    const slot = "auto:" + crypto.randomUUID();
    requestSave({slot, name:"Auto " + scenario.title + " " + formatTime(state.ms)});
}

function frontNotice(text) {
    clearTimeout(messageTimeout);
    $("setup-message").textContent = text;
    messageTimeout = setTimeout(() => { $("setup-message").textContent = ""; }, 4500);
}

async function boot() {
    const [match, assets, page] = await Promise.all([
        catalog("match.json"), catalog("media.json"), compile("client_bg.wasm"),
    ]);
    module = page;
    await init({module_or_path: page});
    config = match;
    root = new URL(config.assets, location.href).href.replace(/\/$/, "");
    saveKey = config.parts.map(p => p.name).join(".");
    const cue = assets.ui.click && new Audio(root + "/audio/" + assets.ui.click + ".wav");
    frontEnd = await menus(front, assets, config.maps, root, preference("name", "Player 1"), event => {
        const level = event.testVolume === undefined ? volume : event.testVolume / 10000;
        if ((event.click || event.testVolume !== undefined) && cue && level) {
            cue.currentTime = 0;
            cue.volume = 0.38 * level;
            cue.play().catch(() => {});
        }
        frontAction(event);
    }, failure);
    applyPreferences(JSON.parse(frontEnd.ui.preferences(preference("settings", ""),
        preference("4x","no") === "yes", preference("sound","on") === "on", preference("wasd","no") === "yes")));
    lobby = multiplayer(frontEnd.ui, config, assets.ui.lobby, {
        start: map => begin(map, null, true),
        pause: setPaused,
        orders: () => JSON.parse(driver.request(0)).orders,
        advance(request) {
            if (!worker || busy) throw Error("Game turn arrived before the simulation was ready.");
            busy = true;
            worker.postMessage(JSON.stringify(request));
        },
        chat: (name, text) => notify(name + " - " + text),
        notice: frontNotice,
        disconnected(message) {
            if (settled) return;
            shutdown();
            tell(message);
        },
    });
    delete assets.ui;
    media = JSON.stringify(assets);
    $("loading").hidden = true;
    $("abort").hidden = false;
    frontEnd.show(true);
    try {
        await listSaves();
    } catch {
        frontNotice("Browser storage unavailable. You can still play without saving.");
    }
}

function decoderBridge(wasm) {
    const decoder = new Worker("decode-worker.js", { type: "module" });
    const pending = new Map();
    let sequence = 0, failed;
    const stop = message => {
        decoder.terminate();
        failed = Error(message);
        for (const job of pending.values()) job.reject(failed);
        pending.clear();
    };
    disposeDecoder = () => stop("Game closed");
    decoder.onerror = e => stop(e.message || "Texture decoder stopped");
    decoder.onmessageerror = () => stop("Invalid texture response");
    decoder.onmessage = ({ data }) => {
        const job = pending.get(data.id);
        pending.delete(data.id);
        if (!job) return;
        if (data.error) job.reject(data.error);
        else job.resolve(data.rgba);
    };
    decoder.postMessage({ module: wasm });
    return (buffer, metadata) => new Promise((resolve, reject) => {
        if (failed) return reject(failed);
        const id = ++sequence;
        pending.set(id, { resolve, reject });
        try {
            decoder.postMessage({ id, buffer, metadata }, [buffer]);
        } catch (e) {
            pending.delete(id);
            reject(e);
        }
    });
}

function failure(error) {
    console.error(error);
    shutdown();
    clearTimeout(messageTimeout);
    $("setup-message").textContent = String(error.message || error).slice(-550);
}

function shutdown(keepRoom = false) {
    if (!keepRoom) lobby?.close();
    ++run;
    $("speed").disabled = keepRoom;
    fileMode = confirmAction = null;
    slots = [];
    $("lobby").classList.remove("in-game");
    delete canvas.dataset.match;
    opening?.abort();
    worker?.terminate();
    disposeDecoder?.();
    driver?.free();
    driver = worker = disposeDecoder = opening = state = null;
    controls.clear();
    paused = settled = busy = saving = false;
    pressed = dragFrom = null;
    lastUi = lastCommands = previousGroups = "";
    debt = shown = 0;
    $("groups").replaceChildren();
    $("battle").hidden = $("loading").hidden = true;
    $("lobby").hidden = false;
    frontEnd?.show(true);
    $("setup-message").textContent = "";
}

function resize() {
    if (!driver || $("battle").hidden) return;
    const scale = deviceScale() * prefs.render / 100;
    const w = canvas.clientWidth, h = canvas.clientHeight;
    canvas.width = Math.floor(w * scale);
    canvas.height = Math.floor(h * scale);
    driver.resize(w, h, scale);
}

async function begin(map, save, duel = false) {
    shutdown(duel);
    if (duel) {
        speed = 1;
        $("speed").textContent = "2.5\u00d7";
    }
    const token = run;
    scenario = map;
    frontEnd.hide();
    $("loading").hidden = false;
    $("status").textContent = "Loading the game…";
    progress.value = 0;
    try {
        const resumed = save ? await saves.unpack(save) : null;
        if (token !== run) return;
        const controller = opening = new AbortController();
        let prepared = false;
        function show() {
            if (!prepared || !driver || token !== run) return;
            opening = null;
            $("battle").hidden = false;
            $("loading").hidden = $("lobby").hidden = true;
            resize();
            if (duel) {
                busy = true;
                worker.postMessage(JSON.stringify({ticks:0, draw:true, map:true, players:[[],[]]}));
            } else send(0);
        }
        const local = worker = new Worker("worker.js");
        local.onerror = event => { if (token === run) failure(Error(event.message || "Worker stopped")); };
        local.onmessage = ({ data }) => {
            if (token !== run) return;
            try {
                if (data.error) throw Error(data.error);
                if (data.total) {
                    progress.value = 85 * data.loaded / data.total;
                    $("status").textContent = "Loading game data · " + Math.round(data.loaded / 1048576) + " / " +
                        Math.ceil(data.total / 1048576) + " MiB";
                } else if (data.initializing) {
                    $("status").textContent = save ? "Restoring your game…" : "Preparing " + scenario.title + "…";
                    progress.value = 90;
                } else if (data.ready) {
                    prepared = true;
                    show();
                } else if (data.reply) {
                    driver.receive(data.reply, data.models || empty);
                    busy = false;
                    needsHud = true;
                    if (!state) {
                        if (save?.view) driver.restore_view(save.view);
                        refresh();
                        if (save && state.checksum !== save.checksum) throw Error("Save did not restore correctly.");
                        scheduleAuto();
                        lastTime = performance.now();
                        setPaused(duel ? lobby.paused : Boolean(save));
                        if (save && save.version !== saveKey) notify("Save verified. Continuing with updated game data.");
                        canvas.focus({ preventScroll: true });
                        requestAnimationFrame(t => loop(t, token));
                    }
                    if (duel) {
                        if (needsHud) refresh();
                        lobby.frame(state);
                    }
                    if (saving === "sent") {
                        saving = "writing";
                        refresh();
                        if (!data.checkpoint) state.notices = JSON.parse(data.reply).frame.notices;
                        savedData(data.checkpoint).then(record => {
                            if (run === token) saveResult("Saved · " + formatTime(record.ms), true);
                        }).catch(error => {
                            if (run === token) saveResult("Save failed · " + error.message);
                        }).finally(() => {
                            if (run !== token) return;
                            saving = false;
                        });
                    }
                }
            } catch (e) { failure(e); }
        };
        local.postMessage({ scenario: scenario.key, revision: config.revision, resume: resumed, seat:lobby.seat },
            resumed ? [resumed.buffer] : []);
        const gl = new URLSearchParams(location.search).get("renderer") === "gl";
        const view = await start(canvas, media, root, decoderBridge(module), Boolean(prefs.state.texture_resolution), gl);
        if (token !== run) { view.free(); return; }
        driver = view;
        show();
    } catch (e) { if (token === run) failure(e); }
}

function send(ticks) {
    if (busy || !driver) return;
    busy = true;
    let request = driver.request(ticks);
    if (saving === "requested") {
        request = JSON.stringify({ ...JSON.parse(request), save: true });
        saving = "sent";
    }
    worker.postMessage(request);
}

function pause(value) {
    if (lobby.playing) lobby.pause(value);
    else setPaused(value);
}

function setPaused(value) {
    paused = value;
    debt = 0;
    $("pause").textContent = paused ? "▶" : "Ⅱ";
    $("pause").setAttribute("aria-label", paused ? "Resume" : "Pause");
    $("paused").hidden = !paused;
}

function loop(time, token) {
    if (token !== run || !driver) return;
    try {
        const elapsed = Math.max(0, Math.min(time - lastTime, 200));
        lastTime = time;
        const active = !frontEnd.running && !document.hidden && !settled;
        if (!lobby.playing && active && !paused) debt = Math.min(250, debt + elapsed * speed);
        if (!lobby.playing && !busy && !settled) {
            const ticks = !active || paused ? 0 : Math.min(10, Math.floor(debt / 25));
            if (ticks || driver.has_orders() || saving === "requested") {
                debt -= ticks * 25;
                send(ticks);
            }
        }
        if (active) {
            const pressed = (...keys) => keys.some(k => controls.has(k)) ? 1 : 0;
            const x = pressed("ArrowRight", "KeyD") - pressed("ArrowLeft", "KeyA");
            const y = pressed("ArrowDown", "KeyS") - pressed("ArrowUp", "KeyW");
            const pan = elapsed * 0.65 * prefs.state.side_scroll / 200;
            if (x || y) driver.pan(x * pan, y * pan);
            if (!paused) autosave();
            const turn = pressed("KeyQ", "Backquote") - pressed("KeyE", "reverse");
            if (turn) driver.rotate(turn * elapsed * 0.0016);
            const zoom = pressed("BracketRight") - pressed("BracketLeft");
            if (zoom) driver.zoom(canvas.clientWidth / 2, canvas.clientHeight / 2, zoom * elapsed * 0.006);
        }
        if (prefs.fps <= 0 || time - lastDraw >= 1000 / prefs.fps - 0.8) {
            if (driver.draw(Math.min(0.2, (time - lastDraw) / 1000))) shown++;
            lastDraw = time;
        }
        if (time - hudTime > 90 || needsHud && !shown) {
            hudTime = time;
            if (needsHud) refresh();
            drawMap();
            graphics();
        }
        requestAnimationFrame(t => loop(t, token));
    } catch (e) { failure(e); }
}

function drawMap() {
    const rgba = driver.minimap();
    chart.putImageData(new ImageData(new Uint8ClampedArray(rgba.buffer), mini.width, mini.height), 0, 0);
    const points = driver.viewport();
    chart.beginPath();
    for (let i = 0; i < 8; i += 2) chart.lineTo(points[i] * mini.width, points[i + 1] * mini.height);
    chart.closePath();
    chart.lineWidth = 1.35;
    chart.strokeStyle = "#fff6ca";
    chart.stroke();
}

function node(tag, text, cl) {
    const el = document.createElement(tag);
    if (text !== undefined) el.textContent = text;
    if (cl) el.className = cl;
    return el;
}

function picture(url, cl) {
    const img = new Image();
    img.src = url;
    img.alt = "";
    if (cl) img.className = cl;
    return img;
}

function control(action, name, value) {
    const b = node("button", name);
    b.dataset.action = action;
    b.dataset.value = value || 0;
    return b;
}

function describe() {
    const card = $("selection"), a = state.selected;
    card.replaceChildren();
    if (!a) {
        card.append(node("h3", scenario.title), node("p", scenario.opponent + " · " + scenario.difficulty),
            node("p", "Select citizens to gather resources or build. Choose the Capitol to train more."));
        return;
    }
    if (a.icon) card.append(picture(a.icon, "portrait"));
    card.append(node("h3", a.name + (state.count > 1 ? " × " + state.count : "")));
    const hp = a.hp[1] > 0 ? a.hp[0] + " / " + a.hp[1] + " HP" : "";
    card.append(node("p", [hp, a.status].filter(Boolean).join(" · "), "status"));
    if (a.power > 0) card.append(node("p", a.power + " power"));
    if (a.amount > 0) card.append(node("p", a.amount + " " + (resources[a.resource] || "remaining")));
    if (a.abilities.garrison_limit) {
        card.append(node("p", "Garrison " + a.garrisoned + " / " + a.abilities.garrison_limit));
    }
    if (a.abilities.transport) card.append(node("p", "Cargo " + a.cargo + " / " + a.abilities.capacity));
    if (a.current) {
        if (a.building && a.owner === state.local) {
            const current = control("cancel-current", a.current + " \u00b7 " + a.remaining + "s  \u00d7", a.tech);
            current.className = "production";
            current.title = "Cancel current production";
            card.append(current);
        } else card.append(node("p", a.current + " \u00b7 " + a.remaining + "s"));
    }
    if (a.queue.length) {
        const list = node("div", undefined, "queued");
        const byTech = new Map();
        for (const [id,name] of a.queue) {
            if (!byTech.has(id)) byTech.set(id, { name, count: 0 });
            byTech.get(id).count++;
        }
        for (const [id, { name, count }] of byTech) {
            const remove = control("cancel-queued", count + " " + name + "  \u00d7", id);
            remove.title = "Remove one from the queue. Shift-click to remove up to five.";
            list.append(remove);
        }
        card.append(list);
    }
    if (state.cargo.length) {
        const list = node("div", undefined, "unitline");
        for (const p of state.cargo) {
            const b = control("release", "", p.id);
            const status = p.ready ? p.action : "Orders pending for";
            b.title = status + " " + p.name + " (" + p.hp.join(" / ") + " HP)";
            b.disabled = !p.ready;
            b.setAttribute("aria-label", b.title);
            b.append(p.icon ? picture(p.icon) : p.name.charAt(0));
            list.append(b);
        }
        card.append(list);
    }
    if (state.count > 1) {
        const list = node("div", undefined, "unitline");
        for (const [id, name, icon] of state.units) {
            const b = control("select", "", id);
            b.title = name;
            b.append(icon ? picture(icon) : name.charAt(0));
            list.append(b);
        }
        card.append(list);
    }
}

function commandButtons() {
    const panel = $("orders"), a = state.selected;
    panel.replaceChildren();
    function badge(button, key) {
        if (!key || (prefs.state.wasd && "WASDQE".includes(key))) return;
        button.title += " (" + key + ")";
        button.append(node("kbd", key));
    }
    function prices(cost) {
        return (cost || []).map((n, i) => n > 0 ? n + " " + resources[i].toLowerCase() : "").filter(Boolean).join(", ");
    }
    if (!a || a.owner !== state.local) {
        panel.append(node("p", a ? "Select one of your own units to issue orders." :
            "Drag to select a group. Right click to move, gather or attack. Press F1 for controls.", "guide"));
        return;
    }
    for (const item of state.choices) {
        const button = control("tech", "", item.id);
        const cost = item.spell ? item.spell.cost + " power" : prices(item.cost);
        const time = item.spell ? (item.spell.range > 0 ? "Range " + item.spell.range : "") :
            Math.ceil(item.duration / 1000) + "s";
        const [done, required] = item.progress || [0, 0];
        const progress = item.progress && !item.available && required > 0 ? done + "/" + required : "";
        const condition = progress ? progress + " qualifying buildings or technologies completed"
            : item.counts ? "Counts toward the next age" : "";
        button.title = [item.action + " " + item.name, cost, time,
            condition].filter(Boolean).join(" · ");
        if (item.cost.some((n, i) => n > state.player.resources[i])) button.classList.add("costly");
        button.disabled = !item.available;
        if (item.available) badge(button, item.key);
        if (item.counts) button.append(node("span", "↑", "advance"));
        const face = progress ? node("em", progress, "progress") : item.icon ? picture(item.icon) : node("em", "↑");
        button.append(face, node("span", item.name, "label"));
        panel.append(button);
    }
    const can = a.abilities;
    for (const item of state.commands) {
        const button = control(item.action, "", item.value);
        button.title = [item.hint || item.name, prices(item.cost)].filter(Boolean).join(" \u00b7 ");
        button.disabled = Boolean(item.disabled);
        if (item.active) button.classList.add("active");
        if (item.costly) button.classList.add("costly");
        badge(button, item.key);
        button.append(item.icon ? picture(item.icon) : node("em", item.symbol), node("span", item.name, "label"));
        panel.append(button);
    }
    function choose(type, title, options, current) {
        const label = node("label", title, "tactics");
        const menu = node("select");
        menu.setAttribute("aria-label", title);
        const prompt = new Option(title, "");
        prompt.disabled = true;
        menu.append(prompt);
        for (const [value, text] of options) menu.append(new Option(text, value));
        menu.value = current == null ? "" : String(current);
        menu.onchange = () => {
            if (menu.value) action(type, Number(menu.value));
            menu.blur();
            canvas.focus({preventScroll:true});
            if (current == null) menu.value = "";
        };
        label.append(menu);
        panel.append(label);
    }
    if (can.behavior) choose("behavior", "Stance", [[0,"Scout"], [1,"Stand ground"], [2,"Guard"], [5,"Aggressive"]], a.behavior);
    if (can.formation && state.count > 1) choose("formation", "Formation", [
        "Short line", "Long line", "Loose line", "Staggered line", "Deep wedge", "Shallow wedge", "Inward circle", "Outward circle"
    ].map((text,id) => [id,text]));

}

function refresh() {
    state = JSON.parse(driver.hud());
    needsHud = false;
    const player = state.player;
    if (lobby.playing) {
        const {pt, checksum, inputs, local, result} = state;
        canvas.dataset.match = JSON.stringify({pt, checksum, inputs, local, result});
    }
    $("epoch").textContent = state.epoch;
    $("clock").textContent = formatTime(state.ms);
    for (let i = 0; i < 5; i++) stock[i].textContent = player.resources[i];
    stock[5].textContent = player.population.join("/");
    $("idle").hidden = state.idle === 0;
    $("idle").textContent = "Idle · " + state.idle;
    $("intent").hidden = !state.mode;
    $("intent").textContent = state.mode + " · Esc to cancel";
    canvas.classList.toggle("target", Boolean(state.mode));
    const hover = state.hover;
    $("focus").hidden = !hover;
    if (hover) $("focus").textContent = hover.name + (hover.amount > 0 ? " · " + hover.amount : "");
    const ui = JSON.stringify([state.selected, state.units, state.count, state.cargo]);
    if (lastUi !== ui) { lastUi = ui; describe(); }
    const commands = JSON.stringify([state.selected?.class, state.selected?.owner, state.selected?.built,
        state.selected?.behavior, state.selected?.locked, state.count, state.intent, state.choices, state.commands,
        state.choices.map(c => c.cost.some((n, i) => n > player.resources[i]))]);
    if (commands !== lastCommands) { lastCommands = commands; commandButtons(); }
    const groups = state.groups.join();
    if (groups !== previousGroups) {
        previousGroups = groups;
        $("groups").replaceChildren();
        state.groups.forEach((n, i) => {
            if (n) $("groups").append(control("group", i + " · " + n, i));
        });
    }
    const notice = driver.notice();
    if (notice) notify(notice);
    const sound = driver.sound();
    if (sound && volume && prefs.state.max_sounds && (!document.hidden || !prefs.state.mute_in_background)) {
        const cue = new Audio(root + "/audio/" + sound + ".wav");
        cue.volume = 0.38 * volume;
        cue.play().catch(() => {});
    }
    if (state.result && !settled) {
        settled = true;
        menu("end");
    }
}

function graphics() {
    const [original, high, pending, failed] = driver.stats();
    canvas.dataset.graphics = [driver.backend(), original + " originals", high + " enhanced",
        pending && pending + " loading", failed && failed + " unavailable"].filter(Boolean).join(" · ");
}

function frontAction(event) {
    lobby.action(event);
    if (event.notice) tell(event.notice);
    if (event.preferences) applyPreferences(event.preferences, true);
    if (event.name !== undefined) remember("name", event.name);
    if (event.answer !== undefined) {
        const action = confirmAction;
        confirmAction = null;
        action?.(event.answer);
    }
    switch (event.open) {
        case "save": case "load": case "restore": case "back": fileAction(event); break;
        case "resume": resume(); break;
        case "toggle": pause(!paused); resume(); break;
        case "resign": resume(); action("resign"); pause(false); break;
        case "restart": begin(scenario); break;
        case "home": shutdown(); break;
        case "settings": frontEnd.ui.settings(JSON.stringify(prefs.state), !!document.fullscreenElement); break;
        case "defaults": ask("Restore the default game settings?", () => frontEnd.ui.settings_defaults()); break;
        case "exit":
            if (document.fullscreenElement) document.exitFullscreen().catch(() => {});
            tell("Close this tab to exit the game.");
            break;
        default: if (fileMode) fileAction(event); break;
    }
    if (event.start) {
        speed = event.speed / 2.5;
        $("speed").textContent = event.speed + "×";
        begin(config.maps.find(m => m.key === event.start));
    }
}

function showOverGame() {
    controls.clear();
    debt = 0;
    $("lobby").hidden = false;
    $("lobby").classList.add("in-game");
    frontEnd.show(false);
}

function promptPlayer(text, question, answer) {
    const overGame = !frontEnd.running && Boolean(driver);
    if (overGame) showOverGame();
    confirmAction = accepted => {
        if (overGame) resume();
        if (accepted || !question) answer?.();
    };
    frontEnd.ui.prompt(text, question, overGame);
}

function tell(text, answer) { promptPlayer(text, false, answer); }
function ask(text, yes) { promptPlayer(text, true, yes); }

function menu(which = "pause") {
    if (which === "help") return tell("Select units with a click or box. Right-click for orders. Shift queues orders. Tab cycles idle citizens, H finds a town centre, and comma cycles idle military. Ctrl + a digit saves a group.\n\nF3 pauses. F4 saves. Shift+F4 loads. Esc opens the game menu. In Play Saved Game press Ctrl+O to open a file or Ctrl+S to export a selection.");
    if (which === "end") return tell(state.result + "\n" + state.epoch + " · " + formatTime(state.ms), shutdown);
    showOverGame();
    frontEnd.ui.pause(paused, lobby.playing);
}

function resume() {
    fileMode = null;
    frontEnd.hide();
    $("lobby").hidden = true;
    canvas.focus({preventScroll:true});
    lastTime = performance.now();
    debt = 0;
}

function action(key, value = 0, e = {}) {
    if (key === "delete" || key === "disband") {
        const can = state.selected?.abilities;
        if (state.selected?.owner !== state.local || !can?.[key]) return;
        const all = key === "disband" || e.shiftKey;
        const target = state.count === 1 ? state.selected.name : all ? state.count + " selected units" : "one selected unit";
        ask((key === "disband" ? "Disband " : "Delete ") + target + "?", () => {
            driver.action(all ? key : "delete-one", 0, false, false);
            refresh();
        });
        return;
    }
    driver.action(key, value, Boolean(e.shiftKey), Boolean(e.ctrlKey || e.metaKey));
    refresh();
}

$("abort").onclick = () => shutdown();
$("menu").onclick = () => menu();
$("help").onclick = () => menu("help");
$("file").onchange = e => {
    const [file] = e.target.files;
    e.target.value = "";
    openFile(file);
};
front.ondragover = e => { if (!driver) e.preventDefault(); };
front.ondrop = e => {
    e.preventDefault();
    openFile(e.dataTransfer.files[0]);
};
async function fullscreen() {
    try {
        if (document.fullscreenElement) await document.exitFullscreen();
        else await document.documentElement.requestFullscreen({navigationUI:"hide"});
    } catch {
        const message = "Full screen is unavailable in this browser.";
        if (frontEnd?.running) frontNotice(message);
        else notify(message);
    }
}

// The browser requires a user gesture, before the next Iced frame.
document.addEventListener("fullscreenchange", resize);
window.addEventListener("keydown", e => {
    if (e.isComposing || e.repeat || e.ctrlKey || e.metaKey) return;
    if (e.key === "F11" || (e.altKey && e.key === "Enter")) {
        e.preventDefault();
        e.stopImmediatePropagation();
        fullscreen();
    } else if (e.key === "Escape" && document.fullscreenElement) {
        e.preventDefault();
        e.stopImmediatePropagation();
        fullscreen();
    }
}, true);
$("pause").onclick = () => pause(!paused);
$("speed").onclick = () => {
    speed = speed === 4 ? 0.5 : speed * 2;
    $("speed").textContent = speed + "×";
};
$("battle").addEventListener("click", e => {
    const target = e.target.closest("[data-action]");
    if (target && driver && state && !settled) action(target.dataset.action, Number(target.dataset.value) || 0, e);
});

function pointer(e, el) {
    const r = el.getBoundingClientRect();
    return [e.clientX - r.left, e.clientY - r.top];
}
canvas.oncontextmenu = mini.oncontextmenu = e => e.preventDefault();
canvas.onpointerdown = e => {
    if (!state || settled) return;
    canvas.focus({ preventScroll: true });
    canvas.setPointerCapture(e.pointerId);
    const [x, y] = pointer(e, canvas);
    pressed = prefs.state.right_handed || e.button === 1 ? e.button : 2 - e.button;
    if (pressed === 1) {
        dragFrom = [x, y];
        e.preventDefault();
    } else {
        driver.press(x, y, pressed === 2, e.shiftKey, e.ctrlKey);
        needsHud = true;
    }
};
canvas.onpointermove = e => {
    if (!state || settled) return;
    const [x, y] = pointer(e, canvas);
    if (dragFrom) {
        const grab = prefs.state.grab_scroll / 20;
        driver.pan((dragFrom[0] - x) * grab, (dragFrom[1] - y) * grab);
        dragFrom = [x, y];
    }
    driver.point(x, y);
    needsHud = true;
};
let click;
canvas.onpointerup = e => {
    if (!state) return;
    if (pressed === 0) {
        const [x, y] = pointer(e, canvas);
        const twice = click && e.timeStamp - click.time < 360 && Math.hypot(click.x - x, click.y - y) < 8;
        driver.release(x, y, e.shiftKey, e.ctrlKey, Boolean(twice));
        click = { x, y, time: e.timeStamp };
        refresh();
    }
    pressed = dragFrom = null;
};
canvas.onpointercancel = () => { dragFrom = pressed = null; if (driver) action("cancel"); };
canvas.onpointerleave = () => { if (driver && !dragFrom) { driver.point(-10000, -10000); needsHud = true; } };
canvas.addEventListener("wheel", e => {
    if (!state) return;
    e.preventDefault();
    driver.zoom(...pointer(e, canvas), -Math.sign(e.deltaY) * prefs.state.mouse_sensitivity / 31);
}, { passive: false });

function miniAction(e, order) {
    if (!state) return;
    const [x, y] = pointer(e, mini);
    driver.mini(x / mini.clientWidth, y / mini.clientHeight, order, e.shiftKey);
    needsHud = true;
}
mini.onpointerdown = e => {
    mini.setPointerCapture(e.pointerId);
    miniAction(e, e.button === 2);
};
mini.onpointermove = e => { if (e.buttons === 1) miniAction(e, false); };

const held = ["ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown", "BracketLeft", "BracketRight"];
const cameraKeys = ["KeyW", "KeyS", "KeyA", "KeyD", "KeyQ", "KeyE"];
window.addEventListener("keydown", e => {
    if (fileMode && !confirmAction && (e.ctrlKey || e.metaKey) && !e.altKey && !e.repeat) {
        if (e.code === "KeyO" && !driver) {
            e.preventDefault();
            $("file").click();
        } else if (e.code === "KeyS") {
            e.preventDefault();
            exportSlot();
        }
    }
    if (!state || settled || frontEnd?.running || e.target instanceof HTMLSelectElement) return;
    const key = e.code, ctrl = e.ctrlKey || e.metaKey;
    if (!ctrl && !e.altKey && (held.includes(key) || (prefs.state.wasd && cameraKeys.includes(key)))) {
        controls.add(key);
    } else if (e.repeat) {
        if (!controls.has(key) && key !== "Tab" && !/^Key[A-Z]$/.test(key)) return;
    } else if (key === "Escape") {
        if (driver.has_intent()) action("cancel");
        else menu();
    } else if (key === "F1") menu("help");
    else if (key === "F10") menu();
    else if (key === "F3") pause(!paused);
    else if (key === "F4" && !e.altKey && !ctrl) {
        if (lobby.playing) notify("Saving is available in single player.");
        else if (!e.shiftKey) requestSave({slot:"local", name:"Quick save"});
        else if (quickSave) loadSlot(quickSave);
        else notify("No quick save");
    } else if (key === "Delete" || key === "Backspace") action("delete", 0, e);
    else if (!lobby.playing && (key === "NumpadAdd" || key === "NumpadSubtract")) {
        speed = Math.max(0.5, Math.min(4, speed * (key === "NumpadAdd" ? 2 : 0.5)));
        $("speed").textContent = speed + "×";
    } else if (driver.key(key, e.shiftKey, ctrl, e.altKey)) refresh();
    else if (key === "Backquote" && !ctrl && !e.altKey) controls.add(e.shiftKey ? "reverse" : key);
    else return;
    e.preventDefault();
});
window.addEventListener("keyup", e => {
    controls.delete(e.code);
    if (e.code === "Backquote") controls.delete("reverse");
});
window.addEventListener("blur", () => controls.clear());
window.addEventListener("resize", resize);
document.addEventListener("visibilitychange", () => {
    lastTime = performance.now();
    debt = 0;
    controls.clear();
});
boot().catch(failure);
