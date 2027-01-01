-- Replace a destroyed barracks even with an empty recruitment queue.
package.path = "data/ai/?.lua;" .. package.path
local ERA = require("lib.era")
local C = require("classic_lua.tune").C
local R = require("classic_lua.resource")
local U = require("classic_lua.units")
local B = require("classic_lua.build")
local P = require("classic_lua.purchasing")
local view, memory, count, available
ai = {units=function() return {} end}
function U.workers() return 20 end
function U.count(kind) assert(kind == C.barracks) return count end
function U.has_unfinished() return false end
function U.class_tech(_, kind)
    return {producible=available, epoch=kind == C.barracks and 0 or 2}
end
function U.cost(kind)
    if kind == C.citizen then return {food=50} end
    if kind == C.barracks then return {wood=225} end
    return {wood=90}
end
U.ledger_cost = U.cost
function P.reserve_share() return 0 end
local function reset()
    view = {time=3000000,era=ERA.copper,epoch=2,army_count=0,boats=0,
            income={wood=125},stock={food=800,wood=250,gold=0,stone=0,iron=0}}
    memory = {barracks_lost=true, t={personality={demand_split=true},epoch_count=15,cheats={}}}
    count, available = 0, true
    R.begin_step(view)
end
local function plan(defending)
    P.rebuild_barracks(view, memory, defending)
    return B.is_queued(memory, C.barracks)
end

reset()
memory.barracks_lost = nil
assert(not plan(true))
reset()
view.army_count = 8
assert(not plan(false) and plan(true))
assert(plan(true) and #B.state(memory).q[1] == 1)
assert(R.state(memory).needs.wood == 225)
assert(view.rebuild_wood == 225)
assert(P.can_afford(view, memory, {wood=225}, 1, C.barracks))
assert(P.can_afford(view, memory, {wood=25}, 1, C.archery_range))
local ok, why = P.can_afford(view, memory, {wood=25}, 2, C.archery_range)
assert(not ok and why == "barracks")
assert(P.can_afford(view, memory, {food=50}, 1, C.citizen))
assert(not P.can_afford(view, memory, {wood=90}, 1, C.granary))
view.stock.food = 749
assert(P.can_afford(view, memory, {wood=90}, 1, C.granary))

reset()
count = 1
assert(not plan(true) and not memory.barracks_lost and not view.rebuild_wood)
reset()
available = false
assert(not plan(true) and not view.rebuild_wood)
reset()
memory.t.deathmatch = true
assert(not plan(true))
reset()
view.era = ERA.prehistoric
assert(not plan(true))

-- A request can wait in the ledger without a spending veto.
reset()
view.stock.wood, view.income.wood = 20, 0
assert(plan(false) and not view.rebuild_wood)
reset()
view.irrigation_cost = {wood=100}
assert(plan(false) and not view.rebuild_wood)
reset()
view.granary_wood = 90
assert(plan(false) and not view.rebuild_wood)
reset()
view.field_class, view.field_wood, view.stock.food = C.farm, 40, 749
assert(plan(false) and view.field_wood == 40 and not view.rebuild_wood)
view.stock.food = 750
assert(plan(false) and not view.field_class and not view.field_wood and view.rebuild_wood == 225)
print("barracks replacement tests passed")
