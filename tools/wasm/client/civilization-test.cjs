// Drive the real Iced buttons, then exercise the same desktop controllers
// from two independent simulation workers, with both players issuing orders.
const assert = require("node:assert/strict");
const path = require("node:path");
const {chromium} = require("playwright-core");
const iced = require("./iced.cjs");

async function clickThrough(page, custom) {
    await iced.click(page, "single_player");
    await iced.click(page, "random_map");
    if (!custom) await iced.click(page, "custom_civs");
    await iced.click(page, "start_game");
    const open = async () => {
        const button = await page.waitForFunction(() => {
            const data = document.querySelector("#hud").dataset.controls;
            if (data && document.querySelector("#loading").hidden && document.querySelector("#lobby").hidden)
                return JSON.parse(data).controls.find(c => c.action === "civilization" && !c.disabled)?.bounds;
        });
        const [x,y,w,h] = await button.jsonValue();
        await page.mouse.click(x+w/2,y+h/2);
    };
    await open();
    const [, , x,y] = await iced.widget(page, custom ? "available_list" : "civ_list");
    // First bonus, or second named civilization below its era header.
    await page.mouse.click(x+90,y+(custom ? 26 : 43));
    if (!custom) await page.waitForFunction(() => JSON.parse(document.querySelector("#front").dataset.controls).selected === 2);
    await iced.click(page, custom ? "accept_civ" : "ok");
    await page.waitForFunction(() => JSON.parse(document.querySelector("#world").dataset.state).inputs === 1);
    await open();
    await iced.widget(page, "exit_civ");
    const buttons = await page.evaluate(() => JSON.parse(document.querySelector("#front").dataset.controls).widgets.map(w=>w[0]));
    assert.ok(!buttons.includes("accept_civ") && !buttons.includes("load_civ"));
    await iced.click(page, "exit_civ");
    await page.waitForFunction(() => document.querySelector("#lobby").hidden);
}

async function controllers({custom,duel}) {
    const start = await fixture({duel, classic:true});
    const {revision} = await (await fetch("match.json")).json();
    start.selection.checks[1] = custom;
    const check = (condition, text) => { if (!condition) throw Error(text); };
    const peers = Array.from({length:duel ? 2 : 1}, () => window.connectSimulation());
    const dialog = async (peer, command) => {
        const {interface:{dialog}} = await peer.step({interface:{size:[1216,768],dialog:command}});
        return dialog;
    };
    const step = async (ticks, orders, save=false) => {
        const command = duel ? {ticks, players:orders} : {ticks, orders:orders[0],save};
        const out = await Promise.all(peers.map(p => p.step(command)));
        const {inputs,checksum,pt} = out[0].frame;
        for (const {frame:f} of out)
            check(f.inputs === inputs && f.checksum === checksum && f.pt === pt, "Civilization turn diverged");
        return out[0];
    };
    try {
        await Promise.all(peers.map((p,seat) => p.send(duel ? {start,seat,revision} : {start})));
        const {frame:initial} = await step(1,peers.map(()=>[]));
        const choices = await Promise.all(peers.map(async (p,seat) => {
            const show = action => dialog(p, action);
            const opened = await show("Civilization");
            if (custom) {
                const actions = (...args) => show({Build:args});
                const info = opened.Builder.main;
                const line = info.available.filter(row=>row.Upgrade)[seat].Upgrade;
                const buy = {BuyUpgrade:{line:line.line}};
                const changed = (await actions(buy)).Builder.main;
                check(+changed.points_left === +info.points_left - line.points, "First bonus price");
                const owned = changed.purchased.find(row=>row.Upgrade).Upgrade;
                const back = (await actions({ReturnUpgrade:{line:owned.line}})).Builder.main;
                check(back.points_left === info.points_left, "Refund did not restore the points");
                await actions(buy);
                let ok = await actions({Event:"AcceptChanges"});
                if (duel) {
                    check(ok.Question?.length, "Expected a question about remaining points");
                    const no = await show({Answer:false});
                    check(no.Builder.main.points_left === changed.points_left, "Declined confirmation discarded the edit");
                    await actions({Event:"AcceptChanges"});
                    ok = await show({Answer:true});
                }
                return ok.Orders[0];
            }
            const rows = opened.Choice.civs.filter(row=>row.Item);
            const selected = rows[seat+1].Item.line;
            const {Choice:choice} = await show({Choose:{SelectCiv:selected}});
            check(choice.selected === selected && choice.stats.length > 1,"Missing civilization details");
            return (await show({Choose:{Event:"Ok"}})).Orders[0];
        }));
        const malformed = choices.map(order => {
            const civ = order.civilization;
            const change = upgrades => ({...order,civilization:{...civ,upgrades}});
            const invalid = [change([4294967295]), change([...civ.upgrades,...civ.upgrades])];
            if (!custom) invalid.push(change(civ.upgrades.slice().reverse()));
            return invalid;
        });
        if (custom) malformed[0].push({...choices[0],civilization:{name:"Overspent",upgrades:[1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20].map(n=>27*65536+n)}});
        const refused = await step(1,malformed);
        check(refused.frame.inputs === initial.inputs && refused.frame.notices.length === malformed[0].length,"Invalid selection accepted");
        const selected = await step(16,choices.map(c=>[c,c]),!duel);
        const count = selected.frame.inputs;
        check(count === initial.inputs+peers.length && !selected.frame.notices.length, "Wrong purchase count "+JSON.stringify(selected.frame.notices));
        if (!duel) {
            check(!selected.frame.save_fallback && selected.checkpoint,"Civilization checkpoint failed");
            const copy = window.connectSimulation();
            await copy.send({start,resume:checkpointOnly(selected.checkpoint).save});
            const {frame:restored} = await copy.step({map:true});
            check(restored.checksum === selected.frame.checksum && restored.inputs === count, "Civilization changed during restore");
            peers[0].stop();
            peers[0] = copy;
        }
        const repeated = await step(32,choices.map(c=>[c]));
        check(repeated.frame.inputs === count && repeated.frame.notices.length,"Repeated purchase accepted");
        for (const [seat,peer] of peers.entries()) {
            const {Builder:{main}} = await dialog(peer,"Civilization");
            check(main.locked && main.show_exit && !main.show_accept && main.purchased.length>0,"Missing locked bonuses for seat "+seat);
            check(main.civ_name === choices[seat].civilization.name,"Wrong civilization for seat "+seat+": "+main.civ_name);
        }
        return {custom,duel,count,checksum:repeated.frame.checksum};
    } finally {
        peers.forEach(p=>p.stop());
    }
}

async function main(url) {
    const browser = await chromium.launch({headless:true,args:["--enable-unsafe-swiftshader","--use-angle=swiftshader"]});
    try {
        for (const custom of [false,true]) {
            const page = await browser.newPage({viewport:{width:1280,height:800}});
            await page.goto(url+"?renderer=gl");
            await clickThrough(page,custom);
            await page.close();
            const worker = await browser.newPage();
            await worker.goto(url);
            await worker.addScriptTag({path:path.join(__dirname,"test-worker.js")});
            for (const duel of [false,true]) console.log("PASS", await worker.evaluate(controllers,{custom,duel}));
            await worker.close();
        }
    } finally {await browser.close();}
}
main(process.argv[2]).catch(error=>{console.error(error);process.exitCode=1;});
