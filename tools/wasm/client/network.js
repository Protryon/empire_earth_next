// Short, bounded retries during the initial download. A 404 or a rejection
// from the origin won't be fixed by re-fetching the same URL.
class Permanent extends Error {}

export async function read(path, cache, parse, signal) {
    const url = new URL(path, location.href);
    for (let attempt = 0; ; attempt++) {
        if (signal?.aborted) throw signal.reason;
        const timer = new AbortController();
        const timeout = setTimeout(() => timer.abort(), 60000);
        const cancel = () => timer.abort();
        signal?.addEventListener("abort", cancel);
        try {
            const response = await fetch(url, {cache: attempt ? "reload" : cache,
                credentials: "omit", signal: timer.signal});
            if (!response.ok) {
                const detail = "HTTP " + response.status;
                if (response.status < 500 && ![408, 429].includes(response.status)) throw new Permanent(detail);
                throw Error(detail);
            }
            return await parse(response);
        } catch (e) {
            if (signal?.aborted) throw signal.reason;
            if (e instanceof Permanent || attempt === 2) {
                throw Error("Couldn't load " + url.pathname.split("/").pop() + " (" + e.message + ").");
            }
        } finally {
            clearTimeout(timeout);
            signal?.removeEventListener("abort", cancel);
        }
        await new Promise(resolve => setTimeout(resolve, 200 * 2 ** attempt));
    }
}

export const catalog = path => read(path, "no-cache", r => r.json());

export const compile = (path, signal) => read(path, "no-cache", async r => {
    if (path.endsWith(".pack")) {
        const body = r.body.pipeThrough(new DecompressionStream("gzip"));
        return WebAssembly.compileStreaming(new Response(body, {headers: {"Content-Type":"application/wasm"}}));
    }
    if (r.headers.get("Content-Type")?.toLowerCase() === "application/wasm") {
        return WebAssembly.compileStreaming(r);
    }
    return WebAssembly.compile(await r.arrayBuffer());
}, signal);

export async function unpack(base, asset) {
    const bytes = await download(base, asset);
    return new Response(new Blob([bytes]).stream().pipeThrough(new DecompressionStream("gzip")));
}

export function download(base, {name, bytes}) {
    if (!/^[a-f0-9]{64}\.pack$/.test(name)) throw Error("Invalid match file name");
    return read(new URL(name, base), "default", async response => {
        const blob = await response.arrayBuffer();
        if (bytes !== undefined && bytes !== blob.byteLength) throw Error("wrong file size");
        const sha = new Uint8Array(await crypto.subtle.digest("SHA-256", blob));
        const digest = Array.from(sha, b => b.toString(16).padStart(2, "0")).join("");
        if (digest !== name.slice(0, 64)) throw Error("checksum mismatch");
        return blob;
    });
}
