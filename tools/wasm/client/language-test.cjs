// Exercise the actual desktop selector and the language used by a new match.
const assert = require("node:assert/strict");
const path = require("node:path");
const {chromium} = require("playwright-core");
const iced = require("./iced.cjs");

async function main(url, out) {
    const browser = await chromium.launch({args:["--enable-unsafe-swiftshader", "--use-angle=swiftshader"]});
    const p = await browser.newPage({viewport:{width:1024, height:768}});
    p.setDefaultTimeout(45000);
    const errors = [], files = new Set();
    p.on("pageerror", e => errors.push(e.message));
    p.on("request", r => files.add(new URL(r.url()).pathname.split("/").pop()));
    const click = key => iced.click(p,key);
    const open = async () => {
        await click("game_settings");
        await click("interface_tab");
    };
    try {
        await p.goto(new URL("?renderer=gl",url).href);
        await iced.widget(p,"single_player","Single Player");
        const {languages} = await p.evaluate(async () => (await fetch("match.json")).json());
        const tags = Object.keys(languages.metadata).filter(t => t !== "en").sort();
        tags.unshift("en");
        const french = () => iced.choose(p,"language",tags.indexOf("fr"),"Français",tags.length);
        const language = () => p.evaluate(() => localStorage.getItem("ee.language"));
        const fonts = () => Object.keys(languages.fonts).filter(n => files.has(languages.fonts[n].name)).sort();
        await open();
        await french();
        await click("cancel");
        await iced.widget(p,"single_player","Single Player");
        assert.equal(await language(),null);
        await open();
        await iced.widget(p,"language","English");
        await french();
        await click("ok");
        await iced.widget(p,"single_player","Single Player");
        assert.equal(await language(),"fr");
        assert.ok(!files.has(languages.translations.fr.name));
        await p.reload();
        await iced.widget(p,"single_player","Un joueur");
        await open();
        await iced.widget(p,"language","Français");
        await p.screenshot({path:path.join(out,"interface-fr.png")});
        await click("cancel");
        assert.deepEqual(fonts(),[]);
        assert.deepEqual(Object.keys(languages.translations).filter(t => files.has(languages.translations[t].name)),["fr"]);
        await click("single_player");
        await click("random_map");
        await iced.widget(p,"start_game");
        await p.screenshot({path:path.join(out,"setup-fr.png")});
        await click("start_game");
        await iced.match(p,"epoch","Préhistoire");
        await iced.control(p,"menu");
        await p.keyboard.press("F2");
        await iced.match(p,"zoom_style","^1$");
        await p.keyboard.press("Escape");
        await iced.widget(p,"return_to_game","Retour au jeu");
        await p.screenshot({path:path.join(out,"pause-fr.png")});
        await p.evaluate(() => localStorage.setItem("ee.language","zh-CN"));
        await p.reload();
        await iced.widget(p,"single_player","单人游戏");
        assert.deepEqual(fonts(),["NotoSansSC-Bold.otf","NotoSansSC-Regular.otf"]);
        await p.screenshot({path:path.join(out,"main-zh.png")});
        await open();
        const label = await iced.widget(p,"language","简体中文");
        // A successful font download and the right string still gave us four
        // hollow boxes in the toolkit labels. Look for distinct strokes in the
        // first four characters, away from the combo's frame and arrow.
        const strokes = await p.locator("#front").evaluate((canvas,[,,x,y,,h]) => {
            const {data,width,height} = canvas.getContext("2d").getImageData(x+3,y+3,56,h-6);
            const rows = new Set();
            for (let row = 0; row < height; row++) {
                let bits = "";
                for (let col = 0; col < width; col++) {
                    bits += data[4 * (row * width + col)] > 128 ? "1" : "0";
                }
                if (bits.includes("1")) rows.add(bits);
            }
            return rows.size;
        },label);
        assert.ok(strokes >= 6, "CJK glyphs must render instead of missing-glyph boxes");
        await p.screenshot({path:path.join(out,"interface-zh.png")});
        assert.deepEqual(errors,[]);
        console.log("PASS language cancel, next launch, French setup and game, on-demand Simplified Chinese fonts");
    } finally {
        await browser.close();
    }
}
main(...process.argv.slice(2)).catch(e => {console.error(e);process.exitCode=1;});
