-- Fill the real upgrade queue with one eligible citizen and a blocked entrance.
package.path = "data/ai/?.lua;" .. package.path
local C = require("classic_lua.tune").C
local ERA = require("lib.era")
local R = require("classic_lua.resource")
local civ = dofile(assert(arg[1]))
local update = civ.upkeep or civ.update or require("classic_lua.purchasing").upkeep
local fill
for i = 1, math.huge do
    local name, fn = debug.getupvalue(update, i)
    assert(name, "missing garrison routing")
    if name == "fill_garrison" then fill = fn; break end
end

local view, memory, units, orders, removals, cache, result, town
local function fresh()
    view = {time = 2000, era = ERA.bronze}
    memory = {t = {personality = {demand_split = true}}}
    units = {
        [1]={id=1, type=C.town_center, x=30, y=12, garrisoned=9},
        [2]={id=2, type=C.settlement, x=35, y=10, garrisoned=4},
        [3]={id=3, type=C.town_center, x=23, y=11, garrisoned=9},
        [4]={id=4, type=C.citizen, x=32, y=13, action="idle"},
    }
    orders, removals, cache, result, town = 0, 0, {}, "ok", C.town_center
end

R.unit = function(id) return units[id] end
R.class_of = function(k) return {garrison=k == C.town_center and 15 or 5} end
R.memo = function(k, make)
    cache[k] = cache[k] or make()
    return cache[k]
end
R.state = function() return {} end
R.remove_gatherer = function(_, id)
    assert(id == 4)
    removals = removals + 1
end
ai = {
    memory = function() return {} end,
    reach = function() return true end,
    units = function(q)
        if q.category == "citizen" then return {4} end
        assert(q.built and q.limit == 1 and (q.type == C.town_center or q.type == C.capitol))
        return town == q.type and {1} or {}
    end,
    garrison = function(ids, target)
        assert(#ids == 1 and ids[1] == 4 and units[target])
        orders = orders + 1
        return result, "none", result == "ok" and 1 or 0
    end,
}

local function step(id, ms, send)
    local n, before = orders, removals
    cache, view.time = {}, ms
    fill(view, memory, id)
    assert(orders == n + (send and 1 or 0), "unexpected dispatch to " .. id .. " at " .. ms)
    if not send then assert(removals == before, "a paused job still removed a worker") end
end
local function many(id)
    for i = 1, 20 do step(id, i * 2000, true) end
end

fresh()
many(1)
step(1, 121999, true)
step(1, 122000, false)
step(1, 181999, false)
step(1, 182000, true)
step(1, 182001, false)
step(2, 182002, true)
step(1, 182003, false)
units[1].garrisoned = 10
step(1, 182004, true)
assert(memory.civ.fortress_trip.orders == 1 and memory.civ.fortress_trip.first == 182004)

fresh()
many(1)
step(1, 122000, false)
step(3, 122001, true)
assert(memory.civ.fortress_trip.id == 3)

-- Long journeys do not show that the approach to this building is blocked.
fresh()
units[4].x, units[4].y = 41, 12
many(1)
step(1, 122000, true)
units[4].x = 40
for i = 1, 20 do step(1, 122000 + i * 2000, true) end
step(1, 162001, false)

fresh()
result = "rejected"
many(1)
result = "ok"
for i = 1, 19 do step(1, 150000 + i * 2000, true) end
step(1, 280000, true)
step(1, 280001, false)
result = "rejected"
step(1, 340001, true)
result = "ok"
step(1, 340002, true)
step(1, 340003, false)

-- A second citizen starts walking, then loses the order. The number
-- of people inside never changed. Preserve the blocked-entrance timer
-- while still reserving the seat of anyone actually on the way.
fresh()
units[2].garrisoned = 3
many(2)
units[5] = {id=5, type=C.citizen, action="garrison"}
table.insert(memory.civ.settlement_crew.ids, 5)
step(2, 122000, false)
assert(memory.civ.settlement_trip.room == 2 and memory.civ.settlement_trip.orders == 20)
units[5].action = "idle"
step(2, 122001, false)
units[2].garrisoned = 4
step(2, 122002, true)
assert(memory.civ.settlement_trip.room == 1 and memory.civ.settlement_trip.first == 122002)
units[4].action = "garrison"
step(2, 122003, false)
assert(memory.civ.settlement_trip.orders == 1)

for _, center in ipairs({false, C.town_center, C.capitol}) do
    fresh()
    town = center
    many(2)
    step(2, 122000, not center)
    town = false
    step(2, 122001, true)
end
for _, change in ipairs({"island", "planets", "deathmatch", "stone", "standard"}) do
    fresh()
    if change == "stone" then view.era = ERA.stone
    elseif change == "standard" then memory.t.personality.demand_split = false
    else memory.t[change] = true end
    many(2)
    step(2, 122000, true)
    assert(not memory.civ or not memory.civ.settlement_trip)
end
print("Checked stalled upgrades, retries, arrivals, rejected orders, other maps and the only town")
