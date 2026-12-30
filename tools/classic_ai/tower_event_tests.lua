-- A placed tower may be upgraded before the builder gets to the site.
package.path = "data/ai/?.lua;" .. package.path
local Militia = require("classic_lua.militia")
local lines = {}
local say = print
function print(row) lines[#lines+1] = row end
local memory = {t={personality={}}}
Militia.on_events(memory, {
    {kind="swapped",unit=1,new=2,type="b_guard_tower_bronze"},
    {kind="built",unit=2,type="b_guard_tower_bronze"},
    {kind="swapped",unit=2,new=3,type="b_guard_tower_dark"},
    {kind="built",unit=4,type="b_granary"},
    {kind="swapped",unit=5,new=6,type="inf04_phalanx"},
    {kind="idle",unit=4},
}, 51000)
assert(#lines == 3)
assert(lines[1] == "classic_lua tower.swap old=1 new=2 type=b_guard_tower_bronze")
assert(lines[2] == "classic_lua tower.built id=2 type=b_guard_tower_bronze")
assert(lines[3] == "classic_lua tower.swap old=2 new=3 type=b_guard_tower_dark")
say("Classic tower event checks passed")
