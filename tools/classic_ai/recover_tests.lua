-- From the repository root: lib/recover.lua holds its soldiers only while the operation runs. Boom empties
-- G.committed at each step, so what is not marked again is free for its group's orders.
package.path = "data/ai/?.lua;" .. package.path
local now, moves = 0, 0
ai = {
    time = function() return now end,
    keys = function(t)
        local out = {}
        for k in pairs(t) do out[#out + 1] = k end
        table.sort(out)
        return out
    end,
    seen = function() return {} end,
    memory = function() return {} end,
    unit = function() return nil end,
    stop = function() end,
    release = function() end,
    move = function() moves = moves + 1 end,
}
local G, RC = require("lib.groups"), require("lib.recover")
local mem = {}
RC.step({time = 0}, mem, {})
local g = G.create(mem, {task = "recover", manual = true, x = 50, y = 38})
g.units = {11, 12, 13, 14, 15, 16}
mem.recover.op = {group = g.id, site = 4, r = "iron", x = 50, y = 38, t = 1, n = 6, last_enemy = 1}
local function step(time)
    now = time
    G.committed = {}
    RC.step({time = time}, mem, {})
    return #ai.keys(G.committed)
end
-- The order is given every five seconds, but the soldiers are held at every step between.
assert(step(6000) == 6 and moves == 1)
assert(step(7000) == 6 and moves == 1)
assert(step(12000) == 6 and moves == 2)
-- No enemy for twenty seconds ends the operation, and its soldiers are free.
assert(step(30000) == 0 and mem.recover.op == nil and next(mem.groups) == nil)
print("recovery checks passed")
