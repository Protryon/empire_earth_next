// Runs inside a Playwright page. Each test owns the worker and sends one request at a time.
window.connectSimulation = function () {
    const worker = new Worker("worker.js");
    const send = request => new Promise((resolve, reject) => {
        const timer = setTimeout(() => reject(Error("Worker response timeout")), 90000);
        worker.onerror = event => reject(Error(event.message));
        worker.onmessage = ({data}) => {
            if (data.ready || data.reply || data.error) {
                clearTimeout(timer);
                if (data.error) reject(Error(data.error));
                else resolve(data);
            }
        };
        worker.postMessage(request);
    });
    const step = async request => {
        const { reply, checkpoint } = await send(JSON.stringify(request));
        const { frame, terrain, interface: ui, error } = JSON.parse(reply);
        if (error) throw Error(error);
        return { frame, terrain, checkpoint, interface: ui };
    };
    return { send, step, stop: () => worker.terminate() };
};

// Remove recovery commands in this test copy. A restore can now pass only
// if the full world, its counters and pending host events survived intact.
window.checkpointOnly = function (bytes) {
    const size = new DataView(bytes.buffer,bytes.byteOffset,bytes.length).getUint32(bytes.length-9,true);
    const offset = bytes.length-size-9;
    if (offset <= 0) throw Error("Expected a full world checkpoint");
    const header = JSON.parse(new TextDecoder().decode(bytes.subarray(offset,-9)));
    header[3] = [];
    header[4] = 0;
    const payload = new TextEncoder().encode(JSON.stringify(header));
    const save = new Uint8Array(offset+payload.length+9);
    save.set(bytes.subarray(0,offset));
    save.set(payload,offset);
    new DataView(save.buffer).setUint32(offset+payload.length,payload.length,true);
    save.set(bytes.subarray(-5),offset+payload.length+4);
    return {save,pending:header[5]};
};

// Scripted build and movement orders need known terrain and resources.
// These are regular Iced selections used only in this Playwright fixture.
window.fixture = async function ({age = 0, difficulty = 1, map = 0, seed = 2, duel = false, classic = false} = {}) {
    const {setup} = await (await fetch("match.json")).json();
    const view = setup.snapshot;
    const players = view.slots.map(p => ({
        line:p.type_selected, team:p.team, engine:p.engine, citizens:1+p.citizens,
    }));
    if (!duel && !classic) players[1].engine = setup.engines.indexOf("ageofai");
    const choices = [0, map, 3, age, 14-age, 23, 0, 1, difficulty, 3];
    const selection = {players, name:"Scout", color:0, choices, checks:[false, true, false, false, false]};
    return {selection, seed, ...(duel ? {guests:[{name:"Guest", color:1}]} : {})};
};
