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
local function choose(favorite, plan)
    local memory = {cp={favorite_land=favorite}, t=tune, spears=plan}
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
-- A batch costs 120 food either way. Use the spare iron if that
-- brings the combined batch and advance forward at least 15 seconds.
tune.epoch_end, tune.cheats = 14, {}
view.era, view.epoch = ERA.bronze, 3
view.stock = {food=220, wood=0, stone=0, gold=205, iron=220}
view.income = {food=60, iron=60, gold=60}
local goal = {cost={food=100, gold=100, iron=100}}
local sites = {123}
function U.producers(v, name, built)
    assert(v == view and built and (name == pike or name == pikeman))
    return sites
end
function ai.class(name) return roster[name] end
function ai.epoch(e) assert(e == view.epoch + 1) return goal end
roster[bow].cost = {food=30, gold=30}
roster[pike].cost = {food=30, iron=30}
roster[pikeman].cost = roster[pike].cost
local function preferred() return choose(bow, {}) end
assert(preferred() == pike and logs[1]:find("old=15 new=0", 1, true))
view.stock.gold = 206
assert(preferred() == bow, "no change for 14 seconds")
view.stock.gold = 100
view.stock.iron = 119
assert(preferred() == bow, "cannot pay for four replacements")
view.stock.iron = 220
view.stock.food = 119
assert(preferred() == bow, "food is also required")
view.stock.food = 120
view.income.food = 30
assert(preferred() == bow, "waiting for food either way")
view.income.food, view.income.gold = 0, 0
assert(preferred() == bow, "neither plan can finish")
view.stock.food = 220
assert(preferred() == pike, "do not depend on income from a lost mine")
view.stock.gold = 99
assert(preferred() == bow, "still need gold with either recruit")
view.stock.gold = 100
sites = {}
assert(preferred() == bow, "no finished producer")
sites = {123}
tech[pike].obsolete = true
assert(preferred() == bow)
tech[pike].obsolete = false
tune.cheats.epochs = true
assert(preferred() == bow)
tune.cheats.epochs = false
-- Only the open ordinary part of an understrength battery can
-- follow the new favorite. Preserve the class of any paid recruit.
do
    local saved = U.production
    function U.production(v, name)
        assert(v == view and name == bow)
        return 1
    end
    local function check(change, skip)
        local first, second = {line=true, c=bow, asked=true}, {line=true, c=bow, asked=true}
        local slots = {{c=bow}, first, {c=bow, counter=true}, second, {c=breach}}
        local group = {id=17, role="army", phase="wait", mission=2, breach=true, units={4,5},
            minimum=3, march_size=12, slots=slots}
        local m = {t=tune, spears={}, cp={favorite_land=bow}, army={groups={group}}, dispatch={time=1}}
        if change then change(m, group) end
        logs = {}
        P.prefer_line(view, m)
        assert(m.cp.favorite_land == pike and first.c == bow)
        assert(slots[1].c == bow and slots[3].c == bow and slots[5].c == breach)
        assert(second.c == (skip and bow or pike))
        assert(#logs == (skip and 1 or 2) and (skip or logs[2]:find("open=1",1,true)))
        assert(#group.units == 2 and #group.slots == 5)
    end
    check()
    check(function(m) m.dispatch.alert = 2 end, true)
    check(function(m) m.army.was_attacked = true end, true)
    check(function(_, g) g.minimum = 2 end, true)
    check(function(_, g) g.breach = nil end, true)
    check(function(_, g) g.state = "fighting" end, true)
    check(function(_, g) g.phase = "gather" end, true)
    check(function(_, g) g.sea = true end, true)
    check(function(_, g) g.air = true end, true)
    check(function(_, g) g.mission = 1 end, true)
    U.production = saved
end
view.era, view.epoch = ERA.middle, 5
assert(preferred() == pikeman)
tune.epoch_end = view.epoch
assert(preferred() == bow)
say("Classic land recruit tests passed")
