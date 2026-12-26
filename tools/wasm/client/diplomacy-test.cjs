// Drive the desktop diplomacy controller through independent game sessions.
const assert = require("node:assert/strict");
const path = require("node:path");
const {chromium} = require("playwright-core");
const iced = require("./iced.cjs");

async function controllers({duel,locked}) {
    const start = await fixture({duel,classic:true});
    start.selection.checks[2] = locked;
    const {revision} = await (await fetch("match.json")).json();
    const check = (ok,why) => { if (!ok) throw Error(why); };
    const same = (a,b,why) => check(JSON.stringify(a) === JSON.stringify(b), why+" "+JSON.stringify(a)+" vs "+JSON.stringify(b));
    const peers = Array.from({length:duel ? 2 : 1}, () => window.connectSimulation());
    const seat = duel ? 1 : 0;
    const show = async command => {
        const {interface:{dialog}} = await peers[seat].step({interface:{size:[1216,768],dialog:command}});
        return dialog;
    };
    const act = (action,shift=false) => show({Negotiate:{action,shift}});
    const toggle = (control,checked) => act({ToggleCheckbox:{control,checked}});
    const click = (resource,shift=false,lower=false) =>
        act({TributeClick:{control:25+resource,event:lower ? "TributeLower":"TributeRaise"}},shift);
    const submit = computers => act({Ok:{computers}});
    let viewer;
    const apply = async (response,save=false) => {
        const orders = response.Orders ?? response.Diplomacy.orders;
        const turn = duel ? {ticks:1,players:[[],orders]} : {ticks:1,orders,save};
        const replies = await Promise.all(peers.map(p=>p.step(turn)));
        for (const {frame:f} of replies) {
            const {inputs,checksum,pt} = replies[0].frame;
            same([f.inputs,f.checksum,f.pt],[inputs,checksum,pt],"Diplomacy turn diverged");
        }
        viewer = replies[seat].frame;
        return replies[0];
    };
    const open = async () => (await show("Diplomacy")).Diplomacy.snapshot;
    try {
        await Promise.all(peers.map((p,i) => p.send(duel ? {start,seat:i,revision} : {start})));
        const initial = (await apply({Orders:[]})).frame;
        const balances = initial.players.map(p=>p.resources);
        const local = frame => frame.players[seat].resources;
        const original = await open();
        const row = original.rows[0];
        same(original.local_resources,balances[seat],"Wrong player");
        check(row.human === duel && row.player_id === initial.players[1-seat].id,"Wrong opponent");
        const first = await click(0);
        same(first.Diplomacy.snapshot.rows[0].tributes,[100,0,0,0,0],"One click");
        const reserved = await apply(first);
        check(local(reserved.frame)[0] === balances[seat][0]-140,"Food fee");
        const big = await click(1,true);
        check(big.Diplomacy.snapshot.rows[0].tributes[1] === 500,"Shift");
        await apply(big);
        const lower = await click(1,false,true);
        check(lower.Diplomacy.snapshot.rows[0].tributes[1] === 400,"Right click");
        await apply(lower);
        const cleared = await apply(await act({Event:"Clear"}));
        same(cleared.frame.players.map(p=>p.resources),balances,"Clear");
        await apply(await click(2));
        const canceled = await apply(await show("Cancel"));
        same(canceled.frame.players.map(p=>p.resources),balances,"Escape");
        const repeated = await apply({Orders:[{...first.Diplomacy.orders[0],diplomacy:{
            Reserve:{amount:140,resource:0,refund:true}
        }}]});
        same(repeated.frame.players.map(p=>p.resources),balances,"Extra refund");
        const reopened = await open();
        same(reopened.local_resources,balances[seat],"Reopen");
        same(reopened.teams_locked,locked,"Lock Teams");
        const changes = [];
        for (const index of [0,1,2,3,4]) {
            const next = await click(index);
            changes.push(next.Diplomacy.snapshot.rows[0].tributes[index]);
            await apply(next);
        }
        await toggle(24,!row.allied);
        await toggle(20,!row.custom_chat);
        const computers = [];
        if (!duel) {
            const ai = reopened.computer_ais.find(ai=>ai.name === "Age of AI");
            computers.push([row.player_id,{engine:ai.engine,difficulty:ai.difficulties[0]}]);
        }
        const ok = await submit(computers);
        check(ok.Orders.some(o=>o.diplomacy.Stance) === !locked,"Stance authorization");
        const paid = await apply(ok,!duel);
        check(!paid.frame.notices.length,"Rejected tribute "+JSON.stringify(paid.frame.notices));
        if (duel) {
            same(local(paid.frame),balances[seat].map((v,i)=>v-changes[i]-Math.floor(changes[i]*.4)),"Fee");
            same(paid.frame.players[0].resources,balances[0].map((v,i)=>v+changes[i]),"Tribute");
        } else {
            check(!paid.frame.save_fallback && paid.checkpoint,"Missing checkpoint "+JSON.stringify(paid.frame.save_fallback));
            const copy = window.connectSimulation();
            await copy.send({start,resume:checkpointOnly(paid.checkpoint).save});
            const {frame:restored} = await copy.step({map:true});
            same(restored.checksum,paid.frame.checksum,"Restored diplomacy");
            const original = peers[0];
            peers[0] = copy;
            try {
                for (const ticks of [1,32,64,96]) {
                    const [live,loaded] = await Promise.all([original,copy].map(p=>p.step({ticks,orders:[]})));
                    same([loaded.frame.checksum,loaded.frame.pt],[live.frame.checksum,live.frame.pt],"AI after restore");
                }
            } finally { original.stop(); }
        }
        const after = (await open()).rows[0];
        same(after.allied,locked ? row.allied : !row.allied,"Alliance");
        same(after.custom_chat,!row.custom_chat,"Chat preference");
        const target = viewer.players.find(s=>s.id===row.player_id);
        same(target.chat_channels,[true,after.allied,!after.allied,after.custom_chat],"Live chat audience");
        const at = [31,31];
        const flare = await apply({Orders:[{kind:"flare",at}]});
        same(viewer.notices,[],"Flare rejected");
        if (duel) {
            // A forged turn cannot make an opponent display a private location.
            same(flare.frame.flare ?? null, target.ally ? at : null, "Flare audience");
            same(viewer.flare ?? null, null, "Echoed local flare");
        }
        const clear = await apply({Orders:[]});
        same(clear.frame.flare ?? null,null,"Repeated flare");
        const invalid = await apply({Orders:[{kind:"flare",at:[99999,99999]}]});
        check(viewer.notices.length > 0 && !invalid.frame.flare,"Accepted an off-map flare");
        if (!duel) {
            same(after.computer.engine,computers[0][1].engine,"AI switch");
            same(after.computer.difficulty,computers[0][1].difficulty,"Difficulty");
        }
        return {duel,locked,changes,checksum:paid.frame.checksum};
    } finally { peers.forEach(p=>p.stop()); }
}

async function clickThrough(page) {
    await iced.click(page, "single_player");
    await iced.click(page, "random_map");
    await iced.click(page, "start_game");
    const open = async () => {
        const button = await page.waitForFunction(() => {
            const data = document.querySelector("#hud").dataset.controls;
            if (data && document.querySelector("#loading").hidden && document.querySelector("#lobby").hidden)
                return JSON.parse(data).controls.find(c => c.action === "diplomacy" && !c.disabled)?.bounds;
        });
        const [x,y,w,h] = await button.jsonValue();
        await page.mouse.click(x+w/2,y+h/2);
    };
    await open();
    const tribute = "tribute_0_1";
    await iced.widget(page,"computer_0","Classic (Medium)");
    await page.keyboard.down("Shift");
    await iced.click(page,tribute);
    // Default starts with 175 wood, enough for 124 wood plus its fee.
    await iced.widget(page,tribute,"124");
    await page.keyboard.up("Shift");
    const [,,x,y,w,h] = await iced.widget(page,tribute);
    await page.mouse.click(x+w/2,y+h/2,{button:"right"});
    await iced.widget(page,tribute,"24");
    await iced.click(page,"clear_tributes");
    await iced.widget(page,tribute,"0");
    await iced.click(page,tribute);
    await iced.widget(page,tribute,"100");
    await page.keyboard.press("Escape");
    await page.waitForFunction(()=>document.querySelector("#lobby").hidden);
    await open();
    await iced.widget(page,tribute,"0");
    await iced.click(page,"ally_0");
    await iced.click(page,"chat_0");
    await iced.click(page,"ok");
    await page.waitForFunction(()=>document.querySelector("#lobby").hidden);
    assert.equal(await page.locator("#front").isVisible(),false);
}

async function main(url) {
    const browser = await chromium.launch({headless:true,args:["--enable-unsafe-swiftshader","--use-angle=swiftshader"]});
    try {
        const page = await browser.newPage({viewport:{width:1280,height:800}});
        await page.goto(url+"?renderer=gl");
        await page.addScriptTag({path:path.join(__dirname,"test-worker.js")});
        for (const params of [{duel:true,locked:false},{duel:true,locked:true},{duel:false,locked:false}])
            console.log("PASS",await page.evaluate(controllers,params));
        await clickThrough(page);
    } finally {await browser.close();}
}
main(process.argv[2]).catch(error=>{console.error(error);process.exitCode=1;});
