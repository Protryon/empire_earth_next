// Browser persistence for opaque Rust checkpoints. Keep the original object
// store and "local" key so existing quick saves remain readable.
const upper = 96 * 1024 * 1024;
const maxHeader = 128 * 1024;
const sig = new TextEncoder().encode("EEWEB01\n");
const meta = slot => "info:" + slot;

function transaction(mode, run) {
    return new Promise((resolve, reject) => {
        const open = indexedDB.open("ee-native", 1);
        open.onerror = () => reject(open.error);
        open.onupgradeneeded = () => open.result.createObjectStore("matches");
        open.onsuccess = () => {
            const db = open.result;
            let tx;
            try {
                tx = db.transaction("matches", mode);
                tx.onabort = () => reject(tx.error || Error("Storage request aborted"));
                const done = run(tx.objectStore("matches"));
                tx.oncomplete = () => resolve(done?.());
            } catch (error) {
                tx?.abort();
                reject(error);
            } finally {
                db.close();
            }
        };
    });
}

export const read = slot => transaction("readonly", store => {
    const request = store.get(slot);
    return () => request.result;
});

export function list() {
    return transaction("readonly", store => {
        const info = store.getAll(IDBKeyRange.bound("info:", "info:\uffff"));
        // The earlier client wrote a single record without a summary.
        const legacy = store.get("local");
        return () => {
            const records = info.result;
            if (legacy.result && !records.some(save => save.slot === "local")) {
                const {key, start, ms, checksum, version} = legacy.result;
                records.push({key, start, ms, checksum, version, slot: "local", name: "Quick save", date: 0});
            }
            return records.sort((a, b) => b.date - a.date);
        };
    });
}

export async function write(info, view, checkpoint) {
    if (checkpoint.length > upper) throw Error("Save is too large");
    const stream = new Blob([checkpoint]).stream().pipeThrough(new CompressionStream("gzip"));
    const bytes = new Uint8Array(await new Response(stream).arrayBuffer());
    // Write both records in a single transaction. A failed replacement leaves
    // the previous save and its description intact.
    await transaction("readwrite", store => {
        store.put({...info, view, bytes}, info.slot);
        store.put(info, meta(info.slot));
    });
}

export function remove(slot) {
    return transaction("readwrite", store => {
        store.delete(slot);
        store.delete(meta(slot));
    });
}

export async function unpack(record) {
    if (!(record?.bytes instanceof Uint8Array) || record.bytes.length > upper) throw Error("Invalid save data");
    const stream = new Blob([record.bytes]).stream().pipeThrough(new DecompressionStream("gzip"));
    const reader = stream.getReader(), parts = [];
    let size = 0;
    for (;;) {
        const {value, done} = await reader.read();
        if (done) break;
        size += value.length;
        if (size > upper) {
            await reader.cancel();
            throw Error("Save is too large");
        }
        parts.push(value);
    }
    const result = new Uint8Array(size);
    let offset = 0;
    for (const part of parts) {
        result.set(part, offset);
        offset += part.length;
    }
    const format = new TextDecoder().decode(result.subarray(-5));
    if (size < 9 || !["EEWB2", "EEWB3", "EEWB4"].includes(format)) {
        throw Error("Unsupported simulation save");
    }
    return result;
}

export function download(record) {
    const {bytes, ...header} = record;
    const encoded = new TextEncoder().encode(JSON.stringify(header));
    const length = new Uint8Array(4);
    new DataView(length.buffer).setUint32(0, encoded.length, true);
    const file = new Blob([sig, length, encoded, bytes], {type: "application/octet-stream"});
    const link = document.createElement("a");
    link.href = URL.createObjectURL(file);
    link.download = (record.name || "Quick save").replace(/[^\p{L}\p{N} -]+/gu, "_") + ".eeweb";
    link.click();
    setTimeout(() => URL.revokeObjectURL(link.href), 30000);
}

export async function fromFile(file) {
    if (file.size > upper + maxHeader + 12) throw Error("Save is too large");
    const data = new Uint8Array(await file.arrayBuffer());
    if (data.length < 12 || !sig.every((byte, i) => data[i] === byte)) throw Error("Choose an .eeweb saved game");
    const size = new DataView(data.buffer).getUint32(8, true);
    if (size > maxHeader || size + 12 >= data.length) throw Error("Incomplete save");
    const info = JSON.parse(new TextDecoder().decode(data.subarray(12, 12 + size)));
    if (!info || typeof info.version !== "string" || typeof info.start !== "string" ||
        !Number.isInteger(info.checksum) || !Number.isInteger(info.ms) ||
        (info.view != null && typeof info.view !== "string")) throw Error("Invalid save header");
    return {version: info.version, start: info.start, ms: info.ms, checksum: info.checksum,
        view: info.view, bytes: data.subarray(12 + size)};
}
