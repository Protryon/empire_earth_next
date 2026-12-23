-- Verify the two Bronze trials independently. Never load a patched opponent.
package.path = "data/ai/?.lua;" .. package.path
local U = dofile(assert(arg[1]))
local A = require("classic_lua.army")
local R = require("classic_lua.resource")
local C = require("classic_lua.tune").C
local ERA = require("lib.era")
local alt = arg[2] == "standin"
assert(alt or arg[2] == "landguard")
local function find(fn, key)
    for i = 1, math.huge do
        local name, value = debug.getupvalue(fn, i)
        assert(name, key)
        if name == key then return value end
    end
end
local decide = find(U.update, alt and "substitute" or "relief")
local unit, waiting, accept, workers, hold, busy
local names = {[1]="frigate", [2]="pike", [3]="sling", [4]="bow", [5]="samson"}
local costs = {sling={food=15, gold=20}, bow={wood=15, gold=20}, pike={food=30, iron=30}, samson={wood=1}}
local tree = {byId={}}
for id, name in pairs(names) do tree.byId[id] = {id=id, makes=name} end
local function list(key)
    return key and {key} or {}
end
local receipts = {}
local original = print
print = function(msg) receipts[#receipts+1] = msg end
ai = {
    units = function() return {8} end,
    get = function() return {producing=list(unit), queued={list(waiting)}} end,
    techs = function(q) return {{producible=true, affordable=q.id ~= 2 or not alt or accept}} end,
    train = function(k, c, n)
        assert(k == 40 and n == 1 and not busy)
        receipts[#receipts+1] = c
        return "ok"
    end,
}
A.favorite_land_ok = function(c) return c ~= "samson" end
R.class_of = function(c)
    if c == "frigate" then return {domain="sea", category="ship", attack=3} end
    return {domain="land", category="soldier", attack=2}
end
R.touch = function() end
U.tree = function() return tree end
U.class_tech = function(_, c)
    for id, name in pairs(names) do if name == c then return {id=id} end end
end
U.cost = function(c) return c == C.citizen and {food=50} or assert(costs[c]) end
U.workers = function() return workers end
U.producers = function() return {{id=40, queue=busy and 1 or 0}} end
U.reserve_share = function() return 1000, {iron=250, gold=1500} end
U.can_afford = function(_, _, _, _, c, _, estimate)
    assert(estimate or not alt)
    return alt and (c ~= "pike" or accept) and not hold
end

local function test(change, wanted)
    local view = {army_count=0, army_strength=3, threat_strength=50, era=ERA.bronze, epoch=3,
        stock={food=200, wood=100, iron=220, gold=120, stone=0},
        income={food=90, wood=10, iron=80, gold=0, stone=0}, costs={}}
    for _, name in ipairs({"sling", "samson", "bow", "pike"}) do
        view.costs[#view.costs+1] = {type=name, military=true}
    end
    local mem = {civ={advancing=true}, t={epoch_count=15, personality={demand_split=true}}}
    local um = U.state(mem)
    um.req[2][1], um.waiting.pike = {class="pike", n=2}, 2
    unit, waiting, accept, workers, hold, busy = 1, nil, false, 12, false, false
    receipts = {}
    if change then change(view, um, mem) end
    decide(view, mem, um)
    assert(receipts[1] == wanted, tostring(receipts[1]) .. " expected " .. tostring(wanted))
    if wanted then
        local tag = alt and "guard.other" or "guard.land"
        assert(receipts[#receipts]:find(tag, 1, true))
        assert(um.waiting.pike == (alt and 2 or 1) and um.req[2][1].n == um.waiting.pike)
    end
end
local wanted = alt and "bow" or "pike"
test(nil, wanted)
test(function() unit = 2 end)
test(function() waiting = 2 end)
test(function() busy = true end)
test(function() workers = 11 end)
test(function(v) v.era = ERA.copper end)
test(function(v) v.era = ERA.dark end)
test(function(v) v.army_count = alt and 4 or 8 end)
test(function(v) v.army_strength = 50 end)
test(function(v) v.stock.food = 90 end)
test(function(_, um) um.req[2] = {} end)
test(function(_, _, m) m.t.island = true end)
if alt then
    test(function() accept = true end)
    test(function() hold = true end)
    test(function(v) v.costs = {{type="samson", military=true}} end)
    test(function() unit = nil end, wanted)
else
    test(function(v) v.income.iron = 59 end)
    test(function(_, _, m) m.civ.advancing = false end)
end
original("ok", arg[2])
