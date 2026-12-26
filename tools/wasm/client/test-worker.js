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
        const { frame, error } = JSON.parse(reply);
        if (error) throw Error(error);
        return { frame, checkpoint };
    };
    return { send, step, stop: () => worker.terminate() };
};
