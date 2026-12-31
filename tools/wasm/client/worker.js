// This worker owns one Rust/Lua session. It is discarded on restart or error.
// Only the implementation of async fetch and the Emscripten filesystem live here.
"use strict";
importScripts("ee_web_sim.js");

let fs, pending, queued, started = false;
// A local form read can overlap a game request. Keep the filesystem single
// writer and return each reply to its caller in the original request order.
function send(kind, body) {
    if (!fs || typeof body !== "string" || queued || pending === kind) throw Error("Invalid request sequence");
    if (pending) {
        queued = { kind, body };
        return;
    }
    pending = kind;
    fs.writeFile("/request.json", body);
}

function fail(error) {
    postMessage({ error: String(error) });
    close();
}
self.addEventListener("unhandledrejection", event => fail(event.reason));

async function load({ start, resume, revision, seat, translation }) {
    const {catalog, compile, unpack} = await import("./network.js");
    const config = await catalog("match.json");
    if (revision !== undefined && config.revision !== revision) {
        throw Error("The game was updated. Refresh the page before starting this match.");
    }
    const { assets, parts } = config;
    if (seat !== undefined && (resume || !Number.isInteger(seat) || !Array.isArray(start?.guests)
        || start.guests.length < 1 || start.guests.length > 15 || seat < 0 || seat > start.guests.length)) {
        throw Error("Invalid multiplayer seat");
    }
    const base = new URL(assets, location.href);
    const total = parts.reduce((n, p) => n + p.bytes, 0);
    let loaded = 0;
    const unpacked = [];
    const queue = parts.slice();
    async function stream() {
        while (queue.length) {
            const part = queue.shift();
            const raw = await (await unpack(base, part)).arrayBuffer();
            let offset = 0;
            for (const [name, size] of part.files) {
                if (!/^\/Data\/[^:]+$/.test(name) || name.includes("..")) throw Error("Bad catalog path");
                unpacked.push([name, new Uint8Array(raw, offset, size)]);
                offset += size;
            }
            if (offset !== raw.byteLength) throw Error("Wrong catalog length");
            postMessage({ loaded: loaded += part.bytes, total });
        }
    }
    // Only the engine and the game's source data cross the network.
    const [wasm] = await Promise.all([
        compile("ee_web_sim.pack"), stream(), stream(), stream(), stream(),
    ]);
    postMessage({ initializing: true });
    const diagnostics = [];
    let ready = false;
    await createSimulation({
        instantiateWasm(imports, receive) {
            const instance = new WebAssembly.Instance(wasm, imports);
            receive(instance, wasm);
            return instance.exports;
        },
        preRun: [module => {
            fs = module.FS;
            const dirs = new Set();
            for (const [name, bytes] of unpacked) {
                const dir = name.substring(0, name.lastIndexOf("/"));
                if (!dirs.has(dir)) {
                    fs.mkdirTree(dir);
                    dirs.add(dir);
                }
                fs.writeFile(name, bytes);
            }
            unpacked.length = 0;
            const language = translation?.tag;
            if (translation) {
                if (!/^[a-z0-9-]{1,63}$/i.test(language) || !Object.hasOwn(config.languages.translations, language)) {
                    throw Error("Invalid language");
                }
                const folder = "/Data/lang/" + language;
                fs.mkdirTree(folder);
                fs.writeFile(folder + "/language.yaml", config.languages.metadata[language]);
                fs.writeFile(folder + "/strings.csv", translation.strings);
                if (translation.lobby) fs.writeFile(folder + "/lobby.csv", translation.lobby);
            }
            fs.writeFile("/game.json", JSON.stringify({start, seat, language}));
            if (resume) {
                fs.writeFile("/resume.bin", resume);
                resume = null;
            }
        }],
        printErr: line => {
            diagnostics.push(line);
            if (diagnostics.length > 8) diagnostics.shift();
        },
        print: line => {
            if (line === "READY") {
                ready = true;
                postMessage({ ready: true });
            } else if (line === "REPLY" && pending) {
                const reply = fs.readFile("/reply.json", { encoding: "utf8" });
                fs.unlink("/reply.json");
                const message = { [pending]: reply }, transfers = [];
                pending = null;
                for (const name of ["models", "checkpoint"]) {
                    const file = "/" + name + ".bin";
                    if (fs.analyzePath(file).exists) {
                        message[name] = fs.readFile(file);
                        fs.unlink(file);
                        transfers.push(message[name].buffer);
                    }
                }
                postMessage(message, transfers);
                if (queued) {
                    const { kind, body } = queued;
                    queued = null;
                    send(kind, body);
                }
            }
        },
        onAbort: reason => fail([reason, ...diagnostics].join("\n")),
    });
    if (!ready) throw Error(diagnostics.join("\n") || "Simulation could not start");
}

self.onmessage = async ({ data }) => {
    try {
        if (!started) {
            started = true;
            await load(data);
        } else {
            if (typeof data === "string") send("reply", data);
            else send("interface", data?.interface);
        }
    } catch (error) {
        fail(error);
    }
};
