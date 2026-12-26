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

// The shared SkinnedCombo popup uses the control's row height. Settings
// uses a full-size layout, so the short lists below always open downwards.
async function choose(page, key, index, label) {
    const [, , x, y, w, h] = await widget(page, key);
    await page.mouse.click(x + w - h / 2, y + h / 2);
    await page.mouse.click(x + w / 2, y + (1.5 + index) * h);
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

module.exports = {widget, click, choose, start, saved, load, message, list};
