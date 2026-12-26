// This worker owns one Rust/Lua session. It is discarded on restart or error.
// Only the implementation of async fetch and the Emscripten filesystem live here.
"use strict";
importScripts("ee_web_sim.js");

let fs, pending = false, started = false;
function fail(error) {
    postMessage({ error: String(error) });
    close();
}
self.addEventListener("unhandledrejection", event => fail(event.reason));

async function download(base, name) {
    if (!/^[a-f0-9]{64}\.(pack|ees)$/.test(name)) throw Error("Invalid match file name");
    const response = await fetch(new URL(name, base), { credentials: "omit" });
    if (!response.ok) throw Error("Match file returned " + response.status);
    const blob = await response.arrayBuffer();
    const sha = new Uint8Array(await crypto.subtle.digest("SHA-256", blob));
    const digest = Array.from(sha, b => b.toString(16).padStart(2, "0")).join("");
    if (digest !== name.slice(0, 64)) throw Error("Damaged match file " + name);
    return blob;
}

async function load({ scenario, resume }) {
    const response = await fetch("match.json", { cache: "no-cache" });
    if (!response.ok) throw Error("Missing game catalog");
    const { assets, maps, parts } = await response.json();
    const base = new URL(assets, location.href);
    const start = maps.find(m => m.key === scenario);
    if (!start) throw Error("Unknown map");
    const total = parts.reduce((n, p) => n + p.bytes, 0);
    let loaded = 0;
    const unpacked = [];
    const queue = parts.slice();
    async function stream() {
        while (queue.length) {
            const part = queue.shift();
            const blob = await download(base, part.name);
            const stream = new Blob([blob]).stream().pipeThrough(new DecompressionStream("gzip"));
            const raw = await new Response(stream).arrayBuffer();
            let offset = 0;
            for (const [name, size] of part.files) {
                if (!/^\/Data\/[^:]+$/.test(name) || name.includes("..")) throw Error("Bad catalog path");
                unpacked.push([name, new Uint8Array(raw, offset, size)]);
                offset += size;
            }
            if (offset !== raw.byteLength) throw Error("Wrong catalog length");
            postMessage({ loaded: loaded += blob.byteLength, total });
        }
    }
    const [save] = await Promise.all([download(base, start.name), stream(), stream(), stream(), stream()]);
    postMessage({ initializing: true });
    const diagnostics = [];
    let ready = false;
    await createSimulation({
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
            fs.writeFile("/game.ees", new Uint8Array(save));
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
                pending = false;
                const message = { reply }, transfers = [];
                for (const name of ["models", "checkpoint"]) {
                    const file = "/" + name + ".bin";
                    if (fs.analyzePath(file).exists) {
                        message[name] = fs.readFile(file);
                        fs.unlink(file);
                        transfers.push(message[name].buffer);
                    }
                }
                postMessage(message, transfers);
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
            if (pending || !fs || typeof data !== "string") throw Error("Invalid request sequence");
            pending = true;
            fs.writeFile("/request.json", data);
        }
    } catch (error) {
        fail(error);
    }
};
