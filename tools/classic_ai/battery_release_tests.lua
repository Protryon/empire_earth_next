-- Exercise release and cancellation through the real slot filler.
package.path = "data/ai/?.lua;" .. package.path
local Army = dofile(arg[1] or "data/ai/classic_lua/army.lua")
local ERA = require("lib.era")
local U = require("classic_lua.units")
local function capture(fn, name, substitute)
    for i = 1, math.huge do
        local key, old = debug.getupvalue(fn, i)
        assert(key, name)
        if key == name then
            if substitute then debug.setupvalue(fn, i, substitute) end
            return old
        end
    end
end
local fill = Army.fill_requests
do
    ai = {class=function(name)
        if name == "ship" then return {domain="sea"} end
        if name == "plane" then return {domain="air"} end
        return {domain="land"}
    end}
    local short = {held={},slots={"archer"},strength=1}
    local spare = {minimum=12,available=11}
    for i=1,12 do spare[i]={id=i,type="archer"} end
    assert(not Army.spare_column(short, spare), "keep the home guard")
    spare.available = 12
    local group = Army.spare_column(short, spare)
    assert(#group.slots == 0 and #group.held == 12 and group.held[12].id == 12)
    assert(Army.spare_column(group, spare) == group)
    assert(Army.spare_column(short, nil) == short)
    local ship = {id=30,type="ship"}
    local naval = {held={ship},slots={}}
    assert(Army.spare_column(naval, spare) == naval)
    local joint = {held={ship},slots={"archer","plane"},counter_picks={[2]="plane"},sea_k=150,air_k=100}
    local ready = Army.spare_column(joint, spare)
    assert(#ready.held == 13 and ready.held[1] == ship and ready.held[13].id == 12)
    assert(#ready.slots == 1 and ready.slots[1] == "plane" and ready.counter_picks[1] == "plane")
    assert(ready.count == 14 and ready.air_k == 100 and ready.sea_k == 150)
    spare.available = 11
    local flotilla = Army.spare_column(joint, spare)
    assert(#flotilla.held == 1 and flotilla.held[1] == ship and flotilla.count == 2)
    assert(#joint.slots == 2 and #joint.held == 1, "retain the original selection")
end
local cat, treb, cannon = "gun_siege04_catapult", "gun_siege06_trebuchet", "gun_siege07_basilisk_cannon"
local age = {[cat]=3, [treb]=5, [cannon]=6}
local queue, taken, pool, cancelled, orders, blocked, inside
local view = {era=ERA.bronze, time=180000, town_x=8, town_y=1}
local memory = {t={personality={demand_split=true}}}
local function reset()
    queue, taken, pool, cancelled, orders, blocked, inside = {}, {}, {}, 0, 0, false, {}
    memory.army = {groups={}}
    memory.um = {req={{}}, waiting={}}
    view.time = 180000
end
local function group(key, wanted, guns)
    local g = {id=key, role="army", mission=2, units={}, slots={}, phase="wait",
        state="arrived", phase_t=0, deadline=600000, aims={}}
    for i=1,12 do g.units[i] = key*100+i end
    for i=1,guns or 0 do g.units[i] = g.units[i]+500 end
    for _, name in ipairs(wanted) do g.slots[#g.slots+1] = {c=name, asked=true} end
    for _, name in ipairs(wanted) do
        local q = memory.um.req[1]
        q[#q+1] = {class=name, n=1, purpose=age[name] and "siege" or "raid"}
        memory.um.waiting[name] = (memory.um.waiting[name] or 0) + 1
    end
    memory.army.groups[key] = g
    return g
end
ai = {}
function ai.keys(t)
    local keys = {}
    for key in pairs(t) do keys[#keys+1] = key end
    table.sort(keys)
    return keys
end
function ai.class(name) return {epoch=age[name]} end
function ai.me() return 1 end
function ai.seen() return blocked and {55} or {} end
function ai.get(ids)
    local c = {id={}, player={}, type={}, inside={}}
    for i, id in ipairs(ids) do
        c.id[i], c.player[i], c.type[i] = id, 1, id>500 and cat or "spear"
        c.inside[i] = inside[id]
    end
    return c
end
function ai.take(ids)
    for _, id in ipairs(ids) do
        assert(not taken[id], "same engine assigned twice")
        taken[id] = true
    end
end
capture(fill, "free_pool", function() return {}, pool end)
function U.in_production(_, name) return queue[name] end
local P = require("classic_lua.purchasing")
local cancel = P.cancel_units
function P.cancel_units(m, class, n, purpose)
    cancelled = cancelled + cancel(m, class, n, purpose)
end
function P.request_unit(_, _, _, n) orders = orders+n end
function P.remove_costs() end
function U.ledger_cost() return {} end
function U.production() return 0 end
local function recruit()
    fill(view, memory)
    P.reconcile(view, memory, require("lib.groups").all(memory.army), age, false)
end

reset()
local g = group(1, {cat, cat})
recruit()
assert(#g.slots==0 and cancelled==2 and orders==0, "unpaid requests do not extend the wait")

reset()
g = group(1, {cat, cat})
queue[cat] = true
local report, messages = print, {}
print = function(line) messages[#messages+1] = line end
recruit()
assert(#g.slots==2 and cancelled==0 and orders==0)
view.time = 239999
recruit()
print = report
assert(#messages == 1 and messages[1] ==
    "classic_lua army.wait_gun id=1 ready=12 guns=0 need=" .. cat .. " reason=paid")
assert(#g.slots==2)
view.time = 240000
recruit()
assert(#g.slots==0 and cancelled==2, "paid queue cannot extend the wait past four minutes")

reset()
g = group(1, {cat, cat})
pool = {{id=90, type=cat}}
messages = {}
print = function(line) messages[#messages+1] = line end
recruit()
print = report
assert(#messages == 1 and messages[1]:match(" reason=free$"))
assert(#g.units==13 and taken[90] and #g.slots==1 and cancelled==1)
pool = {}
view.time = 181000
recruit()
assert(#g.slots==0 and cancelled==2 and orders==0)

-- Use the surviving field roster. The original plan can be much larger.
for _, sample in ipairs({
    {12, 1, 0, true}, {12, 2, 0, false}, {17, 2, 0, false},
    {18, 2, 0, false}, {18, 2, 1, false}, {21, 3, 0, false},
    {24, 3, 0, false}, {36, 4, 0, false}, {36, 1, 0, true}
}) do
    reset()
    local size, guns, shelter, wait = table.unpack(sample)
    g = group(1, {cat}, guns)
    for i=13,size do g.units[i] = 100+i end
    if shelter > 0 then inside[g.units[size]] = 77 end
    queue[cat] = true
    recruit()
    assert((#g.slots > 0) == wait and cancelled == (wait and 0 or 1))
end

-- The time limit does not cap the number of free guns in the party.
reset()
g = group(1, {cat, cat, cat, cat}, 2)
pool = {{id=86, type=cat}, {id=87, type=cat}, {id=88, type=treb}, {id=89, type=cannon}}
queue[cat] = true
recruit()
assert(#g.slots==0 and #g.units==16 and cancelled==4)
assert(taken[86] and taken[87] and taken[88] and taken[89])

reset()
g = group(1, {cat}, 2)
g.units[13] = 113
inside[g.units[2]] = 77
queue[cat] = true
recruit()
assert(#g.slots==1 and cancelled==0, "a garrisoned engine cannot support the march")

reset()
g = group(1, {treb, treb})
local h = group(2, {treb})
pool = {{id=70, type=cat}, {id=71, type="spear"}, {id=72, type=cannon}}
local reserve = {id=4, units={72}, aims={[72]=100}}
memory.army.groups[reserve.id] = reserve
recruit()
assert(#g.slots==0 and #g.units==13 and g.units[13]==72)
assert(#reserve.units==0 and not reserve.aims[72])
assert(not taken[70] and not taken[71] and taken[72] and #h.units==12 and cancelled==3)

reset()
g = group(1, {treb})
pool = {{id=101, type=cannon}}
recruit()
assert(not taken[101] and #g.units==12, "upgrade already included in this muster")

reset()
g = group(1, {treb})
pool = {{id=72, type=cannon}}
g.slots[1].asked = false
-- A new, unasked slot has no unpaid order to cancel.
memory.um = {req={{}}, waiting={}}
recruit()
assert(#g.units==12 and not taken[72] and cancelled==0)

for _, reason in ipairs({"island","planets","deathmatch"}) do
    reset()
    memory.t[reason] = true
    g = group(1, {treb})
    queue[treb], pool = true, {{id=72, type=cannon}}
    recruit()
    assert(#g.units==12 and #g.slots==0 and not taken[72])
    memory.t[reason] = nil
end
for _, era in ipairs({ERA.copper, ERA.atomic_ww1}) do
    reset()
    view.era = era
    g = group(1, {treb})
    queue[treb], pool = true, {{id=72, type=cannon}}
    recruit()
    assert(#g.units==12 and #g.slots==0 and not taken[72])
end
reset()
view.era = ERA.bronze
g = group(1, {treb})
pool = {{id=72, type=cannon}}
blocked = true
recruit()
assert(#g.slots==1 and #g.units==12, "home defense keeps priority")
view.time = 600000
recruit()
assert(#g.slots==0 and #g.units==12 and not taken[72], "expired teams keep the original deadline")
-- A late purchase for this column can extend the four-minute wait.
-- The queue, a missing gun and the original deadline still matter.
reset()
g = group(1, {cat})
g.gun_collect_until = 260000
queue[cat] = true
view.time = 259999
recruit()
assert(#g.slots==1 and cancelled==0)
view.time = 260000
recruit()
assert(#g.slots==0 and cancelled==1)

for _, change in ipairs({
    function() queue[cat]=nil end,
    function() queue[cat], queue[treb]=nil, true end,
    function() g.deadline=view.time end,
    function() g.units[1], g.units[2]=601,602 end,
}) do
    reset()
    g = group(1, {cat})
    view.time, g.gun_collect_until, queue[cat] = 240000, 260000, true
    change()
    recruit()
    assert(#g.slots==0 and cancelled==1)
end

-- A fortified target with a live factory can hold for unpaid siege.
-- Do not keep the army waiting for a destroyed producer or old class.
local factory, obsolete = true, false
function U.class_tech(_, name)
    assert(name == cat)
    return {producible=true, obsolete=obsolete}
end
function U.producers(_, name, built)
    assert(name == cat and built)
    return factory and {{id=77}} or {}
end
for _, tick in ipairs({20000, 1200000}) do
    for _, case in ipairs({"fort", "open", "pair", "lost", "old"}) do
        reset()
        factory, obsolete, view.time = case ~= "lost", case == "old", tick
        g = group(1, {cat,cat}, case == "pair" and 2 or 1)
        g.breach, g.march_size = case ~= "open", 12
        recruit()
        assert(#g.slots == (case == "fort" and 2 or 0), case)
        if case == "fort" then
            view.time = g.deadline
            recruit()
            assert(g.stalled and #g.slots == 0, "cancel the stalled formation")
        end
    end
end
-- Assignment runs before purchasing on the first turn without an alarm.
-- Pausing the payment must preserve an earlier request for a pair.
for _, case in ipairs({"fort", "open", "lost", "new", "ready"}) do
    reset()
    factory, obsolete = case ~= "lost", false
    g = group(1, {cat, cat}, case == "ready" and 2 or 0)
    g.breach, g.march_size = case ~= "open", 12
    local all = require("lib.groups").all(memory.army)
    for _, slot in ipairs(g.slots) do slot.asked = false end
    if case ~= "new" then P.reconcile(view, memory, all, age, false) end
    P.reconcile(view, memory, all, age, true)
    assert(not g.slots[1].asked and memory.um.waiting[cat] == 0, "pause offensive spending")
    local before = orders
    fill(view, memory)
    assert(orders == before, "assignment cannot spend the budget")
    if case == "fort" then
        assert(#g.slots == 2 and g.waited_for_pair, "keep a paused siege request")
        P.reconcile(view, memory, all, age, false)
        assert(g.slots[1].asked and orders == before + 2, "restore both unpaid engines")
    else
        assert(#g.slots == 0, case)
    end
end
-- An upgrade can finish while a column waits. On that turn the old
-- class is obsolete but purchasing has yet to rewrite the slots.
do
    local prior = U.successor
    function U.successor(name)
        if name == cat then return treb end
    end
    function U.class_tech(_, name)
        return {producible=name==treb, obsolete=name==cat}
    end
    function U.producers(_, name, built)
        assert(name == treb and built)
        return factory and {{id=77}} or {}
    end
    for _, case in ipairs({"active", "paused", "lost"}) do
        reset()
        factory = case ~= "lost"
        view.era = ERA.middle
        g = group(1, {cat, cat})
        g.breach, g.march_size = true, 12
        for _, slot in ipairs(g.slots) do
            slot.asked_t, slot.asked = view.time - 5000, case ~= "paused"
        end
        fill(view, memory)
        if factory then
            assert(g.waited_for_pair and #g.slots == 2, "factory can supply the new class")
            assert(g.slots[1].c == cat and orders == 0, "only purchasing may renew the order")
            P.reconcile(view, memory, require("lib.groups").all(memory.army), age, false)
            assert(g.slots[1].c == treb and g.slots[2].c == treb and orders == 2)
        else
            assert(#g.slots == 0, "do not wait for an upgrade without a factory")
        end
    end
    U.successor = prior
end
print("Classic siege release checks passed")
