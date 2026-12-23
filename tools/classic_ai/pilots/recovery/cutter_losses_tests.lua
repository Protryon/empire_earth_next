-- Use both real modules so the test includes dispatch and the micro-step death event.
package.path = "data/ai/?.lua;" .. package.path
local dir = arg[1] or "data/ai/classic_lua"
local ERA = require("lib.era")
local R = dofile(dir .. "/resource.lua")
package.loaded["classic_lua.resource"] = R
local MIL = dofile(dir .. "/militia.lua")

local first = {id = 101, kind = "wood", x = 28, y = 30}
local near = {id = 102, kind = "wood", x = 44, y = 30}
local far = {id = 103, kind = "wood", x = 46, y = 30}
local alternate = {id = 104, kind = "wood", x = 36, y = 30}
local worker = {id = 9, x = 32, y = 30}
local store = {id = 200, built = true, x = 43, y = 30}
local view, memory, o, rm, checks, orders

local function tick(now)
    view.time = now
    R.begin_step(view)
end

local function begin(options)
    o = options or {}
    checks, orders = 0, {}
    memory = {me = 1, t = {personality = {}, deathmatch = o.deathmatch}}
    view = {era = o.era or ERA.copper, town_x = 30, town_y = 30}
    rm = R.state(memory)
    tick(10000)
    ai = {
        keys = function(t)
            local ids = {}
            for id in pairs(t) do ids[#ids + 1] = id end
            table.sort(ids)
            return ids
        end,
        resources = function(q)
            assert(q.kind == "wood" and q.near[1] == 30 and q.near[2] == 30)
            if q.limit == 12 then return {101} end
            assert(q.limit == 60 and q.near[3] == 30)
            checks = checks + 1
            return {101, 104, 103, 102}
        end,
        unit = function(id) return ({[101]=first, [102]=near, [103]=far, [104]=alternate})[id] end,
        reach = function(x, _, tx) return tx == first.x or not o.blocked and (tx ~= near.x or x ~= 33) end,
        seen = function(q)
            assert(q.enemy and q.armed and q.near[3] == 8 and q.limit == 1)
            return o.visible and {66} or {}
        end,
        gather = function(ids, target)
            orders[#orders + 1] = {worker = ids[1], target = target}
            return o.refuse and "refused" or "ok"
        end,
        gatherers = function() return {} end,
    }
    R.drops = function(food)
        assert(not food)
        return o.drop or {store}
    end
end

local function loss(id, now, killer)
    MIL.on_events(memory, {{kind = "died", unit = id, type = "citizen", killer = killer}}, now)
end

local function lost_crew()
    for i = 1, 2 do
        assert(R.send_to_gather(memory, i, first))
        loss(i, view.time + i * 1000, 99)
    end
    tick(13000)
end

local function pick(u, inspect)
    return R.find_forest_target(view, memory, 1, u, inspect)
end

begin()
assert(pick(worker) == first and checks == 0)
assert(R.send_to_gather(memory, 1, first))
loss(1, 11000, 99)
loss(1, 12000, 99)
tick(13000)
assert(pick(worker) == first and checks == 0 and not rm.cutting[1])
assert(R.send_to_gather(memory, 2, first))
loss(2, 101000, 99)
tick(102000)
assert(rm.tree_losses[first.id].avoid == 221000)
assert(pick(nil) == first and pick(worker, true) == first and checks == 0)
assert(pick(worker) == near and checks == 1)
assert(pick({id = 10, x = 33, y = 30}) == far and checks == 1)
assert(#orders == 2)
tick(221000)
assert(pick(worker) == first)
assert(R.send_to_gather(memory, 3, near))
loss(3, 221001, 99)
assert(not rm.tree_losses[first.id])

for _, case in ipairs({{visible = true}, {blocked = true}, {drop = {}}, {drop = {{x=44, y=30, built=false}}},
                       {drop = {{x=55, y=30, built=true}}}, {era = ERA.stone}, {deathmatch = true}}) do
    begin(case)
    lost_crew()
    assert(pick(worker) == first and #orders == 2)
    if case.deathmatch then assert(not rm.cutting) end
end

begin()
lost_crew()
rm.danger = {{x=43, y=30}}
assert(pick(worker) == first)
begin()
lost_crew()
memory.worker_towers = {{x=45, y=30, until_ms=20000, radius=4}}
assert(pick(worker) == first)
begin()
lost_crew()
rm.tree_losses[near.id] = {last=10000, avoid=20000}
assert(pick(worker) == far)
begin()
o.refuse = true
assert(not R.send_to_gather(memory, 3, first))
loss(3, 13000, 99)
assert(not rm.cutting and not rm.tree_losses)
o.refuse = false
for i = 1, 4 do assert(R.send_to_gather(memory, i, first)) end
assert(R.send_to_gather(memory, 1, {kind="iron", id=120}))
MIL.on_events(memory, {{kind="swapped", unit=2, new=8}}, 11000)
assert(not rm.cutting[1] and not rm.cutting[2] and not rm.cutting[8])
loss(3, 12000, nil)
loss(4, 100001, 99)
assert(not rm.tree_losses and not next(rm.cutting))
if arg[2] ~= "pre-conversion" then
    assert(R.send_to_gather(memory, 5, first))
    MIL.on_events(memory, {{kind="converted", unit=5, killer=45}}, 11000)
    assert(not rm.cutting[5] and not rm.tree_losses)
    loss(5, 14000, 99)
    assert(not rm.tree_losses)
end
print("Classic cutter dispatch checks passed")
