-- Reproduce the two reachable bushes sharing a resource centre on Low 821.
package.path = "data/ai/?.lua;" .. package.path
local ERA = require("lib.era")
local T = require("classic_lua.tune")
local dir = arg[1] or "data/ai/classic_lua"
local R = dofile(dir .. "/resource.lua")
package.loaded["classic_lua.resource"] = R
local view = {time=225560, town_x=27, town_y=62, era=ERA.prehistoric}
local memory = {t={behavior={drop_off_distance=6, mining_limit=6}, personality={claim_range=true}}}
local function bush(id, x, y)
    return {id=id, kind="food", type=T.C.forage_bush, amount=2500, x=x, y=y}
end
local first, second = bush(224, 35, 64), bush(223, 33, 66)
local worker = {id=1, x=27, y=62}
local posts, blocked, enemy, refused = {}, nil, nil, false
local objects = {[224]=first, [223]=second, [227]={id=227,kind="iron",type="iron",amount=20,x=33,y=67}}
ai = {
    unit = function(id) return objects[id] end,
    resources = function(q)
        if q.kind == "food" then return {224, 223} end
        if q.kind == "iron" then return {227} end
        return {}
    end,
    gatherers = function() return {} end,
    reach = function(_, _, x) return x ~= blocked end,
    gather = function(group, id)
        assert(#group == 1)
        posts[#posts+1] = {id, group[1]}
        return refused and "refused" or "ok"
    end,
    enemy_near = function(x) return x == enemy end,
}
R.sees_all = true
R.begin_step(view)
R.update_groups(view, memory)
local rm = R.state(memory)
assert(#rm.centres == 2 and rm.centres[1].town)
local c = rm.centres[2]
assert(c.active and #c.u == 3 and c.u[1] == 224 and c.u[2] == 223)
local function pick(drop, near, unit)
    return R.find_farm(view, memory, drop, near, unit)
end

-- An accepted assignment immediately consumes one place in the same scan.
refused = true
assert(not R.send_to_gather(memory, 20, pick(false, true, worker)))
refused = false
for i = 1, 12 do
    local target = pick(false, true, worker)
    assert(target == (i <= 6 and first or second), "incorrect bush for worker " .. i)
    assert(R.send_to_gather(memory, i, target))
end
assert(#posts == 13 and #rm.lists.food == 12 and R.gatherers(223) == 6 and R.gatherers(224) == 6)
assert(not pick(false, false, worker))

-- A missing, depleted or unsuitable first choice cannot hide a usable neighbour.
R.begin_step(view)
objects[224] = nil
assert(pick(false, true, worker) == second)
objects[224] = first
R.begin_step(view)
first.amount = 0
assert(pick(false, true) == second)
first.amount = 1
blocked = first.x
assert(pick(false, true, worker) == second and pick(false, true) == second)
enemy = second.x
assert(not pick(false, true, worker))
blocked, enemy = nil, first.x
assert(pick(false, true, worker) == second)
enemy = nil
R.drops = function(food)
    assert(food)
    return {{size=0, x=28, y=66}}
end
assert(pick(true, true, worker) == second)
R.add_gatherers(223, 6)
assert(not pick(true, false, worker))
assert(pick(false, false, worker) == first)
R.begin_step(view)
memory.worker_towers = {{x=35, y=64, until_ms=view.time+5000, radius=1}}
assert(pick(false, true, worker) == second)
memory.worker_towers = nil
R.add_gatherers(224, 6)
second.x = 48
assert(not pick(false, true, worker) and pick(false, false, worker) == second)
second.x = 55
assert(not pick(false, false, worker))
memory.t.personality.claim_range = false
assert(pick(false, false, worker) == second)
second.x = 70
assert(not pick(false, false, worker))
print("Classic shared forage checks passed")
