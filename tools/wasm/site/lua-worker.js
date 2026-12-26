// Keep emscripten's C runtime and the game VM off the page's event loop.
importScripts("wasm_probe.js");

(async () => {
    const lines = [];
    try {
        await createLuaProbe({ print: line => lines.push(line) });
        postMessage({ output: lines.join("\n") });
    } catch (e) {
        postMessage({ error: String(e) });
    } finally {
        close();
    }
})();
