// GET /v1/events is an authenticated SSE stream. The sequence and bounded
// replay window live for the life of the object, like the lobby server's hub.
// A reconnect can receive missed launches but only for its own account.
const encoder = new TextEncoder();
const comment = encoder.encode(": lobby\n\n");

export class Events {
    #streams = new Set();
    #history = [];
    #bytes = 0;
    #sequence = Date.now();

    constructor(db) {
        this.db = db;
    }

    active(person) {
        for (const stream of this.#streams) if (stream.person === person) return true;
        return false;
    }

    #send(stream, data) {
        if (!this.#streams.has(stream)) return;
        try {
            if (stream.controller.desiredSize > 0) {
                stream.controller.enqueue(data.slice());
                return;
            }
        } catch { /* client disconnected */ }
        this.#close(stream);
    }

    #close(stream) {
        if (!this.#streams.delete(stream)) return;
        clearInterval(stream.timer);
        try { stream.controller.close(); } catch { /* already closed */ }
        if (!this.active(stream.person)) {
            this.db.exec("UPDATE people SET seen=? WHERE id=?", Date.now(), stream.person);
        }
    }

    end(person) {
        this.emit([person], {type:"session_ended"});
        for (const stream of this.#streams) if (stream.person === person) this.#close(stream);
    }

    #visible(item, person) {
        if (item.to && !item.to.includes(person)) return false;
        return !item.from || !this.db.one(
            "SELECT 1 FROM relations WHERE kind='ignored' AND owner=? AND target=?", person, item.from);
    }

    emit(to, event) {
        const seq = ++this.#sequence;
        const bytes = encoder.encode("id: " + seq + "\nevent: " + event.type + "\ndata: " + JSON.stringify(event) + "\n\n");
        const item = {to, seq, bytes, from:event.line?.from?.id};
        if (event.type !== "session_ended") {
            this.#history.push(item);
            this.#bytes += bytes.byteLength;
            while (this.#history.length > 4096 || this.#bytes > 4 * 1024 * 1024) {
                this.#bytes -= this.#history.shift().bytes.byteLength;
            }
        }
        for (const stream of this.#streams) {
            if (this.#visible(item, stream.person)) this.#send(stream, bytes);
        }
    }

    listen(person, last) {
        const stream = {person};
        const body = new ReadableStream({
            start:controller => {
                stream.controller = controller;
                stream.timer = setInterval(() => this.#send(stream, comment), 15_000);
                this.#streams.add(stream);
                this.#send(stream, comment);
                if (last && /^\d+$/.test(last)) {
                    const first = this.#history[0]?.seq ?? this.#sequence + 1;
                    if (Number(last) < first - 1 || Number(last) > this.#sequence) {
                        this.#send(stream, encoder.encode("event: reset\ndata: {}\n\n"));
                    } else {
                        for (const item of this.#history) {
                            if (item.seq > Number(last) && this.#visible(item, person)) this.#send(stream, item.bytes);
                        }
                    }
                }
            },
            cancel:() => this.#close(stream),
        }, {highWaterMark:1024 * 1024, size:chunk => chunk.byteLength});
        return new Response(body, {headers:{
            "Content-Type":"text/event-stream; charset=utf-8",
            "Cache-Control":"no-cache, no-transform, no-store", "Content-Encoding":"identity",
        }});
    }
}
