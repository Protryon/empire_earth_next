-- Check purchasing's choice of recruit without running the movement pass.
package.path = "data/ai/?.lua;" .. package.path
local ERA = require("lib.era")
local army = dofile(arg[1] or "data/ai/classic_lua/army.lua")
local U = require("classic_lua.units")
local R = require("classic_lua.resource")
package.loaded["classic_lua.army"] = army
local P = require("classic_lua.purchasing")
local logs
local say = print
function print(line) logs[#logs+1] = line end
ai = {}
function ai.keys(t)
    local keys = {}
    for k in pairs(t) do keys[#keys+1] = k end
    table.sort(keys)
    return keys
end
function ai.random() error("must not draw another random number") end

local field, breach, pike, bow = "gun_spear04_stone_thrower", "gun_siege04_catapult", "inf04_phalanx", "bow"
local roster = {
    [field]={ai_kind=0x0a}, [breach]={ai_kind=0x14},
    [pike]={ai_kind=6, family=40}, [bow]={ai_kind=8, family=29},
}
local tech = {}
local view = {time=3000000, era=ERA.bronze, epoch=3, costs={}}
for _, name in ipairs({field, breach, bow, pike}) do
    local c = roster[name]
    c.domain, c.epoch, c.speed, c.attack, c.attack_unit = "land", 3, 1, 1, true
    view.costs[#view.costs+1] = {military=true, type=name}
    tech[name] = {producible=true}
end
function R.class_of(name) return assert(roster[name]) end
function U.class_tech(_, name) return tech[name] end
local tune = {epoch_count=15,personality={demand_split=true}}
local function choose(favorite)
    local memory = {cp={favorite_land=favorite}, t=tune}
    logs = {}
    P.prefer_line(view, memory)
    assert(#logs == (memory.cp.favorite_land == favorite and 0 or 1))
    return memory.cp.favorite_land
end

assert(choose(field) == pike and logs[1]:find("from=" .. field .. " to=" .. pike, 1, true))
assert(choose(bow) == bow and choose(pike) == pike and choose(breach) == breach)
assert(choose(nil) == nil)
tech[pike].obsolete = true
assert(choose(field) == bow)
tech[bow].producible = false
assert(choose(field) == field, "no eligible replacement")
tech[pike].obsolete, tech[bow].producible = false, true
for _, key in ipairs({"deathmatch", "island", "planets"}) do
    tune[key] = true
    assert(choose(field) == field)
    tune[key] = nil
end
tune.personality.demand_split = false
assert(choose(field) == field)
tune.personality.demand_split = true
view.era = ERA.copper
assert(choose(field) == field)
view.era = ERA.industrial
assert(choose(field) == pike)
view.era = ERA.atomic_ww1
assert(choose(field) == field)
-- Replacing a culverin must not make the previous age's pikeman
-- the default purchase when the barracks can equip gun infantry.
local culverin, pikeman = "gun_cannon07_culverin_cannon", "inf06_pikeman"
local function add(name, epoch, kind, family)
    roster[name] = {ai_kind=kind, family=family, epoch=epoch, domain="land",
                    attack_unit=true, speed=60, attack=44}
    tech[name] = {producible=true}
    view.costs[#view.costs+1] = {military=true, type=name}
end
add(culverin, 6, 10, 11)
add(pikeman, 5, 6, 40)
for i, name in ipairs({"inf07_arquebus", "inf08_musketeer", "inf09_grenadier"}) do
    view.era, view.epoch = ERA.renaissance+i-1, 5+i
    add(name, view.epoch, 7, 12)
    assert(choose(culverin) == name, name)
    assert(choose(pikeman) == name and choose(bow) == name, "retire the older land favorites")
    assert(choose(name) == name and #logs == 0, "keep the gun line without a new draw")
    tech[name].producible = false
    assert(choose(pikeman) == pikeman, "keep a recruit until an upgrade is available")
    assert(choose(culverin) == pikeman, "keep an available escort while the upgrade is pending")
    tech[name].producible, tech[name].obsolete = true, true
    assert(choose(culverin) == pikeman, "skip obsolete classes")
end
say("Classic land recruit tests passed")
