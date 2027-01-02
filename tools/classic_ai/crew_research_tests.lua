-- First productive upgrades compete for a single payment before training.
package.path = "data/ai/?.lua;" .. package.path
local P = require("classic_lua.purchasing")
local C = require("classic_lua.tune").C
local R = require("classic_lua.resource")
local U = require("classic_lua.units")
local RS = require("classic_lua.research")
local ERA = require("lib.era")

local field, gold, iron = 6070, 4091, 4092
local names = {[field]="wheeled_drawn_plow", [gold]="metal_working_tech", [iron]="hardened_chisel_tech"}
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
        techs[id] = {name=name, id=id, epoch=id == field and 5 or 3, available=true,
                     producible=true, producers={"store"}, plain_producer=true,
                     cost=id == field and {food=100, wood=100} or {food=150, wood=100}}
    end
    memory = {spears={}, t={epoch_count=15, cheats={}, personality={demand_split=true}, behavior={}}}
    view = {time=10000, epoch=5, era=ERA.middle, boats=0, army_count=35,
            stock={food=400, wood=300, stone=0, gold=100, iron=100},
            income={food=400, wood=300, stone=0, gold=100, iron=100}}
    rm, rs = R.state(memory), RS.state(memory)
    rm.lists.gold, rm.lists.iron = ids(gold_workers), ids(iron_workers)
    rs.epoch, rs.candidates = view.epoch, {field, gold, iron}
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

-- Count worked fields for later upgrades. Prioritize metal, then the larger crew.
reset(24,0,0)
techs[field].name = "irrigation"
run()
assert(#paid == 0 and #rs.candidates == 3, "leave Irrigation to its independent standing order")
reset(11,5,5)
run()
assert(#paid == 0 and #rs.candidates == 3)
reset(18,5,6)
run()
assert(#paid == 1 and paid[1] == iron)
reset(24,16,18)
run()
assert(#paid == 1 and paid[1] == iron and rm.needs.food == 150)
run(14999)
assert(#paid == 1)
run(1)
assert(#paid == 2 and paid[2] == gold and rm.needs.wood == 200)
run(15000)
assert(paid[3] == field and #rs.candidates == 0 and rm.needs.wood == 300)

-- A stale or queued technology cannot displace another available one.
for _, why in ipairs({"asked", "changed", "done", "unavailable", "permission"}) do
    reset(12,24,5)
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
assert(#paid == 1 and paid[1] == field and rm.needs.food == 100)

-- A high-ranked metal upgrade cannot block another producer. Keep
-- unpaid work on the list and spend at most one price in a pass.
local original_producers, research = R.of_type, ai.research
for _, why in ipairs({"absent","refused","busy"}) do
    reset(17,23,0)
    techs[gold].producers = {"mine"}
    R.of_type = function(p)
        if p == "mine" then
            if why == "absent" then return {} end
            if why == "busy" then return {17,18} end
            return {17}
        end
        return original_producers(p)
    end
    local read = R.unit
    R.unit = function(id)
        if id == 17 or id == 18 then return {id=id,built=true,action="research"} end
        return read(id)
    end
    ai.research = function(uid, id)
        if uid == 17 then
            assert(id == gold and why == "refused")
            return "refused", "busy", 0
        end
        return research(uid,id)
    end
    run()
    assert(#paid == 1 and paid[1] == field and rm.needs.food == 100, why)
    assert(#rs.candidates == 2 and rs.candidates[1] == gold)
    R.unit, R.of_type, ai.research = read, original_producers, research
end

-- Later upgrades leave enough wood to build granaries and plots.
reset(12,0,0)
view.field_class, view.field_wood, view.granary_wood = C.farm, 250, 250
run()
assert(#paid == 0)
view.granary_wood = nil
run(15000)
assert(#paid == 0)
view.field_wood = nil
run(15000)
assert(#paid == 1 and paid[1] == field)
reset(16,0,0)
view.stock.wood = 99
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

-- Game nine. A fully staffed island kept paying for military training
-- without commissioning either Bronze mining upgrade.
reset(20,18,18)
memory.t.island = true
view.era, view.epoch, rs.epoch = ERA.bronze, 3, 3
memory.civ = {epoch_t=view.time}
rs.candidates = {gold,iron}
assert(not U.hire_for_jobs(memory))
run()
assert(#paid == 1 and rm.needs.food == 150 and rm.needs.wood == 100)
run(5000)
assert(#paid == 2 and paid[1] ~= paid[2] and rm.needs.food == 300 and rm.needs.wood == 200)

reset(20,0,0)
memory.t.island = true
run()
assert(#paid == 1 and paid[1] == field)

for _, why in ipairs({"alert", "stone", "deathmatch", "planets", "robots", "scenario", "other"}) do
    reset(20,0,0)
    if why == "alert" then memory.dispatch = {alert=view.time+1, time=view.time}
    elseif why == "stone" then view.era = ERA.stone
    elseif why == "deathmatch" or why == "planets" then memory.t.island, memory.t[why] = true, true
    elseif why == "robots" then memory.civ = {farm_type=C.robotic_farm}
    elseif why == "scenario" then memory.spears = nil
    else memory.t.personality.demand_split = false end
    run()
    assert(#paid == 0, why)
end
-- Check the new list on arrival even if the previous timer is running.
reset(0,12,12)
rs.epoch, rs.next_crew, rs.candidates = 2, view.time + 12000, {}
view.epoch, view.era, memory.civ = 3, ERA.bronze, {epoch_t=view.time}
local lamp = {name="oil_lamp", id=3055, epoch=2, available=true, producible=true,
              producers={"store"}, plain_producer=true, cost={wood=100, iron=50}}
techs[lamp.id] = lamp
ai.techs = function(q)
    assert(q.epoch == 3)
    return {lamp, techs[gold], techs[iron], {name="irrigation", id=3052, plain_producer=true}}
end
run()
assert(#rs.candidates == 2 and #paid == 1 and paid[1] == gold)
run(4999)
assert(#paid == 1)
run(1)
assert(paid[2] == iron)
run(115000)
assert(paid[3] == lamp.id and rs.next_crew == view.time + 15000)

-- A hunt or forage bonus doesn't help fish, fields or food carriers
-- whose current target is a drop site.
local ordinary = R.unit
for _, target in ipairs({C.forage_bush, "deer", C.fish, C.farm, C.robotic_farm, C.granary, "lost"}) do
    reset(0,0,0)
    rm.lists.food = ids(12)
    techs[gold].name = "fine_flaked_tools"
    R.unit = function(id)
        if id ~= 99 then return {target=99, built=true, action="idle"} end
        if target ~= "lost" then return {id=id, type=target} end
    end
    R.is_animal = function(id) return id == 99 and target == "deer" end
    run()
    assert((#paid == 1) == (target == C.forage_bush or target == "deer"), target)
end
R.unit = ordinary
reset(0,0,0)
techs[gold].name, techs[iron].name = "hand_axe_tech_from_town_center", "hafts_tech"
rm.lists.wood, rm.lists.stone = ids(13), ids(15)
run()
assert(paid[1] == iron)
run(15000)
assert(paid[2] == gold)
-- A full quarry can use Hafts even if no other stone patch is known.
-- Do not reserve it ahead of iron, gold or emergency defense.
for _, count in ipairs({5,6}) do
    reset(0,0,0)
    techs[iron].name, rm.lists.stone = "hafts_tech", ids(count)
    run()
    assert(#paid == (count == 6 and 1 or 0) and view.mining_cost == nil)
end
reset(0,6,0)
techs[iron].name, rm.lists.stone = "hafts_tech", ids(9)
run()
assert(#paid == 1 and paid[1] == gold)
run(15000)
assert(paid[2] == iron)
reset(0,0,0)
techs[iron].name, rm.lists.stone = "windlass_tech", ids(6)
run()
assert(#paid == 0)
local function bronze()
    reset(0,6,0)
    view.epoch, view.era, memory.civ = 3, ERA.bronze, {epoch_t=view.time}
    rs.epoch, rs.candidates = 3, {gold}
    view.stock.wood = 80
end

-- A shortfall can hold the price of one newly unlocked tool,
-- including between reviews. Keep emergency worker recovery open.
bronze()
run()
assert(#paid == 0 and view.mining_cost == techs[gold].cost)
local ok, why = P.can_afford(view, memory, {wood=25}, 1, C.farm)
assert(not ok and why == "mining")
assert(P.can_afford(view, memory, {food=250}, 1, C.citizen))
local workers = U.workers
function U.workers() return 11 end
view.stock.food = 170
assert(P.can_afford(view, memory, {food=50}, 1, C.citizen))
view.stock.food, U.workers = 400, workers
run(4999)
assert(view.mining_cost == techs[gold].cost)
view.stock.wood = 100
run(1)
assert(paid[1] == gold and not view.mining_cost)

bronze()
run()
memory.dispatch = {alert=view.time+10000, time=view.time}
run(1000)
assert(not view.mining_cost and #paid == 0)

bronze()
run()
view.time = view.time + 120000
run()
assert(not view.mining_cost and #paid == 0)

for _, why in ipairs({"gone", "expired", "old", "alert", "obsolete"}) do
    bronze()
    if why == "gone" then producers = {}
    elseif why == "expired" then memory.civ.epoch_t = view.time - 120000
    elseif why == "old" then techs[gold].epoch = 2
    elseif why == "alert" then memory.dispatch = {alert=view.time+1, time=view.time}
    else techs[gold].obsolete = true end
    run()
    assert(not view.mining_cost and #paid == 0, why)
end

-- Outside the initial window a second full crew, a standing guard
-- and enough of both deposits can still protect one purchase.
local function working_mines()
    bronze()
    memory.civ.epoch_t = view.time - 120000
    rm.lists.gold, view.army_count = ids(12), 12
    view.income.food, view.income.wood = 150, 100
end
working_mines()
run()
assert(view.mining_cost == techs[gold].cost and #paid == 0)
run(14999)
assert(view.mining_cost == techs[gold].cost)
view.stock.wood = 100
run(1)
assert(#paid == 1 and paid[1] == gold and not view.mining_cost)
run(1)
assert(not view.mining_cost)

-- A cached price from the first two minutes cannot roll over into a
-- longer hold without a fresh review.
working_mines()
memory.civ.epoch_t = view.time - 119000
run()
assert(view.mining_cost)
run(1000)
assert(not view.mining_cost)
run(4000)
assert(view.mining_cost)

for _, why in ipairs({"food", "wood", "crew", "guard", "advance", "alert", "store", "queued", "paid", "denied"}) do
    working_mines()
    run()
    assert(view.mining_cost)
    if why == "food" then view.income.food = 149
    elseif why == "wood" then view.income.wood = 99
    elseif why == "crew" then rm.lists.gold[12] = nil
    elseif why == "guard" then view.army_count = 11
    elseif why == "advance" then rs.pending = view.epoch + 1
    elseif why == "alert" then memory.dispatch = {alert=view.time+20000, time=view.time}
    elseif why == "store" then producers = {}
    elseif why == "queued" then rs.ids[4][1] = gold
    elseif why == "paid" then techs[gold].researched = true
    elseif why == "denied" then denied[gold] = true end
    run(1)
    assert(not view.mining_cost, why)
    run(15000)
    assert(not view.mining_cost and #paid == 0, why)
end

-- With defenders in place, allow a paid metal tool even under
-- pressure. No savings or lower-priority spending during the alert.
for _, soldiers in ipairs({11,12}) do
    bronze()
    view.stock.wood, view.army_count = 200, soldiers
    memory.dispatch = {alert=view.time+1, time=view.time}
    run()
    assert((#paid == 1) == (soldiers == 12) and not view.mining_cost)
end
print("Classic crew research payment tests passed")
