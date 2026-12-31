// fetch and WebSocket adapters for the desktop lobby. The Rust screens,
// service and match own all account, room, turn and game decisions.
import {RelayDuel} from "./client.js";
import {download} from "./network.js";

const storageKey = "ee.lobby.refresh";
function saved() {
    try { return localStorage.getItem(storageKey); } catch { return null; }
}

function credentials() {
    let access, refresh, remember, rotating;
    function update(session, persist) {
        access = session?.accessToken;
        refresh = session?.refreshToken;
        remember = !!persist;
        try {
            if (remember && refresh) localStorage.setItem(storageKey, refresh);
            else localStorage.removeItem(storageKey);
        } catch { /* Session only when storage is disabled. */ }
    }

    const request = ({method, path, body}, signal, headers = {}) => {
        if (access) headers.Authorization = "Bearer " + access;
        if (body != null) headers["Content-Type"] = method === "PATCH" ?
            "application/merge-patch+json" : "application/json";
        return fetch("/v1/" + path, {method, headers, cache:"no-store", redirect:"error",
            signal:signal || AbortSignal.timeout(20000), body:body == null ? undefined : JSON.stringify(body)});
    };

    async function rotate() {
        const previous = refresh;
        const response = await request({method:"POST", path:"session",
            body:{grant:"refresh", refreshToken:refresh, clientVersion:"0.1.0"}});
        if (previous !== refresh) return;
        if (response.ok) update(await response.json(), remember);
        else if (response.status === 401) update(null);
        else throw Error("Could not renew the lobby session.");
    }

    async function send(call, signal, headers) {
        const used = access;
        const response = await request(call, signal, headers);
        if (response.status !== 401 || !refresh || call.method === "POST" && call.path === "session") return response;
        if (used === access) await (rotating ??= rotate().finally(() => {rotating = null;}));
        return access ? request(call, signal, headers) : response;
    }

    return {send, update, get active() {return !!access;}};
}

// Authenticated SSE, including replay on transient disconnections. Browsers
// don't let EventSource set the Authorization header.
function listen(auth, onEvent) {
    let stopped = false, stream, retry, last, backoff = 500;
    async function connect() {
        const controller = stream = new AbortController();
        let idle;
        function watchdog() {
            clearTimeout(idle);
            idle = setTimeout(() => controller.abort(), 45000);
        }
        try {
            watchdog();
            const headers = {Accept:"text/event-stream"};
            if (last) headers["Last-Event-ID"] = last;
            const response = await auth.send({method:"GET", path:"events"}, controller.signal, headers);
            if (stopped) return;
            if (response.status === 401) return onEvent({type:"session_ended"});
            if (!response.ok || !response.body) return;
            if (!last && retry) onEvent({type:"reset"});
            backoff = 500;
            const reader = response.body.pipeThrough(new TextDecoderStream()).getReader();
            let tail = "";
            while (!stopped) {
                const {done, value} = await reader.read();
                if (done || stopped) break;
                watchdog();
                tail += value;
                const blocks = tail.split(/\r?\n\r?\n/);
                tail = blocks.pop();
                if (tail.length > 1024 * 1024) break;
                for (const block of blocks) {
                    if (stopped) return;
                    const field = name => block.split(/\r?\n/).find(line =>
                        line.startsWith(name + ":"))?.slice(name.length + 1).trimStart();
                    const data = field("data");
                    if (!data) continue;
                    const reset = field("event") === "reset";
                    last = reset ? null : field("id") ?? last;
                    onEvent(reset ? {type:"reset"} : JSON.parse(data));
                }
            }
        } catch { /* Cancelled, or reconnect with the last event ID. */ }
        finally {
            clearTimeout(idle);
            controller.abort();
            if (!stopped && auth.active) {
                retry = setTimeout(connect, backoff);
                backoff = Math.min(backoff * 2, 15000);
            }
        }
    }
    connect();
    return () => {
        stopped = true;
        clearTimeout(retry);
        stream.abort();
    };
}

export function multiplayer(ui, config, art, hooks) {
    const auth = credentials();
    let loaded = false, entered = false, stop, game;
    function close() {
        entered = false;
        stop?.();
        stop = null;
        if (game) {
            const current = game;
            game = null;
            current.close();
            step("leave");
        }
    }

    function fail(error) {
        const message = error?.message || String(error);
        if (game) {
            close();
            hooks.disconnected(message);
        } else hooks.notice(message);
    }

    function events() {
        if (entered && auth.active && !stop) stop = listen(auth, event => {
            if (event.type === "reset") return step("reset");
            if (event.type === "session_ended") {
                stop?.();
                stop = null;
                auth.update(null);
            }
            step("event", 0, event);
            if (game && !game.finished && ["removed_from_game","session_ended"].includes(event.type)) {
                fail("The game was closed.");
            }
        });
    }

    async function execute(call) {
        const resume = call.body?.grant === "refresh";
        const login = call.method === "POST" && ["accounts","session","guests"].includes(call.path);
        const logout = call.method === "DELETE" && call.path === "session";
        if (resume) call.body.refreshToken = saved();
        if (logout) {
            stop?.();
            stop = null;
        }
        let status = 0, data = null;
        try {
            const response = await auth.send(call);
            status = response.status;
            if (status !== 204) data = await response.json();
            if (login && response.ok) {
                auth.update(data, resume || call.remember);
                events();
            }
        } catch { /* Rust displays the same network errors as desktop. */ }
        if (logout || status === 401 || (resume && status >= 400 && status < 429)) auth.update(null);
        step("response", status, data);
    }

    function step(kind = "", status = 0, payload = null) {
        try {
            const {call, start, chat} = JSON.parse(ui.lobby_step(kind, status, JSON.stringify(payload)));
            if (call) execute(call);
            if (game) for (const line of chat) hooks.chat(...line);
            if (entered && start && !game) game = connect(start, hooks, fail);
        } catch (e) { fail(e); }
    }

    async function browse() {
        entered = true;
        if (!loaded) {
            const bytes = await download(new URL(config.assets, location.href), art);
            if (!entered || loaded) return;
            ui.lobby_assets(JSON.stringify({parts:config.parts, setup:config.setup}),
                JSON.stringify(art.files), new Uint8Array(bytes));
            loaded = true;
        }
        step("open", saved() ? 1 : 0);
        events();
    }

    return {
        close,
        get playing() {return !!game;},
        get seat() {return game?.seat;},
        get paused() {return !!game?.paused;},
        frame(frame) {game?.frame(frame);},
        pause(value) {game?.pause(value);},
        action(event) {
            if (event.open === "multiplayer") browse().catch(fail);
            else if (event.open === "exitLobby") close();
            else if (event.lobby) step();
        },
    };
}

// The relay forwards the exact same framed datagrams as it does between
// desktop players. Only shared Rust code interprets the match traffic.
function connect({launch, start, rules, opponent}, hooks, fail) {
    const endpoint = new URL("/v1/games/" + launch.gameId + "/relay", location.href);
    endpoint.protocol = location.protocol === "https:" ? "wss:" : "ws:";
    if (!Array.isArray(start?.guests) || start.guests.length < 1 || start.guests.length > 15
        || !Number.isInteger(launch.peer) || launch.peer < 0 || launch.peer > start.guests.length
        || !rules || !launch.ticket || new URL(launch.relay).href !== endpoint.href) {
        throw Error("Invalid game launch.");
    }
    endpoint.searchParams.set("ticket", launch.ticket);
    const socket = new WebSocket(endpoint);
    socket.binaryType = "arraybuffer";
    const peers = start.guests.length + 1;
    const computers = start.selection.players.slice(peers).some(p => p.line === 1);
    const driver = new RelayDuel(launch.peer, peers, rules, computers);
    let closed = false, finished = false, paused = false, turn, next = 0, timer;
    const timeout = setTimeout(() => fail("Timed out waiting for players to join."), 120000);
    const keep = setInterval(() => guard(() => {
        if (socket.readyState === WebSocket.OPEN) socket.send(driver.keep_alive());
    }), 15000);

    function guard(fn) {
        if (closed || finished) return;
        try { fn(); } catch (error) { fail(error); }
    }

    function handle(output) {
        const result = JSON.parse(output);
        for (let data; (data = driver.take_packet());) socket.send(data);
        if (result.start) {
            clearTimeout(timeout);
            hooks.start({start, title:opponent, difficulty:"Multiplayer"});
        }
        if (result.pause !== null) {
            paused = result.pause;
            hooks.pause(paused);
            schedule();
        }
        if (result.advance) hooks.advance(result.advance);
        if (result.finished) {
            finished = true;
            clearInterval(keep);
        }
    }

    function schedule() {
        clearTimeout(timer);
        if (!turn || (paused && !turn.result)) return;
        timer = setTimeout(() => guard(() => {
            const {pt, checksum, inputs, result} = turn;
            turn = null;
            const orders = result ? [] : hooks.orders();
            next = performance.now() + driver.interval();
            handle(driver.propose(JSON.stringify({pt, checksum, inputs, result, orders})));
        }), turn.result ? 0 : Math.max(0, next - performance.now()));
    }

    socket.onmessage = event => guard(() => handle(driver.receive(new Uint8Array(event.data))));
    socket.onclose = () => {
        if (!closed && !finished) fail("Connection to the game closed.");
    };
    return {
        seat:launch.peer,
        get finished() {return finished;},
        get paused() {return paused;},
        frame(state) {turn = state; schedule();},
        pause(value) {guard(() => handle(driver.pause(value)));},
        close() {
            closed = true;
            clearTimeout(timeout);
            clearTimeout(timer);
            clearInterval(keep);
            socket.close();
            driver.free();
        },
    };
}
