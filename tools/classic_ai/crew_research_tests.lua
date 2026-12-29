-- First productive upgrades compete for a single payment before training.
package.path = "data/ai/?.lua;" .. package.path
local P = require("classic_lua.purchasing")
local C = require("classic_lua.tune").C
local R = require("classic_lua.resource")
local U = require("classic_lua.units")
local RS = require("classic_lua.research")
local ERA = require("lib.era")

local field, gold, iron = 3052, 4091, 4092
local names = {[field]="irrigation", [gold]="metal_working_tech", [iron]="hardened_chisel_tech"}
local techs, denied, paid, refused, plots, staffed, producers, goal
local view, memory, rm, rs
local function ids(n)
    local all = {}
    for i = 1, n do all[i] = i end
    return all
end
local function reset(farms, gold_workers, iron_workers)
    techs, denied, paid, refused, goal = {}, {}, {}, false, nil
    producers, plots, staffed = {11}, ids(32), farms
    for id, name in pairs(names) do
        techs[id] = {name=name, id=id, epoch=id == field and 2 or 3, available=true,
                     producible=true, producers={"store"}, plain_producer=true,
                     cost=id == field and {food=75, wood=75} or {food=150, wood=100}}
    end
    memory = {spears={}, t={epoch_count=15, cheats={}, personality={demand_split=true}, behavior={}}}
    view = {time=10000, epoch=3, era=ERA.bronze, boats=0, army_count=35,
            stock={food=400, wood=300, stone=0, gold=100, iron=100},
            income={food=400, wood=300, stone=0, gold=100, iron=100}}
    rm, rs = R.state(memory), RS.state(memory)
    rm.lists.gold, rm.lists.iron = ids(gold_workers), ids(iron_workers)
    rs.candidates = {field, gold, iron}
end
function U.tree() return {byId=techs} end
function U.workers() return 112 end
function R.of_type(p) assert(p == "store") return producers end
function R.unit(id) return {id=id, built=true, action="idle"} end
function R.gatherers(id) return id <= staffed and 1 or 0 end
function P.reserve_share()
    if goal then return 1000, goal end
    return 0, nil
end
ai = {
    units=function(q) assert(q.type == C.farm and q.built) return plots end,
    tech_allowed=function(id) return not denied[id] end,
    research=function(uid, id)
        assert(uid == 11 and not denied[id])
        if refused then return "refused", "busy", 0 end
        denied[id] = true
        paid[#paid+1] = id
        return "ok", "none", 1
    end,
}
local function run(after)
    view.time = view.time + (after or 0)
    R.begin_step(view)
    P.improve_crews(view, memory)
end

-- Empty plots never qualify. Prefer the largest employed crew.
reset(11,11,11)
run()
assert(#paid == 0 and #rs.candidates == 3)
reset(12,16,18)
run()
assert(#paid == 1 and paid[1] == iron and rm.needs.food == 150)
run(14999)
assert(#paid == 1)
run(1)
assert(#paid == 2 and paid[2] == gold and rm.needs.wood == 200)
run(15000)
assert(paid[3] == field and #rs.candidates == 0 and rm.needs.wood == 275)

-- A stale or queued technology cannot displace another available one.
for _, why in ipairs({"asked", "changed", "done", "unavailable", "permission"}) do
    reset(12,24,8)
    if why == "asked" then rs.ids[4] = {gold}
    elseif why == "changed" then techs[gold].name = "unrelated"
    elseif why == "done" then techs[gold].researched = true
    elseif why == "unavailable" then techs[gold].available = false
    else denied[gold] = true end
    run()
    assert(#paid == 1 and paid[1] == field and #rs.candidates == 2, why)
end

-- No debit or queue mutation until the producer accepts the order.
reset(12,0,0)
producers = {}
run()
producers, refused = {11}, true
run(15000)
assert(#paid == 0 and rm.needs.food == 0 and #rs.candidates == 3)
refused = false
run(15000)
assert(#paid == 1 and paid[1] == field and rm.needs.food == 75)

-- A farm expansion may wait for Irrigation. Keep the first granary.
reset(12,18,0)
view.epoch, view.era = 2, ERA.copper
view.field_class, view.field_wood, view.granary_wood = C.farm, 250, 250
run()
assert(#paid == 0)
view.granary_wood = nil
run(15000)
assert(#paid == 1 and paid[1] == field)
reset(16,0,0)
view.stock.wood = 74
run()
assert(#paid == 0)

-- Gold is two minutes away. Recover spent food with a minute to spare.
for _, why in ipairs({"ready", "soon", "slow", "food"}) do
    reset(0,12,0)
    goal = {food=400, gold=300}
    if why == "soon" then goal.gold = 298
    elseif why == "slow" then view.income.food = 299
    elseif why == "food" then goal.food = 730 end
    run()
    assert((#paid == 1) == (why == "ready"), why)
end

for _, why in ipairs({"alert", "stone", "island", "robots", "scenario", "other"}) do
    reset(20,0,0)
    if why == "alert" then memory.dispatch = {alert=view.time+1, time=view.time}
    elseif why == "stone" then view.era = ERA.stone
    elseif why == "island" then memory.t.island = true
    elseif why == "robots" then memory.civ = {farm_type=C.robotic_farm}
    elseif why == "scenario" then memory.spears = nil
    else memory.t.personality.demand_split = false end
    run()
    assert(#paid == 0, why)
end
print("Classic crew research payment tests passed")
