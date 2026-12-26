// Desktop and browser use the same lobby and binary relay.
import {v1} from "./v1.js";
import {json} from "./contract.js";
export {LobbyV1} from "./v1.js";
export {RelayV1} from "./relay.js";

// Keep the original Durable Object bindings for outstanding alarms and
// already-open sockets. No request can create another legacy session.
export {Duel} from "./duel.js";
export {Directory} from "./directory.js";

export default {
    async fetch(request, env) {
        const url = new URL(request.url);
        if (url.pathname.startsWith("/v1/")) return v1(request, env, url);
        if (url.pathname.startsWith("/api/")) {
            return json({error:"This lobby was retired. Refresh the game to use the desktop lobby."}, 410);
        }
        return env.ASSETS.fetch(request);
    },
};
