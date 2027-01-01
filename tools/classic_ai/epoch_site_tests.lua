-- Keep a paid first dock when there is no second qualifying site.
package.path = "data/ai/?.lua;" .. package.path
local ERA = require("lib.era")
local C = require("classic_lua.tune").C
local R = require("classic_lua.resource")
local U = require("classic_lua.units")
local B = require("classic_lua.build")
local P = require("classic_lua.purchasing")
local CIV = require("classic_lua.civ")
local fort = "b_fortress"
local view, memory, civ, docks, inland, spent, busy, no_builder, credits, started, advances, obsolete
ai = {keys=function() return {} end, memory=function() return {} end}
function ai.epoch(id) return {id=id, required_sol=2, current_sol=credits, cost={food=2000}} end
function ai.techs()
    local function tech(id, class)
        return {id=id, makes=class, producers={C.citizen}, counts_toward_epoch=true, researched=true,
                producible=true, cost=U.cost(class)}
    end
    return {tech(2023, C.dock), tech(3072, fort)}
end
function ai.units(q) return q.type == C.dock and docks == 0 and {9} or {} end
function ai.used() return busy and 800 or 0, 1000 end
function ai.build(ids, class)
    assert(ids[1] == 23)
    started[#started+1] = class
    if class == C.dock then docks = docks - 1 end
    return "ok"
end
function U.class_tech(_, kind)
    return {producible=true, obsolete=obsolete, epoch=kind == C.dock and 1 or 2}
end
function U.cost(kind) return {wood=kind == C.dock and 100 or 250} end
U.ledger_cost = U.cost
function U.has_unfinished() return false end
function U.workers() return 50 end
function B.available_citizens_now() return {{id=23}} end
function B.find_builder() if not no_builder then return B.available_citizens()[1] end end
function B.find_site(_, _, class)
    if class == C.dock and docks > 0 then return 12, 40 end
    if class == fort and inland then return 50, 24 end
end
function R.site_budget_spent() return spent end
function R.of_type(kind) return kind == C.town_center and {30} or {} end
function P.can_afford() return true end
function P.drop_units() end
function P.drop_buildings() end
function P.request_research(_, _, id)
    assert(id == view.epoch + 1 and credits == 2)
    advances = advances + 1
end
local function start()
    view = {time=9000000, era=ERA.bronze, epoch=3, town_x=52, town_y=24, enemies={{epoch=4}},
            stock={food=100, wood=500, stone=0, gold=0, iron=0}, army_count=30, boats=0}
    memory = {spears={},t={epoch_count=15, epoch_end=12, personality={demand_split=true}, behavior={}, cheats={}}}
    civ = CIV.state(memory)
    civ.next_garrison, civ.next_repair, civ.next_fortress = 10000000, 10000000, 10000000
    docks, inland, spent, busy, no_builder, credits, started, advances, obsolete = 1, false, false, false, false, 0, {}, 0, false
    R.begin_step(view)
end
local function step(review)
    view.time = view.time+4000
    R.begin_step(view)
    if review == nil then
        P.construct(view, memory)
    else
        civ.counts_checked = review
        P.upkeep(view, memory)
    end
    return R.state(memory).needs.wood
end

start()
assert(step(true) == 200 and civ.sol_requested)
assert(step() == 100 and started[1] == C.dock)
spent = true
assert(step() == 100 and civ.sol_requested)
spent, busy = false, true
assert(step() == 100 and civ.sol_requested)
busy = false
assert(step() == 100 and civ.sol_requested)
assert(step() == 0 and not civ.sol_requested and civ.retry_sol and civ.sol_after == 2023)
assert(step(true) == 0 and civ.retry_sol)
inland = true
assert(step(false) == 0)
-- Nothing has finished yet. Reserve just one replacement.
assert(step(true) == 250 and civ.sol_requested and not civ.retry_sol)
assert(step() == 0 and started[2] == fort)
credits = 1
assert(step(true) == 0 and advances == 0)
credits = 2
step(true)
assert(advances == 1 and not civ.replace_sol and not civ.sol_requested)

-- An ordinary dock keeps its place even when there is no site.
start()
P.request_building(view, memory, C.dock)
docks = 0
assert(step() == 100 and not civ.retry_sol)
-- An obsolete request and an existing port without a builder are
-- both removed by the queue. Stop counting them toward advancement.
start()
credits = 1
assert(step(true) == 100)
obsolete = true
assert(step() == 0 and civ.retry_sol)
start()
credits = 1
assert(step(true) == 100)
no_builder = true
local units = ai.units
function ai.units(q) return q.type == C.dock and {9} or {} end
assert(step() == 0 and civ.retry_sol)
ai.units = units
-- A different building can meet the requirement before this retry.
credits = 2
step(true)
assert(advances == 1 and not civ.replace_sol and not civ.retry_sol)
-- Old requests must never open a slot for the next age.
start()
credits = 1
assert(step(true) == 100)
view.epoch, obsolete = 4, true
assert(step() == 0 and not civ.retry_sol)

-- If both planned orders are lost while someone finishes a third
-- building, the engine's remaining count bounds the replacements.
start()
assert(step(true) == 200)
docks = 0
assert(step() == 200 and not civ.replace_sol)
assert(step() == 100 and civ.replace_sol == 1)
assert(step() == 0 and civ.replace_sol == 2)
credits, inland = 1, true
assert(step(true) == 250 and civ.sol_requested)
assert(step() == 0 and #started == 1)

-- An incomplete search does not establish that a site is gone. If a
-- building fits again, keep that class and do not reopen the order.
start()
credits = 1
assert(step(true) == 100)
docks = 0
assert(step() == 100 and not civ.retry_sol)
docks = 1
assert(step() == 0 and not civ.retry_sol and started[1] == C.dock)

-- 63232. Rejecting a port can take most of a turn without using
-- a placement probe. Resume at the untested fortress on the next
-- review, even if the port is cheap enough to dominate the search.
local find = B.find_site
local visited = {}
function B.find_site(v, m, class)
    visited[#visited+1] = class
    busy = true
    return find(v, m, class)
end
start()
credits, docks, inland = 1, 0, true
assert(step(true) == 0 and civ.retry_sol and civ.sol_after == 2023)
assert(#visited == 1 and visited[1] == C.dock)
busy = false
assert(step(true) == 250 and civ.sol_requested and not civ.retry_sol)
assert(#visited == 2 and visited[2] == fort)
-- A turn that starts short must still include the first candidate
-- on the next complete review.
start()
visited, credits, busy = {}, 1, true
assert(step(true) == 0 and civ.retry_sol and #visited == 0)
busy = false
assert(step(true) == 100 and civ.sol_requested)
assert(#visited == 1 and visited[1] == C.dock)
B.find_site = find

-- 61714. Losing a stalled foundation starts another construction
-- request at full cost. The order still belongs to this advance.
local original_build, original_units = ai.build, ai.units
local sites, stalled
function ai.keys(map)
    local keys = {}
    for key in pairs(map) do keys[#keys+1] = key end
    table.sort(keys)
    return keys
end
function ai.build(ids, class)
    original_build(ids, class)
    local id = 400 + #started
    sites[id] = {id=id, player=1, type=class, hp=1, built=false, x=12, y=40}
    return "ok", "none", 1, id
end
function ai.unit(id) return sites[id] end
function ai.units(q)
    if q.category == "citizen" and stalled then return {23} end
    return original_units(q)
end
function ai.get() return {stalled={true}, target={stalled}} end
function ai.move(ids, x, y)
    assert(ids[1] == 23 and x == view.town_x and y == view.town_y)
    return "ok", "none", 1
end
function ai.delete(ids)
    assert(stalled and ids[1] == stalled)
    sites[stalled], stalled = nil, nil
    return "ok"
end
local function foundation()
    start()
    sites, memory.me, credits = {}, 1, 1
    assert(step(true) == 100 and step() == 0)
    assert(memory.bm.credits[401].for_advance == 4)
end
foundation()
stalled = 401
assert(step() == 100 and not civ.retry_sol)
assert(step() == 0 and civ.replace_sol == 1)
inland = true
assert(step(true) == 250 and step() == 0)
assert(started[2] == fort)
-- A foundation destroyed while unfinished has already left the
-- construction ledger. Do not remove its cost again.
foundation()
sites[401] = nil
assert(step() == 0 and civ.replace_sol == 1)
assert(step() == 0 and civ.replace_sol == 1 and not memory.bm.credits)
foundation()
sites[401].built = true
assert(step() == 0 and not memory.bm.credits)
sites[401] = nil
assert(step() == 0 and not civ.retry_sol)
foundation()
view.epoch, sites[401] = 4, nil
assert(step() == 0 and not civ.retry_sol and not memory.bm.credits)
ai.build, ai.units = original_build, original_units

-- A second temple would be discarded by construction. Find another
-- building on the next review instead of ordering it again.
start()
local techs = ai.techs
function ai.techs()
    local list = techs()
    list[1].makes = C.temple
    return list
end
local find_site = B.find_site
function B.find_site(v, m, kind)
    if kind == C.temple then return 30, 26 end
    return find_site(v, m, kind)
end
function P.temple_needed() return false end
credits = 1
assert(step(true) == 250)
assert(step() == 0 and civ.retry_sol)
assert(step(true) == 0 and civ.retry_sol)
inland = true
assert(step(true) == 250 and civ.sol_requested)
assert(step() == 0 and started[1] == fort)
print("Classic age requirement order and replacement checks passed")
