// A disposable worker receives exactly the catalog, save and ordered inputs.
importScripts("native_match.js");

onmessage = async ({ data }) => {
    const output = [], diagnostic = [];
    try {
        const fetchOk = async path => {
            const response = await fetch(path);
            if (!response.ok) throw new Error(`${path} returned ${response.status}`);
            return response;
        };
        const [index, pack] = await Promise.all([
            fetchOk("/index.json").then(r => r.json()),
            fetchOk("/content.request").then(r => r.arrayBuffer()),
        ]);
        const args = ["/Data", "/game.ees", "/input.eeib"];
        if (data) args.push("--resume-portable");
        await createMatchProbe({
            arguments: args,
            preRun: [m => {
                let cursor = 0;
                const dirs = new Set([""]);
                for (const [name, size] of index) {
                    const dir = name.substring(0, name.lastIndexOf("/"));
                    if (!dirs.has(dir)) {
                        m.FS.mkdirTree(dir);
                        dirs.add(dir);
                    }
                    m.FS.writeFile(name, new Uint8Array(pack, cursor, size));
                    cursor += size;
                }
                if (cursor !== pack.byteLength) throw new Error("wrong input size");
            }],
            print: line => output.push(line),
            printErr: line => diagnostic.push(line),
        });
        postMessage({ output, diagnostic });
    } catch (e) {
        postMessage({ output, diagnostic, error: String(e) });
    } finally {
        close();
    }
};
