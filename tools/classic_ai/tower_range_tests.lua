-- From the repository root, check the tower purchase in the civilization update.
package.path = "data/ai/?.lua;" .. package.path
local ERA = require("lib.era")
local civ = require("classic_lua.civ")
local R = require("classic_lua.resource")
local check
for i = 1, math.huge do
    local name, value = debug.getupvalue(civ.update, i)
    assert(name, "missing range check in civilization update")
    if name == "improve_tower_range" then check = value; break end
end

local view = {epoch=0, era=ERA.prehistoric, time=0, stock={food=0,wood=0,stone=174,gold=0,iron=0}}
local state = {}
local class, ready, range = "b_guard_tower_paleo", false, 400
local quote = {level=1,max=1,food=0,wood=0,stone=175,gold=0,iron=0}
local calls, attempts, outcome = 0, 0, "cannot_afford"
local completed = 3
ai = {
    units = function(q)
        assert(q.type == class and q.built and (q.limit == 1 or q.limit == 3))
        calls = calls + 1
        local ids = {}
        if ready then
            for i = 1, math.min(q.limit, completed) do ids[i] = 70 + i end
        end
        return ids
    end,
    unit = function(id)
        assert(id == 71 and ready)
        return {id=id, type=class, range=range}
    end,
    improve_cost = function(name, what)
        assert(ready and name == class and what == "range")
        if not quote then return end
        local snapshot = {}
        for k, v in pairs(quote) do snapshot[k] = v end
        return snapshot
    end,
    improve = function(id, index)
        assert(id == 71 and index == 11)
        attempts = attempts + 1
        if outcome == "ok" then quote.level = quote.level + 1 end
        return outcome
    end,
}

local function step(time, expected)
    view.time = time
    R.begin_step(view)
    check(view, state)
    assert(attempts == expected, time)
end

step(0, 0)                             -- foundation only
ready = true
step(1000, 0)
assert(calls == 1)
step(5000, 0)                          -- short by one stone
view.stock.stone = 175
step(10000, 1)                         -- refused, still eligible
outcome = "ok"
step(15000, 2)
completed = 1                         -- two towers fall during research
step(20000, 2)                         -- in the queue, range unchanged
assert(state.tower_range == 400)
quote.level = 1                        -- cancelled
step(25000, 3)
range = 500
step(85000, 3)
assert(state.tower_range == 500)
-- A mod inserted an epoch before Copper. Look up the tower by era.
class, view.epoch, view.era, completed = "b_guard_tower_copper", 3, ERA.copper, 1
step(90000, 3)                         -- purchase came along to Copper
class, view.epoch, view.era, range = "b_guard_tower_bronze", 4, ERA.bronze, 600
step(95000, 3)
assert(state.tower_class == class and state.tower_range == 600)
quote = nil
step(100000, 3)                        -- unavailable
quote = {level=1,max=1,food=0,wood=0,stone=149,gold=2,iron=0}
state, view.stock.stone = {}, 149
step(105000, 3)                        -- all resources must be present
view.stock.gold = 2
step(110000, 4)                        -- first tower in a later epoch
state, quote.level, view.stock.stone = {}, 1, 630
class, view.epoch, view.era = "b_guard_tower_paleo", 2, ERA.stone
step(115000, 4)                        -- one tower, still building out
completed = 2
step(120000, 4)                        -- protect the third tower
completed = 3
step(125000, 5)
state, quote.level, completed = {}, 1, 1
step(1795000, 5)
step(1800000, 6)                       -- stalled in Stone, one tower
step(1805000, 6)
print("Classic tower range checks passed")
