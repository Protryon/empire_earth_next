// DOM, browser storage and event-loop integration. Rust handles the simulation,
// projection, selection, orders, presentation, texture policy and all 3D drawing.
import {menus} from "./ui.js";
import {multiplayer} from "./multiplayer.js";
import init, { start } from "./client.js";
import * as saves from "./saves.js";
import { catalog, compile } from "./network.js";

const $ = id => document.getElementById(id);
const canvas = $("world"), overlay = $("hud");
let hud, onHud = false, panelDirty = false;
const front = $("front");
const empty = new Uint8Array();
let config, root, scenario, driver, worker, disposeDecoder, state, module, opening, run = 0;
let busy = false, paused = false, saving = false, settled = false, needsHud = false;
let lastTime = 0, debt = 0, hudTime = 0, shown = 0;
let dragFrom, pressed, confirmAction, toastTimer, frontEnd;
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

let destination, fileMode;
let slots = [];
function solo(map) {
    // Restart preserves the choices, but asks the game for a fresh random map.
    const seed = crypto.getRandomValues(new Uint32Array(1))[0];
    return {...map, start:{selection:map.selection, seed}};
}

function compatibleMap(record) {
    // Rust verifies the restored state, random streams, tick and processed
    // inputs before accepting a checkpoint, including one from older data.
    if (!record || typeof record.version !== "string") return;
    if (record.version !== saveKey && !/^[0-9a-f]{64}\.pack(?:\.[0-9a-f]{64}\.pack)*$/.test(record.version)) return;
    if (typeof record.start !== "string") return;
    if (/^[0-9a-f]{64}\.ees$/.test(record.start)) {
        // An older portable checkpoint contains its own world. Keep its
        // metadata intact, and never fetch the retired starting position.
        return {title:record.name || "Saved game", legacy:record.start};
    }
    try {
        const {start, title, opponent, difficulty} = JSON.parse(record.start);
        if (!start?.selection || start.guest || start.guests?.length || !Number.isInteger(start.seed) || typeof title !== "string") return;
        return {start, selection:start.selection, title, opponent, difficulty};
    } catch {
        return;
    }
}
// Resolve the newest compatible record at the time of the request. An
// autosave can rotate or another tab can replace the quick save.
async function loadShortcut(quick) {
    const token = run;
    try {
        const slot = (await saves.list()).find(record =>
            (quick ? record.slot === "local" : record.slot.startsWith("auto:")) && compatibleMap(record));
        if (token !== run || settled || frontEnd.running) return;
        if (slot) await loadSlot(slot);
        else notify(quick ? "No quick save" : "No autosave");
    } catch (error) { if (token === run) saveError(error); }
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
    try { slots = await saves.list(); }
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


async function savedData(checkpoint, frame) {
    // The worker can advance several batches between requesting and taking
    // a checkpoint. Measure the next interval from the actual saved tick.
    const automatic = destination.slot.startsWith("auto:");
    if (automatic) {
        scheduleAuto();
        destination.name ??= "Auto " + scenario.title + " " + formatTime(state.ms);
    }
    if (!checkpoint) throw Error(frame.notices?.[0] || "The engine could not write this save.");
    const {start, title, opponent, difficulty} = scenario;
    const record = {...destination, date: Date.now(), start: scenario.legacy || JSON.stringify({start, title, opponent, difficulty}),
        ms: state.ms, checksum: state.checksum, version: saveKey, replayReason: frame.save_fallback};
    await saves.write(record, driver.save_view(), checkpoint);
    if (automatic) {
        const auto = (await saves.list()).filter(s => s.slot.startsWith("auto:"));
        for (const old of auto.slice(prefs.state.autosave_count)) await saves.remove(old.slot);
    }
    return record;
}

function formatTime(ms) {
    const seconds = Math.max(0, Math.floor(ms / 1000));
    return Math.floor(seconds / 60).toString().padStart(2, "0") + ":" + String(seconds % 60).padStart(2, "0");
}

function notify(text, name = "", mine = false) {
    clearTimeout(toastTimer);
    if (text && hud && state) {
        hud.message(name, text, mine, performance.now());
        panelDirty = true;
    }
    // Visually clipped live region for screen readers. The Iced HUD draws this line.
    $("notice").textContent = text;
    $("notice").hidden = !text;
    toastTimer = setTimeout(() => { $("notice").hidden = true; }, 3000);
}

// The native mixer and browser both use the game's channel count and
// per-sample limits. Only live audio elements hold browser channels.
const playing = new Map();
function stopSound(sound) {
    playing.delete(sound);
    sound.pause();
}
function syncAudio() {
    if (!prefs) return;
    while (playing.size > prefs.channels) stopSound(playing.keys().next().value);
    for (const [sound, sample] of playing) {
        sound.volume = sample.gain * volume;
        sound.muted = document.hidden && prefs.state.mute_in_background;
    }
}
function playSound(id, {limit = 1, volume: percent = 38} = {}, level = volume) {
    if (!id || !level || !limit || !prefs?.channels || (document.hidden && prefs.state.mute_in_background)) return;
    const gain = Math.min(100, percent) / 100;
    const same = [];
    for (const [sound, sample] of playing) if (sample.id === id) same.push(sound);
    if (same.length >= limit) stopSound(same[0]);
    if (playing.size >= prefs.channels) stopSound(playing.keys().next().value);
    const sound = new Audio(root + "/audio/" + id + ".wav");
    const release = () => playing.delete(sound);
    sound.volume = gain * level;
    sound.onended = sound.onerror = release;
    playing.set(sound, {id, gain});
    sound.play().catch(release);
}

function applyPreferences(settings, persist = false) {
    prefs = settings;
    const values = settings.state;
    front.dataset.textures = settings.resolution ? settings.resolution + "x" : "original";
    volume = values.sound_volume * values.master_volume / 10000;
    syncAudio();
    canvas.style.filter = settings.brightness === 100 ? "" : "brightness(" + settings.brightness + "%)";
    frontEnd.scale(settings.scale);
    if (persist) {
        remember("settings", JSON.stringify({...values, texture_resolution:settings.resolution}));
        if ((values.window_mode === 0) !== Boolean(document.fullscreenElement)) fullscreen();
        driver?.settings(settings.zoom, JSON.stringify(values));
        if (state) {
            resize();
            panelDirty = true;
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
    requestSave({slot:"auto:" + crypto.randomUUID()});
}

// Once the Iced runtime has started, it also owns errors in menus.
// The standalone HTML alert is reserved for a failure to start Iced.
function frontNotice(text) {
    if (frontEnd) tell(text);
    else $("setup-message").textContent = text;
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
    const click = assets.ui.click;
    frontEnd = await menus(front, assets, config, root, preference("name", ""), event => {
        if (event.click || event.testVolume !== undefined) {
            playSound(click, undefined, event.testVolume === undefined ? volume : event.testVolume / 10000);
        }
        frontAction(event);
    }, failure, preference("language", "en"));
    applyPreferences(JSON.parse(frontEnd.ui.preferences(preference("settings", ""),
        preference("4x","no") === "yes", preference("sound","on") === "on")));
    lobby = multiplayer(frontEnd.ui, config, assets.ui.lobby, {
        start: map => begin(map, null, true),
        pause: setPaused,
        orders: () => JSON.parse(driver.request(0)).orders,
        advance(request) {
            if (!worker || busy) throw Error("Game turn arrived before the simulation was ready.");
            busy = true;
            worker.postMessage(JSON.stringify(request));
        },
        chat: (name, text, mine) => notify(text, name, mine),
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
        await saves.list();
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
    frontNotice(String(error.message || error).slice(-550));
}

function shutdown(keepRoom = false) {
    if (!keepRoom) lobby?.close();
    ++run;
    hud?.reset();
    touches.clear();
    click = single = null;
    onHud = panelDirty = false;
    frontEnd?.ui.close_match_dialog();
    delete overlay.dataset.controls;
    delete canvas.dataset.state;
    delete canvas.dataset.paused;
    fileMode = confirmAction = null;
    slots = [];
    $("lobby").classList.remove("in-game");
    delete canvas.dataset.match;
    opening?.abort();
    worker?.terminate();
    disposeDecoder?.();
    for (const sound of playing.keys()) stopSound(sound);
    driver?.free();
    driver = worker = disposeDecoder = opening = state = null;
    paused = settled = busy = saving = false;
    pressed = dragFrom = null;
    debt = shown = 0;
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
    // Keep thin strokes on high density phone screens while bounding the
    // software renderer's memory and its cost on large displays.
    const ratio = Math.min(Math.max(deviceScale(), Math.min(w,h)<600 ? 2 : 1),
        Math.sqrt(2_097_152/(w*h)), 4096 / w, 4096 / h);
    overlay.width = Math.floor(w*ratio);
    overlay.height = Math.floor(h*ratio);
    hud.resize(overlay.width, overlay.height, w, h, prefs.scale);
    panelDirty = true;
}

async function begin(map, save, duel = false) {
    shutdown(duel);
    const token = run;
    scenario = map;
    canvas.setAttribute("aria-label", [map.title, map.opponent, map.difficulty].filter(Boolean).join(" \u00b7 "));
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
                const players = Array.from({length: scenario.start.guests.length + 1}, () => []);
                worker.postMessage(JSON.stringify({ticks:0, draw:true, map:true, players}));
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
                } else if (data.interface) {
                    const ui = frontEnd.ui;
                    const wasOpen = ui.match_dialog();
                    const report = hud.sync(ui, driver, data.interface, data.models || empty);
                    if (ui.match_dialog() !== wasOpen) {
                        if (wasOpen) resume();
                        else showOverGame();
                    }
                    if (report) presentHud(JSON.parse(report));
                    else panelDirty = true;
                } else if (data.reply) {
                    const finished = driver.receive(data.reply, data.models || empty);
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
                    // Stop on the actual terminal frame. A second batch before
                    // the next HUD refresh would discard its one-shot report.
                    if ((duel || finished) && needsHud) refresh();
                    if (duel) lobby.frame(state);
                    if (saving === "sent") {
                        saving = "writing";
                        refresh();
                        savedData(data.checkpoint, JSON.parse(data.reply).frame).then(record => {
                            const detail = record.replayReason ? " · command replay (" + record.replayReason + ")" : "";
                            if (run === token) saveResult("Saved · " + formatTime(record.ms) + detail, true);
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
        local.postMessage({ start: scenario.start, revision: config.revision, resume: resumed, seat:lobby.seat, translation:frontEnd.translation },
            resumed ? [resumed.buffer] : []);
        const [view, panel] = await Promise.all([
            start(canvas, media, root, decoderBridge(module), frontEnd.graphics),
            frontEnd.hud(overlay),
        ]);
        if (token !== run) { view.free(); return; }
        hud = panel;
        driver = view;
        driver.settings(prefs.zoom, JSON.stringify(prefs.state));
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
    canvas.dataset.paused = String(paused);
    panelDirty = true;
}

function loop(time, token) {
    if (token !== run || !driver) return;
    try {
        const elapsed = Math.max(0, Math.min(time - lastTime, 200));
        lastTime = time;
        const active = !frontEnd.running && !document.hidden && !settled;
        if (!lobby.playing && active && !paused) debt = Math.min(250, debt + elapsed);
        if (!lobby.playing && !busy && !settled) {
            const ticks = !active || paused ? 0 : Math.min(10, Math.floor(debt / 25));
            if (ticks || driver.has_orders() || saving === "requested") {
                debt -= ticks * 25;
                send(ticks);
            }
        }
        if (active) {
            driver.move_camera(elapsed / 1000);
            if (!paused) autosave();
        }
        if (prefs.fps <= 0 || time - lastDraw >= 1000 / prefs.fps - 0.8) {
            if (driver.draw(Math.min(0.2, (time - lastDraw) / 1000))) shown++;
            lastDraw = time;
        }
        if (time - hudTime > 90 || needsHud && !shown) {
            hudTime = time;
            if (needsHud) refresh();
            if (active) panelDirty = true;
            graphics();
        }
        if (active || frontEnd.ui.match_dialog()) drawHud(time);
        requestAnimationFrame(t => loop(t, token));
    } catch (e) { failure(e); }
}

function presentHud({ controls, units, images }) {
    const report = JSON.stringify({controls, units});
    if (overlay.dataset.controls !== report) overlay.dataset.controls = report;
    for (const name of images) frontEnd.picture(name, hud).catch(error => console.warn("HUD image", name, error));
}

function drawHud(now) {
    const ui = frontEnd.ui;
    if (panelDirty || ui.match_dialog()) {
        const request = hud.query(ui, driver, paused, now);
        if (request) {
            panelDirty = false;
            worker.postMessage({ interface: request });
        }
    }
    if (ui.match_dialog()) return;
    dispatchHud(hud.frame(driver, now));
}

function dispatchHud(update) {
    if (!update) return;
    refresh();
    for (const event of JSON.parse(update)) {
        if (event === "menu") menu();
        if (event === "pause") pause(!paused);
        if (event === "quicksave" || event === "quickload" || event === "autoload") {
            if (lobby.playing) notify("Saving is available in single player.");
            else if (event === "quicksave") requestSave({slot:"local", name:"Quick save"});
            else loadShortcut(event === "quickload");
        }
        if (event === "messages" || event === "chat") menu(event);
    }
}

function refresh() {
    state = JSON.parse(driver.match_state());
    needsHud = false;
    canvas.dataset.state = JSON.stringify(state);
    if (lobby.playing) {
        const {pt, checksum, inputs, local, result} = state;
        canvas.dataset.match = JSON.stringify({pt, checksum, inputs, local, result});
    }
    panelDirty = true;
    canvas.classList.toggle("target", Boolean(state.intent));
    const notice = driver.notice();
    if (notice) notify(notice);
    const sound = driver.sound();
    if (sound) playSound(...JSON.parse(sound));
    if (state.result && !settled) {
        settled = true;
        menu("end");
    }
}

function graphics() {
    const [original, high, pending, failed, bytes] = driver.stats();
    canvas.dataset.textureBytes = String(bytes);
    canvas.dataset.graphics = [driver.backend(), original + " originals", high + " enhanced",
        pending && pending + " loading", failed && failed + " unavailable"].filter(Boolean).join(" · ");
}

function frontAction(event) {
    lobby.action(event);
    if (event.localLine && driver) {
        notify(event.localLine, event.player ?? scenario.selection?.name ?? "", true);
        if (!lobby.playing) for (const line of frontEnd.ui.local_line(driver, event.localLine)) notify(line);
    }
    if (event.notice) tell(event.notice);
    if (event.preferences) applyPreferences(event.preferences, true);
    if (event.name !== undefined) remember("name", event.name);
    if (event.summaryPage) remember("summary_page", event.summaryPage);
    if (event.answer !== undefined) {
        const action = confirmAction;
        confirmAction = null;
        action?.(event.answer);
    }
    switch (event.open) {
        case "save": case "load": case "restore": case "back": fileAction(event); break;
        case "messages": menu("messages"); break;
        case "resume": resume(); break;
        case "toggle": pause(!paused); resume(); break;
        case "resign": resume(); action("resign"); pause(false); break;
        case "restart":
            if (scenario.selection) begin(solo(scenario));
            else tell("Start a new game from Random Map Setup.");
            break;
        case "home": shutdown(); break;
        case "settings": frontEnd.ui.settings(JSON.stringify(prefs.state), !!document.fullscreenElement); break;
        case "defaults": ask("Restore the default game settings?", () => frontEnd.ui.settings_defaults()); break;
        case "exit":
            if (document.fullscreenElement) document.exitFullscreen().catch(() => {});
            tell("Close this tab to exit the game.");
            break;
        default: if (fileMode) fileAction(event); break;
    }
    if (event.start) begin(solo(event.start));
}

function showOverGame() {
    driver?.clear_keys();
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

async function summary(token) {
    driver?.clear_keys();
    try {
        await frontEnd.prepareSummary();
        if (run !== token || !driver) return;
        frontEnd.ui.summary(driver, Number(preference("summary_page",1)));
        showOverGame();
    } catch (e) {
        if (run === token) tell(state.result + "\nStatistics unavailable · " + (e.message || e), shutdown);
    }
}

function menu(which = "pause") {
    if (which === "end") {
        frontEnd.ui.close_match_dialog();
        return summary(run);
    }
    showOverGame();
    if (which === "messages") frontEnd.ui.history(hud);
    else if (which === "chat") frontEnd.ui.chat_input(driver, lobby.playing);
    else frontEnd.ui.pause(paused, lobby.playing);
}

function resume() {
    fileMode = null;
    frontEnd.hide();
    $("lobby").hidden = true;
    canvas.focus({preventScroll:true});
    lastTime = performance.now();
    debt = 0;
}

function action(key) {
    driver.action(key, 0, false, false);
    refresh();
}

$("abort").onclick = () => shutdown();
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
    if ((e.key === "F11" && (!state || frontEnd?.running)) || (e.altKey && e.key === "Enter")) {
        e.preventDefault();
        e.stopImmediatePropagation();
        fullscreen();
    } else if (e.key === "Escape" && document.fullscreenElement) {
        e.preventDefault();
        e.stopImmediatePropagation();
        fullscreen();
    }
}, true);
function modifiers(e) {
    return Number(e.shiftKey) + 2 * (e.ctrlKey || e.metaKey) + 4 * e.altKey;
}

function pointer(e, el) {
    const r = el.getBoundingClientRect();
    return [e.clientX - r.left, e.clientY - r.top];
}
canvas.oncontextmenu = e => e.preventDefault();
const touches = new Map();
let single, click;

function down(e, x, y, button) {
    pressed = button;
    if (hud.hit(x, y)) {
        hud.pointer(x, y, pressed, true, modifiers(e));
        onHud = true;
        return;
    }
    if (hud.close_panel()) panelDirty = true;
    if (pressed === 1) {
        dragFrom = [x, y];
        e.preventDefault();
    } else {
        driver.press(x, y, pressed === 2, e.shiftKey, e.ctrlKey);
        needsHud = true;
    }
}

function cancelPointer() {
    if (onHud) hud.pointer(-1, -1, pressed, false, 0);
    else if (driver && pressed === 0 && !state?.intent) driver.action("cancel", 0, false, false);
    onHud = false;
    pressed = dragFrom = single = null;
}

canvas.onpointerdown = e => {
    if (!state || settled) return;
    canvas.focus({preventScroll: true});
    canvas.setPointerCapture(e.pointerId);
    const [x, y] = pointer(e, canvas);
    if (e.pointerType === "touch") {
        e.preventDefault();
        touches.set(e.pointerId, [x, y]);
        if (touches.size > 1) cancelPointer();
        else {
            single = {x, y, time:e.timeStamp};
            if (hud.hit(x,y)) hud.pointer(x, y, -1, false, 0);
            else driver.point(x,y);
        }
        return;
    }
    const button = prefs.state.right_handed || e.button === 1 ? e.button : 2 - e.button;
    down(e, x, y, button);
};

function fingers() {
    const [[x, y], [u, v]] = touches.values();
    return [(x + u) / 2, (y + v) / 2, Math.hypot(x - u, y - v)];
}

canvas.onpointermove = e => {
    if (!state || settled) return;
    const [x, y] = pointer(e, canvas);
    if (e.pointerType === "touch") {
        if (!touches.has(e.pointerId)) return;
        if (touches.size === 2) {
            const [oldX, oldY, before] = fingers();
            touches.set(e.pointerId, [x, y]);
            const [cx, cy, after] = fingers();
            driver.touch_move(cx, cy, oldX - cx, oldY - cy, before > 5 && after > 5 ? after / before : 1);
            panelDirty = true;
            return;
        }
        // The last finger of a pinch cannot select a unit or issue an order.
        if (!single) return;
        touches.set(e.pointerId, [x, y]);
        if (pressed == null) {
            if (Math.hypot(x - single.x, y - single.y) < 7) return;
            if (!state.intent || hud.hit(single.x, single.y)) down(e, single.x, single.y, 0);
        }
    }
    if (onHud || pressed == null && hud.hit(x,y)) {
        hud.pointer(x, y, -1, false, 0);
        return;
    }
    hud.pointer(-1, -1, -1, false, 0);
    if (dragFrom) {
        driver.grab(dragFrom[0] - x, dragFrom[1] - y);
        dragFrom = [x, y];
    }
    driver.point(x, y);
    needsHud = true;
};
canvas.onpointerup = e => {
    if (!state) return;
    const [x, y] = pointer(e, canvas);
    if (e.pointerType === "touch") {
        touches.delete(e.pointerId);
        if (!single) return;
        // Defer the press until we can distinguish a tap, a drag, a long
        // press (secondary button) or the start of a two-finger gesture.
        if (pressed == null) {
            const hold = e.timeStamp - single.time >= 420 && Math.hypot(x-single.x, y-single.y) < 7;
            down(e, x, y, hold ? 2 : 0);
        }
        single = null;
    }
    if (onHud) {
        hud.pointer(x, y, pressed, false, modifiers(e));
        onHud = false;
    } else if (pressed === 0) {
        const twice = click && e.timeStamp - click.time < 360 && Math.hypot(click.x - x, click.y - y) < 8;
        driver.release(x, y, e.shiftKey, e.ctrlKey, Boolean(twice));
        click = { x, y, time: e.timeStamp };
        refresh();
    }
    pressed = dragFrom = null;
};
canvas.onpointercancel = e => {
    touches.delete(e.pointerId);
    cancelPointer();
};
canvas.onpointerleave = () => {
    if (driver && !dragFrom) {
        hud.pointer(-1, -1, -1, false, 0);
        driver.point(-10000, -10000);
        needsHud = true;
    }
};
canvas.addEventListener("wheel", e => {
    if (!state) return;
    e.preventDefault();
    driver.wheel(...pointer(e, canvas), -Math.sign(e.deltaY), e.shiftKey);
}, { passive: false });

// Suppress browser repeat only for keys claimed on the original press.
const capturedKeys = new Set();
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
    if (e.key === "Shift" || e.key === "Control" || e.key === "Alt") hud.modifiers(modifiers(e));
    if (e.repeat) {
        if (capturedKeys.has(e.code)) e.preventDefault();
        return;
    }
    const update = hud.key(driver, e.code, modifiers(e), false, lobby.playing);
    if (!update) return;
    capturedKeys.add(e.code);
    dispatchHud(update);
    e.preventDefault();
});
window.addEventListener("keyup", e => {
    capturedKeys.delete(e.code);
    if (state && !settled && !frontEnd.running) {
        const update = hud.key(driver, e.code, modifiers(e), true, lobby.playing);
        if (update) {
            dispatchHud(update);
            e.preventDefault();
        }
    }
    if (state && !frontEnd.running && ["Shift","Control","Alt"].includes(e.key)) hud.modifiers(modifiers(e));
});
window.addEventListener("blur", () => {
    capturedKeys.clear();
    driver?.clear_keys();
    touches.clear();
    cancelPointer();
});
window.addEventListener("resize", resize);
document.addEventListener("visibilitychange", () => {
    syncAudio();
    lastTime = performance.now();
    debt = 0;
    capturedKeys.clear();
    driver?.clear_keys();
});
boot().catch(failure);
