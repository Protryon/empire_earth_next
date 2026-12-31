-- The granary creates normal or robotic foundations according to technology 15036.
package.path = "data/ai/?.lua;" .. package.path
local T = require("classic_lua.tune")
local C = T.C
local ERA = require("lib.era")
local P = require("classic_lua.purchasing")
local R = require("classic_lua.resource")
local U = require("classic_lua.units")
local B = require("classic_lua.build")
local Civ = require("classic_lua.civ")

local tree = {byId={}, byClass={}}
local plots, requested = {}, {}
local memory = {t={cheats={}, behavior={citizen_percentage_k=450, units_per_granary=1, granary_max=8}, personality={}, planets=true,
                   deathmatch=true, epoch_count=15}}
local view = {epoch=14, era=ERA.space, stock={food=800, wood=200, gold=0, iron=0, stone=0},
              time=61000, population_cap=600, boats=0}
local civ = Civ.state(memory)
civ.first_done, civ.schedule_advance, civ.counts_enabled = true, false, true
civ.next_repair, civ.next_garrison, civ.next_fortress = math.huge, math.huge, math.huge
ai = {}
function ai.techs(query)
    assert(query.id == 15036)
    return {tree.byId[query.id]}
end
function ai.units(query)
    local ids = {}
    if query.type == nil then
        for i = 1, 8 + #plots do ids[i] = i end
        return ids
    end
    for id, plot in ipairs(plots) do
        if plot.type == query.type and (query.built == nil or plot.built == query.built) then
            ids[#ids+1] = id + 8
        end
    end
    return ids
end
function R.class_of() return {} end
function R.unit(id) return id <= 8 and {type=C.citizen} or plots[id-8] end
function U.tree() return tree end
function U.class_tech(_, class)
    if class == C.farm or class == C.robotic_farm then return {epoch=14, available=true} end
end
function U.cost(class)
    if class == C.citizen then return {food=50} end
    return {wood=class == C.granary and 150 or 50}
end
function U.workers() return 60 end
function B.is_queued() return false end
function P.request_building(_, _, class) requested[#requested+1] = class end
function P.spend_income() end
function P.adopt_requests() end
local function step()
    requested = {}
    view.time = view.time + 31000
    civ.advancing = false
    P.forecast(view, memory)
    local farm = civ.farm_type
    -- The worker split runs here. The later building pass must agree.
    P.prepare_age(view, memory, {})
    assert(civ.farm_type == farm)
    civ.advancing = true  -- isolate the counting pass
    P.upkeep(view, memory)
    assert(civ.counts_checked)
    -- The following step records the count check's timestamp.
    view.time = view.time + 1026
    P.upkeep(view, memory)
    assert(#requested <= 1)
    return requested[1]
end

assert(step() == C.granary and civ.farm_type == C.farm)
tree.byId[15036] = {researched=false}
for i=1,8 do plots[i] = {type=C.farm, built=true} end
assert(step() == nil and civ.farm_type == C.farm)
assert(not R.automatic_fields(memory))
tree.byId[15036].researched = true
assert(step() == C.granary and civ.farm_type == C.robotic_farm)
assert(R.automatic_fields(memory))
for i=1,8 do plots[i].type = C.robotic_farm end
assert(step() == nil)
assert(not P.can_wait_for_fields(view, memory))
plots[8].built = false
assert(step() == C.robotic_farm)
plots[8].built = true
assert(step() == nil)

-- The two workforce planners must follow an advance and the subsequent
-- upgrade, including the stock floor applied after splitting demand.
local E = require("classic_lua.econ")
local rm, p = R.state(memory), memory.t.personality
view.town_x, view.stock.food = -1, 0
rm.lists.idle, rm.needs.food, rm.uses_fishing = {1,2,3,4,5,6}, 100, true
p.floor_k, p.surplus, p.low_stock = {food=500,wood=0,stone=0,gold=0,iron=0}, 2000, 50
memory.t.behavior.mining_limit = 6
local function tier(food)
    return {food=food, wood=0, stone=0, gold=0, iron=0}
end
function E.gather_capacity(_, _, r) return r == "food" and 6 or 0 end
view.demand = {tier(100), tier(0), tier(0)}
for _, split in ipairs({true, false}) do
    p.demand_split = split
    for _, done in ipairs({false, true}) do
        tree.byId[15036].researched = done
        P.forecast(view, memory)
        E.update_wanted(view, memory)
        assert(rm.wanted.food == (done and 0 or 6), "staffing must follow the upgrade")
    end
end

-- With automation there is no farm job to create a request. Check
-- the decision from the purchasing pass through the shared budget.
local available, queued = true, false
function U.class_tech(_, class)
    if class == C.granary then return {producible=available} end
end
function B.is_queued(_, class) assert(class == C.granary) return queued end
function P.reserve_share() return 0 end
rm.next_dock_check, rm.next_island_food, rm.settle_enabled = math.huge, math.huge, false
local function prepare(ms)
    civ.advancing, civ.schedule_advance = false, false
    requested = {}
    view.time = ms
    P.prepare_age(view, memory, {})
    P.food_and_mines(view, memory, {})
    assert(#requested <= 1)
    return requested[1]
end

memory.t.deathmatch = false
view.stock.food, view.stock.wood = 0, 149
assert(not prepare(500000) and not view.granary_wood) -- fishing
rm.uses_fishing, available = false, false
assert(not prepare(501000) and not view.granary_wood)
available = true
assert(not prepare(502000) and view.granary_wood == 150)
assert(civ.granary_until == 682000)
local ok, why = P.can_afford(view, memory, {wood=25}, 1, C.house)
assert(not ok and why == "granary")
assert(P.can_afford(view, memory, {iron=0}, 1, C.citizen))
assert(P.can_afford(view, memory, {wood=50}, 1, C.robotic_farm))
assert(not P.can_afford(view, memory, {wood=150}, 1, C.granary))
assert(not prepare(682000) and not view.granary_wood)
assert(not prepare(683000) and not view.granary_wood)
view.stock.food = 750
assert(not prepare(684000) and not civ.granary_until)
view.stock.food, view.stock.wood = 749, 175
assert(prepare(685000) == C.granary and civ.granary_until == 750000)
assert(P.can_afford(view, memory, {wood=150}, 1, C.granary))
assert(P.can_afford(view, memory, {wood=25}, 1, C.house))
assert(not P.can_afford(view, memory, {wood=25}, 2, C.house))
queued = true
assert(not prepare(686000) and view.granary_wood == 150)
assert(not prepare(750000) and not view.granary_wood)
queued = false
plots[8].built = false
assert(not prepare(751000) and not civ.granary_until)
plots[8].type = C.granary
assert(not prepare(752000) and not view.granary_wood)
plots[8].built = true
assert(prepare(753000) == C.granary)
memory.t.deathmatch = true
assert(not prepare(754000) and not view.granary_wood)
memory.t.deathmatch, tree.byId[15036].researched = false, false
P.forecast(view, memory)
assert(not prepare(755000) and not view.granary_wood)
