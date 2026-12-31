-- A siege order can protect one factory payment until a foundation exists.
package.path = "data/ai/?.lua;" .. package.path
local C = require("classic_lua.tune").C
local ERA = require("lib.era")
local siege = require("lib.tactics").SIEGE
local B = require("classic_lua.build")
local U = require("classic_lua.units")
local P = require("classic_lua.purchasing")

local view, memory, group, price, available, owned, defending
local cat = "gun_siege04_catapult"
ai = {}
function ai.units(filter)
    assert(filter.type == C.siege_factory and filter.limit == 1 and not filter.built)
    return owned
end
function U.workers() return 44 end
function U.cost(class)
    assert(class == C.siege_factory)
    return {wood=price}
end
function U.class_tech(_, class)
    assert(class == C.siege_factory)
    return available
end

local function reset()
    view = {stock={food=400, wood=250, gold=240, stone=100, iron=210},
            income={wood=200}, era=ERA.bronze, army_count=16, threat_strength=0}
    memory = {t={personality={demand_split=true}, epoch_count=15, cheats={}}}
    B.state(memory).q[4] = {{class=C.siege_factory}}
    group = {id=34, role="army", phase="wait", mission=2, march_size=30,
             slots={{c="inf04_phalanx"}, {c=cat}}}
    price, available, owned, defending = 200, {producible=true}, {}, false
end
local function budget()
    return P.factory_budget(view, memory, {{role="raid"}, group}, siege, defending)
end

reset()
view.factory_budget = assert(budget())
assert(view.factory_budget.wood == price and view.factory_budget.group == group)
assert(P.can_afford(view, memory, {wood=25}, 2, "archer"))
assert(P.can_afford(view, memory, {gold=240}, 1, "horse"))
assert(P.can_afford(view, memory, {wood=250}, 1, nil, true))
for _, class in ipairs({C.siege_factory, C.farm, C.granary, C.settlement, C.citizen, C.female_citizen}) do
    assert(P.can_afford(view, memory, {wood=200}, 1, class), class)
end
local ok, why = P.can_afford(view, memory, {wood=251}, 1, C.siege_factory)
assert(not ok and why == "wood" and not group.saved_wood)
local log, report = {}, print
print = function(msg) log[#log+1] = msg end
for _ = 1, 2 do
    ok, why = P.can_afford(view, memory, {wood=25}, 3, "archer")
    assert(not ok and why == "factory")
end
print = report
assert(group.saved_wood and #log == 1 and log[1]:find("factory.save id=34") and log[1]:find("use=75"))
assert(view.stock.wood == 250)
view.stock.wood = 175
assert(P.can_afford(view, memory, {food=50}, 1, C.citizen))
assert(not P.can_afford(view, memory, {wood=1}, 1))
owned = {{built=false}}
view.factory_budget = budget()
assert(not view.factory_budget and P.can_afford(view, memory, {wood=175}, 1, "archer"))

reset()
price, view.income.wood, view.era = 150, 150, ERA.industrial
assert(budget().wood == 150, "use the player's actual price")
for _, change in ipairs({
    function() view.era = ERA.copper end,
    function() view.era = ERA.atomic_ww1 end,
    function() defending = true end,
    function() view.threat_strength = 1 end,
    function() view.army_count = 15 end,
    function() memory.t.deathmatch = true end,
    function() memory.t.island = true end,
    function() memory.t.planets = true end,
    function() memory.t.personality.demand_split = false end,
    function() group.role = "raid" end,
    function() group.phase = "fight" end,
    function() group.mission = 1 end,
    function() group.march_size = nil end,
    function() group.sea = true end,
    function() group.air = true end,
    function() group.spaceship = true end,
    function() group.slots[2] = nil end,
    function() B.state(memory).q[4] = {} end,
    function() owned = {{built=true}} end,
    function() available = nil end,
    function() available.producible = false end,
    function() available.obsolete = true end,
    function() price = 0 end,
    function() view.income.wood = 199 end,
}) do
    reset()
    change()
    assert(budget() == nil)
end
print("factory budget ok")
