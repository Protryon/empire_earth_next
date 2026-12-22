-- Drive the real army event handler and 31-second civilization repair pass.
-- Run from the checkout. An optional argument selects a pilot module folder.
local root = (arg[1] or "data/ai/classic_lua") .. "/"
package.path = "data/ai/?.lua;" .. package.path
local R = require("classic_lua.resource")
local A = dofile(root .. "army.lua")
local C = dofile(root .. "civ.lua")
local T = require("classic_lua.tune")
for _, name in ipairs({"build", "walls", "research", "units", "econ"}) do
    local m = require("classic_lua." .. name)
    m.update = function() end
    m.has_later_requests = function() return false end
    m.has_later_ids = function() return false end
end

local wall, workers, people, orders
local view = {time=10000, epoch=2, town_x=0, town_y=1}
ai = {
    keys = function(t)
        local ids = {}
        for id in pairs(t) do ids[#ids + 1] = id end
        table.sort(ids)
        return ids
    end,
    players = function() return {} end,
    unit = function(id) return people[id] end,
    units = function(q)
        if q.category == "building" then return {wall.id} end
        if q.category == "citizen" and q.idle then return workers end
        return {}
    end,
    repair = function(ids, target)
        assert(target == wall.id and #ids == 1)
        orders[#orders + 1] = ids[1]
        return "ok"
    end,
    reach = function(x, y, sx, sy) return y ~= 11 end,
}

local function reset(epoch, dm)
    view.time, view.epoch = 10000, epoch or 2
    wall = {id=9, category="building", type="b_wall_copper", x=25, y=1, hp=49, hp_max=100, built=true}
    workers = {1}
    people = {[9]=wall, [1]={id=1, x=12, y=1}, [2]={id=2, x=13, y=1},
              [3]={id=3, x=25, y=11}, [4]={id=4, category="citizen", x=31, y=1}}
    return {me=1, t={cheats={}, behavior={}, deathmatch=dm}}
end

local function loss(memory, age, killer)
    A.on_events(view, memory, {{kind="attacked", unit=4}})
    view.time = view.time + (age or 100)
    A.on_events(view, memory, {{kind="died", unit=4, killer=killer}})
end

local function assignment(memory)
    orders = {}
    R.begin_step(view)
    local c = C.state(memory)
    c.first_done, c.schedule_advance = true, false
    c.next_repair, c.last_count_check = 0, view.time
    c.next_garrison, c.next_fortress = view.time + 1, view.time + 1
    C.update(view, memory)
    assert(#orders <= 1)
    return orders[1]
end

local m = reset()
assert(assignment(m) == 1)   -- old saves have no recorded deaths
A.on_events(view, m, {{kind="attacked", unit=4}})
assert(assignment(m) == 1)
loss(m, 10000, 7)
assert(assignment(m) == nil) -- thirteen tiles away
workers = {1, 3}
assert(assignment(m) == nil) -- closer worker cannot reach it
workers = {1, 3, 2}
assert(assignment(m) == 2)   -- reachable worker exactly twelve tiles away
workers = {1}
wall.type = "b_gate_copper"
assert(assignment(m) == nil)
wall.type = T.C.granary
assert(assignment(m) == 1)
wall.type = "b_wall_copper"
wall.x = 24
people[1].x = 8
assert(assignment(m) == 1)
wall.x = 25
view.time = view.time + 120000
assert(assignment(m) == nil)
view.time = view.time + 1
assert(assignment(m) == 1)

m = reset()
loss(m, 10001, 7)
loss(m, 100)
assert(assignment(m) == 1)
people[4].x = 32
loss(m, 100, 7)
assert(assignment(m) == 1)
for _, p in ipairs({{1, false}, {3, true}}) do
    m = reset(p[1], p[2])
    loss(m, 100, 7)
    assert(assignment(m) == 1)
end

m = reset(3)
loss(m, 100, 7)
for i = 1, 24 do
    people[4].x = 5 + i * 9
    people[4].y = 60
    loss(m, 100, 7)
end
assert(#m.army.crew_losses == 24 and assignment(m) == 1)
print("Classic wall repair checks passed")
