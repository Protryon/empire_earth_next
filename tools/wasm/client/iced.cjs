// The same fixture report as desktop Iced. Send actual browser input at
// the widget's drawn position, through the canvas listeners.
async function widget(page, key, label) {
    const coords = await page.waitForFunction(([key, label]) => {
        const canvas = document.querySelector("#front");
        const data = canvas?.dataset.controls;
        if (!data || !canvas.clientWidth || !document.querySelector("#loading").hidden) return;
        const item = JSON.parse(data).widgets.find(([k, l]) =>
            (!key || k === key) && (label === undefined || l === label));
        if (item) return item;
    }, [key, label]);
    return coords.jsonValue();
}

async function click(page, key, label) {
    const [, , x, y, w, h] = await widget(page, key, label);
    await page.mouse.click(x + w / 2, y + h / 2);
}

// SkinnedCombo opens long lists above the box if they do not fit below.
async function choose(page, key, index, label, count = 0) {
    const [, , x, y, w, h] = await widget(page, key);
    await page.mouse.click(x + w - h / 2, y + h / 2);
    const below = y + h;
    const top = below + count*h <= page.viewportSize().height ? below : Math.max(0, y - count*h);
    await page.mouse.click(x + w / 2, top + (0.5 + index) * h);
    await widget(page, key, label);
}

async function start(page) {
    for (const key of ["single_player", "random_map", "start_game"]) await click(page, key);
}

async function saved(page) {
    await click(page, "single_player");
    await click(page, "load_game");
    await widget(page, "file_list");
}

async function load(page) {
    await saved(page);
    await click(page, "load");
}

async function message(page, text) {
    await page.waitForFunction(text => {
        const canvas = document.querySelector("#front");
        const data = canvas?.dataset.controls;
        return data && canvas.clientWidth && JSON.parse(data).message?.includes(text);
    }, text);
}

async function list(page, count) {
    await page.waitForFunction(count => {
        const canvas = document.querySelector("#front");
        const data = canvas?.dataset.controls;
        return data && canvas.clientWidth && JSON.parse(data).count === count;
    }, count);
    return widget(page, "file_list");
}

// Game input goes through the map canvas. Read the same bounds and names
// that Iced used to draw this selection, including its dynamic command slots.
async function state(page) {
    return page.locator("#world[data-state]").evaluate(el => JSON.parse(el.dataset.state));
}

async function match(page, path, pattern) {
    await page.waitForFunction(([path, pattern]) => {
        const data = document.querySelector("#world")?.dataset.state;
        if (!data) return false;
        const value = path.split(".").reduce((o, k) => o?.[k], JSON.parse(data));
        return value != null && new RegExp(pattern).test(String(value));
    }, [path, pattern]);
}

async function paused(page, on = true) {
    await page.waitForSelector(`#world[data-paused="${on}"]`);
}

async function control(page, action, value) {
    const found = await page.waitForFunction(([action, value]) => {
        const data = document.querySelector("#hud")?.dataset.controls;
        if (data) return JSON.parse(data).controls.find(b => b.action === action && (value == null || b.value === value));
    }, [action, value]);
    return found.jsonValue();
}

async function hud(page, action, value, button = "left") {
    const {bounds:[x,y,w,h]} = await control(page, action, value);
    await page.mouse.click(x + w / 2, y + h / 2, {button});
}

module.exports = {widget, click, choose, start, saved, load, message, list, state, match, paused, control, hud};
