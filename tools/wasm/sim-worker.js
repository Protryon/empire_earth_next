// One new worker per saved checkpoint, with no expected results in the VM.
importScripts("standalone_physics.js");

onmessage = async ({ data, ports }) => {
    const output = [];
    const diagnostic = [];
    let physicsEnd;
    try {
        const english = await Promise.all(["language.yaml", "strings.csv"].map(async name => {
            const response = await fetch("/Data/lang/en/" + name);
            if (!response.ok) throw new Error("Missing English fixture data " + name);
            return [name, new Uint8Array(await response.arrayBuffer())];
        }));
        const module = await createSimProbe({
            arguments: data ? ["--resume-fixture"] : [],
            preRun: [m => {
                m.FS.mkdirTree("/Data/lang/en");
                for (const [name, bytes] of english) m.FS.writeFile("/Data/lang/en/" + name, bytes);
                if (data) m.FS.writeFile("/request.bin", new Uint8Array(data));
                // The combined test waits for startup before clicking the 4x control.
                ports[0]?.postMessage(performance.timeOrigin + performance.now());
            }],
            print: line => {
                if (line.startsWith("physics PASS")) physicsEnd = performance.timeOrigin + performance.now();
                output.push(line);
            },
            printErr: line => diagnostic.push(line),
        });
        const bytes = data ? module.FS.readFile("/actual.bin") : new Uint8Array();
        postMessage({ output, diagnostic, bytes, physicsEnd }, [bytes.buffer]);
    } catch (error) {
        postMessage({ output, diagnostic, error: String(error) });
    } finally {
        close();
    }
};
