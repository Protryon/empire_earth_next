-- Run from the repository root with the pilot units.lua and policy name.
package.path = "data/ai/?.lua;" .. package.path
local ERA = require("lib.era")
local T = require("classic_lua.tune")
local R = require("classic_lua.resource")
local U = dofile(assert(arg[1]))
local policy = assert(arg[2])
assert(policy == "recruit" or policy == "measured" or policy == "eight" or policy == "pressure")
local function upvalue(fn, wanted)
    for i = 1, math.huge do
        local name, value = debug.getupvalue(fn, i)
        assert(name, wanted)
        if name == wanted then return value end
    end
end
local reinforce = upvalue(U.update, "reinforce")
local relief = upvalue(U.update, "relief")
local view, memory, um, goal, cost, paid, ordered, failed, busy, share, workers
local function fresh()
    view = {era=ERA.bronze, epoch=3, army_count=17, threat_strength=0, army_strength=100,
        stock={food=800, wood=120, stone=0, gold=400, iron=250},
        income={food=200, wood=20, stone=0, gold=110, iron=100}}
    if policy == "eight" then view.army_count = 7 end
    if policy == "pressure" then view.threat_strength = 101 end
    goal = {food=1200, gold=1200, iron=1350}
    cost = {food=60, gold=50}
    um = {waiting={horse=2}, req={{}, {{class="horse", n=2}}, {}, {}}}
    memory = {um=um, civ={advancing=true}, t={personality={demand_split=true}}}
    paid, ordered, failed, busy, share, workers = 0, 0, false, 0, 1000, 70
end
U.reserve_share = function() return share, goal end
U.military_in_production_now = function() return paid end
U.workers = function() return workers end
U.class_tech = function() return {id=3020} end
U.cost = function(c) return c == T.C.citizen and {food=50} or cost end
U.can_afford = function() return false end
U.producers = function() return {{id=20, queue=busy}} end
R.class_of = function() return {category="soldier",domain="land"} end
R.touch = function(id) assert(id == 20) end
package.loaded["classic_lua.army"] = {favorite_land_ok=function(c) return c == "horse" end}
ai = {
    techs=function(t) assert(t.id == 3020) return {{producible=true,affordable=true}} end,
    train=function(id,c,n)
        assert(id == 20 and c == "horse" and n == 1)
        ordered = ordered + 1
        if failed then return "no" end
        paid = paid + 1
        return "ok"
    end,
}
local function check(n)
    local before = paid
    reinforce(view, memory, um)
    assert(paid == before + n)
    assert(um.waiting.horse == 2 - paid)
    local q = um.req[2][1]
    if paid == 2 then assert(not q) else assert(q.n == 2 - paid) end
end

fresh()
check(1)
check(0)
assert(ordered == 1)
if policy == "eight" then
    fresh()
    view.army_count, view.threat_strength = 8, 500
    check(0)
elseif policy == "pressure" then
    fresh()
    view.army_count, view.threat_strength = 0, 100
    check(0)
    view.threat_strength = 101
    check(1)
end
fresh()
um.req[1] = {{class="siege", n=1}}
check(1)
assert(um.req[1][1].n == 1)
fresh()
failed = true
check(0)
assert(ordered == 1)
fresh()
busy = 1
check(0)
assert(ordered == 0)
fresh()
um.req[2][1].n, um.waiting.horse = 1, 1
reinforce(view, memory, um)
assert(#um.req[2] == 0 and paid == 1 and um.waiting.horse == 0)
-- Exactly the old bottleneck is permitted. Exceeding it by one fails.
fresh()
goal.gold = 1560
check(1)
fresh()
goal.gold = 1561
check(0)
fresh()
cost = {iron=1}
check(0)
fresh()
view.income.gold = 0
check(0)
fresh()
view.income.iron = 0
check(0)
fresh()
cost.gold = 56
check(policy == "measured" and 0 or 1)
fresh()
cost.gold = 55
check(1)
fresh()
view.stock.food = 159
check(0)
fresh()
view.stock.food = 160
check(1)
fresh()
goal = {gold=450}
check(0)
fresh()
goal = {food=799}
check(0)
fresh()
cost = {wood=60}
check(0)
fresh()
cost.wood = 121
check(0)
fresh()
workers = 11
check(0)
fresh()
share = 999
check(0)
fresh()
memory.civ.advancing = false
check(0)
for _, flag in ipairs({"deathmatch","island","planets"}) do
    fresh()
    memory.t[flag] = true
    check(0)
end
for _, era in ipairs({ERA.copper,ERA.middle,ERA.renaissance}) do
    fresh()
    view.era = era
    check(era == ERA.middle and 1 or 0)
end
-- Existing emergency purchase takes precedence, even with a spare slot.
fresh()
view.army_count, view.threat_strength = 5, 500
view.stock.food, view.stock.gold = 1190, 1160
relief(view, memory, um)
assert(paid == 1)
check(0)
assert(ordered == 1)
print("reinforcement checks passed for " .. policy)
