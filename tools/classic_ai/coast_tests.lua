-- Exercise the real forest picker and the idle assignment fallback.
package.path = "data/ai/?.lua;" .. package.path
local ERA = require("lib.era")
local root = "data/ai/classic_lua/"
local R = dofile(arg[1] or root .. "resource.lua")
package.loaded["classic_lua.resource"] = R
local E = dofile(arg[2] or root .. "econ.lua")

local function helper(parent, name)
    for i = 1, math.huge do
        local key, fn = debug.getupvalue(parent, i)
        assert(key, name)
        if key == name then return fn end
    end
end
local idle = helper(helper(E.update, "assign_gatherers"), "assign_idle_gatherers")
local view = {time=150000, era=ERA.copper, stock={wood=1001}, town_x=20, town_y=20}
local memory = {t={personality={surplus=1000}}}
local rm = R.state(memory)
local worker = {id=40, x=21, y=20, action="idle"}
local grove = {
    [1]={id=1, kind="wood", x=15, y=18},
    [2]={id=2, kind="wood", x=30, y=22},
    [3]={id=3, kind="wood", x=43, y=21},
    [4]={id=4, x=8, y=18, range=600},
}
local near, inland, ship, enemy = false, true, 4, false
local scans, ships, reports, spent = 0, 0, 0, 0
local drop = {built=true, x=29, y=21}
local say = print
function print(line)
    if line:find("cutters.coast", 1, true) then reports = reports + 1 end
end
ai = {}
function ai.unit(id) return grove[id] end
function ai.used() return spent, 1000 end
function ai.reach(x) return x ~= 99 end
function ai.keys(tab)
    local keys = {}
    for k in pairs(tab) do keys[#keys+1] = k end
    table.sort(keys)
    return keys
end
function ai.resources(q)
    assert(q.kind == "wood")
    if q.limit == 12 then return {1} end
    if q.limit == 60 then return near and {1, 2, 3} or {1, 3} end
    scans = scans + 1
    return inland and {1, 3} or {1}
end
function ai.seen(q)
    assert(q.enemy and q.armed)
    if q.category == "ship" then
        ships = ships + 1
        return ship and {ship} or {}
    end
    return enemy and {5} or {}
end
function R.drops() return {drop} end
local function tick(ms)
    view.time = ms or view.time + 1
    R.begin_step(view)
end
local function loss(id, time, at)
    rm.cutting = {[id]={tree=1, time=at or time-1000}}
    R.cutter_lost(rm, id, 4, time)
end
local function pick(inspect)
    return R.find_forest_target(view, memory, 1, worker, inspect)
end
local function paused()
    local target, wait = pick()
    return target == nil and wait
end

loss(10, 100000, 9000)
loss(11, 130000)
tick(150000)
assert(pick().id == 1 and ships == 0, "one recent casualty does not qualify")
loss(12, 150000)
assert(pick(true).id == 1 and ships == 0, "counting jobs must leave the warning alone")
view.era = ERA.stone
assert(pick().id == 1)
view.era, memory.t.deathmatch = ERA.copper, true
assert(pick().id == 1)
memory.t.deathmatch, view.stock.wood = false, 1000
assert(pick().id == 1 and ships == 0, "wood is needed")
view.stock.wood, near = 1001, true
tick()
assert(pick().id == 2 and ships == 0, "prefer the nearby stand")
near, grove[4].range = false, 599
tick()
assert(pick().id == 1 and ships == 1, "ship out of range")
grove[4].range = 600
tick()
assert(pick().id == 3 and pick().id == 3)
assert(scans == 1 and reports == 1 and ships == 2, "repeat search within a step")
local expires = view.time + 180000
assert(rm.tree_losses[1].avoid == expires)
ship = false
loss(14, 160000)
assert(rm.tree_losses[1].avoid == expires, "another casualty shortened the warning")

spent = 700
tick(170000)
assert(paused() and scans == 1, "skip the extra search near the instruction limit")
spent, enemy = 0, true
tick()
assert(paused(), "enemy in the second stand")
enemy, drop.built = false, false
tick()
assert(paused(), "drop unfinished")
drop.built, rm.danger = true, {{x=29, y=21}}
tick()
assert(paused(), "drop under attack")
rm.danger, memory.worker_towers = nil, {{x=43, y=21, radius=5, until_ms=expires}}
tick()
assert(paused(), "route to the other stand is unsafe")
memory.worker_towers, inland = nil, false
tick()
assert(paused(), "do not retry a bombardment with a full stockpile")
view.stock.wood = 990
assert(pick().id == 1, "release a job if wood runs low")
view.stock.wood = 1500

local alternative, explored, sent = nil, 0, 0
local gather = R.send_to_gather
function ai.explore() explored = explored + 1 end
function R.find_resource_target(_, _, kind)
    assert(kind ~= "wood", "the generic picker would send the worker back")
    return kind == "iron" and alternative or nil
end
function R.send_to_gather(_, id, target)
    assert(id == worker.id and target == alternative)
    sent = sent + 1
    return true
end
rm.wanted.wood = 5
tick(expires - 1)
idle(view, memory, {worker})
assert(explored == 0 and sent == 0)
alternative = {kind="iron"}
idle(view, memory, {worker})
assert(explored == 0 and sent == 1, "a safe job remains available")
tick(expires)
assert(pick().id == 1, "warning expired")
-- A long trip can detour through fire even if the stand itself is
-- quiet. Repeated losses, no safer stand and spare wood justify waiting.
memory.town_x, memory.town_y = 20,20
view.era,ship,inland,near = ERA.bronze,nil,false,false
grove[1].x,grove[1].y = 46,36
rm.tree_losses = {}
loss(21,400000)
tick(401000)
assert(pick().id==1)
loss(22,410000)
tick(411000)
assert(paused() and pick(true).id==1)
idle(view,memory,{worker})
assert(sent==2 and explored==0)
near=true
tick()
assert(pick().id==2)
near,view.stock.wood = false,1000
tick()
assert(pick().id==1)
view.stock.wood = 1001
grove[1].x,grove[1].y = 15,18
tick()
assert(pick().id==1)
grove[1].x,grove[1].y = 46,36
tick(530000)
assert(pick().id==1)
grove[40] = worker
function ai.gatherers() return {},{} end
local accepted = false
function ai.gather() return accepted and "ok" or "refused" end
assert(not gather(memory,40,pick()))
accepted = true
assert(gather(memory,40,pick()))
assert(paused() and pick(true).id==1, "do not flood a newly reopened tree")
assert(rm.cutting[40].amount == grove[1].amount, "keep the receipt for a stalled cutter")
-- The movement step can omit the target while the worker approaches.
worker.action, worker.target = "move", nil
tick(535000)
assert(paused() and rm.tree_losses[1].trial == 40)
view.stock.wood = 1000
tick()
assert(pick().id == 1, "a supply shortage releases the pause")
view.stock.wood = 1001
worker.action,worker.target = "move",1
tick(540000)
assert(paused())
rm.cutting[41] = {tree=3, time=540000}
R.cutter_lost(rm, 41, 4, 540200)
tick(540300)
assert(paused(), "a different loss cannot erase the trial in progress")
R.cutter_lost(rm, 40, 4, 541000)
tick(542000)
assert(paused(), "one failed trip closes a previously deadly stand")
tick(661000)
assert(gather(memory,40,pick()))
worker.action = "gather"
tick(662000)
assert(paused(), "a remote gather target alone cannot prove arrival")
worker.x,worker.y = 45,36
R.cutter_hit(rm, 40, 662001)
tick(662002)
assert(paused(), "a cutter under fire cannot invite a whole crew")
worker.action,worker.target = "idle",nil
tick(662003)
assert(pick().id == 1, "a worker who left the job releases the approach")
rm.cutting[40] = nil
assert(gather(memory,40,pick()))
worker.action,worker.target = "gather",1
tick(671000)
assert(pick().id == 1 and not rm.tree_losses[1])
worker.x,worker.y,worker.action,worker.target = 21,20,"idle",nil
grove[40] = nil
grove[1], alternative = nil, nil
tick()
function R.find_resource_target() return nil end
idle(view, memory, {worker})
assert(explored == 1, "ordinary exploration still works")
say("Classic shoreline worker tests passed")
