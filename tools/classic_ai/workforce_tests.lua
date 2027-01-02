-- Run at the checkout root with the optional directory of a trial's Classic Lua modules.
package.path = "data/ai/?.lua;" .. package.path
local ERA = require("lib.era")
local root = "data/ai/classic_lua/"
local src = arg[1] and arg[1] .. "/" or root
local T = dofile(root .. "tune.lua")
package.loaded["classic_lua.tune"] = T
local R = dofile(src .. "resource.lua")
package.loaded["classic_lua.resource"] = R
local U = dofile(src .. "units.lua")
package.loaded["classic_lua.units"] = U
local E = dofile(src .. "econ.lua")
package.loaded["classic_lua.econ"] = E
local P = require("classic_lua.purchasing")
local C = T.C
local view = {epoch=3, era=ERA.bronze, army_count=0, boats=5, time=5000, stock={wood=1000},
              population_cap=540, town_x=50, town_y=50}
local memory = {t={epoch_count=ERA.space + 1, behavior={citizen_percentage_k=450, mining_limit=6},
                   personality={demand_split=true, wood_slots=15, surplus=1000, max_citizen_share_k=700}}}
local rm = R.state(memory)
rm.centres = {{active=true, u={1, 2, 3, 4, 5, 6}}, {active=false, u={7}}}
rm.mines = {8, 9}
local workers = {[1]=3, [2]=6, [3]=2, [13]=1}
local farms, trees = {10, 11, 12, 13}, {20}
local objects = {}
local function place(id, kind, x, y)
    objects[id] = {id=id, kind=kind, amount=100, type=kind, x=x, y=y}
end
place(1, "iron", 52, 47)
place(2, "gold", 58, 56)
place(3, "gold", 63, 55)
place(4, "stone", 30, 31)
place(5, "food", 34, 33)
place(6, "iron", 28, 32)
place(7, "iron", 39, 35)
place(8, "food", 44, 55)
place(9, "food", 125, 65)
place(20, "wood", 47, 49)
for _, id in ipairs(farms) do
    place(id, C.farm, 50 + id, 57)
    objects[id].built = id ~= 11
end
objects[6].amount = 0
local danger = {[62]=true, [63]=true}
ai = {
    get = dofile("tools/classic_ai/unit_columns.lua"),
    units=function(q) assert(q.type == C.farm) return farms end,
    resources=function(q) assert(q.kind == "wood") return trees end,
    unit=function(id) return objects[id] end,
    gatherers=function() return {table.unpack(workers, 1, 13)} end,
    reach=function(_, _, x) return x ~= 30 end,
    enemy_near=function(x) return danger[x] end,
}
R.sees_all = true
local function target()
    R.begin_step(view)
    return P.wanted_citizens(view, memory)
end
-- Three productive patches, two remaining workers on a threatened fourth,
-- two usable fields (one occupied), one animal, fifteen forest jobs.
local jobs = 3 * 6 + 2 + 2 + 1 + 15
local spare = 12
assert(target() == jobs + spare + 5)
view.population_cap = 1080
assert(target() == jobs + spare + 5, "raising the population cap created jobs")
do
    local capacity = E.gather_capacity
    E.gather_capacity = function() return 900 end
    memory.t.island, memory.spears = true, {}
    assert(not U.hire_for_jobs(memory))
    assert(target() == jobs + spare + 5, "island hiring counted remote capacity")
    assert(view.mine_claim == nil and not view.working_outpost)
    view.boats = 0
    assert(target() == jobs + spare)
    view.boats, view.era = 5, ERA.copper
    assert(target() == 756, "preserve the existing island opening")
    view.era, memory.t.deathmatch = ERA.bronze, true
    assert(target() == 756, "preserve Deathmatch")
    memory.spears, memory.t.deathmatch = nil, nil
    assert(target() == 756, "preserve other starts")
    memory.t.island, E.gather_capacity = nil, capacity
end
view.boats = 0
assert(target() == jobs + spare, "losing boats triggered land hiring")
workers[3] = 0
assert(target() == jobs + spare - 2, "replaced a miner at a dangerous site")
danger[63], danger[62] = nil, nil
assert(target() == jobs + spare + 5, "jobs missing after the attack ended")
objects[11].built = true
assert(target() == jobs + spare + 6, "completed farm missed")
rm.danger = {{x=34,y=33,t=view.time}}
assert(target() == jobs + spare, "recently attacked patch still hiring")
rm.danger = nil
memory.worker_towers = {{x=34,y=33,radius=1,until_ms=6000}}
assert(target() == jobs + spare and memory.tower_log == nil, "blocked patch or changed the order trace")
memory.worker_towers = nil
rm.herd_bans = {{x=44,y=55}}
assert(target() == jobs + spare + 5)
trees = {}
assert(target() == jobs + spare + 5 - 15)
view.epoch, view.era = 0, ERA.prehistoric
assert(target() == jobs + spare + 5, "opening crew should not wait for the first tree sighting")
view.epoch, view.era = 3, ERA.bronze
rm.lists.wood = {}
for i = 1, 100 do rm.lists.wood[i] = i end
assert(target() == jobs + spare + 5, "extra woodcutters created jobs")
-- A growing wood stock at the surplus threshold stops the idle pass
-- from raising the plan. Up to four crews count during a shortage.
view.stock.wood = 999
assert(target() == jobs + spare + 5 + 45, "excess cutters created more than four crews")
view.stock.wood = 1000
local goal = target()
workers[1] = 0
assert(R.gatherers(1) == 0, "checking the target cached last step's mine assignments")
danger[52] = true
assert(target() == goal - 6, "lost a miner but kept hiring while the site was blocked")
danger[52] = nil
objects[11].x = 30
assert(target() == goal - 1, "a farm across the water needs a ferry")
objects[11].x = 61
view.epoch, view.era = 14, ERA.space
memory.civ = {farm_type=C.farm}
assert(target() == goal, "an age change alone cannot fill ordinary farm jobs")
memory.civ.farm_type = C.robotic_farm
assert(target() == goal - 10, "food jobs counted after the robotic upgrade")
memory.civ = nil
view.epoch, view.era = 3, ERA.bronze
view.population_cap = 40
assert(target() == 18, "the small town must leave room for soldiers")

-- Existing workers and both paid queue entries count first. A lower
-- target removes only the excess unpaid requests from the ledger.
local base = {[40]={id=40, built=true, producing=1074, queue=3, queued={4023,1451}}}
function ai.units(q)
    if q.type == "center" or q.category == "building" then return {40} end
    return {}
end
function ai.unit(id) return base[id] end
function U.class_tech(_, class)
    if class == C.citizen then return {id=1074, producers={"center"}, epoch=0} end
    if class == C.female_citizen then return {id=1451, producers={"center"}, epoch=0} end
end
function U.cost() return {food=50} end
U.ledger_cost = U.cost
function P.can_afford() return false end
function U.workers() return 57 end
function P.wanted_citizens() return 62 end
-- The center has one paid soldier between the two citizens.
function U.military_in_production_now() return 1 end
view.income = {}
local um = U.state(memory)
um.enabled = true
view.population_cap, view.population = 540, 61
view.time = 250000
R.begin_step(view)
P.request_unit(view, memory, C.citizen, 10)
assert(um.waiting[C.citizen] == 10 and rm.needs.food == 500)
P.train_units(view, memory)
assert(um.waiting[C.citizen] == 3 and rm.needs.food == 150)
assert(#um.req[1] == 1 and um.req[1][1].n == 3 and base[40].queue == 3)
function P.wanted_citizens() return 47 end
P.train_units(view, memory)
assert(um.waiting[C.citizen] == 0 and #um.req[1] == 0 and rm.needs.food == 0)
assert(U.in_production(view, C.citizen))
base[40].queue, base[40].producing, base[40].queued = 0, nil, {}
function P.wanted_citizens() return 59 end
P.train_units(view, memory)
assert(um.waiting[C.citizen] == 2 and rm.needs.food == 100, "requested more workers than openings")
assert(P.cancel_units(memory, C.citizen, 2) == 2)
function P.wanted_citizens() return 69 end
P.train_units(view, memory)
assert(um.waiting[C.citizen] == 10 and rm.needs.food == 500)
memory.t.island = true
function P.wanted_citizens() return 0 end
P.train_units(view, memory)
assert(um.waiting[C.citizen] == 10, "garrison request removed")

-- Special modes use their existing garrison and crew rules.
memory.t.island = nil
for _, key in ipairs({"island", "planets", "deathmatch"}) do
    memory.t[key] = true
    assert(not U.hire_for_jobs(memory))
    memory.t[key] = nil
end
local p = memory.t.personality
p.demand_split = false
assert(not U.hire_for_jobs(memory))
p.demand_split = true
assert(U.hire_for_jobs(memory))

-- The food planner budgets a batch for replacements independently
-- of the hiring decision. Scarce food must keep expansion possible.
memory.cp = {}
local bm = {q={}}
for i = 1, 15 do bm.q[i] = {} end
require("classic_lua.build").state = function() return bm end
function P.reserve_share() return 0 end
function ai.units(q) assert(q.type == C.farm and q.built) return {101,102,103,104,105,106,107,108} end
function ai.gatherers() return {} end
view.stock.food = 749
R.begin_step(view)
local wait, trace = P.can_wait_for_fields(view, memory)
assert(not wait and trace:match("orders=750 "), "replacement food missing at full employment")
p.demand_split = false
wait, trace = P.can_wait_for_fields(view, memory)
assert(not wait and trace:match("orders=0 "), "changed original citizen demand")
print("Classic job and reserve checks passed")
