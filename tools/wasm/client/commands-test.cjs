// Selected orders past the opening economy. No injected resources, power, units or map reveal.
const iced = require("./iced.cjs");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const { chromium } = require("playwright-core");

async function play({start, test}) {
    const match = window.connectSimulation(), journal = [];
    let frame;
    async function run(total, ...orders) {
        do {
            const ticks = Math.min(total, 180);
            const request = {ticks, orders};
            ({frame} = await match.step(request));
            if (frame.notices.length || frame.result) throw Error(frame.notices.join(", ") || frame.result);
            const {pt, ms, inputs, checksum, result} = frame;
            journal.push({request, pt, ms, inputs, checksum, result});
            total -= ticks;
            orders = [];
        } while (total > 0);
    }
    // Only real orders enter the journal. Desktop replay skips every
    // pointer movement and must still reproduce the subsequent checksums.
    async function preview(targeting, tech, selected, tile, start = null) {
        const query = {targeting, selected, command:tech, size:[1280,800], cursor:{tile, start, tech}};
        const {reply, models} = await match.send(JSON.stringify({interface:query}));
        const {interface:ui, error} = JSON.parse(reply);
        if (error) throw Error(error);
        if (Boolean(models?.length) !== Boolean(ui.models?.length)) throw Error("Missing placement geometry");
        return ui.placement;
    }
    const owned = (...classes) => frame.actors.filter(a =>
        a.owner === frame.local && a.commandable && classes.includes(a.class));
    const ids = (...classes) => owned(...classes).map(a => a.id);
    const money = () => frame.players[0].resources;
    const train = (producer, tech) => ({kind: "research", units: ids(producer), tech});
    try {
        await match.send({start});
        await run(0);
        const workers = ids(32, 480);
        const build = (tech, at) => ({kind: "place", units: workers, tech, at});
        const results = {};
        if (test === "upgrades") {
            for (const unit of owned(32, 480, 41)) {
                const {bar, size} = unit.marks;
                if (!(bar[2] > unit.pos[2] && size > 0)) throw Error("Missing unit bar tag or selection size");
                const texture = unit.class === 41 ? "sha_capital_01t" : "sha_unitdefault_00t";
                if (unit.shadow?.texture !== texture || !(unit.shadow.size > 0)) throw Error("Wrong starting shadow");
            }
            const clear = await preview("place", 1069, workers, [45, 51]);
            const blocked = await preview("place", 1069, workers, [48, 54]);
            const outside = await preview("place", 1069, workers, [-1, 51]);
            const house = clear.pieces[0];
            if (outside || !house.allowed || !house.model.mesh || clear.edges.some(e => e.blocked)
                || blocked.pieces[0].allowed || !blocked.edges.some(e => e.blocked))
                throw Error("House footprint did not follow the selected site");
            await run(400, build(1071, [46, 52]));
            await run(1100, train(34, 1073));
            const attack = () => frame.upgrades[20].find(a => a.kind === 1);
            const order = {kind: "upgrade", units: ids(20), value: 1};
            const before = money();
            results.cost = attack().cost;
            await run(15, order);
            results.spent = before.map((n, i) => n - money()[i]);
            results.running = attack().running;
            await run(15, {...order, kind: "cancel-upgrade"});
            results.refunded = before.every((n, i) => n === money()[i]) && attack().pending === 0;
            await run(950, order);
            results.level = attack().level;
        } else if (test === "gates") {
            const wall = await preview("wall", 6052, workers, [44, 56], [44, 49]);
            if (wall.pieces.length !== 8 || wall.pieces.filter(p => p.allowed).length !== 6)
                throw Error("Wall preview must include the blocked ends");
            await run(1200, {kind: "wall", units: workers, tech: 6052, at: [44, 49], end: [44, 56]});
            const gate = frame.choices.find(c => c.gate && c.producer === 469);
            const plan = await preview("gate", gate.tech, ids(469), [44, 52]);
            const site = plan.gates.find(g => g.tile[0] === 44 && g.tile[1] === 52);
            const off = await preview("gate", gate.tech, ids(469), [50, 56]);
            if (site?.direction !== 2 || plan.pieces.length !== 3 || !plan.pieces.every(p => p.allowed)
                || off.pieces.length) throw Error("Gate did not snap to an eligible wall");
            await run(480, {kind: "gate", units: ids(469), tech: gate.tech, value: site.direction, at: [44.5, 52.5]});
            const units = ids(gate.product);
            results.parts = units.length;
            for (const kind of ["lock", "unlock"]) {
                await run(40, {kind, units});
                results[kind] = owned(gate.product).every(a => a.built && a.locked === (kind === "lock"));
            }
        } else if (test === "flight") {
            await run(800, build(10008, [51, 55]));
            await run(1700, train(66, 13010));
            const fighter = frame.shortcuts.aircraft[33][0];
            results.parked = owned(66)[0].cargo;
            const units = ids(66);
            const parked = frame.cargo.find(p => p.actor.id === fighter);
            results.atBase = parked.carrier === units[0] && parked.parked && parked.ready;
            // Resume this ordinary game on the real page after the headless checks.
            const {checkpoint} = await match.step({save: true});
            const config = await (await fetch("match.json")).json();
            const saves = await import("./saves.js");
            const info = {slot: "local", name: "At the airport", date: Date.now(),
                start: JSON.stringify({start, title:"Continental", opponent:"Age of AI", difficulty:"Easy"}), version: config.parts.map(p => p.name).join("."),
                ms: frame.ms, checksum: frame.checksum};
            const view = {selected: units, focus: owned(66)[0].pos.slice(0, 2), angle: 0, zoom: 70,
                groups: Array.from({length:10}, () => []), follow: null, health: false};
            await saves.write(info, JSON.stringify(view), checkpoint);
            // These timers and targets are issued through the real airport panel.
            await run(1,...[1,2,3].map(value=>({kind:"rally-timer",units,value})));
            await run(450, {kind: "airport", units, value: 9, at: [36, 50]});
            const plane = owned(210)[0];
            results.flying = plane.marks.air && plane.id === fighter && plane.pos[0] < 44 && !owned(66)[0].cargo;
            await run(420, {kind: "clear-airport", units});
        } else if (test === "transport") {
            await run(800, build(10008, [51, 55]));
            await run(1700, train(66, 13203));
            const ship = owned(3)[0];
            await run(700, {kind: "board", units: workers.slice(0, 2), target: ship.id, at: ship.pos.slice(0, 2)});
            const aboard = frame.cargo.filter(p => p.carrier === ship.id && p.ready && !p.parked);
            const rows = owned(3)[0].marks.cargo_health;
            if (rows.length !== aboard.length || rows.some((v, i) => {
                const [hp, max] = aboard[i].actor.hp;
                return Math.abs(v - hp / max) > 1e-6;
            })) throw Error("Transport health bars are out of cargo order");
            results.boarded = aboard.length;
            const unit = aboard[0].actor.id;
            await run(450, {kind: "release", units: [ship.id], value: unit});
            results.unloaded = ids(32, 480).includes(unit) && owned(3)[0].cargo === 1;
        } else if (test === "prophet") {
            await run(1500, build(1075, [46, 52]));
            await run(660, {kind: "move", units: workers, at: [46, 41]});
            const mine = frame.actors.find(a => a.resource === 3 && a.amount > 300);
            await run(1400, {kind: "context", units: workers, target: mine.id, at: mine.pos.slice(0, 2)});
            for (let i = 0; i < 10 && money()[3] < 200; i++) await run(900);
            await run(1800, train(39, 1077));
            const power = () => owned(216)[0].power;
            const quake = frame.choices.find(c => c.tech === 1018);
            results.cost = quake.spell.cost;
            await run(3600);
            const charged = power();
            const filled = owned(216)[0].marks.power;
            await run(420, {kind: "cast", units: ids(216), tech: quake.tech, at: [41, 48]});
            results.cast = charged >= results.cost && charged - power() >= 40
                && owned(216)[0].marks.power < filled;
        }
        return {results, journal};
    } finally {
        match.stop();
    }
}

async function main(url, out) {
    const browser = await chromium.launch({headless: true});
    try {
        const page = await browser.newPage();
        await page.goto(url);
        await page.addScriptTag({path: path.join(__dirname, "test-worker.js")});
        const cost = [60, 0, 0, 0, 60];
        for (const [test, age, expected] of [
            ["upgrades", 0, {cost, spent: cost, running: true, refunded: true, level: 1}],
            ["gates", 5, {parts: 5, lock: true, unlock: true}],
            ["flight", 12, {parked: 1, atBase: true, flying: true}],
            ["transport", 12, {boarded: 2, unloaded: true}],
            ["prophet", 5, {cost: 50, cast: true}],
        ]) {
            const start = await page.evaluate(age => fixture({age, difficulty:0}), age);
            const {results, journal} = await page.evaluate(play, {start, test});
            assert.deepEqual(results, expected);
            fs.writeFileSync(path.join(out, test + ".turns.json"), JSON.stringify({start, journal}));
            console.log("PASS", test, "age", age, "at PT", journal.at(-1).pt);
        }
        await page.goto(url + "?renderer=gl");
        await iced.load(page);
        await iced.control(page, "units");
        // At the airport F trains a new fighter. Leave that panel first.
        await page.keyboard.press("h");
        await iced.control(page, "tech", 1074);
        await page.keyboard.press("f");
        await iced.control(page, "explore");
        await iced.match(page, "selected.status", "At air base");
        // The desktop form lists the parked aircraft on its airport's icon bar.
        // Ctrl+Q selects the airport, including after a checkpoint restore.
        await page.keyboard.press("Control+KeyQ");
        await iced.control(page, "tech", 13010);
        await iced.hud(page, "airport", 9);
        await iced.match(page, "intent", "airport");
        await iced.hud(page, "cancel");
        await iced.match(page, "intent", "^$");
        // The first card in the actual unit icon bar belongs to the parked fighter.
        const {bounds:[x,y,,h]} = await iced.control(page, "units");
        await page.mouse.click(x + h / 2, y + h / 2);
        await page.keyboard.press("F3");
        await iced.match(page, "selected.cargo", "^0$");
        await page.keyboard.press("h");
        await iced.control(page, "tech", 1074);
        await page.keyboard.press("f");
        await iced.control(page, "explore");
        assert.doesNotMatch((await iced.state(page)).selected.status, /At air base/);
        console.log("PASS restored airport, selected the parked fighter, launched it and selected it in flight");
    } finally {
        await browser.close();
    }
}

main(...process.argv.slice(2)).catch(error => { console.error(error); process.exitCode = 1; });
