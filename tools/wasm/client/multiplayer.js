// Browser transport only. Iced owns the browser, room and chat. The local
// Rust worker owns all gameplay decisions, including order validation.
import {download} from "./network.js";

const url = new URL("/api/rooms", location.href);
async function api(input, revision) {
    const options = {cache:"no-store", signal:AbortSignal.timeout(15000)};
    if (input) Object.assign(options, {
        method:"POST", headers:{"Content-Type":"application/json"},
        body:JSON.stringify({...input, revision}),
    });
    const response = await fetch(url, options);
    if (response.status === 404) throw Error("The hosted lobby is unavailable on this server.");
    const body = await response.json();
    if (!response.ok) throw Error(body.error || "Lobby unavailable.");
    if (body.revision && body.revision !== revision) throw Error("The game was updated. Refresh this page.");
    return body;
}

export function multiplayer(ui, config, art, hooks) {
    let generation = 0, loaded = false, socket, seat, game, connecting = false;
    let timer, poll, timeout, opponent;
    const send = packet => {
        if (socket?.readyState !== WebSocket.OPEN) throw Error("The lobby disconnected.");
        socket.send(JSON.stringify(packet));
    };
    function close() {
        generation++;
        clearTimeout(timer);
        clearTimeout(poll);
        clearTimeout(timeout);
        socket?.close();
        socket = game = seat = null;
        connecting = false;
    }
    function fail(reason) {
        const active = !!game;
        close();
        if (active) return hooks.disconnected(reason);
        if (loaded) {
            ui.browse();
            refresh();
        }
        hooks.notice(reason);
    }
    function guard(func) {
        try { func(); } catch (err) { fail(err.message); }
    }
    async function refresh() {
        clearTimeout(poll);
        const run = generation;
        try {
            const {games} = await api(null, config.revision);
            if (run === generation && !connecting) ui.games(JSON.stringify(games));
        } catch (e) {
            if (run === generation) hooks.notice(e.message);
        } finally {
            if (run === generation && !connecting) poll = setTimeout(refresh, 10000);
        }
    }
    async function browse() {
        close();
        const run = generation;
        try {
            if (!loaded) {
                const bytes = await download(new URL(config.assets, location.href), art);
                if (run !== generation) return;
                ui.lobby_assets(JSON.stringify(config.duels), JSON.stringify(art.files), new Uint8Array(bytes));
                loaded = true;
            }
            ui.browse();
            refresh();
        } catch (e) {
            if (run === generation) hooks.notice(e.message);
        }
    }

    // Do not drive networking from requestAnimationFrame. Opening the menu
    // or hiding one tab must not hold up the other player.
    function schedule() {
        clearTimeout(timer);
        if (!game?.frame || (game.paused && !game.frame.result)) return;
        timer = setTimeout(() => guard(() => {
            const {pt, checksum, inputs, result} = game.frame;
            game.frame = null;
            const orders = result ? [] : hooks.orders();
            send({op:"turn", seq:game.seq, pt, checksum, inputs, result, orders});
            game.next = performance.now() + game.ticks * 25;
        }), game.frame.result ? 0 : Math.max(0, game.next - performance.now()));
    }

    function receive(msg) {
        switch (msg.op) {
            case "error": case "closed": return fail(msg.message);
            case "joined":
                clearTimeout(timeout);
                seat = msg.seat;
                connecting = false;
                return;
            case "room":
                opponent = msg.players[1 - seat]?.name;
                return ui.staging(JSON.stringify(msg), seat);
            case "chat":
                if (game) hooks.chat(msg.name, msg.text);
                else ui.room_chat(msg.name, msg.text);
                return;
            case "start": {
                const scenario = config.duels.find(d => d.key === msg.scenario);
                if (!scenario || game) throw Error("Invalid game start.");
                game = {seq:0, ticks:msg.ticks, next:0, pending:[null,null], paused:false};
                hooks.start({...scenario, opponent, difficulty:"Multiplayer"});
                return;
            }
            case "commands":
                if (msg.seq !== game.seq || game.pending[msg.seat]) throw Error("Unexpected player commands.");
                game.pending[msg.seat] = msg.orders;
                return;
            case "advance":
                if (msg.seq !== game.seq || !game.pending.every(Array.isArray)) throw Error("Incomplete game turn.");
                game.seq++;
                hooks.advance({ticks:game.ticks, draw:true, players:game.pending});
                game.pending = [null,null];
                return;
            case "pause":
                game.paused = msg.paused;
                hooks.pause(msg.paused);
                return schedule();
            case "finished":
                game.finished = true;
                return;
            default: throw Error("Unknown lobby message.");
        }
    }

    async function connect(host, join) {
        if (socket || connecting) return;
        const run = ++generation;
        clearTimeout(poll);
        connecting = true;
        try {
            const {id, ticket} = host ? await api(host, config.revision) : join;
            if (run !== generation) return;
            const endpoint = new URL(url);
            endpoint.pathname += "/" + id;
            endpoint.protocol = location.protocol === "https:" ? "wss:" : "ws:";
            const local = socket = new WebSocket(endpoint);
            timeout = setTimeout(() => fail("Connection timed out."), 20000);
            local.onopen = () => {
                if (local === socket) guard(() => send({op:"enter", ticket, revision:config.revision,
                    player:join?.player, password:join?.password}));
            };
            local.onmessage = e => {
                if (local === socket) guard(() => receive(JSON.parse(e.data)));
            };
            local.onclose = () => {
                if (local === socket && !game?.finished) fail("Connection to the game closed.");
            };
        } catch (e) {
            if (run === generation) fail(e.message);
        }
    }

    return {
        close,
        get playing() {return !!game;},
        get seat() {return game ? seat : undefined;},
        get paused() {return !!game?.paused;},
        frame(frame) {
            game.frame = frame;
            schedule();
        },
        pause(value) {
            if (game && !game.finished) guard(() => send({op:"pause", paused:value}));
        },
        action(event) {
            if (event.open === "multiplayer" || event.open === "leaveRoom") browse();
            else if (event.open === "exitLobby") close();
            else if (event.open === "refresh" && !socket) refresh();
            else if (event.host || event.join) connect(event.host, event.join);
            else if (event.relay) guard(() => send(event.relay));
        },
    };
}
