-- A completed granary can buy Irrigation before the first farmer arrives.
package.path = "data/ai/?.lua;" .. package.path
local P = require("classic_lua.purchasing")
local R = require("classic_lua.resource")
local RS = require("classic_lua.research")
local U = require("classic_lua.units")
local C = require("classic_lua.tune").C
local ERA = require("lib.era")

local view, memory, rs, t, barns, balance, workers, refused, allowed, orders
local function reset()
    memory = {t={epoch_count=15, cheats={}, personality={}, behavior={}}}
    rs = RS.state(memory)
    view = {time=40000, era=ERA.copper, epoch=2, boats=0}
    t = {id=3052, name="irrigation", epoch=2, producers={"improved", C.granary},
         available=true, cost={food=75, wood=75}, data_cost={food=75, wood=75}}
    barns, balance = {[3]={built=true}}, {food=75, wood=75, stone=0, gold=0, iron=0}
    workers, refused, allowed, orders = 40, false, true, {}
end
local function stock()
    local s = {}
    for k,v in pairs(balance) do s[k] = v end
    return s
end
ai = {
    techs=function(q) assert(q.name == "irrigation") return {t} end,
    tech_allowed=function(id) assert(id == 3052) return allowed end,
    research=function(id, tech)
        assert(tech == 3052 and barns[id].built and allowed)
        orders[#orders+1] = id
        if refused == id then return "failed", "busy", 0 end
        for k, v in pairs(t.cost) do
            assert(balance[k] >= v)
            balance[k] = balance[k] - v
        end
        allowed = false
        return "ok", "none", 1
    end,
    stock=stock,
}
function U.workers() return workers end
function R.of_type(c)
    if c == "improved" then return barns[1] and {1} or {} end
    assert(c == C.granary)
    return {2,3}
end
function R.unit(id) return barns[id] end
local function run(elapsed)
    view.time = view.time + (elapsed or 0)
    view.stock, view.receipts, view.irrigation_cost, view.hold_plots = stock(), {refused=0}, nil, nil
    R.begin_step(view)
    P.irrigate(view, memory)
end

-- No staffing, strategy, surplus, or safety threshold. The exact price
-- can be spent under attack. No new request while research is in flight.
reset()
memory.dispatch = {time=view.time, alert=view.time+5000}
view.field_wood, view.granary_wood = 125, 125
run()
assert(#orders == 1 and orders[1] == 3 and view.stock.food == 0 and view.stock.wood == 0)
assert(view.receipts.research == 1 and R.state(memory).needs.food == 75)
balance.food, balance.wood = 75, 75
run(1000)
assert(#orders == 1 and view.irrigation_cost == nil)
-- The first granary was lost during research. Retry at a replacement.
allowed, barns = true, {[1]={built=true}}
run(1000)
assert(#orders == 2 and orders[2] == 1)
t.researched, allowed = true, true
run(30000)
assert(#orders == 2 and view.irrigation_cost == nil)

-- An older pending request already contributes to demand. Try another
-- producer after a refusal and never add the cost twice.
reset()
rs.ids[3] = {999, t.id, 998}
P.add_costs(memory, t.data_cost, 1)
barns[2], refused = {built=true}, 2
t.cost = {food=60, wood=61}
run()
assert(#orders == 2 and orders[1] == 2 and orders[2] == 3 and view.receipts.refused == 1)
assert(view.stock.food == 15 and view.stock.wood == 14)
assert(#rs.ids[3] == 2 and rs.ids[3][2] == 998 and R.state(memory).needs.food == 75)

for _, mode in ipairs({"early","missing","denied","done","obsolete","locked","unavailable","refused"}) do
    reset()
    if mode == "early" then view.era = ERA.stone
    elseif mode == "missing" then t = nil
    elseif mode == "denied" then allowed = false
    elseif mode == "done" then t.researched = true
    elseif mode == "obsolete" then t.obsolete = true
    elseif mode == "locked" then t.available = false
    elseif mode == "unavailable" then barns = {}
    else refused = 3 end
    run()
    assert(#orders == (mode == "refused" and 1 or 0), mode)
    assert(not view.irrigation_cost and R.state(memory).needs.wood == 0 and balance.wood == 75, mode)
end

-- An abandoned foundation cannot retain a permanent spending hold.
reset()
barns[3].built = false
run()
assert(view.irrigation_cost and #orders == 0)
run(90000)
assert(not view.irrigation_cost and #orders == 0)
barns[3].built, balance.wood = true, 74
run(1)
assert(view.irrigation_cost and view.hold_plots and #orders == 0)
local ok, why = P.can_afford(view, memory, {food=50}, 1, C.citizen)
assert(not ok and why == "irrigation")
workers = 11
assert(P.can_afford(view, memory, {food=50}, 1, C.citizen))
balance.wood = 75
run(1)
assert(#orders == 1 and not view.irrigation_cost)

-- Only a fresh plot can compete for wood. Work already paid for is
-- still subject to ordinary dispatch checks.
reset()
balance.wood = 60
memory.dispatch = {}
barns[4] = {type=C.farm, hp=1, built=false}
function R.crew_clear() return false end
ai.repair = function() error("dispatch should have rejected this order") end
local function plot()
    local _, reason = P.send_crew(view, memory, {99}, ai.repair, 4)
    return reason
end
run()
assert(plot() == "irrigation")
barns[4].hp = 2
assert(plot() == "unsafe_dispatch")
barns[4].hp, balance.food = 1, 74
run(1000)
assert(plot() == "unsafe_dispatch")
balance.food = 75
run(89000)
assert(plot() == "unsafe_dispatch")

-- An unpaid age order cannot start saving for anything else. Once
-- admitted the combined hold uses each live price and never stops
-- construction of the first granary.
reset()
memory.spears, memory.t.personality.demand_split = {}, true
view.epoch, view.era = 1, ERA.stone
rs.started, rs.next_time, rs.epoch, rs.ids[2] = true, 900000, 1, {2}
t.cost = {food=57, wood=64}
barns[9] = {built=true}
function R.of_type(c)
    if c == C.town_center then return {9} end
    if c == C.granary and barns[3] then return {3} end
    return {}
end
function U.cost(class)
    if class == C.university then return {wood=130, stone=50} end
    assert(class == C.granary)
    return {wood=100}
end
ai.epoch = function(id) assert(id == 2) return {available=true, cost={food=50}} end
ai.research = function(id, tech)
    assert(id == 9 and tech == 2)
    if refused then return "failed", "busy", 0 end
    balance.food = balance.food - 50
    return "ok", "none", 1
end
refused = true
run()
P.research(view, memory)
assert(not rs.farm_budget)
refused = false
P.research(view, memory)
assert(balance.food == 25)
balance.wood = 140
run(1)
assert(view.irrigation_cost.food == 57 and view.irrigation_cost.wood == 164)
assert(P.can_afford(view, memory, {wood=100}, 1, C.granary))
-- Both budgets are active at Copper. The first granary can spend
-- the reserved wood. A second granary must leave the university fund.
view.epoch, view.era, view.threat_strength = 2, ERA.copper, 0
memory.spears.university_until = view.time + 300000
barns[3] = nil
run()
assert(P.can_afford(view, memory, {wood=100}, 1, C.granary))
run(180000)
assert(not view.irrigation_cost and not rs.farm_budget)
local allowed, reason = P.can_afford(view, memory, {wood=100}, 1, C.granary)
assert(not allowed and reason == "opening_materials")
print("Classic first granary research tests passed")
