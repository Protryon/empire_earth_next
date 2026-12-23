-- Force a cache rebuild on only one side of the same group scheduling decision.
package.path = "data/ai/?.lua;" .. package.path
package.loaded["lib.units"] = {}
package.loaded["classic_lua.tune"] = {C = {}}
package.loaded["classic_lua.resource"] = {RES = {}}

local used, visits = 0, {}
ai = {
    me = function() return 1 end,
    keys = function() return {1, 2, 3} end,
    used = function() return used, 2000000 end,
    techs = function()
        used = used + 239600
        return {{id=1, makes="citizen"}}
    end,
    unit = function(id)
        used = used + 50000
        visits[#visits + 1] = id
        return {player=1, x=4, y=3, hp=10, attack=5}
    end,
}
local U = dofile("data/ai/classic_lua/units.lua")
local G = dofile("data/ai/lib/groups.lua")
G.note_spots = function() end
local function step(time, epoch, setup, count_setup)
    local mem = {groups={}, step_used_k=550, step_max=8}
    for id = 1, 3 do
        mem.groups[id] = {id=id, manual=true, units={id}, aims={}}
    end
    local view = {time=time, epoch=epoch, era=epoch, epoch_count=15}
    used, visits = 1020000, {}
    assert(U.tree_work(view) == 0)
    local tree = U.tree(view)
    assert(U.tree(view) == tree and tree.byClass.citizen.id == 1)
    assert(U.tree_work(view) == setup)
    local allowance = U.tree_work(view)
    if count_setup then allowance = nil end
    G.step(view, mem, allowance)
    assert(used == 1020000 + setup + #visits * 50000, "host still charges all work")
    assert(mem.step_next == #visits)
    return table.concat(visits, ",")
end
assert(step(15000, 3, 239600) == "1,2")
assert(step(16000, 3, 0) == "1,2")
assert(step(45000, 3, 239600) == "1,2")
assert(step(46000, 4, 239600) == "1,2")
assert(step(47000, 5, 239600, true) == "1", "old cutoff drops the second group")

-- A fresh VM must charge for the same classes as the uninterrupted VM.
-- One unnecessary class read takes the first group just over the cutoff.
local reads = 0
ai.class = function(name)
    used, reads = used + 300, reads + 1
    if name == "citizen" then return {family=1, cost={food=50}} end
end
local function resume(memory)
    local R = dofile("data/ai/classic_lua/resource.lua")
    R.bind_classes(memory)
    return R
end
local function schedule(R)
    local mem = {groups={}, step_used_k=550, step_max=8}
    for id = 1, 3 do
        mem.groups[id] = {id=id, manual=true, units={id}, aims={}}
    end
    used, visits = 1050000, {}
    assert(R.class_of("citizen").cost.food == 50)
    G.step({time=16000}, mem)
    return table.concat(visits, ",")
end
local memory = {}
local R = resume(memory)
assert(schedule(R) == "1" and reads == 1)
assert(next(R.class_of("missing")) == nil and reads == 2)
assert(schedule(R) == "1,2" and reads == 2)
local restored = resume({class_cache=memory.class_cache})
assert(next(restored.class_of("missing")) == nil and reads == 2)
assert(schedule(restored) == "1,2" and reads == 2)
restored.bind_classes({}) -- another player, or an older save without the cache
assert(schedule(restored) == "1" and reads == 3)
restored.bind_classes(memory)
assert(schedule(restored) == "1,2" and reads == 3)
restored.begin_step({time=17000})
local unit = restored.unit(9)
assert(restored.unit(9) == unit)
restored.begin_step({time=18000})
assert(restored.unit(9) ~= unit, "live unit records still expire each step")
print("Classic group scheduling checks passed")
