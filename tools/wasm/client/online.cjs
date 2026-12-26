// Test the actual Internet lobby through browser input and the Iced widget names.
const assert = require("node:assert/strict");
const path = require("node:path");
const {randomUUID} = require("node:crypto");
const iced = require("./iced.cjs");

function clients(browser, url, out) {
    const errors = [];
    const accounts = [];
    // Test accounts are never reused. Keep the independent setup session
    // only to remove the account on success, error, or a browser crash.
    async function setup(p, prefix) {
        const name = prefix + randomUUID().slice(0, 7);
        const password = "t1" + randomUUID().slice(0, 12);
        const endpoint = new URL("/v1/accounts", url).href;
        const created = await p.request.post(endpoint, {data:{
            name, email:name + "@example.invalid", password, acceptTermsVersion:0,
        }});
        assert.equal(created.status(), 201);
        const {accessToken} = await created.json();
        accounts.push(async () => {
            const removed = await p.request.delete(endpoint + "/me", {
                headers:{Authorization:"Bearer " + accessToken}, data:{password},
            });
            assert.equal(removed.status(), 204);
        });
        return {name, password};
    }
    async function player(n) {
        const p = await browser.newPage({viewport:{width:1024,height:768}});
        p.setDefaultTimeout(50000);
        p.on("pageerror", e => errors.push(e.message));
        p.on("console", e => {if (e.type()==="error") console.error(n,e.text().replace(/ticket=\w+/g,"ticket=...").slice(-260));});
        await p.addInitScript(n => localStorage.setItem("ee.name", n), n);
        await p.goto(url + "?renderer=gl");
        const click = async (k,l) => {
            await iced.click(p,k,l);
            // Iced drains events and redraws the new enabled state on
            // consecutive frames. An immediate second click can hit a
            // still-disabled button (especially Select Game then Join).
            await p.evaluate(() => new Promise(resolve =>
                requestAnimationFrame(() => requestAnimationFrame(() => resolve()))));
        };
        const wait = (k,l) => iced.widget(p,k,l);
        const shot = suffix => p.screenshot({path:path.join(out, n + "-" + suffix + ".png")});
        const input = async (k,text) => {
            await click(k);
            await p.keyboard.press("Control+a");
            await p.keyboard.type(text);
            // Submission depends on the last edit enabling the dialog button.
            // Wait until Iced has actually drawn that value, even on a busy runner.
            await wait(k, k.includes("password") ? "*".repeat(text.length) : text);
        };
        const state = async () => p.locator("#world").evaluate(c => JSON.parse(c.dataset.match));
        const at = pt => p.waitForFunction(pt => {
            const s = document.querySelector("#world").dataset.match;
            return s && JSON.parse(s).pt >= pt;
        },pt);
        // The public smoke test only needs temporary identities. Locally
        // include a real password login opposite a guest.
        const registered = n === "Blue" && new URL(url).hostname === "127.0.0.1" && !process.env.EE_TEST_GUESTS;
        const account = registered ? await setup(p, n) : {name:n + randomUUID().slice(0, 7)};
        await click("multiplayer");
        await input("lobby_login_username", account.name);
        if (registered) {
            await input("lobby_login_password", account.password);
            await click("lobby_login_submit");
        } else await click("lobby_login_guest");
        const name = registered ? account.name : "~" + account.name;
        await wait("lobby_game_host");
        await wait(null, name);
        assert.equal(await p.evaluate(() => localStorage.getItem("ee.lobby.refresh") !== null), false);
        return {p,click,wait,input,shot,state,at,name};
    }
    async function cleanup() {
        const results = await Promise.allSettled(accounts.map(remove => remove()));
        await browser.close();
        for (const result of results) if (result.status === "rejected") throw result.reason;
    }
    return {player, errors, cleanup};
}

module.exports = clients;
