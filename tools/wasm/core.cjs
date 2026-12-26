// Cargo runs this once per WASM test binary. Only fixture copies are visible to Rust.
const fs = require("node:fs");
const path = require("node:path");
const root = path.resolve(__dirname, "../..");
const args = process.argv.slice(2);
const preRun = args[0] === "--no-fixtures" ? [] : [fixtures];
if (!preRun.length) args.shift();
const binary = path.resolve(args.shift());

function fixtures({ FS }) {
    function mount(source, dest) {
        if (fs.statSync(source).isDirectory()) {
            FS.mkdirTree(dest);
            for (const name of fs.readdirSync(source)) mount(path.join(source, name), dest + "/" + name);
        } else {
            FS.mkdirTree(path.posix.dirname(dest));
            FS.writeFile(dest, fs.readFileSync(source));
        }
    }

    // CARGO_MANIFEST_DIR uses host separators. Emscripten treats backslashes in
    // Windows paths as literal characters and resolves subsequent ../.. itself.
    const manifest = name => path.posix.resolve("/", path.join(root, "crates", name));
    const checkout = path.posix.resolve(manifest("ee_sim"), "../..");
    for (const name of ["ee_data", "ee_base", "ee_sim"]) FS.mkdirTree(manifest(name));
    const add = rel => mount(path.join(root, rel), path.posix.join(checkout, rel));
    if (path.basename(binary).startsWith("ee_data-")) {
        add("data/ai/lib/era.lua");
        add("data/db");
    } else if (path.basename(binary).startsWith("ee_sim-")) {
        add("data/lang");
        add("crates/ee_base/src/string_ids.rs");
        add("crates/ee_data/src/world_constants.rs");
        for (const name of ["unit_ids", "game_ids", "tech_consts", "message_ids", "tech_tree_ids"]) {
            add("crates/ee_sim/src/" + name + ".rs");
        }
        for (const name of ["unit_ids.rs", "units", "ai/test_lua"]) {
            mount(path.join(root, "crates/ee_sim/src", name), manifest("ee_sim") + "/src/" + name);
        }
    }
}

require(binary)({ arguments: args, preRun }).catch(error => {
    console.error(error);
    process.exitCode = 1;
});
