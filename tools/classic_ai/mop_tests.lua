-- When the fleet starts to hunt down what a beaten opponent has afloat, and when it stops.
package.path = "data/ai/?.lua;" .. package.path
ai = {}
function ai.keys(t)
    local keys = {}
    for k in pairs(t) do keys[#keys+1] = k end
    table.sort(keys)
    return keys
end
local ERA = require("lib.era")
local S = require("classic_lua.strategy")
local A = require("classic_lua.army")
print = function() end

local clock = 6000000
function ai.time() return clock end
local players, foe = {}, 0
function ai.players() return players end
local resistance = A.resistance
A.resistance = function() return foe, 0 end
local function enemy(id, alive) return {id=id, enemy=true, alive=alive ~= false} end
local view, memory
local function reset()
    players, foe = {{id=1, me=true, alive=true}, enemy(2), enemy(3, false)}, 1000
    view = {time=clock, era=ERA.middle, epoch=5, army_count=50, army_strength=90000, threat_strength=0,
        town_x=10, town_y=10, enemies={{player=2, epoch=3}}}
    memory = {t={}, army={}}
end
local function beaten()
    clock = clock + 10000
    view.time = clock
    return S.beaten(view, memory)
end
reset()
assert(beaten() == 2)
-- It holds through losses and one sighting, and ends when the enemy has a real army again.
view.army_count, foe = 24, 60000
assert(beaten() == 2)
foe = 60001
assert(beaten() == nil)
assert(beaten() == nil, "a fresh start needs the larger lead")
for name, change in pairs({
    ["one age ahead"] = function() view.enemies[1].epoch = 4 end,
    ["age unknown"] = function() view.enemies[1].epoch = nil end,
    ["a small army"] = function() view.army_count = 49 end,
    ["an army in sight"] = function() view.threat_strength = 30001 end,
    ["a remembered army"] = function() foe = 30001 end,
    ["two opponents"] = function() players[3].alive = true end,
    ["deathmatch"] = function() memory.t.deathmatch = true end,
    ["an early age"] = function() view.era = ERA.stone end,
}) do
    reset()
    change()
    assert(beaten() == nil, name)
end
A.resistance = resistance
io.write("mopping up at sea: ok\n")
