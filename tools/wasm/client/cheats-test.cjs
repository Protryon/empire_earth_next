// Only a local match with Cheat Codes checked may apply a cheat.
const assert = require("node:assert/strict");
const {chromium} = require("playwright-core");
const iced = require("./iced.cjs");

async function main(url) {
    const browser = await chromium.launch({args:["--enable-unsafe-swiftshader","--use-angle=swiftshader"]});
    try {
        const p = await browser.newPage({viewport:{width:1024,height:768}});
        const errors = [];
        p.on("pageerror", e => errors.push(e.message));
        await p.goto(url+"?renderer=gl");
        await p.addScriptTag({path:require("node:path").join(__dirname,"test-worker.js")});
        const locked = await p.evaluate(async () => {
            const game = window.connectSimulation();
            try {
                await game.send({start:await fixture()});
                const {frame:before} = await game.step({ticks:10});
                const {frame:after} = await game.step({ticks:0,orders:[{kind:"cheat",cheat:[7,0]}]});
                return !before.cheats_enabled && before.inputs === after.inputs && before.checksum === after.checksum;
            } finally { game.stop(); }
        });
        assert.equal(locked,true);
        const click = key => iced.click(p,key);
        await click("single_player");
        await click("random_map");
        // The classic desktop preset has Cheat Codes checked by default.
        await iced.widget(p,"cheat_codes");
        await click("start_game");
        await iced.match(p,"epoch","Prehistoric");
        assert.equal((await iced.state(p)).cheats,true);
        await p.keyboard.press("F3");
        await iced.paused(p);
        const wood = (await iced.state(p)).player.resources[1];
        await p.keyboard.press("Enter");
        await iced.widget(p,"chat_input");
        await p.waitForFunction(() => JSON.parse(document.querySelector("#front").dataset.controls).focused);
        await p.keyboard.type("You Said Wood");
        await p.keyboard.press("Enter");
        await iced.match(p,"player.resources.1","^"+(wood+1000)+"$");
        await p.keyboard.press("F4");
        await p.waitForFunction(() => document.querySelector("#notice")?.textContent.startsWith("Saved"));
        await p.reload();
        await iced.load(p);
        await iced.paused(p);
        const restored = await iced.state(p);
        assert.equal(restored.cheats,true);
        assert.equal(restored.player.resources[1],wood+1000);
        assert.deepEqual(errors,[]);
        console.log("PASS disabled commands rejected, localized single-player code applied, save and restore");
    } finally { await browser.close(); }
}
main(process.argv[2]).catch(e => { console.error(e); process.exitCode=1; });
