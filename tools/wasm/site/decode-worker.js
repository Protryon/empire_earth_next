// A separate memory and event loop, using the page's compiled module.
import { initSync, decode_texture } from "./client.js";

onmessage = ({ data }) => {
    if (data.module) {
        initSync({ module: data.module });
        return;
    }
    const { id, buffer, metadata } = data;
    try {
        const rgba = decode_texture(new Uint8Array(buffer), ...metadata);
        postMessage({ id, rgba }, [rgba.buffer]);
    } catch (error) {
        postMessage({ id, error: String(error) });
    }
};
